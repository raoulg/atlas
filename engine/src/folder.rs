//! What of a program a place of the repository holds, a folder or a file: the coarsest blocks that lie wholly inside it. A place is
//! asked by whether it holds a file, so nothing is read here. Where the reading of a place starts (`story::Starts`) and the outline
//! of a folder (`outline::Hierarchy::folder`) are read from it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Bound;

use crate::flow::{self, Units};
use crate::model::{self, Graph, Node, NodeKind};

/// What the places of a program are read from: its hierarchy, and the code and the file of each of its modules.
pub(crate) struct Folders<'g> {
    g: &'g Graph,
    pub(crate) units: Units,
    /// The modules that hold code of the program's own, by their ids.
    modules: BTreeMap<&'g str, Code>,
    /// The file of each module of the program, with code in it or without.
    files: HashMap<&'g str, &'g str>,
}

/// The code a module holds.
pub(crate) struct Code {
    /// It holds a function, or runs a body of its own: a box of the overview's plan.
    pub(crate) runs: bool,
    /// All that runs in it is test code.
    pub(crate) test: bool,
}

/// The module a block is named by: a package's own code (`pkg$`) is the package's.
pub(crate) fn own_module(u: &str) -> &str {
    u.strip_suffix('$').unwrap_or(u)
}

impl<'g> Folders<'g> {
    pub(crate) fn of(g: &'g Graph) -> Folders<'g> {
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
        Folders { g, units: flow::units(g), modules, files }
    }

    /// What of the program a folder holds, for each part it holds code of: the coarsest blocks of the part wholly inside the
    /// folder, and whether they are all of the part.
    pub(crate) fn held(&self, inside: &dyn Fn(&str) -> bool) -> Vec<(String, Vec<String>, bool)> {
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
    pub(crate) fn part_of(&self, n: &'g Node) -> &str {
        let first = || self.units.tops.first().map_or("", |(part, _)| part.as_str());
        Some(n.part.as_str()).filter(|p| !p.is_empty()).unwrap_or_else(first)
    }

    /// The blocks of the top level of `part`.
    fn tops(&self, part: &str) -> &[String] {
        self.units.tops.iter().find(|(p, _)| p == part).map_or(&[], |(_, tops)| tops)
    }

    /// The coarsest blocks of `part` with code that lie wholly inside a place (`lies_in`): each module of it that holds code
    /// and whose file `inside` holds lies in one of them.
    pub(crate) fn blocks(&self, part: &str, inside: &dyn Fn(&str) -> bool) -> Vec<String> {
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
    pub(crate) fn module_in(&self, u: &str) -> String {
        let own = own_module(u);
        let below = format!("{own}.");
        let first = || self.modules.keys().find(|m| m.starts_with(&below)).map_or(own, |m| m);
        if self.g.node(own).is_some() { own } else { first() }.to_string()
    }

    /// The code of the block `u`, module by module: of the package itself, and, but for a package's own code (`pkg$`), of
    /// every module below it.
    pub(crate) fn code(&self, u: &str) -> Vec<&Code> {
        let own = self.modules.get(own_module(u));
        let below = format!("{u}.");
        let from = self.modules.range::<str, _>((Bound::Included(below.as_str()), Bound::Unbounded));
        own.into_iter().chain(from.take_while(|(m, _)| m.starts_with(&below)).map(|(_, c)| c)).collect()
    }

    /// Whether `blocks` are all of `part`: every block of its top level that runs, but for its test code, is one of them,
    /// every block with code where none runs, and every module where none holds code: a part of constants alone is whole in the
    /// place that holds its files.
    pub(crate) fn is_whole(&self, part: &str, blocks: &[String], inside: &dyn Fn(&str) -> bool) -> bool {
        let holds = |asked: &dyn Fn(&Code) -> bool| {
            let tops: Vec<&String> = self.tops(part).iter().filter(|u| self.code(u).iter().any(|c| asked(c))).collect();
            (!tops.is_empty()).then(|| tops.iter().all(|u| blocks.contains(u)))
        };
        let constants = || self.tops(part).iter().all(|u| self.lies_in(u, inside));
        holds(&|c| c.runs && !c.test).or_else(|| holds(&|_| true)).unwrap_or_else(constants)
    }
}
