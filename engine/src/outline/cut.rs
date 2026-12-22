//! The program as the page takes its outlines from: the finest cut of the uses, and the blocks that stand in one another. The
//! page opens a block without asking anyone, so it takes the quotient itself (`outlineOf` in `viewer/plan.js`), and the law
//! that holds its answer to `Outline::of` is `engine/tests/outlines.rs`.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;

use super::{entries, is_function, Block, Hierarchy, Offered, Pieces, Telling, GLANCE};
use crate::model::{self, EdgeKind, EntryKind, Graph, Node, Reliance, Shared};

/// The finest cut of a program. A node is named by its place in the graph's list of nodes, as `Graph::between_modules` does; a
/// block by its id, and a part as the picture names it (`part:X`), since a module may go by the name of a part.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Cut {
    pub pieces: Vec<Piece>,
    pub uses: Vec<Used>,
    /// The functions a piece runs of another: the one that runs them, the one that holds them. Making a value of a class runs the
    /// initializer it inherits, which may lie in a piece nothing else of the first uses.
    pub runs: Vec<(usize, usize, BTreeSet<usize>)>,
    /// The names the uses go by.
    pub names: Vec<Said>,
    /// The outermost level: the parts of a program of several, else the top level of its one part.
    pub top: Vec<String>,
    /// What stands in each block that opens.
    pub inside: BTreeMap<String, Vec<String>>,
    /// What each part holds, where the program has several: a part is named by its manifest, its code by its modules.
    pub parts: BTreeMap<String, Vec<String>>,
    /// The blocks that hold test code alone, and those that hold no code: a Makefile's targets.
    pub tests: BTreeSet<String>,
    pub bare: BTreeSet<String>,
    /// What the author wrote a block is for.
    pub docs: BTreeMap<String, String>,
    /// How many blocks a reader oversees at a glance (`GLANCE`): above it a picture gives the names alone.
    pub glance: usize,
}

/// A class, or what a module holds beside its classes; its test code is a piece of its own, so that leaving the tests out is a
/// fiber of the same cut.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Piece {
    /// What it stands in, the innermost first (`Pieces::frames`).
    pub frames: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub test: bool,
    /// How many functions it holds.
    #[serde(skip_serializing_if = "none")]
    pub functions: usize,
    /// The entries in it, each with the node that is one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<(usize, EntryKind, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub touches: Vec<Touched>,
}

/// A place of the world a piece touches, with its kind and glyph, and how many of its touches are of that place. It is named by its
/// kind where the code names none of that kind.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Touched {
    pub kind: String,
    pub glyph: String,
    pub place: String,
    /// Only a test says which place it is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub test: bool,
    pub times: usize,
}

/// What a use names, as Atlas says it (`Offered`): the node at a place in the graph, or a constant or an alias of the module at
/// that place.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Said {
    pub said: String,
    pub at: usize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub value: bool,
    /// For a method written in another piece than its class: the class's name, and the piece it stands in. A block that holds
    /// both offers the class, one that holds the method alone the method (`Quotient::offered`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<(usize, usize)>,
}

/// What one piece uses of another.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Used {
    pub from: usize,
    pub to: usize,
    /// Each name it uses, and how often.
    pub names: Vec<(usize, usize)>,
    /// The use that says most (`Pieces::telling`): its place among those of all the program, what uses, what it uses, and the
    /// line.
    pub telling: (usize, usize, usize, u32),
}

/// The names the uses go by, each once.
struct Names<'a, 'g> {
    pieces: &'a Pieces<'g>,
    index: HashMap<&'g str, usize>,
    known: HashMap<Offered<'g>, usize>,
    names: Vec<Said>,
}

impl<'g> Names<'_, 'g> {
    /// The name of `o`, by its place.
    fn of(&mut self, o: Offered<'g>) -> usize {
        if let Some(&i) = self.known.get(&o) {
            return i;
        }
        let said = o.value.map_or_else(|| self.pieces.said(o.piece), str::to_string);
        self.names.push(Said { said, at: self.index[o.piece], value: o.value.is_some(), class: None });
        self.known.insert(o, self.names.len() - 1);
        self.names.len() - 1
    }

    /// What the use `u` names: a method by its class, where both stand in one piece; where they do not, by itself, with the
    /// class beside it. `home` is the piece a node stands in.
    fn offered(&mut self, u: &Reliance<'g>, home: impl Fn(&str) -> Option<usize>) -> usize {
        let class = self.pieces.nodes.get(u.dst).and_then(|n| n.cls.as_deref()).filter(|_| u.value().is_none());
        let whole = |piece| Offered { piece, value: None };
        match class {
            Some(c) if home(c) == home(u.dst) => self.of(whole(c)),
            Some(c) => {
                let (method, class) = (self.of(whole(u.dst)), self.of(whole(c)));
                self.names[method].class = home(c).map(|at| (class, at));
                method
            }
            None => self.of(Offered { piece: u.dst, value: u.value() }),
        }
    }
}

fn none(n: &usize) -> bool {
    *n == 0
}

impl Cut {
    pub fn of(g: &Graph) -> Cut {
        let whole = Pieces::of(g, true);
        let index: HashMap<&str, usize> = g.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let node = |id: &str| whole.nodes.get(id).copied();
        let test = |id: &str| node(id).is_some_and(|n| model::test_code(n, node));

        // each piece in two, its test code apart
        let mut held: BTreeMap<(usize, bool), Vec<&Node>> = BTreeMap::new();
        for n in &g.nodes {
            if let Some(&p) = whole.at.get(n.id.as_str()) {
                held.entry((p, test(&n.id))).or_default().push(n);
            }
        }
        let at: HashMap<(usize, bool), usize> = held.keys().enumerate().map(|(i, k)| (*k, i)).collect();
        let piece = |((p, by_test), nodes): (&(usize, bool), &Vec<&Node>)| Piece {
            frames: whole.frames[*p].clone(),
            test: *by_test,
            functions: nodes.iter().filter(|n| is_function(n)).count(),
            entries: nodes
                .iter()
                .flat_map(|n| entries(&[n]).into_iter().map(|w| (index[n.id.as_str()], w.kind, w.labels.concat())))
                .collect(),
            touches: touched(nodes, &test),
        };
        let pieces = held.iter().map(piece).collect();

        // the uses between them, by the same split
        let home = |id: &str| Some(at[&(*whole.at.get(id)?, test(id))]);
        let mut between: BTreeMap<(usize, usize), Vec<Reliance>> = BTreeMap::new();
        for u in whole.uses.values().flatten() {
            if let (Some(a), Some(b)) = (home(u.src), home(u.dst)) {
                between.entry((a, b)).or_default().push(*u);
            }
        }
        between.retain(|(a, b), _| a != b);
        let mut runs: BTreeMap<(usize, usize), BTreeSet<usize>> = BTreeMap::new();
        for by_test in [false, true] {
            let uses = whole.uses.iter().map(|(k, us)| (*k, us.iter().filter(|u| test(u.src) == by_test).copied().collect())).collect();
            let part = Pieces { nodes: whole.nodes.clone(), shared: Shared::default(), frames: vec![], at: whole.at.clone(), uses };
            for (a, f) in part.runs(g) {
                if let Some(b) = home(f) {
                    runs.entry((at[&(a, by_test)], b)).or_default().insert(index[f]);
                }
            }
        }

        // the uses that say most, one of each pair, in one order over the program: by their kind, and those of a kind as the pieces
        // stand
        let mut first: HashMap<Reliance, usize> = HashMap::new();
        for (i, u) in whole.uses.values().flatten().enumerate() {
            first.entry(*u).or_insert(i);
        }
        let mut kinds: HashMap<(EdgeKind, EdgeKind), Ordering> = HashMap::new();
        let mut says_more = |x: &Reliance<'_>, y: &Reliance<'_>| *kinds.entry((x.kind, y.kind)).or_insert_with(|| more(g, &whole, x, y));
        let mut most: Vec<((usize, usize), Telling)> = between.iter().filter_map(|(k, us)| Some((*k, whole.telling(g, us)?))).collect();
        most.sort_by(|(_, x), (_, y)| says_more(&x.by, &y.by).then(first[&x.by].cmp(&first[&y.by])));
        let mut names = Names { pieces: &whole, index: index.clone(), known: HashMap::new(), names: vec![] };
        let mut uses = vec![];
        for (nth, (k, t)) in most.iter().enumerate() {
            let mut used: BTreeMap<usize, usize> = BTreeMap::new();
            for u in &between[k] {
                *used.entry(names.offered(u, home)).or_default() += 1;
            }
            let user = names.of(Offered { piece: t.by.src, value: None });
            let of = names.of(Offered { piece: t.by.dst, value: t.by.value() });
            uses.push(Used { from: k.0, to: k.1, names: used.into_iter().collect(), telling: (nth, user, of, t.line) });
        }
        let names = names.names;

        let blocks = Hierarchy::of(g);
        let tops = &blocks.units.tops;
        let several = tops.len() > 1;
        let ids = |held: Vec<Block>| held.iter().map(|b| b.holds[0].clone()).collect::<Vec<String>>();
        let named = |part: &String| format!("part:{part}");
        let parts: BTreeMap<String, Vec<String>> =
            tops.iter().filter(|_| several).map(|(part, _)| (named(part), blocks.part(part).holds)).collect();
        let mut inside: BTreeMap<String, Vec<String>> =
            tops.iter().filter(|_| several).map(|(part, units)| (named(part), units.clone())).collect();
        let mut open: Vec<&String> = tops.iter().flat_map(|(_, units)| units).collect();
        // a module may go by the name of a part, and the name alone is the part's: what stands in the module is asked of its own code
        let is_part = |id: &str| several && tops.iter().any(|(part, _)| part == id);
        while let Some(id) = open.pop() {
            let held = match blocks.units.kids.get(id) {
                Some(kids) => kids.clone(),
                None if is_part(id) => ids(blocks.opened(&format!("{id}$"))),
                None => ids(blocks.opened(id)),
            };
            if held != [id.clone()] && held != [format!("{id}$")] {
                open.extend(blocks.units.kids.get(id).into_iter().flatten());
                inside.insert(id.clone(), held);
            }
        }
        // every id a block is asked by, and what a part holds, by which the rest of the program names it
        let units = tops.iter().flat_map(|(_, units)| units).chain(parts.values().flatten());
        let known: BTreeSet<&String> = inside.keys().chain(inside.values().flatten()).chain(units).collect();
        let counts = |id: &str, tests| match parts.get(id) {
            Some(code) => code.iter().any(|id| blocks.counts(id, tests)),
            None => blocks.counts(id, tests),
        };
        let without = |tests| known.iter().filter(|id| !counts(id, tests)).map(|id| id.to_string()).collect::<BTreeSet<String>>();
        let bare = without(true);
        let tests = without(false).difference(&bare).cloned().collect();
        let doc = |id: &str| match parts.get(id).map(Vec::as_slice) {
            Some([one]) => node(one).map(|n| n.doc.clone()),
            Some(_) => None,
            None => node(id.trim_end_matches('$')).map(|n| n.doc.clone()),
        };
        let docs = known.iter().filter_map(|id| Some((id.to_string(), doc(id).filter(|d| !d.is_empty())?))).collect();
        Cut {
            pieces,
            uses,
            runs: runs.into_iter().filter(|((a, b), _)| a != b).map(|((a, b), fs)| (a, b, fs)).collect(),
            names,
            top: match tops.as_slice() {
                [(_, units)] => units.clone(),
                parts => parts.iter().map(|(part, _)| named(part)).collect(),
            },
            inside,
            parts,
            tests,
            bare,
            docs,
            glance: GLANCE,
        }
    }
}

/// The places of the world `held` touches, by their kind, their name and whether only tests name them (`test` says which callers
/// are).
fn touched(held: &[&Node], test: &dyn Fn(&str) -> bool) -> Vec<Touched> {
    let mut by: BTreeMap<(String, String, bool), Touched> = BTreeMap::new();
    for t in held.iter().flat_map(|n| &n.touches) {
        let at = t.drawn();
        if at.test {
            continue;
        }
        let kind = at.place.kind().to_string();
        let place = if at.place.whole() { kind.clone() } else { at.place.label };
        let test = !t.by.is_empty() && t.by.iter().all(|both| both.names().any(test));
        by.entry((kind.clone(), place.clone(), test))
            .or_insert(Touched { kind, glyph: at.place.glyph.to_string(), place, test, times: 0 })
            .times += 1;
    }
    by.into_values().collect()
}

/// Which of two uses says more of what a line stands for, as `Pieces::telling` picks it, by their kinds alone.
fn more<'g>(g: &Graph, pieces: &Pieces<'g>, x: &Reliance<'g>, y: &Reliance<'g>) -> Ordering {
    let first = |a: &Reliance<'g>, b: &Reliance<'g>| pieces.telling(g, &[*a, *b]).is_some_and(|t| t.by == *a);
    match (first(x, y), first(y, x)) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}
