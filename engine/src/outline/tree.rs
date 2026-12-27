//! The tree a program is, where each block stands, and what a grouping changes of it (`docs/reference/mathematics.md`, "Grouping"). A
//! group is a node of the tree: what it names stands in it, and it stands in the smallest block of the code that all of it stands in.
//! Everything an outline says is read from the tree, so nothing here says it of a group.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use serde::Serialize;

use super::grouping::{Group, Grouping, Held};
use crate::look::listed;
use crate::model::{self, Graph, Node, NodeKind};

// ---------- the ids of blocks ----------

/// What the id of a part begins with, as a step of the page's says it: a part may go by the name of a package or a module in it
/// (`shop`, a project, and `shop`, the package it ships beside its scripts), and `part:shop` is the part.
pub(super) const PART: &str = "part:";

/// What the id of a group begins with, before its name: a group may go by the name of a block of the code.
const GROUP: &str = "group:";

/// The name of the group `id` is, where it is one.
pub(super) fn group_name(id: &str) -> Option<&str> {
    id.strip_prefix(GROUP)
}

/// An id without what tells a part or a group from a block of the code of its name.
pub(super) fn bare(id: &str) -> &str {
    id.strip_prefix(PART).or(group_name(id)).unwrap_or(id)
}

/// What an id stands in by its own words: a package for a module, a module for a class, a sum for a variant of it.
pub(super) fn above(id: &str) -> Option<&str> {
    let (dot, variant) = (id.rfind('.'), id.rfind("::"));
    dot.max(variant).map(|at| &id[..at])
}

/// Whether the id `inner` stands in `id` or is it, by its own words: a package holds its own code and what is below it.
pub(super) fn stands_in(inner: &str, id: &str) -> bool {
    inner.strip_prefix(id).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '$']))
}

/// The ends of the id `id`, the shortest first: `web`, `shop.web`; of a package's own module as the package itself.
pub(super) fn ends(id: &str) -> Vec<String> {
    let (path, own) = id.strip_suffix('$').map_or((id, ""), |path| (path, " itself"));
    let from = path.rmatch_indices('.').map(|(at, _)| at + 1).chain([0]);
    from.map(|at| format!("{}{own}", &path[at..])).collect()
}

/// The last name of an id, and `pkg$` as the package itself.
pub(crate) fn last_name(id: &str) -> String {
    ends(id).swap_remove(0)
}

// ---------- where a block stands ----------

/// A name in a grouping that says nothing: it is of no one block, since the program has none of it or `several`, or it is of a block that a
/// group is to stand outside and that is around nothing it holds.
#[derive(Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unknown {
    pub id: String,
    /// The group that names it.
    pub group: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub several: Vec<String>,
    /// The group is to stand outside it, and it is around nothing the group holds.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub apart: bool,
}

impl Unknown {
    pub(super) fn said(&self) -> String {
        let Unknown { id, group, several, apart } = self;
        match several.len() {
            _ if *apart => {
                format!("The group {group} is to stand outside `{id}`, which is around nothing it holds, so that changes nothing.")
            }
            0 => format!("No block, class or function goes by `{id}`, which the group {group} names."),
            n => format!("`{id}`, which the group {group} names, is the name of {n} of them: {}.", listed(several)),
        }
    }
}

/// What a grouping changes of the tree the code is: nothing where none is given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Groups {
    /// What each group holds, by the group's id.
    pub(super) holds: BTreeMap<String, Vec<String>>,
    /// The block each group is said to stand outside, of those that are.
    outside: BTreeMap<String, String>,
    /// What stands elsewhere than the code says, with where: what a group names in the group, and each group in the block it stands in
    /// (`Tree::place`). A group of several parts stands beside them, in none.
    moved: BTreeMap<String, String>,
    pub(super) unknown: Vec<Unknown>,
    /// The groups that hold nothing the program has, by their names.
    pub(super) empty: Vec<String>,
}

impl Groups {
    /// What the groups of `grouping` hold. `find` gives the ids a name is of, and refuses what no group can hold.
    pub(super) fn of(grouping: &Grouping, find: &dyn Fn(&str) -> Result<Vec<String>, String>) -> Result<Groups, String> {
        let (mut out, mut seen) = (Groups::default(), HashMap::new());
        for group in &grouping.groups {
            out.fill(group, &mut seen, find)?;
        }
        out.unknown.sort();
        out.empty.sort();
        if out.holds.is_empty() {
            let gone: Vec<String> = out.unknown.iter().map(Unknown::said).collect();
            let gone = if gone.is_empty() { "It names none.".into() } else { gone.join(" ") };
            return Err(format!("Nothing is left of the grouping, which is to hold blocks, classes and functions of the program. {gone}"));
        }
        Ok(out)
    }

    /// Puts what `group` names in it, and the groups inside it, and says whether it is one: a group of nothing the program has is none.
    fn fill<'a>(
        &mut self,
        group: &'a Group,
        seen: &mut HashMap<&'a str, &'a Group>,
        find: &dyn Fn(&str) -> Result<Vec<String>, String>,
    ) -> Result<bool, String> {
        let name = &group.name;
        if let Some(other) = seen.insert(name, group) {
            return Err(format!("Two groups go by the name `{name}`: one holds {}, the other {}.", other.said(), group.said()));
        }
        let id = format!("{GROUP}{name}");
        let mut holds: BTreeSet<String> = BTreeSet::new();
        for held in &group.holds {
            let code = match held {
                Held::Group(inner) => {
                    if self.fill(inner, seen, find)? {
                        holds.insert(format!("{GROUP}{}", inner.name));
                    }
                    continue;
                }
                Held::Code(code) => code,
            };
            let found = find(code).map_err(|why| format!("The group `{name}` cannot hold `{code}`: {why}"))?;
            let [found] = found.as_slice() else {
                self.unknown.push(Unknown { id: code.clone(), group: name.clone(), several: found, apart: false });
                continue;
            };
            if let Some(other) = self.moved.insert(found.clone(), id.clone()).filter(|other| *other != id) {
                let other = bare(&other);
                return Err(format!("`{found}` stands in two groups, `{other}` and `{name}`. A piece of the code stands in one."));
            }
            holds.insert(found.clone());
        }
        if holds.is_empty() {
            self.empty.push(name.clone());
            return Ok(false);
        }
        if let Some(block) = &group.outside {
            let found = find(block).map_err(|why| format!("The group `{name}` cannot stand outside `{block}`: {why}"))?;
            match found.as_slice() {
                [one] => drop(self.outside.insert(id.clone(), one.clone())),
                _ => self.unknown.push(Unknown { id: block.clone(), group: name.clone(), several: found, apart: false }),
            }
        }
        self.holds.insert(id, holds.into_iter().collect());
        Ok(true)
    }

    /// The code a group and the groups in it name, by its ids; an id of the code is itself.
    pub(super) fn code(&self, id: &str) -> Vec<String> {
        let Some(holds) = self.holds.get(id) else { return vec![id.to_string()] };
        holds.iter().flat_map(|id| self.code(id)).collect()
    }
}

/// Where each block of a program stands: a class or a function in its module, a module in its package, a package in its part, as the
/// code has it, and what a group names in the group.
pub(crate) struct Tree<'g> {
    nodes: HashMap<&'g str, &'g Node>,
    /// The part each outermost package or module is of, and the part of what the graph gives none.
    parts: HashMap<&'g str, &'g str>,
    first: &'g str,
    /// What holds modules, by its id.
    packages: HashSet<&'g str>,
    pub(super) groups: Rc<Groups>,
}

impl<'g> Tree<'g> {
    pub(super) fn of(g: &'g Graph, groups: Rc<Groups>) -> Tree<'g> {
        let first = g.parts.first().map_or(g.root.as_str(), |p| p.id.as_str());
        let modules = || g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library).map(|n| (n.id.as_str(), n.part.as_str()));
        let targets = g.make.iter().map(|t| (t.module.as_str(), t.part.as_str()));
        let head = |id: &'g str| id.split('.').next().unwrap_or(id);
        let parts = modules().chain(targets).filter(|(_, part)| !part.is_empty()).map(|(id, part)| (head(id), part)).collect();
        let packages = modules().flat_map(|(id, _)| std::iter::successors(above(id), |id| above(id))).collect();
        Tree { nodes: g.nodes.iter().map(|n| (n.id.as_str(), n)).collect(), parts, first, packages, groups }
    }

    /// The class or function `id` is, where it is one.
    pub(super) fn definition(&self, id: &str) -> Option<&'g Node> {
        self.nodes.get(id).copied().filter(|n| n.kind != NodeKind::Module)
    }

    pub(super) fn is_class(&self, id: &str) -> bool {
        self.definition(id).is_some_and(|n| n.kind == NodeKind::Class)
    }

    /// The class a definition is written in and stays with: a method's, or a sum's for a variant of it.
    pub(super) fn class_around(&self, n: &'g Node) -> Option<&'g str> {
        n.cls.as_deref().or_else(|| above(&n.id).filter(|up| self.is_class(up)))
    }

    pub(super) fn is_test(&self, n: &Node) -> bool {
        model::test_code(n, |id| self.nodes.get(id).copied())
    }

    /// The classes and functions of `module` that `id` is written in, the innermost first, `id` itself where it is one of them. A
    /// method of another module's class and a sum written in place are written in none.
    pub(super) fn within<'i>(&self, id: &'i str, module: &str) -> Vec<&'i str> {
        let defined = |d: &&Node| d.module == module && matches!(d.kind, NodeKind::Class | NodeKind::Function);
        let up = std::iter::successors(Some(id), |id| above(id)).take_while(|up| *up != module && stands_in(up, module));
        up.filter(|up| self.nodes.get(up).is_some_and(defined)).collect()
    }

    /// The piece of the finest cut a node stands in, by its module: the class it is written in, else the function; none of these is the
    /// module's own code.
    pub(super) fn piece(&self, n: &'g Node) -> (&'g str, Option<&'g str>) {
        let module = if n.kind == NodeKind::Module { n.id.as_str() } else { n.module.as_str() };
        let within = self.within(&n.id, module);
        (module, within.iter().find(|id| self.is_class(id)).or(within.last()).copied())
    }

    /// Whether `id` is the own code of a module that holds no other modules, which stands in the module beside the classes and
    /// functions. That of a package is a block of the package, with all that is written in it.
    pub(super) fn told_apart(&self, id: &str) -> bool {
        id.strip_suffix('$').is_some_and(|module| !self.packages.contains(module))
    }

    /// `id` and what it stands in as the code has it, the innermost first: the classes and functions it is written in, the own code of a
    /// package's module (`pkg$`), the module, the packages above it, and the part.
    pub(super) fn written(&self, id: &str) -> Vec<String> {
        if id.starts_with(PART) || group_name(id).is_some() {
            return vec![id.to_string()];
        }
        let definition = self.definition(id);
        let module = definition.map_or(id.strip_suffix('$').unwrap_or(id), |n| n.module.as_str());
        let mut out: Vec<String> = definition.map_or(vec![], |_| self.within(id, module)).into_iter().map(str::to_string).collect();
        let own = format!("{module}$");
        if own == id || definition.is_some() && (out.is_empty() || !self.told_apart(&own)) {
            out.push(own);
        }
        out.extend(std::iter::successors(Some(module), |id| above(id)).map(str::to_string));
        let head = module.split('.').next().unwrap_or(module);
        out.push(format!("{PART}{}", self.parts.get(head).unwrap_or(&self.first)));
        out
    }

    /// `id` and what it stands in, the innermost first: as the code has it up to the first thing a group names, then the group and
    /// those around it, and on from where the outermost of them stands. That is higher in the code than what the group names, so the
    /// way ends.
    pub(super) fn way(&self, id: &str) -> Vec<String> {
        let moved = &self.groups.moved;
        let mut out = vec![];
        let mut next = self.written(id);
        loop {
            let Some(i) = next.iter().position(|up| moved.contains_key(up)) else {
                out.extend(next);
                return out;
            };
            let mut at = moved.get(&next[i]);
            out.extend(next.drain(..=i));
            while let Some(group) = at.filter(|at| group_name(at).is_some()) {
                out.push(group.clone());
                at = moved.get(group);
            }
            let Some(at) = at else { return out };
            next = self.written(at);
        }
    }

    /// The groups, by their ids.
    pub(super) fn groups(&self) -> impl Iterator<Item = &String> {
        self.groups.holds.keys()
    }

    /// The code the groups name, by its ids.
    pub(super) fn named(&self) -> impl Iterator<Item = &String> {
        self.groups.moved.keys().filter(|id| group_name(id).is_none())
    }

    /// Whether `id` stands in the block `block` or is it.
    pub(super) fn stands_in(&self, id: &str, block: &str) -> bool {
        self.way(id).iter().any(|up| up == block)
    }

    /// Whether `id` stands in the block `block` as the code has it, or is it.
    pub(super) fn stood_in(&self, id: &str, block: &str) -> bool {
        self.written(id).iter().any(|up| up == block)
    }

    /// What a block that holds `ids` is said to hold: a group what someone put in it, and a block of the code the code of it, which a
    /// group that stands inside it is no part of.
    pub(super) fn holds(&self, ids: &[String]) -> Vec<String> {
        match ids {
            [one] if group_name(one).is_some() => self.groups.holds[one].clone(),
            holds => holds.iter().filter(|id| group_name(id).is_none()).cloned().collect(),
        }
    }

    /// What groups took from the block `id`, each with where it is now: the outermost group around it that does not hold the block as
    /// well, else the group that names it beside the block.
    pub(super) fn taken(&self, id: &str) -> Vec<(String, String)> {
        if self.groups.moved.is_empty() {
            return vec![];
        }
        let held = self.groups.code(id);
        let around: HashSet<String> = self.way(id).into_iter().collect();
        let was_in = |named: &str| held.iter().any(|h| h != named && self.stood_in(named, h));
        let gone = |named: &String| {
            let way = self.way(named);
            if way.iter().any(|up| up == id) {
                return None;
            }
            let apart = way.iter().take_while(|up| !around.contains(*up)).filter(|up| group_name(up).is_some()).last();
            Some((named.clone(), apart.unwrap_or(&self.groups.moved[named]).clone()))
        };
        self.named().filter(|named| was_in(named)).filter_map(gone).collect()
    }

    /// What `id` is called beside the block it is said of: a group by its name, and code by its id from where that block stands.
    pub(super) fn called(&self, id: &str, block: &str) -> String {
        if let Some(group) = group_name(id) {
            return format!("{group} (a group)");
        }
        let from = self.way(block).into_iter().find(|up| group_name(up).is_none()).unwrap_or_default();
        let whole = |id: &str| ends(id).pop().unwrap_or_default();
        match from.trim_end_matches('$') {
            part if part.is_empty() || part.starts_with(PART) => whole(bare(id)),
            from => id.strip_prefix(from).and_then(|below| below.strip_prefix('.')).map_or_else(|| last_name(id), whole),
        }
    }

    /// Puts `groups` in the tree, each in the smallest block that holds blocks and that all of its code stands in, or in the next one out
    /// of the block it is said to stand outside; as far as the group it is written in reaches, and else in that group itself. Where the
    /// block stands in a group it is not written in, it stands beside that group. Outside a part it stands in none, where there are `several`.
    pub(super) fn place(&mut self, mut groups: Groups, several: bool) {
        let beside = |(group, block): &(&String, &String)| !groups.code(group).iter().any(|code| self.written(code)[1..].contains(block));
        let said =
            |(group, block): (&String, &String)| Unknown { id: block.clone(), group: bare(group).into(), several: vec![], apart: true };
        let apart: Vec<Unknown> = groups.outside.iter().filter(beside).map(said).collect();
        groups.unknown.extend(apart);
        groups.unknown.sort();
        let above = |group: &String| -> Vec<String> {
            let ways: Vec<Vec<String>> = groups.code(group).iter().map(|code| self.written(code).split_off(1)).collect();
            let mut all: Vec<String> = ways[0].iter().filter(|up| ways.iter().all(|way| way.contains(up))).cloned().collect();
            let beyond = groups.outside.get(group).and_then(|block| all.iter().position(|up| up == block)).map_or(0, |at| at + 1);
            all.split_off(beyond.min(all.len().saturating_sub(usize::from(!several))))
        };
        let mut placed: Vec<(Vec<String>, String)> = groups.holds.keys().map(|group| (above(group), group.clone())).collect();
        // what holds the code of a block stands above it, so the groups around a block are in their places before those inside it
        placed.sort_by_key(|(above, _)| above.len());
        self.groups = Rc::new(groups);
        for (above, group) in placed {
            let around = self.groups.holds.iter().find(|(_, holds)| holds.contains(&group)).map(|(around, _)| around.clone());
            let mut way = above.first().map_or(vec![], |block| self.way(block));
            if let Some(around) = &around {
                let reaches = way.iter().position(|up| up == around).unwrap_or(0);
                way.truncate(reaches);
            }
            let beside = way.iter().rposition(|up| group_name(up).is_some()).map_or(0, |at| at + 1);
            if let Some(at) = way.get(beside).cloned().or(around) {
                Rc::make_mut(&mut self.groups).moved.insert(group, at);
            }
        }
    }
}
