//! `outline: Graph -> Outline`: a program in blocks that say what they are for. The quotient of what the program's own code
//! uses by a set of blocks (`docs/reference/mathematics.md`, "Outline"), whatever the set comes from: a level of the code, or of a
//! grouping someone gives ("Grouping").

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde::Serialize;

use crate::flow::{self, Units};
use crate::folder::Folders;
use crate::look::{listed, spaced, together, Ink, Look};
use crate::model::{self, EdgeKind, EntryKind, Graph, Node, NodeKind, Reliance, Shared};

pub mod cut;
pub mod grouping;
mod tree;

use grouping::{Grouping, REST};
pub(crate) use tree::last_name;
pub use tree::Unknown;
use tree::{above, bare, ends, group_name, stands_in, Groups, Tree, PART};

/// A block: a name, and the ids of the hierarchy it holds. An id holds what stands in it (a package its modules, a module
/// its classes and functions, `group:Runs` what someone put in that group), and `pkg$` the package's own module alone.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub name: String,
    pub holds: Vec<String>,
}

/// The blocks an outline is asked of: a cut of the program, so each goes by a name no other has and each id stands in one
/// (`Blocks::new`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocks {
    /// The place, by its id.
    of: String,
    asked: String,
    /// The places that hold one block alone and were passed through, by their ids, the one that was asked of first.
    passed: Vec<String>,
    blocks: Vec<Block>,
    rest: Option<Block>,
    tests: bool,
    /// What a grouping changes of where the code stands.
    groups: Rc<Groups>,
}

impl Blocks {
    /// The blocks `held` of the place `of`, and `rest`, the rest of the program, as one block around them. A block is given
    /// under its whole name: the id it holds, or the name someone gave it. It goes by the least of that name that tells it
    /// apart (`apart`). An id stands in the first block that is given it, and a block that holds nothing is none.
    pub fn new(of: &str, held: Vec<Block>, rest: Vec<String>, tests: bool) -> Blocks {
        let mut given: HashSet<String> = HashSet::new();
        let mut blocks = held;
        blocks.push(Block { name: REST.into(), holds: rest });
        for b in &mut blocks {
            b.holds.retain(|id| given.insert(id.clone()));
        }
        let around = blocks.last().is_some_and(|rest| !rest.holds.is_empty());
        blocks.retain(|b| !b.holds.is_empty());
        apart(&mut blocks, &[]);
        let rest = blocks.pop_if(|_| around);
        Blocks { of: of.to_string(), asked: String::new(), passed: vec![], blocks, rest, tests, groups: Rc::default() }
    }

    /// The place the blocks stand in, a part, a unit of the picture or a group; empty where they are the parts of the program.
    pub fn of(&self) -> &str {
        bare(&self.of)
    }

    /// The place that was asked of, by its name, where it holds one block alone and `of` is that block, opened.
    pub fn asked(&self) -> &str {
        &self.asked
    }

    /// The way in, by ids: the place that was asked of, and each block that was passed through to the one these blocks stand in, the last.
    pub fn way_in(&self) -> impl Iterator<Item = &str> {
        self.passed.iter().chain([&self.of]).map(String::as_str)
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
/// name someone gave stays whole. Blocks whose whole names are alike say what they hold, which no other block does. The blocks they stand
/// `beside` have their names already, and keep them.
fn apart(blocks: &mut [Block], beside: &[Block]) {
    let whole = |b: &Block| vec![b.name.clone()];
    let ends = blocks.iter().map(|b| if b.holds == [b.name.as_str()] { ends(&b.name) } else { whole(b) });
    let ends: Vec<Vec<String>> = ends.chain(beside.iter().map(whole)).collect();
    for (i, b) in blocks.iter_mut().enumerate() {
        let alone = |end: &&String| ends.iter().enumerate().all(|(j, others)| i == j || !others.contains(end));
        b.name = ends[i].iter().find(alone).or(ends[i].last()).cloned().unwrap_or_default();
    }
    loop {
        let mut seen: HashSet<String> = beside.iter().map(|b| b.name.clone()).collect();
        let twice: HashSet<String> = blocks.iter().filter(|b| !seen.insert(b.name.clone())).map(|b| b.name.clone()).collect();
        if twice.is_empty() {
            return;
        }
        for b in blocks.iter_mut().filter(|b| twice.contains(&b.name)) {
            b.name += &format!(" ({})", b.holds[0]);
        }
    }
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
    /// The place is a group someone gave, and no block of the code.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub group: bool,
    /// What groups took from the place, and from the one that was asked of.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<Taken>,
    /// What the grouping names and the program does not have.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<Unknown>,
    /// The groups that are not among the blocks, by where they stand.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub elsewhere: Vec<Elsewhere>,
    /// The blocks from the top of the order down, the rest of the program first.
    pub blocks: Vec<Outlined>,
    pub lines: Vec<Line>,
    /// The blocks by their layer, the top one first: a block stands below every block that uses it, the blocks of a cycle
    /// in one layer. The rest of the program is in none.
    pub layers: Vec<Vec<String>>,
    pub cycles: Vec<Cycle>,
    /// The way on: of the blocks that hold blocks and are not the place itself, the one that holds the most, as `Hierarchy::inside`
    /// takes it. A package's own module is a block of the place it is, opened. None where no other block holds any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Outlined {
    pub name: String,
    /// The ids it holds; those of a group are what someone put in it, a group inside it as `group:` and its name.
    pub holds: Vec<String>,
    /// It is a group someone gave, and no block of the code.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub group: bool,
    /// What a group holds, each by its id from where the group stands, as the text says it.
    #[serde(skip)]
    pub called: Vec<String>,
    /// What groups took from it: it is not the whole of what its name says.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<Taken>,
    /// It is the rest of the program, around the place that is asked of.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rest: bool,
    /// Of the rest of the program, what uses one of the blocks or is used by one (`Pieces::beside`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<Near>,
    /// What it is for, in its author's words (`Node::doc`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub doc: String,
    pub interface: Vec<Name>,
    pub open: Openness,
    pub entries: Vec<Ways>,
    pub touches: Vec<Kind>,
}

/// Code a group took from a block.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Taken {
    /// What the block calls it: its id from where the block stands.
    pub name: String,
    pub id: String,
    /// The group it stands in now: beside the block, or around that.
    pub group: String,
}

/// Groups that are not among the blocks of an outline.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Elsewhere {
    pub groups: Vec<String>,
    pub why: Away,
    /// The block they stand in, by its id; empty where that is no block, beside the parts of a program of several.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub at: String,
    /// The name that opens the block they stand in, or a group of test code (`Hierarchy::inside`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub of: String,
}

/// Why a group is no block of an outline.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Away {
    /// The program has nothing of what it names, or other groups hold all of that.
    Empty,
    /// It holds one block alone, which is opened in its place.
    Opened,
    /// It stands in another block.
    There,
    /// It holds test code alone, and the outline none.
    Test,
}

/// A block of the rest of the program that uses one of the blocks or is used by one.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Near {
    pub name: String,
    pub holds: Vec<String>,
    /// It is a group someone gave, and no block of the code.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub group: bool,
}

/// A name of a block's interface (`Offered`): a class for its methods and itself, a function, a constant or an alias by itself, a module
/// where a use names no more.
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

/// The program's own code cut as fine as a block can be, a class, a function and what a module holds beside them, and what these
/// pieces use of one another (`Graph::dependences`). Every outline is a quotient of this one.
pub(crate) struct Pieces<'g> {
    /// The folder that holds the program, which a file is said from.
    folder: PathBuf,
    /// The nodes of the graph.
    nodes: HashMap<&'g str, &'g Node>,
    /// The names two of its types share.
    shared: Shared,
    /// Each piece by the frames it stands in, the innermost first (`Tree::way`): the classes and functions it is written in or the
    /// module's own code, the module, the packages above it and the part, and each group where it stands.
    frames: Vec<Vec<String>>,
    /// The piece each node of the program's own code stands in.
    at: HashMap<&'g str, usize>,
    /// What one piece uses of another.
    uses: Vec<(usize, usize, Reliance<'g>)>,
}

impl<'g> Pieces<'g> {
    pub(crate) fn of(g: &'g Graph, tests: bool) -> Pieces<'g> {
        Pieces::on(g, tests, &Tree::of(g, Rc::default()))
    }

    /// The pieces of the program, each where `tree` has it.
    fn on(g: &'g Graph, tests: bool, tree: &Tree<'g>) -> Pieces<'g> {
        let nodes: HashMap<&str, &Node> = g.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        let mut stands: BTreeMap<(&str, Option<&str>), Vec<&str>> = BTreeMap::new();
        for n in g.own_code(tests).into_values().filter(|n| n.kind == NodeKind::Module || !n.module.is_empty()) {
            stands.entry(tree.piece(n)).or_default().push(&n.id);
        }
        let frames = stands.keys().map(|(module, piece)| piece.map_or_else(|| tree.way(&format!("{module}$")), |piece| tree.way(piece)));
        let frames = frames.collect();
        let at: HashMap<&str, usize> = stands.values().enumerate().flat_map(|(i, ids)| ids.iter().map(move |id| (*id, i))).collect();
        let pair = |u: Reliance<'g>| Some((*at.get(u.src)?, *at.get(u.dst)?, u));
        let mut uses: Vec<(usize, usize, Reliance)> = g.dependences(tests).into_iter().filter_map(pair).collect();
        // of the uses that say as much a line is told by the first, by the classes they are written in and stand for
        let order: Vec<(&str, Option<&str>)> =
            stands.keys().map(|(module, piece)| (*module, piece.filter(|id| tree.is_class(id)))).collect();
        uses.sort_by_key(|(a, b, _)| (order[*a], order[*b]));
        Pieces { folder: g.folder(), nodes, shared: Shared::among(&g.nodes), frames, at, uses }
    }

    /// A piece of the graph as Atlas says it (`model::said`).
    pub(crate) fn said(&self, id: &str) -> String {
        model::said(id, |id| self.nodes.get(id).copied(), &self.shared)
    }

    /// What the use `u` names, as Atlas says it: the piece it uses, or the constant or alias it reads or imports.
    pub(crate) fn used(&self, u: &Reliance<'g>) -> String {
        u.value().map_or_else(|| self.said(u.dst), str::to_string)
    }

    /// The use that says most of what `uses`, a line, stand for (`says`), and where it is written.
    pub(crate) fn telling(&self, g: &Graph, uses: &[Reliance<'g>]) -> Option<Telling<'g>> {
        let by = *uses.iter().min_by_key(|u| says(u))?;
        let user = self.nodes.get(by.src)?;
        let named = |e: &&model::Edge| e.kind == by.kind && e.src == by.src && e.dst == by.dst && e.via.as_deref() == by.via;
        let line = match by.kind {
            EdgeKind::Imports | EdgeKind::Reads => g.edges.iter().find(named).and_then(|e| e.line),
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
        self.uses.iter().filter_map(|(a, _, u)| Some((*a, run(u).filter(own)?.id.as_str()))).collect()
    }

    /// The packages of the rest of the program that use one of the blocks or are used by one, each by the least of its name that
    /// tells it apart, from the blocks and the names they have too.
    pub(crate) fn beside(&self, asked: &Blocks) -> Vec<Block> {
        let around = blocks(asked.rest.iter().flat_map(|rest| &rest.holds));
        let inner = Block { name: String::new(), holds: asked.blocks.iter().flat_map(|b| b.holds.clone()).collect() };
        let q = self.by(around.iter().chain([&inner]).collect());
        let met: BTreeSet<usize> = q.lines.keys().filter(|(a, b)| (*a).max(*b) == around.len()).map(|(a, b)| *a.min(b)).collect();
        let mut near: Vec<Block> = met.into_iter().map(|i| around[i].clone()).collect();
        apart(&mut near, &asked.blocks);
        near
    }

    /// The quotient of the uses by `blocks`: a piece stands in the block that names the innermost of its frames.
    pub(crate) fn by<'q>(&'q self, blocks: Vec<&'q Block>) -> Quotient<'q, 'g> {
        let named: HashMap<&str, usize> =
            blocks.iter().enumerate().flat_map(|(i, b)| b.holds.iter().map(move |h| (h.as_str(), i))).collect();
        let home: Vec<Option<usize>> = self.frames.iter().map(|fs| fs.iter().find_map(|f| named.get(f.as_str()).copied())).collect();
        let mut lines: BTreeMap<(usize, usize), Vec<Reliance<'g>>> = BTreeMap::new();
        for (a, b, u) in &self.uses {
            if let (Some(a), Some(b)) = (home[*a], home[*b]) {
                if a != b {
                    lines.entry((a, b)).or_default().push(*u);
                }
            }
        }
        Quotient { pieces: self, blocks, home, lines }
    }
}

/// Whether the block `b` is a group someone gave.
fn is_group(b: &Block) -> bool {
    matches!(b.holds.as_slice(), [one] if group_name(one).is_some())
}

/// A block as the rest of the program is said by.
fn near(b: Block) -> Near {
    Near { group: is_group(&b), name: b.name, holds: b.holds }
}

/// How much a use says, the most first: what is called, built, extended or read, then a type that is taken, given or held, then what
/// only an import names. A line is told by the use that says most, and names used equally often stand in this order.
pub(crate) fn says(u: &Reliance) -> u8 {
    match u.kind {
        EdgeKind::Imports => 2,
        EdgeKind::Takes | EdgeKind::Returns | EdgeKind::Has | EdgeKind::Variant => 1,
        _ => 0,
    }
}

/// The use a line is told by, and where it is written, its file from the folder that holds the program: a call where its site stands, a name
/// that is read or imported where it is written, and a type where the function or class that names it is defined.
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
        let program = Hierarchy::on(g, asked.groups.clone());
        let tree = &program.tree;
        let pieces = Pieces::on(g, asked.tests, tree);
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
        // what groups took from the block or the place `id`
        let without = |id: &str| -> Vec<Taken> {
            let taken = tree.taken(id);
            taken.into_iter().map(|(of, group)| Taken { name: tree.called(&of, id), id: of, group: bare(&group).to_string() }).collect()
        };
        let outlined = |b: usize| {
            // what holds one piece is for what that is for, and a project beside its scripts for what the package of its name is
            let block = &q.blocks[b];
            let group = border != Some(b) && is_group(block);
            let holds = if border == Some(b) { block.holds.clone() } else { tree.holds(&block.holds) };
            let about = match holds.as_slice() {
                _ if border == Some(b) || group => None,
                [one] => Some(one),
                held => held.iter().find(|one| tree.written(one).last().is_some_and(|part| bare(part) == one.as_str())),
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
                called: holds.iter().filter(|_| group).map(|id| tree.called(id, &block.holds[0])).collect(),
                doc: about.and_then(|id| node(id.trim_end_matches('$'))).map(|n| n.doc.clone()).unwrap_or_default(),
                holds,
                group,
                without: match program.id(block) {
                    // the own code of a package's module, in that module, never held what is written beside it
                    Some(id) if border != Some(b) && !(id.ends_with('$') && id == asked.of) => without(&id),
                    _ => vec![],
                },
                rest: border == Some(b),
                packages: if border == Some(b) { pieces.beside(asked).into_iter().map(near).collect() } else { vec![] },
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

        let mut most: Vec<(usize, &Block)> = (0..q.blocks.len())
            .filter(|b| border != Some(*b))
            .map(|b| (held[b].iter().filter(|n| is_function(n)).count(), q.blocks[b]))
            .collect();
        most.sort_by_key(|(functions, _)| std::cmp::Reverse(*functions));

        // what a group took from the place that was asked of, but for what is opened here or is a block of its own, as in a folder
        let shown = |t: &Taken| {
            let is_block = |up: &String| asked.blocks.iter().any(|b| b.holds.contains(up));
            tree.stands_in(&asked.of, &t.id) || tree.way(&t.id).iter().any(is_block)
        };
        let lacks = without(asked.passed.first().unwrap_or(&asked.of)).into_iter().filter(|t| !shown(t)).collect();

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
            of: asked.of().to_string(),
            asked: asked.asked.clone(),
            group: group_name(&asked.of).is_some(),
            without: lacks,
            unknown: asked.groups.unknown.clone(),
            elsewhere: program.elsewhere(asked),
            next: most.iter().filter(|(_, b)| program.id(b).as_ref() != Some(&asked.of)).find_map(|(_, b)| program.way_into(b)),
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
        let group = if self.group { ", a group" } else { "" };
        let mut out = format!("{}{group} · {inner} block{plural}\n", look.paint(Ink::Part, title));
        let opened =
            if self.asked.is_empty() { String::new() } else { format!("The one block of {} that is no test code, opened.", self.asked) };
        let said = [opened.as_str(), order, "A number counts uses."].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        out += &format!("{}\n", look.wrapped(Ink::Quiet, &said, 0, 0));
        for beside in self.beside_the_blocks() {
            out += &format!("{}\n", look.wrapped(Ink::Text, &beside, 0, 2));
        }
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
                let shown = look.paint(if self.warns(l) { Ink::Ask } else { Ink::Text }, &format!("{:<width$}", link(l)));
                out += &format!("  {shown}  {} {at}\n", look.paint(Ink::Evidence, &format!("{} → {},", l.user, l.used)));
            }
            if c.links.len() > LINKS {
                out += &format!("  + {}\n", c.links.len() - LINKS);
            }
        }
        let brief = inner > GLANCE;
        for b in self.blocks.iter().filter(|b| b.rest || !brief) {
            out += &format!("\n{}", look.paint(Ink::Part, &b.name));
            let about = if b.rest { b.around() } else { b.about(GLANCE) };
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
            let without = without(&b.without, NAMES, ("without ", " · "));
            let line = format!(
                "  {}  {}  {}  {}",
                look.paint(Ink::Part, &format!("{:<names$}", b.name)),
                look.paint(Ink::Count, &format!("{:>times$}", uses(b))),
                look.paint(Ink::Quiet, &format!("{:>runs$}", ran(b))),
                look.wrapped(Ink::Text, &format!("{without}{}", b.about(NAMES)), at, at)
            );
            out += &format!("{}\n", line.trim_end());
        }
        out
    }

    /// What there is to say beside the blocks: what groups took from the place, what the grouping names and the program has none of, and
    /// where the groups stand that are no block here.
    fn beside_the_blocks(&self) -> Vec<String> {
        let without = Some(without(&self.without, GLANCE, ("Without ", "."))).filter(|said| !said.is_empty());
        let unknown = self.unknown.iter().map(Unknown::said);
        let elsewhere = self.elsewhere.iter().map(|e| {
            let (s, stands) = if e.groups.len() > 1 { ("s", "stand") } else { ("", "stands") };
            let (groups, opens) = (format!("group{s} {}", listed(&e.groups)), together(&format!("`--of {}` opens", word(&e.of))));
            match (e.why, group_name(&e.at)) {
                (Away::Empty, _) => format!("Nothing is left of the {groups}."),
                (Away::Opened, _) => format!("The {groups} holds one block alone, which is opened here."),
                (Away::Test, _) => format!("The {groups} holds test code alone, which {opens}."),
                (_, Some(at)) => format!("The {groups} {stands} in the group {at}, which {opens}."),
                _ if e.at.is_empty() => {
                    format!("The {groups} {stands} beside the parts of the program, which an outline of the whole shows.")
                }
                _ if e.at.starts_with(PART) => format!("The {groups} {stands} in the part `{}`, which {opens}.", bare(&e.at)),
                _ => format!("The {groups} {stands} in `{}`, which {opens}.", e.at),
            }
        });
        without.into_iter().chain(unknown).chain(elsewhere).collect()
    }

    /// Where a reader goes from here.
    fn way_on(&self) -> String {
        let open =
            self.next.as_ref().map(|name| format!("{} opens the block that holds the most. ", together(&format!("--of {}", word(name)))));
        format!("{}--json gives every name, who uses it and how often.", open.unwrap_or_default())
    }

    /// Whether the link `l` runs against the flow of the code. Of a group nobody has said what it is for, so no line of one does.
    fn warns(&self, l: &Link) -> bool {
        l.against && !self.blocks.iter().any(|b| b.group && [&l.from, &l.to].contains(&&b.name))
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
                ("without", without(&b.without, NAMES, ("", ""))),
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
        let on_a_line = |words: String| Look::plain().wrapped(Ink::Text, &words, 0, 0);
        for beside in self.beside_the_blocks() {
            out += &format!("  %% {}\n", on_a_line(beside));
        }
        for (i, b) in self.blocks.iter().enumerate() {
            let names = if b.rest { b.packages.iter().map(Near::said).collect() } else { b.interface.iter().map(Name::said).collect() };
            let entries = b.entries.iter().map(Ways::said).collect::<Vec<_>>().join(", ");
            let used = Some(b.open.said()).filter(|said| !said.is_empty()).map_or(String::new(), |said| format!("used: {said}"));
            let group = if b.group { b.about(NAMES) } else { String::new() };
            let without = without(&b.without, NAMES, ("without ", ""));
            let about =
                if b.rest { vec![few(names, NAMES)] } else { vec![on_a_line(group), on_a_line(without), few(names, NAMES), used, entries] };
            let about: String = about.iter().filter(|l| !l.is_empty()).map(|l| format!("<br/>{}", plain(l))).collect();
            out += &format!("  b{i}[\"<b>{}</b>{about}\"]\n", plain(&b.name));
        }
        for l in &self.lines {
            out += &format!("  b{} -->|{}| b{}\n", id(&l.from), l.uses, id(&l.to));
        }
        for l in self.cycles.iter().flat_map(|c| &c.links).filter(|l| self.warns(l)) {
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

/// A name as a shell reads it, one word whatever stands in it.
fn word(name: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "_-./:@%+,".contains(c);
    if name.chars().all(plain) {
        name.to_string()
    } else {
        format!("'{}'", name.replace('\'', r"'\''"))
    }
}

impl Outlined {
    /// The rest of the program by what of it uses the blocks or is used by them.
    fn around(&self) -> String {
        match self.packages.as_slice() {
            [] => "Atlas follows no use between it and these blocks".to_string(),
            near => few(near.iter().map(|p| together(&p.said())).collect(), 12),
        }
    }

    /// What it is for, in its author's words; of a group, that it is one and the first `most` of what it holds.
    fn about(&self, most: usize) -> String {
        if self.group {
            format!("a group: {}", few(self.called.iter().map(|name| together(name)).collect(), most))
        } else {
            self.doc.clone()
        }
    }
}

impl Near {
    fn said(&self) -> String {
        format!("{}{}", self.name, if self.group { " (a group)" } else { "" })
    }
}

/// What groups took, the first `most` of it, each with the group it is in, between `before` and `after`; no words where they took nothing.
fn without(taken: &[Taken], most: usize, (before, after): (&str, &str)) -> String {
    let said = few(taken.iter().map(|t| together(&format!("{} (in {})", t.name, t.group))).collect(), most);
    if said.is_empty() {
        said
    } else {
        format!("{before}{said}{after}")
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

/// The blocks a program has already: its parts, the top level of each, what stands in each package, and in each module its classes and
/// functions with the module's own code beside them. Each goes by its id, a part by `part:` and its name.
///
/// Down to the modules they are the blocks the flowchart draws (`flow::units`), and beside them the own module of a package (`pkg$`)
/// that holds no code and in which a use starts or ends: a value it writes, a module it runs, an import that names no more than the
/// package. The flowchart draws code, and an outline the uses, so the blocks of a level cover every end of every use in their place.
///
/// With a grouping (`Hierarchy::grouped`) each group is a block too, where it stands, and a block is without what a group took from it.
pub struct Hierarchy<'g> {
    g: &'g Graph,
    units: Units,
    /// Where each block stands.
    tree: Tree<'g>,
    /// What a folder holds of the blocks the flowchart draws.
    places: Folders<'g>,
    /// The modules of the program's own, each with its part.
    modules: Vec<(&'g Node, String)>,
    /// What stands in each of these, the module itself first, in the order of the graph.
    code: HashMap<&'g str, Vec<&'g Node>>,
    /// What a use starts or ends in, each with whether one of no test does.
    ends: HashMap<&'g str, bool>,
    /// The modules that keep a constant or an alias, as the graph has them: by what reads or imports it, a test as well.
    keeps: HashSet<&'g str>,
    /// The packages whose own module holds no code and is an end of a use.
    bare: HashSet<&'g str>,
    /// The blocks in which code stands that does something (`does`), each with whether some of it is no test code.
    acts: HashMap<String, bool>,
}

/// Every unit, of the top of each part and below.
fn all(units: &Units) -> impl Iterator<Item = &String> {
    units.tops.iter().flat_map(|(_, tops)| tops).chain(units.kids.values().flatten())
}

/// Of `ids`, those that are no test's, where there are any: a name the program has and its tests too means the program's.
fn own_first(mut ids: Vec<String>, is_test: impl Fn(&str) -> bool) -> Vec<String> {
    if ids.iter().any(|id| !is_test(id)) {
        ids.retain(|id| !is_test(id));
    }
    ids
}

/// The blocks that hold one id each, named by it, and a part and a group by their own names.
fn blocks<'i>(ids: impl IntoIterator<Item = &'i String>) -> Vec<Block> {
    ids.into_iter().map(|id| Block { name: bare(id).to_string(), holds: vec![id.clone()] }).collect()
}

impl<'g> Hierarchy<'g> {
    pub fn of(g: &'g Graph) -> Hierarchy<'g> {
        Hierarchy::on(g, Rc::default())
    }

    /// The blocks of the program with the groups someone gives, each where it stands (`Tree::place`). A grouping that is no map is
    /// refused, and so is one of which the program has nothing.
    pub fn grouped(g: &'g Graph, grouping: &Grouping) -> Result<Hierarchy<'g>, String> {
        let mut program = Hierarchy::of(g);
        let groups = Groups::of(grouping, &|name| program.named(name))?;
        program.tree.place(groups, program.units.tops.len() > 1);
        program.acts = program.acting();
        Ok(program)
    }

    fn on(g: &'g Graph, groups: Rc<Groups>) -> Hierarchy<'g> {
        let code = g.own_code(false);
        let (mut ends, mut keeps): (HashMap<&str, bool>, HashSet<&str>) = Default::default();
        for u in g.dependences(true).iter().filter(|u| u.src != u.dst) {
            for end in [u.src, u.dst] {
                *ends.entry(end).or_default() |= code.contains_key(u.src) && code.contains_key(u.dst);
            }
            if u.value().is_some() {
                keeps.insert(u.dst);
            }
        }
        let units = flow::units_beside(g, &|module| ends.contains_key(module));
        let places = Folders::of(g);
        let known: HashSet<&String> = all(&places.units).collect();
        let bare = all(&units).filter(|u| !known.contains(u)).filter_map(|u| ends.get_key_value(u.strip_suffix('$')?));
        let bare = bare.map(|(module, _)| *module).collect();
        let first = units.tops.first().map_or("", |(part, _)| part.as_str());
        let part = |n: &Node| if n.part.is_empty() { first.to_string() } else { n.part.clone() };
        let modules: Vec<_> = g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library).map(|n| (n, part(n))).collect();
        let mut code: HashMap<&str, Vec<&Node>> = modules.iter().map(|(n, _)| (n.id.as_str(), vec![*n])).collect();
        for n in g.nodes.iter().filter(|n| n.kind != NodeKind::Module && !n.library) {
            code.entry(&n.module).and_modify(|held| held.push(n));
        }
        let acts = HashMap::new();
        let mut program = Hierarchy { g, units, tree: Tree::of(g, groups), places, modules, code, ends, keeps, bare, acts };
        program.acts = program.acting();
        program
    }

    /// What `acts` holds, by where the code stands in the tree.
    fn acting(&self) -> HashMap<String, bool> {
        let mut acts: HashMap<String, bool> = HashMap::new();
        for n in self.g.nodes.iter().filter(|n| self.does(n, true)) {
            let (module, piece) = self.tree.piece(n);
            for up in self.tree.way(&piece.map_or(format!("{module}$"), str::to_string)) {
                *acts.entry(up).or_default() |= self.does(n, false);
            }
        }
        acts
    }

    /// The blocks `held` of the place `of`, `rest` around them, as `Blocks::new` makes them, in the tree with the groups.
    pub fn blocks(&self, of: &str, held: Vec<Block>, rest: Vec<String>, tests: bool) -> Blocks {
        Blocks { groups: self.tree.groups.clone(), ..Blocks::new(of, held, rest, tests) }
    }

    /// What stands in the block `at` and in no other block of it, by its id, where `held` is all that does as the code has it: what no
    /// group took, and then the groups that stand there.
    fn level(&self, at: &str, held: Vec<String>) -> Vec<String> {
        // what a block stands in next, of the groups, `held` and `at`
        let next = |id: &String| self.tree.way(id).into_iter().skip(1).find(|up| up == at || group_name(up).is_some() || held.contains(up));
        let stays = |id: &&String| *id == at || next(id).is_none_or(|up| up == at || group_name(&up).is_none());
        let here = |id: &&String| next(id).map_or(at.is_empty(), |up| up == at);
        held.iter().filter(stays).chain(self.tree.groups().filter(here)).cloned().collect()
    }

    /// The block of each id: a part with all it holds, and everything else by itself.
    fn blocks_of(&self, ids: &[String]) -> Vec<Block> {
        ids.iter().flat_map(|id| id.strip_prefix(PART).map_or_else(|| blocks([id]), |part| vec![self.part(part)])).collect()
    }

    /// Every level of the program: the parts beside one another, the top level of each part, what stands in each package, and what
    /// each group holds.
    pub fn levels(&self) -> Vec<Blocks> {
        let level = |of: &str, mut held: Vec<Block>| {
            held.retain(|b| b.holds.iter().all(|id| !self.is_bare(id) || self.counts(id, false)));
            held.retain(|b| !b.holds.iter().all(|id| self.is_emptied(id, true)));
            self.blocks(of, held, vec![], false)
        };
        let parts = (self.units.tops.len() > 1).then(|| level("", self.blocks_of(&self.outermost().1)));
        let tops = self.parts().into_iter().map(|part| level(&part, self.opened(&part)));
        let kids = self.units.kids.keys().chain(self.tree.groups()).map(|u| level(u, self.opened(u)));
        parts.into_iter().chain(tops).chain(kids).collect()
    }

    /// The parts of the program, by their ids.
    fn parts(&self) -> Vec<String> {
        self.units.tops.iter().map(|(part, _)| format!("{PART}{part}")).collect()
    }

    /// The place the outermost level is of, and what stands there: the parts of a program of several, in no place, else the top level of
    /// its one part.
    fn outermost(&self) -> (String, Vec<String>) {
        match self.parts().as_slice() {
            [part] => (part.clone(), self.inner(part)),
            parts => (String::new(), self.level("", parts.to_vec())),
        }
    }

    /// A part as a block: it holds what stands in it (`in_part`). Where that is one group, the part is around it and is not it, and goes by
    /// its own id.
    fn part(&self, name: &str) -> Block {
        let mut holds = self.in_part(name);
        if matches!(holds.as_slice(), [one] if group_name(one).is_some()) {
            holds = vec![format!("{PART}{name}")];
        }
        Block { name: name.to_string(), holds }
    }

    /// The outermost packages and modules of the code of a part, which no other part holds, and the groups that stand in none of these.
    fn in_part(&self, name: &str) -> Vec<String> {
        let theirs = self.modules.iter().filter(|(_, part)| part == name);
        let heads: BTreeSet<&str> = theirs.map(|(n, _)| n.id.split('.').next().unwrap_or(&n.id)).collect();
        let id = format!("{PART}{name}");
        let mut holds: Vec<String> = heads.into_iter().map(str::to_string).collect();
        holds.retain(|head| self.tree.stands_in(head, &id));
        holds.extend(self.tree.groups().filter(|group| self.tree.way(group).get(1) == Some(&id)).cloned());
        holds
    }

    /// Whether `id` is the own module of a package that holds no code.
    fn is_bare(&self, id: &str) -> bool {
        id.strip_suffix('$').is_some_and(|own| self.bare.contains(own))
    }

    /// Whether what stands in `id` counts: a module that is no test, or any module where `tests` are asked for, and so a class or a
    /// function. The own code of a module counts by what it does, so where test code alone does something in it, it is test code; a group
    /// counts by what it holds, and a block that groups took something from by what is left in it.
    fn counts(&self, id: &str, tests: bool) -> bool {
        if let Some(holds) = self.tree.groups.holds.get(id) {
            return holds.iter().any(|id| self.counts(id, tests));
        }
        if let Some(part) = id.strip_prefix(PART) {
            return self.in_part(part).iter().any(|id| self.counts(id, tests));
        }
        if let Some(n) = self.tree.definition(id) {
            return tests || !self.tree.is_test(n);
        }
        let idle = self.is_bare(id) && !self.is_end(id, tests) || self.tree.told_apart(id) && !self.stands_beside(id, tests);
        let tested = !tests && id.ends_with('$') && self.acts.get(id) == Some(&false);
        if idle || tested || self.is_emptied(id, tests) {
            return false;
        }
        let own = id.strip_suffix('$');
        self.modules.iter().any(|(n, _)| (tests || !n.test) && own.map_or_else(|| stands_in(&n.id, id), |own| own == n.id))
    }

    /// Whether a use starts or ends in the own module `id` itself, one of no test but where `tests` are asked for.
    fn is_end(&self, id: &str, tests: bool) -> bool {
        self.ends.get(id.trim_end_matches('$')).is_some_and(|own| *own || tests)
    }

    /// Whether `n` is code that says something of the block it stands in: a class, a function, or a module that does something itself,
    /// keeps a constant, also one a test alone reads, or has a use start or end in it. A sum written in place is a class no module defines.
    fn does(&self, n: &Node, tests: bool) -> bool {
        let own = !n.library && (tests || !self.tree.is_test(n));
        own && match n.kind {
            NodeKind::Module => {
                let acts = !n.touches.is_empty() || !n.sites.is_empty() || n.entry.is_some();
                acts || self.keeps.contains(n.id.as_str()) || self.is_end(&n.id, tests)
            }
            NodeKind::Class => stands_in(&n.id, &n.module),
            kind => kind != NodeKind::External,
        }
    }

    /// The classes and functions written in the module `module`, in its order, each with what is written in it.
    fn defined<'a>(&'a self, module: &'a str) -> impl Iterator<Item = &'g Node> + 'a {
        let code = self.code.get(module).into_iter().flatten().copied();
        code.filter(move |n| self.tree.within(&n.id, module) == [n.id.as_str()])
    }

    /// Whether the own code `x$` of a module is a block beside the classes and functions in it: where it holds something, or holds all there
    /// is, since the module holds none of these.
    fn stands_beside(&self, id: &str, tests: bool) -> bool {
        let module = id.trim_end_matches('$');
        let mut code = self.code.get(module).into_iter().flatten();
        code.any(|n| self.tree.piece(n).1.is_none() && self.does(n, tests)) || self.defined(module).next().is_none()
    }

    /// Whether groups took all of the block `id`: no code that does something stands in it, and no block that they took nothing from.
    fn is_emptied(&self, id: &str, tests: bool) -> bool {
        if let Some(holds) = self.tree.groups.holds.get(id) {
            return holds.iter().all(|id| self.is_emptied(id, tests));
        }
        let acts = self.acts.get(id).is_some_and(|own| tests || *own);
        !acts && !self.tree.taken(id).is_empty() && !self.inner(id).iter().any(|k| k != id && self.counts(k, tests))
    }

    /// The groups that are not among the blocks `asked`, nor the place these are of.
    fn elsewhere(&self, asked: &Blocks) -> Vec<Elsewhere> {
        let drawn: HashSet<&String> = asked.blocks.iter().filter(|b| is_group(b)).flat_map(|b| &b.holds).chain([&asked.of]).collect();
        let only = |why: Away| (why, String::new(), String::new());
        let opens = |id: &str| {
            let is_it = |name: &String| self.is_alone(name) && self.find(name).is_ok_and(|found| found == id);
            [last_name(bare(id)), bare(id).to_string()].into_iter().find(is_it).unwrap_or(id.to_string())
        };
        let mut out = BTreeMap::from([(only(Away::Empty), self.tree.groups.empty.clone())]);
        for id in self.tree.groups().filter(|id| !drawn.contains(id)) {
            let at = self.tree.way(id).get(1).cloned().unwrap_or_default();
            let away = match at {
                at if self.is_emptied(id, true) || self.is_emptied(&at, true) => only(Away::Empty),
                _ if asked.passed.contains(id) => only(Away::Opened),
                at if !asked.tests && !self.counts(id, false) => (Away::Test, at, opens(id)),
                at => (Away::There, at.clone(), opens(&at)),
            };
            out.entry(away).or_default().push(bare(id).to_string());
        }
        out.retain(|_, groups| !groups.is_empty());
        out.into_iter().map(|((why, at, of), groups)| Elsewhere { groups, why, at, of }).collect()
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
        let (of, held) = self.outermost();
        let mut held = self.blocks_of(&held);
        held.retain(|b| b.holds.iter().any(|id| self.counts(id, false)));
        self.through(&of, held, vec![], false)
    }

    /// `held` as the blocks of the place `of`, `rest` around them. A place that holds one block alone, that is no test code, says no more
    /// than that block does, so it is passed through to the first place that holds several, as the hierarchy passes through an only
    /// child: a package beside its tests, a module of functions.
    fn through(&self, of: &str, held: Vec<Block>, rest: Vec<String>, tests: bool) -> Blocks {
        let (mut at, mut asked, mut passed, mut held) = (of.to_string(), "", vec![], held);
        let inside = |id: &str| {
            let mut inner = self.opened(id);
            inner.retain(|b| b.holds.iter().any(|id| self.counts(id, tests)));
            inner
        };
        // the own code of `id` alone is `id`: a module of neither classes nor functions, or a package of which no more counts
        let own = |inner: &[Block], id: &str| match inner {
            [own] => own.holds[0].trim_end_matches('$') == id.trim_end_matches('$'),
            _ => inner.is_empty(),
        };
        while let Some(id) = Some(held.as_slice()).filter(|held| held.len() == 1 && !tests).and_then(|held| self.id(&held[0])) {
            let inner = inside(&id);
            if own(&inner, &id) && inner.first().is_none_or(|b| own(&inside(&b.holds[0]), &id)) {
                break;
            }
            asked = if of.is_empty() { &self.g.root } else { bare(of) };
            passed.push(std::mem::replace(&mut at, id));
            held = inner;
        }
        Blocks { asked: asked.to_string(), passed, ..self.blocks(&at, held, rest, tests) }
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

    /// What `inside` takes to open the block `b`, the shortest that is of no other and gives its blocks: its name, or else its id. None
    /// where it holds no blocks of its own, or is no block of the hierarchy.
    fn way_into(&self, b: &Block) -> Option<String> {
        let id = self.id(b)?;
        let inside = self.inside(&id).ok().filter(|inside| inside.blocks.len() > 1)?;
        let gives_it = |name: &String| self.is_alone(name) && self.inside(name).is_ok_and(|by_name| by_name.blocks == inside.blocks);
        [b.name.clone(), bare(&id).to_string(), id].into_iter().find(gives_it)
    }

    /// The blocks inside the block `name`, a group, a part, a package or a module, by its id or by a name no other block has, with
    /// the rest of the program around them. A block that groups left nothing of is none.
    pub fn inside(&self, name: &str) -> Result<Blocks, String> {
        let id = self.find(name)?;
        if self.is_emptied(&id, true) {
            let taken = self.tree.taken(&id);
            let now: Vec<String> = taken.iter().map(|(of, group)| format!("{} in `{}`", self.tree.called(of, &id), bare(group))).collect();
            return Err(format!("Nothing is left of `{name}`: it stands in groups, {}.", listed(&now)));
        }
        Ok(self.around(&id, self.opened(&id)))
    }

    /// The blocks a folder holds, by whether a file lies in it: the coarsest wholly inside it, and what is in it where that
    /// is one; the outermost level where the folder holds all of the program or none of it. A group that lies wholly inside it is one
    /// of these blocks, and where groups took all of the one block, what lies in the folder is what they took.
    pub fn folder(&self, lies: &dyn Fn(&str) -> bool) -> Blocks {
        let inside = |id: &str| match self.is_emptied(id, false) {
            true => self.around(id, self.lying(&[id.to_string()])),
            false => self.around(id, self.opened(id)),
        };
        let held = self.held(lies);
        match held.as_slice() {
            [] => self.top(),
            [(part, ids, whole)] if *whole || ids.is_empty() => match self.units.tops.len() {
                1 => self.top(),
                _ => inside(&format!("{PART}{part}")),
            },
            [(_, ids, _)] => match ids.as_slice() {
                [one] => inside(one),
                _ => self.around(&common(ids), self.lying(ids)),
            },
            parts => {
                let whole = |(part, ids, whole): &(String, Vec<String>, bool)| {
                    if *whole {
                        vec![format!("{PART}{part}")]
                    } else {
                        ids.clone()
                    }
                };
                let around = self.around("", self.lying(&parts.iter().flat_map(whole).collect::<Vec<_>>()));
                if around.rest.is_none() {
                    self.top()
                } else {
                    around
                }
            }
        }
    }

    /// The blocks of a folder that holds the blocks `held` of the code: these, each group that lies wholly in them, and what of them
    /// stands in a group that does not, but for what stands in another of these.
    fn lying(&self, held: &[String]) -> Vec<Block> {
        let lies = |id: &String| self.tree.groups.code(id).iter().all(|code| held.iter().any(|h| self.tree.stood_in(code, h)));
        let mut all: Vec<String> = held.iter().chain(self.tree.groups()).chain(self.tree.named()).filter(|id| lies(id)).cloned().collect();
        let mut seen = HashSet::new();
        all.retain(|id| seen.insert(id.clone()));
        all.retain(|id| !self.tree.way(id)[1..].iter().any(|up| seen.contains(up)));
        self.blocks_of(&all)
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
            if ids.len() > 1 && !of.is_empty() && self.written(&of).iter().all(|id| self.lies_in(id, &modules)) {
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

    /// What stands in the block `id`: what a group holds, the level of a part, the blocks of a package, or the classes and functions of a
    /// module with the module's own code beside them. Each is finer than the block.
    fn opened(&self, id: &str) -> Vec<Block> {
        self.blocks_of(&self.inner(id))
    }

    /// What stands in the block `id`, by the ids: as the code has it (`written`), but for what a grouping changes.
    fn inner(&self, id: &str) -> Vec<String> {
        let named = |holds: &Vec<String>| holds.iter().filter(|id| group_name(id).is_none()).cloned().collect();
        self.level(id, self.tree.groups.holds.get(id).map_or_else(|| self.written(id), named))
    }

    /// What the code has in the block `id`.
    fn written(&self, id: &str) -> Vec<String> {
        if let Some(name) = id.strip_prefix(PART) {
            return self.units.tops.iter().find(|(part, _)| part == name).map_or(vec![], |(_, tops)| tops.clone());
        }
        if let Some(kids) = self.units.kids.get(id) {
            return kids.clone();
        }
        // a package the picture passes through: the outermost of the blocks that stand in it
        let below: Vec<&String> = all(&self.units).filter(|u| stands_in(u, id) && *u != id).collect();
        if !below.is_empty() && !id.ends_with('$') {
            return below.iter().filter(|u| !below.iter().any(|up| up != *u && stands_in(u, up))).map(|u| u.to_string()).collect();
        }
        // a class, a function and a module's own code told from them hold no blocks
        if self.tree.told_apart(id) || self.tree.definition(id).is_some() {
            return vec![];
        }
        let module = id.trim_end_matches('$');
        let own = Some(format!("{module}$")).filter(|own| self.stands_beside(own, true));
        self.defined(module).map(|n| n.id.clone()).chain(own).collect()
    }

    /// `held` as the blocks of the place `of`, the rest of the program as one block around them, and test code left out but for a
    /// place that holds no other.
    fn around(&self, of: &str, mut held: Vec<Block>) -> Blocks {
        let ids: HashSet<String> = held.iter().flat_map(|b| &b.holds).cloned().collect();
        let tests = !ids.iter().any(|id| self.counts(id, false));
        held.retain(|b| b.holds.iter().any(|id| self.counts(id, tests)));
        // a unit apart from the blocks: none of them stands in it, and it stands in none
        let touched: HashSet<String> = ids.iter().flat_map(|id| self.tree.way(id).split_off(1)).collect();
        let inside = |u: &str| self.tree.way(u).iter().any(|up| ids.contains(up));
        let mut rest: Vec<String> = vec![];
        let mut open = self.outermost().1;
        open.reverse();
        while let Some(u) = open.pop() {
            if inside(&u) {
                continue;
            }
            if !touched.contains(&u) {
                rest.extend(self.blocks_of(&[u]).remove(0).holds);
                continue;
            }
            let mut inner = self.inner(&u);
            // the own code of a package's module, beside the classes, functions and groups that stand in the module
            if inner.contains(&u) {
                inner.retain(|id| *id != u);
                rest.push(u);
            }
            open.extend(inner.into_iter().rev());
        }
        let all: HashSet<String> = rest.iter().cloned().collect();
        rest.retain(|u| self.counts(u, tests) && !self.tree.way(u)[1..].iter().any(|up| group_name(up).is_some() && all.contains(up)));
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
        let way = self.tree.way(&first.id);
        let (kind, at) = match way.iter().find_map(|up| group_name(up)) {
            Some(group) => ("the group ", group),
            None => ("", first.module.as_str()),
        };
        let others = more.iter().map(|n| format!("a {} in `{}`", what(n), n.module)).collect::<Vec<_>>();
        let also = if others.is_empty() { String::new() } else { format!(" The name is also {}.", listed(&others)) };
        Some(format!("`{name}` is a {} and holds no blocks: it stands in {kind}`{at}`, which `--of {at}` opens.{also}", what(first)))
    }

    /// The block `name` is by its id, else the part it names. A module is a package or a block, and a package the picture passes
    /// through is found by what stands in it.
    fn by_id(&self, name: &str) -> Option<String> {
        if all(&self.units).any(|u| stands_in(u, name)) || self.modules.iter().any(|(n, _)| n.id == name) {
            return Some(name.to_string());
        }
        let part = name.strip_prefix(PART).unwrap_or(name);
        self.units.tops.iter().any(|(id, _)| id == part).then(|| format!("{PART}{part}"))
    }

    /// Whether `id` is the whole id of a block in a module: a class, a function, or the module's own code beside them. The ids of others may
    /// end in it (`web.page`, a function of the module `web`, beside the module `shop.web.page`).
    fn is_written(&self, id: &str) -> bool {
        let defined = self.tree.definition(id).filter(|n| !n.library && n.kind != NodeKind::External);
        let own = || self.tree.told_apart(id) && self.modules.iter().any(|(n, _)| id.strip_suffix('$') == Some(&n.id));
        defined.is_some_and(|n| self.tree.within(id, &n.module) == [id]) || own() && self.stands_beside(id, true)
    }

    /// The blocks that go by `name`, by their ids or as an outline prints them: those of the levels, else any other module or package.
    fn called(&self, name: &str) -> Vec<String> {
        let ends = format!(".{name}");
        let goes_by = |id: &String| id == name || last_name(id) == name || id.ends_with(&ends);
        let own = |ids: BTreeSet<String>| own_first(ids.into_iter().filter(goes_by).collect(), |id| !self.counts(id, false));
        let levels = own(all(&self.units).cloned().collect());
        if !levels.is_empty() {
            return levels;
        }
        let modules = self.modules.iter().flat_map(|(n, _)| self.tree.written(&format!("{}$", n.id)));
        let is_block = |id: &String| !id.ends_with('$') || self.tree.told_apart(id) && self.stands_beside(id, true);
        own(modules.filter(|id| !id.starts_with(PART) && goes_by(id) && is_block(id)).collect())
    }

    /// Of `ids`, which go by one name, the one that stands furthest out, where there is one: the one whose id has the fewest names.
    fn outermost_of(&self, ids: Vec<String>) -> Vec<String> {
        let depth = |id: &String| std::iter::successors(Some(id.as_str()), |id| above(id)).count();
        let least = ids.iter().map(depth).min();
        match ids.iter().filter(|id| Some(depth(id)) == least).collect::<Vec<_>>().as_slice() {
            [one] => vec![one.to_string()],
            _ => ids,
        }
    }

    /// Whether no two blocks go by `name`.
    fn is_alone(&self, name: &str) -> bool {
        self.by_id(name).is_some() || self.called(name).len() < 2
    }

    /// The ids `name`, that a group is said to hold, is of: the one it is, else those of the blocks that go by it, else those of the
    /// classes and functions. A name of code that stays with what holds it is refused with what that is.
    fn named(&self, name: &str) -> Result<Vec<String>, String> {
        let itself = || self.is_written(name).then(|| name.to_string());
        let blocks = itself().or_else(|| self.by_id(name)).map_or_else(|| self.outermost_of(self.called(name)), |id| vec![id]);
        if !blocks.is_empty() {
            return Ok(blocks);
        }
        let ends = format!(".{name}");
        let goes_by = |id: &str| id == name || id.ends_with(&ends);
        let code = self.g.own_code(true);
        let held: Vec<&Node> = code.values().copied().filter(|n| n.kind != NodeKind::Module && goes_by(&n.id)).collect();
        // the blocks of a module, by whatever name it has them (`app.GET /notes`): a sum written in place is a class no module defines
        let moves = held.iter().filter(|n| self.tree.within(&n.id, &n.module) == [n.id.as_str()]).map(|n| n.id.clone()).collect();
        let moves = self.outermost_of(own_first(moves, |id| self.tree.is_test(code[id])));
        // a constant or an alias is no piece of the graph, which has it by what reads or imports it, what sets it and what a function changes
        let named = |e: &&model::Edge| matches!(e.kind, EdgeKind::Imports | EdgeKind::Reads);
        let used = self.g.edges.iter().filter(named).filter_map(|e| Some((e.dst.as_str(), e.via.as_deref()?)));
        let kept = self.g.nodes.iter().flat_map(|n| &n.touches).filter(|t| t.kind == model::World::Global);
        let set = self.modules.iter().flat_map(|(n, _)| {
            let given = n.sites.iter().flat_map(|s| &s.gives).map(|given| given.name.as_str());
            n.binds.iter().map(|bound| bound.name.as_str()).chain(given).map(|name| (n.id.as_str(), name))
        });
        let values = used.chain(kept.filter_map(|t| t.artifact.rsplit_once('.'))).chain(set);
        let modules =
            values.filter(|(module, value)| code.contains_key(module) && goes_by(&format!("{module}.{value}"))).map(|(module, _)| module);
        let classes: BTreeSet<&str> = held.iter().filter_map(|n| self.tree.class_around(n)).collect();
        let (what, holder, of) =
            if classes.is_empty() { ("constant or an alias", "module", modules.collect()) } else { ("method", "class", classes) };
        let of: Vec<String> = of.iter().map(|id| format!("`{id}`")).collect();
        match of.as_slice() {
            _ if !moves.is_empty() => Ok(moves),
            [] => Ok(vec![]),
            [one] => Err(format!("it is a {what} of the {holder} {one} and stays with it. Name {one}.")),
            _ => Err(format!("it is a {what} of each of {}, and stays with its {holder}. Name the {holder}.", spaced(&few(of, NAMES)))),
        }
    }

    /// The id of the block `name` stands for: the group of that name, else the id it is, else the part it names, else the one block
    /// that goes by it. A name no block has, or two have, is refused with the names there are.
    fn find(&self, name: &str) -> Result<String, String> {
        if let Some(group) = self.tree.groups().find(|id| *id == name || bare(id) == name) {
            return Ok(group.clone());
        }
        if let Some(id) = self.by_id(name) {
            return Ok(id);
        }
        match self.outermost_of(self.called(name)).as_slice() {
            [one] if !self.tree.told_apart(one) => Ok(one.to_string()),
            [] | [_] => Err(self.holds_none(name).unwrap_or_else(|| {
                let units: BTreeSet<&String> = all(&self.units).collect();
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
