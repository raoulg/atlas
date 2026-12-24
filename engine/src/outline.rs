//! `outline: Graph -> Outline`: a program in blocks that say what they are for. The quotient of what the program's own code
//! uses by a set of blocks (`docs/reference/mathematics.md`, "Outline"), whatever the set comes from.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::flow::{self, Units};
use crate::folder::Folders;
use crate::look::{together, Ink, Look};
use crate::model::{self, EdgeKind, EntryKind, Graph, Node, NodeKind, Reliance, Shared};

pub mod cut;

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
    asked: String,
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
        Blocks { of: of.to_string(), asked: String::new(), blocks, rest, tests }
    }

    /// The place the blocks stand in, a part or a unit of the picture; empty where they are the parts of the program.
    pub fn of(&self) -> &str {
        &self.of
    }

    /// The place that was asked of, by its name, where it holds one block alone and `of` is that block, opened.
    pub fn asked(&self) -> &str {
        &self.asked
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
    /// The place that was asked of, where it holds one block alone and that is the one opened (`Blocks::asked`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub asked: String,
    /// The blocks from the top of the order down, the rest of the program first.
    pub blocks: Vec<Outlined>,
    pub lines: Vec<Line>,
    /// The blocks by their layer, the top one first: a block stands below every block that uses it, the blocks of a cycle
    /// in one layer. The rest of the program is in none.
    pub layers: Vec<Vec<String>>,
    pub cycles: Vec<Cycle>,
    /// The way on: of the blocks that hold blocks, the one that holds the most, as `Hierarchy::inside` takes it. None where no
    /// block holds any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Outlined {
    pub name: String,
    pub holds: Vec<String>,
    /// It is the rest of the program, around the place that is asked of.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rest: bool,
    /// Of the rest of the program, what uses one of the blocks or is used by one (`Pieces::beside`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<Block>,
    /// What it is for, in its author's words (`Node::doc`).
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

/// A kind of place of the world a block's code touches, with those places: the kind as a whole where the code names none.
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
    /// The folder that holds the program, which a file is said from.
    folder: PathBuf,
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
        Pieces { folder: g.folder(), nodes, shared: Shared::among(&g.nodes), frames, at, uses }
    }

    /// A piece of the graph as Atlas says it (`model::said`).
    pub(crate) fn said(&self, id: &str) -> String {
        model::said(id, |id| self.nodes.get(id).copied(), &self.shared)
    }

    /// What the use `u` names, as Atlas says it: the piece it uses, or the constant or alias it imports.
    pub(crate) fn used(&self, u: &Reliance<'g>) -> String {
        u.value().map_or_else(|| self.said(u.dst), str::to_string)
    }

    /// The use that says most of what `uses`, a line, stand for (`says`), and where it is written.
    pub(crate) fn telling(&self, g: &Graph, uses: &[Reliance<'g>]) -> Option<Telling<'g>> {
        let by = *uses.iter().min_by_key(|u| says(u))?;
        let user = self.nodes.get(by.src)?;
        let import = |e: &&model::Edge| e.kind == EdgeKind::Imports && e.src == by.src && e.dst == by.dst && e.via.as_deref() == by.via;
        let line = match by.kind {
            EdgeKind::Imports => g.edges.iter().find(import).and_then(|e| e.line),
            _ => user.sites.iter().find(|s| s.to == by.dst).map(|s| s.line),
        };
        let file = Path::new(&user.file).strip_prefix(&self.folder).map_or_else(|_| user.file.clone(), crate::tree::path_str);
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

    /// The packages of the rest of the program that use one of the blocks or are used by one, each by the least of its name that
    /// tells it apart, from the blocks too.
    pub(crate) fn beside(&self, asked: &Blocks) -> Vec<Block> {
        let around = blocks(asked.rest.iter().flat_map(|rest| &rest.holds));
        let inner = Block { name: String::new(), holds: asked.blocks.iter().flat_map(|b| b.holds.clone()).collect() };
        let q = self.by(around.iter().chain([&inner]).collect());
        let met: BTreeSet<usize> = q.lines.keys().filter(|(a, b)| (*a).max(*b) == around.len()).map(|(a, b)| *a.min(b)).collect();
        let mut near: Vec<Block> = met.into_iter().map(|i| around[i].clone()).chain(asked.blocks.iter().cloned()).collect();
        apart(&mut near);
        near.truncate(near.len() - asked.blocks.len());
        near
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

/// How much a use says, the most first: what is called, built or extended, then a type that is taken, given or held, then what
/// only an import names. A line is told by the use that says most, and names used equally often stand in this order.
pub(crate) fn says(u: &Reliance) -> u8 {
    match u.kind {
        EdgeKind::Imports => 2,
        EdgeKind::Takes | EdgeKind::Returns | EdgeKind::Has | EdgeKind::Variant => 1,
        _ => 0,
    }
}

/// The use a line is told by, and where it is written, its file from the folder that holds the program: a call where its site stands, an import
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

    /// Names as a reader is given them, `named` by `name` with how often each is used: by that, then by how much their uses say
    /// (`says`), then by name.
    pub(crate) fn ranked<'o, N>(
        &self,
        named: impl Iterator<Item = (&'o Offered<'g>, Vec<(usize, u8)>)>,
        name: impl Fn(&Offered<'g>, usize) -> N,
    ) -> Vec<N>
    where
        'g: 'o,
    {
        let mut names: Vec<_> = named
            .map(|(o, uses)| {
                let (times, most) = uses.iter().fold((0, u8::MAX), |(times, most), (n, says)| (times + n, most.min(*says)));
                ((std::cmp::Reverse(times), most, self.said(o), o.id()), name(o, times))
            })
            .collect();
        names.sort_by(|(a, _), (b, _)| a.cmp(b));
        names.into_iter().map(|(_, n)| n).collect()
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
        // the caller that names a place is no test, which names it for itself
        let own = |id: &str| asked.tests || !node(id).is_some_and(|n| model::test_code(n, node));
        let name = |b: usize| q.blocks[b].name.clone();

        // what each use names in the block it crosses into, by who uses it: how often, and how much that says (`says`)
        let mut offers: Vec<BTreeMap<Offered, BTreeMap<usize, (usize, u8)>>> = vec![BTreeMap::new(); q.blocks.len()];
        for ((a, b), uses) in &q.lines {
            for u in uses {
                let (times, most) = offers[*b].entry(q.offered(u)).or_default().entry(*a).or_insert((0, u8::MAX));
                (*times, *most) = (*times + 1, says(u).min(*most));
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
            // what holds one piece is for what that is for, and a project beside its scripts for what the package of its name is
            let block = &q.blocks[b];
            let about = match block.holds.as_slice() {
                _ if border == Some(b) => None,
                [one] => Some(one),
                held => held.iter().find(|id| **id == block.name),
            };
            let interface = q.ranked(offers[b].iter().map(|(o, by)| (o, by.values().copied().collect())), |o, uses| Name {
                name: q.said(o),
                id: o.id(),
                kind: node(o.piece).map(|n| n.kind).filter(|_| o.value.is_none()),
                uses,
                by: offers[b][o].iter().map(|(a, (uses, _))| By { block: name(*a), uses: *uses }).collect(),
            });
            Outlined {
                name: name(b),
                holds: block.holds.clone(),
                rest: border == Some(b),
                packages: if border == Some(b) { pieces.beside(asked) } else { vec![] },
                doc: about.and_then(|id| node(id.trim_end_matches('$'))).map(|n| n.doc.clone()).unwrap_or_default(),
                interface,
                open: Openness {
                    used: runs[b].len(),
                    of: held[b].iter().filter(|n| is_function(n)).count(),
                    functions: runs[b].iter().map(|f| f.to_string()).collect(),
                },
                entries: entries(&held[b]),
                touches: touches(&held[b], &own),
            }
        };

        let program = Hierarchy::of(g);
        let mut most: Vec<(usize, &Block)> = (0..q.blocks.len())
            .filter(|b| border != Some(*b))
            .map(|b| (held[b].iter().filter(|n| is_function(n)).count(), q.blocks[b]))
            .collect();
        most.sort_by_key(|(functions, _)| std::cmp::Reverse(*functions));

        let rounds = q.cycles(border);
        let layers = q.layers(&rounds, border);
        let order: Vec<usize> = border.into_iter().chain(layers.iter().flatten().copied()).collect();
        let place = |b: usize| order.iter().position(|x| *x == b);
        let mut lines: Vec<(usize, usize)> = q.lines.keys().copied().collect();
        lines.sort_by_key(|(a, b)| (place(*a), place(*b)));
        let crossing = |a: usize, b: usize| {
            let names = offers[b].iter().filter_map(|(o, by)| Some((o, vec![*by.get(&a)?])));
            q.ranked(names, |o, uses| Crossing { name: q.said(o), id: o.id(), uses })
        };
        Outline {
            program: g.root.clone(),
            of: asked.of.clone(),
            asked: asked.asked.clone(),
            next: most.iter().find_map(|(_, b)| program.way_into(b)),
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

/// The places of the world `held` touches, by their kind, the kind touched most first, and as a whole where the program names none.
/// A place only a test names is none of theirs (`own` says which callers count): the code that is handed it touches its kind.
fn touches(held: &[&Node], own: &dyn Fn(&str) -> bool) -> Vec<Kind> {
    let mut by: BTreeMap<String, (usize, BTreeSet<String>)> = BTreeMap::new();
    for t in held.iter().flat_map(|n| &n.touches) {
        let at = t.drawn();
        if at.test {
            continue;
        }
        let kind = at.place.kind().to_string();
        let named = t.by.is_empty() || t.by.iter().any(|both| both.names().all(own));
        let (times, places) = by.entry(kind.clone()).or_default();
        *times += 1;
        if named {
            places.insert(if at.place.whole() { kind } else { at.place.label });
        }
    }
    for (kind, (_, places)) in by.iter_mut().filter(|(_, (_, places))| places.is_empty()) {
        places.insert(kind.clone());
    }
    let mut out: Vec<(usize, Kind)> =
        by.into_iter().map(|(kind, (times, places))| (times, Kind { kind, places: places.into_iter().collect() })).collect();
    out.sort_by_key(|(times, _)| std::cmp::Reverse(*times));
    out.into_iter().map(|(_, k)| k).collect()
}

// ---------- the answer as text, and as a diagram ----------

/// How many blocks a reader oversees at a glance. Above it the text says of each block only what it is for and how much of it the
/// others use.
pub const GLANCE: usize = 15;
/// How many names a block's interface says, the rest of them as a count.
const NAMES: usize = 5;
/// Where the words of a line about a block start, after what the line says.
const WORDS: usize = 11;
/// How many links of a cycle are said, the thinnest first.
const LINKS: usize = 4;

impl Outline {
    /// The outline as text a person reads at a glance: the blocks as they stand above one another, the cycles among them, and
    /// each block with what it is for, what it offers, how much of it is used from outside, what starts in it, what it touches
    /// and what it uses; of more blocks than `GLANCE`, a line each. It ends with the way on.
    pub fn text(&self, look: &Look) -> String {
        let title = if self.of.is_empty() { &self.program } else { &self.of };
        let inner = self.blocks.iter().filter(|b| !b.rest).count();
        let plural = if inner == 1 { "" } else { "s" };
        let inside = |l: &&Line| self.blocks.iter().all(|b| !b.rest || (b.name != l.from && b.name != l.to));
        let order = match (self.lines.iter().any(|l| inside(&l)), self.cycles.is_empty(), self.layers.len()) {
            (false, ..) if inner > 1 => "Atlas follows no use between them.",
            (false, ..) => "",
            (_, true, _) => "Each uses only what stands below it.",
            (_, _, 1) => "They use one another (⇄), so none stands above another.",
            _ => "Each uses only what stands below it, but for those that use one another (⇄).",
        };
        let mut out = format!("{} · {inner} block{plural}\n", look.paint(Ink::Part, title));
        let opened =
            if self.asked.is_empty() { String::new() } else { format!("The one block of {} that is no test code, opened.", self.asked) };
        // a constant or an alias has no kind in the graph: no code uses it that Atlas follows, but each module that imports it
        let values = self.blocks.iter().flat_map(|b| &b.interface).any(|n| n.kind.is_none());
        let counts = if values {
            "A number counts uses, and of a constant or an alias the modules that import it."
        } else {
            "A number counts uses."
        };
        let said = [opened.as_str(), order, counts].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        out += &format!("{}\n", look.wrapped(Ink::Quiet, &said, 0, 0));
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
        let brief = inner > GLANCE;
        for b in self.blocks.iter().filter(|b| b.rest || !brief) {
            out += &format!("\n{}", look.paint(Ink::Part, &b.name));
            let about = if b.rest { b.around() } else { b.doc.clone() };
            if !about.is_empty() {
                out += &format!(" · {}", look.wrapped(Ink::Text, &about, b.name.chars().count() + 3, 2));
            }
            out += "\n";
            for (what, words) in self.lines_about(b, if brief { NAMES } else { GLANCE }) {
                let what = look.paint(Ink::Quiet, &format!("{what:<width$}", width = WORDS - 2));
                out += &format!("  {what}{}\n", look.wrapped(Ink::Text, &words, WORDS, WORDS));
            }
        }
        if brief {
            out += &self.briefly(look);
        }
        out + "\n" + &look.wrapped(Ink::Quiet, &self.way_on(), 0, 0) + "\n"
    }

    /// Each block on a line: its name, how often the others use it, how many of its functions they run, where it holds any, and
    /// what it is for.
    fn briefly(&self, look: &Look) -> String {
        let blocks: Vec<&Outlined> = self.blocks.iter().filter(|b| !b.rest).collect();
        let uses = |b: &Outlined| {
            let times: usize = b.interface.iter().map(|n| n.uses).sum();
            format!("{times} use{}", if times == 1 { " " } else { "s" })
        };
        let ran = |b: &Outlined| if b.open.of == 0 { String::new() } else { format!("{} of {}", b.open.used, b.open.of) };
        let widest = |said: &dyn Fn(&Outlined) -> usize| blocks.iter().map(|b| said(b)).max().unwrap_or(0);
        let names = widest(&|b| b.name.chars().count());
        let (times, runs) = (widest(&|b| uses(b).chars().count()), widest(&|b| ran(b).chars().count()));
        let about = "Each with how often the others use it, how many of its functions they run, and what it is for:";
        let mut out = format!("\n{}\n\n", look.wrapped(Ink::Quiet, about, 0, 0));
        for b in blocks {
            let at = names + times + runs + 8;
            let line = format!(
                "  {}  {}  {}  {}",
                look.paint(Ink::Part, &format!("{:<names$}", b.name)),
                look.paint(Ink::Count, &format!("{:>times$}", uses(b))),
                look.paint(Ink::Quiet, &format!("{:>runs$}", ran(b))),
                look.wrapped(Ink::Text, &b.doc, at, at)
            );
            out += &format!("{}\n", line.trim_end());
        }
        out
    }

    /// Where a reader goes from here.
    fn way_on(&self) -> String {
        let open = self.next.as_ref().map(|name| {
            let name = if name.contains(' ') { format!("'{name}'") } else { name.clone() };
            format!("{} opens the block that holds the most. ", together(&format!("--of {name}")))
        });
        format!("{}--json gives every name, who uses it and how often.", open.unwrap_or_default())
    }

    /// The blocks of a layer beside one another, those of a cycle joined.
    fn beside(&self, layer: &[String]) -> String {
        let mut said: Vec<String> = vec![];
        for b in layer {
            match self.cycles.iter().find(|c| c.blocks.contains(b)) {
                Some(c) if c.blocks[0] == *b => said.push(c.blocks.iter().map(|b| together(b)).collect::<Vec<_>>().join(" ⇄ ")),
                Some(_) => {}
                None => said.push(together(b)),
            }
        }
        said.join(", ")
    }

    /// What there is to say of a block, line by line; of the rest of the program, what it uses, the first `most` of it.
    fn lines_about(&self, b: &Outlined, most: usize) -> Vec<(&'static str, String)> {
        let joined = |words: Vec<String>| words.join(", ");
        let mut uses: Vec<&Line> = self.lines.iter().filter(|l| l.from == b.name).collect();
        uses.sort_by_key(|l| std::cmp::Reverse(l.uses));
        let uses = few(uses.iter().map(|l| together(&format!("{} {}", l.to, l.uses))).collect(), most);
        let own = || {
            vec![
                ("offers", few(b.interface.iter().map(|n| together(&format!("{} {}", n.said(), n.uses))).collect(), NAMES)),
                ("used", b.open.said()),
                ("entries", joined(b.entries.iter().map(|w| together(&w.said())).collect())),
                ("touches", joined(b.touches.iter().map(|k| together(&k.said())).collect())),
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
            let names =
                if b.rest { b.packages.iter().map(|p| p.name.clone()).collect() } else { b.interface.iter().map(Name::said).collect() };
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
        more => format!("{}, {}", names[..most].join(", "), together(&format!("+ {more}"))),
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
    /// The rest of the program by what of it uses the blocks or is used by them.
    fn around(&self) -> String {
        match self.packages.as_slice() {
            [] => "Atlas follows no use between it and these blocks".to_string(),
            near => few(near.iter().map(|p| together(&p.name)).collect(), 12),
        }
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
            [one] if one.starts_with(&self.kind) || one.starts_with("File(") => one.clone(),
            [one] => format!("{}({one})", self.kind),
            _ => self.kind.clone(),
        }
    }
}

// ---------- the blocks a program has ----------

/// What the id of a part begins with, as a step of the page's says it: a part may go by the name of a package or a module in it
/// (`shop`, a project, and `shop`, the package it ships beside its scripts), and `part:shop` is the part.
const PART: &str = "part:";

/// The blocks a program has already: its parts, the top level of each, what stands in each package, and the classes of a
/// module beside the module's own code. Each goes by its id, a part by `part:` and its name.
///
/// They are the blocks the flowchart draws (`flow::units`), and beside them the own module of a package (`pkg$`) that holds no
/// code and in which a use starts or ends: a value it writes, a module it runs, an import that names no more than the package.
/// The flowchart draws code, and an outline the uses, so the blocks of a level cover every end of every use in their place.
pub struct Hierarchy<'g> {
    g: &'g Graph,
    units: Units,
    /// What a folder holds of the blocks the flowchart draws.
    places: Folders<'g>,
    /// The modules of the program's own, each with its part.
    modules: Vec<(&'g Node, String)>,
    /// The packages whose own module holds no code and is an end of a use, each with whether a use of no test ends there.
    bare: HashMap<&'g str, bool>,
}

/// Every unit, of the top of each part and below.
fn all(units: &Units) -> impl Iterator<Item = &String> {
    units.tops.iter().flat_map(|(_, tops)| tops).chain(units.kids.values().flatten())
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
        let code = g.own_code(false);
        let mut ends: HashMap<&str, bool> = HashMap::new();
        for u in g.dependences(true).iter().filter(|u| u.src != u.dst) {
            for end in [u.src, u.dst] {
                *ends.entry(end).or_default() |= code.contains_key(u.src) && code.contains_key(u.dst);
            }
        }
        let units = flow::units_beside(g, &|module| ends.contains_key(module));
        let places = Folders::of(g);
        let known: HashSet<&String> = all(&places.units).collect();
        let bare = all(&units).filter(|u| !known.contains(u)).filter_map(|u| ends.get_key_value(u.strip_suffix('$')?));
        let bare = bare.map(|(module, own)| (*module, *own)).collect();
        let first = units.tops.first().map_or("", |(part, _)| part.as_str());
        let part = |n: &Node| if n.part.is_empty() { first.to_string() } else { n.part.clone() };
        let modules = g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library).map(|n| (n, part(n))).collect();
        Hierarchy { g, units, places, modules, bare }
    }

    /// Every level of the program: the parts beside one another, the top level of each part, and what stands in each package.
    pub fn levels(&self) -> Vec<Blocks> {
        let level = |of: &str, mut held: Vec<Block>| {
            held.retain(|b| b.holds.iter().all(|id| !self.is_bare(id) || self.counts(id, false)));
            Blocks::new(of, held, vec![], false)
        };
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

    /// Whether `id` is the own module of a package that holds no code.
    fn is_bare(&self, id: &str) -> bool {
        id.strip_suffix('$').is_some_and(|own| self.bare.contains_key(own))
    }

    /// Whether what stands in `id` counts: a module that is no test, or any module where `tests` are asked for. A class counts as
    /// its module does, and a module that holds no code by the uses that end in it.
    fn counts(&self, id: &str, tests: bool) -> bool {
        if id.strip_suffix('$').and_then(|own| self.bare.get(own)).is_some_and(|used| !used && !tests) {
            return false;
        }
        let class = self.g.node(id).filter(|n| n.kind == NodeKind::Class);
        let own = class.map(|n| n.module.as_str()).or_else(|| id.strip_suffix('$'));
        self.modules.iter().any(|(n, _)| (tests || !n.test) && own.map_or_else(|| stands_in(&n.id, id), |own| own == n.id))
    }

    /// The packages the picture passes through, each a block where it is asked for by its name: `shop`, where `shop.orders` and
    /// `shop.web` are outermost blocks. One that holds one block is that block, and one that is all of a part beside others is that
    /// part.
    pub(crate) fn passed(&self) -> BTreeSet<String> {
        let units: HashSet<&String> = all(&self.units).collect();
        let tops = || self.units.tops.iter().flat_map(|(_, tops)| tops);
        let around = tops().flat_map(|id| id.match_indices(['.', '$']).map(|(i, _)| id[..i].to_string()));
        let mut passed: BTreeSet<String> = around.filter(|id| !units.contains(id)).collect();
        passed.retain(|id| {
            let within = |u: &&String| stands_in(u, id);
            let whole = |(_, held): &(String, Vec<String>)| held.iter().all(|u| within(&u)) && tops().filter(within).count() == held.len();
            tops().filter(within).count() > 1 && !(self.units.tops.len() > 1 && self.units.tops.iter().any(whole))
        });
        passed
    }

    /// The outermost level: the parts of a program of several, else the top level of its one part. A block of test code alone
    /// is a way in, and stands outside it.
    pub fn top(&self) -> Blocks {
        let (of, mut held) = match self.units.tops.as_slice() {
            [(part, tops)] => (part.as_str(), blocks(tops)),
            _ => ("", self.parts()),
        };
        held.retain(|b| b.holds.iter().any(|id| self.counts(id, false)));
        self.through(of, held, vec![], false)
    }

    /// `held` as the blocks of the place `of`, `rest` around them. A place that holds one block alone says no more than that block
    /// does, so it is passed through to the first place that holds several, as the hierarchy passes through an only child: a
    /// package beside its tests.
    fn through(&self, of: &str, held: Vec<Block>, rest: Vec<String>, tests: bool) -> Blocks {
        let (mut at, mut asked, mut held) = (of.to_string(), "", held);
        while let Some(id) = Some(held.as_slice()).filter(|held| held.len() == 1).and_then(|held| self.id(&held[0])) {
            let mut inner = self.opened(&id);
            inner.retain(|b| b.holds.iter().any(|id| self.counts(id, tests)));
            // a module of no classes is its own code
            if inner.is_empty() || matches!(inner.as_slice(), [own] if own.name.trim_end_matches('$') == id.trim_end_matches('$')) {
                break;
            }
            asked = if of.is_empty() { &self.g.root } else { of };
            (at, held) = (id.strip_prefix(PART).unwrap_or(&id).to_string(), inner);
        }
        Blocks { asked: asked.to_string(), ..Blocks::new(&at, held, rest, tests) }
    }

    /// The id a block of the hierarchy goes by: the one it holds, else the part it is.
    fn id(&self, b: &Block) -> Option<String> {
        match b.holds.as_slice() {
            [one] => Some(one.clone()),
            held => {
                self.units.tops.iter().map(|(part, _)| part).find(|part| self.part(part).holds == held).map(|part| format!("{PART}{part}"))
            }
        }
    }

    /// What `inside` takes to open the block `b`, the shortest that gives its blocks: its name, or else its id. None where it holds
    /// no blocks of its own, or is no block of the hierarchy.
    fn way_into(&self, b: &Block) -> Option<String> {
        let id = self.id(b)?;
        let inside = self.inside(&id).ok().filter(|inside| inside.blocks.len() > 1)?;
        let bare = id.strip_prefix(PART).unwrap_or(&id).to_string();
        [b.name.clone(), bare, id].into_iter().find(|name| self.inside(name).is_ok_and(|by_name| by_name.blocks == inside.blocks))
    }

    /// The blocks inside the block `name`, a part, a package or a module, by its id or by a name no other block has, with the
    /// rest of the program around them.
    pub fn inside(&self, name: &str) -> Result<Blocks, String> {
        let id = self.find(name)?;
        Ok(self.around(id.strip_prefix(PART).unwrap_or(&id), self.opened(&id)))
    }

    /// The blocks a folder holds, by whether a file lies in it: the coarsest wholly inside it, and what is in it where that
    /// is one; the outermost level where the folder holds all of the program or none of it.
    pub fn folder(&self, lies: &dyn Fn(&str) -> bool) -> Blocks {
        let held = self.held(lies);
        match held.as_slice() {
            [] => self.top(),
            [(part, ids, whole)] if *whole || ids.is_empty() => match self.units.tops.len() {
                1 => self.top(),
                _ => self.around(part, self.opened(&format!("{PART}{part}"))),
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

    /// What of the program a folder holds, for each part it holds code of: the coarsest blocks of the part wholly inside it, and
    /// whether they are all of the part. They are those the flowchart finds there (`Folders::held`), with the own modules of
    /// packages that it does not draw. A folder that is a package the picture passes through (`shop`, where `shop.orders` is an
    /// outermost block) is one place, and goes by its one name.
    pub(crate) fn held(&self, lies: &dyn Fn(&str) -> bool) -> Vec<(String, Vec<String>, bool)> {
        let modules: HashSet<&str> = self.modules.iter().filter(|(n, _)| lies(&n.file)).map(|(n, _)| n.id.as_str()).collect();
        let own = |(part, drawn, whole): (String, Vec<String>, bool)| {
            let tops = self.units.tops.iter().find(|(name, _)| *name == part).map_or(&[][..], |(_, tops)| tops);
            let code = |u: &str| self.is_bare(u) || drawn.iter().any(|d| stands_in(d, u) || stands_in(u, d));
            let mut held: Vec<String> = vec![];
            let mut open: Vec<&String> = tops.iter().rev().collect();
            while let Some(u) = open.pop() {
                if !self.lies_in(u, &modules) {
                    open.extend(self.units.kids.get(u).into_iter().flatten().rev());
                } else if code(u) {
                    held.push(u.clone());
                }
            }
            let whole = whole && tops.iter().all(|u| !self.is_bare(u) || !self.counts(u, false) || held.contains(u));
            (part, held, whole)
        };
        let mut held: Vec<_> = self.places.held(lies).into_iter().map(own).collect();
        if let [(_, ids, _)] = held.as_mut_slice() {
            let of = common(ids);
            if ids.len() > 1 && !of.is_empty() && self.opened(&of).iter().all(|b| self.lies_in(&b.holds[0], &modules)) {
                *ids = vec![of];
            }
        }
        held
    }

    /// Whether the unit `u` is wholly made of `modules`: each unit in it is, or it is one of them.
    fn lies_in(&self, u: &str, modules: &HashSet<&str>) -> bool {
        match self.units.kids.get(u) {
            Some(kids) => kids.iter().all(|k| self.lies_in(k, modules)),
            None => modules.contains(u.strip_suffix('$').unwrap_or(u)),
        }
    }

    /// What stands in the block `id`: the level of a part, the blocks of a package, or the classes of a module beside the
    /// module's own code. Each is finer than the block.
    fn opened(&self, id: &str) -> Vec<Block> {
        if let Some(name) = id.strip_prefix(PART) {
            return self.units.tops.iter().find(|(part, _)| part == name).map_or(vec![], |(_, tops)| blocks(tops));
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
        self.through(of, held, rest, tests)
    }

    /// That `name` is a piece of the program that holds no blocks, a class or a function, and where it stands; none where the
    /// program has none of that name.
    fn holds_none(&self, name: &str) -> Option<String> {
        let ends = format!(".{name}");
        let code = self.g.own_code(true);
        let goes_by = |n: &&Node| n.kind != NodeKind::Module && (n.id == name || n.id.ends_with(&ends));
        let mut pieces: Vec<&Node> = code.values().copied().filter(goes_by).collect();
        if pieces.iter().any(|n| self.counts(&n.module, false)) {
            pieces.retain(|n| self.counts(&n.module, false));
        }
        let what = |n: &Node| match n.kind {
            NodeKind::Class => "class",
            NodeKind::Method => "method",
            _ => "function",
        };
        let (first, more) = pieces.split_first()?;
        let others = more.iter().map(|n| format!("a {} in `{}`", what(n), n.module)).collect::<Vec<_>>();
        let also = if others.is_empty() { String::new() } else { format!(" The name is also {}.", listed(&others)) };
        Some(format!(
            "`{name}` is a {} and holds no blocks: it stands in `{}`, which `--of {}` opens.{also}",
            what(first),
            first.module,
            first.module
        ))
    }

    /// The id of the block `name` stands for: the id it is, else the part it names, else the one block that goes by it. A name no
    /// block has, or two have, is refused with the names there are.
    fn find(&self, name: &str) -> Result<String, String> {
        let tops = &self.units.tops;
        let units: BTreeSet<&str> = all(&self.units).map(String::as_str).collect();
        // a module is a package or a block, and a package the picture passes through is found by what stands in it
        let known = |id: &str| units.iter().any(|u| stands_in(u, id)) || self.modules.iter().any(|(n, _)| n.id == id);
        if known(name) {
            return Ok(name.to_string());
        }
        if let Some((part, _)) = tops.iter().find(|(part, _)| part == name.strip_prefix(PART).unwrap_or(name)) {
            return Ok(format!("{PART}{part}"));
        }
        let ends = format!(".{name}");
        let mut by_name: Vec<&str> = units.iter().copied().filter(|id| last_name(id) == name || id.ends_with(&ends)).collect();
        // test code stands outside an outline that does not ask for it, so its blocks give way to the program's
        if by_name.iter().any(|id| self.counts(id, false)) {
            by_name.retain(|id| self.counts(id, false));
        }
        match by_name.as_slice() {
            [one] => Ok(one.to_string()),
            [] => Err(self.holds_none(name).unwrap_or_else(|| {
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
                format!("No block `{name}` in {}. Its blocks are {}{inside}.", self.g.root, top.join(", "))
            })),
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
