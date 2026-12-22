//! The steps of a body as a string diagram: each call is an arrow, and the values between them
//! are its wires. Composition is call order, and `f(g(x))` is `f ∘ g`: what the inner call gives
//! is an input of the outer one, and what the inner call is handed is its own input, never the
//! outer call's.
//!
//! The readers record each call with where it is written and each value it is handed with where
//! that is written; what follows is the same in every language.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use indexmap::IndexMap;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Serialize;

use crate::model::{Both, Db, Dir, Edge, EdgeKind, Graph, Held, Leaves, Node, NodeKind, Site, Touch, World};

/// Wire the steps of every body: a call written inside another call hands it its result, under
/// the name the body gives it or, without one, under the step's own (`#n`, counted in its body);
/// a library's operation that only turns a value of one type into a value of the same type is an
/// identity, and the value it names is the one the step before it makes.
///
/// The name a step gives its result is a fact of its body alone, as every fact of the body's own
/// arrow is: the bodies read beside it, and the order they are read in, name none of its values.
/// The name is unique within its body, and the graph never relates two bodies' values by it: a
/// value no name holds goes only to the step written around the one that makes it.
pub fn wire(nodes: &mut IndexMap<String, Node>, edges: &[Edge]) {
    let gives_class = classes_given(nodes, edges);
    for id in nodes.keys().cloned().collect::<Vec<_>>() {
        let mut sites = std::mem::take(&mut nodes[&id].sites);
        nest(&mut sites, &gives_class);
        drop_identities(&mut sites);
        nodes[&id].sites = sites;
    }
}

/// The class a step gives when the body does not name its result: the class a constructor builds,
/// or the class a function's signature returns.
fn classes_given(nodes: &IndexMap<String, Node>, edges: &[Edge]) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    for e in edges.iter().filter(|e| e.kind == EdgeKind::Returns) {
        if nodes.get(&e.dst).map_or(false, |n| matches!(n.kind, NodeKind::Class | NodeKind::External)) {
            out.entry(e.src.clone()).or_insert_with(|| e.dst.clone());
        }
    }
    for n in nodes.values().filter(|n| n.kind == NodeKind::Class) {
        out.insert(n.id.clone(), n.id.clone());
    }
    out
}

fn inside(inner: (u32, u32), outer: (u32, u32)) -> bool {
    inner != outer && outer.0 <= inner.0 && inner.1 <= outer.1
}

fn written(s: &Site) -> bool {
    s.span != (0, 0)
}

/// Each step written inside another hands it its result; the outer step is no longer handed what
/// the inner one is. A result without a name is named by its step: `#n` for the `n`th step of the
/// body written inside another.
fn nest(sites: &mut [Site], gives_class: &HashMap<String, String>) {
    let mut next = 0;
    // the call each step is written in: the smallest other step around it
    let around: Vec<Option<usize>> = (0..sites.len())
        .map(|i| {
            (0..sites.len())
                .filter(|&j| j != i && written(&sites[i]) && written(&sites[j]) && inside(sites[i].span, sites[j].span))
                .min_by_key(|&j| sites[j].span.1 - sites[j].span.0)
        })
        .collect();
    for i in 0..sites.len() {
        let Some(outer) = around[i] else { continue };
        // the result without a name is named by its step
        let name = format!("#{next}");
        next += 1;
        let s = &mut sites[i];
        if !s.gives.iter().any(|g| !g.name.is_empty()) {
            if s.gives.is_empty() {
                let ty = if s.to.is_empty() { String::new() } else { gives_class.get(&s.to).cloned().unwrap_or_default() };
                s.gives.push(Held::new(ty, name.clone()));
            }
            for g in s.gives.iter_mut() {
                g.name = name.clone();
            }
        }
        let made: Vec<Held> = s.gives.clone();
        let o = &mut sites[outer];
        for h in made {
            if !o.hands.contains(&h) {
                o.hands.push(h);
            }
        }
    }
    // what a step written inside another is handed is that step's, not the outer one's
    for j in 0..sites.len() {
        let inner: Vec<(u32, u32)> = (0..sites.len())
            .filter(|&i| i != j && written(&sites[i]) && written(&sites[j]) && inside(sites[i].span, sites[j].span))
            .map(|i| sites[i].span)
            .collect();
        if inner.is_empty() {
            continue;
        }
        sites[j].hands.retain(|h| h.at == 0 || !inner.iter().any(|(a, b)| *a <= h.at && h.at < *b));
    }
}

/// A library's operation handed one value and giving a value of the same type, the result of the
/// step it is written on (`option.ok_or_else(..)`, `lang = detect(opts).unwrap()`), is an identity: the
/// arrow is not drawn, and the step before it gives what it names. One handed a value the body named
/// before it makes that value anew (`board = copy.copy(board)`), and a call that changes what it is
/// called on is none, even where the graph follows nothing else it is handed.
fn drop_identities(sites: &mut Vec<Site>) {
    let mut gone = vec![];
    for b in 0..sites.len() {
        let s = &sites[b];
        let ([h], [g]) = (s.hands.as_slice(), s.gives.as_slice()) else { continue };
        let maker = sites.iter().position(|x| x.gives.contains(h));
        let chained = h.name.starts_with('#') || (h.name == g.name && maker.is_some_and(|m| m != b && inside(sites[m].span, s.span)));
        if !s.to.is_empty() || s.changes || g.ty.is_empty() || g.ty != h.ty || !chained {
            continue;
        }
        let (h, g) = (h.clone(), g.clone());
        if let Some(maker) = maker {
            for x in sites[maker].gives.iter_mut().filter(|x| **x == h) {
                *x = g.clone();
            }
        }
        gone.push(b);
    }
    for b in gone.into_iter().rev() {
        sites.remove(b);
    }
}

/// The image of the effect functor: what every step runs, what every function takes and gives as
/// types, how the types group, and where each touch is drawn. The agent and the page read routes
/// from it alike.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Flow {
    pub bodies: BTreeMap<String, Body>,
    pub arrows: BTreeMap<String, Arrow>,
    pub types: crate::families::Families,
    pub units: Units,
    /// For each node with touches, where each of them is drawn: its touches in order, then its
    /// calls as read (`instead`).
    pub drawn: BTreeMap<String, Vec<Where>>,
    /// The order of the program's places on the disk (`lies_in`): each file or folder a touch rests in, to the
    /// folders and patterns other touches rest in that hold it, from the top. A place lies in the folder a listing
    /// reads where it is made or written below it, so two routes meet on the disk where a place one writes is, or lies
    /// in, a place the other reads. It is a quotient of the places, as a directory is of its files: each place keeps
    /// its own term.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub lies_in: BTreeMap<String, Vec<String>>,
}

/// The flow of a graph.
pub fn of(g: &Graph) -> Flow {
    let drawn: BTreeMap<String, Vec<Where>> = g
        .nodes
        .iter()
        .filter(|n| !n.touches.is_empty() || !n.instead.is_empty())
        .map(|n| (n.id.clone(), n.touches.iter().chain(&n.instead).map(Touch::drawn).collect()))
        .collect();
    let lies_in = order(&drawn);
    Flow { bodies: bodies(g), arrows: arrows(g), types: crate::families::families(g), units: units(g), drawn, lies_in }
}

/// The order of the places `drawn` rests in on the disk (`Flow::lies_in`), by their ids.
fn order(drawn: &BTreeMap<String, Vec<Where>>) -> BTreeMap<String, Vec<String>> {
    let files: BTreeSet<&str> = drawn.values().flatten().map(|w| w.place.file.as_str()).filter(|f| !f.is_empty()).collect();
    // only a folder or a pattern holds another place
    let holders: Vec<&str> = files.iter().copied().filter(|q| q.ends_with('/') || q.contains(['*', '?', '['])).collect();
    let mut out = BTreeMap::new();
    for p in &files {
        let mut above: Vec<&str> = holders.iter().copied().filter(|q| lies_in(p, q)).collect();
        if above.is_empty() {
            continue;
        }
        // from the top: a place lies in fewer places than one it holds
        above.sort_by_key(|q| (holders.iter().filter(|r| lies_in(q, r)).count(), *q));
        out.insert(format!("w:File:{p}"), above.into_iter().map(|q| format!("w:File:{q}")).collect());
    }
    out
}

/// The code quotiented by module path, one level at a time. A part's top level is the children
/// of its own package, and each tree beside it (scripts, notebooks) as one; a level with a single
/// child is passed through; a package with code of its own has that code beside its children as a
/// unit of its own (`app.serve$`); a Makefile is a unit of its part.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Units {
    /// Each part's top level, in the order of the parts.
    pub tops: Vec<(String, Vec<String>)>,
    /// What a unit opens into.
    pub kids: BTreeMap<String, Vec<String>>,
}

pub fn units(g: &Graph) -> Units {
    units_beside(g, &|_| false)
}

/// `units`, where the own module of a package stands beside its children also where it holds no code and `stands` says so.
pub(crate) fn units_beside(g: &Graph, stands: &dyn Fn(&str) -> bool) -> Units {
    let first = g.parts.first().map_or_else(|| g.root.clone(), |p| p.id.clone());
    let part_of = |n: &Node| if n.part.is_empty() { first.clone() } else { n.part.clone() };
    let modules: Vec<(&str, String)> =
        g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library).map(|n| (n.id.as_str(), part_of(n))).collect();
    let holds: HashSet<&str> = g.edges.iter().filter(|e| e.kind == EdgeKind::Contains).map(|e| e.src.as_str()).collect();
    let nodes: HashMap<&str, &Node> = g.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let has_code = |m: &str| holds.contains(m) || nodes.get(m).map_or(false, |n| !n.touches.is_empty()) || stands(m);
    let mods_of = |part: &str| modules.iter().filter(|(_, p)| p == part).map(|(m, _)| *m).collect::<Vec<&str>>();
    fn below(prefix: &str, mods: &[&str], has_code: &dyn Fn(&str) -> bool, known: &dyn Fn(&str) -> bool) -> Vec<String> {
        let depth = prefix.split('.').count();
        let inside = format!("{prefix}.");
        let mut kids: Vec<String> =
            mods.iter().filter(|m| m.starts_with(&inside)).map(|m| m.split('.').take(depth + 1).collect::<Vec<_>>().join(".")).collect();
        kids.sort();
        kids.dedup();
        if let [only] = kids.as_slice() {
            if mods.iter().any(|m| m.starts_with(&format!("{only}."))) && !has_code(prefix) {
                return below(only, mods, has_code, known);
            }
        }
        if !kids.is_empty() && known(prefix) && has_code(prefix) {
            kids.insert(0, format!("{prefix}$"));
        }
        kids
    }
    let known = |id: &str| nodes.contains_key(id);
    let makefiles: HashSet<&str> = g.make.iter().map(|t| t.module.as_str()).collect();
    let parts: Vec<String> = if g.parts.is_empty() { vec![first.clone()] } else { g.parts.iter().map(|p| p.id.clone()).collect() };
    let mut out = Units::default();
    for part in parts {
        let mods = mods_of(&part);
        let mut heads: Vec<&str> = vec![];
        for m in &mods {
            let h = m.split('.').next().unwrap_or(m);
            if !heads.contains(&h) {
                heads.push(h);
            }
        }
        let mut top: Vec<String> = heads
            .iter()
            .flat_map(|h| {
                let kids = if *h == part { below(h, &mods, &has_code, &known) } else { vec![] };
                if kids.is_empty() {
                    vec![h.to_string()]
                } else {
                    kids
                }
            })
            .collect();
        for t in g.make.iter().filter(|t| if t.part.is_empty() { part == first } else { t.part == part }) {
            if !top.contains(&t.module) {
                top.push(t.module.clone());
            }
        }
        let mut todo = top.clone();
        while let Some(u) = todo.pop() {
            if u.ends_with('$') || makefiles.contains(u.as_str()) || out.kids.contains_key(&u) {
                continue;
            }
            let kids = below(&u, &mods, &has_code, &known);
            if !kids.is_empty() {
                todo.extend(kids.iter().cloned());
                out.kids.insert(u, kids);
            }
        }
        out.tops.push((part, top));
    }
    out
}

// ---------- places: where a touch rests, which side of its step, and what it does there ----------

/// A part of the world as the picture names it. A touch rests at its finest place; until the
/// picture splits `group`, it is drawn as `coarse` (the disk a route reads, a database for its
/// tables), when that differs.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub id: String,
    pub label: String,
    pub short: String,
    /// The kind of place, as one glyph: `file`, `db`, `web`, `screen`, `proc`, `model`.
    pub glyph: &'static str,
    /// The path, for a file the code names: files fold into their directories.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coarse: Option<Box<Place>>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
}

/// Where a touch is drawn: the place it rests in, the side of its step it stands on, and what it
/// does there.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Where {
    pub place: Place,
    pub side: Side,
    pub verb: String,
    /// It makes or checks the place's shape, not its content.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shape: bool,
    /// It only tests the place, and what the test says only decides a choice (`if path.exists()`):
    /// the test is the choice's condition, and the place no box and no line of its own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub test: bool,
}

/// A touch and where it is drawn, for whoever reads it apart from its graph.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Drawn {
    #[serde(flatten)]
    pub touch: Touch,
    #[serde(flatten)]
    pub at: Where,
}

/// Which side of its step a touch stands on: in, out, or open where the code does not say which way
/// it goes.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    In,
    Out,
    Open,
}

impl Side {
    /// The disk a step reads from or writes to, where no file is named. A file whose way is not
    /// said is read, so no disk is open.
    pub fn disk(self) -> Place {
        match self {
            Side::In | Side::Open => place("w:Disk:in".into(), "from disk".into(), "from disk".into(), "file"),
            Side::Out => place("w:Disk:out".into(), "into disk".into(), "into disk".into(), "file"),
        }
    }
}

impl World {
    /// The name the picture gives this part of the world.
    pub fn name(self) -> &'static str {
        match self {
            World::Disk => "Disk",
            World::Net => "Web",
            World::Db(Db::Sql) => "SQL",
            World::Db(Db::Sqlite) => "SQLite",
            World::Db(Db::Duckdb) => "DuckDB",
            World::Db(Db::Graph) => "GraphDB",
            World::Db(Db::Kv) => "KV",
            World::Llm => "LLM",
            World::Model => "Model",
            World::Process => "open",
            World::Screen => "Screen",
            World::Figure => "Figure",
            World::Global => "Global",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            World::Disk => "file",
            World::Db(_) => "db",
            World::Net => "web",
            World::Screen | World::Figure => "screen",
            World::Process => "proc",
            World::Llm | World::Model => "model",
            World::Global => "global",
        }
    }
}

/// Whether the place `p` lies in the place `q` on the disk, `p` and `q` as `paths::place` writes them: places are ordered by
/// their terms. A folder holds what lies below it (`data/raw/{unpack.kind}/a.zip/` lies in `data/raw/`), and a pattern
/// holds the places it matches and what lies below them (`data/out.csv` and `data/a.zip/x` lie in `data/*.csv` and
/// `data/*.zip`): a listing of `D` reads the fiber `D/*`, so what is made or written below `D` changes what it reads.
/// The order is strict: no place lies in itself, nor in the same parts written as a folder. A part of `p` is held by
/// the same part of `q`, or by `*`, which holds any one part (a name, a hole, a pattern of one part), or by a pattern of
/// one part that matches its name; `**` holds any number of parts, none as well. A hole the code gives no name (`{}`)
/// is held only by a wildcard, since two of them are two values. A file the code names holds nothing.
pub fn lies_in(p: &str, q: &str) -> bool {
    let parts = |s: &str| -> Vec<String> { s.trim_end_matches('/').split('/').map(str::to_string).collect() };
    let (ps, qs) = (parts(p), parts(q));
    if ps == qs {
        return false;
    }
    let wild = |x: &str| x.contains(['*', '?', '[']);
    let pattern = qs.iter().any(|x| wild(x));
    if !pattern && !q.ends_with('/') {
        return false;
    }
    // the parts of `p` a match of `q` takes from its front: each way `q` can match a prefix of `p`
    let mut ends = vec![];
    prefixes(&qs, &ps, 0, &mut ends);
    ends.into_iter().any(|k| {
        let rest = &ps[k..];
        // below a match, in every place `p` is: some part of `p` is left that is more than `**`, which holds none as well
        let below = rest.iter().any(|x| x != "**");
        below || (k == ps.len() && pattern)
    })
}

/// Each number of parts at the front of `p`, from `at`, that `q` matches (`lies_in`).
fn prefixes(q: &[String], p: &[String], at: usize, out: &mut Vec<usize>) {
    let Some((first, rest)) = q.split_first() else {
        if !out.contains(&at) {
            out.push(at);
        }
        return;
    };
    if first == "**" {
        for k in at..=p.len() {
            prefixes(rest, p, k, out);
        }
        return;
    }
    if at < p.len() && holds_part(first, &p[at]) {
        prefixes(rest, p, at + 1, out);
    }
}

/// Whether the part `q` of a place holds the part `p` (`lies_in`).
fn holds_part(q: &str, p: &str) -> bool {
    let wild = |x: &str| x.contains(['*', '?', '[']);
    match q {
        "*" => p != "**",
        _ if p == "{}" => false,
        _ if q == p => true,
        _ if wild(q) && !q.contains('[') && !wild(p) && !p.contains('{') => glob(q.as_bytes(), p.as_bytes()),
        _ => false,
    }
}

/// Whether the name `p` matches the pattern `q` of one part, its `*` any run of characters and its `?` one.
fn glob(q: &[u8], p: &[u8]) -> bool {
    match (q.split_first(), p.split_first()) {
        (None, None) => true,
        (Some((b'*', rest)), _) => glob(rest, p) || (!p.is_empty() && glob(q, &p[1..])),
        (Some((b'?', rest)), Some((_, tail))) => glob(rest, tail),
        (Some((c, rest)), Some((d, tail))) if c == d => glob(rest, tail),
        _ => false,
    }
}

impl Place {
    /// The kind of the world the place is of, the constructor sentence 1 gives it (`worldKindOf` in `viewer/plan.js`): a file, a
    /// folder and what a type keeps on the disk are the disk's, a command a process's, and every other place names its kind
    /// first in its id.
    pub fn kind(&self) -> &str {
        match self.id.strip_prefix("w:").and_then(|id| id.split([':', '~']).next()).unwrap_or("") {
            "File" | "Type" => "Disk",
            "open" => "Process",
            kind => kind,
        }
    }

    /// Whether the code names no place of its kind, so that this is the kind as a whole: the disk, the screen.
    pub fn whole(&self) -> bool {
        ["w:Disk:in", "w:Disk:out", "w:open:process"].contains(&self.id.as_str()) || self.id.strip_prefix("w:") == Some(self.kind())
    }
}

fn place(id: String, label: String, short: String, glyph: &'static str) -> Place {
    Place { id, label, short, glyph, file: String::new(), coarse: None, group: String::new() }
}

/// A pattern that says a file's format only (`*.json`): a kind of file, not which.
fn format(artifact: &str) -> bool {
    artifact.strip_prefix("*.").map_or(false, |ext| !ext.is_empty() && !ext.contains(['/', '*']))
}

/// A text as a label: its first three words, at most 48 characters. A place is named by all of
/// its text and labelled by this.
pub fn shown(text: &str) -> String {
    let text = text.trim();
    let words: Vec<&str> = text.split_whitespace().collect();
    let out = if words.len() > 3 { words[..3].join(" ") + " …" } else { text.to_string() };
    out.chars().take(48).collect()
}

impl Touch {
    /// Where the picture draws it.
    pub fn drawn(&self) -> Where {
        Where { place: self.place(), side: self.side(), verb: self.verb(), shape: self.shape(), test: self.shape() && self.checks }
    }

    /// Whether it makes or checks its place's shape rather than its content: a directory made, a
    /// path tested, a table created, a key looked for.
    pub fn shape(&self) -> bool {
        use crate::effects::{fs_op, FsOp};
        match self.kind {
            World::Disk => matches!(fs_op(&self.op), FsOp::Creates | FsOp::Checks),
            World::Db(_) => self.op == crate::effects::SCHEMA,
            World::Global => self.op == crate::effects::MEMBERSHIP,
            _ => false,
        }
    }

    /// Which side of its step the touch stands on: what the call says (a file's mode, a
    /// statement's verb, a request's method, a download), else what its kind of place does by
    /// default. A file, a request or a database whose way the code does not say (a mode or a
    /// method that is a value) is open, in neither domain nor codomain; everything else is written
    /// to. A file opened with no mode is read: the language says so.
    pub fn side(&self) -> Side {
        match (self.dir, self.kind) {
            (Some(Dir::Read), _) => Side::In,
            (Some(Dir::Write), _) => Side::Out,
            (None, World::Disk | World::Net | World::Db(_)) => Side::Open,
            (None, _) => Side::Out,
        }
    }

    /// Where the touch rests. A file the code names is that file, whatever operation touches it:
    /// its data read or written, a test whether it is there, the making of it, a copy or a move
    /// into it or out of it, its removal; one file is one place. What a directory lists is that
    /// directory, a place of its own (`assets/regelingen/`), and so is a pattern below it; a listing
    /// the code names no directory or pattern for is the disk. A file only a variable names is the
    /// disk read or written, split by that name, whatever format its operation reads or writes: the
    /// format (`*.csv` of `read_csv`) names a file only where no term of the code does
    /// (`by_format`). A database is one place, split by its tables; a host on the web and a model's
    /// checkpoint are named where the code names them; a program by its command.
    pub fn place(&self) -> Place {
        let (w, name) = (self.kind, self.kind.name());
        let base = format!("w:{name}");
        let world = || place(base.clone(), name.to_string(), name.to_string(), w.glyph());
        match w {
            World::Process => {
                let what = if self.what.is_empty() { "process" } else { self.what.as_str() };
                place(format!("w:open:{what}"), shown(what), shown(what), "proc")
            }
            World::Disk => {
                // the type whose code gives the path its root keeps the place: its group, closed
                let held = (!self.holder.is_empty()).then(|| {
                    let short = self.holder.rsplit('.').next().unwrap_or(&self.holder).to_string();
                    place(format!("w:Type:{}", self.holder), short.clone(), short, "file")
                });
                let lists = crate::effects::fs_op(&self.op) == crate::effects::FsOp::Lists;
                let named = !self.artifact.is_empty() && (!format(&self.artifact) || self.by_format());
                if named && (!lists || self.artifact.ends_with('/') || self.artifact.contains('*')) {
                    let a = &self.artifact;
                    let file = Place { file: a.clone(), ..place(format!("w:File:{a}"), format!("File({a})"), a.clone(), "file") };
                    return match held {
                        Some(h) => Place { group: h.id.clone(), coarse: Some(Box::new(h)), ..file },
                        None => file,
                    };
                }
                let coarse = self.side().disk();
                if self.what.is_empty() && held.is_none() {
                    return coarse;
                }
                // a place only its type names is named by that type
                let w = match &held {
                    Some(h) if self.what.is_empty() => h.label.clone(),
                    _ => self.what.clone(),
                };
                let w = w.as_str();
                let (group, coarse) = match held {
                    Some(h) => (h.id.clone(), h),
                    None => ("w:Disk".to_string(), coarse),
                };
                Place {
                    coarse: Some(Box::new(coarse)),
                    group,
                    ..place(format!("w:Disk:{w}"), format!("Disk({})", shown(w)), shown(w), "file")
                }
            }
            World::Db(_) if !self.artifact.is_empty() => {
                let label = format!("{name}({})", self.artifact);
                Place {
                    coarse: Some(Box::new(world())),
                    group: base.clone(),
                    ..place(format!("{base}:{}", self.artifact), label.clone(), label, "db")
                }
            }
            World::Net | World::Model | World::Global if !self.artifact.is_empty() => {
                place(format!("{base}:{}", self.artifact), format!("{name}({})", self.artifact), self.artifact.clone(), w.glyph())
            }
            _ => world(),
        }
    }

    /// Whether the file is known only by the format its operation reads or writes (`*.json` of
    /// `json.dump(.., f)`): the code names it by no term of its own. A file a term names (`load.path`,
    /// `{root}/out.csv`) is that term, the format no part of it, so two doors that each take the file
    /// their caller names are drawn alike, whatever each does with its content.
    pub fn by_format(&self) -> bool {
        format(&self.artifact) && (self.what.is_empty() || self.what == self.artifact)
    }

    /// What the touch does at its place, as a verb: the operation when it says more than the kind
    /// (`checks`, `lists`, `GETs`), the way the data goes when the kind leaves it open (a
    /// statement reads or writes, a transfer downloads or uploads), else the kind's own.
    pub fn verb(&self) -> String {
        use crate::effects::{fs_op, FsOp};
        let op = self.op.as_str();
        if matches!(self.kind, World::Db(_)) && op == crate::effects::SCHEMA {
            return "creates".into();
        }
        let by_op = match (self.kind, fs_op(op)) {
            (World::Disk, FsOp::Checks) => Some("checks"),
            (World::Disk, FsOp::Lists) => Some("lists"),
            (World::Disk, FsOp::Creates) => Some("creates"),
            (World::Disk, FsOp::Removes) => Some("removes"),
            (World::Disk, FsOp::Moves) => Some("moves"),
            (World::Disk, FsOp::Copies) => Some("copies"),
            _ => None,
        };
        if let Some(v) = by_op {
            return v.into();
        }
        match (self.kind, self.dir) {
            (World::Db(_), Some(Dir::Read)) => "reads".into(),
            (World::Db(_), Some(Dir::Write)) => "writes".into(),
            (World::Net, _) if crate::knowledge::HTTP_METHODS.contains(&op) => format!("{}s", op.to_uppercase()),
            (World::Net, Some(Dir::Read)) => "downloads".into(),
            (World::Net, Some(Dir::Write)) => "uploads".into(),
            (World::Net, None) => "calls".into(),
            (World::Disk, Some(Dir::Read)) => "reads".into(),
            (World::Disk, Some(Dir::Write)) => "writes".into(),
            (World::Disk, None) => "opens".into(),
            (World::Db(_), None) => format!("queries {}", self.kind.name()),
            (World::Llm, _) => "asks an LLM".into(),
            (World::Model, _) => "runs a model".into(),
            (World::Process, _) => "runs".into(),
            (World::Screen, _) if op == "render" => "renders".into(),
            (World::Screen, _) if matches!(op, "figure" | "subplots" | "subplot_mosaic" | "show") => "draws".into(),
            (World::Screen, Some(Dir::Read)) => "asks".into(),
            (World::Screen, _) => "prints".into(),
            (World::Figure, _) => "draws".into(),
            (World::Global, Some(Dir::Read)) => "reads".into(),
            (World::Global, _) => "changes".into(),
        }
    }
}

// ---------- arrows: what a function takes and gives, as types ----------

/// What a function takes and gives as types: the effect functor on an arrow, before the places its
/// body touches. A class is the arrow that builds it.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Arrow {
    /// The class of the value a method runs on: none for a constructor, or a method called on
    /// its class.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub receiver: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gives: Vec<String>,
    /// The class a constructor builds.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub builds: String,
    /// What the body changes in place: `T -> T`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<String>,
    /// The names of what it changes in place: each parameter (or `self`, `this`) a change is of, of whatever type.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<String>,
    /// The signature gives a value back: a type of the code's, or what it gives on success
    /// (unwrapped from a `Result` or a `Promise`) is no unit. An opened body makes it from what
    /// its steps give.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gives_back: bool,
    /// What it gives back on success is a value, not a unit: a value with no place of its own (a
    /// `str`) goes back to the step that called it. A signature that says nothing of it, where its
    /// language leaves that to the author, gives back a value where a caller uses what it gives.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub returns_value: bool,
    /// The places where it reads only what it wrote, its body and what it calls in the order they
    /// run (a store that inserts rows and then counts them): what it reads there is no input, so
    /// the place is in its codomain only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reads_back: Vec<String>,
    /// The places where its own body reads only what its own body wrote, apart from what it calls.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub own_reads_back: Vec<String>,
    /// The places where it writes after it read what was there: it changes what it found (a
    /// register's next version, a cache of results). A place it writes only before it reads there,
    /// and only in an arm (a file downloaded where it is missing), it does not change: what it
    /// reads there is its input, made sure of.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub updates: Vec<String>,
    /// For a class: the initializer building a value of it runs (`model::initializer_along`), its
    /// own or a base's. A step that builds the class runs that body, and none of its methods.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub runs: String,
    /// What it does at places where it runs on a value of a known class, by the class, where that differs from what it
    /// does on a value of any class it may be: there a `super()` call, or a call on its receiver, runs one method.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub on: BTreeMap<String, Orders>,
}

/// What a body does at places as a route reads it: where it reads only what it wrote, and where it writes on what it found
/// (`Arrow::reads_back`, `Arrow::updates`).
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Orders {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reads_back: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub updates: Vec<String>,
}

/// What a function does at one place, in the order it runs: whether it reads what was there before
/// it ran, whether it reads what it wrote, whether it writes, whether it writes whenever it runs,
/// and whether it writes after it read what was there.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Order {
    finds: bool,
    reads_back: bool,
    writes: bool,
    always_writes: bool,
    updates: bool,
}

/// What a body does at each place, by the place's number (`Ix::name`), in the order of the numbers: shared by every
/// caller that asks for it.
type Done = Rc<[(u32, Order)]>;

/// A body as `orders` works it out: the body by the numbers of its function and of the class it runs on, the callers on
/// the chain above it that make a path whole below it, the conditions below it that ran before it, the classes of the
/// methods on the chain that a condition below it sets up, and the chain's entry where its users make one whole. What
/// the body does depends on nothing else of the route, so a body is worked out once for every route that runs it alike.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    body: (u32, u32),
    made: Box<[u32]>,
    before: Box<[u32]>,
    classes: Box<[u32]>,
    entry: u32,
}

/// What a body runs under on a route, by the numbers of functions and classes (`Ix::name`): the callers on the chain of
/// calls that leads to it, the conditions that ran before it (mathematics.md, "Who makes a path whole"), each once and in
/// order, the classes of the methods on the chain, and the chain's first function.
#[derive(Clone, Copy)]
struct Under<'a> {
    calls: &'a [u32],
    before: &'a [u32],
    classes: &'a [u32],
    top: u32,
}

impl Under<'_> {
    /// Under nothing: the start of a chain that starts at the function numbered `top`.
    fn start(top: u32) -> Self {
        Under { calls: &[], before: &[], classes: &[], top }
    }
}

impl Key {
    /// The key of the body of `n` run on class `on` under `under`: what it keeps of each is what the body or what it runs
    /// asks for.
    fn of(ix: &Ix, n: &Node, on: &str, under: &Under) -> Key {
        let body = (ix.name(&n.id), ix.name(on));
        let consulted = ix.consulted(body, &n.id, on);
        // a body that consults no condition is the same under every chain
        if consulted.is_empty() {
            return Key { body, made: Box::default(), before: Box::default(), classes: Box::default(), entry: ix.name("") };
        }
        let kept = |xs: &mut dyn Iterator<Item = u32>, by: &BTreeSet<u32>| -> Box<[u32]> {
            let mut out: Vec<u32> = xs.filter(|x| by.contains(x)).collect();
            out.sort_unstable();
            out.dedup();
            out.into()
        };
        let made = kept(&mut under.calls.iter().copied().chain([body.0]), &consulted);
        // the classes on the chain and what ran before matter only where a condition the body consults sets an object up
        let asked = ix.asked(body, &n.id, on);
        let (classes, before) = if asked.is_empty() {
            (Box::default(), Box::default())
        } else {
            // the body is on the chain itself, and so is the class of a method it is
            let own = n.cls.as_deref().filter(|_| !n.ctor).map(|c| ix.name(c));
            let classes = match (under.classes.is_empty(), own) {
                (true, None) => Box::default(),
                _ => kept(&mut under.classes.iter().copied().chain(own), &asked),
            };
            // a condition that ran before holds below only where it is not on the calls already and set up an object of
            // a class a method on the chain runs on where a touch names it: one on the chain now, or a method the body
            // may still call that consults it (`Ix::set_up`)
            let before: Box<[u32]> = if under.before.is_empty() {
                Box::default()
            } else {
                let set_up = ix.set_up(body, &n.id, on);
                let sets_up = |g: &u32| set_up.contains(g) || ix.builds_of(*g).iter().any(|c| classes.contains(c));
                under.before.iter().copied().filter(|g| consulted.contains(g) && !made.contains(g) && sets_up(g)).collect()
            };
            (classes, before)
        };
        Key { body, made, before, classes, entry: if consulted.contains(&under.top) { under.top } else { ix.name("") } }
    }

    /// What a body run under this key holds a call of it to: the callers on its chain, the conditions that ran before the
    /// call (`before`: what ran before the body, and before the call in it, `Ix::prior`), and the classes of the methods on
    /// its chain.
    fn under<'a>(&'a self, before: &'a [u32], top: u32) -> Under<'a> {
        Under { calls: &self.made, before, classes: &self.classes, top }
    }

    /// What ran before a call of the body that `prior` says ran before it inside the body, with what ran before the body,
    /// but for the set-ups `off` that cannot have built the value the call runs on (`Ix::off`).
    fn before(&self, prior: &[u32], off: &[u32]) -> Vec<u32> {
        let mut out: Vec<u32> = self.before.iter().chain(prior).copied().filter(|g| !off.contains(g)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// The steps of body `n` whose results the name `name` may hold where call `i` reads it (mathematics.md, "Who makes a path
/// whole"): the sites of the body that bind it by what they give, read in call order. Before the call they are the
/// binding nearest before it and, where that one stands in an arm the call is not in, the ones before it too, up to one
/// that runs whenever the call does; one in another arm of a choice the call is in never runs before it. In a loop that
/// holds the call, where no binding in the loop runs before it in the same round, the name holds in a later round what a
/// binding after the call in the loop made in the round before: every such binding is one of them. A value no name holds
/// (`#3`) is the result of the step that makes it. None where the name may hold what no step of the body makes: a
/// parameter, a value the body binds by its own code, one bound before the body.
pub fn makers(n: &Node, i: usize, name: &str) -> Option<Vec<usize>> {
    let sites = &n.sites;
    let gives = |j: usize| sites[j].gives.iter().any(|g| g.name == name);
    if name.is_empty() || i >= sites.len() {
        return None;
    }
    if name.starts_with('#') {
        return (0..sites.len()).find(|&j| j != i && gives(j)).map(|j| vec![j]);
    }
    if n.binds.iter().any(|b| b.name == name) {
        return None;
    }
    let (at, line) = (&sites[i].arms, sites[i].line);
    let apart = |j: usize| sites[j].arms.iter().any(|(c, x)| at.iter().any(|(d, y)| c == d && x != y));
    let whenever = |j: usize| sites[j].arms.iter().all(|a| at.contains(a));
    let mut out = vec![];
    let mut last = None;
    for j in (0..i).rev().filter(|&j| gives(j) && !apart(j)) {
        out.push(j);
        if whenever(j) {
            last = Some(sites[j].line);
            break;
        }
    }
    let last = last?;
    for &(a, b) in n.loop_lines.iter().filter(|&&(a, b)| a <= line && line <= b) {
        if !(a <= last && last <= b) {
            out.extend((i + 1..sites.len()).filter(|&j| gives(j) && a <= sites[j].line && sites[j].line <= b));
        }
    }
    out.sort_unstable();
    out.dedup();
    Some(out)
}

/// The steps of body `n` whose results the value call `i` runs on may be made of (`makers`): the steps that bind it, and
/// those that make what each of them is handed, through every step. None where the value may be one no step of the body
/// makes, or be made of one: the body does not say which object it is.
pub fn receiver_makers(n: &Node, i: usize) -> Option<BTreeSet<usize>> {
    let site = n.sites.get(i)?;
    if site.on_receiver {
        return None;
    }
    let h = site.hands.iter().find(|h| h.fills.contains(&crate::model::Slot::Receiver))?;
    let mut out: BTreeSet<usize> = BTreeSet::new();
    let mut todo: Vec<(usize, String)> = vec![(i, h.name.clone())];
    while let Some((at, name)) = todo.pop() {
        for j in makers(n, at, &name)? {
            if out.insert(j) {
                todo.extend(n.sites[j].hands.iter().map(|h| (j, h.name.clone())));
            }
        }
    }
    Some(out)
}

/// Whether condition `f` of a touch holds in a body run under `k` (mathematics.md, "Who makes a path whole"): `f` is on
/// the calls that lead there; or it is a constructor of the class of a method on them, which built the object that
/// method runs on, before the route or in it; or it ran before and set such an object up, its calls reaching a
/// constructor of that class, where the value the method runs on may be one it built (what ran before a call leaves out
/// the set-ups that cannot have, `Ix::off`). A caller that hands the rest of the path hands it down the calls, so it holds
/// only on them.
fn holds(ix: &Ix, f: &str, k: &Key) -> bool {
    let x = ix.name(f);
    if k.made.contains(&x) {
        return true;
    }
    if k.classes.is_empty() {
        return false;
    }
    let built = ix.nodes.get(f).filter(|c| c.ctor).and_then(|c| c.cls.as_deref());
    built.is_some_and(|c| k.classes.contains(&ix.name(c))) || (k.before.contains(&x) && ix.builds(f).iter().any(|c| k.classes.contains(c)))
}

/// The touches of `n` a route that starts at `top` runs in a body run under `k`: those one of whose conjunctions holds
/// (`holds`), and a call none of whose touches it runs as the call was read (`Node::touches_in`).
fn running<'n>(ix: &Ix, n: &'n Node, top: &str, k: &Key) -> Vec<&'n Touch> {
    n.touches_in(top, &|f: &str| holds(ix, f, k))
}

/// What every function does at each place, worked out once each round. A call back into a
/// function being worked out gives what that function did the round before, and the rounds go on
/// until nothing changes: a recursive cycle is the same whichever of its functions is worked out
/// first. Equal values are kept once (`values`): many chains do alike in a body.
#[derive(Default)]
struct Memo {
    done: FxHashMap<Key, Done>,
    before: FxHashMap<Key, Done>,
    open: FxHashSet<Key>,
    values: FxHashSet<Done>,
}

impl Memo {
    /// The value kept for `v`: the one equal to it already kept, else `v`.
    fn kept(&mut self, v: Done) -> Done {
        if let Some(k) = self.values.get(&*v) {
            return k.clone();
        }
        self.values.insert(v.clone());
        v
    }
}

/// The most rounds a recursive cycle is worked out in.
const ROUNDS: usize = 8;

/// What `id` does at each place, run on a value of class `on` (none where that is not known), its own touches and its
/// calls in line order (`Memo`, by the body's `key` and the callers above it that make a path whole): on a known class a
/// call on the body's receiver or a `super()` call runs the one method that class runs. Its calls in a loop run again
/// after what follows them there. A read reads back what was written when the write ran whenever it did:
/// unconditionally, or in an arm of a choice the read is in too; a write in one arm says nothing of a read outside it.
/// Without `done`, its own body alone, its calls left out. It runs on a chain of calls that leads to it from the function
/// whose arrow is worked out, `top` the chain's first: a touch a caller makes whole is at that caller's place where the
/// conditions of one of its conjunctions hold there (`holds`), and as it was read where none does (`Node::touches_in`,
/// mathematics.md rule 5), so a read reads back only what was written at the place the route touches. `under` holds
/// the callers on the chain above `id`, the conditions that ran before it and the classes of the methods on the chain,
/// by their numbers (`Ix::name`); a call of the body runs under the chain with the body on it and what ran before the
/// call in the body besides (`Ix::prior`), so the route is read in call order as the plan reads it.
fn orders(ix: &Ix, id: &str, on: &str, top: &str, under: &Under, mut done: Option<&mut Memo>) -> Done {
    let Some(&n) = ix.nodes.get(id) else { return Done::default() };
    // what the chain changes below `id` (`Key::of`): a recursive cycle comes back to the same key, and a body is worked
    // out once for every chain that touches alike in it
    let k = Key::of(ix, n, on, under);
    let body = k.body;
    if let Some(m) = done.as_deref_mut() {
        if let Some(o) = m.done.get(&k) {
            return o.clone();
        }
        if !m.open.insert(k.clone()) {
            return m.before.get(&k).cloned().unwrap_or_default();
        }
    }
    // the innermost arm a line is in
    let arm = |line: u32| n.arm_lines.iter().copied().filter(|&(a, b)| a <= line && line <= b).min_by_key(|&(a, b)| b - a);
    let within = |inner: Option<(u32, u32)>, outer: (u32, u32)| inner.map_or(false, |(a, b)| outer.0 <= a && b <= outer.1);
    // two lines in different arms of one choice never run in one run of the body
    let around = |line: u32| n.arm_lines.iter().zip(&n.arm_choices).filter(move |((a, b), _)| *a <= line && line <= *b);
    let apart = |x: u32, y: u32| around(x).any(|(r, k)| around(y).any(|(s, j)| k == j && r != s));
    // two lines in one loop: what the first does runs again after the second
    let looped = |x: u32, y: u32| n.loop_lines.iter().any(|&(a, b)| a <= x.min(y) && x.max(y) <= b);
    enum Event<'n, 'c> {
        Touch(&'n Touch),
        Call(usize, &'c Call),
    }
    // a place's shape is no content: what is read after it was made is what was there
    // a touch that stands for several calls runs on the line of each
    // a call whose place a caller makes whole is read as written where no such caller runs (`instead`): at each place
    let mut events: Vec<(u32, Event)> = running(ix, n, top, &k)
        .into_iter()
        .filter(|t| t.dir.is_some() && !t.shape())
        .flat_map(|t| std::iter::once(t.line).chain(t.also_at.iter().copied()).map(move |l| (l, Event::Touch(t))))
        .collect();
    let calls = if done.is_some() { ix.calls(body, n, on) } else { Rc::from([]) };
    // what ran before each call, besides what ran before the body, and the set-ups that cannot have built what it runs on
    let prior = ix.prior(body, n, on, &calls);
    let off = ix.off(body, n, on, &calls);
    events.extend(calls.iter().enumerate().map(|(i, c)| (c.line, Event::Call(i, c))));
    // on one line what is read comes first, then the calls, then what is written: `x ??= v` reads
    // `x` before it may write it, `y = f(x)` calls `f` before `y` is written
    let rank = |e: &Event| match e {
        Event::Touch(t) if t.dir == Some(Dir::Read) => 0,
        Event::Call(..) => 1,
        Event::Touch(_) => 2,
    };
    events.sort_by_key(|(line, e)| (*line, rank(e)));
    // per place: what is done there, and the arms its conditional writes ran in
    let mut out: BTreeMap<u32, Order> = BTreeMap::new();
    let mut written_in: FxHashMap<u32, Vec<(u32, u32)>> = FxHashMap::default();
    // per place: the lines it is written on
    let mut written_at: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
    for (line, e) in events {
        let at = arm(line);
        let happened: Vec<(u32, Order)> = match &e {
            Event::Touch(t) => {
                let writes = t.dir == Some(Dir::Write);
                vec![(ix.place_of(t), Order { finds: !writes, writes, always_writes: writes, ..Order::default() })]
            }
            Event::Call(i, c) => {
                let before = if prior[*i].is_empty() && off[*i].is_empty() { None } else { Some(k.before(&prior[*i], &off[*i])) };
                let under = k.under(before.as_deref().unwrap_or(&k.before), under.top);
                one_of(&c.runs.iter().map(|(t, on)| orders(ix, t, on, top, &under, done.as_deref_mut())).collect::<Vec<_>>())
            }
        };
        let conditional = match e {
            Event::Touch(_) => at.is_some(),
            Event::Call(_, c) => !c.arms.is_empty() || at.is_some(),
        };
        for (place, b) in happened {
            let lines = written_at.entry(place).or_default();
            let arms = written_in.entry(place).or_default();
            let o = out.entry(place).or_default();
            // what it finds was written before it, when that write runs whenever the read does
            let back = o.always_writes || arms.iter().any(|w| within(at, *w));
            // a write after what was found changes it; a call that changes what it finds changes what this body wrote
            // there, when that is what it finds
            o.updates |= (b.updates && !back) || (b.writes && o.finds);
            if b.finds {
                if back {
                    o.reads_back = true;
                } else {
                    o.finds = true;
                    // a write in another arm of a choice the read is in never runs before it, and one in a loop
                    // the read is in runs again after it: the body changes what it found
                    o.updates |= lines.iter().any(|&w| apart(w, line) || looped(w, line));
                    // a call in a loop that writes there runs again after what it found: its next round writes over it
                    o.updates |= b.writes && looped(line, line);
                }
            }
            if b.writes {
                lines.push(line);
            }
            o.reads_back |= b.reads_back;
            o.writes |= b.writes;
            if b.always_writes {
                match at.filter(|_| conditional) {
                    None => o.always_writes = true,
                    Some(w) => arms.push(w),
                }
            }
        }
    }
    let out: Done = out.into_iter().collect();
    match done {
        Some(m) => {
            m.open.remove(&k);
            let out = m.kept(out);
            m.done.insert(k, out.clone());
            out
        }
        None => out,
    }
}

/// What one of several functions does at each place, where a call runs one of them, as the arms of a choice: what any
/// of them finds, reads back, writes or changes there, written whenever the call runs only where all of them write it.
fn one_of(runs: &[Done]) -> Vec<(u32, Order)> {
    if let [one] = runs {
        return one.to_vec();
    }
    let all = runs.len();
    let mut out: BTreeMap<u32, (Order, usize)> = BTreeMap::new();
    for run in runs {
        for &(place, b) in run.iter() {
            let (o, always) = out.entry(place).or_default();
            o.finds |= b.finds;
            o.reads_back |= b.reads_back;
            o.writes |= b.writes;
            o.updates |= b.updates;
            *always += usize::from(b.always_writes);
        }
    }
    out.into_iter().map(|(p, (o, always))| (p, Order { always_writes: always == all, ..o })).collect()
}

/// The contexts each body stands in, by the body (`Key::body`): the keys `orders` worked it out under in `done`, each with
/// what it does there. Every function starts a chain (`arrows_in`), so a body's contexts are the chain that starts at it,
/// with nothing above it and nothing before it, and each chain of calls that leads to it from another function, with
/// the callers on it and what ran before it there (`Key::of`, `Ix::prior`): the contexts it can be called in, as the
/// route reads each. A function it calls itself runs below it, where its body calls it, and is in none of them above it.
fn contexts(done: &Memo) -> FxHashMap<(u32, u32), Vec<(&Key, &Done)>> {
    let mut out: FxHashMap<(u32, u32), Vec<(&Key, &Done)>> = FxHashMap::default();
    for (k, d) in &done.done {
        out.entry(k.body).or_default().push((k, d));
    }
    out
}

/// What `id` does at places in each context its arrow stands in (`contexts`), together. In one context every touch is at
/// one place (`orders`); an arrow stands in all of them, so it reads back, or changes, what it does in any one: the
/// places where what it reads is only what was written, and those where it writes on what it found. With `own`, its own
/// body alone in each, its calls left out.
fn in_every_context(ix: &Ix, id: &str, on: &str, contexts: &FxHashMap<(u32, u32), Vec<(&Key, &Done)>>, own: bool) -> Orders {
    let (mut reads_back, mut updates): (BTreeSet<u32>, BTreeSet<u32>) = Default::default();
    let none = ix.name("");
    for &(k, done) in contexts.get(&(ix.name(id), ix.name(on))).into_iter().flatten() {
        let alone;
        let done = if own {
            // the context as its key keeps it, which `Key::of` gives back as this key: the body alone runs the touches
            // it runs with its calls
            let top = if k.entry == none { id.to_string() } else { ix.named(k.entry) };
            let under = k.under(&k.before, k.entry);
            debug_assert!(ix.nodes.get(id).is_some_and(|n| Key::of(ix, n, on, &under) == *k), "{id}: a context is its own key");
            alone = orders(ix, id, on, &top, &under, None);
            &alone
        } else {
            done
        };
        for &(p, o) in done.iter() {
            if o.reads_back && !o.finds {
                reads_back.insert(p);
            }
            if o.updates {
                updates.insert(p);
            }
        }
    }
    let named = |places: BTreeSet<u32>| {
        let mut out: Vec<String> = places.into_iter().map(|p| ix.named(p)).collect();
        out.sort();
        out
    };
    Orders { reads_back: named(reads_back), updates: named(updates) }
}

impl<'g> Ix<'g> {
    /// The types a call of `id` gives: those its signature returns, and where the signature says nothing of what it gives
    /// back, around a call by a method's name alone it returns as it is (`return super().__call__(x)`, `Site::runs`), what
    /// each function that call may run gives.
    fn gives(&self, id: &str) -> Vec<String> {
        let mut gives = self.targets(id, EdgeKind::Returns);
        let Some(n) = self.nodes.get(id).filter(|n| gives.is_empty() && self.unsaid(n)) else { return gives };
        for s in n.sites.iter().filter(|s| s.returned && !s.runs.is_empty()) {
            for (f, _) in self.may_run(s, "") {
                for t in self.targets(&f, EdgeKind::Returns) {
                    if !gives.contains(&t) {
                        gives.push(t);
                    }
                }
            }
        }
        gives
    }

    fn targets(&self, id: &str, kind: EdgeKind) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for e in self.out(id, kind) {
            if !out.contains(&e.dst) {
                out.push(e.dst.clone());
            }
        }
        out
    }

    /// The initializer building a value of the class runs (`model::initializer_along`): its own or,
    /// when it has none, a base's.
    fn runs(&self, class: &str) -> Option<String> {
        crate::model::initializer_along(&self.mro(class), |id| self.nodes.get(id).copied())
    }

    /// What building a class takes: the parameters of the initializer it runs.
    fn built_from(&self, class: &str) -> Vec<String> {
        self.runs(class).map_or(vec![], |c| self.targets(&c, EdgeKind::Takes))
    }

    /// The functions a call in a body run on class `on` may run, one of them, each with the class it runs on: the step
    /// `step_of` reads it as, and what it may run in its place, which for a method called by name on a value whose class
    /// is not known are the method's overrides.
    fn may_run(&self, s: &Site, on: &str) -> Vec<(String, String)> {
        // building a class runs its initializer along its order, on the class it builds; a class built from its fields
        // runs nothing
        if self.nodes.get(s.to.as_str()).is_some_and(|c| c.kind == NodeKind::Class) {
            return self.runs(&s.to).map(|i| vec![(i, s.to.clone())]).unwrap_or_default();
        }
        if !s.runs.is_empty() {
            let step = self.step_by_name(s, on);
            let instead = step.instead.iter().map(|k| {
                let (f, c) = split(k);
                (f.to_string(), c.to_string())
            });
            return std::iter::once((step.to.clone(), step.on.clone())).chain(instead).filter(|(f, _)| !f.is_empty()).collect();
        }
        let Some(m) = self.nodes.get(s.to.as_str()).filter(|m| m.cls.is_some()) else { return vec![(s.to.clone(), String::new())] };
        let step = self.step_of(s, m, on);
        let instead = if step.named || !step.on.is_empty() { step.instead.clone() } else { self.overrides(m) };
        let mut out: Vec<(String, String)> = std::iter::once((step.to.clone(), step.on.clone()))
            .chain(instead.iter().map(|k| {
                let (f, c) = split(k);
                (f.to_string(), c.to_string())
            }))
            .collect();
        let mut seen = HashSet::new();
        out.retain(|f| seen.insert(f.clone()));
        out
    }

    /// The class of the value call `s` runs on, in a body run on class `on`: the body's own on a known class for a call
    /// on its receiver, the class the call builds the value of, or the class the code declares it of, which the value
    /// is or is below.
    fn value_of<'s>(s: &'s Site, on: &'s str) -> Value<'s> {
        if s.on_receiver && !on.is_empty() {
            Value::Is(on)
        } else if !s.on.is_empty() && s.built {
            Value::Is(&s.on)
        } else if !s.on.is_empty() {
            Value::Below(&s.on)
        } else {
            Value::Unknown
        }
    }

    /// What call `s` of method `m` runs in a body run on class `on`, as a step (mathematics.md, "Method resolution
    /// order"): a call through a class the method it names, on the class of its value; a `super()` call the next method
    /// after its class along the order of each class the value may be, the class it is written in or one below it where
    /// its value's class is not known; a call by name on a value of a known class the method that class runs, on a value
    /// the code declares of a class the method that class runs and, in its place, the one each class below it runs that
    /// runs another, and on a value whose class is not known the method it reaches, its overrides in its place
    /// (`Body::alts`). A step that runs one of several the call says (`instead`) is named by its own class.
    fn step_of(&self, s: &Site, m: &Node, on: &str) -> Step {
        let value = Self::value_of(s, on);
        let runs_on = match value {
            Value::Is(c) | Value::Below(c) => c,
            Value::Unknown => "",
        };
        let mut to = s.to.clone();
        let mut instead: Vec<String> = vec![];
        let add = |k: String, instead: &mut Vec<String>| {
            if !instead.contains(&k) {
                instead.push(k);
            }
        };
        if !s.after.is_empty() {
            let (top, below) = match value {
                Value::Is(c) => (c, vec![]),
                Value::Below(k) => (k, self.below(k)),
                Value::Unknown => (s.after.as_str(), self.below(&s.after)),
            };
            to = self.method_after(top, &s.after, &m.name).unwrap_or(to);
            for d in below {
                if let Some(r) = self.method_after(&d, &s.after, &m.name).filter(|r| *r != to) {
                    add(key(&r, &d), &mut instead);
                }
            }
        } else if !s.named {
            match value {
                Value::Is(c) => to = self.method_on(c, &m.name).unwrap_or(to),
                Value::Below(k) => {
                    let mut runs = self.runs_below(k, &m.name).into_iter();
                    to = runs.next().map(|(f, _)| f).unwrap_or(to);
                    for (f, c) in runs {
                        add(key(&f, &c), &mut instead);
                    }
                }
                Value::Unknown => {}
            }
        }
        let named = s.named || !s.after.is_empty() || !instead.is_empty();
        Step { to, on: runs_on.to_string(), site: None, named, instead }
    }

    /// What a `super()` call by a name alone runs (`Site::runs`), written in class `after`, in a body run on class `on`:
    /// for each class the receiver may be (the class it is known to be, or the class the call is written in or the one it is
    /// declared of and each class below), what `by_name_after` finds along that class's order, the first on that class and
    /// each other one in its place, named by the class it runs on; nothing where no class finds one.
    fn step_by_name(&self, s: &Site, on: &str) -> Step {
        let mut step = Step::default();
        for c in self.receivers_by_name(s, on) {
            let Some(f) = self.by_name_after(&c, &s.after, &s.runs) else { continue };
            if step.to.is_empty() {
                (step.to, step.on) = (f, c);
            } else if f != step.to {
                let k = key(&f, &c);
                if !step.instead.contains(&k) {
                    step.instead.push(k);
                }
            }
        }
        // a call that runs the method by the name it looks up names that method, as any `super()` call does; one that runs
        // the method the receiver's class runs for it (its `forward`) is named by the receiver's class
        step.named = !step.instead.is_empty() || self.nodes.get(step.to.as_str()).is_some_and(|n| n.name == s.runs);
        step
    }

    /// What `name` looked up after class `after` runs on a value of class `c` (mathematics.md, "Method resolution order"):
    /// along `c`'s order after `after`, the first class that defines it runs that method, as any `super()` call does; the
    /// first that runs another method of the receiver's by the name when called (`Node::runs_by_name`) runs the one `c`
    /// runs for it. Nothing where `c` is not `after` or below it, where no class along its order says, or where the walk
    /// passes a class beyond what was read before one says: that the graph holds no method of such a class is no fact about
    /// the class, unless what its body defines is known (`Node::defines`).
    fn by_name_after(&self, c: &str, after: &str, name: &str) -> Option<String> {
        self.by_name_walk(c, after, name).0
    }

    /// The classes a call by name (`Site::runs`) may run on in a body run on class `on`: the receiver's class where it is
    /// known, else the class the call is written in or the one it is declared of, and each class below.
    fn receivers_by_name(&self, s: &Site, on: &str) -> Vec<String> {
        let (top, below) = match Self::value_of(s, on) {
            Value::Is(c) => (c, vec![]),
            Value::Below(k) => (k, self.below(k)),
            Value::Unknown => (s.after.as_str(), self.below(&s.after)),
        };
        std::iter::once(top.to_string()).chain(below).collect()
    }

    /// What `by_name_after` finds, with the classes along `c`'s order it reads to find it: the order from `c` to the class
    /// where the walk stops, that one included. A class whose own body binds the name to no function the graph holds
    /// (`__call__ = other`, `Node::defines`) stops the walk with nothing found, as a class beyond what was read whose
    /// members are not known does.
    fn by_name_walk(&self, c: &str, after: &str, name: &str) -> (Option<String>, Vec<&'g str>) {
        let order = self.mro(c);
        let Some(start) = order.iter().position(|k| *k == after) else { return (None, vec![]) };
        for (i, &k) in order.iter().enumerate().skip(start + 1) {
            let read = || order[..=i].to_vec();
            let m = format!("{k}.{name}");
            if self.nodes.contains_key(m.as_str()) {
                return (Some(m), read());
            }
            let node = self.nodes.get(k);
            if node.is_some_and(|n| n.defines.as_ref().is_some_and(|d| d.iter().any(|d| d == name))) {
                return (None, read());
            }
            if let Some((_, r)) = node.and_then(|n| n.runs_by_name.iter().find(|(n, _)| n == name)) {
                return (self.method_on(c, r), read());
            }
            // a class beyond what was read is passed only where what its body defines is known
            if node.is_none_or(|n| n.kind != NodeKind::Class && n.defines.is_none()) {
                return (None, read());
            }
        }
        (None, order)
    }

    /// The classes along each receiver's order that what call `s` runs by name is read from, in a body run on class `on`
    /// (`by_name_walk`).
    fn read_by_name(&self, s: &Site, on: &str) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for c in self.receivers_by_name(s, on) {
            for k in self.by_name_walk(&c, &s.after, &s.runs).1 {
                if !out.iter().any(|o| o == k) {
                    out.push(k.to_string());
                }
            }
        }
        out
    }

    /// What a call by name for `name` runs on a value of class `k` or of a class below it, one of them, each with the
    /// class it runs on where that is known: the method `k` runs, on `k`, then for each class below that runs another,
    /// that one, on any value of its class where its class is `k` or below it, else on the class that runs it. A class
    /// below that runs the method `k` runs runs it as `k` does.
    fn runs_below(&self, k: &str, name: &str) -> Vec<(String, String)> {
        let Some(first) = self.method_on(k, name) else { return vec![] };
        let below = self.below(k);
        let mut out = vec![(first.clone(), k.to_string())];
        for c in &below {
            let Some(m) = self.method_on(c, name).filter(|m| *m != first) else { continue };
            let of = self.nodes.get(m.as_str()).and_then(|m| m.cls.as_deref()).unwrap_or_default();
            let at = if of == k || below.iter().any(|b| b == of) { String::new() } else { c.clone() };
            if !out.iter().any(|(f, a)| *f == m && *a == at) {
                out.push((m, at));
            }
        }
        out
    }
}

/// The class of the value a call runs on, as far as the call says it: one class, a class or any below it, or none.
#[derive(Clone, Copy)]
enum Value<'s> {
    Is(&'s str),
    Below(&'s str),
    Unknown,
}

fn arrow_of(ix: &Ix, n: &Node, contexts: &FxHashMap<(u32, u32), Vec<(&Key, &Done)>>) -> Arrow {
    if n.kind == NodeKind::Class {
        return Arrow {
            takes: ix.built_from(&n.id),
            gives: vec![n.id.clone()],
            runs: ix.runs(&n.id).unwrap_or_default(),
            ..Default::default()
        };
    }
    // a module's own code runs where it is a program (`if __name__ == "__main__":`): what it
    // reads back of what it wrote
    if n.kind == NodeKind::Module {
        let (at, own) = (in_every_context(ix, &n.id, "", contexts, false), in_every_context(ix, &n.id, "", contexts, true));
        return Arrow { reads_back: at.reads_back, own_reads_back: own.reads_back, updates: at.updates, ..Default::default() };
    }
    let ctor = n.ctor;
    let gives = ix.gives(&n.id);
    let (at, own) = (in_every_context(ix, &n.id, "", contexts, false), in_every_context(ix, &n.id, "", contexts, true));
    // a function with no body has no arrow of its own: it takes, gives and changes nothing, its signature being its
    // family's type. What a call of it does at places is what its members do, the coproduct of theirs
    if n.declared {
        return Arrow {
            receiver: n.cls.clone().filter(|_| !ctor && !n.on_class).unwrap_or_default(),
            reads_back: at.reads_back,
            updates: at.updates,
            ..Default::default()
        };
    }
    // a function whose signature does not say what it gives back gives back a value where its callers use one
    let returns_value = n.returns.as_ref().map_or(false, |r| !r.value.is_empty()) || (ix.unsaid(n) && ix.used(&n.id));
    Arrow {
        receiver: n.cls.clone().filter(|_| !ctor && !n.on_class).unwrap_or_default(),
        takes: ix.targets(&n.id, EdgeKind::Takes),
        gives_back: !gives.is_empty() || returns_value,
        gives,
        builds: if ctor { n.cls.clone().unwrap_or_default() } else { String::new() },
        changes: ix.targets(&n.id, EdgeKind::Mutates),
        changed: {
            let mut names: Vec<String> = vec![];
            for v in ix.out(&n.id, EdgeKind::Mutates).filter_map(|e| e.via.clone()) {
                if !names.contains(&v) {
                    names.push(v);
                }
            }
            names
        },
        returns_value,
        reads_back: at.reads_back,
        own_reads_back: own.reads_back,
        updates: at.updates,
        runs: String::new(),
        on: BTreeMap::new(),
    }
}

/// The arrow of every function, method and class, and of a module, where its own code runs; of a method, also what it
/// does at places on each class a route runs it on (`Arrow::on`).
pub fn arrows(g: &Graph) -> BTreeMap<String, Arrow> {
    arrows_in(g, &Ix::new(g), &mut Memo::default())
}

/// What the route that starts at `entry` runs at places, occurrence by occurrence, as `orders` reads it: the route in
/// the context it runs in, nothing above its entry and nothing before it, each call under the chain of calls that leads
/// to it and what ran before it (`Key::of`, `Ix::prior`). An occurrence is named by its path from the entry, as the page
/// names it: the entry, then `/` and the call's place among its body's sites for each call, and `|` and the key of the
/// body for what a call may run in place of the function it reaches (`key`). Each holds the places of the touches its
/// own body runs there (`running`), each once. A call of a function already on the calls is not opened.
pub fn along(g: &Graph, entry: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut a = Along::new(g, entry);
    a.read(entry, entry, "", usize::MAX);
    a.occurrences.into_iter().map(|(at, o)| (at, o.touches.iter().map(|t| t.place().id).collect())).collect()
}

/// One occurrence of a route as `along` reads it: the touches its own body runs there (`running`), and which reading of
/// its body it is, numbered in the order the reader first reads it. Two occurrences with one `reading` run their bodies
/// alike, and all those bodies run (`Key`): they differ at most in which call of a function already on the calls is not
/// opened.
pub struct Occurrence<'g> {
    pub touches: Vec<&'g Touch>,
    pub reading: usize,
}

/// The route that starts at `entry` as `along` reads it, read a part at a time: each occurrence by its name, with one
/// numbering of readings for all of it.
pub struct Along<'g> {
    ix: Ix<'g>,
    entry: String,
    readings: FxHashMap<Key, usize>,
    occurrences: BTreeMap<String, Occurrence<'g>>,
}

impl<'g> Along<'g> {
    /// The route that starts at `entry`, none of it read yet.
    pub fn new(g: &'g Graph, entry: &str) -> Self {
        Along { ix: Ix::new(g), entry: entry.to_string(), readings: FxHashMap::default(), occurrences: BTreeMap::new() }
    }

    /// Reads the part of the route that starts at body `id` run on class `on` (none where that is not known), nothing
    /// above it and nothing before it, down to `depth` calls below it, its occurrences named from `at`: the entry itself,
    /// or a body the route runs that no call in a body's sites leads to (a door of a class the route starts at, what the
    /// entry may run instead). A part read to a depth reads each occurrence above it as the whole route does.
    pub fn read(&mut self, at: &str, id: &str, on: &str, depth: usize) {
        let mut out = Out { depth, readings: &mut self.readings, occurrences: &mut self.occurrences };
        let top = self.entry.as_str();
        occurrences(&self.ix, id, on, at.to_string(), top, &Under::start(self.ix.name(top)), &mut vec![], &mut out);
    }

    /// The occurrence named `at`, where a route read so far has it.
    pub fn occurrence(&self, at: &str) -> Option<&Occurrence<'g>> {
        self.occurrences.get(at)
    }
}

/// Where `occurrences` reads into: how deep, the readings of bodies by their keys, and the occurrences by their names.
struct Out<'a, 'g> {
    depth: usize,
    readings: &'a mut FxHashMap<Key, usize>,
    occurrences: &'a mut BTreeMap<String, Occurrence<'g>>,
}

/// The occurrences below the one named `at` of body `id` run on class `on` under `under` (`along`), into `out`.
#[allow(clippy::too_many_arguments)]
fn occurrences<'g>(ix: &Ix<'g>, id: &str, on: &str, at: String, top: &str, under: &Under, path: &mut Vec<String>, out: &mut Out<'_, 'g>) {
    let Some(&n) = ix.nodes.get(id) else { return };
    let k = Key::of(ix, n, on, under);
    let next = out.readings.len();
    let reading = *out.readings.entry(k.clone()).or_insert(next);
    out.occurrences.insert(at.clone(), Occurrence { touches: running(ix, n, top, &k), reading });
    if path.len() >= out.depth {
        return;
    }
    let calls = ix.calls(k.body, n, on);
    let (prior, off) = (ix.prior(k.body, n, on, &calls), ix.off(k.body, n, on, &calls));
    path.push(id.to_string());
    for ((c, ran), off) in calls.iter().zip(prior.iter()).zip(off.iter()) {
        let before = k.before(ran, off);
        let under = k.under(&before, under.top);
        for (i, (t, tc)) in c.runs.iter().enumerate() {
            if !ix.nodes.contains_key(t.as_str()) || path.contains(t) {
                continue;
            }
            let name = if i == 0 { format!("{at}/{}", c.site) } else { format!("{at}/{}|{}", c.site, key(t, tc)) };
            occurrences(ix, t, tc, name, top, &under, path, out);
        }
    }
    path.pop();
}

/// The arrows, worked out in `done`.
fn arrows_in<'g>(g: &'g Graph, ix: &Ix<'g>, done: &mut Memo) -> BTreeMap<String, Arrow> {
    // a composition is a body as a function's is: its own arrow is what its members take and give
    let kinds =
        |n: &&Node| matches!(n.kind, NodeKind::Module | NodeKind::Class | NodeKind::Function | NodeKind::Method | NodeKind::Composition);
    // the bodies a route runs on a known class
    let on: Vec<(String, String)> = bodies(g)
        .into_keys()
        .filter_map(|k| {
            let (f, c) = split(&k);
            (!c.is_empty()).then(|| (f.to_string(), c.to_string()))
        })
        .collect();
    for round in 1..=ROUNDS {
        for n in g.nodes.iter().filter(kinds) {
            orders(ix, &n.id, "", &n.id, &Under::start(ix.name(&n.id)), Some(&mut *done));
        }
        for (f, c) in &on {
            orders(ix, f, c, f, &Under::start(ix.name(f)), Some(&mut *done));
        }
        if done.done == done.before || round == ROUNDS {
            break;
        }
        done.before = std::mem::take(&mut done.done);
    }
    let contexts = contexts(done);
    let mut out: BTreeMap<String, Arrow> = g.nodes.iter().filter(kinds).map(|n| (n.id.clone(), arrow_of(ix, n, &contexts))).collect();
    for (f, c) in &on {
        let at = in_every_context(ix, f, c, &contexts, false);
        if let Some(a) = out.get_mut(f).filter(|a| a.reads_back != at.reads_back || a.updates != at.updates) {
            a.on.insert(c.clone(), at);
        }
    }
    out.retain(|_, a| *a != Arrow::default());
    out
}

/// For each class, the initializer building a value of it runs (`Arrow::runs`), its own or a base's.
pub fn initializers(g: &Graph) -> HashMap<String, String> {
    let ix = Ix::new(g);
    g.nodes.iter().filter(|n| n.kind == NodeKind::Class).filter_map(|n| ix.runs(&n.id).map(|i| (n.id.clone(), i))).collect()
}

/// What a body's steps make that it may give back: the class a step builds, else what the function it runs gives back,
/// where that is of a type the function itself gives (`n`'s `returns`, a kind or a variant of one, or a type its written
/// return holds as a value as its language reads it: the error of a `Result<T, E>`, `T + E`), or an error its own calls
/// raise or hand on. What the call the body returns as it is gives (`Site::returned`) is compared as its language reads
/// the type: a shape of the same array as one `n` gives, narrower or wider, is of it (`return self.proj(x)` giving
/// `Float[Tensor, *lead 128]` where `n` gives `Float[Tensor, batch 128]`). A value of another type its steps make is no part
/// of what it gives back: a function that gives back a number is made of none of them, and one that gives back a collection
/// of pairs (`Vec<(String, Vec<Where>)>`) gives back pairs of a type the code does not name, none of what they pair. A
/// signature that says nothing of what it gives back, whose callers use what it gives (`Arrow::returns_value`), rules out
/// no type.
fn made_from(ix: &Ix, n: &Node, body: &Body) -> Vec<String> {
    let mut gives = ix.gives(&n.id);
    for s in &n.sites {
        let errors = s.gives.iter().filter(|_| s.raises).map(|g| g.ty.clone()).chain(s.fails.clone());
        for e in errors.filter(|e| !e.is_empty()) {
            if !gives.contains(&e) {
                gives.push(e);
            }
        }
    }
    let holds: HashSet<&str> = n.returns.iter().flat_map(|r| &r.holds).map(String::as_str).collect();
    let names = |t: &str| ix.nodes.get(t).map_or(false, |c| holds.contains(c.name.as_str()));
    // a signature that says nothing of what it gives back rules out no type: every type is one of the unchecked one's
    let unsaid = ix.unsaid(n) && ix.used(&n.id);
    let of = |t: &str| {
        unsaid
            || names(t)
            || gives.iter().any(|g| t == g || ix.mro(t).contains(&g.as_str()) || ix.out(g, EdgeKind::Variant).any(|e| e.dst == t))
    };
    // the functions a call the body returns as it is may run: the one it reaches and those it may run in its place
    let returned: HashSet<String> = body
        .steps()
        .into_iter()
        .filter(|s| s.site.and_then(|i| n.sites.get(i)).is_some_and(|x| x.returned))
        .flat_map(|s| std::iter::once(s.to.clone()).chain(s.instead.iter().map(|k| split(k).0.to_string())))
        .collect();
    let same_array = |t: &str| gives.iter().any(|g| crate::shapes::one_array(t, g));
    let mut callees: Vec<&str> = vec![];
    for t in body.steps().into_iter().map(|s| s.to.as_str()).chain(body.alts.iter().map(|k| split(k).0)) {
        if ix.nodes.contains_key(t) && !callees.contains(&t) {
            callees.push(t);
        }
    }
    let mut out = vec![];
    for c in callees {
        let made = if ix.nodes[c].kind == NodeKind::Class { vec![c.to_string()] } else { ix.gives(c) };
        out.extend(made.into_iter().filter(|t| of(t) || returned.contains(c) && same_array(t)));
    }
    out
}

// ---------- bodies: what a step runs, the same for the agent and the page ----------

/// One step of a body as a route runs it: the function it reaches, or a library's operation
/// (`op:to_numpy`); the class of the value it runs on, when the call says; and the call in the
/// body's `sites` it is, when the body lists its calls.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Step {
    pub to: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub on: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<usize>,
    /// The call says which methods it may run: the one it names through a class (`Cached.read(self)`) or through
    /// `super()` on a value whose class is known, or `to` and those of `instead`. No other override runs in its place,
    /// and each is named by its own class, not by the class of the value.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub named: bool,
    /// What the call may run in place of `to`, by the key of each body, where the class of the value is not known
    /// exactly: for a `super()` call the next method after the class it is written in, along the order of each class
    /// the value may be, on that class; for a call by name on a value the code declares of a class, the method each
    /// class below it runs, where that is another (`Ix::runs_below`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub instead: Vec<String>,
}

impl Step {
    /// A step that runs `to` as a call of it by name does.
    pub fn of(to: &str) -> Self {
        Step { to: to.to_string(), ..Default::default() }
    }

    /// What the call may run in place of `to`, by the key of each body: what its call says, or,
    /// for a method called by name on a value whose class is not known, the overrides `bodies`
    /// gives its body.
    pub fn alts<'b>(&'b self, bodies: &'b BTreeMap<String, Body>) -> &'b [String] {
        match bodies.get(&self.to) {
            _ if self.named => &self.instead,
            Some(b) if self.on.is_empty() => &b.alts,
            _ => &[],
        }
    }

    /// What the call may run in place of `to`, each as a step: the function of each body on the
    /// class of its key. Where the call names its method, each is named too: the next method of a
    /// `super()` call is named by its own class.
    pub fn runs_instead(&self, bodies: &BTreeMap<String, Body>) -> Vec<Step> {
        self.alts(bodies)
            .iter()
            .map(|k| {
                let (to, on) = split(k);
                Step { to: to.to_string(), on: on.to_string(), named: self.named, ..Default::default() }
            })
            .collect()
    }
}

/// A step that is one branch of a choice.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Member {
    #[serde(flatten)]
    pub step: Step,
    pub branch: usize,
}

/// A body's steps in call order; steps in different arms of one choice (an `if`, a `match`, an
/// or-else) are alternatives, one item.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum Item {
    Step(Step),
    /// The arms of one choice that hold steps, each a branch, and what decides each branch, by
    /// branch, as the code writes it. A choice with one such arm is still a choice: its steps run
    /// when it holds, and nothing runs otherwise. An arm that runs no step but those of one choice
    /// inside it is that choice (`A + (B + C) = A + B + C`), so its arms are branches of this one,
    /// each decided by the arms on its path. A choice inside an arm beside other steps of it is a
    /// coproduct inside that arm, an item of its own `within` the branch it stands in.
    Choice {
        choice: u32,
        /// The steps of its branches that stand in no choice inside them.
        members: Vec<Member>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        when: Vec<String>,
        /// The value that picks the branch, where one value picks it (`Node::by`): a choice between a table's entries.
        #[serde(skip_serializing_if = "String::is_empty")]
        by: String,
        /// The arms each branch runs in, by branch, as `Site::arms` names them: from the body's
        /// outermost choice in, through this choice to the branch's last arm.
        arms: Vec<Vec<(u32, u32)>>,
        /// The choice of the body this one stands in an arm of, and the branch of that choice's
        /// item it stands in.
        #[serde(skip_serializing_if = "Option::is_none")]
        within: Option<(u32, usize)>,
    },
}

/// What running a function means, on a value of a known class or not: the overrides a call of it
/// by name may run instead (a call to `Language.parse` runs `Python.parse` or `Rust.parse`, unless
/// the class is known; `Step::alts`), and its own steps.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Body {
    /// The overrides, by the key of the body each runs (`Ix::overrides`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alts: Vec<String>,
    pub items: Vec<Item>,
    /// What an opened body makes the value it gives back from: the classes its steps build and
    /// what the functions they run give back.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub made_from: Vec<String>,
}

impl Body {
    fn is_empty(&self) -> bool {
        self.alts.is_empty() && self.items.is_empty()
    }

    /// Every step, branches included, in call order: by the site of each, else as the items list them.
    pub fn steps(&self) -> Vec<&Step> {
        let mut steps: Vec<&Step> = self
            .items
            .iter()
            .flat_map(|it| match it {
                Item::Step(s) => vec![s],
                Item::Choice { members, .. } => members.iter().map(|m| &m.step).collect(),
            })
            .collect();
        steps.sort_by_key(|s| s.site);
        steps
    }
}

/// The key of a body: the function, and `@` the class it runs on when that is known.
pub fn key(to: &str, on: &str) -> String {
    if on.is_empty() {
        to.to_string()
    } else {
        format!("{to}@{on}")
    }
}

/// The function of a body's key and the class it runs on, none where that is not known.
pub fn split(key: &str) -> (&str, &str) {
    key.split_once('@').unwrap_or((key, ""))
}

/// What a call may run wherever the body it is written in runs, as the route runs it (`Ix::may_run` on a value whose
/// class is not known, `docs/reference/mathematics.md`, "Method resolution order"): building a class runs the initializer
/// along its order; a call by name runs the method it reaches or, for each class below, the one that class runs; a call
/// through a class runs the method its call names and no override of it; a `super()` call runs the next method along the
/// order of each class its value may be. A pass that settles a body by what its calls run asks it here of the graph being
/// built (`builder::settle_parameters`, `builder::settle_fails`), so what a parameter holds and what a call hands on are
/// those of the calls the route draws.
pub struct Runs<'g>(Ix<'g>);

impl<'g> Runs<'g> {
    pub fn new(nodes: &'g IndexMap<String, Node>, edges: &'g [Edge]) -> Self {
        Runs(Ix::of(nodes.values(), edges, vec![]))
    }

    /// The functions of a graph read whole: what a pass over a finished graph asks (`view::reached`).
    pub fn of_graph(g: &'g Graph) -> Self {
        Runs(Ix::new(g))
    }

    /// The functions call `s` may run in a body run on class `on`, each once: one of them runs.
    pub fn on(&self, s: &Site, on: &str) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for (f, _) in self.0.may_run(s, on) {
            if self.0.nodes.contains_key(f.as_str()) && !out.contains(&f) {
                out.push(f);
            }
        }
        out
    }

    /// The classes what a call by name (`Site::runs`) runs is read from in a body run on class `on`: each receiver's order
    /// up to the class where the walk stops. Empty for any other call.
    pub fn read_on(&self, s: &Site, on: &str) -> Vec<String> {
        if s.runs.is_empty() {
            vec![]
        } else {
            self.0.read_by_name(s, on)
        }
    }

    /// The functions call `s` may run, each once: one of them runs.
    pub fn of(&self, s: &Site) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for (f, _) in self.0.may_run(s, "") {
            if self.0.nodes.contains_key(f.as_str()) && !out.contains(&f) {
                out.push(f);
            }
        }
        out
    }
}

/// The edges of a graph by their ends, in the order the graph holds them.
struct Ix<'g> {
    nodes: HashMap<&'g str, &'g Node>,
    out: HashMap<&'g str, Vec<&'g Edge>>,
    into: HashMap<&'g str, Vec<&'g Edge>>,
    /// Each class's method resolution order, worked out once.
    mro: RefCell<HashMap<&'g str, Vec<&'g str>>>,
    /// What each part's language leaves its author to write, by the part's id, the first part's for a node of none.
    leaves: Vec<(&'g str, Leaves)>,
    /// The callers a touch of each body or of what it may run is made whole by (`Touch::by`), by the
    /// body, by their numbers (`Ix::name`): the only functions on a chain of calls that change what it touches below them.
    consulted: RefCell<FxHashMap<(u32, u32), Rc<BTreeSet<u32>>>>,
    /// The names of bodies, classes and places, each by its number (`Ix::name`).
    names: RefCell<Names>,
    /// The place of each touch, by the touch's address in the graph (`Touch::place`).
    places: RefCell<FxHashMap<*const Touch, u32>>,
    /// The calls of each body, with what each may run (`Ix::may_run`), by the body.
    calls: RefCell<FxHashMap<(u32, u32), Rc<[Call]>>>,
    /// The functions some touch names as a caller that makes its path whole (`Touch::by`): the conditions what ran
    /// before a step is kept of.
    conditions: RefCell<Option<Rc<FxHashSet<u32>>>>,
    /// The conditions each body may run, itself included, by the body (`Ix::ran`).
    ran: RefCell<FxHashMap<(u32, u32), Rc<BTreeSet<u32>>>>,
    /// The classes whose constructors each body may run, by the body, and by the function on a class not known
    /// (`Ix::builds`).
    built: RefCell<FxHashMap<(u32, u32), Rc<BTreeSet<u32>>>>,
    builds: RefCell<FxHashMap<u32, Rc<BTreeSet<u32>>>>,
    /// The classes the conditions consulted below each body set up, by the body (`Ix::asked`).
    asked: RefCell<FxHashMap<(u32, u32), Rc<BTreeSet<u32>>>>,
    /// What ran before each call of each body inside it, by the body (`Ix::prior`).
    prior: RefCell<FxHashMap<(u32, u32), Rc<[Box<[u32]>]>>>,
    /// The set-ups that cannot have built the value each call of each body runs on, by the body (`Ix::off`).
    off: RefCell<FxHashMap<(u32, u32), Rc<[Box<[u32]>]>>>,
    /// The conditions that set up the object of a method each body may run, and that method consults, by the body
    /// (`Ix::set_up`).
    set_up: RefCell<FxHashMap<(u32, u32), Rc<BTreeSet<u32>>>>,
}

/// Names numbered in the order they are first asked for: the same text, the same number.
#[derive(Default)]
struct Names {
    number: FxHashMap<String, u32>,
    text: Vec<String>,
}

/// A call in a body run on a class: its place among the body's sites, its line, what it may run, one of them, each on
/// the class it runs on, and the arms of the choices it stands in (`Site::arms`).
struct Call {
    site: usize,
    line: u32,
    runs: Vec<(String, String)>,
    arms: Vec<(u32, u32)>,
}

impl<'g> Ix<'g> {
    fn new(g: &'g Graph) -> Self {
        Ix::of(&g.nodes, &g.edges, g.parts.iter().map(|p| (p.id.as_str(), p.leaves)).collect())
    }

    fn of(nodes: impl IntoIterator<Item = &'g Node>, edges: &'g [Edge], leaves: Vec<(&'g str, Leaves)>) -> Self {
        let mut out: HashMap<&str, Vec<&Edge>> = HashMap::new();
        let mut into: HashMap<&str, Vec<&Edge>> = HashMap::new();
        for e in edges {
            out.entry(e.src.as_str()).or_default().push(e);
            into.entry(e.dst.as_str()).or_default().push(e);
        }
        Ix {
            nodes: nodes.into_iter().map(|n| (n.id.as_str(), n)).collect(),
            out,
            into,
            mro: RefCell::default(),
            leaves,
            consulted: RefCell::default(),
            names: RefCell::default(),
            places: RefCell::default(),
            calls: RefCell::default(),
            conditions: RefCell::default(),
            ran: RefCell::default(),
            built: RefCell::default(),
            builds: RefCell::default(),
            asked: RefCell::default(),
            prior: RefCell::default(),
            off: RefCell::default(),
            set_up: RefCell::default(),
        }
    }

    /// The number of a name: of a function, a class or a place.
    fn name(&self, text: &str) -> u32 {
        if let Some(&n) = self.names.borrow().number.get(text) {
            return n;
        }
        let mut names = self.names.borrow_mut();
        let n = names.text.len() as u32;
        names.text.push(text.to_string());
        names.number.insert(text.to_string(), n);
        n
    }

    /// The name of a number `name` gave.
    fn named(&self, n: u32) -> String {
        self.names.borrow().text[n as usize].clone()
    }

    /// The number of the place a touch of the graph is at.
    fn place_of(&self, t: &'g Touch) -> u32 {
        let at: *const Touch = t;
        if let Some(&p) = self.places.borrow().get(&at) {
            return p;
        }
        let p = self.name(&t.place().id);
        self.places.borrow_mut().insert(at, p);
        p
    }

    /// The calls of body `n` run on class `on`, numbered `body`, in the order it holds them: worked out once a body.
    fn calls(&self, body: (u32, u32), n: &Node, on: &str) -> Rc<[Call]> {
        if let Some(c) = self.calls.borrow().get(&body) {
            return c.clone();
        }
        let calls: Rc<[Call]> = n
            .sites
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.to.is_empty() || !s.runs.is_empty())
            .map(|(site, s)| Call { site, line: s.line, runs: self.may_run(s, on), arms: s.arms.clone() })
            .collect();
        self.calls.borrow_mut().insert(body, calls.clone());
        calls
    }

    /// What `own` says of body `id` run on class `on`, numbered `root`, and of every body its calls may run (`may_run`),
    /// through every call, together: worked out once a body in `cache`, a body already worked out answering for all it
    /// runs.
    fn closure(
        &self,
        cache: &RefCell<FxHashMap<(u32, u32), Rc<BTreeSet<u32>>>>,
        root: (u32, u32),
        id: &str,
        on: &str,
        own: &dyn Fn(&Node, &str) -> Vec<u32>,
    ) -> Rc<BTreeSet<u32>> {
        if let Some(c) = cache.borrow().get(&root) {
            return c.clone();
        }
        let mut out: BTreeSet<u32> = BTreeSet::new();
        let mut seen: FxHashSet<(u32, u32)> = FxHashSet::from_iter([root]);
        let mut stack: Vec<(String, String)> = vec![(id.to_string(), on.to_string())];
        while let Some((f, c)) = stack.pop() {
            let k = (self.name(&f), self.name(&c));
            if k != root {
                if let Some(done) = cache.borrow().get(&k) {
                    out.extend(done.iter().copied());
                    continue;
                }
            }
            let Some(&n) = self.nodes.get(f.as_str()) else { continue };
            out.extend(own(n, &c));
            for call in self.calls(k, n, &c).iter() {
                for (t, tc) in &call.runs {
                    if seen.insert((self.name(t), self.name(tc))) {
                        stack.push((t.clone(), tc.clone()));
                    }
                }
            }
        }
        let out = Rc::new(out);
        cache.borrow_mut().insert(root, out.clone());
        out
    }

    /// The callers that make a touch whole in body `id` run on class `on`, numbered `root`, or in any body its calls may
    /// run (`may_run`), through every call.
    fn consulted(&self, root: (u32, u32), id: &str, on: &str) -> Rc<BTreeSet<u32>> {
        self.closure(&self.consulted, root, id, on, &|n, _| {
            n.touches.iter().flat_map(|t| t.by.iter().flat_map(Both::names)).map(|f| self.name(f)).collect()
        })
    }

    /// The functions some touch names as a caller that makes its path whole, the conditions of `Touch::by` that a route
    /// meets by reaching them.
    fn conditions(&self) -> Rc<FxHashSet<u32>> {
        if let Some(c) = self.conditions.borrow().as_ref() {
            return c.clone();
        }
        let all: FxHashSet<u32> =
            self.nodes.values().flat_map(|n| &n.touches).flat_map(|t| &t.by).flat_map(Both::members).map(|f| self.name(f)).collect();
        let all = Rc::new(all);
        *self.conditions.borrow_mut() = Some(all.clone());
        all
    }

    /// The conditions body `id` run on class `on`, numbered `root`, may run, itself included: what has run once a call of
    /// it has.
    fn ran(&self, root: (u32, u32), id: &str, on: &str) -> Rc<BTreeSet<u32>> {
        let conditions = self.conditions();
        self.closure(&self.ran, root, id, on, &|n, _| Some(self.name(&n.id)).filter(|f| conditions.contains(f)).into_iter().collect())
    }

    /// The classes whose constructors function `f` may run, itself and each override a call of it by name may run in its
    /// place included: the objects a call of it sets up.
    fn builds(&self, f: &str) -> Rc<BTreeSet<u32>> {
        self.builds_of(self.name(f))
    }

    /// The classes whose constructors the function numbered `x` may run (`builds`).
    fn builds_of(&self, x: u32) -> Rc<BTreeSet<u32>> {
        if let Some(b) = self.builds.borrow().get(&x) {
            return b.clone();
        }
        let f = self.named(x);
        let f = f.as_str();
        // the classes a body builds objects of: its own where it is a constructor, and each class it calls that has no
        // constructor of its own (a struct's literal, `Shelf { root }`, is a call of the struct); the plan reads it alike
        // (`madeIn` in `viewer/plan.js`)
        let ctor = |n: &Node, on: &str| {
            let literal = n
                .sites
                .iter()
                .filter(|s| self.nodes.get(s.to.as_str()).is_some_and(|k| k.kind == NodeKind::Class) && self.may_run(s, on).is_empty());
            n.cls.as_deref().filter(|_| n.ctor).into_iter().chain(literal.map(|s| s.to.as_str())).map(|c| self.name(c)).collect()
        };
        let mut bodies: Vec<(String, String)> = vec![(f.to_string(), String::new())];
        if let Some(&n) = self.nodes.get(f) {
            bodies.extend(self.overrides(n).iter().map(|k| split(k)).map(|(g, c)| (g.to_string(), c.to_string())));
        }
        let mut out: BTreeSet<u32> = BTreeSet::new();
        for (g, c) in &bodies {
            out.extend(self.closure(&self.built, (self.name(g), self.name(c)), g, c, &ctor).iter().copied());
        }
        let out = Rc::new(out);
        self.builds.borrow_mut().insert(x, out.clone());
        out
    }

    /// What ran before each call of body `n` run on class `on`, numbered `root` (its `calls`), inside the body, each by its
    /// number (mathematics.md, "Who makes a path whole"): each call that ran earlier in the same run of it, with all it may
    /// run. A call before it in the body runs before it unless a choice holds the two in different arms (`Site::arms`); in a
    /// loop that holds both, any call of the loop has run before it, whichever stands first, since a later round runs
    /// after an earlier one. The plan reads it alike (`ranInside` in `viewer/plan.js`). Of what ran it keeps the
    /// conditions the body consults (`consulted`), the only ones a touch below it names: worked out once a body.
    fn prior(&self, root: (u32, u32), n: &Node, on: &str, calls: &[Call]) -> Rc<[Box<[u32]>]> {
        if let Some(p) = self.prior.borrow().get(&root) {
            return p.clone();
        }
        let consulted = self.consulted(root, &n.id, on);
        let runs: Vec<BTreeSet<u32>> = calls
            .iter()
            // a body that consults no condition asks nothing of what ran
            .filter(|_| !consulted.is_empty())
            .map(|c| {
                let ran = c.runs.iter().map(|(t, tc)| self.ran((self.name(t), self.name(tc)), t, tc));
                // of what ran, a condition holds through having run only where it set an object up
                let kept = |f: &u32| consulted.contains(f) && !self.builds_of(*f).is_empty();
                ran.flat_map(|r| r.iter().copied().filter(kept).collect::<Vec<_>>()).collect()
            })
            .collect();
        let apart = |a: &Call, b: &Call| a.arms.iter().any(|(c, x)| b.arms.iter().any(|(d, y)| c == d && x != y));
        let looped = |a: &Call, b: &Call| n.loop_lines.iter().any(|&(s, e)| s <= a.line.min(b.line) && a.line.max(b.line) <= e);
        let prior: Rc<[Box<[u32]>]> = calls
            .iter()
            .map(|x| {
                let mut ran: BTreeSet<u32> = BTreeSet::new();
                for (y, r) in calls.iter().zip(&runs).filter(|(_, r)| !r.is_empty()) {
                    if (y.site < x.site && !apart(y, x)) || looped(y, x) {
                        ran.extend(r.iter().copied());
                    }
                }
                // what the call's callees consult is all a condition can matter to below it
                if !ran.is_empty() {
                    let below: Vec<Rc<BTreeSet<u32>>> =
                        x.runs.iter().map(|(t, tc)| self.consulted((self.name(t), self.name(tc)), t, tc)).collect();
                    ran.retain(|f| below.iter().any(|c| c.contains(f)));
                }
                ran.into_iter().collect()
            })
            .collect();
        self.prior.borrow_mut().insert(root, prior.clone());
        prior
    }

    /// The set-ups that cannot have built the value each call of body `n` run on class `on`, numbered `root`, runs on (its
    /// `calls`), each by its number (mathematics.md, "Who makes a path whole"): of the conditions the body consults, those
    /// that set up an object of the class of the method the call names and that none of the steps the value may be made of
    /// runs (`receiver_makers`). A set-up holds for a method only where the value the method runs on may be one it built;
    /// where the body does not say which value that is, none is ruled out. Worked out once a body.
    fn off(&self, root: (u32, u32), n: &Node, on: &str, calls: &[Call]) -> Rc<[Box<[u32]>]> {
        if let Some(o) = self.off.borrow().get(&root) {
            return o.clone();
        }
        let consulted = self.consulted(root, &n.id, on);
        let off: Rc<[Box<[u32]>]> = calls
            .iter()
            .map(|c| {
                let site = &n.sites[c.site];
                let Some(cls) = self.nodes.get(site.to.as_str()).filter(|m| !m.ctor).and_then(|m| m.cls.as_deref()) else {
                    return Box::default();
                };
                let cls = self.name(cls);
                let builders: Vec<u32> = consulted.iter().copied().filter(|g| self.builds_of(*g).contains(&cls)).collect();
                if builders.is_empty() {
                    return Box::default();
                }
                let Some(made) = receiver_makers(n, c.site) else { return Box::default() };
                let mut ran: BTreeSet<u32> = BTreeSet::new();
                for m in calls.iter().filter(|m| made.contains(&m.site)) {
                    for (t, tc) in &m.runs {
                        ran.extend(self.ran((self.name(t), self.name(tc)), t, tc).iter().copied());
                    }
                }
                builders.into_iter().filter(|g| !ran.contains(g)).collect()
            })
            .collect();
        self.off.borrow_mut().insert(root, off.clone());
        off
    }

    /// The conditions that set up the object of a method body `id` run on class `on`, numbered `root`, may run (itself
    /// included), each one that method consults and whose calls reach a constructor of its class: of what ran before the
    /// body, only these can hold in such a method or below it (`holds`), besides those that set up a class already on the
    /// chain.
    fn set_up(&self, root: (u32, u32), id: &str, on: &str) -> Rc<BTreeSet<u32>> {
        self.closure(&self.set_up, root, id, on, &|n, c| {
            let Some(cls) = n.cls.as_deref().filter(|_| !n.ctor).map(|c| self.name(c)) else { return vec![] };
            let consulted = self.consulted((self.name(&n.id), self.name(c)), &n.id, c);
            consulted.iter().copied().filter(|g| self.builds_of(*g).contains(&cls)).collect()
        })
    }

    /// The classes the conditions consulted in body `id` run on class `on`, numbered `root`, set up (`consulted`,
    /// `builds`): the classes of the methods on a chain that what the body runs asks about.
    fn asked(&self, root: (u32, u32), id: &str, on: &str) -> Rc<BTreeSet<u32>> {
        if let Some(a) = self.asked.borrow().get(&root) {
            return a.clone();
        }
        let consulted = self.consulted(root, id, on);
        let mut out: BTreeSet<u32> = BTreeSet::new();
        for &g in consulted.iter() {
            out.extend(self.builds_of(g).iter().copied());
        }
        let out = Rc::new(out);
        self.asked.borrow_mut().insert(root, out.clone());
        out
    }

    /// Whether `n`'s signature does not say what it gives back: its language leaves that to the author, and the author
    /// left it out or wrote the unchecked type. A constructor gives its class.
    fn unsaid(&self, n: &Node) -> bool {
        let leaves = self.leaves.iter().find(|(p, _)| *p == n.part).or(self.leaves.first()).map_or(Leaves::default(), |(_, l)| *l);
        matches!(n.kind, NodeKind::Function | NodeKind::Method)
            && leaves.returns
            && !n.ctor
            && !n.returns.as_ref().map_or(false, crate::model::Returns::says)
    }

    /// Whether a caller uses what a call of `id` gives back.
    fn used(&self, id: &str) -> bool {
        self.into.get(id).into_iter().flatten().any(|e| e.kind == EdgeKind::Calls && e.uses)
    }

    fn out(&self, id: &str, kind: EdgeKind) -> impl Iterator<Item = &'g Edge> + '_ {
        self.out.get(id).into_iter().flatten().copied().filter(move |e| e.kind == kind)
    }

    /// What a call to a method by name may run in its place, on a value whose class is not known,
    /// by the key of the body each runs: for each class the value may be, the method's own or one
    /// below it, the method that class runs for the name along its order (`method_on`), each once,
    /// on the values that run it. A method of a class below the method's own runs on any value of
    /// its class, all of which the call may be handed: its body is read where the class is not
    /// known. One of a class beside it runs on the classes below both, the class that runs it: in a
    /// diamond `D(B, C)` over `A` a call of `C.f` may run `B.f` on a `D`, though `B` is not below
    /// `C`, and there its `super().f()` runs `C.f`.
    fn overrides(&self, n: &Node) -> Vec<String> {
        let Some(cls) = n.cls.as_deref() else { return vec![] };
        let mut out: Vec<String> = vec![];
        for (m, c) in self.runs_below(cls, &n.name).into_iter().filter(|(m, _)| *m != n.id) {
            let k = key(&m, &c);
            if !out.contains(&k) {
                out.push(k);
            }
        }
        out
    }

    /// The classes below `cls`, each once, nearest first along each line of descent.
    fn below(&self, cls: &str) -> Vec<String> {
        let (mut out, mut stack, mut seen) = (vec![], vec![cls.to_string()], HashSet::from([cls.to_string()]));
        while let Some(c) = stack.pop() {
            for e in self.into.get(c.as_str()).into_iter().flatten().filter(|e| e.kind == EdgeKind::Inherits) {
                if seen.insert(e.src.clone()) {
                    stack.push(e.src.clone());
                    out.push(e.src.clone());
                }
            }
        }
        out
    }

    /// The method a value of class `on` runs for `name`: the first along its method resolution
    /// order that defines it, its class's own before a base's.
    fn method_on(&self, on: &str, name: &str) -> Option<String> {
        self.mro(on).into_iter().map(|c| format!("{c}.{name}")).find(|m| self.nodes.contains_key(m.as_str()))
    }

    /// The method a `super()` call written in class `after` runs for `name` on a value of class
    /// `on`: the first along `on`'s method resolution order after `after` that defines it.
    fn method_after(&self, on: &str, after: &str, name: &str) -> Option<String> {
        self.mro(on)
            .into_iter()
            .skip_while(|c| *c != after)
            .skip(1)
            .map(|c| format!("{c}.{name}"))
            .find(|m| self.nodes.contains_key(m.as_str()))
    }

    /// The method resolution order along `inherits` (`model::linearization`): the class, then
    /// its ancestors nearest first.
    fn mro(&self, cls: &str) -> Vec<&'g str> {
        let Some(cls) = self.nodes.get_key_value(cls).map(|(k, _)| *k).or_else(|| self.out.get_key_value(cls).map(|(k, _)| *k)) else {
            return vec![];
        };
        let bases = |c: &'g str| self.out(c, EdgeKind::Inherits).map(|e| e.dst.as_str()).collect();
        crate::model::linearization(cls, &bases, &mut self.mro.borrow_mut())
    }
}

/// The steps in call order, the steps of each choice together, by branch, with what decides each
/// branch (`whens`, as `Node::whens` holds them). A choice is a coproduct of its arms
/// (`docs/reference/mathematics.md`, "Coproducts"), and the arms each step sits in (`Site::arms`)
/// are the path to it through the choices of the body. Where an arm runs no step but those of one
/// choice inside it, the arm is that choice, and its arms are branches of the choice around it, each
/// run where every arm on its path holds (`A + (B + C) = A + B + C`: an `else` whose only statement
/// is an `if`, or an `except` inside an `if`). A choice inside an arm beside other steps of that arm
/// is a coproduct inside the arm: an item of its own, within the branch it stands in, after the
/// item it stands in.
fn grouped(steps: Vec<(Step, Vec<(u32, u32)>)>, whens: &[(u32, u32, String)]) -> Vec<Item> {
    // the arm a path reaches, and whether every step that runs in it runs in the one choice `c` inside it
    let only = |arm: &[(u32, u32)], c: u32| {
        steps.iter().filter(|(_, a)| a.starts_with(arm)).all(|(_, a)| a.get(arm.len()).is_some_and(|x| x.0 == c))
    };
    struct Group {
        branches: Vec<Vec<(u32, u32)>>,
        depth: usize,
        members: Vec<Member>,
        within: Option<(u32, Vec<(u32, u32)>)>,
    }
    let mut groups: IndexMap<u32, Group> = IndexMap::new();
    let branch = |g: &mut Group, p: &[(u32, u32)]| match g.branches.iter().position(|b| b == p) {
        Some(i) => i,
        None => {
            g.branches.push(p.to_vec());
            g.branches.len() - 1
        }
    };
    // a top-level item: a step, or the choice by its number
    let mut order: Vec<Result<Step, u32>> = vec![];
    for (step, arms) in &steps {
        if arms.is_empty() {
            order.push(Ok(step.clone()));
            continue;
        }
        // the depth on the path of the choice whose item each choice on it is in
        let mut own = vec![0usize; arms.len()];
        for j in 1..arms.len() {
            own[j] = if only(&arms[..j], arms[j].0) { own[j - 1] } else { j };
        }
        for j in (0..arms.len()).filter(|&j| own[j] == j) {
            let k = arms[j].0;
            if !groups.contains_key(&k) {
                let within = (j > 0).then(|| (arms[own[j - 1]].0, arms[..j].to_vec()));
                groups.insert(k, Group { branches: vec![], depth: j, members: vec![], within });
                if j == 0 {
                    order.push(Err(k));
                }
            }
            if j > 0 {
                branch(&mut groups[&arms[own[j - 1]].0], &arms[..j]);
            }
        }
        let g = &mut groups[&arms[own[arms.len() - 1]].0];
        let b = branch(g, arms);
        g.members.push(Member { step: step.clone(), branch: b });
    }
    // what decides a branch, from its choice in: every arm on its path, an `except` inside an `if`
    let words = |p: &[(u32, u32)]| {
        p.iter().filter_map(|(c, a)| whens.iter().find(|w| w.0 == *c && w.1 == *a).map(|w| w.2.as_str())).collect::<Vec<_>>().join(" · ")
    };
    let item = |k: u32| {
        let g = &groups[&k];
        let when: Vec<String> = g.branches.iter().map(|p| words(&p[g.depth..])).collect();
        let within = g.within.as_ref().map(|(c, p)| (*c, groups[c].branches.iter().position(|b| b == p).unwrap_or(0)));
        Item::Choice {
            choice: k,
            members: g.members.clone(),
            when: if when.iter().all(String::is_empty) { vec![] } else { when },
            by: String::new(),
            arms: g.branches.clone(),
            within,
        }
    };
    // a choice inside an arm comes after the item it stands in
    let mut items = vec![];
    for o in order {
        match o {
            Ok(s) => items.push(Item::Step(s)),
            Err(k) => {
                let mut todo = vec![k];
                while let Some(c) = todo.pop() {
                    items.push(item(c));
                    let inner: Vec<u32> =
                        groups.iter().filter(|(_, g)| g.within.as_ref().is_some_and(|w| w.0 == c)).map(|(k, _)| *k).collect();
                    todo.extend(inner.into_iter().rev());
                }
            }
        }
    }
    items
}

/// What a function runs on a value of class `on`: its calls as the body lists them, each method
/// call on a known class that class's method, a call through a class the method it names, and a
/// `super()` call the next method after its class along the value's order; or, where the body
/// lists no calls, what the call graph says. A library class (an export) runs its constructor and
/// its public methods.
fn body_of(ix: &Ix, n: &Node, on: &str) -> Body {
    let alts = if on.is_empty() { ix.overrides(n) } else { vec![] };
    if !n.sites.is_empty() {
        let steps = n
            .sites
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                if !s.runs.is_empty() {
                    let step = ix.step_by_name(s, on);
                    let step = match step.to.is_empty() {
                        true => Step { to: format!("op:{}", s.op), on: String::new(), instead: vec![], ..step },
                        false => step,
                    };
                    return Some((Step { site: Some(i), ..step }, s.arms.clone()));
                }
                let to = match ix.nodes.get(s.to.as_str()) {
                    _ if s.to.is_empty() => format!("op:{}", s.op),
                    Some(_) => s.to.clone(),
                    // a call into a library's code the graph does not hold is the library's
                    // operation: a step where the body keeps what it gives
                    None if !s.gives.is_empty() => format!("op:{}", s.to.rsplit('.').next().unwrap_or(&s.to)),
                    None => return None,
                };
                let step = match ix.nodes.get(s.to.as_str()).filter(|m| m.cls.is_some()) {
                    Some(m) => ix.step_of(s, m, on),
                    None => {
                        let runs_on = match Ix::value_of(s, on) {
                            Value::Is(c) | Value::Below(c) => c,
                            Value::Unknown => "",
                        };
                        Step { to, on: runs_on.to_string(), ..Default::default() }
                    }
                };
                Some((Step { site: Some(i), ..step }, s.arms.clone()))
            })
            .collect();
        return Body { alts, items: decided(grouped(steps, &n.whens), &n.by), made_from: vec![] };
    }
    let callees: Vec<String> = if n.kind == NodeKind::Class && n.entry.is_some() {
        let ctor = ix.runs(&n.id);
        let mut out: Vec<String> = ctor.iter().cloned().collect();
        // a class with no methods is built from its fields: its constructor, the class itself, is the door that builds it
        // (`Order(id=..)`, `Order { id }`, a literal of its shape), as an initializer is
        if ctor.is_none() && n.methods.is_empty() {
            out.push(n.id.clone());
        }
        // the initializer building it runs, its own or a base's, and its public methods, the initializer once
        out.extend(
            ix.out(&n.id, EdgeKind::Contains)
                .map(|e| e.dst.clone())
                .filter(|m| Some(m) != ctor.as_ref())
                .filter(|m| ix.nodes.get(m.as_str()).map_or(false, |m| m.kind == NodeKind::Method && !m.private)),
        );
        out
    } else {
        let mut seen = HashSet::new();
        ix.out
            .get(n.id.as_str())
            .into_iter()
            .flatten()
            .filter(|e| matches!(e.kind, EdgeKind::Calls | EdgeKind::Instantiates) && ix.nodes.contains_key(e.dst.as_str()))
            .map(|e| e.dst.clone())
            .filter(|d| seen.insert(d.clone()) && !alts.contains(d))
            .collect()
    };
    let mut arms: HashMap<&str, Vec<(u32, u32)>> = HashMap::new();
    for e in ix
        .out
        .get(n.id.as_str())
        .into_iter()
        .flatten()
        .filter(|e| matches!(e.kind, EdgeKind::Calls | EdgeKind::Instantiates) && !e.arms.is_empty())
    {
        arms.entry(e.dst.as_str()).or_insert_with(|| e.arms.clone());
    }
    let steps = callees.iter().map(|c| (Step::of(c), arms.get(c.as_str()).cloned().unwrap_or_default())).collect();
    Body { alts, items: decided(grouped(steps, &n.whens), &n.by), made_from: vec![] }
}

/// The items of a body, each choice one value picks the branch of named by that value (`Node::by`).
fn decided(mut items: Vec<Item>, picked: &[(u32, String)]) -> Vec<Item> {
    for it in items.iter_mut() {
        if let Item::Choice { choice, by, .. } = it {
            if let Some((_, v)) = picked.iter().find(|(k, _)| k == choice) {
                by.clone_from(v);
            }
        }
    }
    items
}

/// The body of every function, and of every function on each class a step or what it may run
/// instead runs it on, by `key`: what a route through it runs, for whoever reads the route. A
/// Makefile target runs the targets and commands its recipe names.
pub fn bodies(g: &Graph) -> BTreeMap<String, Body> {
    let ix = Ix::new(g);
    let mut out = BTreeMap::new();
    for t in &g.make {
        let items: Vec<Item> = t
            .calls
            .iter()
            .filter(|c| ix.nodes.contains_key(c.as_str()) || g.make.iter().any(|m| &m.id == *c))
            .map(|c| Item::Step(Step::of(c)))
            .collect();
        if !items.is_empty() {
            out.insert(t.id.clone(), Body { alts: vec![], items, made_from: vec![] });
        }
    }
    let mut todo: Vec<(String, String)> = g.nodes.iter().rev().map(|n| (n.id.clone(), String::new())).collect();
    let mut seen = HashSet::new();
    while let Some((f, on)) = todo.pop() {
        let k = key(&f, &on);
        if !seen.insert(k.clone()) {
            continue;
        }
        let Some(n) = ix.nodes.get(f.as_str()) else { continue };
        let mut body = body_of(&ix, n, &on);
        for s in body.steps().into_iter().filter(|s| !s.on.is_empty()) {
            todo.push((s.to.clone(), s.on.clone()));
        }
        for k in body.alts.iter().chain(body.steps().into_iter().flat_map(|s| s.instead.iter())) {
            let (to, on) = split(k);
            if !on.is_empty() {
                todo.push((to.to_string(), on.to_string()));
            }
        }
        body.made_from = made_from(&ix, n, &body);
        if !body.is_empty() {
            out.insert(k, body);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(to: &str, op: &str, span: (u32, u32), hands: Vec<Held>, gives: Vec<Held>) -> Site {
        Site { to: to.into(), op: op.into(), span, hands, gives, ..Default::default() }
    }

    fn at(ty: &str, name: &str, at: u32) -> Held {
        Held { at, ..Held::new(ty, name) }
    }

    /// `lang = detect(opts).ok_or_else(..)`: `detect` is handed `opts` and gives `lang`; the
    /// unwrapping between them is an identity.
    #[test]
    fn a_nested_call_hands_its_result_on() {
        let mut sites = vec![
            site("detect", "", (10, 22), vec![at("Options", "opts", 17)], vec![]),
            site("", "ok_or_else", (10, 40), vec![at("Options", "opts", 17)], vec![Held::new("Language", "lang")]),
        ];
        let gives_class = HashMap::from([("detect".to_string(), "Language".to_string())]);
        nest(&mut sites, &gives_class);
        assert_eq!(sites[1].hands, [Held::new("Language", "#0")], "the outer call is handed the inner one's result, not its arguments");
        drop_identities(&mut sites);
        assert_eq!(sites.len(), 1, "an identity is not drawn");
        assert_eq!(
            (sites[0].hands.clone(), sites[0].gives.clone()),
            (vec![Held::new("Options", "opts")], vec![Held::new("Language", "lang")])
        );
    }

    /// `f(g(x), y)`: `g` takes `x`, `f` takes what `g` gives and `y`.
    #[test]
    fn composition_is_wired() {
        let mut sites = vec![
            site("g", "", (2, 6), vec![at("X", "x", 4)], vec![]),
            site("f", "", (0, 10), vec![at("X", "x", 4), at("Y", "y", 8)], vec![]),
        ];
        nest(&mut sites, &HashMap::from([("g".to_string(), "Z".to_string())]));
        assert_eq!(sites[0].gives, [Held::new("Z", "#0")]);
        assert_eq!(sites[1].hands, [Held::new("Y", "y"), Held::new("Z", "#0")]);
    }

    /// Two commands that start with the same words are two places, and two touches of a body:
    /// a place is named by all of its text, and only its label is cut, where it is drawn.
    #[test]
    fn a_place_is_named_by_all_of_its_text() {
        let run = |what: &str| Touch { what: what.into(), ..Touch::new(World::Process, None) };
        let (since, until) = (run("git log --format=%H --since=yesterday"), run("git log --format=%H --until=today"));
        assert_ne!(since.place().id, until.place().id);
        assert_eq!(since.place().label, until.place().label, "both drawn as `git log --format=%H …`");
        let mut b = crate::builder::GraphBuilder::default();
        b.add_node(crate::model::Node { id: "f".into(), ..Default::default() });
        b.touch("f", since);
        b.touch("f", until);
        assert_eq!(b.nodes["f"].touches.len(), 2);
    }

    /// A place one arm of a choice writes and another reads is found and changed: the write never runs before
    /// the read. Written in an arm and read after the choice, it is made sure of; written in one choice and read
    /// in a later one, the write may run first. Neither of those changes what was found.
    /// A choice is a coproduct of its arms (mathematics.md, "Coproducts"), and coproducts are associative: an arm that runs
    /// nothing but one choice inside it is that choice, `A + (B + C) = A + B + C`, so `if a: x() else: (if b: y() else: z())`
    /// is the one item `if a: x() elif b: y() else: z()` is, three branches decided alike. A choice beside another step of
    /// its arm is a coproduct inside that arm, `x ; (y + 1)`, an item within the branch it stands in, never another branch
    /// beside it (#357).
    #[test]
    fn a_choice_that_is_an_arm_is_one_coproduct_with_the_one_around_it() {
        let step = |i: usize| Step { site: Some(i), ..Step::of(&format!("f{i}")) };
        let shape = |items: &[Item]| -> Vec<(Vec<(String, usize)>, Vec<String>, Option<(u32, usize)>)> {
            items
                .iter()
                .map(|it| match it {
                    Item::Step(s) => (vec![(s.to.clone(), 0)], vec![], None),
                    Item::Choice { members, when, within, .. } => {
                        (members.iter().map(|m| (m.step.to.clone(), m.branch)).collect(), when.clone(), *within)
                    }
                })
                .collect()
        };
        let w = |c: u32, a: u32, t: &str| (c, a, t.to_string());
        let nested = grouped(
            vec![(step(0), vec![(0, 0)]), (step(1), vec![(0, 1), (1, 0)]), (step(2), vec![(0, 1), (1, 1)])],
            &[w(0, 0, "a"), w(0, 1, "otherwise"), w(1, 0, "b"), w(1, 1, "otherwise")],
        );
        let elif = grouped(
            vec![(step(0), vec![(0, 0)]), (step(1), vec![(0, 1)]), (step(2), vec![(0, 2)])],
            &[w(0, 0, "a"), w(0, 1, "otherwise · b"), w(0, 2, "otherwise · otherwise")],
        );
        assert_eq!(shape(&nested), shape(&elif));
        assert_eq!(nested.len(), 1);
        // `if a: x(); if b: y()`: the choice of `b` stands in the arm of `a`, beside `x`
        let inside = grouped(vec![(step(0), vec![(0, 0)]), (step(1), vec![(0, 0), (1, 0)])], &[w(0, 0, "a"), w(1, 0, "b")]);
        assert_eq!(
            shape(&inside),
            [
                (vec![("f0".to_string(), 0)], vec!["a".to_string()], None),
                (vec![("f1".to_string(), 0)], vec!["b".to_string()], Some((0, 0)))
            ]
        );
    }

    #[test]
    fn arms_of_one_choice_never_run_one_after_the_other() {
        let updated = |arms: Vec<((u32, u32), u32)>, read: u32| {
            let touch = |dir, line| Touch { artifact: "a.csv".into(), line, ..Touch::new(World::Disk, Some(dir)) };
            let (arm_lines, arm_choices) = arms.into_iter().unzip();
            let f = crate::model::Node {
                id: "f".into(),
                kind: NodeKind::Function,
                touches: vec![touch(Dir::Write, 3), touch(Dir::Read, read)],
                arm_lines,
                arm_choices,
                ..Default::default()
            };
            let g = Graph { nodes: vec![f], ..Default::default() };
            arrows(&g).get("f").map_or(vec![], |a| a.updates.clone())
        };
        assert_eq!(updated(vec![((3, 3), 1), ((4, 4), 1)], 4), ["w:File:a.csv"], "two arms of one choice");
        assert!(updated(vec![((3, 3), 1)], 5).is_empty(), "made sure of before it is read");
        assert!(updated(vec![((3, 3), 1), ((5, 5), 2)], 5).is_empty(), "two choices, one after the other");
    }

    /// A function of `touches` (way, line) at `data/log.txt` and `calls` (callee, line), with the lines of its loops.
    fn worker(id: &str, touches: &[(Dir, u32)], calls: &[(&str, u32)], loops: Vec<(u32, u32)>) -> crate::model::Node {
        crate::model::Node {
            id: id.into(),
            kind: NodeKind::Function,
            touches: touches
                .iter()
                .map(|&(d, line)| Touch { artifact: "data/log.txt".into(), line, ..Touch::new(World::Disk, Some(d)) })
                .collect(),
            sites: calls.iter().map(|&(to, line)| Site { to: to.into(), line, ..Default::default() }).collect(),
            loop_lines: loops,
            ..Default::default()
        }
    }

    /// What a route does at a place composes from what its calls do there: a callee that reads back what its caller
    /// wrote changes nothing the route found; a read in a loop finds what a later round writes over; and a recursive
    /// cycle is the same whichever of its functions is defined first.
    #[test]
    fn what_a_route_does_at_a_place_composes() {
        use Dir::{Read, Write};
        let arrow = |nodes: Vec<crate::model::Node>, id: &str| {
            let g = Graph { nodes, ..Default::default() };
            arrows(&g).get(id).map(|a| (a.reads_back.clone(), a.updates.clone())).unwrap_or_default()
        };
        let log = || vec!["w:File:data/log.txt".to_string()];
        let bumped = vec![worker("run", &[(Write, 2)], &[("bump", 3)], vec![]), worker("bump", &[(Read, 6), (Write, 7)], &[], vec![])];
        assert_eq!(arrow(bumped, "run"), (log(), vec![]), "bump reads back what run wrote");
        let looped = || crate::model::Node {
            arm_lines: vec![(3, 3)],
            arm_choices: vec![1],
            ..worker("run", &[(Write, 3), (Read, 4)], &[], vec![(2, 4)])
        };
        assert_eq!(arrow(vec![looped()], "run").1, log(), "a later round writes over what this one read");
        let once = crate::model::Node { loop_lines: vec![], ..looped() };
        assert!(arrow(vec![once], "run").1.is_empty(), "without the loop the write in the arm only makes sure of it");
        let save = || worker("save", &[(Write, 2)], &[("show", 3)], vec![]);
        let show = || worker("show", &[(Read, 6)], &[("save", 7)], vec![]);
        let run = || worker("run", &[], &[("show", 10)], vec![]);
        let (a, b) = (arrow(vec![save(), show(), run()], "run"), arrow(vec![show(), save(), run()], "run"));
        assert_eq!(a, b, "the order of definitions");
        assert_eq!(a.1, log(), "show reads the log as it was, then save writes on it");
    }

    /// A body is worked out once for every set of callers above it that change what it touches: a caller that makes
    /// a path whole for another function is no reason to work out again what runs below it. Along a chain of such
    /// callers down to one writer, the writer is worked out once, and the work grows with the chain, not with the
    /// sets of callers on it.
    #[test]
    fn a_body_is_worked_out_once_for_what_the_chain_changes_in_it() {
        let worked_out = |k: usize| {
            let mut nodes = vec![worker("leaf", &[(Dir::Write, 2)], &[], vec![])];
            for i in 0..k {
                let below = if i + 1 < k { format!("f{}", i + 1) } else { "leaf".to_string() };
                let made = Touch {
                    artifact: format!("out{i}/"),
                    by: [crate::model::Both::one(format!("f{i}"))].into(),
                    ..Touch::new(World::Disk, Some(Dir::Write))
                };
                nodes.push(crate::model::Node { touches: vec![made], ..worker(&format!("s{i}"), &[], &[], vec![]) });
                nodes.push(worker(&format!("f{i}"), &[], &[(&format!("s{i}"), 3), (&below, 4)], vec![]));
            }
            let g = Graph { nodes, ..Default::default() };
            let (ix, mut done) = (Ix::new(&g), Memo::default());
            let arrows = arrows_in(&g, &ix, &mut done);
            let of = |id: &str| done.done.keys().filter(|k| k.body == (ix.name(id), ix.name(""))).count();
            (of("leaf"), done.done.len(), arrows)
        };
        let (leaf, short, _) = worked_out(6);
        let (_, long, _) = worked_out(12);
        assert_eq!(leaf, 1, "no caller above the writer changes what it touches");
        assert!(long <= 2 * short + 4, "doubling the chain doubles the work: {short} bodies worked out for 6 callers, {long} for 12");
    }

    /// Two equal calls are one touch that runs on the line of each: a file seeded in an arm, read, and then
    /// always written on is found and changed, though the first write stands in the arm.
    #[test]
    fn a_touch_runs_on_the_line_of_every_call_it_stands_for() {
        let touch =
            |dir, op: &str, line| Touch { artifact: "data/note.txt".into(), op: op.into(), line, ..Touch::new(World::Disk, Some(dir)) };
        let mut b = crate::builder::GraphBuilder::default();
        b.add_node(crate::model::Node {
            id: "run".into(),
            kind: NodeKind::Function,
            arm_lines: vec![(3, 3)],
            arm_choices: vec![1],
            ..Default::default()
        });
        for t in [touch(Dir::Write, "write_text", 3), touch(Dir::Read, "read_text", 4), touch(Dir::Write, "write_text", 5)] {
            b.touch("run", t);
        }
        let n = b.nodes["run"].clone();
        assert_eq!(n.touches.len(), 2, "the two writes are one touch");
        assert_eq!(n.touches[0].also_at, [5]);
        let g = Graph { nodes: vec![n], ..Default::default() };
        assert_eq!(arrows(&g)["run"].updates, ["w:File:data/note.txt"], "written on after it was read");
    }

    /// `lang = detect(opts).unwrap()` read by a language that names the unwrapped value already:
    /// the arrow from `lang` to `lang` is the identity.
    #[test]
    fn an_identity_on_a_named_value_is_not_drawn() {
        let mut sites = vec![
            site("detect", "", (10, 22), vec![at("Options", "opts", 17)], vec![Held::new("Language", "lang")]),
            site("", "unwrap", (10, 31), vec![at("Options", "opts", 17)], vec![Held::new("Language", "lang")]),
        ];
        nest(&mut sites, &HashMap::new());
        drop_identities(&mut sites);
        assert_eq!(sites.iter().map(|s| s.to.as_str()).collect::<Vec<_>>(), ["detect"]);
    }

    /// An alternative is the method on the class that runs it (#155): in `cached_lines(source: Cached)` of the
    /// cooperative pair a cached source may be a `Feed(Trimmed, Cached)`, which runs `Trimmed.read`, so the call may run
    /// `Trimmed.read` on a feed, whose `super().read()` runs the next `read` along the feed's order: the clean side's
    /// `Cached.read`, which reads the store; the shortcut's `Source.read(self)` names `Source.read`. A `super()` call on a
    /// value whose class is not known may run the next method on each class the value may be: `Trimmed.read`'s
    /// `super().read()` runs `Cached.read` on a feed.
    #[test]
    fn an_alternative_is_the_method_on_the_class_that_runs_it() {
        let at = |side: &str| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/cooperative/python").join(side);
        let (trimmed, cached, source, feed) =
            ("news.sources.Trimmed.read", "news.sources.Cached.read", "news.sources.Source.read", "news.sources.Feed");
        for (side, next) in [("clean", cached), ("shortcut", source)] {
            let g = crate::analyze(&at(side), &crate::Options::default()).expect("reads the pair");
            let b = bodies(&g);
            let call = &b["news.read.cached_lines"].steps()[0];
            assert_eq!((call.to.as_str(), call.alts(&b)), (cached, [key(trimmed, feed)].as_slice()), "{side}");
            let runs = call.runs_instead(&b);
            assert_eq!((runs[0].to.as_str(), runs[0].on.as_str(), runs[0].named), (trimmed, feed, false), "{side}");
            let on_feed: Vec<(&str, &str)> = b[&key(trimmed, feed)].steps().iter().map(|s| (s.to.as_str(), s.on.as_str())).collect();
            assert_eq!(on_feed, [(next, feed)], "{side}");
        }
        let g = crate::analyze(&at("clean"), &crate::Options::default()).expect("reads the pair");
        let b = bodies(&g);
        let up = &b[trimmed].steps()[0];
        assert_eq!((up.to.as_str(), up.instead.as_slice()), (source, [key(cached, feed)].as_slice()));
        assert!(b.contains_key(&key(cached, feed)) && b[&key(cached, feed)].alts.is_empty(), "on a feed, nothing runs in its place");
        // what a route does at a place is what its calls may run there: on a feed, `lines` reads the store in one arm
        // and writes it in the other, the place as `lines` names it (the store from beyond, `self.root / key`), the one
        // context it is called in; `headlines` builds the feed on the store it names, and changes `{cache}/{url}`
        assert_eq!(arrows(&g)["news.read.lines"].updates, ["w:Disk:self.root / key"]);
        assert_eq!(arrows(&g)["news.read.headlines"].updates, ["w:Disk:{cache}/{url}"]);
        let g = crate::analyze(&at("shortcut"), &crate::Options::default()).expect("reads the pair");
        assert!(arrows(&g)["news.read.lines"].updates.is_empty(), "the shortcut's lines never reads the store");
    }

    /// A body run on a known class runs what that class runs (`tests/plans/next-method-on-a-class`): on a
    /// `Feed(Trimmed, Logged)`, `Trimmed.read`'s `super().read()` runs `Logged.read`, which writes the log whenever it
    /// runs, so the route reads back what its step wrote and changes nothing it found. On a value of any class a trimmed
    /// source may be, the call may run `Source.read` instead, which writes no log.
    #[test]
    fn a_body_on_a_known_class_does_what_that_class_runs() {
        let at = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/plans/next-method-on-a-class");
        let g = crate::analyze(&at, &crate::Options::default()).expect("reads the program");
        let run = &arrows(&g)["feeds.run"];
        assert_eq!(
            (run.reads_back.as_slice(), run.updates.as_slice()),
            (["w:File:data/log.txt".to_string()].as_slice(), [].as_slice()),
            "{run:?}"
        );
    }

    /// Building a class runs its initializer at the place the call stands in its caller's order (#165): `Log("started")`
    /// runs `Log.__init__`, which writes the log, so the route reads back what its step wrote and changes nothing it
    /// found.
    #[test]
    fn building_a_class_runs_its_initializer_in_its_caller_s_order() {
        let at = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/plans/builds-then-reads");
        let g = crate::analyze(&at, &crate::Options::default()).expect("reads the program");
        let run = &arrows(&g)["logs.run"];
        assert_eq!(
            (run.reads_back.as_slice(), run.updates.as_slice()),
            (["w:File:data/log.txt".to_string()].as_slice(), [].as_slice()),
            "{run:?}"
        );
    }

    /// `board = copy.copy(board)` makes the board it is handed anew: a step, no identity.
    #[test]
    fn a_copy_of_a_named_value_is_a_step() {
        let mut sites = vec![
            site("make", "", (10, 22), vec![], vec![Held::new("Board", "board")]),
            site("", "copy", (40, 56), vec![at("Board", "board", 50)], vec![Held::new("Board", "board")]),
        ];
        nest(&mut sites, &HashMap::new());
        drop_identities(&mut sites);
        assert_eq!(sites.iter().map(|s| s.op.as_str()).collect::<Vec<_>>(), ["", "copy"]);
    }
}
