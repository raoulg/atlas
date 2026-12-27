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

/// What the imports of one place give names there: of the module itself, or of a body or a module written in place in it. Each name with
/// the path of what it names, as an import writes it (`Import::path`).
#[derive(Clone)]
pub struct Taken {
    /// Where those names are the ones meant.
    pub scope: Scope,
    pub names: HashMap<String, String>,
    /// The modules and types of which every name is taken there.
    pub globs: Vec<String>,
}

impl Taken {
    /// What a module takes before any import is read: nothing, at its own level, which stands first.
    pub fn none() -> Vec<Taken> {
        vec![Taken { scope: Scope::Module, names: HashMap::new(), globs: vec![] }]
    }

    /// Adds these to `all` that a module takes: to those of the same place, of which a later one gives a name anew.
    pub fn join(self, all: &mut Vec<Taken>) {
        match all.iter_mut().find(|t| t.scope == self.scope) {
            Some(there) => {
                there.names.extend(self.names);
                there.globs.extend(self.globs);
            }
            None => all.push(self),
        }
    }
}

/// What the imports at the module's own level bind `name` to, of all it takes.
pub fn at_the_top<'t>(taken: &'t [Taken], name: &str) -> Option<&'t String> {
    taken.first()?.names.get(name)
}

/// A name the code of a module reads: by which piece, the path it starts, and where it is written.
pub struct Read<'s> {
    /// The piece that reads it, by its place among those given; none for the module's own code.
    pub by: Option<usize>,
    pub path: Vec<&'s str>,
    /// What the first name of the path names where an import in a body says so (`Taken`), as an import writes it.
    pub taken: Option<String>,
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
/// the graph, a function, a class: a name is read by the innermost it stands in, and one in a decorator by what that stands on. `taken`
/// is what the imports in its bodies give names, of whose globs `globbed` says what they bring by a name.
pub fn names<'s>(
    root: TsNode,
    src: &'s [u8],
    syntax: &Syntax,
    pieces: &HashMap<Range, usize>,
    taken: &[Taken],
    globbed: &dyn Fn(&Taken, &str) -> Option<String>,
) -> Names<'s> {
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
            let mut read = |path| {
                met.push((Read { by: piece, path, taken: None, at: n.start_byte(), line: n.start_position().row as u32 + 1 }, function))
            };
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
    // a name is the module's where no other of that name is meant: the innermost place that binds it says which. Of one place `global` says
    // it before an import does (2), and an import before any other binding (1, 0): `except ImportError: np = None`
    enum Means {
        Local,
        Taken(String),
        Module,
    }
    let over = |scope: Scope, at: usize, function: usize| match scope {
        Scope::Within(r) | Scope::Given(r) if r.0 <= at && at < r.1 => Some(r.0),
        Scope::Class(r) if r.0 <= at && at < r.1 && function < r.0 => Some(r.0),
        _ => None,
    };
    let means = |name: &str, at: usize, function: usize| {
        let of = |s: &Scope| Some((over(*s, at, function)?, if matches!(s, Scope::Given(_)) { 2 } else { 0 }, None));
        let local = bound.get(name).and_then(|scopes| scopes.iter().filter_map(of).max_by_key(|(from, rank, _)| (*from, *rank)));
        let by_import = |t: &Taken| {
            let from = over(t.scope, at, function)?;
            Some((from, 1, Some(t.names.get(name).cloned().or_else(|| globbed(t, name))?)))
        };
        let innermost = taken.iter().filter_map(by_import).chain(local).max_by_key(|(from, rank, _)| (*from, *rank));
        match innermost {
            Some((.., Some(target))) => Means::Taken(target),
            Some((_, 0, _)) => Means::Local,
            _ => Means::Module,
        }
    };
    let meant = |(mut read, function): (Read<'s>, usize)| match means(read.path[0], read.at, function) {
        Means::Local => None,
        Means::Module => Some(read),
        Means::Taken(target) => {
            read.taken = Some(target);
            Some(read)
        }
    };
    out.reads = met.into_iter().filter_map(meant).collect();
    out
}
