//! A grouping someone gives is a level of the outline: its groups are blocks, and what follows from them is the code's
//! (`docs/reference/mathematics.md`, "Grouping"). The laws are asked of small programs in the three languages, over groupings drawn at
//! random on them, and of programs drawn with their code in two places.
//!
//! That a grouping changes no finding holds by construction and has no test: `check: Graph -> [Finding]` is handed the graph, and
//! `Hierarchy::grouped` takes it by a shared reference and gives back a hierarchy.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use atlas_engine::look::Look;
use atlas_engine::outline::grouping::{Group, Grouping, Held};
use atlas_engine::outline::{Block, Blocks, Hierarchy, Outline};
use atlas_engine::parts::analyze_repo;
use atlas_engine::{analyze, EdgeKind, Graph, Node, NodeKind, Options};

use proptest::prelude::*;
use proptest::sample::Index;
use proptest::test_runner::{Config, TestRunner};
use serde_json::{json, Value};

mod common;

// ---------- the programs, and groupings drawn on them ----------

/// The files of a program, each by its path below the program's folder.
type Files = Vec<(String, String)>;

/// The program `pack` of `files`, read from a folder of its own.
fn written(files: &Files) -> Graph {
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("atlas-grouping-{}-{nth}", std::process::id())).join("pack");
    for (file, text) in files {
        let file = root.join(file);
        std::fs::create_dir_all(file.parent().expect("has a folder")).expect("makes the folder");
        std::fs::write(file, text).expect("writes the file");
    }
    let g = analyze(&root, &Options::default()).expect("reads the program");
    let _ = std::fs::remove_dir_all(root.parent().expect("has a parent"));
    g
}

/// What makes the files of the program `pack` one in `language`.
fn manifest(language: &str) -> Files {
    let files: &[(&str, &str)] = match language {
        "python" => &[("pyproject.toml", "[project]\nname = \"pack\"\nversion = \"0.1.0\"\n")],
        "rust" => &[("Cargo.toml", "[package]\nname = \"pack\"\nversion = \"0.1.0\"\nedition = \"2021\"\n")],
        _ => &[
            ("package.json", "{ \"name\": \"pack\", \"version\": \"0.1.0\", \"type\": \"module\" }\n"),
            ("tsconfig.json", "{ \"compilerOptions\": { \"module\": \"NodeNext\", \"strict\": true }, \"include\": [\"src\"] }\n"),
        ],
    };
    files.iter().map(|(file, text)| (file.to_string(), text.to_string())).collect()
}

/// A package whose own module holds a class and functions that use one another, beside a module that uses them and is used.
fn own_module(language: &str) -> Graph {
    let (own, beside) = match language {
        "python" => (
            "class Till:\n    def add(self, x: int) -> int:\n        return price(x)\n\n\ndef price(x: int) -> int:\n    return 2 * x\n\n\ndef total(x: int) -> int:\n    from pack.stock import count\n\n    return Till().add(x) + price(x) + count(x)\n",
            "from pack import Till, price\n\n\ndef count(x: int) -> int:\n    return price(x)\n\n\ndef sold(x: int) -> int:\n    return Till().add(x)\n",
        ),
        "rust" => (
            "pub mod stock;\n\npub struct Till;\n\nimpl Till {\n    pub fn add(&self, x: i32) -> i32 {\n        price(x)\n    }\n}\n\npub fn price(x: i32) -> i32 {\n    2 * x\n}\n\npub fn total(x: i32) -> i32 {\n    Till.add(x) + price(x) + stock::count(x)\n}\n",
            "use crate::{price, Till};\n\npub fn count(x: i32) -> i32 {\n    price(x)\n}\n\npub fn sold(till: &Till, x: i32) -> i32 {\n    till.add(x)\n}\n",
        ),
        _ => (
            "import { count } from \"./stock.js\";\n\nexport class Till {\n  add(x: number): number {\n    return price(x);\n  }\n}\n\nexport function price(x: number): number {\n  return 2 * x;\n}\n\nexport function total(x: number): number {\n  return new Till().add(x) + price(x) + count(x);\n}\n",
            "import { price, Till } from \"./index.js\";\n\nexport function count(x: number): number {\n  return price(x);\n}\n\nexport function sold(x: number): number {\n  return new Till().add(x);\n}\n",
        ),
    };
    let (at, to) = match language {
        "python" => ("pack/__init__.py", "pack/stock.py"),
        "rust" => ("src/lib.rs", "src/stock.rs"),
        _ => ("src/index.ts", "src/stock.ts"),
    };
    let files = [(at, own), (to, beside)].map(|(file, text)| (file.to_string(), text.to_string()));
    written(&manifest(language).into_iter().chain(files).collect())
}

/// Programs of several packages, of modules side by side, of several parts and of a package with code in its own module, in each
/// language.
fn graphs() -> &'static [(String, Graph)] {
    static READ: OnceLock<Vec<(String, Graph)>> = OnceLock::new();
    READ.get_or_init(|| {
        let pairs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs");
        let dirs = common::programs(&["outline", "parts", "layers", "folders"].map(|d| pairs.join(d)));
        let read = |dir: PathBuf| {
            let g = analyze_repo(&[dir.clone()], &Options::default()).unwrap_or_else(|e| panic!("reads {}: {e}", dir.display()));
            (dir.strip_prefix(&pairs).unwrap_or(&dir).to_string_lossy().into_owned(), g)
        };
        let mut read: Vec<_> = std::thread::scope(|s| {
            let threads: Vec<_> = dirs.into_iter().map(|dir| s.spawn(move || read(dir))).collect();
            threads.into_iter().map(|t| t.join().expect("reads")).collect()
        });
        read.extend(["python", "rust", "typescript"].map(|language| (format!("a package of its own, {language}"), own_module(language))));
        let parts = read.iter().filter(|(_, g)| g.parts.len() > 1).count();
        assert!(read.len() > 20 && parts > 2, "{} programs, {parts} of several parts", read.len());
        read
    })
}

/// Where the code of a program stands, worked out apart from the engine: what a group can name, each with the pieces of the graph in
/// it, and what stands in what by which holds which.
struct Code<'g> {
    g: &'g Graph,
    sets: BTreeMap<String, BTreeSet<&'g str>>,
}

/// A module's own code, where the module holds no others: it stands beside the classes and holds no blocks.
fn beside_classes(g: &Graph, id: &str) -> bool {
    let holds_modules = |own: &str| g.nodes.iter().any(|n| n.kind == NodeKind::Module && n.id.starts_with(&format!("{own}.")));
    id.strip_suffix('$').is_some_and(|own| !holds_modules(own))
}

impl<'g> Code<'g> {
    fn of(g: &'g Graph) -> Code<'g> {
        let module = |n: &'g Node| if n.kind == NodeKind::Module { n.id.as_str() } else { n.module.as_str() };
        let own: Vec<&Node> = g.nodes.iter().filter(|n| !n.library && n.kind != NodeKind::External && !module(n).is_empty()).collect();
        let first = g.parts.first().map_or(g.root.as_str(), |p| p.id.as_str());
        let part_of = |n: &Node| {
            let own = g.node(module(g.node(&n.id).unwrap())).map_or("", |m| m.part.as_str());
            if own.is_empty() {
                first.to_string()
            } else {
                own.to_string()
            }
        };
        let mut sets: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        for n in &own {
            let at = module(n);
            // the outermost class or function around it, in its own module
            let around = own.iter().find(|c| {
                let below = |sep: &str| n.id.starts_with(&format!("{}{sep}", c.id));
                c.kind != NodeKind::Module && c.cls.is_none() && c.module == at && (c.id == n.id || below(".") || below("::"))
            });
            let around = around.filter(|c| c.id.strip_prefix(at).is_some_and(|name| name.starts_with('.')));
            let around = around.filter(|c| matches!(c.kind, NodeKind::Class | NodeKind::Function));
            let mut ids: Vec<String> = at.match_indices('.').map(|(i, _)| at[..i].to_string()).chain([at.to_string()]).collect();
            ids.push(format!("part:{}", part_of(n)));
            ids.extend(around.map(|c| c.id.clone()));
            if !beside_classes(g, &format!("{at}$")) || around.is_none_or(|c| c.kind != NodeKind::Class) {
                ids.push(format!("{at}$"));
            }
            for id in ids {
                sets.entry(id).or_default().insert(&n.id);
            }
        }
        Code { g, sets }
    }

    /// The order of the blocks that hold one piece, the innermost first.
    fn rank(&self, id: &str) -> (usize, bool, Reverse<usize>) {
        (self.sets[id].len(), id.starts_with("part:"), Reverse(id.len()))
    }

    /// What holds all of `ids` and is none of them, the innermost first.
    fn above(&self, ids: &[&str]) -> Vec<&str> {
        let holds = |up: &str| ids.iter().all(|id| self.sets[up].is_superset(&self.sets[*id]) && self.rank(up) > self.rank(id));
        let mut out: Vec<&str> = self.sets.keys().map(String::as_str).filter(|up| holds(up)).collect();
        out.sort_by_key(|id| self.rank(id));
        out
    }
}

/// The groups of a grouping by their ids, `group:` and the name, each with what it holds.
fn groups(of: &[Group]) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for group in of {
        let holds = group.holds.iter().map(|h| match h {
            Held::Code(id) => id.clone(),
            Held::Group(inner) => format!("group:{}", inner.name),
        });
        out.insert(format!("group:{}", group.name), holds.collect());
        let inner = group.holds.iter().filter_map(|h| if let Held::Group(inner) = h { Some(inner.clone()) } else { None });
        out.extend(groups(&inner.collect::<Vec<_>>()));
    }
    out
}

/// A program with a grouping, and what each thing stands in with it, worked out apart from the engine: each thing in the group that
/// names it, a group in the smallest block of the code that holds blocks and all of the group, and the rest as the code has it.
struct Grouped<'g> {
    code: Code<'g>,
    groups: BTreeMap<String, Vec<String>>,
}

impl<'g> Grouped<'g> {
    fn of(g: &'g Graph, grouping: &Grouping) -> Grouped<'g> {
        Grouped { code: Code::of(g), groups: groups(&grouping.groups) }
    }

    /// The code a group names, itself and through the groups in it.
    fn names(&self, id: &str) -> Vec<&str> {
        self.groups[id].iter().flat_map(|h| if self.groups.contains_key(h) { self.names(h) } else { vec![h.as_str()] }).collect()
    }

    fn holder(&self, id: &str) -> Option<&str> {
        self.groups.iter().find(|(_, holds)| holds.iter().any(|h| h == id)).map(|(group, _)| group.as_str())
    }

    /// `ids`, what holds one thing as the code has it, as the grouping has it.
    fn way<'a>(&'a self, ids: Vec<&'a str>) -> Vec<&'a str> {
        let Some(i) = ids.iter().position(|id| self.holder(id).is_some()) else { return ids };
        let mut out = ids[..=i].to_vec();
        while let Some(group) = self.holder(out[out.len() - 1]) {
            out.push(group);
        }
        let mut above = self.code.above(&self.names(out[out.len() - 1]));
        above.retain(|id| !beside_classes(self.code.g, id));
        out.extend(self.way(above));
        out
    }

    /// The block `id` and what it stands in, the innermost first.
    fn up<'a>(&'a self, id: &'a str) -> Vec<&'a str> {
        if self.groups.contains_key(id) {
            return self.up(self.names(id)[0]).into_iter().skip_while(|up| *up != id).collect();
        }
        self.way([id].into_iter().chain(self.code.above(&[id])).collect())
    }

    /// What the piece `id` of the graph stands in, the innermost first.
    fn stands(&self, id: &str) -> Vec<&str> {
        let mut holds: Vec<&str> = self.code.sets.iter().filter(|(_, set)| set.contains(id)).map(|(up, _)| up.as_str()).collect();
        holds.sort_by_key(|up| self.code.rank(up));
        self.way(holds)
    }

    /// The block of `blocks` the piece `id` stands in: the one that names the innermost of what it stands in.
    fn home<'b>(&self, blocks: &'b Blocks, id: &str) -> Option<&'b str> {
        let all: Vec<&Block> = blocks.blocks().iter().chain(blocks.rest()).collect();
        self.stands(id).iter().find_map(|up| all.iter().find(|b| b.holds.iter().any(|h| h == up))).map(|b| b.name.as_str())
    }
}

/// What a group can name of a program: what an outline shows somewhere, and the functions.
fn nameable(g: &Graph) -> Vec<String> {
    let several = g.parts.len() > 1;
    let shown: HashSet<String> = Hierarchy::of(g).levels().iter().flat_map(|l| l.blocks().iter().flat_map(|b| b.holds.clone())).collect();
    let named = |id: &String| match id.strip_suffix('$') {
        Some(_) => shown.contains(id) || beside_classes(g, id),
        None => !id.starts_with("part:") || several,
    };
    Code::of(g).sets.into_keys().filter(named).collect()
}

/// A grouping as it is drawn: which program, what each group of four names, and which stands in which.
#[derive(Clone, Debug)]
struct Drawn {
    program: Index,
    names: Vec<(Index, usize)>,
    within: Vec<Option<Index>>,
}

/// The names of the groups: one that a package of some programs has, and one an outline has a use for.
const NAMES: [&str; 4] = ["Runs", "Scoring", "parcels", "the rest"];

impl Drawn {
    fn graph(&self) -> &'static (String, Graph) {
        self.program.get(graphs())
    }

    /// The grouping, nested as it is drawn; none where it names nothing.
    fn grouping(&self) -> Option<Grouping> {
        let ids = nameable(&self.graph().1);
        let mut holds: Vec<BTreeSet<String>> = vec![BTreeSet::new(); NAMES.len()];
        let mut taken = HashSet::new();
        for (id, group) in &self.names {
            let id = id.get(&ids);
            if taken.insert(id) {
                holds[*group].insert(id.clone());
            }
        }
        let mut made: Vec<Group> = holds
            .into_iter()
            .zip(NAMES)
            .map(|(holds, name)| Group { name: name.into(), holds: holds.into_iter().map(Held::Code).collect() })
            .collect();
        // a group stands in one drawn before it, so none in itself
        for i in (1..made.len()).rev() {
            let Some(at) = self.within[i].map(|at| at.index(i)) else { continue };
            let inner = made.remove(i);
            if !inner.holds.is_empty() {
                made[at].holds.push(Held::Group(inner));
            }
        }
        made.retain(|group| !group.holds.is_empty());
        (!made.is_empty()).then_some(Grouping { groups: made })
    }
}

fn drawn() -> impl Strategy<Value = Drawn> {
    let names = prop::collection::vec((any::<Index>(), 0..NAMES.len()), 1..9);
    let within = prop::collection::vec(prop::option::of(any::<Index>()), NAMES.len());
    (any::<Index>(), names, within).prop_map(|(program, names, within)| Drawn { program, names, within })
}

/// Asks `law` of `cases` programs with a grouping drawn on each.
fn on_drawn_groupings(cases: u32, law: impl Fn(&Graph, &Grouping) -> Result<(), String>) {
    let mut runner = TestRunner::new(Config { cases, failure_persistence: None, ..Config::default() });
    let asked = runner.run(&drawn(), |drawn| {
        let (name, g) = drawn.graph();
        let Some(grouping) = drawn.grouping() else { return Ok(()) };
        law(g, &grouping).map_err(|why| TestCaseError::fail(format!("{name}, {grouping:?}: {why}")))
    });
    asked.unwrap_or_else(|why| panic!("{why}"));
}

fn grouped<'g>(g: &'g Graph, grouping: &Grouping) -> Hierarchy<'g> {
    Hierarchy::grouped(g, grouping).unwrap_or_else(|why| panic!("{grouping:?} is a grouping: {why}"))
}

/// The folders and the files a program lies in, below the folder of the whole.
fn folders(g: &Graph) -> BTreeSet<&Path> {
    let files = g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library && !n.file.is_empty()).map(|n| Path::new(&n.file));
    let below = |p: &&Path| p.starts_with(&g.project_root);
    files.flat_map(|f| f.ancestors().take_while(below).collect::<Vec<_>>()).collect()
}

/// Every set of blocks a grouped program has: the outermost, the inside of each block of each level, and what each folder and file
/// of it holds, with the rest of the program around them.
fn asked(h: &Hierarchy, g: &Graph) -> Vec<Blocks> {
    let levels = h.levels();
    let ids: BTreeSet<String> = levels.iter().flat_map(|l| l.blocks().iter().flat_map(|b| b.holds.clone())).collect();
    let mut out = vec![h.top()];
    out.extend(ids.iter().filter_map(|id| h.inside(id).ok()));
    out.extend(folders(g).into_iter().map(|place| h.folder(&|file| Path::new(file).starts_with(place))));
    out
}

fn data(o: &Outline) -> Value {
    serde_json::to_value(o).expect("an outline is data")
}

/// `data` without the members `names`, wherever they stand.
fn without(mut data: Value, names: &[&str]) -> Value {
    match &mut data {
        Value::Object(members) => {
            members.retain(|k, _| !names.contains(&k.as_str()));
            members.values_mut().for_each(|v| *v = without(v.take(), names));
        }
        Value::Array(items) => items.iter_mut().for_each(|v| *v = without(v.take(), names)),
        _ => {}
    }
    data
}

/// The first place two pieces of data differ at.
fn apart(a: &Value, b: &Value, at: &str) -> Option<String> {
    match (a, b) {
        _ if a == b => None,
        (Value::Object(x), Value::Object(y)) if x.keys().eq(y.keys()) => x.iter().find_map(|(k, v)| apart(v, &y[k], &format!("{at}/{k}"))),
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => (0..x.len()).find_map(|i| apart(&x[i], &y[i], &format!("{at}/{i}"))),
        _ => Some(format!("{at}: {a} and {b}")),
    }
}

fn same(a: Value, b: Value) -> Result<(), String> {
    apart(&a, &b, "").map_or(Ok(()), Err)
}

// ---------- the laws ----------

/// The groups and what they hold, in whatever order they are written, are one grouping.
#[test]
fn one_grouping_has_one_outline_however_it_is_written() {
    fn turned(groups: &[Group]) -> Vec<Group> {
        let held = |h: &Held| match h {
            Held::Group(inner) => Held::Group(turned(std::slice::from_ref(inner)).remove(0)),
            code => code.clone(),
        };
        groups.iter().rev().map(|g| Group { name: g.name.clone(), holds: g.holds.iter().rev().map(held).collect() }).collect()
    }
    on_drawn_groupings(300, |g, grouping| {
        let (one, other) = (grouped(g, grouping), grouped(g, &Grouping { groups: turned(&grouping.groups) }));
        let (one, other) = (asked(&one, g), asked(&other, g));
        if one.len() != other.len() {
            return Err(format!("{} places, and {}", one.len(), other.len()));
        }
        one.iter().zip(&other).try_for_each(|(a, b)| same(data(&Outline::of(g, a)), data(&Outline::of(g, b))))
    });
}

/// Nothing is lost, at any level: each piece of the program that a use starts or ends in stands in one of the blocks or in the rest,
/// so each use lies on one line, inside one block or in the rest. An outline is the quotient by those blocks, its lines and the
/// functions another block runs, as an image worked out apart from it; and each function is counted in the block it stands in.
#[test]
fn nothing_is_lost_in_a_grouping() {
    on_drawn_groupings(300, |g, grouping| {
        let h = grouped(g, grouping);
        let apart = Grouped::of(g, grouping);
        for blocks in asked(&h, g) {
            let home: HashMap<&str, Option<&str>> = g.nodes.iter().map(|n| (n.id.as_str(), apart.home(&blocks, &n.id))).collect();
            let o = Outline::of(g, &blocks);
            let mut lines: BTreeMap<(String, String), usize> = BTreeMap::new();
            let mut runs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for u in g.dependences(blocks.tests()) {
                let (Some(from), Some(to)) = (home[u.src], home[u.dst]) else {
                    return Err(format!("inside `{}`: {u:?} has an end in none of {:?}", blocks.of(), blocks));
                };
                if from != to {
                    *lines.entry((from.into(), to.into())).or_default() += 1;
                }
                let run = match u.kind {
                    EdgeKind::Calls => Some(u.dst.to_string()),
                    EdgeKind::Instantiates => common::initializer(g, u.dst),
                    _ => None,
                };
                let function = |id: &String| g.node(id).is_some_and(|n| matches!(n.kind, NodeKind::Function | NodeKind::Method));
                if let Some(run) = run.filter(function) {
                    if let Some(to) = home[run.as_str()].filter(|to| *to != from) {
                        runs.entry(to.into()).or_default().insert(run);
                    }
                }
            }
            let said: BTreeMap<(String, String), usize> = o.lines.iter().map(|l| ((l.from.clone(), l.to.clone()), l.uses)).collect();
            let run: BTreeMap<String, BTreeSet<String>> =
                o.blocks.iter().filter(|b| b.open.used > 0).map(|b| (b.name.clone(), b.open.functions.iter().cloned().collect())).collect();
            if (&said, &run) != (&lines, &runs) {
                return Err(format!("inside `{}`: it says {said:?} and {run:?}, the uses {lines:?} and {runs:?}", blocks.of()));
            }
            let code = g.own_code(blocks.tests());
            for b in &o.blocks {
                let functions = code.values().filter(|n| matches!(n.kind, NodeKind::Function | NodeKind::Method));
                let of = functions.filter(|n| home[n.id.as_str()] == Some(&b.name)).count();
                if of != b.open.of {
                    return Err(format!("inside `{}`: `{}` holds {of} functions, and says {}", blocks.of(), b.name, b.open.of));
                }
            }
        }
        Ok(())
    });
}

/// A group for each block of a level, by the name the block has there, gives the outline of the code: a grouping that says what the
/// code says adds nothing to it.
#[test]
fn a_grouping_that_repeats_a_level_is_that_level() {
    let mut met = 0;
    for (name, g) in graphs() {
        for level in Hierarchy::of(g).levels().into_iter().filter(|l| l.blocks().len() > 1) {
            let id = |b: &Block| if level.of().is_empty() { format!("part:{}", b.name) } else { b.holds[0].clone() };
            let group = |b: &Block| Group { name: b.name.clone(), holds: vec![Held::Code(id(b))] };
            let h = grouped(g, &Grouping { groups: level.blocks().iter().map(group).collect() });
            let again = h.levels().into_iter().find(|l| l.of() == level.of() && l.blocks().len() == level.blocks().len());
            let again = again.unwrap_or_else(|| panic!("{name}: the level of `{}` stands", level.of()));
            // a group has no purpose, holds the block and not what is in it, and is a name the way on can take
            let told = |blocks: &Blocks| without(data(&Outline::of(g, blocks)), &["group", "holds", "doc", "next"]);
            same(told(&level), told(&again)).unwrap_or_else(|why| panic!("{name}, the level of `{}`: {why}", level.of()));
            met += 1;
        }
    }
    assert!(met > 40, "the programs have levels: {met}");
}

/// Groups of groups, closed, are what one grouping by the outer groups gives: a quotient of a quotient is the quotient by the
/// composite. Only what an outer group is said to hold differs, which is what someone wrote.
#[test]
fn grouping_twice_is_grouping_by_the_composite() {
    let nested = std::sync::atomic::AtomicUsize::new(0);
    on_drawn_groupings(300, |g, grouping| {
        fn code(of: &Group) -> Vec<Held> {
            let held = |h: &Held| if let Held::Group(inner) = h { code(inner) } else { vec![h.clone()] };
            of.holds.iter().flat_map(held).collect()
        }
        let outer = Grouping { groups: grouping.groups.iter().map(|g| Group { name: g.name.clone(), holds: code(g) }).collect() };
        nested.fetch_add(usize::from(outer != *grouping), std::sync::atomic::Ordering::Relaxed);
        let (twice, once) = (grouped(g, grouping), grouped(g, &outer));
        let own = |h: &Hierarchy| -> BTreeSet<String> {
            let ids = h.levels().iter().flat_map(|l| l.blocks().iter().flat_map(|b| b.holds.clone())).collect::<Vec<_>>();
            ids.into_iter().filter(|id| !id.starts_with("group:")).collect()
        };
        // where a group is opened, the groups in it are seen
        let apart = Grouped::of(g, grouping);
        let in_group = |id: &str| apart.up(id).iter().any(|up| up.starts_with("group:"));
        let mut places = vec![(twice.top(), once.top())];
        places.extend(
            own(&once)
                .iter()
                .filter(|id| !apart.code.sets.contains_key(*id) || !in_group(id))
                .filter_map(|id| Some((twice.inside(id).ok()?, once.inside(id).ok()?))),
        );
        for (a, b) in places {
            let told = |blocks: &Blocks| -> Value {
                let mut o = Outline::of(g, blocks);
                o.blocks.iter_mut().filter(|b| b.group).for_each(|b| b.holds.clear());
                without(data(&o), &["next"])
            };
            // a place that is one group is passed through to what that holds, which is where the two differ
            if a.asked().is_empty() && b.asked().is_empty() {
                same(told(&a), told(&b)).map_err(|why| format!("inside `{}`: {why}", a.of()))?;
            }
        }
        Ok(())
    });
    assert!(nested.into_inner() > 20, "groups are drawn in groups");
}

/// Outside a block that holds all of a group's code nothing changes by the group, not a line, a name or a number: outside an opened
/// block stands the picture it had closed. The way on alone may lead into the block, which holds blocks where it held none.
#[test]
fn outside_the_block_a_group_stands_in_nothing_changes() {
    let met = std::sync::atomic::AtomicUsize::new(0);
    let draw = (any::<Index>(), any::<Index>(), prop::collection::vec(any::<Index>(), 1..5));
    let mut runner = TestRunner::new(Config { cases: 300, failure_persistence: None, ..Config::default() });
    let asked = runner.run(&draw, |(program, around, names)| {
        let (name, g) = program.get(graphs());
        let ids = nameable(g);
        let code = Code::of(g);
        let inside = |id: &str, up: &str| code.sets.contains_key(id) && code.above(&[id]).contains(&up);
        // a block of a level with others in it, and some of these: a part, or what is one id
        let levels = Hierarchy::of(g).levels();
        let one = levels.iter().flat_map(|l| l.blocks()).filter(|b| b.holds.len() == 1).map(|b| b.holds[0].clone());
        let parts = g.parts.iter().filter(|_| g.parts.len() > 1).map(|p| format!("part:{}", p.id));
        let shown: BTreeSet<String> = one.chain(parts).filter(|up| ids.iter().any(|id| inside(id, up))).collect();
        let blocks: Vec<&String> = shown.iter().collect();
        let Some(around) = blocks.get(around.index(blocks.len().max(1))) else { return Ok(()) };
        let within: Vec<&String> = ids.iter().filter(|id| inside(id, around)).collect();
        let holds: BTreeSet<&String> = names.iter().map(|i| *i.get(&within)).collect();
        let grouping =
            Grouping { groups: vec![Group { name: "Runs".into(), holds: holds.iter().map(|id| Held::Code(id.to_string())).collect() }] };
        let (h, with) = (Hierarchy::of(g), grouped(g, &grouping));
        let places: BTreeSet<String> = h.levels().iter().flat_map(|l| l.blocks().iter().flat_map(|b| b.holds.clone())).collect();
        let places = places.into_iter().filter(|id| id != *around && !inside(id, around));
        let pairs = places.filter_map(|id| Some((h.inside(&id).ok()?, with.inside(&id).ok()?))).chain([(h.top(), with.top())]);
        // a place that holds one block alone is passed through, so one around the block may lead into it
        let holds_none_of_it = |b: &Block| b.holds.iter().all(|id| !id.starts_with("group:") && !inside(id, around));
        let outside = |blocks: &Blocks| blocks.of().is_empty() || blocks.blocks().iter().all(holds_none_of_it);
        for (a, b) in pairs.filter(|(a, b)| outside(a) && outside(b)) {
            // the rest of a program of several parts is told by what stands in each part, where a group in it is seen
            let of_parts: &[&str] = if around.starts_with("part:") && !a.of().is_empty() { &["holds", "packages"] } else { &[] };
            let told = |blocks: &Blocks| without(data(&Outline::of(g, blocks)), &[&["next"], of_parts].concat());
            met.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            same(told(&a), told(&b)).map_err(|why| TestCaseError::fail(format!("{name}, {holds:?}, inside `{}`: {why}", a.of())))?;
        }
        Ok(())
    });
    asked.unwrap_or_else(|why| panic!("{why}"));
    assert!(met.into_inner() > 100, "there are places outside the block");
}

/// An opened group shows of its blocks what they show without it: each by the name it has beside the others, and between them the
/// uses that the code has.
#[test]
fn an_opened_group_shows_its_blocks_as_they_are() {
    let met = std::sync::atomic::AtomicUsize::new(0);
    let mut runner = TestRunner::new(Config { cases: 300, failure_persistence: None, ..Config::default() });
    let draw = (any::<Index>(), prop::collection::vec(any::<Index>(), 2..6));
    let asked = runner.run(&draw, |(program, names)| {
        let (name, g) = program.get(graphs());
        // without a grouping a function is no block of an outline, and a module's own code no block without the classes beside it
        let whole = |id: &String| !beside_classes(g, id) && g.node(id).is_none_or(|n| n.kind != NodeKind::Function);
        let ids: Vec<String> = nameable(g).into_iter().filter(whole).collect();
        let code = Code::of(g);
        let mut holds: Vec<&String> = vec![];
        for id in names.iter().map(|i| i.get(&ids)) {
            // blocks that stand beside one another
            if holds.iter().all(|h| code.sets[*h].is_disjoint(&code.sets[id])) {
                holds.push(id);
            }
        }
        if holds.len() < 2 {
            return Ok(());
        }
        let grouping =
            Grouping { groups: vec![Group { name: "Runs".into(), holds: holds.iter().map(|id| Held::Code(id.to_string())).collect() }] };
        let opened = grouped(g, &grouping).inside("Runs").expect("the group is a block");
        if opened.of() != "Runs" {
            return Ok(());
        }
        let block = |id: &&String| match id.strip_prefix("part:") {
            Some(part) => Hierarchy::of(g).levels()[0].blocks().iter().find(|b| b.name == part).expect("a part").clone(),
            None => Block { name: id.to_string(), holds: vec![id.to_string()] },
        };
        let alone = Blocks::new("Runs", holds.iter().map(block).collect(), vec![], opened.tests());
        let told = |o: Outline| -> (BTreeSet<String>, BTreeSet<String>) {
            let rest = |name: &String| o.blocks.iter().any(|b| b.rest && b.name == *name);
            let blocks = o.blocks.iter().filter(|b| !b.rest && (b.open.of > 0 || !b.interface.is_empty()));
            let lines = o.lines.iter().filter(|l| !rest(&l.from) && !rest(&l.to)).map(|l| format!("{l:?}"));
            (blocks.map(|b| format!("{} {:?} {}", b.name, b.holds, b.open.of)).collect(), lines.collect())
        };
        met.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (is, was) = (told(Outline::of(g, &opened)), told(Outline::of(g, &alone)));
        // a block that is only used from outside the group has no interface without the rest
        prop_assert!(is.1 == was.1 && was.0.is_subset(&is.0), "{name}, {holds:?}: opened {is:?}, alone {was:?}");
        Ok(())
    });
    asked.unwrap_or_else(|why| panic!("{why}"));
    assert!(met.into_inner() > 40, "groups of several blocks are opened");
}

/// A folder is the place it is without a grouping: its blocks are of the code that lies in it and of no other, and all of that code
/// stands in them, but for what a group took from the block that the folder is, which the outline says.
#[test]
fn a_folder_holds_what_lies_in_it() {
    let (groups, took) = (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));
    on_drawn_groupings(300, |g, grouping| {
        let h = grouped(g, grouping);
        let apart = Grouped::of(g, grouping);
        for folder in folders(g).into_iter().filter(|folder| folder.is_dir()) {
            let blocks = h.folder(&|file| Path::new(file).starts_with(folder));
            let Some(rest) = blocks.rest() else { continue };
            let o = Outline::of(g, &blocks);
            groups.fetch_add(o.blocks.iter().filter(|b| b.group).count(), std::sync::atomic::Ordering::Relaxed);
            let code = g.own_code(blocks.tests());
            let defines = |n: &&&Node| matches!(n.kind, NodeKind::Function | NodeKind::Method) && !n.file.is_empty();
            for n in code.values().filter(defines) {
                let Some(home) = apart.home(&blocks, &n.id) else { continue };
                let (lies, inside) = (Path::new(&n.file).starts_with(folder), home != rest.name);
                let said = o.without.iter().any(|t| apart.code.sets[&t.id].contains(n.id.as_str()));
                took.fetch_add(usize::from(lies && !inside), std::sync::atomic::Ordering::Relaxed);
                if lies != inside && !(lies && said) {
                    return Err(format!("the folder {}: `{}` stands in `{home}` of {:?}", folder.display(), n.id, blocks));
                }
            }
        }
        Ok(())
    });
    let (groups, took) = (groups.into_inner(), took.into_inner());
    assert!(groups > 30 && took > 5, "folders hold groups, and groups take from folders: {groups}, {took}");
}

/// A group is told from a block of the code wherever it is said, by what someone put in it, and by no purpose; and a block that is not
/// the whole of what its name says is without what groups took from it, each named with a group it stands in now and that the block is
/// not in, or that names it beside the block. A block of the code of which nothing is left is none.
#[test]
fn a_group_and_what_it_took_are_told() {
    let took = std::sync::atomic::AtomicUsize::new(0);
    on_drawn_groupings(300, |g, grouping| {
        let h = grouped(g, grouping);
        let apart = Grouped::of(g, grouping);
        let named: Vec<&str> = apart.groups.values().flatten().map(String::as_str).filter(|id| !id.starts_with("group:")).collect();
        for blocks in asked(&h, g) {
            let o = Outline::of(g, &blocks);
            let (text, diagram) = (o.text(&Look::plain()), o.mermaid());
            for b in o.blocks.iter().filter(|b| !b.rest) {
                let wrong = |what: String| Err(format!("inside `{}`, `{}` {what}:\n{b:?}\n{text}", blocks.of(), b.name));
                let block = blocks.blocks().iter().find(|x| x.name == b.name).expect("a block of the set");
                let id = match block.holds.as_slice() {
                    [one] => one.clone(),
                    // a part, whose name says what it holds beside another block of that name
                    _ => format!("part:{}", b.name.split(" (").next().unwrap_or_default()),
                };
                let holds = apart.groups.get(&id);
                let same = |holds: &Vec<String>| holds.iter().collect::<BTreeSet<_>>() == b.holds.iter().collect();
                if holds.is_some() != b.group || holds.is_some_and(|holds| !same(holds) || !b.doc.is_empty()) {
                    return wrong(format!("is the group {holds:?}"));
                }
                // the head of the block, or its line where there are many
                let said = text.lines().filter(|l| l.trim_start().starts_with(&b.name) && l.contains("a group: ")).count();
                let drawn = diagram.lines().filter(|l| l.contains(&format!("<b>{}</b>", b.name)) && l.contains("a group: ")).count();
                if b.group && (said, drawn) != (1, 1) {
                    return wrong(format!("is told as a group {said} times in the text, and {drawn} in the diagram"));
                }
                let code = if b.group { apart.names(&id) } else { vec![id.as_str()] };
                let was_in = |x: &str| code.iter().any(|h| apart.code.above(&[x]).contains(h));
                // of a package's module opened, its own code never held its classes
                let opened = id.ends_with('$') && blocks.of() == id;
                let class = |x: &str| opened && g.node(x).is_some_and(|n| n.kind == NodeKind::Class);
                let gone: BTreeSet<&str> =
                    named.iter().copied().filter(|x| was_in(x) && !class(x) && !apart.up(x).contains(&id.as_str())).collect();
                let told: BTreeSet<&str> = b.without.iter().map(|t| t.id.as_str()).collect();
                if gone != told {
                    return wrong(format!("is without {gone:?}"));
                }
                for t in &b.without {
                    let group = format!("group:{}", t.group);
                    let beside = apart.holder(&t.id) == Some(group.as_str());
                    if !apart.up(&t.id).contains(&group.as_str())
                        || (apart.up(&id).contains(&group.as_str()) && !beside)
                        || !t.id.contains(t.name.trim_end_matches(" itself"))
                    {
                        return wrong(format!("is without {t:?}"));
                    }
                }
                if b.without.is_empty() {
                    continue;
                }
                took.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if !text.contains("without ") || !diagram.contains("<br/>without ") {
                    return wrong("does not say that it is without anything".into());
                }
                let stands = |n: &&Node| apart.home(&blocks, &n.id) == Some(&b.name);
                let defines = |n: &Node| n.kind != NodeKind::Class || n.id.starts_with(&n.module);
                let runs = |n: &Node| !n.touches.is_empty() || !n.sites.is_empty() || n.entry.is_some();
                let does = |n: &Node| if n.kind == NodeKind::Module { runs(n) } else { defines(n) };
                let used = o.lines.iter().any(|l| l.from == b.name || l.to == b.name);
                // a module's own code is a block beside its classes, whether or not it holds a function
                let beside = code.iter().any(|h| beside_classes(g, h)) || opened;
                if !used && !beside && !g.own_code(blocks.tests()).into_values().filter(stands).any(does) {
                    return wrong("has nothing left in it".into());
                }
            }
        }
        Ok(())
    });
    assert!(took.into_inner() > 300, "groups take from blocks");
}

// ---------- what a group can name ----------

/// The post office in `language`, the clean side of the pair `outline`.
fn post(language: &str) -> Graph {
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/outline").join(language).join("clean");
    analyze(&at, &Options::default()).expect("reads the post office")
}

fn one(name: &str, holds: &[&str]) -> Grouping {
    Grouping { groups: vec![Group { name: name.into(), holds: holds.iter().map(|id| Held::Code(id.to_string())).collect() }] }
}

/// What an outline gives an id of, a group can hold by that id: each block of each level, and of the names of an interface each class,
/// each function and each module. A method and a constant stay with what holds them, and are refused with its name.
#[test]
fn an_id_an_outline_gives_is_one_a_group_can_hold() {
    let (mut held, mut stays) = (0, 0);
    for (name, g) in graphs() {
        let h = Hierarchy::of(g);
        let mut ids: BTreeMap<String, bool> = BTreeMap::new();
        for level in h.levels() {
            let o = Outline::of(g, &level);
            for b in &o.blocks {
                ids.extend(b.holds.iter().map(|id| (id.clone(), true)));
                let moves = |n: &atlas_engine::outline::Name| !matches!(n.kind, None | Some(NodeKind::Method));
                ids.extend(b.interface.iter().map(|n| (n.id.clone(), moves(n))));
            }
        }
        for (id, moves) in ids {
            match Hierarchy::grouped(g, &one("Runs", &[&id])) {
                Ok(with) => {
                    let level = with.levels().into_iter().find(|l| l.of() == "Runs").expect("the group has a level");
                    let holds: Vec<&String> = level.blocks().iter().flat_map(|b| &b.holds).collect();
                    assert!(moves && holds == [&id], "{name}: `{id}` is held as {holds:?}");
                    held += 1;
                }
                Err(why) => {
                    let (at, _) = id.rsplit_once('.').expect("it stands in something");
                    let class = g.node(&id).and_then(|n| n.cls.as_deref()).unwrap_or(at);
                    assert!(
                        !moves && why.contains(&id) && why.contains("Runs") && why.contains(&format!("Name `{class}`")),
                        "{name}: {why}"
                    );
                    stays += 1;
                }
            }
        }
    }
    assert!(held > 200 && stays > 5, "the programs have both: {held}, {stays}");
}

/// A name an outline prints is understood where it is of one block alone, in each language alike. One the program does not have, or has
/// several blocks of, is named beside the outline with its group, and the rest is drawn.
#[test]
fn a_name_is_understood_where_it_is_of_one_block() {
    for language in ["python", "rust", "typescript"] {
        let g = post(language);
        let holds = |name: &str| -> Vec<String> {
            let h = grouped(&g, &one("Runs", &[name]));
            let level = h.levels().into_iter().find(|l| l.of() == "Runs").expect("the group has a level");
            level.blocks().iter().flat_map(|b| b.holds.clone()).collect()
        };
        for (name, id) in [
            ("tariff", "post.tariff"),
            ("tariff.table", "post.tariff.table"),
            ("reader itself", "post.parcels.reader$"),
            ("Tariff", "post.tariff.table.Tariff"),
            ("surcharge", "post.tariff.table.surcharge"),
        ] {
            assert_eq!(holds(name), [id], "{language}: {name}");
        }
        let o = Outline::of(&g, &grouped(&g, &one("Runs", &["ledger", "tariff"])).top());
        assert_eq!(o.unknown.iter().map(|u| (u.id.as_str(), u.group.as_str())).collect::<Vec<_>>(), [("ledger", "Runs")]);
        assert!(o.blocks.iter().any(|b| b.name == "Runs" && b.holds == ["post.tariff"]), "{:?}", o.blocks);
        let line = o.text(&Look::plain()).lines().find(|l| l.contains("`ledger`") && l.contains("Runs")).map(str::to_string);
        assert!(line.is_some_and(|line| !line.contains("tariff")), "a line of its own");
    }
    let nested = &graphs().iter().find(|(name, _)| name == "outline/nested/clean").expect("two of one name").1;
    let o = Outline::of(nested, &grouped(nested, &one("Runs", &["orders", "web.page", "shop.web", "row", "answers", "order"])).top());
    assert!(o.unknown.is_empty(), "{:?}", o.unknown);
}

/// A block that groups took everything from is no block: no level shows it, and asked for by its name it is refused with where its code
/// is. A function in a group holds no blocks, and is refused with the group it stands in, which is one that opens.
#[test]
fn a_block_nothing_is_left_of_is_none() {
    for (language, read) in [("python", "read_parcel"), ("rust", "read_parcel"), ("typescript", "readParcel")] {
        let g = post(language);
        let functions: Vec<&str> =
            g.nodes.iter().filter(|n| n.kind == NodeKind::Function && n.module == "post.parcels.reader").map(|n| n.id.as_str()).collect();
        let h = grouped(&g, &one("Counter", &[&["desk"], functions.as_slice()].concat()));
        let shown = h.levels().iter().flat_map(|l| l.blocks().iter().flat_map(|b| b.holds.clone())).collect::<Vec<_>>();
        assert!(!shown.contains(&"post.parcels.reader".to_string()), "{language}: {shown:?}");
        let why = h.inside("reader").expect_err("nothing is left of it");
        assert!(["reader", read, "Counter"].iter().all(|word| why.contains(word)), "{language}: {why}");
        let why = h.inside(read).expect_err("a function holds no blocks");
        assert!(
            [read, "function", "--of Counter"].iter().all(|word| why.contains(word)) && h.inside("Counter").is_ok(),
            "{language}: {why}"
        );
    }
}

/// What is no grouping is refused, and says what is wrong and where.
#[test]
fn what_is_no_map_is_refused() {
    let g = post("python");
    let refused = |text: &str| -> String {
        let read = Grouping::read(text).and_then(|grouping| Hierarchy::grouped(&g, &grouping).map(|_| ()));
        read.expect_err(text)
    };
    for (text, says) in [
        (
            r#"{"groups": [{"name": "Runs", "holds": ["desk"]}, {"name": "Scoring", "holds": ["post.desk"]}]}"#,
            &["post.desk", "Runs", "Scoring"][..],
        ),
        (r#"{"groups": [{"name": "Runs", "holds": ["desk", {"name": "In", "holds": ["desk"]}]}]}"#, &["post.desk", "Runs", "In"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["desk"]}, {"name": "Runs", "holds": ["tariff"]}]}"#, &["Runs", "desk", "tariff"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["desk", {"name": "Runs", "holds": ["tariff"]}]}]}"#, &["Runs", "tariff"]),
        (r#"{"groups": [{"holds": ["desk"]}]}"#, &["no name", "desk"]),
        (r#"{"groups": [{"name": " ", "holds": ["desk"]}]}"#, &["no name", "desk"]),
        (
            r#"{"groups": [{"name": "Runs", "holds": ["post.tariff.table.Tariff.price"]}]}"#,
            &["Runs", "method", "`post.tariff.table.Tariff`"],
        ),
        (r#"{"groups": [{"name": "Runs", "holds": ["Tariff.price"]}]}"#, &["Runs", "method", "`post.tariff.table.Tariff`"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["post.tariff.table.CURRENCY"]}]}"#, &["Runs", "constant", "`post.tariff.table`"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["CURRENCY"]}]}"#, &["Runs", "constant", "`post.tariff.table`"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["ledger"]}]}"#, &["Nothing is left", "ledger", "Runs"]),
        (r#"{"groups": []}"#, &["Nothing is left"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["desk"], "colour": "red"}]}"#, &["Runs", "`colour`"]),
        (r#"{"groups": [{"name": "Runs", "holds": [{"name": "In", "holds": ["desk"], "colour": "red"}]}]}"#, &["In", "`colour`"]),
        (r#"{"groups": [], "colour": "red"}"#, &["`colour`"]),
        (r#"{"groups": [{"name": "Runs"}]}"#, &["Runs", "`holds`"]),
        (r#"{"groups": [{"name": "Runs", "holds": [7]}]}"#, &["Runs", "7"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["desk"]}"#, &["JSON", "line 1"]),
    ] {
        let why = refused(text);
        assert!(says.iter().all(|word| why.contains(word)), "{text}: {why}");
    }
}

// ---------- a proposal, and the code that carries it out ----------

/// A program drawn by its definitions, each a function or a class in one of its modules, with what it uses of the others and whether
/// it writes a file; and where some of them are to stand.
///
/// None of them reads a constant: the graph holds the use of one as the import of the module, which stays with the module when a
/// function that reads it is grouped elsewhere, and goes along when it is written there (#526).
#[derive(Clone, Debug)]
struct Sketch {
    defs: Vec<Def>,
    /// The modules stand in two packages, and not side by side.
    packages: bool,
    moves: Vec<(usize, usize)>,
}

#[derive(Clone, Debug)]
struct Def {
    class: bool,
    writes: bool,
    module: usize,
    uses: BTreeSet<usize>,
}

const MODULES: usize = 4;

impl Def {
    fn name(&self, i: usize) -> String {
        format!("{}{i}", if self.class { "C" } else { "f" })
    }
}

impl Sketch {
    /// The module of each definition as it is written, and once they are moved: to modules that are there.
    fn places(&self) -> (Vec<usize>, Vec<usize>) {
        let was: Vec<usize> = self.defs.iter().map(|d| d.module).collect();
        let mut is = was.clone();
        for (def, module) in &self.moves {
            if was.contains(module) {
                is[def % was.len()] = *module;
            }
        }
        (was, is)
    }

    /// The names a module goes by: its package, where it has one, and its own.
    fn path(&self, module: usize) -> Vec<String> {
        let own = format!("m{module}");
        if self.packages {
            vec![format!("p{}", module % 2), own]
        } else {
            vec![own]
        }
    }

    fn id(&self, module: usize) -> String {
        format!("pack.{}", self.path(module).join("."))
    }

    /// The grouping that puts each moved definition in its module: a group of the module's name, which holds the module and what is
    /// to stand there; where that comes from another package, in a group of the package's name that holds the package.
    fn grouping(&self) -> Grouping {
        let (was, is) = self.places();
        let mut groups: Vec<Group> = vec![];
        let mut packages: BTreeMap<String, Vec<Held>> = BTreeMap::new();
        for module in 0..MODULES {
            let moved: Vec<usize> = (0..is.len()).filter(|&d| is[d] == module && was[d] != module).collect();
            if moved.is_empty() {
                continue;
            }
            let ids = moved.iter().map(|&d| format!("{}.{}", self.id(was[d]), self.defs[d].name(d)));
            let holds = [self.id(module)].into_iter().chain(ids).map(Held::Code).collect();
            let path = self.path(module);
            let group = Group { name: path[path.len() - 1].clone(), holds };
            if moved.iter().all(|&d| self.path(was[d])[..path.len() - 1] == path[..path.len() - 1]) {
                groups.push(group);
            } else {
                let package = path[0].clone();
                let held = packages.entry(package.clone()).or_insert_with(|| vec![Held::Code(format!("pack.{package}"))]);
                held.push(Held::Group(group));
            }
        }
        groups.extend(packages.into_iter().map(|(name, holds)| Group { name, holds }));
        Grouping { groups }
    }

    /// The packages code comes to from another one: opened, a group of one holds the package beside what comes.
    fn entered(&self) -> BTreeSet<String> {
        let (was, is) = self.places();
        let crossed = (0..is.len()).filter(|&d| self.packages && was[d] % 2 != is[d] % 2);
        crossed.map(|d| format!("p{}", is[d] % 2)).collect()
    }

    /// The program in `language`, each definition written in the module `at` gives it, with the imports it then needs.
    fn read(&self, language: &str, at: &[usize]) -> Graph {
        let mut files = manifest(language);
        let mut write = |file: &str, text: String| files.push((file.to_string(), text));
        let modules: BTreeSet<usize> = at.iter().copied().collect();
        for &module in &modules {
            let here = |d: &&usize| at[**d] == module;
            let defs: Vec<usize> = (0..at.len()).collect();
            let mut asks: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
            for used in defs.iter().filter(here).flat_map(|d| &self.defs[*d].uses).filter(|used| at[**used] != module) {
                asks.entry(at[*used]).or_default().insert(self.defs[*used].name(*used));
            }
            let imports: String = asks.iter().map(|(from, names)| self.import(language, module, *from, names)).collect();
            let body: Vec<String> = defs.iter().filter(here).map(|&d| self.definition(language, d)).collect();
            let writes = defs.iter().filter(here).any(|d| self.defs[*d].writes);
            let (file, disk) = match language {
                "python" => (format!("pack/{}.py", self.path(module).join("/")), "from pathlib import Path\n"),
                "rust" => (format!("src/{}.rs", self.path(module).join("/")), "use std::fs;\n"),
                _ => (format!("src/{}.ts", self.path(module).join("/")), "import { writeFileSync } from \"node:fs\";\n"),
            };
            write(&file, format!("{}{imports}\n{}", if writes { disk } else { "" }, body.join("\n")));
        }
        let packages: BTreeSet<String> = modules.iter().filter(|_| self.packages).map(|m| self.path(*m)[0].clone()).collect();
        match language {
            "python" => {
                write("pack/__init__.py", String::new());
                packages.iter().for_each(|p| write(&format!("pack/{p}/__init__.py"), String::new()));
            }
            "rust" => {
                let of = |names: BTreeSet<String>| names.iter().map(|m| format!("pub mod {m};\n")).collect::<String>();
                let inside =
                    |p: &String| modules.iter().map(|m| self.path(*m)).filter(|path| path[0] == *p).map(|path| path[1].clone()).collect();
                packages.iter().for_each(|p| write(&format!("src/{p}/mod.rs"), of(inside(p))));
                write("src/lib.rs", of(modules.iter().map(|m| self.path(*m)[0].clone()).collect()));
            }
            _ => {}
        }
        written(&files)
    }

    /// The import of `names` from the module `from`, in the module `into`.
    fn import(&self, language: &str, into: usize, from: usize, names: &BTreeSet<String>) -> String {
        let names = names.iter().cloned().collect::<Vec<_>>().join(", ");
        match language {
            "python" => format!("from {} import {names}\n", self.id(from)),
            "rust" => format!("use crate::{}::{{{names}}};\n", self.path(from).join("::")),
            _ => {
                let up = if self.path(into).len() > 1 { "../" } else { "./" };
                format!("import {{ {names} }} from \"{up}{}.js\";\n", self.path(from).join("/"))
            }
        }
    }

    /// The definition `d`: it runs each it uses, a class by building a value and running its method.
    fn definition(&self, language: &str, d: usize) -> String {
        let def = &self.defs[d];
        let name = def.name(d);
        let runs = def.uses.iter().map(|&u| match (self.defs[u].class, language) {
            (false, _) => format!(" + f{u}(x)"),
            (true, "python") => format!(" + C{u}(x).run{u}(x)"),
            (true, "rust") => format!(" + C{u}::new(x).run{u}(x)"),
            (true, _) => format!(" + new C{u}(x).run{u}(x)"),
        });
        let runs: String = runs.collect();
        let writes = |text: String| if def.writes { text } else { String::new() };
        match (language, def.class) {
            ("python", false) => {
                let writes = writes(format!("    Path(\"{name}.txt\").write_text(\"{name}\")\n"));
                format!("def {name}(x: int) -> int:\n{writes}    return x{runs}\n")
            }
            ("python", true) => {
                let writes = writes(format!("        Path(\"{name}.txt\").write_text(\"{name}\")\n"));
                format!(
                    "class {name}:\n    def __init__(self, x: int) -> None:\n        self.x = x\n\n    def run{d}(self, x: int) -> int:\n{writes}        return x{runs}\n"
                )
            }
            ("rust", false) => {
                let writes = writes(format!("    fs::write(\"{name}.txt\", \"{name}\").unwrap();\n"));
                format!("pub fn {name}(x: i32) -> i32 {{\n{writes}    x{runs}\n}}\n")
            }
            ("rust", true) => {
                let writes = writes(format!("        fs::write(\"{name}.txt\", \"{name}\").unwrap();\n"));
                format!(
                    "pub struct {name} {{\n    pub x: i32,\n}}\n\nimpl {name} {{\n    pub fn new(x: i32) -> {name} {{\n        {name} {{ x }}\n    }}\n\n    pub fn run{d}(&self, x: i32) -> i32 {{\n{writes}        x{runs}\n    }}\n}}\n"
                )
            }
            (_, false) => {
                let writes = writes(format!("  writeFileSync(\"{name}.txt\", \"{name}\");\n"));
                format!("export function {name}(x: number): number {{\n{writes}  return x{runs};\n}}\n")
            }
            (_, true) => {
                let writes = writes(format!("    writeFileSync(\"{name}.txt\", \"{name}\");\n"));
                format!(
                    "export class {name} {{\n  constructor(readonly x: number) {{}}\n\n  run{d}(x: number): number {{\n{writes}    return x{runs};\n  }}\n}}\n"
                )
            }
        }
    }
}

fn sketch() -> impl Strategy<Value = Sketch> {
    let def = (any::<bool>(), prop::bool::weighted(0.3), 0..MODULES, prop::collection::btree_set(0..8usize, 0..4));
    let moves = prop::collection::vec((0..8usize, 0..MODULES), 1..4);
    (prop::collection::vec(def, 3..8), any::<bool>(), moves).prop_map(|(defs, packages, moves)| {
        let many = defs.len();
        let of = |(i, (class, writes, module, uses)): (usize, (bool, bool, usize, BTreeSet<usize>))| Def {
            class,
            writes,
            module,
            uses: uses.into_iter().map(|u| u % many).filter(|u| *u != i).collect(),
        };
        Sketch { defs: defs.into_iter().enumerate().map(of).collect(), packages, moves }
    })
}

/// What an outline says that follows from the uses, each piece by its own name, which it keeps wherever it is written: of each block
/// its interface, how open it is, its entries and what it touches, the lines, and the order, in which the blocks of a layer and those
/// of a cycle have none among them.
fn follows(o: &Outline) -> Value {
    let own = |id: &str| id.rsplit_once(".m").map_or(id, |(_, below)| below.split_once('.').map_or(id, |(_, own)| own)).to_string();
    let named = |names: Vec<(&String, &String, usize)>| -> Vec<Value> {
        names.iter().map(|(name, id, uses)| json!([name, own(id), uses])).collect()
    };
    let set = |names: &[String]| names.iter().cloned().collect::<BTreeSet<_>>();
    let blocks: BTreeMap<&String, Value> = o
        .blocks
        .iter()
        .map(|b| {
            let by = |n: &atlas_engine::outline::Name| n.by.iter().map(|u| (u.block.clone(), u.uses)).collect::<BTreeMap<_, _>>();
            let functions: BTreeSet<String> = b.open.functions.iter().map(|f| own(f)).collect();
            let entries: BTreeMap<String, BTreeSet<String>> = b
                .entries
                .iter()
                .map(|w| (format!("{:?}", w.kind), w.labels.iter().map(|l| l.rsplit(['.', ':']).next().unwrap_or(l).to_string()).collect()))
                .collect();
            let touches: BTreeMap<&String, BTreeSet<String>> = b.touches.iter().map(|k| (&k.kind, set(&k.places))).collect();
            let offers = named(b.interface.iter().map(|n| (&n.name, &n.id, n.uses)).collect());
            let who: Vec<_> = b.interface.iter().map(by).collect();
            (&b.name, json!([offers, who, b.open.used, b.open.of, functions, entries, touches]))
        })
        .collect();
    let lines: BTreeMap<String, Value> = o
        .lines
        .iter()
        .map(|l| (format!("{} {}", l.from, l.to), json!([l.uses, named(l.names.iter().map(|n| (&n.name, &n.id, n.uses)).collect())])))
        .collect();
    let cycles: BTreeSet<String> = o
        .cycles
        .iter()
        .map(|c| {
            let links: BTreeSet<_> = c.links.iter().map(|l| (l.uses, &l.from, &l.to, l.against)).collect();
            format!("{:?} {links:?}", set(&c.blocks))
        })
        .collect();
    json!({ "blocks": blocks, "lines": lines, "layers": o.layers.iter().map(|l| set(l)).collect::<Vec<_>>(), "cycles": cycles })
}

/// What Atlas says of a proposal holds of the code that carries it out: a program with classes and functions grouped into other
/// modules, and the program in which they are written there with the imports they then need, have one outline: the same lines,
/// interfaces, openness, entries, touches and order.
fn a_proposal_is_what_the_code_that_carries_it_out_is(language: &str) {
    let (moved, crossed) = (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));
    let mut runner = TestRunner::new(Config { cases: 48, failure_persistence: None, ..Config::default() });
    let asked = runner.run(&sketch(), |sketch| {
        let (was, is) = sketch.places();
        if was == is {
            return Ok(());
        }
        let (now, then) = (sketch.read(language, &was), sketch.read(language, &is));
        let grouping = sketch.grouping();
        let (proposed, done) = (grouped(&now, &grouping), Hierarchy::of(&then));
        let mut places = vec![(proposed.top(), done.top())];
        let packages = ["p0", "p1"].into_iter().filter(|p| sketch.packages && !sketch.entered().contains(*p));
        places.extend(packages.filter_map(|p| Some((proposed.inside(p).ok()?, done.inside(p).ok()?))));
        // a package of one module is passed through to what stands in that, where the proposal has the group and the code the module
        for (a, b) in places.iter().filter(|(a, b)| a.asked() == b.asked() && a.of() == b.of()) {
            let (a, b) = (follows(&Outline::of(&now, a)), follows(&Outline::of(&then, b)));
            same(a, b).map_err(|why| TestCaseError::fail(format!("{language}, {grouping:?}: {why}")))?;
            moved.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            crossed.fetch_add(usize::from(!sketch.entered().is_empty()), std::sync::atomic::Ordering::Relaxed);
        }
        Ok(())
    });
    asked.unwrap_or_else(|why| panic!("{why}"));
    let (moved, crossed) = (moved.into_inner(), crossed.into_inner());
    assert!(moved > 20 && crossed > 3, "definitions move, also between packages: {moved}, {crossed}");
}

#[test]
fn a_proposal_is_what_the_code_that_carries_it_out_is_in_python() {
    a_proposal_is_what_the_code_that_carries_it_out_is("python");
}

#[test]
fn a_proposal_is_what_the_code_that_carries_it_out_is_in_rust() {
    a_proposal_is_what_the_code_that_carries_it_out_is("rust");
}

#[test]
fn a_proposal_is_what_the_code_that_carries_it_out_is_in_typescript() {
    a_proposal_is_what_the_code_that_carries_it_out_is("typescript");
}
