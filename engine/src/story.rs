//! A route as text: an entry and its steps in call order, each with its own signature and its
//! own effects. Alternatives share a number and are lettered by branch: the arms of a choice in
//! the body, each with what decides it (`when not raw.exists()`), or the overrides a call may run.
//! Past `z` the letters go on as a spreadsheet names its columns (`aa`, `ab`, …), and the overrides
//! of a step lettered already are set off from its letters by `-` (`3a-a`), so that no label names
//! two branches. A choice with one arm is lettered too: its steps run when it holds.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Bound;

use crate::families::{self, Families};
use crate::flow::{self, Body, Item, Step, Units};
use crate::model::{self, Edge, EdgeKind, Entry, EntryKind, Graph, Held, Node, NodeKind, Shared, Site, Touch, World};
use crate::sight::{Opened, Sight};

/// Every route into the program: its kind, its label and the id of the node it starts at.
pub fn entries(g: &Graph) -> Vec<(EntryKind, &str, &str)> {
    let mut out: Vec<(EntryKind, &str, &str)> =
        g.nodes.iter().filter_map(|n| n.entry.as_ref().map(|e| (e.kind, e.label.as_str(), n.id.as_str()))).collect();
    out.sort_by_key(|(k, l, _)| (kind_order(*k), *l));
    out
}

/// The route a folder opens on, by the id it starts at: the outer class of the folder whose instance runs a method
/// (`EntryKind::Class`) among those a script, command or notebook of the folder runs, by calling or building it: the one
/// no other of them runs or builds in its own code (a module that runs its submodules is the one it runs them in); none
/// where no such class stands outermost, or two do. `inside` says whether a file lies in the folder.
pub fn folder_route(g: &Graph, inside: &dyn Fn(&str) -> bool) -> Option<String> {
    let starts: Vec<&str> = g
        .nodes
        .iter()
        .filter(|n| inside(&n.file))
        .filter(|n| n.entry.as_ref().is_some_and(|e| matches!(e.kind, EntryKind::Script | EntryKind::Cli | EntryKind::Notebook)))
        .map(|n| n.id.as_str())
        .collect();
    if starts.is_empty() {
        return None;
    }
    let mut next: HashMap<&str, Vec<&str>> = HashMap::new();
    for e in g.edges.iter().filter(|e| matches!(e.kind, EdgeKind::Calls | EdgeKind::Instantiates)) {
        next.entry(e.src.as_str()).or_default().push(e.dst.as_str());
    }
    let mut reached: HashSet<&str> = starts.iter().copied().collect();
    let mut open = starts;
    while let Some(id) = open.pop() {
        for &d in next.get(id).into_iter().flatten() {
            if reached.insert(d) {
                open.push(d);
            }
        }
    }
    let run: Vec<&Node> = g
        .nodes
        .iter()
        .filter(|n| inside(&n.file) && n.entry.as_ref().is_some_and(|e| e.kind == EntryKind::Class))
        .filter(|n| reached.contains(n.id.as_str()) || n.cls.as_deref().is_some_and(|c| reached.contains(c)))
        .collect();
    // a class another of them runs or builds in a method of its own is inside that one
    let class_of: HashMap<&str, &str> = g.nodes.iter().filter_map(|n| Some((n.id.as_str(), n.cls.as_deref()?))).collect();
    let runs = |outer: &Node, inner: &Node| {
        let Some(class) = outer.cls.as_deref() else { return false };
        g.edges
            .iter()
            .filter(|e| matches!(e.kind, EdgeKind::Calls | EdgeKind::Instantiates))
            .any(|e| class_of.get(e.src.as_str()) == Some(&class) && (e.dst == inner.id || inner.cls.as_deref() == Some(e.dst.as_str())))
    };
    let run: Vec<&Node> = run.iter().copied().filter(|inner| !run.iter().any(|outer| outer.id != inner.id && runs(outer, inner))).collect();
    match run.as_slice() {
        [one] => Some(one.id.clone()),
        _ => None,
    }
}

/// Where the reading of a place of the repository starts, a folder or a file: what `atlas-code view <place>` opens, and
/// what a click on the place in Studio's file tree shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// A route, by the id of its entry.
    Route(String),
    /// A view of the program: the outline of a place, or in the flowchart the fiber over one of its parts, the focus on the
    /// blocks the place holds, or the one and then the other.
    View(Sight),
    /// A box pointed at, in the view it stands in: the overview, of the program or of one part.
    Box { view: Sight, at: String },
    /// The overview of the program.
    Overview,
}

/// Where the reading of the place whose files `inside` holds starts, for one place (`Starts::at`).
pub fn start(g: &Graph, inside: &dyn Fn(&str) -> bool, file: bool) -> Start {
    Starts::of(g).at(inside, file)
}

/// What the start of any place of a program is read from: its hierarchy, the code of each of its modules, and the types
/// its functions make and take.
pub struct Starts<'g> {
    g: &'g Graph,
    units: Units,
    /// The modules that hold code of the program's own, by their ids.
    modules: BTreeMap<&'g str, Code>,
    /// The file of each module of the program, with code in it or without.
    files: HashMap<&'g str, &'g str>,
    /// The module of each function, and of each module that runs a body of its own.
    module_of: HashMap<&'g str, &'g str>,
    types: Families,
}

/// The code a module holds.
struct Code {
    /// It holds a function, or runs a body of its own: a box of the overview's plan.
    runs: bool,
    /// All that runs in it is test code.
    test: bool,
}

/// Whether a node is a function of the code, with or without a body.
fn is_function(n: &Node) -> bool {
    matches!(n.kind, NodeKind::Function | NodeKind::Method)
}

/// The module a block is named by: a package's own code (`pkg$`) is the package's.
fn own_module(u: &str) -> &str {
    u.strip_suffix('$').unwrap_or(u)
}

/// Whether the block `u` stands in the frame of the package `a`, another block: below it, or its own code.
fn is_around(a: &str, u: &str) -> bool {
    u.strip_prefix(a).is_some_and(|rest| rest.starts_with(['.', '$']))
}

impl<'g> Starts<'g> {
    pub fn of(g: &'g Graph) -> Starts<'g> {
        let nodes: HashMap<&str, &Node> = g.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        let mut modules: BTreeMap<&str, Code> = BTreeMap::new();
        for n in g.nodes.iter().filter(|n| !n.library && !matches!(n.kind, NodeKind::External | NodeKind::Composition)) {
            let (module, runs) = match n.kind {
                NodeKind::Module => (n.id.as_str(), !n.touches.is_empty() || !n.sites.is_empty()),
                NodeKind::Function | NodeKind::Method => (n.module.as_str(), !n.declared),
                _ => (n.module.as_str(), false),
            };
            if n.kind == NodeKind::Module && !runs {
                continue;
            }
            let code = modules.entry(module).or_insert(Code { runs: false, test: true });
            code.runs |= runs;
            code.test &= !runs || model::test_code(n, |id| nodes.get(id).copied());
        }
        let files = g.nodes.iter().filter(|n| !n.library && n.kind == NodeKind::Module).map(|n| (n.id.as_str(), n.file.as_str())).collect();
        let bodies = g.nodes.iter().filter(|n| !n.library && matches!(n.kind, NodeKind::Module | NodeKind::Function | NodeKind::Method));
        let module_of =
            bodies.map(|n| (n.id.as_str(), if n.kind == NodeKind::Module { n.id.as_str() } else { n.module.as_str() })).collect();
        Starts { g, units: flow::units(g), modules, files, module_of, types: families::families(g) }
    }

    /// Where the reading of the place whose files `inside` holds starts. A folder and a file alike open on the module their
    /// scripts run (`folder_route`). Else a folder opens on its outline (`outline`), which says what each of its blocks is for
    /// and which uses which, and a file, which is one piece of the program, where it stands in the flowchart (`flowchart`).
    pub fn at(&self, inside: &dyn Fn(&str) -> bool, file: bool) -> Start {
        match folder_route(self.g, inside).filter(|_| !file) {
            Some(route) => Start::Route(route),
            None if file => self.flowchart(inside, true),
            None => Start::View(self.outline(inside)),
        }
    }

    /// The outline of the folder whose files `inside` holds: of the program where it holds all of it or no code, of a part where
    /// it holds all of that one, else of the coarsest blocks that lie wholly inside it, with the rest of the program around
    /// them. It is the place the flowchart of the folder is a focus on, so that going from the one to the other keeps the place.
    pub fn outline(&self, inside: &dyn Fn(&str) -> bool) -> Sight {
        let (held, tops) = (self.held(inside), &self.units.tops);
        let of = match held.as_slice() {
            [(part, blocks, whole)] => {
                let of = if *whole { vec![] } else { blocks.clone() };
                let focus = self.focus(&of, false).unwrap_or_else(|| Sight { focus: of.into_iter().collect(), ..Sight::default() });
                Sight { part: (tops.len() > 1).then(|| part.clone()), ..focus }
            }
            parts if parts.len() == tops.len() && parts.iter().all(|(.., whole)| *whole) => Sight::default(),
            parts => {
                let of = parts.iter().flat_map(|(part, blocks, whole)| if *whole { vec![format!("part:{part}")] } else { blocks.clone() });
                Sight { focus: of.collect(), ..Sight::default() }
            }
        };
        Sight { outline: true, ..of }
    }

    /// Where the place whose files `inside` holds stands in the flowchart, on which the picture of two readings opens, whose
    /// outline is not derived. A folder and a file alike open on the module their scripts run (`folder_route`), and a file that
    /// runs none on the route of an entry it defines, one that is run from the file (an export is a route into the package from
    /// outside). Else a place opens on the view of its blocks, the coarsest
    /// that lie wholly inside it, looked for from the parts down (`mathematics.md`, "One fine plan, every picture its image",
    /// the focus): a folder that holds all of a part on that part, a place with some of the code of one part on the focus on
    /// its blocks in it, and one with code of several parts on the overview, whose boxes the parts are. A place whose blocks
    /// run nothing is no focus: it is pointed at in the overview, a file at the module it is and a folder at the box of its
    /// block where that is one.
    pub fn flowchart(&self, inside: &dyn Fn(&str) -> bool, file: bool) -> Start {
        if let Some(route) = folder_route(self.g, inside) {
            return Start::Route(route);
        }
        let own: Vec<&Node> = self.g.nodes.iter().filter(|n| n.kind != NodeKind::External && !n.library && inside(&n.file)).collect();
        if let Some(run) = own.iter().filter(|_| file).find(|n| n.entry.as_ref().is_some_and(|e| e.kind != EntryKind::Export)) {
            return Start::Route(run.id.clone());
        }
        let parts: BTreeSet<&str> = own.iter().map(|n| self.part_of(n)).collect();
        let [part] = parts.into_iter().collect::<Vec<_>>()[..] else { return Start::Overview };
        // the fiber over the part, which is the overview where the program is one part
        let over = Sight { part: (self.units.tops.len() > 1).then(|| part.to_string()), ..Sight::default() };
        let blocks = self.blocks(part, inside);
        let whole = !file && self.is_whole(part, &blocks, inside);
        let focused = if file { own.iter().any(|n| is_function(n)) } else { !whole };
        if let Some(focus) = focused.then(|| self.focus(&blocks, file)).flatten() {
            return Start::View(Sight { part: over.part, ..focus });
        }
        let at = if file {
            own.iter().find(|n| n.kind == NodeKind::Module).or(own.first()).map(|n| n.id.clone())
        } else {
            blocks.first().filter(|_| !whole && blocks.len() == 1).map(|u| self.module_in(u))
        };
        match at {
            Some(at) => Start::Box { view: over, at },
            None if over.part.is_some() => Start::View(over),
            None => Start::Overview,
        }
    }

    /// What of the program a folder holds, for each part it holds code of: the coarsest blocks of the part wholly inside the
    /// folder, and whether they are all of the part.
    pub fn held(&self, inside: &dyn Fn(&str) -> bool) -> Vec<(String, Vec<String>, bool)> {
        let own = self.g.nodes.iter().filter(|n| n.kind != NodeKind::External && !n.library && inside(&n.file));
        let parts: BTreeSet<&str> = own.map(|n| self.part_of(n)).collect();
        let held = |part: &str| {
            let blocks = self.blocks(part, inside);
            let whole = self.is_whole(part, &blocks, inside);
            (part.to_string(), blocks, whole)
        };
        parts.into_iter().map(held).collect()
    }

    /// The part a node of the program lies in: the first where the graph does not say.
    fn part_of(&self, n: &'g Node) -> &str {
        let first = || self.units.tops.first().map_or("", |(part, _)| part.as_str());
        Some(n.part.as_str()).filter(|p| !p.is_empty()).unwrap_or_else(first)
    }

    /// The blocks of the top level of `part`.
    fn tops(&self, part: &str) -> &[String] {
        self.units.tops.iter().find(|(p, _)| p == part).map_or(&[], |(_, tops)| tops)
    }

    /// The coarsest blocks of `part` with code that lie wholly inside a place (`lies_in`): each module of it that holds code
    /// and whose file `inside` holds lies in one of them.
    fn blocks(&self, part: &str, inside: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut out = vec![];
        let mut open: Vec<&String> = self.tops(part).iter().rev().collect();
        while let Some(u) = open.pop() {
            if !self.lies_in(u, inside) {
                open.extend(self.units.kids.get(u).into_iter().flatten().rev());
            } else if !self.code(u).is_empty() {
                out.push(u.clone());
            }
        }
        out
    }

    /// Whether the block `u` lies wholly inside a place: where each block it is made of does, and one made of no other where
    /// the file of its module does. A module without code is a block too, so a module beside one is not all of its package.
    fn lies_in(&self, u: &str, inside: &dyn Fn(&str) -> bool) -> bool {
        match self.units.kids.get(u) {
            Some(kids) => kids.iter().all(|k| self.lies_in(k, inside)),
            None => self.files.get(own_module(u)).is_some_and(|f| inside(f)),
        }
    }

    /// The module the page finds the block `u` by: the one it is named by, or, for a folder that is none, the first in it.
    fn module_in(&self, u: &str) -> String {
        let own = own_module(u);
        let below = format!("{own}.");
        let first = || self.modules.keys().find(|m| m.starts_with(&below)).map_or(own, |m| m);
        if self.g.node(own).is_some() { own } else { first() }.to_string()
    }

    /// The code of the block `u`, module by module: of the package itself, and, but for a package's own code (`pkg$`), of
    /// every module below it.
    fn code(&self, u: &str) -> Vec<&Code> {
        let own = self.modules.get(own_module(u));
        let below = format!("{u}.");
        let from = self.modules.range::<str, _>((Bound::Included(below.as_str()), Bound::Unbounded));
        own.into_iter().chain(from.take_while(|(m, _)| m.starts_with(&below)).map(|(_, c)| c)).collect()
    }

    /// Whether `blocks` are all of `part`: every block of its top level that runs, but for its test code, is one of them,
    /// every block with code where none runs, and every module where none holds code: a part of constants alone is whole in the
    /// place that holds its files.
    fn is_whole(&self, part: &str, blocks: &[String], inside: &dyn Fn(&str) -> bool) -> bool {
        let holds = |asked: &dyn Fn(&Code) -> bool| {
            let tops: Vec<&String> = self.tops(part).iter().filter(|u| self.code(u).iter().any(|c| asked(c))).collect();
            (!tops.is_empty()).then(|| tops.iter().all(|u| blocks.contains(u)))
        };
        let constants = || self.tops(part).iter().all(|u| self.lies_in(u, inside));
        holds(&|c| c.runs && !c.test).or_else(|| holds(&|_| true)).unwrap_or_else(constants)
    }

    /// The focus on `blocks`, none where nothing in them runs: with the test code where they hold no other, and, for a file
    /// or a single module, with the folds of its signature open, so that it reads `takes → module → gives`.
    fn focus(&self, blocks: &[String], file: bool) -> Option<Sight> {
        let runs: Vec<&Code> = blocks.iter().flat_map(|u| self.code(u)).filter(|c| c.runs).collect();
        if runs.is_empty() {
            return None;
        }
        let tests = runs.iter().all(|c| c.test);
        let module = |u: &String| self.units.kids.get(u).map_or(true, |kids| kids.len() < 2);
        let one = file || matches!(blocks, [only] if module(only));
        let open = Opened { libraries: if one { self.signature(blocks) } else { BTreeSet::new() }, ..Opened::default() };
        Some(Sight { focus: blocks.iter().cloned().collect(), tests, open, ..Sight::default() })
    }

    /// The folds the signature of `blocks` stands in, as a view opens them (`Opened::libraries`): the library of each type
    /// their functions make or take, and, for the program's own types, each home around a block in its part. A type that
    /// crosses a block's border is made or taken outside it too, so its home is one of the frames around the block.
    fn signature(&self, blocks: &[String]) -> BTreeSet<String> {
        let lies_in = |m: &str, u: &String| m == own_module(u) || (!u.ends_with('$') && is_around(u, m));
        let theirs = |f: &String| self.module_of.get(f.as_str()).is_some_and(|m| blocks.iter().any(|u| lies_in(m, u)));
        let used = self.types.makes.iter().chain(&self.types.takes).filter(|(_, by)| by.iter().any(theirs)).map(|(t, _)| t);
        let library = |t: &String| self.types.library.get(self.types.kind.get(t).unwrap_or(t)).or_else(|| self.types.library.get(t));
        let (mut out, mut own) = (BTreeSet::new(), false);
        for t in used.filter(|t| !self.types.doors.contains(t)) {
            own |= library(t).is_none();
            out.extend(library(t).cloned());
        }
        if own {
            let around = |a: &&String| blocks.iter().any(|u| is_around(a, u));
            out.insert("~".to_string());
            out.extend(self.units.kids.keys().filter(around).map(|a| format!("~n:unit:{a}")));
        }
        out
    }
}

/// The route that starts at `entry` (an id, or an entry's label), its steps opened `depth`
/// levels deep: the same steps, from the same bodies, as the page draws, each touching the places
/// the route reads it to touch where it runs (`flow::Along`), under the calls that lead there and
/// after what ran before it. A step no call in its body's sites is (a door of a class, what a door
/// or the entry may run instead) runs with nothing above it and nothing before it, and a call of a
/// function the route is already inside is the step it stands in.
pub fn route(g: &Graph, entry: &str, depth: usize) -> Option<String> {
    told(g, entry, depth).map(|(text, _)| text)
}

/// A step of a route as `route` tells it: its label (the entry's is `the entry`), the occurrence it is, as
/// `flow::along` names it, the function it runs (a class's initializer where it builds the class), the places its own
/// body touches there (`Touch::place`), and, where the text sends the reader to the step of that label that runs the
/// same function (`→ see`) and tells no places of its own, that label. The steps of one branch share its label.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub label: String,
    pub at: String,
    pub runs: String,
    pub places: BTreeSet<String>,
    pub see: Option<String>,
}

/// The steps `route` tells, in its order: the entry, then each step that names a function or a class.
pub fn told_steps(g: &Graph, entry: &str, depth: usize) -> Option<Vec<Told>> {
    told(g, entry, depth).map(|(_, steps)| steps)
}

/// The route as text, and the steps it tells.
fn told(g: &Graph, entry: &str, depth: usize) -> Option<(String, Vec<Told>)> {
    let mut s = Story::new(g);
    let start = s.find(entry)?;
    let depth = depth.max(1);
    s.entry = start.to_string();
    let n = s.nodes[start];
    s.parses = n.entry.as_ref().map_or(false, |e| matches!(e.kind, EntryKind::Cli | EntryKind::Script));
    let kind = n.entry.as_ref().map(|e| format!("{} · {}", kind_label(e.kind), usage(e))).unwrap_or_else(|| s.name(start, ""));
    let mut t = Telling {
        text: format!("{kind}\n{}{}", n.id, s.signature(n)),
        steps: vec![],
        shown: HashMap::new(),
        along: flow::Along::new(g, start),
    };
    let entry = "the entry";
    let (touches, reading) = t.at(start, start, "", depth);
    t.tell(entry, start, start, &touches, None);
    let effects = effects(&touches);
    if !effects.is_empty() {
        t.text.push_str(&format!("   ·   {effects}"));
    }
    t.text.push('\n');
    t.shown.extend(reading.map(|r| (r, entry.to_string())));
    let alts = Step::of(start).runs_instead(&s.bodies);
    let above = [Above { id: start.to_string(), label: entry.to_string() }];
    s.walk(start, start, "", depth, &mut t, &above, &alts);
    Some((t.text, t.steps))
}

/// The choices a route makes, each where it is made, in call order: what decides each branch as
/// the code writes it, and the steps the branch runs with what they touch. A choice of one branch
/// runs nothing otherwise. What a condition means, Atlas does not say: this is for an agent to
/// read the conditions and say it.
pub fn choices(g: &Graph, entry: &str) -> Option<String> {
    let mut s = Story::new(g);
    let start = s.find(entry)?;
    s.reached = g.reach(start);
    s.entry = start.to_string();
    let n = s.nodes[start];
    let kind = n.entry.as_ref().map(|e| format!("{} · {}", kind_label(e.kind), usage(e))).unwrap_or_else(|| s.name(start, ""));
    let mut out = format!("{kind}\n");
    let (mut seen, mut calls, mut queue) = (HashSet::new(), HashSet::new(), std::collections::VecDeque::from([Step::of(start)]));
    let mut found = 0;
    while let Some(call) = queue.pop_front() {
        let k = flow::key(&call.to, &call.on);
        let Some(b) = s.bodies.get(&k).filter(|_| calls.insert((k.clone(), call.named))) else { continue };
        // a body's choices once, however many calls run it; what each call may run instead
        let items = if seen.insert(k) { b.items.as_slice() } else { &[] };
        // the line of each choice of this body told so far, for the choices that stand in one of its arms
        let mut lines: HashMap<u32, u32> = HashMap::new();
        let sites = s.nodes.get(call.to.as_str()).map(|n| n.sites.as_slice()).unwrap_or(&[]);
        let named = |st: &Step| {
            if s.nodes.contains_key(st.to.as_str()) {
                s.step_name(st)
            } else {
                st.to.trim_start_matches("op:").to_string()
            }
        };
        // a body's choices are listed once, whatever calls run it: a branch touches a place a caller makes whole where the
        // route reaches that caller
        let touched = |st: &Step| {
            s.nodes.get(st.to.as_str()).map(|n| effects(&n.touches_in(&s.entry, &|f| s.reached.contains(f)))).unwrap_or_default()
        };
        for item in items {
            let steps: Vec<&Step> = match item {
                Item::Step(st) => vec![st],
                Item::Choice { choice, members, when, by, within, .. } => {
                    found += 1;
                    let line = members.iter().filter_map(|m| m.step.site.and_then(|i| sites.get(i))).map(|s| s.line).min().unwrap_or(0);
                    lines.insert(*choice, line);
                    out.push_str(&format!("\n{} · line {line}\n", s.step_name(&call)));
                    if let Some((outer, br)) = within {
                        let at = lines.get(outer).map_or_else(String::new, |l| format!(" at line {l}"));
                        out.push_str(&format!("  stands in arm {} of the choice{at}\n", letter(*br)));
                    }
                    let mut branches: Vec<usize> = members.iter().map(|m| m.branch).collect();
                    branches.sort_unstable();
                    branches.dedup();
                    for br in &branches {
                        let runs: Vec<&Step> = members.iter().filter(|m| m.branch == *br).map(|m| &m.step).collect();
                        let words = match when.get(*br).map(String::as_str) {
                            None | Some("") => String::new(),
                            Some("otherwise") => "  otherwise:".to_string(),
                            Some(w) => format!("  when {}:", picked(by, w)),
                        };
                        let effects: Vec<String> = runs.iter().map(|st| touched(st)).filter(|e| !e.is_empty()).collect();
                        out.push_str(&format!(
                            "  {}{words}  {}{}\n",
                            letter(*br),
                            runs.iter().map(|st| named(st)).collect::<Vec<_>>().join(", "),
                            if effects.is_empty() { String::new() } else { format!("   ·   {}", effects.join(" · ")) }
                        ));
                    }
                    if branches.len() == 1 {
                        out.push_str("  -  otherwise: nothing\n");
                    }
                    members.iter().map(|m| &m.step).collect()
                }
            };
            queue.extend(steps.into_iter().filter(|st| s.nodes.contains_key(st.to.as_str())).cloned());
        }
        queue.extend(call.runs_instead(&s.bodies));
    }
    if found == 0 {
        out.push_str("\nNo choice on this route: every step runs whenever the route does.\n");
    }
    Some(out)
}

/// An entry as the human runs it: its label, then what it is handed on the command line
/// (`sunspots --raw --figure --months`).
pub fn usage(e: &Entry) -> String {
    std::iter::once(e.label.as_str()).chain(e.options.iter().map(String::as_str)).collect::<Vec<_>>().join(" ")
}

/// The steps of a body that belong to the entry of a route run from the command line: the parses
/// of the command line, and the steps whose values only those parses take.
pub fn entry_steps(sites: &[Site]) -> HashSet<usize> {
    let parses: HashSet<usize> = (0..sites.len()).filter(|&i| sites[i].command_line.is_some()).collect();
    let takers = |name: &str| (0..sites.len()).filter(|&i| sites[i].hands.iter().any(|h| h.name == name)).collect::<Vec<_>>();
    let only_parsed = |name: &str| {
        let t = takers(name);
        !name.is_empty() && !t.is_empty() && t.iter().all(|i| parses.contains(i))
    };
    let mut out = parses.clone();
    out.extend((0..sites.len()).filter(|&i| !sites[i].gives.is_empty() && sites[i].gives.iter().all(|g| only_parsed(&g.name))));
    out
}

pub fn kind_label(k: EntryKind) -> &'static str {
    match k {
        EntryKind::Make => "Make",
        EntryKind::Cli => "CLI",
        EntryKind::Script => "Script",
        EntryKind::Route => "API",
        EntryKind::Mcp => "MCP",
        EntryKind::Notebook => "Notebook",
        EntryKind::Export => "Library",
        EntryKind::Prophecy => "Prophecy",
        EntryKind::Test => "Test",
        EntryKind::Class => "Class",
    }
}

fn kind_order(k: EntryKind) -> usize {
    [
        EntryKind::Make,
        EntryKind::Cli,
        EntryKind::Export,
        EntryKind::Class,
        EntryKind::Script,
        EntryKind::Notebook,
        EntryKind::Route,
        EntryKind::Mcp,
        EntryKind::Prophecy,
        EntryKind::Test,
    ]
    .iter()
    .position(|x| *x == k)
    .unwrap_or(9)
}

struct Story<'g> {
    g: &'g Graph,
    nodes: HashMap<&'g str, &'g Node>,
    out: HashMap<&'g str, Vec<&'g Edge>>,
    bodies: BTreeMap<String, Body>,
    /// The initializer building each class runs (`flow::initializers`).
    inits: HashMap<String, String>,
    /// The route's entry, and what it can run.
    entry: String,
    reached: HashSet<String>,
    /// The route is run from the command line: its parses of the command line are the entry's.
    parses: bool,
    /// The names two types of the graph share, which the text says with as much of their modules as tells them apart.
    shared: Shared,
}

/// A route as told so far: its text, the steps it told, the label each reading of a body was first shown under, and
/// the route's occurrences as the engine reads them, each part read when a step first asks for it.
struct Telling<'g> {
    text: String,
    steps: Vec<Told>,
    shown: HashMap<usize, String>,
    along: flow::Along<'g>,
}

impl<'g> Telling<'g> {
    /// What the occurrence named `at` of body `id` run on class `on` touches, and the reading of its body
    /// (`flow::Occurrence`): as the route reads it there, or, where no call in a body's sites leads there, as a part of
    /// the route with nothing above it and nothing before it, read `depth` calls deep (`flow::Along::read`).
    fn at(&mut self, at: &str, id: &str, on: &str, depth: usize) -> (Vec<&'g Touch>, Option<usize>) {
        if self.along.occurrence(at).is_none() {
            self.along.read(at, id, on, depth);
        }
        self.along.occurrence(at).map_or((vec![], None), |o| (o.touches.clone(), Some(o.reading)))
    }

    /// Tells the step labelled `label`, the occurrence `at` that runs `runs` (`Told`).
    fn tell(&mut self, label: &str, at: &str, runs: &str, touches: &[&Touch], see: Option<&str>) {
        let places = touches.iter().map(|t| t.place().id).collect();
        let (label, at, runs, see) = (label.to_string(), at.to_string(), runs.to_string(), see.map(str::to_string));
        self.steps.push(Told { label, at, runs, places, see });
    }
}

/// A step the route is inside, on the calls that lead to a step: the function its body is, and its label.
#[derive(Clone)]
struct Above {
    id: String,
    label: String,
}

impl<'g> Story<'g> {
    fn new(g: &'g Graph) -> Self {
        let mut out: HashMap<&str, Vec<&Edge>> = HashMap::new();
        for e in &g.edges {
            out.entry(e.src.as_str()).or_default().push(e);
        }
        Story {
            g,
            nodes: g.nodes.iter().map(|n| (n.id.as_str(), n)).collect(),
            out,
            bodies: flow::bodies(g),
            inits: flow::initializers(g),
            entry: String::new(),
            reached: Default::default(),
            parses: false,
            shared: Shared::among(&g.nodes),
        }
    }

    fn find(&self, entry: &str) -> Option<&'g str> {
        let n = self
            .g
            .nodes
            .iter()
            .find(|n| n.id == entry)
            .or_else(|| self.g.nodes.iter().find(|n| n.entry.as_ref().map_or(false, |e| e.label == entry)))?;
        Some(n.id.as_str())
    }

    fn edges(&self, id: &str, kind: EdgeKind) -> impl Iterator<Item = &'g Edge> + '_ {
        self.out.get(id).into_iter().flatten().copied().filter(move |e| e.kind == kind)
    }

    /// The steps of the body at `body` (a function, or a function on a class), each choice's
    /// branches lettered, then `alts`, what the call into it may run instead. `at` is the body's
    /// occurrence in the route, as `flow::along` names it, and `above` the steps on the calls that
    /// lead into the body, the body's own last.
    #[allow(clippy::too_many_arguments)]
    fn walk(&self, body: &str, at: &str, prefix: &str, depth: usize, t: &mut Telling<'g>, above: &[Above], alts: &[Step]) {
        let Some(b) = self.bodies.get(body) else { return };
        let holder = body.split('@').next().unwrap_or(body);
        let sites = self.nodes.get(holder).map(|n| n.sites.as_slice()).unwrap_or(&[]);
        let mut seq = 0;
        let mut next = || {
            seq += 1;
            if prefix.is_empty() {
                seq.to_string()
            } else {
                format!("{prefix}.{seq}")
            }
        };
        let level = prefix.matches('.').count() + usize::from(!prefix.is_empty());
        // the parse of the command line is the entry's, not a step of the route
        let entrys = if self.parses { entry_steps(sites) } else { HashSet::new() };
        let shown_step = |st: &Step| !st.site.map_or(false, |i| entrys.contains(&i));
        // a call is named by its place among the body's sites, a step no site is by what it runs
        let occurrence = |st: &Step| format!("{at}/{}", st.site.map_or_else(|| st.to.clone(), |i| i.to_string()));
        // the number and level of each choice told so far: a choice within one of its branches is told inside that branch
        let mut told: HashMap<u32, (String, usize)> = HashMap::new();
        for item in &b.items {
            match item {
                Item::Step(st) if !shown_step(st) => {}
                Item::Step(st) => {
                    let site = st.site.and_then(|i| sites.get(i));
                    self.step(st, site, &occurrence(st), &next(), "", level, depth, t, above)
                }
                Item::Choice { choice, members, when, by, within, .. } => {
                    let members: Vec<_> = members.iter().filter(|m| shown_step(&m.step)).collect();
                    if members.is_empty() {
                        continue;
                    }
                    let inside = within.and_then(|(c, br)| told.get(&c).map(|(n, l)| (format!("{n}{}", letter(br)), *l)));
                    let (k, level) = match inside {
                        Some((arm, l)) => (in_arm(&t.text, &arm), l + 1),
                        None => (next(), level),
                    };
                    told.insert(*choice, (k.clone(), level));
                    for m in members {
                        self.step(
                            &m.step,
                            m.step.site.and_then(|i| sites.get(i)),
                            &occurrence(&m.step),
                            &format!("{k}{}", letter(m.branch)),
                            &when.get(m.branch).filter(|w| !w.is_empty()).map_or(String::new(), |w| picked(by, w)),
                            level,
                            depth,
                            t,
                            above,
                        );
                    }
                }
            }
        }
        // after a branch's letters an override's would read as one longer letter: `3a` and `a` as `3aa`
        let apart = if prefix.ends_with(|c: char| c.is_ascii_lowercase()) { "-" } else { "" };
        // what the call may run instead runs in place of the body, as the same call: the body is not on the calls to it
        let outside = &above[..above.len().saturating_sub(1)];
        for (i, o) in alts.iter().enumerate() {
            let instead = format!("{at}|{}", flow::key(&o.to, &o.on));
            self.step(o, None, &instead, &format!("{prefix}{apart}{}", letter(i)), "", level, depth, t, outside);
        }
    }

    /// The step `st`, the occurrence named `at` (`walk`), labelled `num`, and the steps it opens.
    #[allow(clippy::too_many_arguments)]
    fn step(
        &self,
        st: &Step,
        site: Option<&Site>,
        at: &str,
        num: &str,
        when: &str,
        level: usize,
        depth: usize,
        t: &mut Telling<'g>,
        above: &[Above],
    ) {
        let indent = "  ".repeat(level);
        let Some(n) = self.nodes.get(st.to.as_str()) else {
            // a library's operation: what the call hands it and what it gives, by name
            let names = |hs: &[Held]| {
                hs.iter().map(|h| if h.name.starts_with('#') { "·".to_string() } else { h.name.clone() }).collect::<Vec<_>>().join(", ")
            };
            let (hands, gives) = site.map(|s| (names(&s.hands), names(&s.gives))).unwrap_or_default();
            let op = st.to.strip_prefix("op:").unwrap_or(&st.to);
            t.text.push_str(&format!(
                "{indent}{num}  {op}({hands}){}{}\n",
                if gives.is_empty() { String::new() } else { format!(" → {gives}") },
                suffix(when)
            ));
            return;
        };
        // building a class runs its initializer along its order and none of the class's methods, whether or not the class
        // is a route of its own; a class built from its fields runs nothing
        let built = n.kind == NodeKind::Class;
        let runs = if built { self.inits.get(st.to.as_str()).map(String::as_str) } else { Some(st.to.as_str()) };
        let runner = runs.and_then(|r| self.nodes.get(r).copied()).unwrap_or(n);
        let k = flow::key(runs.unwrap_or(&st.to), &st.on);
        let body = runs.and_then(|_| self.bodies.get(&k));
        let when = suffix(when);
        // a call of a function the route is already inside is the step it stands in
        if let Some(a) = runs.and_then(|r| above.iter().find(|a| a.id == r)) {
            t.tell(num, at, &runner.id, &[], Some(&a.label));
            t.text.push_str(&format!("{indent}{num}  {}  → see {}{when}\n", self.step_name(st), a.label));
            return;
        }
        // what it runs on: the class it builds, or the class of its value
        let on = if built { st.to.as_str() } else { st.on.as_str() };
        let (touches, reading) = runs.map_or_else(Default::default, |r| t.at(at, r, on, depth.saturating_sub(level + 1)));
        // a body is shown once for each reading of it: under other callers, or after another set-up, it is another step
        if let Some(seen) = reading.and_then(|r| t.shown.get(&r)).filter(|_| body.is_some()).cloned() {
            t.tell(num, at, &runner.id, &[], Some(&seen));
            t.text.push_str(&format!("{indent}{num}  {}  → see {seen}{when}\n", self.step_name(st)));
            return;
        }
        if let Some(r) = reading {
            t.shown.insert(r, num.to_string());
        }
        t.tell(num, at, &runner.id, &touches, None);
        let effects = effects(&touches);
        let mut line = format!("{indent}{num}  {}", self.call(st, n));
        if !effects.is_empty() {
            line.push_str(&format!("   ·   {effects}"));
        }
        let alts = if built { &[][..] } else { st.alts(&self.bodies) };
        if !alts.is_empty() {
            line.push_str(&format!("   ·   one of {}", alts.len()));
        }
        line.push_str(&when);
        t.text.push_str(&line);
        t.text.push('\n');
        if level + 1 < depth && body.is_some() {
            let mut inner = above.to_vec();
            inner.push(Above { id: runner.id.clone(), label: num.to_string() });
            self.walk(&k, at, num, depth, t, &inner, &if built { vec![] } else { st.runs_instead(&self.bodies) });
        }
    }

    /// A step by `name`: a method its call names (`Cached.read(self)`) by its own class, whatever
    /// the class of the value it runs on.
    fn step_name(&self, st: &Step) -> String {
        self.name(&st.to, if st.named { "" } else { &st.on })
    }

    /// A step as the picture names it (`model::step_label`): `Graph()` for a type built in place, `BasePlot()` for its
    /// initializer, `BasePlot.plot`, `ComparePlot.plot` for a method run on a subclass, `analyze`.
    fn name(&self, id: &str, on: &str) -> String {
        model::step_label(self.nodes[id], on, |c| self.nodes.get(c).copied(), &self.shared)
    }

    /// A step written as the call it is: its name with what its signature takes in the parentheses of a call
    /// (`BasePlot()` and `(fig, data)` are `BasePlot(fig, data)`), any other name followed by its signature
    /// (`Store.has(key) → bool`).
    fn call(&self, st: &Step, n: &Node) -> String {
        let (name, signature) = (self.step_name(st), self.signature(n));
        match name.strip_suffix("()") {
            Some(callee) if signature.starts_with('(') => format!("{callee}{signature}"),
            _ => format!("{name}{signature}"),
        }
    }

    /// `(repo, package) → Graph  ↻ Graph`: the parameters by name, what comes back, what changes.
    fn signature(&self, n: &Node) -> String {
        if !matches!(n.kind, NodeKind::Function | NodeKind::Method) {
            return String::new();
        }
        let names: Vec<&str> = n.params.iter().filter(|p| !p.receiver).map(|p| p.name.as_str()).collect();
        // a type the code writes is quoted as written; one Atlas says, the class it gives or what it changes, as Atlas says it
        let said = |t: &str| model::type_label(t, |c| self.nodes.get(c).copied(), &self.shared);
        let class = n.cls.as_deref().filter(|c| self.nodes.contains_key(c)).map(said);
        let ret = match &n.returns {
            Some(r) if r.own => class.unwrap_or_default(),
            Some(r) => r.value.clone(),
            None => String::new(),
        };
        let mut changes: Vec<String> = vec![];
        for t in self.edges(&n.id, EdgeKind::Mutates).filter(|e| self.nodes.contains_key(e.dst.as_str())).map(|e| said(&e.dst)) {
            if !changes.contains(&t) {
                changes.push(t);
            }
        }
        let mut out = format!("({})", names.join(", "));
        if !ret.is_empty() {
            out.push_str(&format!(" → {ret}"));
        }
        if !changes.is_empty() {
            out.push_str(&format!("  ↻ {}", changes.join(", ")));
        }
        out
    }
}

/// What a step's own body does at the edges, from the touches it runs: `reads Makefile · writes
/// *.png · prints`.
fn effects(touches: &[&Touch]) -> String {
    let mut groups: Vec<(String, Vec<String>)> = vec![];
    for t in touches {
        let (v, what) = (t.verb(), place(t));
        match groups.iter_mut().find(|(g, _)| *g == v) {
            Some((_, items)) => {
                if !what.is_empty() && !items.contains(&what) {
                    items.push(what);
                }
            }
            None => groups.push((v, if what.is_empty() { vec![] } else { vec![what] })),
        }
    }
    groups
        .into_iter()
        .map(|(v, items)| if items.is_empty() { v } else { format!("{v} {}", items.join(" | ")) })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The number of the next item inside the branch labelled `arm`: after the steps already told under it.
fn in_arm(text: &str, arm: &str) -> String {
    let used = text
        .lines()
        .filter_map(|l| l.trim_start().split_once("  ")?.0.strip_prefix(arm)?.strip_prefix('.'))
        .filter_map(|r| r.split(|c: char| !c.is_ascii_digit()).next()?.parse::<usize>().ok())
        .max()
        .unwrap_or(0);
    format!("{arm}.{}", used + 1)
}

/// What decides a branch, worded: of a choice one value picks (`Item::Choice::by`), whose every arm is decided by its key,
/// the value and the key that picks the branch (`config.activation is "gelu"`); else as the code writes it.
pub fn picked(by: &str, when: &str) -> String {
    if by.is_empty() {
        when.to_string()
    } else {
        format!("{by} is {when}")
    }
}

/// What decides a step's branch, as the route text writes it after the step.
fn suffix(when: &str) -> String {
    match when {
        "" => String::new(),
        "otherwise" => "   ·   otherwise".to_string(),
        w => format!("   ·   when {w}"),
    }
}

/// The letters of the `i`th branch, from 0, as a spreadsheet names its columns: `a` to `z`, then
/// `aa` to `zz`, then `aaa`.
fn letter(i: usize) -> String {
    let (mut n, mut out) = (i + 1, vec![]);
    while n > 0 {
        n -= 1;
        out.push(b'a' + (n % 26) as u8);
        n /= 26;
    }
    out.iter().rev().map(|&b| b as char).collect()
}

/// Where a touch lands, as the code names it.
fn place(t: &Touch) -> String {
    if t.kind == World::Screen {
        return String::new();
    }
    if !t.artifact.is_empty() {
        return t.artifact.clone();
    }
    crate::flow::shown(&t.what)
}

#[cfg(test)]
mod tests {
    use super::letter;

    /// The next string of lowercase letters in shortlex order (the shorter first, then the
    /// alphabet's): `az` → `ba`, `zz` → `aaa`.
    fn successor(s: &str) -> String {
        let mut b = s.as_bytes().to_vec();
        for i in (0..b.len()).rev() {
            if b[i] < b'z' {
                b[i] += 1;
                return String::from_utf8(b).unwrap();
            }
            b[i] = b'a';
        }
        format!("a{}", String::from_utf8(b).unwrap())
    }

    /// Branches are named as a spreadsheet names its columns: from `a`, each the next string of
    /// letters in shortlex order, so that every branch has letters of its own however many there are.
    #[test]
    fn branch_letters_are_the_strings_of_letters_in_order() {
        assert_eq!(letter(0), "a");
        for i in 0..30_000 {
            let (this, next) = (letter(i), letter(i + 1));
            assert!(this.bytes().all(|b| b.is_ascii_lowercase()), "{i}: {this}");
            assert_eq!(next, successor(&this), "{i}: {this} is followed by {next}");
        }
    }
}
