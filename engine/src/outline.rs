//! `outline: Graph -> Outline`: a program in blocks that say what they are for. The quotient of what the program's own code
//! uses by a set of blocks (`docs/reference/mathematics.md`, "Outline"), whatever the set comes from.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use serde::Serialize;

use crate::flow::{self, Units};
use crate::look::{Ink, Look};
use crate::model::{self, EdgeKind, EntryKind, Graph, Node, NodeKind, Reliance, Shared};
use crate::story::Starts;

mod cut;
pub use cut::Cut;

/// A block: a name, and the ids of the hierarchy it holds. An id holds what stands in it (a package its modules, a module
/// its classes and functions), and `pkg$` the package's own module alone.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub name: String,
    pub holds: Vec<String>,
}

/// The blocks an outline is asked of: a cut of the program, so each goes by a name no other has and each id stands in one
/// (`Blocks::new`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocks {
    of: String,
    blocks: Vec<Block>,
    rest: Option<Block>,
    tests: bool,
}

impl Blocks {
    /// The blocks `held` of the place `of`, and `rest`, the rest of the program, as one block around them. A block is given
    /// under its whole name: the id it holds, or the name someone gave it. It goes by the least of that name that tells it
    /// apart (`apart`). An id stands in the first block that is given it, and a block that holds nothing is none.
    pub fn new(of: &str, held: Vec<Block>, rest: Vec<String>, tests: bool) -> Blocks {
        let mut given: HashSet<String> = HashSet::new();
        let mut blocks = held;
        blocks.push(Block { name: "the rest".into(), holds: rest });
        for b in &mut blocks {
            b.holds.retain(|id| given.insert(id.clone()));
        }
        let around = blocks.last().is_some_and(|rest| !rest.holds.is_empty());
        blocks.retain(|b| !b.holds.is_empty());
        apart(&mut blocks);
        let rest = blocks.pop_if(|_| around);
        Blocks { of: of.to_string(), blocks, rest, tests }
    }

    /// The place the blocks stand in, a part or a unit of the picture; empty where they are the parts of the program.
    pub fn of(&self) -> &str {
        &self.of
    }

    /// The blocks, but for the rest of the program.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The rest of the program as one block, where the blocks are of a place in it.
    pub fn rest(&self) -> Option<&Block> {
        self.rest.as_ref()
    }

    /// The test code counts, which the blocks are made of.
    pub fn tests(&self) -> bool {
        self.tests
    }
}

/// Names `blocks` apart, each with the least that does. A block named by the id it holds goes by the fewest of the id's last
/// names that are the end of no other block's, as a type does (`model::Shared`): `web` alone, `shop.web` beside a part `web`. A
/// name someone gave stays whole. Blocks whose whole names are alike say what they hold, which no other block does.
fn apart(blocks: &mut [Block]) {
    let ends: Vec<Vec<String>> =
        blocks.iter().map(|b| if b.holds == [b.name.as_str()] { ends(&b.name) } else { vec![b.name.clone()] }).collect();
    for (i, b) in blocks.iter_mut().enumerate() {
        let alone = |end: &&String| ends.iter().enumerate().all(|(j, others)| i == j || !others.contains(end));
        b.name = ends[i].iter().find(alone).or(ends[i].last()).cloned().unwrap_or_default();
    }
    loop {
        let mut seen: HashSet<String> = HashSet::new();
        let twice: HashSet<String> = blocks.iter().filter(|b| !seen.insert(b.name.clone())).map(|b| b.name.clone()).collect();
        if twice.is_empty() {
            return;
        }
        for b in blocks.iter_mut().filter(|b| twice.contains(&b.name)) {
            b.name += &format!(" ({})", b.holds[0]);
        }
    }
}

/// The ends of the id `id`, the shortest first: `web`, `shop.web`; of a package's own module as the package itself.
fn ends(id: &str) -> Vec<String> {
    let (path, own) = id.strip_suffix('$').map_or((id, ""), |path| (path, " itself"));
    let from = path.rmatch_indices('.').map(|(at, _)| at + 1).chain([0]);
    from.map(|at| format!("{}{own}", &path[at..])).collect()
}

/// What each block of a program is for, what it offers and what uses what.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Outline {
    /// The program, by its name.
    pub program: String,
    /// The place in it the blocks stand in (`Blocks::of`).
    pub of: String,
    /// The blocks from the top of the order down, the rest of the program first.
    pub blocks: Vec<Outlined>,
    pub lines: Vec<Line>,
    /// The blocks by their layer, the top one first: a block stands below every block that uses it, the blocks of a cycle
    /// in one layer. The rest of the program is in none.
    pub layers: Vec<Vec<String>>,
    pub cycles: Vec<Cycle>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Outlined {
    pub name: String,
    pub holds: Vec<String>,
    /// It is the rest of the program, around the place that is asked of.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rest: bool,
    /// The first line its author wrote about it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub doc: String,
    pub interface: Vec<Name>,
    pub open: Openness,
    pub entries: Vec<Ways>,
    pub touches: Vec<Kind>,
}

/// A name of a block's interface (`Offered`): a class for its methods and itself, a function by itself, a constant or an alias
/// an import names, a module where an import names no more.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Name {
    pub name: String,
    pub id: String,
    /// The kind of the piece it is; none for a constant or an alias, of which the graph holds no piece.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<NodeKind>,
    pub uses: usize,
    pub by: Vec<By>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct By {
    pub block: String,
    pub uses: usize,
}

/// Of the functions a block holds, those another block runs, by a call or by building a class.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Openness {
    pub used: usize,
    pub of: usize,
    pub functions: Vec<String>,
}

/// The entries of one kind a block holds, which the world runs.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Ways {
    pub kind: EntryKind,
    pub labels: Vec<String>,
}

/// A kind of place of the world a block's code touches, with those places.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Kind {
    pub kind: String,
    pub places: Vec<String>,
}

/// What one block uses of another: how often, and by which names.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Line {
    pub from: String,
    pub to: String,
    pub uses: usize,
    pub names: Vec<Crossing>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Crossing {
    pub name: String,
    pub id: String,
    pub uses: usize,
}

/// Blocks that use one another round: no order holds among them.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Cycle {
    pub blocks: Vec<String>,
    /// The lines among them, the thinnest first: the likeliest to run against the flow.
    pub links: Vec<Link>,
}

/// A line of a cycle, with the use that says most of it and where that is written.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Link {
    pub from: String,
    pub to: String,
    pub uses: usize,
    /// The code that uses and what it uses, as Atlas says them.
    pub user: String,
    pub used: String,
    pub file: String,
    pub line: u32,
    /// It has less in it than every other link of the cycle: the likeliest to run against the flow.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub against: bool,
}

// ---------- the quotient ----------

/// The program's own code cut as fine as a block can be, a class and what a module holds beside its classes, and what these
/// pieces use of one another (`Graph::dependences`). Every outline is a quotient of this one.
pub(crate) struct Pieces<'g> {
    /// The nodes of the graph.
    nodes: HashMap<&'g str, &'g Node>,
    /// The names two of its types share.
    shared: Shared,
    /// Each piece by the frames it stands in, the innermost first: the class and those around it, the module's own code
    /// (`pkg$`), the module, and the packages above it.
    frames: Vec<Vec<String>>,
    /// The piece each node of the program's own code stands in.
    at: HashMap<&'g str, usize>,
    uses: BTreeMap<(usize, usize), Vec<Reliance<'g>>>,
}

impl<'g> Pieces<'g> {
    pub(crate) fn of(g: &'g Graph, tests: bool) -> Pieces<'g> {
        let nodes: HashMap<&str, &Node> = g.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        // the class a node stands in within its module: a method written in another module than its class stands in that module
        let class = |n: &'g Node, module: &str| -> Option<&'g str> {
            let mut id = n.id.as_str();
            loop {
                if nodes.get(id).is_some_and(|c| c.kind == NodeKind::Class && c.module == module) {
                    return Some(id);
                }
                id = above(id).filter(|up| up.len() > module.len())?;
            }
        };
        let mut stands: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
        for n in g.own_code(tests).into_values().filter(|n| n.kind == NodeKind::Module || !n.module.is_empty()) {
            let module = if n.kind == NodeKind::Module { n.id.as_str() } else { n.module.as_str() };
            let class = if n.kind == NodeKind::Module { None } else { class(n, module) };
            stands.entry((module, class.unwrap_or(""))).or_default().push(&n.id);
        }
        let up = |id: &'g str, stop: usize| {
            std::iter::successors(Some(id), |id| above(id)).take_while(move |up| up.len() > stop).map(str::to_string)
        };
        let frames = stands.keys().map(|(module, class)| {
            let classes = (!class.is_empty()).then(|| up(class, module.len())).into_iter().flatten();
            classes.chain([format!("{module}$")]).chain(up(module, 0)).collect()
        });
        let frames = frames.collect();
        let at: HashMap<&str, usize> = stands.values().enumerate().flat_map(|(i, ids)| ids.iter().map(move |id| (*id, i))).collect();
        let mut uses: BTreeMap<(usize, usize), Vec<Reliance>> = BTreeMap::new();
        for u in g.dependences(tests) {
            if let (Some(&a), Some(&b)) = (at.get(u.src), at.get(u.dst)) {
                uses.entry((a, b)).or_default().push(u);
            }
        }
        Pieces { nodes, shared: Shared::among(&g.nodes), frames, at, uses }
    }

    /// A piece of the graph as Atlas says it (`model::said`).
    pub(crate) fn said(&self, id: &str) -> String {
        model::said(id, |id| self.nodes.get(id).copied(), &self.shared)
    }

    /// What the use `u` names, as Atlas says it: the piece it uses, or the constant or alias it imports.
    pub(crate) fn used(&self, u: &Reliance<'g>) -> String {
        u.value().map_or_else(|| self.said(u.dst), str::to_string)
    }

    /// The use that says most of what `uses`, a line, stand for, and where it is written: a call says more than a type, and a type
    /// more than an import.
    pub(crate) fn telling(&self, g: &Graph, uses: &[Reliance<'g>]) -> Option<Telling<'g>> {
        let by = *uses.iter().min_by_key(|u| match u.kind {
            EdgeKind::Imports => 2,
            EdgeKind::Takes | EdgeKind::Returns | EdgeKind::Has | EdgeKind::Variant => 1,
            _ => 0,
        })?;
        let user = self.nodes.get(by.src)?;
        let import = |e: &&model::Edge| e.kind == EdgeKind::Imports && e.src == by.src && e.dst == by.dst && e.via.as_deref() == by.via;
        let line = match by.kind {
            EdgeKind::Imports => g.edges.iter().find(import).and_then(|e| e.line),
            _ => user.sites.iter().find(|s| s.to == by.dst).map(|s| s.line),
        };
        let file = Path::new(&user.file).strip_prefix(&g.project_root).map_or_else(|_| user.file.clone(), crate::tree::path_str);
        Some(Telling { by, file, line: line.or(user.span.map(|s| s.0)).unwrap_or(1) })
    }

    /// The functions the uses run, each beside the piece that runs it: a call its function, and building a class the initializer
    /// that fills in its value, its own or a base's.
    fn runs(&self, g: &'g Graph) -> Vec<(usize, &'g str)> {
        let node = |id: &str| self.nodes.get(id).copied();
        let mut bases: HashMap<&str, Vec<&str>> = HashMap::new();
        for e in g.edges.iter().filter(|e| e.kind == EdgeKind::Inherits) {
            bases.entry(&e.src).or_default().push(&e.dst);
        }
        let mut known = HashMap::new();
        let mut run = |u: &Reliance<'g>| match u.kind {
            EdgeKind::Calls => node(u.dst),
            EdgeKind::Instantiates => {
                let order = model::linearization(u.dst, &|c| bases.get(c).cloned().unwrap_or_default(), &mut known);
                model::initializer_along(&order, node).and_then(|f| node(&f))
            }
            _ => None,
        };
        let own = |f: &&Node| is_function(f) && self.at.contains_key(f.id.as_str());
        self.uses
            .iter()
            .flat_map(|((a, _), uses)| uses.iter().map(|u| (*a, u)))
            .filter_map(|(a, u)| Some((a, run(u).filter(own)?.id.as_str())))
            .collect()
    }

    /// The quotient of the uses by `blocks`: a piece stands in the block that names the innermost of its frames.
    pub(crate) fn by<'q>(&'q self, blocks: Vec<&'q Block>) -> Quotient<'q, 'g> {
        let named: HashMap<&str, usize> =
            blocks.iter().enumerate().flat_map(|(i, b)| b.holds.iter().map(move |h| (h.as_str(), i))).collect();
        let home: Vec<Option<usize>> = self.frames.iter().map(|fs| fs.iter().find_map(|f| named.get(f.as_str()).copied())).collect();
        let mut lines: BTreeMap<(usize, usize), Vec<Reliance<'g>>> = BTreeMap::new();
        for ((a, b), uses) in &self.uses {
            if let (Some(a), Some(b)) = (home[*a], home[*b]) {
                if a != b {
                    lines.entry((a, b)).or_default().extend(uses);
                }
            }
        }
        Quotient { pieces: self, blocks, home, lines }
    }
}

/// The use a line is told by, and where it is written, its file from the project's root: a call where its site stands, an import
/// where its statement does, and a type where the function or class that names it is defined.
pub(crate) struct Telling<'g> {
    pub(crate) by: Reliance<'g>,
    pub(crate) file: String,
    pub(crate) line: u32,
}

/// What a use names in the interface of the block it crosses into: a piece of the graph, or a constant or an alias, by the
/// module that writes it and its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Offered<'g> {
    pub(crate) piece: &'g str,
    pub(crate) value: Option<&'g str>,
}

impl Offered<'_> {
    pub(crate) fn id(&self) -> String {
        self.value.map_or_else(|| self.piece.to_string(), |value| format!("{}.{value}", self.piece))
    }
}

/// What an id stands in by its own words: a package for a module, a module for a class, a sum for a variant of it.
fn above(id: &str) -> Option<&str> {
    let (dot, variant) = (id.rfind('.'), id.rfind("::"));
    dot.max(variant).map(|at| &id[..at])
}

/// The quotient of the uses by a set of blocks: the block of each piece, and between two blocks the uses their line stands for.
pub(crate) struct Quotient<'q, 'g> {
    pieces: &'q Pieces<'g>,
    pub(crate) blocks: Vec<&'q Block>,
    home: Vec<Option<usize>>,
    lines: BTreeMap<(usize, usize), Vec<Reliance<'g>>>,
}

/// Blocks in a cycle and the lines among them, the thinnest first.
pub(crate) struct Round<'q, 'g> {
    pub(crate) blocks: Vec<usize>,
    pub(crate) links: Vec<(usize, usize, &'q [Reliance<'g>])>,
}

impl<'q, 'g> Round<'q, 'g> {
    /// The link likeliest to run against the flow: the one with less in it than every other.
    pub(crate) fn against(&self) -> Option<(usize, usize, &'q [Reliance<'g>])> {
        let (thinnest, rest) = self.links.split_first()?;
        rest.iter().all(|(_, _, uses)| uses.len() > thinnest.2.len()).then_some(*thinnest)
    }
}

impl<'g> Quotient<'_, 'g> {
    /// The block a piece of the program stands in, by its place among `blocks`.
    pub(crate) fn home(&self, id: &str) -> Option<usize> {
        self.home[*self.pieces.at.get(id)?]
    }

    /// What the use `u` names of the block it crosses into, which offers only what it holds: a method is named by its class where
    /// the block holds that class, and by itself where its class stands in another.
    pub(crate) fn offered(&self, u: &Reliance<'g>) -> Offered<'g> {
        if u.value().is_some() {
            return Offered { piece: u.dst, value: u.value() };
        }
        let class = self.pieces.nodes.get(u.dst).and_then(|n| n.cls.as_deref()).filter(|c| self.home(c) == self.home(u.dst));
        Offered { piece: class.unwrap_or(u.dst), value: None }
    }

    /// A name of an interface as Atlas says it.
    pub(crate) fn said(&self, o: &Offered<'g>) -> String {
        o.value.map_or_else(|| self.pieces.said(o.piece), str::to_string)
    }

    /// The cycles among the blocks but `border`, each named in the order of its blocks' ids: where the blocks have no order.
    pub(crate) fn cycles(&self, border: Option<usize>) -> Vec<Round<'_, 'g>> {
        let id = |b: usize| &self.blocks[b].holds;
        let inner = |a: usize, b: usize| Some(a) != border && Some(b) != border;
        let mut next: Vec<Vec<usize>> = vec![vec![]; self.blocks.len()];
        for &(a, b) in self.lines.keys().filter(|(a, b)| inner(*a, *b)) {
            next[a].push(b);
        }
        let mut out: Vec<Round> = vec![];
        for mut blocks in strongly_connected(&next).into_iter().filter(|c| c.len() > 1) {
            blocks.sort_by_key(|b| id(*b));
            let mut links: Vec<(usize, usize, &[Reliance])> = self
                .lines
                .iter()
                .filter(|((a, b), _)| blocks.contains(a) && blocks.contains(b))
                .map(|((a, b), uses)| (*a, *b, uses.as_slice()))
                .collect();
            links.sort_by_key(|(a, b, uses)| (uses.len(), id(*a), id(*b)));
            out.push(Round { blocks, links });
        }
        out.sort_by_key(|c| id(c.blocks[0]));
        out
    }
}

/// The strongly connected components of a graph of `next.len()` nodes (Tarjan).
fn strongly_connected(next: &[Vec<usize>]) -> Vec<Vec<usize>> {
    struct Walk<'n> {
        next: &'n [Vec<usize>],
        index: Vec<Option<usize>>,
        low: Vec<usize>,
        stack: Vec<usize>,
        seen: usize,
        out: Vec<Vec<usize>>,
    }
    impl Walk<'_> {
        fn visit(&mut self, v: usize) {
            self.index[v] = Some(self.seen);
            self.low[v] = self.seen;
            self.seen += 1;
            self.stack.push(v);
            for &w in &self.next[v] {
                match self.index[w] {
                    None => {
                        self.visit(w);
                        self.low[v] = self.low[v].min(self.low[w]);
                    }
                    Some(i) if self.stack.contains(&w) => self.low[v] = self.low[v].min(i),
                    Some(_) => {}
                }
            }
            if self.index[v] == Some(self.low[v]) {
                let from = self.stack.iter().position(|w| *w == v).unwrap_or(0);
                self.out.push(self.stack.split_off(from));
            }
        }
    }
    let n = next.len();
    let mut walk = Walk { next, index: vec![None; n], low: vec![0; n], stack: vec![], seen: 0, out: vec![] };
    for v in 0..n {
        if walk.index[v].is_none() {
            walk.visit(v);
        }
    }
    walk.out
}

// ---------- the answer ----------

impl Outline {
    pub fn of(g: &Graph, asked: &Blocks) -> Outline {
        let pieces = Pieces::of(g, asked.tests);
        let border = asked.rest.as_ref().map(|_| 0);
        let q = pieces.by(asked.rest.iter().chain(&asked.blocks).collect());
        let node = |id: &str| pieces.nodes.get(id).copied();
        let name = |b: usize| q.blocks[b].name.clone();

        // what each use names in the block it crosses into
        let mut offers: Vec<BTreeMap<Offered, BTreeMap<usize, usize>>> = vec![BTreeMap::new(); q.blocks.len()];
        for ((a, b), uses) in &q.lines {
            for u in uses {
                *offers[*b].entry(q.offered(u)).or_default().entry(*a).or_default() += 1;
            }
        }

        // the functions of each block that another block runs
        let mut runs: Vec<BTreeSet<&str>> = vec![BTreeSet::new(); q.blocks.len()];
        for (a, f) in pieces.runs(g) {
            if let (Some(a), Some(b)) = (q.home[a], q.home(f)) {
                if a != b {
                    runs[b].insert(f);
                }
            }
        }

        // what each block holds
        let mut held: Vec<Vec<&Node>> = vec![vec![]; q.blocks.len()];
        for n in &g.nodes {
            if let Some(b) = q.home(&n.id) {
                held[b].push(n);
            }
        }
        let outlined = |b: usize| {
            let mut interface: Vec<Name> = offers[b]
                .iter()
                .map(|(o, by)| Name {
                    name: q.said(o),
                    id: o.id(),
                    kind: node(o.piece).map(|n| n.kind).filter(|_| o.value.is_none()),
                    uses: by.values().sum(),
                    by: by.iter().map(|(a, uses)| By { block: name(*a), uses: *uses }).collect(),
                })
                .collect();
            interface.sort_by(|x, y| y.uses.cmp(&x.uses).then_with(|| x.name.cmp(&y.name)).then_with(|| x.id.cmp(&y.id)));
            Outlined {
                name: name(b),
                holds: q.blocks[b].holds.clone(),
                rest: border == Some(b),
                doc: match q.blocks[b].holds.as_slice() {
                    [one] => node(one.trim_end_matches('$')).map_or(String::new(), |n| n.doc.clone()),
                    _ => String::new(),
                },
                interface,
                open: Openness {
                    used: runs[b].len(),
                    of: held[b].iter().filter(|n| is_function(n)).count(),
                    functions: runs[b].iter().map(|f| f.to_string()).collect(),
                },
                entries: entries(&held[b]),
                touches: touches(&held[b]),
            }
        };

        let rounds = q.cycles(border);
        let layers = q.layers(&rounds, border);
        let order: Vec<usize> = border.into_iter().chain(layers.iter().flatten().copied()).collect();
        let place = |b: usize| order.iter().position(|x| *x == b);
        let mut lines: Vec<(usize, usize)> = q.lines.keys().copied().collect();
        lines.sort_by_key(|(a, b)| (place(*a), place(*b)));
        let crossing = |a: usize, b: usize| {
            let mut names: Vec<Crossing> =
                offers[b].iter().filter_map(|(o, by)| Some(Crossing { name: q.said(o), id: o.id(), uses: *by.get(&a)? })).collect();
            names.sort_by(|x, y| y.uses.cmp(&x.uses).then_with(|| x.name.cmp(&y.name)).then_with(|| x.id.cmp(&y.id)));
            names
        };
        Outline {
            program: g.root.clone(),
            of: asked.of.clone(),
            blocks: order.iter().map(|b| outlined(*b)).collect(),
            lines: lines
                .iter()
                .map(|&(a, b)| Line { from: name(a), to: name(b), uses: q.lines[&(a, b)].len(), names: crossing(a, b) })
                .collect(),
            layers: layers.iter().map(|l| l.iter().map(|b| name(*b)).collect()).collect(),
            cycles: rounds
                .iter()
                .map(|r| {
                    let against = r.against().map(|(a, b, _)| (a, b));
                    let link = |&(a, b, uses): &(usize, usize, &[Reliance])| {
                        let Telling { by, file, line } = pieces.telling(g, uses)?;
                        Some(Link {
                            from: name(a),
                            to: name(b),
                            uses: uses.len(),
                            user: pieces.said(by.src),
                            used: pieces.used(&by),
                            file,
                            line,
                            against: against == Some((a, b)),
                        })
                    };
                    Cycle { blocks: r.blocks.iter().map(|b| name(*b)).collect(), links: r.links.iter().filter_map(link).collect() }
                })
                .collect(),
        }
    }
}

impl Quotient<'_, '_> {
    /// The blocks but `border` by their layer: a block stands one below the lowest block that uses it, and the blocks of a
    /// cycle (`rounds`), which are one in the order, side by side in one layer. In a layer, the blocks as they are given.
    fn layers(&self, rounds: &[Round], border: Option<usize>) -> Vec<Vec<usize>> {
        let one = |b: usize| rounds.iter().find(|r| r.blocks.contains(&b)).map_or(b, |r| r.blocks[0]);
        let blocks: Vec<usize> = (0..self.blocks.len()).filter(|b| Some(*b) != border).collect();
        let above: BTreeSet<(usize, usize)> = self
            .lines
            .keys()
            .filter(|(a, b)| Some(*a) != border && Some(*b) != border)
            .map(|(a, b)| (one(*a), one(*b)))
            .filter(|(a, b)| a != b)
            .collect();
        // the longest way down to each block: no way is longer than there are blocks, since the quotient by its cycles has none
        let mut depth: BTreeMap<usize, usize> = blocks.iter().map(|b| (one(*b), 0)).collect();
        for _ in &blocks {
            for (a, b) in &above {
                let below = depth[a] + 1;
                depth.entry(*b).and_modify(|d| *d = below.max(*d));
            }
        }
        let mut out: Vec<Vec<usize>> = vec![vec![]; depth.values().max().map_or(0, |d| d + 1)];
        for b in blocks {
            match rounds.iter().find(|r| r.blocks.contains(&b)) {
                Some(_) if out[depth[&one(b)]].contains(&b) => {}
                Some(r) => out[depth[&one(b)]].extend(&r.blocks),
                None => out[depth[&b]].push(b),
            }
        }
        out
    }
}

fn is_function(n: &Node) -> bool {
    matches!(n.kind, NodeKind::Function | NodeKind::Method)
}

/// The entries among `held`, by kind. A class whose instance runs, sketch code that is not built and a test are ways into a
/// picture, which the world does not run.
fn entries(held: &[&Node]) -> Vec<Ways> {
    let mut out: Vec<Ways> = vec![];
    for e in held.iter().filter_map(|n| n.entry.as_ref()) {
        if matches!(e.kind, EntryKind::Class | EntryKind::Prophecy | EntryKind::Test) {
            continue;
        }
        match out.iter_mut().find(|w| w.kind == e.kind) {
            Some(w) => w.labels.push(e.label.clone()),
            None => out.push(Ways { kind: e.kind, labels: vec![e.label.clone()] }),
        }
    }
    out
}

/// The places of the world `held` touches, by their kind, the kind touched most first.
fn touches(held: &[&Node]) -> Vec<Kind> {
    let mut by: BTreeMap<String, (usize, BTreeSet<String>)> = BTreeMap::new();
    for at in held.iter().flat_map(|n| &n.touches).map(|t| t.drawn()).filter(|at| !at.test) {
        let (times, places) = by.entry(at.place.kind().to_string()).or_default();
        *times += 1;
        places.insert(at.place.label);
    }
    let mut out: Vec<(usize, Kind)> =
        by.into_iter().map(|(kind, (times, places))| (times, Kind { kind, places: places.into_iter().collect() })).collect();
    out.sort_by_key(|(times, _)| std::cmp::Reverse(*times));
    out.into_iter().map(|(_, k)| k).collect()
}

// ---------- the answer as text, and as a diagram ----------

/// How many names a block's interface says, the rest of them as a count.
const NAMES: usize = 5;
/// Where the words of a line about a block start, after what the line says.
const WORDS: usize = 11;
/// How many links of a cycle are said, the thinnest first.
const LINKS: usize = 4;

impl Outline {
    /// The outline as text a person reads at a glance: the blocks as they stand above one another, the cycles among them, and
    /// each block with what it is for, what it offers, how much of it is used from outside, what starts in it, what it touches
    /// and what it uses.
    pub fn text(&self, look: &Look) -> String {
        let title = if self.of.is_empty() { &self.program } else { &self.of };
        let inner = self.blocks.iter().filter(|b| !b.rest).count();
        let plural = if inner == 1 { "" } else { "s" };
        let inside = |l: &&Line| self.blocks.iter().all(|b| !b.rest || (b.name != l.from && b.name != l.to));
        let order = match (self.lines.iter().any(|l| inside(&l)), self.cycles.is_empty(), self.layers.len()) {
            (false, ..) if inner > 1 => "None uses another.",
            (false, ..) => "",
            (_, true, _) => "Each uses only what stands below it.",
            (_, _, 1) => "They use one another (⇄), so none stands above another.",
            _ => "Each uses only what stands below it, but for those that use one another (⇄).",
        };
        let mut out = format!("{} · {inner} block{plural}\n", look.paint(Ink::Part, title));
        out += &format!("{}\n", look.wrapped(Ink::Quiet, format!("{order} A number counts uses.").trim(), 0, 0));
        if self.layers.len() > 1 || !self.cycles.is_empty() {
            out += "\n";
            for layer in &self.layers {
                out += &format!("  {}\n", look.wrapped(Ink::Text, &self.beside(layer), 2, 4));
            }
        }
        for c in &self.cycles {
            let link = |l: &Link| format!("{} → {} {}", l.from, l.to, l.uses);
            let width = c.links.iter().take(LINKS).map(|l| link(l).chars().count()).max().unwrap_or(0);
            let without = if c.blocks.len() == 2 { "neither can be read without the other" } else { "none can be read without the others" };
            let round = format!("{} use one another: {without}. The thinnest link first:", listed(&c.blocks));
            out += &format!("\n{}\n", look.wrapped(Ink::Text, &round, 0, 0));
            for l in c.links.iter().take(LINKS) {
                let at = look.paint(Ink::At, &format!("{}:{}", l.file, l.line));
                let shown = look.paint(if l.against { Ink::Ask } else { Ink::Text }, &format!("{:<width$}", link(l)));
                out += &format!("  {shown}  {} {at}\n", look.paint(Ink::Evidence, &format!("{} → {},", l.user, l.used)));
            }
            if c.links.len() > LINKS {
                out += &format!("  + {}\n", c.links.len() - LINKS);
            }
        }
        for b in &self.blocks {
            out += &format!("\n{}", look.paint(Ink::Part, &b.name));
            let about = if b.rest { few(b.holds.iter().map(|h| last_name(h)).collect(), 12) } else { b.about() };
            if !about.is_empty() {
                out += &format!(" · {}", look.wrapped(Ink::Text, &about, b.name.chars().count() + 3, 2));
            }
            out += "\n";
            for (what, words) in self.lines_about(b) {
                let what = look.paint(Ink::Quiet, &format!("{what:<width$}", width = WORDS - 2));
                out += &format!("  {what}{}\n", look.wrapped(Ink::Text, &words, WORDS, WORDS));
            }
        }
        out
    }

    /// The blocks of a layer beside one another, those of a cycle joined.
    fn beside(&self, layer: &[String]) -> String {
        let mut said: Vec<String> = vec![];
        for b in layer {
            match self.cycles.iter().find(|c| c.blocks.contains(b)) {
                Some(c) if c.blocks[0] == *b => said.push(c.blocks.join(" ⇄ ")),
                Some(_) => {}
                None => said.push(b.clone()),
            }
        }
        said.join(", ")
    }

    /// What there is to say of a block, line by line; of the rest of the program, what it uses.
    fn lines_about(&self, b: &Outlined) -> Vec<(&'static str, String)> {
        let joined = |words: Vec<String>| words.join(", ");
        let mut uses: Vec<&Line> = self.lines.iter().filter(|l| l.from == b.name).collect();
        uses.sort_by_key(|l| std::cmp::Reverse(l.uses));
        let uses = joined(uses.iter().map(|l| format!("{} {}", l.to, l.uses)).collect());
        let own = || {
            vec![
                ("offers", few(b.interface.iter().map(|n| format!("{} {}", n.said(), n.uses)).collect(), NAMES)),
                ("used", b.open.said()),
                ("entries", joined(b.entries.iter().map(Ways::said).collect())),
                ("touches", joined(b.touches.iter().map(Kind::said).collect())),
            ]
        };
        let mut out = if b.rest { vec![] } else { own() };
        out.push(("uses", uses));
        out.retain(|(_, words)| !words.is_empty());
        out
    }

    /// The outline as a Mermaid flowchart: each block with the names it offers and how much of it is used from outside, each line
    /// with how often, and a link that runs against the flow in red.
    pub fn mermaid(&self) -> String {
        let id = |name: &str| self.blocks.iter().position(|b| b.name == name).unwrap_or_default();
        let plain = |s: &str| s.replace('#', "#35;").replace('"', "#quot;").replace('<', "#lt;").replace('>', "#gt;");
        let mut out = "flowchart TD\n".to_string();
        for (i, b) in self.blocks.iter().enumerate() {
            let names = if b.rest { b.holds.iter().map(|h| last_name(h)).collect() } else { b.interface.iter().map(Name::said).collect() };
            let entries = b.entries.iter().map(Ways::said).collect::<Vec<_>>().join(", ");
            let used = Some(b.open.said()).filter(|said| !said.is_empty()).map_or(String::new(), |said| format!("used: {said}"));
            let about = if b.rest { vec![few(names, NAMES)] } else { vec![few(names, NAMES), used, entries] };
            let about: String = about.iter().filter(|l| !l.is_empty()).map(|l| format!("<br/>{}", plain(l))).collect();
            out += &format!("  b{i}[\"<b>{}</b>{about}\"]\n", plain(&b.name));
        }
        for l in &self.lines {
            out += &format!("  b{} -->|{}| b{}\n", id(&l.from), l.uses, id(&l.to));
        }
        for l in self.cycles.iter().flat_map(|c| &c.links).filter(|l| l.against) {
            let at = self.lines.iter().position(|x| x.from == l.from && x.to == l.to).unwrap_or_default();
            out += &format!("  linkStyle {at} stroke:#c8381c,stroke-width:3px,color:#c8381c\n");
        }
        for (i, _) in self.blocks.iter().enumerate().filter(|(_, b)| b.rest) {
            out += &format!("  style b{i} stroke-dasharray:5 5\n");
        }
        out
    }
}

/// The first `most` of `names`, and how many more there are; one more is said as itself.
fn few(names: Vec<String>, most: usize) -> String {
    match names.len().saturating_sub(most) {
        0 | 1 => names.join(", "),
        more => format!("{}, + {more}", names[..most].join(", ")),
    }
}

/// `a, b and c`.
fn listed(names: &[String]) -> String {
    match names {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

impl Outlined {
    /// What its author wrote it is for; `…` where the line stops in the middle of a sentence, which a line as long as its file is
    /// wide does.
    fn about(&self) -> String {
        const WIDE: usize = 60;
        let ends = self.doc.ends_with(['.', '!', '?']) || self.doc.chars().count() < WIDE;
        format!("{}{}", self.doc, if ends { "" } else { " …" })
    }
}

impl Name {
    /// The name, and that it is a module where it is one: what is used of it has no name in the graph.
    fn said(&self) -> String {
        format!("{}{}", self.name, if self.kind == Some(NodeKind::Module) { " (module)" } else { "" })
    }
}

impl Openness {
    fn said(&self) -> String {
        match self.of {
            0 => String::new(),
            of => format!("{} of {of} function{} from outside", self.used, if of == 1 { "" } else { "s" }),
        }
    }
}

impl Ways {
    /// How many entries of the kind there are, in words.
    fn said(&self) -> String {
        let n = self.labels.len();
        let (one, many) = match self.kind {
            EntryKind::Make => ("make target", "make targets"),
            EntryKind::Cli => ("command", "commands"),
            EntryKind::Script => ("script", "scripts"),
            EntryKind::Route => ("route", "routes"),
            EntryKind::Mcp => ("MCP tool", "MCP tools"),
            EntryKind::Notebook => ("notebook", "notebooks"),
            _ => ("exported name", "exported names"),
        };
        format!("{n} {}", if n == 1 { one } else { many })
    }
}

impl Kind {
    /// The kind, with the place where it is one: `Process(gh)`.
    fn said(&self) -> String {
        match self.places.as_slice() {
            [one] if one.starts_with(&self.kind) => one.clone(),
            [one] => format!("{}({one})", self.kind),
            _ => self.kind.clone(),
        }
    }
}

// ---------- the blocks a program has ----------

/// The blocks a program has already: its parts, the top level of each, what stands in each package, and the classes of a
/// module beside the module's own code.
pub struct Hierarchy<'g> {
    g: &'g Graph,
    units: Units,
    /// The modules of the program's own, each with its part.
    modules: Vec<(&'g Node, String)>,
}

/// The last name of an id, and `pkg$` as the package itself.
pub(crate) fn last_name(id: &str) -> String {
    ends(id).swap_remove(0)
}

/// Whether the id `inner` stands in `id` or is it: a package holds its own code and what is below it.
fn stands_in(inner: &str, id: &str) -> bool {
    inner.strip_prefix(id).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '$']))
}

/// The blocks that hold one id each, named by it.
fn blocks<'i>(ids: impl IntoIterator<Item = &'i String>) -> Vec<Block> {
    ids.into_iter().map(|id| Block { name: id.clone(), holds: vec![id.clone()] }).collect()
}

impl<'g> Hierarchy<'g> {
    pub fn of(g: &'g Graph) -> Hierarchy<'g> {
        let units = flow::units(g);
        let first = units.tops.first().map_or("", |(part, _)| part.as_str());
        let part = |n: &Node| if n.part.is_empty() { first.to_string() } else { n.part.clone() };
        let modules = g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library).map(|n| (n, part(n))).collect();
        Hierarchy { g, units, modules }
    }

    /// Every level the picture draws: the parts beside one another, the top level of each part, and what stands in each
    /// package.
    pub fn levels(&self) -> Vec<Blocks> {
        let level = |of: &str, held: Vec<Block>| Blocks::new(of, held, vec![], false);
        let parts = (self.units.tops.len() > 1).then(|| level("", self.parts()));
        let tops = self.units.tops.iter().map(|(part, tops)| level(part, blocks(tops)));
        let kids = self.units.kids.iter().map(|(u, kids)| level(u, blocks(kids)));
        parts.into_iter().chain(tops).chain(kids).collect()
    }

    /// The parts of the program, each as a block.
    fn parts(&self) -> Vec<Block> {
        self.units.tops.iter().map(|(part, _)| self.part(part)).collect()
    }

    /// A part as a block: it holds the outermost packages and modules of its code, which no other part holds.
    fn part(&self, id: &str) -> Block {
        let theirs = self.modules.iter().filter(|(_, part)| part == id);
        let heads: BTreeSet<&str> = theirs.map(|(n, _)| n.id.split('.').next().unwrap_or(&n.id)).collect();
        Block { name: id.to_string(), holds: heads.into_iter().map(str::to_string).collect() }
    }

    /// Whether what stands in `id` counts: a module that is no test, or any module where `tests` are asked for. A class counts as
    /// its module does.
    fn counts(&self, id: &str, tests: bool) -> bool {
        let class = self.g.node(id).filter(|n| n.kind == NodeKind::Class);
        let own = class.map(|n| n.module.as_str()).or_else(|| id.strip_suffix('$'));
        self.modules.iter().any(|(n, _)| (tests || !n.test) && own.map_or_else(|| stands_in(&n.id, id), |own| own == n.id))
    }

    /// The outermost level: the parts of a program of several, else the top level of its one part. A block of test code alone
    /// is a way in, and stands outside it.
    pub fn top(&self) -> Blocks {
        let (of, mut held) = match self.units.tops.as_slice() {
            [(part, tops)] => (part.as_str(), blocks(tops)),
            _ => ("", self.parts()),
        };
        held.retain(|b| b.holds.iter().any(|id| self.counts(id, false)));
        Blocks::new(of, held, vec![], false)
    }

    /// The blocks inside the block `name`, a part, a package or a module, by its id or by a name no other block has, with the
    /// rest of the program around them.
    pub fn inside(&self, name: &str) -> Result<Blocks, String> {
        let id = self.find(name)?;
        Ok(self.around(&id, self.opened(&id)))
    }

    /// The blocks a folder holds, by whether a file lies in it: the coarsest wholly inside it, and what is in it where that
    /// is one; the outermost level where the folder holds all of the program or none of it.
    pub fn folder(&self, lies: &dyn Fn(&str) -> bool) -> Blocks {
        let held = Starts::of(self.g).held(lies);
        match held.as_slice() {
            [] => self.top(),
            [(part, ids, whole)] if *whole || ids.is_empty() => match self.units.tops.len() {
                1 => self.top(),
                _ => self.around(part, self.opened(part)),
            },
            [(_, ids, _)] => match ids.as_slice() {
                [one] => self.around(one, self.opened(one)),
                _ => self.around(&common(ids), blocks(ids)),
            },
            parts => {
                let whole = |(part, ids, whole): &(String, Vec<String>, bool)| {
                    if *whole {
                        vec![self.part(part)]
                    } else {
                        blocks(ids)
                    }
                };
                let around = self.around("", parts.iter().flat_map(whole).collect());
                if around.rest.is_none() {
                    self.top()
                } else {
                    around
                }
            }
        }
    }

    /// What stands in the block `id`: the level of a part, the blocks of a package, or the classes of a module beside the
    /// module's own code.
    fn opened(&self, id: &str) -> Vec<Block> {
        if self.units.tops.len() > 1 {
            if let Some((_, tops)) = self.units.tops.iter().find(|(part, _)| part == id) {
                return blocks(tops);
            }
        }
        if let Some(kids) = self.units.kids.get(id) {
            return blocks(kids);
        }
        // a package the picture passes through: the blocks of the levels that stand in it, the outermost first
        let below: Vec<&String> = self.units.tops.iter().flat_map(|(_, tops)| tops).filter(|u| stands_in(u, id) && *u != id).collect();
        if !below.is_empty() && !id.ends_with('$') {
            return blocks(below);
        }
        let module = id.trim_end_matches('$');
        let class = |n: &&Node| n.kind == NodeKind::Class && !n.library && n.module == module;
        let outer = |n: &&Node| above(&n.id) == Some(module);
        blocks(self.g.nodes.iter().filter(class).filter(outer).map(|n| &n.id).chain([&format!("{module}$")]))
    }

    /// `held` as the blocks of the place `of`, the rest of the program as one block around them, and test code left out but for a
    /// place that holds no other.
    fn around(&self, of: &str, mut held: Vec<Block>) -> Blocks {
        let ids: Vec<String> = held.iter().flat_map(|b| &b.holds).cloned().collect();
        let tests = !ids.iter().any(|id| self.counts(id, false));
        held.retain(|b| b.holds.iter().any(|id| self.counts(id, tests)));
        let mut rest: Vec<String> = vec![];
        // a unit apart from the blocks: none of them stands in it, and it stands in none
        let untouched = |u: &str| !ids.iter().any(|id| stands_in(id, u));
        let inside = |u: &str| ids.iter().any(|id| stands_in(u, id));
        for (part, tops) in &self.units.tops {
            let block = self.part(part);
            if self.units.tops.len() > 1 && block.holds.iter().all(|h| untouched(h)) {
                rest.extend(block.holds);
                continue;
            }
            let mut open: Vec<&String> = tops.iter().rev().collect();
            while let Some(u) = open.pop() {
                if inside(u) {
                    continue;
                }
                if untouched(u) {
                    rest.push(u.clone());
                } else {
                    open.extend(self.units.kids.get(u).into_iter().flatten().rev());
                }
            }
        }
        rest.retain(|u| self.counts(u, tests));
        Blocks::new(of, held, rest, tests)
    }

    /// The block `name` stands for: the id it is, else the one block that goes by it. A name no block has, or two have, is
    /// refused with the names there are.
    fn find(&self, name: &str) -> Result<String, String> {
        let units: BTreeSet<&str> = self
            .units
            .tops
            .iter()
            .flat_map(|(part, tops)| std::iter::once(part).chain(tops))
            .chain(self.units.kids.values().flatten())
            .map(String::as_str)
            .collect();
        // a module is a package or a block, and a package the picture passes through is found by its module
        let known: BTreeSet<&str> = units.iter().copied().chain(self.modules.iter().map(|(n, _)| n.id.as_str())).collect();
        if known.contains(name) {
            return Ok(name.to_string());
        }
        let ends = format!(".{name}");
        let mut by_name: Vec<&str> = units.iter().copied().filter(|id| last_name(id) == name || id.ends_with(&ends)).collect();
        // test code stands outside an outline that does not ask for it, so its blocks give way to the program's
        if by_name.iter().any(|id| self.counts(id, false)) {
            by_name.retain(|id| self.counts(id, false));
        }
        match by_name.as_slice() {
            [one] => Ok(one.to_string()),
            [] => {
                let top: Vec<String> = self.top().blocks.into_iter().map(|b| b.name).collect();
                let more: BTreeSet<String> =
                    units.iter().filter(|id| self.counts(id, false)).map(|id| last_name(id)).filter(|n| !top.contains(n)).collect();
                let inside = match more.len() {
                    0 => String::new(),
                    n if n > 40 => {
                        format!(", and in them {}, … ({} more)", more.iter().take(40).cloned().collect::<Vec<_>>().join(", "), n - 40)
                    }
                    _ => format!(", and in them {}", more.into_iter().collect::<Vec<_>>().join(", ")),
                };
                Err(format!("No block `{name}` in {}. Its blocks are {}{inside}.", self.g.root, top.join(", ")))
            }
            several => {
                let ids: Vec<String> = several.iter().map(|id| format!("`{id}`")).collect();
                Err(format!("`{name}` names {} blocks of {}: {}. Ask for one by its id.", several.len(), self.g.root, ids.join(", ")))
            }
        }
    }
}

/// The package all of `ids` stand in, empty where there is none.
fn common(ids: &[String]) -> String {
    let up = |id: &String| {
        id.strip_suffix('$').map(str::to_string).or_else(|| id.rsplit_once('.').map(|(up, _)| up.to_string())).unwrap_or_default()
    };
    let first = ids.first().map(up).unwrap_or_default();
    if ids.iter().all(|id| up(id) == first) {
        first
    } else {
        String::new()
    }
}
