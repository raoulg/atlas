//! Which names a module's code reads, and which piece of it reads each (`docs/reference/mathematics.md`, "Uses"): one walk of the
//! module, the same in every language. A body that reads a name uses it, whatever stands around the name, so nothing here asks what
//! that is. A reader says how its language writes a name (`Syntax`) and which definitions are pieces of the graph; what a name of the
//! program stands for, and whether the piece uses it in another way already, the graph says (`GraphBuilder::add_reads`).

use std::collections::{HashMap, HashSet};

use tree_sitter::Node as TsNode;

use crate::body::Range;
use crate::tree::text;

/// How a language writes the names its code reads and the names it binds.
pub struct Syntax {
    /// The kinds of node a name is.
    pub names: &'static [&'static str],
    /// The kinds of node in which no code of the module reads a name: an import, which says what a name stands for.
    pub skipped: &'static [&'static str],
    /// The kinds of node that stand before the definition they are of: an attribute, a decorator. A decorator is read by what it
    /// stands on.
    pub before: &'static [&'static str],
    /// The kinds of node whose body does not see the names of a class around it (`Scope::Class`).
    pub functions: &'static [&'static str],
    /// Is the name `n` a label where it stands, that names nothing of the module: the attribute of `x.f`, the keyword of `f(k=v)`.
    pub label: fn(TsNode, &Around, &[u8]) -> bool,
    /// The names that follow the name `n` in the path it starts: `LIMIT` of `lines.LIMIT`, of `lines::LIMIT`.
    pub path: for<'s> fn(TsNode, &Around, &'s [u8]) -> Vec<&'s str>,
    /// The names the node `n` binds, each with where it is the one meant.
    pub binds: for<'t> fn(TsNode<'t>, &Around<'_, 't>, &[u8]) -> Vec<(TsNode<'t>, Scope)>,
    /// The paths a string writes that the language reads as code: a quoted annotation, the braces of a format.
    pub written: for<'s> fn(TsNode, &Around, &'s [u8]) -> Vec<Vec<&'s str>>,
}

/// Where a name that is bound is the one meant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    /// All over the module: it is a name of the module's own.
    Module,
    /// Over this stretch of the code, the functions written in it among it.
    Within(Range),
    /// Over this stretch of a class, but in no function written in it: such a function sees past the class.
    Class(Range),
    /// Over this stretch the function says that it is the module's name after all: Python's `global`.
    Given(Range),
}

/// A name the code of a module reads: by which piece, the path it starts, and where it is written.
pub struct Read<'s> {
    /// The piece that reads it, by its place among those given; none for the module's own code.
    pub by: Option<usize>,
    pub path: Vec<&'s str>,
    pub at: usize,
    pub line: u32,
}

/// The names of a module: those its code reads, in the order they are written, and those it binds at its own level.
#[derive(Default)]
pub struct Names<'s> {
    pub reads: Vec<Read<'s>>,
    pub own: HashSet<&'s str>,
}

/// What stands around a node of the module: the nodes it is in, each with all it holds.
pub struct Around<'a, 't>(&'a [Frame<'t>]);

struct Frame<'t> {
    node: TsNode<'t>,
    /// What it holds, in the order of the source, each with the field it stands in, and the one the walk is at.
    holds: Vec<(TsNode<'t>, Option<&'static str>)>,
    at: usize,
    /// The piece its code is of, and where the innermost function body it is in starts.
    piece: Option<usize>,
    function: usize,
}

impl<'t> Frame<'t> {
    fn of(node: TsNode<'t>, piece: Option<usize>, function: usize) -> Self {
        let mut holds = Vec::with_capacity(node.child_count());
        let mut c = node.walk();
        let mut more = c.goto_first_child();
        while more {
            holds.push((c.node(), c.field_name()));
            more = c.goto_next_sibling();
        }
        Frame { node, holds, at: 0, piece, function }
    }
}

impl<'t> Around<'_, 't> {
    /// The node it stands in, `up` nodes further out.
    pub fn up(&self, up: usize) -> Option<TsNode<'t>> {
        Some(self.frame(up)?.node)
    }

    /// The field of the node `up` nodes out that the way in goes by.
    pub fn field(&self, up: usize) -> Option<&'static str> {
        let f = self.frame(up)?;
        f.holds[f.at].1
    }

    /// The nodes it stands in, the innermost first.
    pub fn all(&self) -> impl Iterator<Item = TsNode<'t>> + '_ {
        self.0.iter().rev().map(|f| f.node)
    }

    /// What stands `by` nodes after it, or before it, in the node it is in; of the node `up` nodes out, what stands beside that.
    pub fn beside(&self, up: usize, by: isize) -> Option<TsNode<'t>> {
        let f = self.frame(up)?;
        f.holds.get(f.at.checked_add_signed(by)?).map(|(n, _)| *n)
    }

    fn frame(&self, up: usize) -> Option<&Frame<'t>> {
        self.0.len().checked_sub(up + 1).map(|i| &self.0[i])
    }
}

/// The names the module `root` reads and binds, in the syntax of its language. `pieces` are the stretches of its code that are pieces of
/// the graph, a function, a class: a name is read by the innermost it stands in, and one in a decorator by what that stands on.
pub fn names<'s>(root: TsNode, src: &'s [u8], syntax: &Syntax, pieces: &HashMap<Range, usize>) -> Names<'s> {
    // each name with where the function body around it starts; and of each name that is bound, where it is meant
    let mut met: Vec<(Read<'s>, usize)> = vec![];
    let mut bound: HashMap<&'s str, Vec<Scope>> = HashMap::new();
    let mut binders: HashSet<usize> = HashSet::new();
    let mut out = Names::default();
    let range = |n: TsNode| (n.start_byte(), n.end_byte());
    let mut frames = vec![Frame::of(root, None, 0)];
    while let Some(f) = frames.last() {
        let Some(&(n, field)) = f.holds.get(f.at) else {
            frames.pop();
            if let Some(f) = frames.last_mut() {
                f.at += 1;
            }
            continue;
        };
        let kind = n.kind();
        let of = match syntax.before.contains(&kind) {
            true => f.holds[f.at..].iter().map(|(n, _)| *n).find(|n| n.is_named() && !n.is_extra() && !syntax.before.contains(&n.kind())),
            false => Some(n),
        };
        let piece = of.and_then(|n| pieces.get(&range(n)).copied()).or(f.piece);
        let function = if field == Some("body") && syntax.functions.contains(&f.node.kind()) { n.start_byte() } else { f.function };
        let around = Around(&frames);
        if n.is_named() && !syntax.skipped.contains(&kind) {
            for (name, scope) in (syntax.binds)(n, &around, src) {
                binders.insert(name.id());
                match scope {
                    Scope::Module => {
                        out.own.insert(text(name, src));
                    }
                    _ => bound.entry(text(name, src)).or_default().push(scope),
                }
            }
            let mut read =
                |path| met.push((Read { by: piece, path, at: n.start_byte(), line: n.start_position().row as u32 + 1 }, function));
            if syntax.names.contains(&kind) {
                if !binders.contains(&n.id()) && !(syntax.label)(n, &around, src) {
                    let mut path = vec![text(n, src)];
                    path.extend((syntax.path)(n, &around, src));
                    read(path);
                }
            } else {
                (syntax.written)(n, &around, src).into_iter().for_each(read);
                if n.child_count() > 0 {
                    frames.push(Frame::of(n, piece, function));
                    continue;
                }
            }
        }
        frames.last_mut().expect("the frame the node is in").at += 1;
    }
    // a name is the module's where no other of that name is meant: the innermost stretch says which
    let hidden = |name: &str, at: usize, function: usize| {
        let over = |s: &Scope| match *s {
            Scope::Within(r) if r.0 <= at && at < r.1 => Some((r.0, true)),
            Scope::Class(r) if r.0 <= at && at < r.1 && function < r.0 => Some((r.0, true)),
            Scope::Given(r) if r.0 <= at && at < r.1 => Some((r.0, false)),
            _ => None,
        };
        let innermost = |scopes: &Vec<Scope>| scopes.iter().filter_map(over).max_by_key(|(from, hides)| (*from, !hides));
        bound.get(name).and_then(innermost).is_some_and(|(_, hides)| hides)
    };
    out.reads = met.into_iter().filter(|(r, function)| !hidden(r.path[0], r.at, *function)).map(|(r, _)| r).collect();
    out
}
