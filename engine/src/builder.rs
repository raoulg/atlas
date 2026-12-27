//! A `Graph` under construction: what a language module fills while it parses, with the
//! scratch it needs for resolution. It never leaves `Language::parse`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use indexmap::IndexMap;

use crate::model::{
    ext, sum, type_label, type_name, Bucket, Dir, Edge, EdgeKind, Entry, EntryKind, Graph, Held, Lang, Node, NodeKind, Shared, Signature,
    Site, Slot, Spelled, Stats, Touch, Unresolved, World,
};
use crate::names::{Names, Read};

/// Per-class facts that only matter during resolution.
#[derive(Default, Clone, Debug)]
pub struct ClassInfo {
    pub bases: Vec<Vec<String>>,
    pub resolved: Vec<String>,
    pub attr_types: BTreeMap<String, String>,
    /// The library types its fields hold, by field: `conn` holds `ext:rusqlite.Connection`.
    pub foreign: BTreeMap<String, String>,
    pub fields: Vec<(String, Vec<Vec<String>>)>,
    /// For a sum (a Rust `enum`): the types its variants carry.
    pub variants: Vec<Vec<String>>,
    /// For a Rust `enum`, each variant that carries data: its name, the types it names, and where
    /// it is written.
    pub arms: Vec<(String, Vec<Vec<String>>, Option<(u32, u32)>)>,
}

/// What the program's classes say of one another: the methods each method overrides, each with
/// the method's parameters named as the base's at the same place, and the classes each class
/// inherits from.
#[derive(Default)]
pub struct Family {
    pub overrides: HashMap<String, Vec<(String, Vec<(String, String)>)>>,
    pub bases: HashMap<String, Vec<String>>,
}

impl Family {
    /// Whether `class` is `of` or inherits from it.
    pub fn is_a(&self, class: &str, of: &str) -> bool {
        let (mut todo, mut seen) = (vec![class], HashSet::new());
        while let Some(c) = todo.pop() {
            if c == of {
                return true;
            }
            if seen.insert(c) {
                todo.extend(self.bases.get(c).into_iter().flatten().map(String::as_str));
            }
        }
        false
    }
}

/// A union a signature writes in place (`Fit | Failed`, `Union[Fit, Failed]`): the names of what
/// it may be, and how it is written.
#[derive(Default, Clone, Debug)]
pub struct Union {
    pub names: Vec<Vec<String>>,
    pub written: String,
}

#[derive(Default, Clone, Debug)]
pub struct SigInfo {
    pub ptypes: Vec<Vec<String>>,
    pub rtypes: Vec<Vec<String>>,
    /// The unions its parameters and its result write in place, read apart from `ptypes` and
    /// `rtypes`: each is a sum when it may be two or more known types.
    pub punions: Vec<Union>,
    pub runions: Vec<Union>,
}

impl SigInfo {
    /// The types of another signature of the same function as well.
    pub fn extend(&mut self, other: SigInfo) {
        let SigInfo { ptypes, rtypes, punions, runions } = other;
        self.ptypes.extend(ptypes);
        self.rtypes.extend(rtypes);
        self.punions.extend(punions);
        self.runions.extend(runions);
    }
}

/// What one declaration of a function's name is, among the declarations of that name in one
/// scope.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Declared {
    /// What runs: the body a call runs, or the getter a read of a property runs.
    Body,
    /// A signature its callers are checked against, apart from the body that runs: an overload.
    Overload,
    /// What runs when a property is assigned or deleted: a setter, a deleter.
    Writer,
}

/// The nodes and edges found so far, and the tables that resolve names into them.
#[derive(Default)]
pub struct GraphBuilder {
    /// Completion has read which functions are doors.
    pub doors_read: bool,
    pub nodes: IndexMap<String, Node>,
    pub edges: Vec<Edge>,
    /// The edges by source, target and kind, and for a change by the input it changes.
    pub edge_set: HashSet<(String, String, EdgeKind, Option<String>)>,
    /// The name the program gives the types of a union written in place, by the union's own id, where it gives them one.
    names_of_sums: HashMap<String, String>,
    pub classes: HashMap<String, ClassInfo>,
    pub sigs: HashMap<String, SigInfo>,
    /// The calls not followed: by the name each is written with, and by what that name is bound to.
    pub unresolved: HashMap<String, u32>,
    pub unresolved_by: Unresolved,
    pub files: BTreeMap<String, String>,
    /// Module id -> local name -> fully qualified target, kept for re-export lookups.
    pub bindings: HashMap<String, HashMap<String, String>>,
    /// The id of a module read outside the packages, by the name its language imports it by,
    /// where an entry point names it so: a flat layout's `ask.py` is imported as `ask` and read as
    /// `_root.ask`.
    pub imported: HashMap<String, String>,
    /// Methods that change their receiver in place.
    pub mutating: HashSet<String>,
    /// Calls whose caller uses what they give back, as (caller, callee).
    pub used: HashSet<(String, String)>,
    /// The bodies linked so far: the program's, and those of the libraries' code read.
    pub linked: [usize; 2],
    /// The libraries read as code, by the id of each one's root.
    pub libraries: BTreeMap<String, crate::model::Dependency>,
    /// The files of the language the reader found in the part and did not read, by the folder each
    /// lies in (`Stats::unread`).
    pub unread: BTreeMap<String, usize>,
    /// The classes whose instances, called, run the values they were built of in order, by their ids, with the parameter
    /// that holds those values: what the language's tables say (`knowledge::PYTHON_RUNS_IN_ORDER`).
    pub containers: HashMap<String, crate::model::Members>,
    /// The method a call of an instance of each class runs, where the language says one runs (`knowledge::PYTHON_CALL_RUNS`):
    /// `Dense.forward` for `Dense`.
    pub runs_on_call: HashMap<String, String>,
    /// What a call of an instance of each library class gives, by the class's id, where a reader knows it: the type the
    /// method it runs is annotated to return (`ext:torch.Tensor` for `ext:torch.Linear`).
    pub gives_when_called: HashMap<String, String>,
}

impl GraphBuilder {
    pub fn add_node(&mut self, mut n: Node) {
        if n.prophecy.is_none() {
            n.prophecy = crate::model::Prophecy::among(&n.decorators);
        }
        self.nodes.insert(n.id.clone(), n);
    }

    /// One declaration of the function `n` names, with the types its signature names. A name
    /// declared more than once in one scope is one node, the declaration that runs: a call's body,
    /// with the overloads declared with it as the signatures its callers see and the types they
    /// name as its own; a property's getter, which is what a reader of the property gets. Until
    /// that declaration comes, the first of the others stands for it. A body declared again
    /// replaces the one before, as the name is bound to the last.
    pub fn declare(&mut self, mut n: Node, sig: SigInfo, declared: Declared) {
        let signature = |n: &Node| Signature { line: n.span.map_or(1, |s| s.0), params: n.params.clone(), returns: n.returns.clone() };
        let Some(old) = self.nodes.get_mut(&n.id) else {
            if declared == Declared::Overload {
                n.overloads = vec![signature(&n)];
            }
            self.sigs.insert(n.id.clone(), sig);
            self.add_node(n);
            return;
        };
        match declared {
            Declared::Writer => {}
            Declared::Overload => {
                old.overloads.push(signature(&n));
                self.sigs.entry(n.id).or_default().extend(sig);
            }
            Declared::Body => {
                n.overloads = std::mem::take(&mut old.overloads);
                match self.sigs.get_mut(&n.id).filter(|_| !n.overloads.is_empty()) {
                    Some(theirs) => theirs.extend(sig),
                    None => {
                        self.sigs.insert(n.id.clone(), sig);
                    }
                }
                self.add_node(n);
            }
        }
    }

    pub fn add_edge(&mut self, src: &str, dst: &str, kind: EdgeKind, via: Option<String>) {
        self.add_call(src, dst, kind, via, vec![]);
    }

    /// The import `import` by the module `src`, as a line to where what it names is written (`follow`); the first import of a
    /// name is the one kept. Where the module does no more than give it to others (`gives`), it hands it on, but for what has
    /// that address already: `from . import views` names the module `views` by its own. And a definition of its own that it only names
    /// anew is no import: a module written in place is kept in the module around it (`mod imp { .. } pub use imp::Exec;`). `names` are
    /// the names the code of the module reads.
    pub fn add_import(&mut self, src: &str, import: &Import, gives: bool, names: Option<&Names>, binds: &dyn Binds) {
        let Some((at, first)) = start(&import.path, binds) else { return };
        let end = self.follow(&at, &first, false, &mut vec![], binds);
        if !self.nodes.contains_key(&end.piece) {
            return;
        }
        // a place that is no piece is named in vain where the code takes something by it that is written there or below it
        if let Some(place) = &end.place {
            let below = |id: &str, of: &str| id == of || id.strip_prefix(of).is_some_and(|rest| rest.starts_with('.'));
            let is_by = |read: &&Read| {
                let from = read.taken.clone().or_else(|| binds.bound(src, read.path[0]));
                from.is_some_and(|from| below(from.trim_end_matches(".*"), place))
            };
            let is_there = |e: End| self.nodes.get(&e.piece).is_some_and(|n| n.module == end.piece || below(&n.module, place));
            if names.iter().flat_map(|n| &n.reads).filter(is_by).filter_map(|read| self.end_of(src, read, binds)).any(is_there) {
                return;
            }
        }
        let address = end.name.as_ref().map_or(end.piece.clone(), |name| format!("{}.{name}", end.piece));
        let has = import.given.as_ref().is_some_and(|given| format!("{src}.{given}") == address);
        if has && self.nodes.get(&end.piece).is_some_and(|n| n.kind != NodeKind::Module) {
            return;
        }
        let hands_on = gives && import.given.is_some() && !has;
        self.add(src, &end.piece, EdgeKind::Imports, end.name, vec![], Some((import.line, hands_on)));
    }

    /// The names the code of the module `m` reads (`names`), each as a line from the piece that reads it, one of `ids` or the module, to
    /// where what it names is written (`follow`): a use, whatever stands around the name. A name bound to a library's is none of the
    /// program's.
    pub fn add_reads(&mut self, m: &str, (names, ids): &(Names, Vec<String>), binds: &dyn Binds) {
        // what a module reads again ends where it did
        let mut ends: HashMap<(Option<&str>, &[&str]), Option<End>> = HashMap::new();
        for read in &names.reads {
            let end = ends.entry((read.taken.as_deref(), &read.path)).or_insert_with(|| {
                let own = |e: &End| e.piece != m || e.place.is_none() && e.name.as_deref().is_some_and(|name| names.own.contains(name));
                self.end_of(m, read, binds).filter(own)
            });
            if let Some(End { piece, name, .. }) = end.clone() {
                let src = read.by.map_or(m, |by| ids[by].as_str());
                self.add(src, &piece, EdgeKind::Reads, name, vec![], Some((read.line, false)));
            }
        }
    }

    /// Where what the code of the module `m` reads by `read` is written: nowhere where that is a module that is no value, or what the
    /// language itself has by a name that stands for a module too (`str::to_owned` beside `mod str;`).
    fn end_of(&self, m: &str, read: &Read, binds: &dyn Binds) -> Option<End> {
        let said = |names: &[&str]| names.iter().rev().map(|name| name.to_string()).collect::<Vec<_>>();
        let end = match &read.taken {
            Some(from) => {
                let (at, first) = start(from, binds)?;
                self.follow(&at, &[said(&read.path[1..]), first].concat(), false, &mut vec![], binds)
            }
            // a library's name is none of the program's
            None if binds.bound(m, read.path[0]).is_some_and(|from| start(&from, binds).is_none()) => return None,
            None => self.follow(m, &said(&read.path), true, &mut vec![], binds),
        };
        let is_builtin = read.path.len() > 1 && binds.is_builtin(read.path[0]);
        let is_module = |end: &End| self.nodes.get(&end.piece).is_none_or(|n| n.kind == NodeKind::Module);
        Some(end).filter(|end| self.nodes.contains_key(&end.piece) && !(end.is_past && is_module(end)) && (end.is_found || !is_builtin))
    }

    /// Where the program writes what `names`, the last first, name one after the other from the place `at` (`Binds`), as its own code has
    /// them (`own`) or as others do. A name is what the place binds it to: what an import gives it, which is one name with what it names
    /// and is followed to where that is written, through however many hand it on; what the place writes itself; or the place below it that
    /// has the name. The path is followed whole: where a module and a function are no values with names of their own (`Binds::is_value`), a
    /// name that is both is on the way to another the module (`mod price; use price::price; price::CENT`), and at its end the function. `asked` are the names that are being followed.
    fn follow(&self, at: &str, names: &[String], own: bool, asked: &mut Vec<String>, binds: &dyn Binds) -> End {
        let home = binds.home(at).unwrap_or(at);
        let below = |path: &str| path.strip_prefix(home).map_or(path, |rest| rest.trim_start_matches('.')).to_string();
        let Some((name, rest)) = names.split_last() else {
            let place = Some(at.to_string()).filter(|at| at != home);
            return End { piece: home.to_string(), name: place.as_deref().map(below), place, is_past: !binds.is_value(), is_found: true };
        };
        let path = format!("{at}.{name}");
        let written = |is_found: bool| End { piece: home.to_string(), name: Some(name.clone()), place: None, is_past: false, is_found };
        let is_asked = asked.contains(&path);
        // where what gives the place the name has it from; what gives it to the place of that name means that place (`from . import views`)
        let given = |target: String, asked: &mut Vec<String>| {
            let (place, first) = start(&target, binds)?;
            asked.push(path.clone());
            let end = match target == path && binds.holds(at, name) {
                true => self.follow(&path, rest, false, asked, binds),
                false => self.follow(&place, &[rest, &first].concat(), false, asked, binds),
            };
            asked.pop();
            Some(end)
        };
        // the first that can be meant stands, else the first
        let mut past: Option<End> = None;
        let bound = if own { binds.bound(at, name) } else { binds.taken(at, name) };
        if let Some(target) = bound.filter(|_| !is_asked) {
            // a library's name is written past the program
            let Some(end) = given(target, asked) else { return written(true) };
            if !end.is_past {
                return end;
            }
            past = Some(end);
        }
        let beneath = binds.beneath(at, name).filter(|_| !is_asked);
        let piece = format!("{home}.{name}");
        if let Some(n) = self.nodes.get(&piece).filter(|n| n.kind != NodeKind::Module) {
            let is_past = n.kind == NodeKind::Function && !rest.is_empty() && !binds.is_value();
            let end = End { piece, name: None, place: None, is_past, is_found: true };
            if !end.is_past {
                return end;
            }
            past = past.or(Some(end));
        } else if binds.writes(at, name, !rest.is_empty()) {
            return written(true);
        }
        if binds.holds(at, name) {
            let end = self.follow(&path, rest, false, asked, binds);
            if !end.is_past {
                return end;
            }
            past = past.or(Some(end));
        }
        match beneath.and_then(|target| given(target, asked)) {
            Some(end) if !end.is_past || past.is_none() => end,
            _ => past.unwrap_or_else(|| written(false)),
        }
    }

    /// The union of two or more resolved `variants` that a signature writes in place, by the id its variants give it
    /// (`sum::of`), which a line drawn to it (`add_edge`) says it is written in place by. A union of the same types is the same
    /// type however and wherever it is written (`mathematics.md`, "Coproducts"), so where the program gives those types one
    /// name (`Result = Fit | Failed`) it is that sum, and the line goes there. Where the program gives them no name, or two,
    /// which of them it is the code does not say: it is one node of its own, which is its variants and nothing else. It has
    /// no line of the code, stands in the module all its variants stand in, where there is one (`sum::stands`), and goes by
    /// their names as Atlas says each (`type_label`), in the order the code declares them, the program's own before those
    /// past the code. How a signature writes the union (`_written`) and where (`_at`) are no part of it.
    pub fn written_sum(&mut self, variants: &[String], _written: &str, _at: &Node) -> String {
        let id = sum::of(variants);
        if self.names_of_sums.contains_key(&id) || self.nodes.contains_key(&id) {
            return id;
        }
        let key: Vec<String> = sum::variants(&id).map(str::to_string).collect();
        let mut sums: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for e in self.edges.iter().filter(|e| e.kind == EdgeKind::Variant) {
            sums.entry(e.src.as_str()).or_default().insert(e.dst.as_str());
        }
        // a name a library gives them is the library's, not the program's
        let of_library = |n: &Node| n.library || self.nodes.get(&n.module).is_some_and(|m| m.library);
        let program = |s: &str| self.nodes.get(s).is_some_and(|n| n.kind == NodeKind::Class && !sum::is(&n.id) && !of_library(n));
        let names: Vec<&str> = sums.iter().filter(|(s, vs)| vs.iter().eq(key.iter()) && program(s)).map(|(s, _)| *s).collect();
        if let [name] = names[..] {
            self.names_of_sums.insert(id.clone(), name.to_string());
            return id;
        }
        for v in &key {
            self.ext_node(v);
        }
        let node = |v: &str| self.nodes.get(v);
        let module = sum::stands(key.iter().map(|v| node(v).map(|n| n.module.clone())));
        let mut declared: Vec<&String> = key.iter().collect();
        declared.sort_by_key(|v| (ext::is(v), node(v).map(|n| (n.module.as_str(), n.span.map_or(0, |s| s.0))), *v));
        let shared = Shared::among(key.iter().filter_map(|v| node(v)));
        let name = declared.iter().map(|v| type_label(v, node, &shared)).collect::<Vec<_>>().join(" | ");
        self.add_node(Node { id: id.clone(), kind: NodeKind::Class, name, module: module.unwrap_or_default(), ..Default::default() });
        for v in &key {
            self.add_edge(&id, v, EdgeKind::Variant, None);
        }
        id
    }

    /// An edge from a body, with the arms of the choices it sits in; the first call of a
    /// target is the one kept. A change is one edge per input it changes: changing `self` and
    /// changing `other`, both Graphs, are two. A line to a union written in place goes to the sum the program names for it
    /// (`written_sum`), and says that it is spelled in place.
    pub fn add_call(&mut self, src: &str, dst: &str, kind: EdgeKind, via: Option<String>, arms: Vec<(u32, u32)>) {
        self.add(src, dst, kind, via, arms, None);
    }

    /// An edge as `add_call` draws it; `named` is, of a name that is imported or read, its line and whether the module only hands it on.
    /// What a module both hands on and imports for itself it uses.
    fn add(&mut self, src: &str, dst: &str, kind: EdgeKind, via: Option<String>, arms: Vec<(u32, u32)>, named: Option<(u32, bool)>) {
        if src == dst {
            return;
        }
        let spelled = if sum::is(dst) { Spelled::InPlace } else { Spelled::ByName };
        let dst = self.names_of_sums.get(dst).map_or(dst, String::as_str).to_string();
        let input = via.clone().filter(|_| matches!(kind, EdgeKind::Mutates | EdgeKind::Imports | EdgeKind::Reads));
        let (line, hands_on) = named.unzip();
        let hands_on = hands_on.unwrap_or_default();
        if self.edge_set.insert((src.to_string(), dst.clone(), kind, input)) {
            self.edges.push(Edge { src: src.into(), dst, kind, via, weight: None, arms, uses: false, spelled, line, hands_on });
        } else if kind == EdgeKind::Imports {
            for e in self.edges.iter_mut().filter(|e| e.kind == kind && e.src == src && e.dst == dst && e.via == via) {
                e.hands_on &= hands_on;
            }
        } else if self.names_of_sums.values().any(|name| *name == dst) {
            // one type, of which the signature may write one place by its name and another in place
            for e in self.edges.iter_mut().filter(|e| e.src == src && e.dst == dst && e.kind == kind) {
                e.spelled = e.spelled.and(spelled);
            }
        }
    }

    /// A name a package exports, as a route into it: a function or a class, by its label, unless
    /// it is already a route of another kind.
    pub fn export(&mut self, id: &str, label: String) {
        if self.nodes.get(id).is_some_and(|n| matches!(n.kind, NodeKind::Function | NodeKind::Class)) {
            self.enter(id, crate::model::Entry::new(crate::model::EntryKind::Export, label));
        }
    }

    /// Make `entry` a route into the node `id`. The kind a node ends as does not depend on the order
    /// the marks come in: a door yields to every other kind and leaves the node exported, and any
    /// other kind stays where it is once it is set. Doors are marked before completion reads them;
    /// a door marked after is a fault of the reader.
    pub fn enter(&mut self, id: &str, entry: crate::model::Entry) {
        use crate::model::EntryKind;
        let door = entry.kind == EntryKind::Export;
        debug_assert!(!(self.doors_read && door), "a door marked after completion read the doors: {id}");
        let Some(n) = self.nodes.get_mut(id) else { return };
        match n.entry.as_ref().map(|e| e.kind) {
            None => n.entry = Some(entry),
            Some(EntryKind::Export) if !door => {
                n.exported = true;
                n.entry = Some(entry);
            }
            Some(EntryKind::Export) => {}
            Some(_) => n.exported |= door,
        }
    }

    /// A call the reader could not follow, by the name it is written with (its first two parts)
    /// and what the name it starts from is bound to.
    pub fn not_followed(&mut self, name: String, bucket: Bucket) {
        *self.unresolved.entry(name).or_insert(0) += 1;
        self.unresolved_by.count(bucket);
    }

    /// Count the body of `id` as linked, the program's or a library's.
    pub fn count_linked(&mut self, id: &str) {
        let library = self.nodes.get(id).is_some_and(|n| n.library);
        self.linked[usize::from(library)] += 1;
    }

    /// Record a boundary call on a node; the same call again counts up.
    /// A call as it was read, for the routes that reach none of the callers that make it whole.
    pub fn instead(&mut self, id: &str, t: Touch) {
        let t = self.owned(id, t);
        let Some(n) = self.nodes.get_mut(id) else { return };
        if !n.instead.iter().any(|x| x.kind == t.kind && x.what == t.what && x.op == t.op && x.line == t.line) {
            n.instead.push(Touch { n: 1, by: BTreeSet::new(), ..t });
        }
    }

    /// The classes the program's classes inherit from, and the methods each method overrides
    /// through them, in the order of its class's method resolution order, each with the method's
    /// parameters named as the base's at the same place.
    pub fn family(&self) -> Family {
        let mut bases: HashMap<String, Vec<String>> = HashMap::new();
        for e in self.edges.iter().filter(|e| e.kind == EdgeKind::Inherits) {
            bases.entry(e.src.clone()).or_default().push(e.dst.clone());
        }
        let mut overrides: HashMap<String, Vec<(String, Vec<(String, String)>)>> = HashMap::new();
        {
            let declared = |c: &str| -> Vec<&str> { bases.get(c).into_iter().flatten().map(String::as_str).collect() };
            let mut known = HashMap::new();
            for n in self.nodes.values().filter(|n| n.kind == NodeKind::Method) {
                let Some(cls) = n.cls.as_deref() else { continue };
                for b in crate::model::linearization(cls, &declared, &mut known).into_iter().skip(1) {
                    let base = format!("{b}.{}", n.name);
                    if let Some(m) = self.nodes.get(&base).filter(|m| m.kind == NodeKind::Method) {
                        let named = n.params.iter().zip(&m.params).map(|(own, theirs)| (own.name.clone(), theirs.name.clone())).collect();
                        overrides.entry(n.id.clone()).or_default().push((base, named));
                    }
                }
            }
        }
        Family { overrides, bases }
    }

    /// A request `id` makes whole that no route of its part serves.
    pub fn ask(&mut self, id: &str, request: crate::model::Request) {
        let Some(n) = self.nodes.get_mut(id) else { return };
        if !n.asks.contains(&request) {
            n.asks.push(request);
        }
    }

    /// The name the function `id` goes by in the names of its values (`model::owner`).
    pub fn owner(&self, id: &str) -> Option<String> {
        self.nodes.get(id).map(|f| crate::model::owner(f, |c| self.nodes.get(c)))
    }

    /// A function's own touch of a file the code names only by a name of the function's
    /// (`fs::write(&file, ..)`), named with the function's (`Settings.keep.file`), as a parameter's
    /// value is: two functions' `file`s are two places.
    fn owned(&self, id: &str, t: Touch) -> Touch {
        // a name, also as a reference to it (`&file`); an expression names more than a value
        let name = t.what.trim_start_matches('&');
        let plain =
            name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && name.chars().all(|c| c.is_alphanumeric() || c == '_');
        if t.kind != World::Disk || !t.artifact.is_empty() || !plain {
            return t;
        }
        match self.owner(id) {
            Some(owner) => Touch { what: format!("{owner}.{name}"), ..t },
            None => t,
        }
    }

    pub fn touch(&mut self, id: &str, t: Touch) {
        let t = self.owned(id, t);
        let Some(n) = self.nodes.get_mut(id) else { return };
        // only what is read can be a check
        let t = Touch { checks: t.checks && t.dir == Some(Dir::Read), ..t };
        match n
            .touches
            .iter_mut()
            .find(|x| x.kind == t.kind && x.what == t.what && x.op == t.op && x.artifact == t.artifact && x.dir == t.dir)
        {
            Some(x) => {
                x.n += 1;
                // the touch runs on the line of every call it stands for
                for l in std::iter::once(t.line).chain(t.also_at.iter().copied()) {
                    if l != x.line && !x.also_at.contains(&l) {
                        x.also_at.push(l);
                    }
                }
                // one call that uses what it reads makes the touch a use
                x.checks &= t.checks;
                // whole in its own function is whole in every route; else in the routes of each
                let here = x.by.is_empty() || t.by.is_empty();
                // a place is decided where any of the calls that touch it decides it
                x.fixed |= t.fixed;
                for f in t.fixed_by {
                    if !x.fixed_by.contains(&f) {
                        x.fixed_by.push(f);
                    }
                }
                if x.payload.is_empty() {
                    x.payload = t.payload;
                }
                if here {
                    x.by.clear();
                } else {
                    x.by.extend(t.by);
                    crate::model::absorb(&mut x.by);
                }
            }
            None => n.touches.push(Touch { n: 1, ..t }),
        }
    }

    /// The graph, once every file is parsed: the scratch is dropped, the names that did not
    /// resolve are counted.
    pub fn finish(self, root: String, project_root: Option<&std::path::Path>, language: Lang) -> Graph {
        let mut top: Vec<(String, u32)> = self.unresolved.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let mut nodes = self.nodes;
        for (id, info) in &self.classes {
            if let Some(n) = nodes.get_mut(id).filter(|n| n.kind == NodeKind::Class) {
                for (f, _) in &info.fields {
                    if !n.fields.contains(f) {
                        n.fields.push(f.clone());
                    }
                }
                n.holds = info.attr_types.clone();
            }
        }
        serve_data(&mut nodes);
        settle_fails(&mut nodes, &self.edges);
        crate::flow::wire(&mut nodes, &self.edges);
        fill_nested(&mut nodes);
        let mut edges = self.edges;
        compositions(&mut nodes, &mut edges, &self.containers, &self.runs_on_call, &self.gives_when_called);
        settle_reads(&nodes, &mut edges);
        settle_parameters(&mut nodes, &edges);
        mark_doors(&mut nodes, &edges);
        mark_options(&mut nodes);
        crate::prophecy::settle(&mut nodes, &edges);
        for e in edges.iter_mut().filter(|e| e.kind == EdgeKind::Calls) {
            e.uses = self.used.contains(&(e.src.clone(), e.dst.clone()));
        }
        top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut g = Graph {
            root,
            language: language.into(),
            project_root: project_root.map(crate::tree::path_str).unwrap_or_default(),
            nodes: nodes.into_values().collect(),
            edges,
            libraries: self.libraries,
            files: self.files,
            stats: Stats {
                unresolved_calls_total: self.unresolved.values().sum(),
                unresolved_calls_top: top,
                unresolved_calls: self.unresolved_by,
                linked_bodies: self.linked.iter().sum(),
                linked_library_bodies: self.linked[1],
                unread: self.unread,
                ..Default::default()
            },
            ..Default::default()
        };
        g.recount();
        g
    }

    /// The method `name` a value of class `cls` runs: the first along its method resolution order
    /// that defines it, the class's own before a base's (a trait's provided method, an inherited
    /// one).
    pub fn method_of(&self, cls: &str, name: &str) -> Option<String> {
        self.order(cls).into_iter().map(|c| format!("{c}.{name}")).find(|m| self.nodes.contains_key(m))
    }

    /// The method `name` a class after `cls` along `cls`'s own order defines first, the classes beyond what was read
    /// standing in it as the bases name them: what a `super().<name>(..)` written in `cls` names by itself, the call's
    /// edge in the call graph. What it runs on a receiver is that receiver's order's to say (`Site::runs`).
    pub fn defined_after(&self, cls: &str, name: &str) -> Option<String> {
        self.order_with_outside(cls).iter().skip(1).map(|c| format!("{c}.{name}")).find(|m| self.nodes.contains_key(m))
    }

    /// The initializer building a value of class `cls` runs (`model::initializer_along`): what a
    /// call of the class hands its arguments to.
    pub fn initializer_of(&self, cls: &str) -> Option<String> {
        crate::model::initializer_along(&self.order(cls), |id| self.nodes.get(id))
    }

    /// The method resolution order of `cls` with the classes beyond what was read standing in it as the bases name them.
    fn order_with_outside<'a>(&'a self, cls: &'a str) -> Vec<&'a str> {
        let bases =
            |c: &'a str| -> Vec<&'a str> { self.classes.get(c).into_iter().flat_map(|i| &i.resolved).map(String::as_str).collect() };
        crate::model::linearization(cls, &bases, &mut HashMap::new())
    }

    /// The method resolution order of `cls` along the classes the graph knows the bases of: the code's own, and a class
    /// beyond what was read whose bases lead back to one read (`python::passes::lineage`).
    fn order<'a>(&'a self, cls: &'a str) -> Vec<&'a str> {
        let bases = |c: &'a str| -> Vec<&'a str> {
            let known = |b: &&str| !ext::is(b) || self.classes.contains_key(*b);
            self.classes.get(c).into_iter().flat_map(|i| &i.resolved).map(String::as_str).filter(known).collect()
        };
        crate::model::linearization(cls, &bases, &mut HashMap::new())
    }

    /// Library code read as code: every node of a library module is the library's, and no route
    /// into the program. A name outside the code is no code of its own. A sum written in place is the library's where only
    /// the library's code writes it.
    pub fn mark_library(&mut self) {
        let of_library = |n: &Node| n.library || self.nodes.get(&n.module).map_or(false, |m| m.library);
        let program: HashSet<&str> = self
            .edges
            .iter()
            .filter(|e| sum::is(&e.dst) && self.nodes.get(&e.src).is_some_and(|n| !of_library(n)))
            .map(|e| e.dst.as_str())
            .collect();
        let library: HashSet<String> = self
            .nodes
            .values()
            .filter(|n| match sum::is(&n.id) {
                true => !program.contains(n.id.as_str()),
                false => n.kind != NodeKind::External && of_library(n),
            })
            .map(|n| n.id.clone())
            .collect();
        for id in &library {
            if let Some(n) = self.nodes.get_mut(id) {
                n.library = true;
                n.entry = None;
            }
        }
    }

    /// The `External` node of an id past the code (`ext`); an id of the code's has its own node.
    pub fn ext_node(&mut self, eid: &str) {
        let Some(full) = ext::path(eid) else { return };
        if self.nodes.contains_key(eid) {
            return;
        }
        // its name is the type's own, a shape kept in it, and its module what stands before that name:
        // `jaxtyping` / `Float[Tensor, batch dim]`; a shape that promises no axis is named as that (`shapes::name`)
        let own = type_name(eid);
        let module = full[..full.len() - own.len()].strip_suffix('.').unwrap_or("");
        let name = crate::shapes::name(eid).unwrap_or_else(|| own.into());
        let package = module.split(['.', ':']).next().unwrap_or("");
        self.add_node(Node {
            id: eid.into(),
            kind: NodeKind::External,
            name,
            module: module.into(),
            door: crate::effects::library_place(package),
            ..Default::default()
        });
    }
}

/// The parameters of no type of the code's that hold a value of the plan (`mathematics.md`, "One fine plan"): those a call
/// fills with a value, a step's result, a projection of one or a parameter of its caller's that holds one, in each
/// function the call may run (`flow::Runs`): a call into a family fills the parameters of every override it may run, and
/// a call through a class those of the method it names alone. A literal fills a parameter with none, and a function no
/// call of the program fills (an entry, a door) is handed none by what calls it from outside. A value a body hands or
/// reads by such a parameter's name (`Held::param`, `Use::param`) is the parameter: where it holds none, the body is
/// handed and reads nothing of it.
fn settle_parameters(nodes: &mut IndexMap<String, Node>, edges: &[Edge]) {
    let args = |n: &Node| -> Vec<String> { n.params.iter().filter(|p| !p.receiver).map(|p| p.name.clone()).collect() };
    let runs = crate::flow::Runs::new(nodes, edges);
    // the places a slot of a call fills among the callee's parameters after its receiver
    let places = |callee: &Node, slot: &Slot, written: &[Slot]| -> Vec<usize> {
        let ps: Vec<&crate::model::Param> = callee.params.iter().filter(|p| !p.receiver).collect();
        let at = |n: usize| ps.iter().position(|p| p.rest).filter(|r| *r <= n).or((n < ps.len()).then_some(n));
        let named = |k: &str| ps.iter().position(|p| p.name == k && !p.rest).or_else(|| ps.iter().rposition(|p| p.rest));
        let by: Vec<usize> = written
            .iter()
            .filter_map(|w| match w {
                Slot::At(n) => at(*n as usize),
                Slot::Name(k) => named(k),
                _ => None,
            })
            .collect();
        match slot {
            Slot::At(n) => at(*n as usize).into_iter().collect(),
            Slot::Name(k) => named(k).into_iter().collect(),
            Slot::Spread(n) => (*n as usize..ps.len()).filter(|i| !by.contains(i) || ps[*i].rest).collect(),
            Slot::Keywords => (0..ps.len()).filter(|i| !by.contains(i)).collect(),
            Slot::Receiver => vec![],
        }
    };
    // each call fills a parameter with a value, or with one of its caller's own parameters, which holds one where a call of
    // the caller fills it so: to the fixpoint
    let mut filled: HashSet<(String, usize)> = HashSet::new();
    loop {
        let before = filled.len();
        for n in nodes.values() {
            let mine = args(n);
            for s in &n.sites {
                for callee in runs.of(s).iter().filter_map(|c| nodes.get(c)) {
                    for h in &s.hands {
                        let theirs = h.param.then(|| mine.iter().position(|p| *p == h.name)).flatten();
                        if theirs.is_some_and(|i| !filled.contains(&(n.id.clone(), i))) {
                            continue;
                        }
                        for p in h.fills.iter().flat_map(|slot| places(callee, slot, &s.args)) {
                            filled.insert((callee.id.clone(), p));
                        }
                    }
                }
            }
        }
        if filled.len() == before {
            break;
        }
    }
    let holds = |id: &str, name: &str| -> bool {
        let Some(i) = nodes.get(id).map(&args).and_then(|ps| ps.iter().position(|p| p == name)) else { return true };
        filled.contains(&(id.to_string(), i))
    };
    let empty: HashMap<String, HashSet<String>> = nodes
        .values()
        .map(|n| {
            let names = n.sites.iter().flat_map(|s| &s.hands).filter(|h| h.param).map(|h| h.name.clone());
            let used = n.uses.iter().filter(|u| u.param).map(|u| u.name.clone());
            (n.id.clone(), names.chain(used).filter(|nm| !holds(&n.id, nm)).collect::<HashSet<String>>())
        })
        .filter(|(_, e)| !e.is_empty())
        .collect();
    for (id, names) in empty {
        let Some(n) = nodes.get_mut(&id) else { continue };
        // what a step makes of those parameters alone (a loop's element) holds no value either, and a library's operation
        // that makes nothing of nothing is no step
        n.sites.retain_mut(|s| {
            s.hands.retain(|h| !(h.param && names.contains(&h.name)));
            let made = s.gives.iter().any(|g| g.param);
            if s.hands.is_empty() {
                s.gives.retain(|g| !g.param);
            }
            !(made && s.gives.is_empty() && s.hands.is_empty() && s.to.is_empty())
        });
        n.uses.retain(|u| !(u.param && names.contains(&u.name)));
        for s in n.sets.iter_mut() {
            s.from.retain(|h| !(h.param && names.contains(&h.name)));
        }
    }
}

/// What a constructor binds to a field and a method then calls (`self.block = nn.Sequential(a, b)`, `self.block(x)`) is a
/// call of that value: it runs what was bound there (`docs/reference/mathematics.md`, "A container is composition written
/// as data"). A field bound to a container (`containers`: its instance runs the values it was built of, in order, each on
/// what the one before gave), or bound in two arms of a choice or more, is a composition: a node of its own
/// (`NodeKind::Composition`, `Node::bound`) whose steps are what it runs, in order. A member is a value the container's
/// constructor is handed for its members: one a step makes, each one `append`ed to a list handed whole, or each one a
/// loop over a literal goes through. A member runs what a call of its class runs (`runs`: `Dense` runs `Dense.forward`),
/// else it is a step named by its class (`Linear`). A member built in an arm of a choice, or appended in one, keeps it: in
/// the other arm nothing stands at its place, `f + 1`. A field bound in one arm only is no choice: otherwise it holds no
/// value and a call of it ends, so the arm is the binding's, not the run's. A field bound in two arms or more is a choice
/// between its bindings. The calls of the field, the language's call of an instance of its class (`Site::op` written as
/// the call, or the method `runs` names), are calls of the composition; a field bound once to a library's value that is
/// no container is a step named by its class.
fn compositions(
    nodes: &mut IndexMap<String, Node>,
    edges: &mut Vec<Edge>,
    containers: &HashMap<String, crate::model::Members>,
    runs: &HashMap<String, String>,
    gives: &HashMap<String, String>,
) {
    use crate::model::Set;
    let ctors: Vec<(String, String)> = nodes
        .values()
        .filter(|n| n.kind == NodeKind::Class)
        .filter_map(|c| Some((c.id.clone(), c.initializer(|id| nodes.get(id))?)))
        .collect();
    // per field of a class: what a call of it runs instead of what the code names
    let mut calls: HashMap<(String, String), (String, Option<String>)> = HashMap::new();
    let mut made: Vec<Node> = vec![];
    for (cls, ctor) in ctors {
        let Some(k) = nodes.get(&ctor) else { continue };
        let class_of = |j: usize| class_made(&k.sites[j], nodes);
        let mut fields: IndexMap<&str, Vec<&Set>> = IndexMap::new();
        for set in k.sets.iter().filter(|t| t.on.ty == cls && t.on.name.is_empty() && !t.field.is_empty() && !t.field.contains('.')) {
            fields.entry(set.field.as_str()).or_default().push(set);
        }
        for (field, sets) in fields {
            // each binding by the step that makes its value
            let bindings: Vec<(&Set, usize)> = sets.iter().filter_map(|t| Some((*t, t.from.iter().find_map(|v| maker(k, v))?))).collect();
            if bindings.is_empty() || bindings.len() < sets.len() {
                continue;
            }
            // the container every binding builds; none where they build different classes, or no container
            let classes: HashSet<String> = bindings.iter().map(|(_, j)| class_of(*j)).collect();
            let container = classes.iter().next().filter(|c| classes.len() == 1 && containers.contains_key(*c)).cloned();
            if container.is_none() && bindings.len() < 2 {
                // a library's value that is no container, bound once: its call is a step named by its class
                let c = class_of(bindings[0].1);
                if crate::model::ext::is(&c) {
                    calls.insert((cls.clone(), field.to_string()), (short(&c), None));
                }
                continue;
            }
            let id = format!("{cls}.{field}");
            if nodes.contains_key(&id) {
                continue;
            }
            let one = bindings.len() == 1;
            // each member with its arms and the binding it is of
            let mut steps: Vec<(usize, Vec<(u32, u32)>, usize)> = vec![];
            for (b, (set, j)) in bindings.iter().enumerate() {
                let s = &k.sites[*j];
                let mut found = vec![];
                match containers.get(&class_of(*j)) {
                    Some(m) => {
                        for h in s.hands.iter().filter(|h| h.fills.iter().any(|f| m.holds(f))) {
                            members(k, h, &[], 0, &mut found);
                        }
                    }
                    None => found.push((*j, vec![])),
                }
                for (i, extra) in found {
                    let mut arms: Vec<(u32, u32)> = vec![];
                    for a in k.sites[i].arms.iter().chain(&extra) {
                        if !arms.contains(a) {
                            arms.push(*a);
                        }
                    }
                    if one {
                        // the binding's own arms say when the field holds a value, not what a call of it runs
                        arms.retain(|a| !set.arms.contains(a));
                    } else {
                        for a in set.arms.iter().rev() {
                            if !arms.contains(a) {
                                arms.insert(0, *a);
                            }
                        }
                    }
                    steps.push((i, arms, b));
                }
            }
            if steps.is_empty() {
                continue;
            }
            let receiver = k.params.iter().find(|p| p.receiver).map(|p| p.name.clone()).unwrap_or_default();
            let written = if receiver.is_empty() { field.to_string() } else { format!("{receiver}.{field}") };
            // the choices between the bindings of a field bound in two arms or more: they decide which binding runs, not
            // which member of one
            let between: Vec<HashSet<u32>> =
                bindings.iter().map(|(set, _)| if one { HashSet::new() } else { set.arms.iter().map(|a| a.0).collect() }).collect();
            let at = Composing { k, ctor: &ctor, cls: &cls, field, receiver: &receiver, nodes, containers, runs, gives };
            let container = container.unwrap_or_default();
            compose(&at, (&id, field, &written, &container), &steps, &between, bindings[0].0.lines, 0, &mut made);
            calls.insert((cls.clone(), field.to_string()), (String::new(), Some(id)));
        }
    }
    for n in made {
        for s in n.sites.iter().filter(|s| !s.to.is_empty()) {
            edges.push(Edge {
                src: n.id.clone(),
                dst: s.to.clone(),
                kind: EdgeKind::Calls,
                via: None,
                weight: None,
                arms: s.arms.clone(),
                uses: true,
                spelled: Spelled::ByName,
                line: None,
                hands_on: false,
            });
        }
        nodes.insert(n.id.clone(), n);
    }
    // each call of such a field: the call of the value it holds
    let mut called = vec![];
    for (id, n) in nodes.iter_mut().filter(|(_, n)| n.kind != NodeKind::Composition) {
        for s in n.sites.iter_mut() {
            let Some((cls, field)) = s.hands.iter().find_map(|h| {
                let (_, f) = h.through.iter().find(|(slot, _)| *slot == Slot::Receiver)?;
                h.fills.contains(&Slot::Receiver).then(|| (h.ty.clone(), f.clone()))
            }) else {
                continue;
            };
            let Some((op, to)) = calls.get(&(cls.clone(), field.clone())) else { continue };
            // the call of the value itself: as the code writes it, or the method a call of an instance runs
            let of_value =
                (s.to.is_empty() && s.op.ends_with(&format!(".{field}"))) || (!s.to.is_empty() && runs.values().any(|r| *r == s.to));
            if !of_value {
                continue;
            }
            match to {
                Some(t) => {
                    s.to = t.clone();
                    s.op.clear();
                    called.push((id.clone(), t.clone(), s.arms.clone()));
                }
                None => s.op = op.clone(),
            }
        }
    }
    for (src, dst, arms) in called {
        edges.push(Edge {
            src,
            dst,
            kind: EdgeKind::Calls,
            via: None,
            weight: None,
            arms,
            uses: true,
            spelled: Spelled::ByName,
            line: None,
            hands_on: false,
        });
    }
}

/// What a composition is made in: the constructor that binds it, its class, the field it is bound to and the name the
/// constructor's instance has, with what the graph says of classes.
struct Composing<'a> {
    k: &'a Node,
    ctor: &'a str,
    cls: &'a str,
    field: &'a str,
    receiver: &'a str,
    nodes: &'a IndexMap<String, Node>,
    containers: &'a HashMap<String, crate::model::Members>,
    runs: &'a HashMap<String, String>,
    gives: &'a HashMap<String, String>,
}

/// The composition `steps` make, each a step of the constructor with its arms and the binding it is of, under its id,
/// name, written form and container (`who`), into `made`. A member that is itself a container the constructor builds in
/// place (`nn.Sequential(nn.Sequential(a, b), c)`) is a composition of its own, by the same rule: its id and its written
/// form are its container's with its place (`Nested.block[0]`, `self.block[0]`, as the container indexes it), and the
/// arms that decide whether it runs are its container's to say.
#[allow(clippy::too_many_arguments)]
fn compose(
    c: &Composing,
    who: (&str, &str, &str, &str),
    steps: &[(usize, Vec<(u32, u32)>, usize)],
    between: &[HashSet<u32>],
    span: Option<(u32, u32)>,
    depth: u32,
    made: &mut Vec<Node>,
) {
    use crate::model::{Bound, Param};
    let (id, own_name, written, container) = who;
    let (k, cls, field, containers, runs) = (c.k, c.cls, c.field, c.containers, c.runs);
    let class_of = |j: usize| class_made(&k.sites[j], c.nodes);
    let input = Held::new(String::new(), "input");
    let mut sites: Vec<(usize, Site)> = vec![];
    let mut names = vec![];
    let mut ends: HashMap<usize, Vec<Held>> = HashMap::new();
    // The places the members run at, per binding. A member under no choice of its own is a place alone. Members under one
    // choice, one after the other, are one place: within an arm they run one after the other, each taking what the one
    // before gave (`B(A(x))`), the first taking what reaches the place; the arms are alternatives, and what follows takes
    // what the last member of the arm that ran gave, one value whichever arm it was. A choice with an arm in which no
    // member runs (an `if` with no `else`, `f + 1`) hands on what reached it in that arm: its value is that value made
    // anew, under its name, as `h = f(h)` under a condition rebinds `h`. A member under a choice alone is the arms of
    // lengths one and none.
    // the arms each choice has: those the code writes, and an `if` written with one arm has the other, empty
    let mut written_arms: HashMap<u32, HashSet<u32>> = HashMap::new();
    for (ch, a, _) in &k.whens {
        written_arms.entry(*ch).or_default().insert(*a);
    }
    // the arms each choice has members in, per binding
    let mut arms_of: HashMap<(usize, u32), HashSet<u32>> = HashMap::new();
    for (_, arms, b) in steps {
        for (ch, a) in arms.iter().filter(|(ch, _)| !between[*b].contains(ch)) {
            arms_of.entry((*b, *ch)).or_default().insert(*a);
        }
    }
    // each member's place: (the place's first member, its choice, the member's arm of it, its position in the arm)
    let mut placed: Vec<(usize, Option<u32>, u32, u32)> = vec![];
    for (n, (_, arms, b)) in steps.iter().enumerate() {
        let own = arms.iter().find(|(ch, _)| !between[*b].contains(ch)).copied();
        let same = n > 0 && steps[n - 1].2 == *b && own.is_some() && placed[n - 1].1 == own.map(|o| o.0);
        let arm = own.map_or(0, |o| o.1);
        if same {
            let first = placed[n - 1].0;
            let within = placed[first..n].iter().filter(|p| p.2 == arm).count() as u32;
            placed.push((first, own.map(|o| o.0), arm, within));
        } else {
            placed.push((n, own.map(|o| o.0), arm, 0));
        }
    }
    let last_in_arm = |n: usize| !(n + 1..steps.len()).any(|m| placed[m].0 == placed[n].0 && placed[m].2 == placed[n].2);
    // whether a place lets what reaches it go past: its choice has an arm in which none of its members runs
    let passes = |n: usize| match placed[n].1 {
        Some(ch) => {
            let with = arms_of.get(&(steps[n].2, ch)).map_or(0, |a| a.len());
            with < written_arms.get(&ch).map_or(0, |a| a.len()).max(2)
        }
        None => false,
    };
    // what reaches the place being run, what reaches its arms' first members, and the place's number
    let mut cur: Vec<Held> = vec![input.clone()];
    let mut start: Vec<Held> = cur.clone();
    let mut next = 0u32;
    let mut at = 0u32;
    for (n, (i, arms, b)) in steps.iter().enumerate() {
        let s = &k.sites[*i];
        let class = class_of(*i);
        // a member a function of the program makes is named by that function
        let name = short(if !class.is_empty() {
            &class
        } else if s.op.is_empty() {
            &s.to
        } else {
            &s.op
        });
        // each binding runs from what the field is called with to what it returns: the bindings are alternatives
        if n == 0 || steps[n - 1].2 != *b {
            (cur, next) = (vec![input.clone()], 0);
        }
        let (first, _, _, within) = placed[n];
        if first == n {
            start = cur.clone();
            at = next;
            next += 1;
        }
        let optional = passes(n);
        // what the member takes: what reaches the place, or what the member before it in its arm gave
        let took: Vec<Held> = match within {
            0 => start.clone(),
            _ => {
                let before = (first..n).rev().find(|&m| placed[m].2 == placed[n].2).expect("the member before in its arm");
                vec![sites[before].1.gives[0].clone()]
            }
        };
        // what the member gives: what the method its call runs is annotated to return (`GraphBuilder::gives_when_called`);
        // untyped where the annotation names no class. The last member of each arm gives the place's one value: under the
        // name of what reached the place where an arm runs no member, else named by the place's last member, which is the
        // last of its arm and so names no other value.
        let place_last = (first..steps.len()).take_while(|&m| placed[m].0 == first).last().unwrap_or(n);
        let named = match (last_in_arm(n), optional) {
            (true, true) => start[0].name.clone(),
            (true, false) => format!("#{place_last}"),
            _ => format!("#{n}"),
        };
        let gave = Held::new(c.gives.get(&class).cloned().unwrap_or_default(), named);
        // a container built in place: what its members are, each with the arms its own place does not decide
        let inner: Vec<(usize, Vec<(u32, u32)>, usize)> = match containers.get(&class).filter(|_| depth < 4) {
            Some(m) => {
                let mut found = vec![];
                for h in s.hands.iter().filter(|h| h.fills.iter().any(|f| m.holds(f))) {
                    members(k, h, &[], 0, &mut found);
                }
                found
                    .into_iter()
                    .map(|(i, extra)| {
                        let mut own: Vec<(u32, u32)> = vec![];
                        for a in k.sites[i].arms.iter().chain(&extra).filter(|a| !arms.contains(a)) {
                            if !own.contains(a) {
                                own.push(*a);
                            }
                        }
                        (i, own, 0)
                    })
                    .collect()
            }
            None => vec![],
        };
        let (to, op) = if !inner.is_empty() {
            let nested = format!("{id}[{n}]");
            let who = (nested.as_str(), &*format!("{own_name}[{at}]"), &*format!("{written}[{at}]"), class.as_str());
            compose(c, who, &inner, &[HashSet::new()], Some((s.line, s.line)), depth + 1, made);
            (nested, String::new())
        } else {
            match runs.get(&class).filter(|_| !containers.contains_key(&class)) {
                Some(r) => (r.clone(), String::new()),
                None => (String::new(), name.clone()),
            }
        };
        // the member is a part of the value the field holds: it runs on the instance through that field, as a
        // layer bound to a field of its own runs on it through its own (`self.first(x)`)
        let mut on = Held::new(cls.to_string(), "");
        on.fills = vec![Slot::Receiver];
        on.through = vec![(Slot::Receiver, field.to_string())];
        let mut hands = vec![on];
        for t in &took {
            let mut h = t.clone();
            h.fills = vec![Slot::At(0)];
            hands.push(h);
        }
        let args = std::iter::once(Slot::Receiver).chain(took.iter().map(|_| Slot::At(0))).collect();
        sites.push((*b, Site { line: s.line, to, op, hands, args, gives: vec![gave.clone()], arms: arms.clone(), ..Default::default() }));
        names.push(crate::model::Member { name, at, within, arms: arms.clone(), optional });
        // once the place has run: its one value
        if !(n + 1..steps.len()).any(|m| placed[m].0 == first) {
            cur = vec![gave];
            ends.insert(*b, cur.clone());
        }
    }
    // what a binding returns is what may reach the place after its last, by every member that gives it; a value no
    // later member of the binding takes is what the composition gives back, which its own arrow carries, as a call
    // whose value a body returns does (`return self.norm(h)`)
    let mut back: Vec<String> = vec![];
    for j in 0..sites.len() {
        let (b, name) = (sites[j].0, sites[j].1.gives[0].name.clone());
        if !ends.get(&b).is_some_and(|e| e.iter().any(|v| v.name == name)) {
            continue;
        }
        back.push(sites[j].1.gives[0].ty.clone());
        sites[j].1.returned = true;
        let taken = sites[j + 1..].iter().any(|(c, s)| *c == b && s.hands.iter().any(|h| h.name == name));
        if !taken {
            sites[j].1.gives.clear();
        }
    }
    // what it gives back, where every member that may give it back gives a value of one known type; a composition whose
    // binding may give back what it was called with (each member optional) says nothing of it
    let given = back
        .first()
        .filter(|t| !t.is_empty() && back.iter().all(|u| u == *t) && ends.values().all(|e| e.iter().all(|v| v.name != input.name)));
    let returns = given.map(|t| crate::model::Returns { written: short(t), value: t.clone(), ..Default::default() });
    let sites: Vec<Site> = sites.into_iter().map(|(_, s)| s).collect();
    let choices: HashSet<u32> = sites.iter().flat_map(|s| s.arms.iter().map(|a| a.0)).collect();
    let lines: Vec<u32> = sites.iter().map(|s| s.line).collect();
    let loops: Vec<usize> =
        (0..k.loop_lines.len()).filter(|&l| lines.iter().any(|&x| k.loop_lines[l].0 <= x && x <= k.loop_lines[l].1)).collect();
    let (arm_lines, arm_choices): (Vec<_>, Vec<_>) =
        k.arm_lines.iter().zip(&k.arm_choices).filter(|(_, c)| choices.contains(c)).map(|(l, c)| (*l, *c)).unzip();
    made.push(Node {
        id: id.to_string(),
        kind: NodeKind::Composition,
        name: own_name.to_string(),
        returns,
        file: k.file.clone(),
        span,
        module: k.module.clone(),
        cls: Some(cls.to_string()),
        params: vec![
            Param { name: c.receiver.to_string(), receiver: true, ..Default::default() },
            Param { name: input.name.clone(), ..Default::default() },
        ],
        part: k.part.clone(),
        library: k.library,
        sites,
        arm_lines,
        arm_choices,
        whens: k.whens.iter().filter(|w| choices.contains(&w.0)).cloned().collect(),
        by: k.by.iter().filter(|b| choices.contains(&b.0)).cloned().collect(),
        tests: k.tests.iter().filter(|t| choices.contains(&t.choice)).cloned().collect(),
        loop_lines: loops.iter().map(|&l| k.loop_lines[l]).collect(),
        loop_heads: loops.iter().filter_map(|&l| k.loop_heads.get(l).cloned()).collect(),
        bound: Some(Bound {
            ctor: c.ctor.to_string(),
            field: field.to_string(),
            written: written.to_string(),
            container: container.to_string(),
            members: names,
        }),
        ..Default::default()
    });
}

/// The last part of a class's name: `Linear` of `ext:torch.nn.Linear`.
fn short(id: &str) -> String {
    crate::model::ext::name(id).rsplit('.').next().unwrap_or(id).to_string()
}

/// The class of the value a step makes: the class it calls, or the class of what a library's step gives.
fn class_made(s: &Site, nodes: &IndexMap<String, Node>) -> String {
    match nodes.get(&s.to) {
        Some(n) if n.kind == NodeKind::Class => s.to.clone(),
        _ if s.to.is_empty() => s.gives.first().map(|g| g.ty.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// The step of the body `k` that makes the value `v`, none that only changes one.
fn maker(k: &Node, v: &Held) -> Option<usize> {
    k.sites.iter().position(|s| !s.changes && !v.name.is_empty() && s.gives.iter().any(|g| g.name == v.name))
}

/// The members the value `v` of the constructor `k` stands for, each a step of `k` with the arms it was put there in, in
/// the order the body puts them: the step that makes it, each element of a display bound to its name (`layers = [a,
/// b]`), each value a loop goes through (`Site::each`), and each value a change hands it (`layers.append(c)`,
/// `layers.extend([d, e])`).
fn members(k: &Node, v: &Held, extra: &[(u32, u32)], depth: u32, out: &mut Vec<(usize, Vec<(u32, u32)>)>) {
    if depth > 4 || v.name.is_empty() {
        return;
    }
    let puts = |s: &Site| {
        (!s.changes && s.gives.iter().any(|g| g.name == v.name))
            || (s.changes && s.hands.iter().any(|h| h.name == v.name && h.fills.contains(&Slot::Receiver)))
    };
    for j in (0..k.sites.len()).filter(|&j| puts(&k.sites[j])) {
        let s = &k.sites[j];
        if s.changes {
            let arms: Vec<(u32, u32)> = extra.iter().chain(&s.arms).copied().collect();
            for h in s.hands.iter().filter(|h| h.fills.contains(&Slot::At(0))) {
                members(k, h, &arms, depth + 1, out);
            }
        } else if s.each {
            for h in &s.hands {
                if maker(k, h).is_some() {
                    members(k, h, extra, depth + 1, out);
                } else if let Some(i) = (0..j).rev().find(|&i| {
                    let t = &k.sites[i];
                    t.line == s.line && t.gives.iter().any(|g| g.name.is_empty() && g.ty == h.ty && h.name.is_empty())
                }) {
                    // a loop over what a step gives in its head (`for layer in stack(5, width)`): each member is a value
                    // that step gives
                    if !out.iter().any(|(x, _)| *x == i) {
                        out.push((i, extra.to_vec()));
                    }
                }
            }
        } else if !out.iter().any(|(i, _)| *i == j) {
            out.push((j, extra.to_vec()));
        }
    }
}

/// What a step written inside a call's argument gives fills that argument's parameter (`Held::fills`),
/// once the steps are wired and the call is handed what the step gives: `Trend::new(s).save(..)` hands
/// what `Trend.new` gives for the value `save` runs on, `f(g(y))` what `g` gives for `f`'s first. A
/// call that is no method of the program's runs on no value it is not handed: what is written before
/// the name of a function or a class is where it lies (`models.Store(..)`, `pd.read_csv(..)`).
fn fill_nested(nodes: &mut IndexMap<String, Node>) {
    let inside = |inner: (u32, u32), outer: (u32, u32)| inner != outer && inner != (0, 0) && outer.0 <= inner.0 && inner.1 <= outer.1;
    let methods: HashSet<String> = nodes.values().filter(|n| n.kind == NodeKind::Method).map(|n| n.id.clone()).collect();
    for n in nodes.values_mut() {
        let sites = &mut n.sites;
        // what a step in a function written in a call's arguments gives under a name the function binds is the function's:
        // the call is handed what the function gives back (`query_map(.., |row| { let amount = Money { .. }; Ok(..) })`)
        for o in 0..sites.len() {
            let span = sites[o].span;
            let theirs: Vec<Held> = sites
                .iter()
                .filter(|s| s.in_function && inside(s.span, span))
                .flat_map(|s| s.gives.iter().filter(|g| !g.name.is_empty() && !g.name.starts_with('#')).cloned())
                .collect();
            sites[o].hands.retain(|h| !theirs.contains(h));
        }
        for o in 0..sites.len() {
            for k in 0..sites[o].hands.len() {
                if !sites[o].hands[k].fills.is_empty() {
                    continue;
                }
                let (span, h) = (sites[o].span, &sites[o].hands[k]);
                let Some(at) = sites.iter().find(|s| inside(s.span, span) && s.gives.contains(h)).map(|s| s.span.0) else { continue };
                let slots: Vec<Slot> =
                    sites[o].written.iter().zip(&sites[o].args).filter(|((a, b), _)| *a <= at && at < *b).map(|(_, s)| s.clone()).collect();
                sites[o].hands[k].fills = slots;
            }
        }
        for s in sites.iter_mut().filter(|s| !methods.contains(&s.to) && !s.hands.iter().any(|h| h.fills.contains(&Slot::Receiver))) {
            if let Some(j) = s.args.iter().position(|a| *a == Slot::Receiver) {
                s.args.remove(j);
                s.written.remove(j);
            }
        }
    }
}

/// Mark the classes that are doors: one of their operations reaches a service, through what it
/// calls. An operation is a method called on a value of the class, not on the class: an
/// alternative constructor (`Config.from_yaml`) reads into a value and leaves it data.
fn mark_doors(nodes: &mut IndexMap<String, Node>, edges: &[Edge]) {
    let mut out: std::collections::HashMap<&str, Vec<&str>> = std::collections::HashMap::new();
    for e in edges.iter().filter(|e| matches!(e.kind, EdgeKind::Calls | EdgeKind::Instantiates)) {
        out.entry(e.src.as_str()).or_default().push(e.dst.as_str());
    }
    let operation = |n: &Node| n.kind == NodeKind::Method && !n.on_class;
    let reaches = |start: &str| -> Option<World> {
        let mut seen = HashSet::from([start.to_string()]);
        let mut stack = vec![start.to_string()];
        while let Some(id) = stack.pop() {
            let Some(n) = nodes.get(&id) else { continue };
            if let Some(t) = n.touches.iter().find(|t| t.kind.is_service()) {
                return Some(t.kind);
            }
            let next = match n.kind {
                NodeKind::Class => n.initializer(|m| nodes.get(m)).into_iter().collect::<Vec<String>>(),
                _ => out.get(id.as_str()).into_iter().flatten().map(|d| d.to_string()).collect(),
            };
            for d in next {
                if seen.insert(d.clone()) {
                    stack.push(d);
                }
            }
        }
        None
    };
    let doors: Vec<(String, World)> = nodes
        .values()
        .filter(|n| n.kind == NodeKind::Class)
        .filter_map(|c| {
            let prefix = format!("{}.", c.id);
            nodes
                .values()
                .filter(|m| m.cls.as_deref() == Some(c.id.as_str()) || m.id.starts_with(&prefix) && m.kind == NodeKind::Method)
                .filter(|m| operation(m))
                .find_map(|m| reaches(&m.id))
                .map(|k| (c.id.clone(), k))
        })
        .collect();
    for (id, kind) in doors {
        if let Some(n) = nodes.get_mut(&id) {
            n.door = Some(kind);
        }
    }
}

/// An entry run from the command line (a command, a script) is handed what the human types: the
/// options its own declaration names (a command's parameters), else those of the parses of the
/// command line its route runs, in the order it runs them.
fn mark_options(nodes: &mut IndexMap<String, Node>) {
    let run = |e: &Entry| matches!(e.kind, EntryKind::Cli | EntryKind::Script) && e.options.is_empty();
    let mut found = vec![];
    for n in nodes.values().filter(|n| n.entry.as_ref().map_or(false, run)) {
        let mut options = vec![];
        parsed(nodes, &n.id, &mut HashSet::new(), &mut options);
        if !options.is_empty() {
            found.push((n.id.clone(), options));
        }
    }
    for (id, options) in found {
        if let Some(e) = nodes.get_mut(&id).and_then(|n| n.entry.as_mut()) {
            e.options = options;
        }
    }
}

/// The options of the parses of the command line a function runs, in its own steps or through
/// the functions they run, in the order they run; a class runs its initializer.
fn parsed(nodes: &IndexMap<String, Node>, id: &str, seen: &mut HashSet<String>, out: &mut Vec<String>) {
    if !seen.insert(id.to_string()) {
        return;
    }
    let Some(n) = nodes.get(id) else { return };
    if n.kind == NodeKind::Class {
        if let Some(i) = n.initializer(|m| nodes.get(m)) {
            parsed(nodes, &i, seen, out);
        }
        return;
    }
    for s in &n.sites {
        match &s.command_line {
            Some(options) => {
                for o in options {
                    if !out.contains(o) {
                        out.push(o.clone());
                    }
                }
            }
            None if !s.to.is_empty() => parsed(nodes, &s.to, seen, out),
            None => {}
        }
    }
}

/// The name a handler catches an error by: its class's own name (`type_name`). A handler's names are read as the code
/// writes them (`except errors.Missing`), not resolved, so a handler that names a class catches every class of that
/// name, wherever it is defined.
fn caught_by(class: &str) -> &str {
    type_name(class)
}

/// The error each call hands on to its body's border where the language hands on every error a call
/// fails with (`Site::fails`), settled once every body is read, since it needs what the callee's body
/// does: what the callee's body ends with uncaught, as a `raise` propagates. A body ends with what it
/// raises, by the class of the error it builds, and with what its calls hand on, each where no handler
/// around it catches it. A handler catches the classes it names and those below them, and one that
/// names none catches whatever is raised. A function defined under others (`Node::guards`) ends with what they end
/// with too. A call that `?` hands on fails as its reader said (`Steps`).
fn settle_fails(nodes: &mut IndexMap<String, Node>, edges: &[Edge]) {
    let mut bases: HashMap<&str, Vec<&str>> = HashMap::new();
    for e in edges.iter().filter(|e| e.kind == EdgeKind::Inherits) {
        bases.entry(e.src.as_str()).or_default().push(e.dst.as_str());
    }
    // the classes an error is of, itself first, by the names a handler catches them by
    let kinds = |error: &str| -> Vec<String> {
        let (mut out, mut todo): (Vec<String>, _) = (vec![], vec![error]);
        while let Some(k) = todo.pop() {
            if !out.iter().any(|o| o == caught_by(k)) {
                out.push(caught_by(k).to_string());
                todo.extend(bases.get(k).into_iter().flatten());
            }
        }
        out
    };
    let caught = |handlers: &[Vec<String>], error: &str| {
        let of = kinds(error);
        handlers.iter().any(|h| h.is_empty() || h.iter().any(|n| of.iter().any(|k| k == caught_by(n))))
    };
    // the functions a call may run, one of which runs (`flow::Runs`)
    let runs = crate::flow::Runs::new(nodes, edges);
    // the errors a call hands on: each that what it runs can end with, uncaught around the call
    let handed = |s: &Site, ends: &HashMap<String, Vec<String>>| -> Vec<String> {
        if !s.handed_on || !s.fails.is_empty() {
            return s.fails.clone();
        }
        let errors: BTreeSet<String> =
            runs.of(s).iter().flat_map(|f| ends.get(f).into_iter().flatten()).filter(|e| !caught(&s.caught, e)).cloned().collect();
        errors.into_iter().collect()
    };
    // what each function's body ends with uncaught, grown to the fixpoint: a call that hands on what
    // its callee ends with makes the caller end with it too
    let mut ends: HashMap<String, Vec<String>> = HashMap::new();
    loop {
        let mut grew = false;
        for n in nodes.values() {
            let mut out: Vec<String> = ends.get(&n.id).cloned().unwrap_or_default();
            let before = out.len();
            // a function runs inside what it is defined under, and ends with what that ends with
            for e in n.guards.iter().flat_map(|g| ends.get(g).into_iter().flatten()) {
                if !out.contains(e) {
                    out.push(e.clone());
                }
            }
            for s in &n.sites {
                let raised = s.gives.iter().filter(|g| s.raises && !caught(&s.caught, &g.ty)).map(|g| g.ty.clone());
                for e in raised.chain(handed(s, &ends)) {
                    if !out.contains(&e) {
                        out.push(e);
                    }
                }
            }
            if out.len() > before {
                ends.insert(n.id.clone(), out);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    let fails: Vec<(String, usize, Vec<String>)> = nodes
        .values()
        .flat_map(|n| n.sites.iter().enumerate().map(|(i, s)| (n.id.clone(), i, handed(s, &ends))).collect::<Vec<_>>())
        .collect();
    for (id, i, e) in fails {
        if let Some(s) = nodes.get_mut(&id).and_then(|n| n.sites.get_mut(i)) {
            s.fails = e;
        }
    }
}

/// The names the code reads that are uses of their own (`mathematics.md`, "Uses"): of what the program writes, but for a value a module
/// keeps and its functions change, which is a place (`World::Global`). A name is read where a piece calls, builds or extends what it
/// names too, or takes it as a type, and that is the one use: the reading is no second beside it.
fn settle_reads(nodes: &IndexMap<String, Node>, edges: &mut Vec<Edge>) {
    let own = |id: &str| nodes.get(id).is_some_and(|n| !n.library && n.kind != NodeKind::External);
    let kept: HashSet<&str> =
        nodes.values().flat_map(|n| &n.touches).filter(|t| t.kind == World::Global).map(|t| t.artifact.as_str()).collect();
    let mut used: HashMap<&str, HashSet<&str>> = HashMap::new();
    for e in edges.iter().filter(|e| e.kind.is_dependence() && (e.kind != EdgeKind::Reads || e.via.is_some())) {
        used.entry(e.src.as_str()).or_default().insert(e.dst.as_str());
    }
    let counts = |e: &Edge| {
        let below = |id: &&str| id.strip_prefix(e.dst.as_str()).is_some_and(|rest| rest.starts_with('.'));
        let counts = match &e.via {
            Some(value) => !kept.contains(format!("{}.{value}", e.dst).as_str()),
            None => !used.get(e.src.as_str()).into_iter().flatten().any(|id| *id == e.dst || below(id)),
        };
        e.kind != EdgeKind::Reads || own(&e.src) && own(&e.dst) && counts
    };
    let mut counts = edges.iter().map(counts).collect::<Vec<bool>>().into_iter();
    edges.retain(|_| counts.next().unwrap_or_default());
}

/// What the names of a program stand for, as its language has it. A place is where a path of the program can stand: a module, and what
/// holds modules or names and is no piece of the graph, a folder that no file stands for or a module written in place in another.
pub trait Binds {
    /// The module the graph keeps what is written at the place `at` in: the module itself, or the one around it, which is empty where a
    /// folder has none. None where `at` is no place.
    fn home(&self, at: &str) -> Option<&str>;
    /// What an import at the place `at` gives others the name `name` for: the path of what it names, as the import writes it, a
    /// library's among them.
    fn taken(&self, at: &str, name: &str) -> Option<String>;
    /// What an import gives the code of the module `at` itself the name for.
    fn bound(&self, at: &str, name: &str) -> Option<String> {
        self.taken(at, name)
    }
    /// What the place would take the name for, had it none of its own: a glob of it brings one that its own stands before.
    fn beneath(&self, _at: &str, _name: &str) -> Option<String> {
        None
    }
    /// Whether the place writes `name` itself, as something that a path can go on below where it does (`goes_on`): a constant or an
    /// alias, of which the graph holds no piece.
    fn writes(&self, at: &str, name: &str, goes_on: bool) -> bool;
    /// Whether a module and a function are values with names of their own: what is read can be the one, and goes on below the other.
    fn is_value(&self) -> bool {
        true
    }
    /// Whether the language itself has something by the name that has names below it.
    fn is_builtin(&self, _name: &str) -> bool {
        false
    }
    /// Whether the place below `at` that has the name `name` goes by it there.
    fn holds(&self, at: &str, name: &str) -> bool {
        self.home(&format!("{at}.{name}")).is_some()
    }
}

/// Where a path ends (`GraphBuilder::follow`).
#[derive(Clone)]
struct End {
    /// The definition it names, or the module that writes what it names.
    piece: String,
    /// The name of that, where it is no piece.
    name: Option<String>,
    /// The place it names, where that is no piece.
    place: Option<String>,
    /// Whether the path cannot be meant so: it goes on below a function, or ends at a module, where neither is a value.
    is_past: bool,
    /// Whether something in the program is seen to write it, or give it.
    is_found: bool,
}

/// Where the path of an import starts: the place of the program whose address it is (`shop.core.*`), or that it takes a name of
/// (`shop.core.price`), with the names that follow, the last first. A library's path starts in none.
fn start(path: &str, binds: &dyn Binds) -> Option<(String, Vec<String>)> {
    let whole = path.strip_suffix(".*");
    if let Some(place) = whole.filter(|whole| binds.home(whole).is_some()) {
        return Some((place.to_string(), vec![]));
    }
    let path = whole.unwrap_or(path);
    let above = std::iter::successors(path.rsplit_once('.'), |(above, _)| above.rsplit_once('.')).map(|(above, _)| above);
    let place = above.chain([path]).find(|at| binds.home(at).is_some())?;
    let names = path[place.len()..].rsplit('.').filter(|name| !name.is_empty());
    Some((place.to_string(), names.map(str::to_string).collect()))
}

/// An import as a module writes it.
pub struct Import {
    /// What it names, by its dotted path; a star or a glob names the module (`shop.core.*`).
    pub path: String,
    /// The line it is written on.
    pub line: u32,
    /// The name others can take it by from the module, where they can: the one the module has it by at its top, `*` for all that
    /// a star or a glob brings.
    pub given: Option<String>,
}

impl Import {
    /// Whether it brings the name `name`: the one it gives, or, a star or a glob, one that the module it takes every name of `has`
    /// or is brought in its turn (`theirs`, the stars of a module).
    pub(crate) fn brings<'m>(&self, name: &str, has: &dyn Fn(&str) -> bool, theirs: &dyn Fn(&str) -> &'m [String]) -> bool {
        match self.path.strip_suffix(".*") {
            Some(from) => has(from) || brought(theirs(from), has, theirs).is_some(),
            None => self.given.as_deref() == Some(name),
        }
    }
}

/// The module a star or a glob brings a name from: the first of `stars`, the modules a module takes every name of, that `has` the
/// name, or else is brought it in its turn (`theirs`, the stars of a module).
pub(crate) fn brought<'m>(stars: &'m [String], has: &dyn Fn(&str) -> bool, theirs: &dyn Fn(&str) -> &'m [String]) -> Option<&'m str> {
    let mut todo: Vec<&'m str> = stars.iter().rev().map(String::as_str).collect();
    let mut met: HashSet<&str> = HashSet::new();
    while let Some(s) = todo.pop() {
        if has(s) {
            return Some(s);
        }
        if met.insert(s) {
            todo.extend(theirs(s).iter().rev().map(String::as_str));
        }
    }
    None
}

/// A foreign type worth a place: a package's type that holds data. Not one of the language's
/// own, and not one reached through a type parameter (`D::Error`, `T.Item`).
pub fn foreign_type(id: &str, own: &crate::knowledge::OwnTypes) -> bool {
    let Some(full) = ext::path(id) else { return false };
    let head = full.split('.').next().unwrap_or("");
    let name = full.rsplit('.').next().unwrap_or("");
    let parameter = head.len() == 1 && head.chars().all(|c| c.is_ascii_uppercase());
    full.contains('.') && !own.packages.contains(&head) && !own.names.contains(&name) && !parameter
}

/// A touch that only prepares a place is part of what is done there. A directory made, or a path
/// checked, for a file the same function reads or writes is that file's (`to.parent.mkdir()`
/// before `to.write_bytes()`); a connection or a session opened on a database the same function
/// reads or writes is part of those statements, and so is a table's shape given where the same
/// function reads or writes the table. A directory made for the file a connection opens is that
/// database's. A table some statement makes temporary is the connection's working memory, no
/// place: its touches go.
fn serve_data(nodes: &mut IndexMap<String, Node>) {
    use crate::effects::{SCHEMA, SCRATCH, SHAPED};
    for t in nodes.values_mut().flat_map(|n| n.touches.iter_mut().chain(n.instead.iter_mut())) {
        if let Some(table) = t.artifact.strip_prefix(SHAPED) {
            (t.artifact, t.op) = (table.to_string(), SCHEMA.to_string());
        }
    }
    let table = |t: &Touch| (t.kind.name().to_string(), t.artifact.strip_prefix(SCRATCH).unwrap_or(&t.artifact).to_string());
    let scratch: HashSet<(String, String)> =
        nodes.values().flat_map(|n| &n.touches).filter(|t| t.artifact.starts_with(SCRATCH)).map(table).collect();
    for n in nodes.values_mut() {
        n.touches.retain(|t| !(matches!(t.kind, World::Db(_)) && scratch.contains(&table(t))));
        let all = n.touches.clone();
        let call = |t: &Touch| (t.line, t.op.clone(), t.kind);
        let folded: Vec<_> = all.iter().filter(|t| prepares(t, &all)).map(call).collect();
        n.touches.retain(|t| !prepares(t, &all));
        // the same call as it was read prepares the same place
        n.instead.retain(|t| !folded.contains(&call(t)));
    }
}

/// Whether touch `t` only prepares a place that another of `all` reads or writes, in every route
/// `t` is in: the other is in every route, or in the same ones.
fn prepares(t: &Touch, all: &[Touch]) -> bool {
    let along = |d: &Touch| d.by.is_empty() || d.by == t.by;
    let data = |d: &&Touch| d.kind == t.kind && !d.shape() && along(d);
    match t.kind {
        World::Disk => {
            let within = |file: &str| file == t.artifact || (t.artifact.ends_with('/') && file.starts_with(&t.artifact));
            // a path built below the directory's own lies in it, however coarse the place its
            // unknown parts leave it: `D/{x}/kind/{id}.json` rests in `D/` and is in `D/{}/kind/`
            let below = |d: &Touch| {
                let terms = |w: &str| w.split('|').map(|x| format!("{}/", x.trim_end_matches('/'))).collect::<Vec<_>>();
                !t.what.is_empty() && terms(&t.what).iter().all(|w| d.what.split('|').any(|x| x.starts_with(w.as_str())))
            };
            // a database's file is made for as a file is
            let opens = |d: &&Touch| matches!(d.kind, World::Db(_)) && !d.file.is_empty() && along(d);
            t.shape()
                && !t.artifact.is_empty()
                && (all.iter().filter(data).filter(|d| !d.artifact.is_empty()).any(|d| within(&d.artifact) || below(d))
                    || all.iter().filter(opens).any(|d| within(&d.file)))
        }
        World::Db(_) | World::Global if t.shape() => {
            all.iter().filter(data).filter(|d| d.dir.is_some() && !d.artifact.is_empty()).any(|d| d.artifact == t.artifact)
        }
        World::Db(_) => t.dir.is_none() && all.iter().filter(data).any(|d| d.dir.is_some()),
        _ => false,
    }
}
