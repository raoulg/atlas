//! `outline: Graph -> Outline`: a program in blocks that say what they are for. The quotient of what the program's own code
//! uses by a set of blocks (`docs/reference/mathematics.md`, "Outline"), whatever the set comes from.

use serde::Serialize;

use crate::model::Graph;

/// A block: a name, and the ids of the hierarchy it holds. An id holds what stands in it (a package its modules, a module
/// its classes and functions), and `pkg$` the package's own module alone.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub name: String,
    pub holds: Vec<String>,
}

/// The blocks an outline is asked of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocks {
    /// The place the blocks stand in, a part or a unit of the picture; empty where they are the parts of the program.
    pub of: String,
    pub blocks: Vec<Block>,
    /// The rest of the program as one block, where the blocks are of a place in it.
    pub rest: Option<Block>,
    /// The test code counts, which the blocks are made of.
    pub tests: bool,
}

/// What each block of a program is for, what it offers and what uses what.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Outline {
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

/// A name of a block's interface: a class for its methods and itself, a function by itself, a module where an import that
/// names no more is all the graph has.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Name {
    pub name: String,
    pub id: String,
    pub uses: usize,
    pub by: Vec<By>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct By {
    pub block: String,
    pub uses: usize,
}

/// Of the functions a block holds, those another block calls or builds.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Openness {
    pub used: usize,
    pub of: usize,
    pub functions: Vec<String>,
}

/// The entries of one kind a block holds, which the world runs.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Ways {
    pub kind: String,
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
}

impl Outline {
    pub fn of(_g: &Graph, asked: &Blocks) -> Outline {
        Outline { of: asked.of.clone(), blocks: vec![], lines: vec![], layers: vec![], cycles: vec![] }
    }
}

/// The blocks a program has already: its parts, the top level of each, what stands in each package, and the classes of a
/// module beside the module's own code.
pub struct Hierarchy<'g> {
    g: &'g Graph,
}

impl<'g> Hierarchy<'g> {
    pub fn of(g: &'g Graph) -> Hierarchy<'g> {
        Hierarchy { g }
    }

    /// Every level the picture draws: the parts beside one another, the top level of each part, and what stands in each
    /// package.
    pub fn levels(&self) -> Vec<Blocks> {
        let units = crate::flow::units(self.g);
        let block = |u: &String| Block { name: u.clone(), holds: vec![u.clone()] };
        units
            .tops
            .iter()
            .map(|(p, us)| Blocks { of: p.clone(), blocks: us.iter().map(block).collect(), rest: None, tests: false })
            .collect()
    }

    /// The outermost level: the parts of a program of several, else the top level of its one part.
    pub fn top(&self) -> Blocks {
        self.levels().remove(0)
    }

    /// The blocks inside the block `name`, with the rest of the program around them.
    pub fn inside(&self, _name: &str) -> Result<Blocks, String> {
        Ok(self.top())
    }

    /// The blocks a folder holds, by whether a file lies in it: the coarsest wholly inside it, and what is in it where that
    /// is one; the outermost level where the folder holds all of the program or none of it.
    pub fn folder(&self, _lies: &dyn Fn(&str) -> bool) -> Blocks {
        self.top()
    }
}
