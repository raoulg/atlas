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

use atlas_engine::look::{Ink, Look};
use atlas_engine::outline::grouping::{Group, Grouping, Held};
use atlas_engine::outline::{Away, Block, Blocks, Hierarchy, Outline, GLANCE};
use atlas_engine::parts::analyze_repo;
use atlas_engine::{analyze, EdgeKind, Graph, Node, NodeKind, Options};

use proptest::prelude::*;
use proptest::sample::Index;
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

/// A package whose own module holds a class, functions that use one another and a constant, beside a module that uses them and is used.
fn own_module(language: &str) -> Graph {
    let (own, beside) = match language {
        "python" => (
            "RATE = 2\n\n\nclass Till:\n    def add(self, x: int) -> int:\n        return price(x)\n\n\ndef price(x: int) -> int:\n    return 2 * x\n\n\ndef total(x: int) -> int:\n    from pack.stock import count\n\n    return Till().add(x) + price(x) + count(x)\n",
            "from pack import RATE, Till, price\n\n\ndef count(x: int) -> int:\n    return RATE * price(x)\n\n\ndef sold(x: int) -> int:\n    return Till().add(x)\n",
        ),
        "rust" => (
            "pub mod stock;\n\npub const RATE: i32 = 2;\n\npub struct Till;\n\nimpl Till {\n    pub fn add(&self, x: i32) -> i32 {\n        price(x)\n    }\n}\n\npub fn price(x: i32) -> i32 {\n    2 * x\n}\n\npub fn total(x: i32) -> i32 {\n    Till.add(x) + price(x) + stock::count(x)\n}\n",
            "use crate::{price, Till, RATE};\n\npub fn count(x: i32) -> i32 {\n    RATE * price(x)\n}\n\npub fn sold(till: &Till, x: i32) -> i32 {\n    till.add(x)\n}\n",
        ),
        _ => (
            "import { count } from \"./stock.js\";\n\nexport const RATE = 2;\n\nexport class Till {\n  add(x: number): number {\n    return price(x);\n  }\n}\n\nexport function price(x: number): number {\n  return 2 * x;\n}\n\nexport function total(x: number): number {\n  return new Till().add(x) + price(x) + count(x);\n}\n",
            "import { price, RATE, Till } from \"./index.js\";\n\nexport function count(x: number): number {\n  return RATE * price(x);\n}\n\nexport function sold(x: number): number {\n  return new Till().add(x);\n}\n",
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

/// More modules side by side than a reader oversees at a glance, each with a function that runs the next one's, and a class in the first.
fn many() -> Graph {
    let module = |i: usize| match i {
        0 => "class First:\n    def run(self) -> int:\n        return 0\n".to_string(),
        _ => format!(
            "from pack.m{0} import f{0}\n\n\ndef f{i}() -> int:\n    return f{0}()\n\n\ndef g{i}() -> int:\n    return f{i}()\n",
            i - 1
        ),
    };
    let modules = (0..18).map(|i| (format!("pack/m{i}.py"), if i == 1 { "def f1() -> int:\n    return 1\n".into() } else { module(i) }));
    written(&manifest("python").into_iter().chain([("pack/__init__.py".into(), String::new())]).chain(modules).collect())
}

/// A package below the outermost with one package in it alone, which the hierarchy passes through.
fn deep() -> Graph {
    python(&[
        ("pack/__init__.py", ""),
        ("pack/a/__init__.py", ""),
        ("pack/a/b/__init__.py", ""),
        ("pack/a/b/x.py", "from pack.a.b.y import two\n\n\ndef one(x: int) -> int:\n    return two(x)\n"),
        ("pack/a/b/y.py", "from pack.c import three\n\n\ndef two(x: int) -> int:\n    return three(x)\n"),
        ("pack/c.py", "def three(x: int) -> int:\n    return x\n"),
        ("pack/d.py", "from pack.a.b.x import one\n\n\ndef four(x: int) -> int:\n    return one(x)\n"),
    ])
}

/// Definitions that are read as values: a class that is caught or asked about, a member of an enum, a function that decorates or is
/// handed on. Beside them a constant that nobody imports, a method two classes have, and a module that does something itself.
fn values() -> Graph {
    python(&[
        ("pack/__init__.py", ""),
        (
            "pack/base.py",
            "from enum import Enum\n\nROWS = 7\n\n\nclass Bad(Exception):\n    def told(self) -> str:\n        return \"bad\"\n\n\nclass Role(Enum):\n    ADMIN = 1\n\n\nclass Shape:\n    side: int = 1\n\n    def told(self) -> str:\n        return \"shape\"\n\n\ndef traced(f):\n    return f\n\n\ndef key(x: int) -> int:\n    return -x\n",
        ),
        (
            "pack/work.py",
            "from pack.base import Bad, Role, Shape, key, traced\n\n\n@traced\ndef decorated(x: int) -> int:\n    return x\n\n\ndef caught(x: int) -> int:\n    try:\n        return x\n    except Bad:\n        return 0\n\n\ndef asked(x: object) -> bool:\n    return isinstance(x, Shape)\n\n\ndef member(x: int) -> bool:\n    return x == Role.ADMIN\n\n\ndef ordered(xs: list[int]) -> list[int]:\n    return sorted(xs, key=key)\n",
        ),
        ("pack/start.py", "from pathlib import Path\n\n\ndef go(x: int) -> int:\n    return x\n\n\nPath(\"started.txt\").write_text(\"now\")\n"),
    ])
}

/// The Python program `pack` of `files`.
fn python(files: &[(&str, &str)]) -> Graph {
    written(&manifest("python").into_iter().chain(files.iter().map(|(file, text)| (file.to_string(), text.to_string()))).collect())
}

/// Programs of several packages, of modules side by side, of several parts and of a package with code in its own module, in each
/// language, and those of which the pairs have none.
fn graphs() -> &'static [(String, Graph)] {
    static READ: OnceLock<Vec<(String, Graph)>> = OnceLock::new();
    READ.get_or_init(|| {
        let pairs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs");
        let dirs = common::programs(&["outline", "parts", "layers", "folders", "methods"].map(|d| pairs.join(d)));
        let read = |dir: PathBuf| {
            let g = analyze_repo(&[dir.clone()], &Options::default()).unwrap_or_else(|e| panic!("reads {}: {e}", dir.display()));
            (dir.strip_prefix(&pairs).unwrap_or(&dir).to_string_lossy().replace('\\', "/"), g)
        };
        let mut read: Vec<_> = std::thread::scope(|s| {
            let threads: Vec<_> = dirs.into_iter().map(|dir| s.spawn(move || read(dir))).collect();
            threads.into_iter().map(|t| t.join().expect("reads")).collect()
        });
        read.extend(["python", "rust", "typescript"].map(|language| (format!("a package of its own, {language}"), own_module(language))));
        read.extend([
            ("many".to_string(), many()),
            ("deep".to_string(), deep()),
            ("values".to_string(), values()),
            ("ends".to_string(), common::ends_alike()),
        ]);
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

/// A module's own code, where the module holds no others: it stands beside the classes and functions and holds no blocks.
fn beside_definitions(g: &Graph, id: &str) -> bool {
    let holds_modules = |own: &str| g.nodes.iter().any(|n| n.kind == NodeKind::Module && n.id.starts_with(&format!("{own}.")));
    id.strip_suffix('$').is_some_and(|own| !holds_modules(own))
}

impl<'g> Code<'g> {
    fn of(g: &'g Graph) -> Code<'g> {
        let module = |n: &'g Node| if n.kind == NodeKind::Module { n.id.as_str() } else { n.module.as_str() };
        let modules: HashSet<&str> = g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library).map(|n| n.id.as_str()).collect();
        let own: Vec<&Node> =
            g.nodes.iter().filter(|n| !n.library && n.kind != NodeKind::External && modules.contains(module(n))).collect();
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
            if !beside_definitions(g, &format!("{at}$")) || around.is_none() {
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

/// A group of the code `holds`, by its ids.
fn group(name: &str, holds: impl IntoIterator<Item = String>) -> Group {
    Group { name: name.into(), holds: holds.into_iter().map(Held::Code).collect(), outside: None }
}

/// The groups of a grouping by their ids, `group:` and the name, each with what it holds and the block it stands outside of.
fn groups(of: &[Group]) -> BTreeMap<String, (Vec<String>, Option<String>)> {
    let mut out = BTreeMap::new();
    for group in of {
        let holds = group.holds.iter().map(|h| match h {
            Held::Code(id) => id.clone(),
            Held::Group(inner) => format!("group:{}", inner.name),
        });
        out.insert(format!("group:{}", group.name), (holds.collect(), group.outside.clone()));
        let inner = group.holds.iter().filter_map(|h| if let Held::Group(inner) = h { Some(inner.clone()) } else { None });
        out.extend(groups(&inner.collect::<Vec<_>>()));
    }
    out
}

/// A program with a grouping, and what each thing stands in with it, worked out apart from the engine: each thing in the group that
/// names it, a group where `place` has it, and the rest as the code has it.
struct Grouped<'g> {
    code: Code<'g>,
    groups: BTreeMap<String, Vec<String>>,
    outside: BTreeMap<String, Option<String>>,
    places: BTreeMap<String, Option<String>>,
}

impl<'g> Grouped<'g> {
    fn of(g: &'g Graph, grouping: &Grouping) -> Grouped<'g> {
        let of = groups(&grouping.groups).into_iter().map(|(id, (holds, outside))| ((id.clone(), holds), (id, outside)));
        let (groups, outside) = of.unzip();
        let mut out = Grouped { code: Code::of(g), groups, outside, places: BTreeMap::new() };
        for group in out.groups.keys().cloned().collect::<Vec<_>>() {
            out.place(&group);
        }
        out
    }

    /// The code a group names, itself and through the groups in it.
    fn names(&self, id: &str) -> Vec<&str> {
        self.groups[id].iter().flat_map(|h| if self.groups.contains_key(h) { self.names(h) } else { vec![h.as_str()] }).collect()
    }

    /// The group that `id` is written in.
    fn holder(&self, id: &str) -> Option<String> {
        self.groups.iter().find(|(_, holds)| holds.iter().any(|h| h == id)).map(|(group, _)| group.clone())
    }

    /// Where a group stands: the smallest block of the code that holds blocks and all of the group, of those outside the block it is said to
    /// stand outside of; outside a part beside the parts, where there are more. If that block stands in a group this one is not written
    /// in, beside that group, wherever it stands; and never outside the group this one is written in.
    fn place(&mut self, group: &str) -> Option<String> {
        if let Some(place) = self.places.get(group) {
            return place.clone();
        }
        let around = self.holder(group);
        let above = self.code.above(&self.names(group)).into_iter().filter(|id| !beside_definitions(self.code.g, id));
        let mut above: Vec<String> = above.map(str::to_string).collect();
        if let Some(i) = self.outside[group].as_ref().and_then(|out| above.iter().position(|id| id == out)) {
            above.drain(..if self.code.g.parts.len() > 1 { i + 1 } else { (i + 1).min(above.len() - 1) });
        }
        let mut at = above.into_iter().next();
        let place = loop {
            let Some(here) = at else { break around };
            let up = self.up_to(&here);
            let within: Vec<&String> = up.iter().take_while(|up| Some(*up) != around.as_ref()).collect();
            if around.is_some() && within.len() == up.len() {
                break around;
            }
            match within.iter().find(|up| up.starts_with("group:")).map(|other| other.to_string()) {
                Some(other) => at = self.place(&other),
                None => break Some(here),
            }
        };
        self.places.insert(group.to_string(), place.clone());
        place
    }

    /// `up`, for the groups that are not all in their places.
    fn up_to(&mut self, id: &str) -> Vec<String> {
        let groups: Vec<String> = self.way(self.code_way(id)).into_iter().filter(|up| up.starts_with("group:")).collect();
        if let Some(open) = groups.iter().find(|group| !self.places.contains_key(*group)) {
            self.place(&open.clone());
            return self.up_to(id);
        }
        self.way(self.code_way(id))
    }

    fn code_way(&self, id: &str) -> Vec<String> {
        [id].into_iter().chain(if self.groups.contains_key(id) { vec![] } else { self.code.above(&[id]) }).map(str::to_string).collect()
    }

    /// `ids`, one thing and what holds it as the code has it, as the grouping has it.
    fn way(&self, ids: Vec<String>) -> Vec<String> {
        let Some(i) = ids.iter().position(|id| id.starts_with("group:") || self.holder(id).is_some()) else { return ids };
        let mut out = ids[..i].to_vec();
        let mut at = Some(ids[i].clone());
        if !ids[i].starts_with("group:") {
            out.push(ids[i].clone());
            at = self.holder(&ids[i]);
        }
        while let Some(group) = at.clone().filter(|at| at.starts_with("group:")) {
            out.push(group.clone());
            at = self.places.get(&group).cloned().flatten();
        }
        out.extend(at.into_iter().flat_map(|at| self.way(self.code_way(&at))));
        out
    }

    /// The block `id` and what it stands in, the innermost first.
    fn up(&self, id: &str) -> Vec<String> {
        self.way(self.code_way(id))
    }

    /// What the piece `id` of the graph stands in, the innermost first.
    fn stands(&self, id: &str) -> Vec<String> {
        let mut holds: Vec<&str> = self.code.sets.iter().filter(|(_, set)| set.contains(id)).map(|(up, _)| up.as_str()).collect();
        holds.sort_by_key(|up| self.code.rank(up));
        self.way(holds.into_iter().map(str::to_string).collect())
    }

    /// The block of `blocks` the piece `id` stands in: the one that names the innermost of what it stands in.
    fn home<'b>(&self, blocks: &'b Blocks, id: &str) -> Option<&'b str> {
        let all: Vec<&Block> = blocks.blocks().iter().chain(blocks.rest()).collect();
        self.stands(id).iter().find_map(|up| all.iter().find(|b| b.holds.iter().any(|h| h == up))).map(|b| b.name.as_str())
    }
}

/// What a group can name of a program: what an outline shows somewhere, the inside of a module included.
fn nameable(g: &Graph) -> Vec<String> {
    let several = g.parts.len() > 1;
    let h = Hierarchy::of(g);
    let shown: HashSet<String> = h.levels().iter().flat_map(|l| l.blocks().iter().flat_map(|b| b.holds.clone())).collect();
    let inside = |own: &str| h.inside(own).is_ok_and(|inside| inside.blocks().iter().any(|b| b.holds == [format!("{own}$")]));
    let named = |id: &String| match id.strip_suffix('$') {
        Some(own) => shown.contains(id) || beside_definitions(g, id) && inside(own),
        None => !id.starts_with("part:") || several,
    };
    Code::of(g).sets.into_keys().filter(named).collect()
}

/// A grouping as it is drawn: which program, what each group of four names, anything or something in what another names, which is
/// written in which, and which stands outside a block that holds something of it, or outside one of any kind.
#[derive(Clone, Debug)]
struct Drawn {
    program: Index,
    names: Vec<(Index, Option<Index>, usize)>,
    within: Vec<Option<Index>>,
    outside: Vec<Option<(bool, Index)>>,
}

/// The names of the groups: one that a package of some programs has, and one a shell reads otherwise.
const NAMES: [&str; 4] = ["Runs", "Scoring", "parcels", "It's $x"];

impl Drawn {
    fn graph(&self) -> &'static (String, Graph) {
        self.program.get(graphs())
    }

    /// The grouping, nested as it is drawn; none where it names nothing.
    fn grouping(&self) -> Option<Grouping> {
        let ids = nameable(&self.graph().1);
        let mut holds: Vec<BTreeSet<String>> = vec![BTreeSet::new(); NAMES.len()];
        let code = Code::of(&self.graph().1);
        let mut taken: Vec<&String> = vec![];
        for (id, inside, group) in &self.names {
            let other = inside.filter(|_| !taken.is_empty()).map(|i| taken[i.index(taken.len())]);
            let ids: Vec<&String> = ids.iter().filter(|id| other.is_none_or(|other| code.above(&[id]).contains(&other.as_str()))).collect();
            let Some(id) = ids.get(id.index(ids.len().max(1))) else { continue };
            if !taken.contains(id) {
                taken.push(id);
                holds[*group].insert(id.to_string());
            }
        }
        let out = |holds: &BTreeSet<String>, at: &Option<(bool, Index)>| {
            let (around, at) = at.as_ref()?;
            let around = holds.first().filter(|_| *around).map_or(vec![], |id| code.above(&[id.as_str()]));
            let blocks = if around.is_empty() { ids.iter().map(String::as_str).collect() } else { around };
            Some(at.get(&blocks).to_string())
        };
        let mut made: Vec<Group> = holds
            .into_iter()
            .zip(NAMES)
            .zip(&self.outside)
            .map(|((holds, name), at)| Group { outside: out(&holds, at), ..group(name, holds) })
            .collect();
        // a group is written in one drawn before it, so none in itself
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
    let names = prop::collection::vec((any::<Index>(), prop::option::of(any::<Index>()), 0..NAMES.len()), 1..9);
    let within = prop::collection::vec(prop::option::of(any::<Index>()), NAMES.len());
    let outside = prop::collection::vec(prop::option::weighted(0.4, (prop::bool::weighted(0.8), any::<Index>())), NAMES.len());
    (any::<Index>(), names, within, outside).prop_map(|(program, names, within, outside)| Drawn { program, names, within, outside })
}

/// Asks `law` of `cases` programs with a grouping drawn on each, the same ones for each law.
fn on_drawn_groupings(cases: usize, law: impl Fn(&Graph, &Grouping) -> Result<(), String>) {
    let mut runner = common::draws(cases * common::times(), "a grouping");
    let asked = runner.run(&drawn(), |drawn| {
        let (name, g) = drawn.graph();
        let Some(grouping) = drawn.grouping() else { return Ok(()) };
        law(g, &grouping).map_err(|why| TestCaseError::fail(format!("{name}, {grouping:?}: {why}")))
    });
    asked.unwrap_or_else(|why| panic!("{why}\n{}", common::drawn_with()));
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
        groups.iter().rev().map(|g| Group { holds: g.holds.iter().rev().map(held).collect(), ..g.clone() }).collect()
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

/// Whether a piece of the code does something of its own: a definition, or a module that calls, touches the world or is run by it. A sum
/// written in place is a class no module defines.
fn does(n: &Node) -> bool {
    match n.kind {
        NodeKind::Module => !n.touches.is_empty() || !n.sites.is_empty() || n.entry.is_some(),
        NodeKind::Class => !n.module.is_empty() && n.id.starts_with(&n.module),
        _ => true,
    }
}

/// Nothing is lost, at any level: each piece of the program that does something or that a use starts or ends in stands in one of the
/// blocks or in the rest, so each use lies on one line, inside one block or in the rest. An outline is the quotient by those blocks, its lines and the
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
            let lost = code.values().find(|n| does(n) && home[n.id.as_str()].is_none());
            if let Some(n) = lost.filter(|_| blocks.rest().is_some()) {
                return Err(format!("inside `{}`: `{}` stands in none of {blocks:?}", blocks.of(), n.id));
            }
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

/// `data` of an outline with what has no order among it sorted: the blocks and the lines, the blocks of one layer, the cycles, and the
/// blocks and the links of one, and who uses a name.
fn unordered(mut data: Value) -> Value {
    if let Value::Object(members) = &mut data {
        for (name, value) in members.iter_mut() {
            *value = unordered(value.take());
            let sort = |value: &mut Value| value.as_array_mut().expect("a list").sort_by_key(Value::to_string);
            match name.as_str() {
                "layers" => value.as_array_mut().expect("a list").iter_mut().for_each(sort),
                "blocks" | "lines" | "cycles" | "links" | "by" => sort(value),
                _ => {}
            }
        }
    } else if let Value::Array(items) = &mut data {
        items.iter_mut().for_each(|item| *item = unordered(item.take()));
    }
    data
}

/// A block opened shows what stands in it and nothing else, a group, a package that is passed through and what is left of one alike: a
/// piece of the code stands in one of its blocks exactly where it stands in the block. What is around it is told once: nothing in the
/// rest stands in a group that is in the rest as well.
#[test]
fn a_block_opened_shows_what_stands_in_it() {
    let met = std::sync::atomic::AtomicUsize::new(0);
    on_drawn_groupings(300, |g, grouping| {
        let h = grouped(g, grouping);
        let apart = Grouped::of(g, grouping);
        let ids: BTreeSet<String> = h.levels().iter().flat_map(|l| l.blocks().iter().flat_map(|b| b.holds.clone())).collect();
        for id in ids.into_iter().filter(|id| !beside_definitions(g, id)) {
            let Ok(blocks) = h.inside(&id) else { continue };
            let Some(rest) = blocks.rest() else { continue };
            for n in g.own_code(blocks.tests()).values().filter(|n| does(n)) {
                let (stands, home) = (apart.stands(&n.id).contains(&id), apart.home(&blocks, &n.id));
                let definition = g.node(&id).is_some_and(|n| n.kind != NodeKind::Module);
                if !definition && home.is_some_and(|home| stands != (home != rest.name)) {
                    return Err(format!("inside `{id}`: `{}` stands in {home:?} of {blocks:?}", n.id));
                }
            }
            let twice = |id: &&String| apart.up(id)[1..].iter().any(|up| up.starts_with("group:") && rest.holds.contains(up));
            if let Some(twice) = rest.holds.iter().find(twice) {
                return Err(format!("inside `{id}`: `{twice}` is in the rest beside its group: {:?}", rest.holds));
            }
            met.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Ok(())
    });
    assert!(met.into_inner() > 300, "blocks open");
}

/// A group for each block of a level, by the name the block has there, gives the outline of the code: a grouping that says what the
/// code says adds nothing to it.
#[test]
fn a_grouping_that_repeats_a_level_is_that_level() {
    let mut met = 0;
    for (name, g) in graphs() {
        for level in Hierarchy::of(g).levels().into_iter().filter(|l| l.blocks().len() > 1) {
            let id = |b: &Block| if level.of().is_empty() { format!("part:{}", b.name) } else { b.holds[0].clone() };
            let group = |b: &Block| group(&b.name, [id(b)]);
            let h = grouped(g, &Grouping { groups: level.blocks().iter().map(group).collect() });
            let again = h.levels().into_iter().find(|l| l.of() == level.of() && l.blocks().len() == level.blocks().len());
            let again = again.unwrap_or_else(|| panic!("{name}: the level of `{}` stands", level.of()));
            // a group has no purpose, holds the block and not what is in it, and is a name the way on can take
            let told = |blocks: &Blocks| unordered(without(data(&Outline::of(g, blocks)), &["group", "holds", "doc", "next"]));
            same(told(&level), told(&again)).unwrap_or_else(|why| panic!("{name}, the level of `{}`: {why}", level.of()));
            met += 1;
        }
    }
    assert!(met > 40, "the programs have levels: {met}");
}

/// Groups of groups, closed, are what one grouping by the outer groups gives: a quotient of a quotient is the quotient by the
/// composite. Only what an outer group is said to hold differs, and what is said of the groups in it, which is what someone wrote.
#[test]
fn grouping_twice_is_grouping_by_the_composite() {
    let nested = std::sync::atomic::AtomicUsize::new(0);
    on_drawn_groupings(300, |g, grouping| {
        fn code(of: &Group) -> Vec<Held> {
            let held = |h: &Held| if let Held::Group(inner) = h { code(inner) } else { vec![h.clone()] };
            of.holds.iter().flat_map(held).collect()
        }
        let outer = Grouping { groups: grouping.groups.iter().map(|g| Group { holds: code(g), ..g.clone() }).collect() };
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
                without(data(&o), &["next", "elsewhere", "unknown"])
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

/// Outside a block that a group stands in nothing changes by the group, not a line, a name or a number: outside an opened
/// block stands the picture it had closed. So it is of a group in the smallest block that holds all of its code, and of one that is said to
/// stand further out, as long as that is in the block. Three things are said beside that: that the group stands in the block; the way on, which may
/// lead into the block where it held no blocks; and in a program of several parts, whose rest is told by what stands in each part, a
/// group that stands in one.
#[test]
fn outside_the_block_a_group_stands_in_nothing_changes() {
    let met = std::sync::atomic::AtomicUsize::new(0);
    let further = std::sync::atomic::AtomicUsize::new(0);
    let draw = (any::<Index>(), any::<Index>(), prop::collection::vec(any::<Index>(), 1..5), prop::option::of(any::<Index>()));
    let mut runner = common::draws(300 * common::times(), "a group in a block");
    let asked = runner.run(&draw, |(program, around, names, outside)| {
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
        let held: Vec<&str> = holds.iter().map(|id| id.as_str()).collect();
        let row: Vec<&str> = code.above(&held).into_iter().filter(|up| inside(up, around) && !beside_definitions(g, up)).collect();
        let outside = outside.filter(|_| !row.is_empty()).map(|at| at.get(&row).to_string());
        further.fetch_add(usize::from(outside.is_some()), std::sync::atomic::Ordering::Relaxed);
        let grouping = Grouping { groups: vec![Group { outside, ..group("Runs", holds.iter().map(|id| id.to_string())) }] };
        let (h, with) = (Hierarchy::of(g), grouped(g, &grouping));
        let places: BTreeSet<String> = h.levels().iter().flat_map(|l| l.blocks().iter().flat_map(|b| b.holds.clone())).collect();
        let places = places.into_iter().filter(|id| id != *around && !inside(id, around));
        let pairs = places.filter_map(|id| Some((h.inside(&id).ok()?, with.inside(&id).ok()?))).chain([(h.top(), with.top())]);
        // a place that holds one block alone is passed through, so one around the block may lead into it
        let holds_none_of_it = |b: &Block| b.holds.iter().all(|id| !id.starts_with("group:") && !inside(id, around));
        let outside = |blocks: &Blocks| blocks.of().is_empty() || blocks.blocks().iter().all(holds_none_of_it);
        for (a, b) in pairs.filter(|(a, b)| outside(a) && outside(b)) {
            let of_parts: &[&str] = if around.starts_with("part:") && !a.of().is_empty() { &["holds", "packages"] } else { &[] };
            let told = |blocks: &Blocks| without(data(&Outline::of(g, blocks)), &[&["next", "elsewhere"], of_parts].concat());
            met.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            same(told(&a), told(&b)).map_err(|why| TestCaseError::fail(format!("{name}, {holds:?}, inside `{}`: {why}", a.of())))?;
        }
        Ok(())
    });
    asked.unwrap_or_else(|why| panic!("{why}\n{}", common::drawn_with()));
    let (met, further) = (met.into_inner(), further.into_inner());
    assert!(met > 100 && further > 3, "there are places outside the block, and groups further out in it: {met}, {further}");
}

/// An opened group shows of its blocks what they show without it: each by the name it has beside the others, and between them the
/// uses that the code has.
#[test]
fn an_opened_group_shows_its_blocks_as_they_are() {
    let met = std::sync::atomic::AtomicUsize::new(0);
    let mut runner = common::draws(300 * common::times(), "a group of several blocks");
    let draw = (any::<Index>(), prop::collection::vec(any::<Index>(), 2..6));
    let asked = runner.run(&draw, |(program, names)| {
        let (name, g) = program.get(graphs());
        let (ids, code) = (nameable(g), Code::of(g));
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
        let grouping = Grouping { groups: vec![group("Runs", holds.iter().map(|id| id.to_string()))] };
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
    asked.unwrap_or_else(|why| panic!("{why}\n{}", common::drawn_with()));
    assert!(met.into_inner() > 40, "groups of several blocks are opened");
}

/// A folder is the place it is without a grouping: its blocks are of the code that lies in it and of no other, and all of that code
/// stands in them, but for what a group took from the block that the folder is. The outline says that, and says it of nothing it shows.
/// A folder whose block groups emptied shows what lies in it all the same.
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
                let said = o.without.iter().any(|t| apart.stands(&n.id).contains(&t.id));
                took.fetch_add(usize::from(lies && !inside), std::sync::atomic::Ordering::Relaxed);
                if lies != inside && !(lies && said) || inside && said {
                    return Err(format!("the folder {}: `{}` stands in `{home}` of {:?}", folder.display(), n.id, blocks));
                }
            }
            let lying = code.values().filter(|n| Path::new(&n.file).starts_with(folder));
            let shown = |n: &&Node| apart.home(&blocks, &n.id).is_some_and(|home| home != rest.name);
            if lying.clone().count() > 0 && !lying.into_iter().any(shown) {
                return Err(format!("the folder {} shows nothing that lies in it: {blocks:?}", folder.display()));
            }
        }
        Ok(())
    });
    let (groups, took) = (groups.into_inner(), took.into_inner());
    assert!(groups > 30 && took > 5, "folders hold groups, and groups take from folders: {groups}, {took}");
}

/// A group is told from a block of the code wherever it is said, by what someone put in it, and by no purpose; and a block that is not
/// the whole of what its name says is without what groups took from it, each named with a group it stands in now and that the block is
/// not in, or that names it beside the block. Each thing is named from where its group or its block stands. A block of the code of which
/// nothing is left is none.
#[test]
fn a_group_and_what_it_took_are_told() {
    let took = std::sync::atomic::AtomicUsize::new(0);
    on_drawn_groupings(300, |g, grouping| {
        let h = grouped(g, grouping);
        let apart = Grouped::of(g, grouping);
        let named: Vec<&str> = apart.groups.values().flatten().map(String::as_str).filter(|id| !id.starts_with("group:")).collect();
        let keeps: HashSet<&str> = g.dependences(true).iter().filter(|u| u.value().is_some()).map(|u| u.dst).collect();
        for blocks in asked(&h, g) {
            let o = Outline::of(g, &blocks);
            let (text, diagram) = (o.text(&Look::plain()), o.mermaid());
            for (i, near) in o.blocks.iter().flat_map(|b| &b.packages).enumerate() {
                let (said, group) = (format!("{} (a group)", near.name), near.holds.iter().all(|id| id.starts_with("group:")));
                // the text says the first twelve of them, the diagram the first five
                if near.group != group || group && !((i >= 12 || text.contains(&said)) && (i >= 5 || diagram.contains(&said))) {
                    return Err(format!("the rest does not say what {near:?} is:\n{text}"));
                }
            }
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
                // the block's part of the text, or its line where there are many, and its box in the diagram
                let brief = o.blocks.iter().filter(|b| !b.rest).count() > GLANCE;
                let head = |l: &&str| {
                    l.strip_prefix(if brief { "  " } else { "" })
                        .and_then(|l| l.strip_prefix(&b.name))
                        .is_some_and(|l| l.starts_with(if brief { "  " } else { " · " }) || l.is_empty())
                };
                let after = text.lines().skip_while(|l| brief && !l.starts_with("Each with ")).skip(1).skip_while(|l| !head(l));
                let part: Vec<&str> = if brief { after.take(1).collect() } else { after.take_while(|l| !l.is_empty()).collect() };
                let part = part.join("\n");
                let bx = diagram.lines().find(|l| l.contains(&format!("<b>{}</b>", b.name))).unwrap_or_default();
                // what a thing is called from where the block stands, or the group does
                let up = apart.up(&id);
                let from = if b.group { up.iter().find(|up| !up.starts_with("group:")).map_or("", String::as_str) } else { &id };
                let from = if from.starts_with("part:") { "" } else { from.trim_end_matches('$') };
                let called = |id: &str| -> String {
                    let (bare, own) = id.strip_suffix('$').map_or((id, ""), |own| (own, " itself"));
                    let below = if from.is_empty() { Some(bare) } else { bare.strip_prefix(&format!("{from}.")) };
                    let below = below.unwrap_or_else(|| bare.rsplit('.').next().unwrap_or(bare));
                    format!("{}{own}", below.strip_prefix("part:").unwrap_or(below))
                };
                let first =
                    |names: Vec<String>, before: &str| format!("{before}{}", names.iter().take(4).cloned().collect::<Vec<_>>().join(", "));
                let holding = |id: &String| id.strip_prefix("group:").map_or_else(|| called(id), |group| format!("{group} (a group)"));
                let group = first(b.holds.iter().map(holding).collect(), "a group: ");
                if b.group && !(part.contains(&group) && bx.contains(&group))
                    || !b.group && (part.contains("a group: ") || bx.contains("a group: "))
                {
                    return wrong(format!("is {}told as `{group}`: {bx} {part:?}", if b.group { "not " } else { "" }));
                }
                let code = if b.group { apart.names(&id) } else { vec![id.as_str()] };
                let was_in = |x: &str| code.iter().any(|h| apart.code.above(&[x]).contains(h));
                // of a package's module opened, its own code never held what is written beside it
                let opened = id.ends_with('$') && blocks.of() == id;
                let gone: BTreeSet<&str> = named.iter().copied().filter(|x| was_in(x) && !opened && !apart.up(x).contains(&id)).collect();
                let told: BTreeSet<&str> = b.without.iter().map(|t| t.id.as_str()).collect();
                if gone != told {
                    return wrong(format!("is without {gone:?}"));
                }
                for t in &b.without {
                    let group = format!("group:{}", t.group);
                    let beside = apart.holder(&t.id).as_ref() == Some(&group);
                    if !apart.up(&t.id).contains(&group) || (up.contains(&group) && !beside) || t.name != called(&t.id) {
                        return wrong(format!("is without {t:?}"));
                    }
                }
                if b.without.is_empty() {
                    continue;
                }
                took.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let taken = first(b.without.iter().map(|t| format!("{} (in {})", t.name, t.group)).collect(), "");
                if !part.contains(&taken) || !bx.contains(&format!("<br/>without {taken}")) {
                    return wrong(format!("does not say that it is without {taken}: {bx}"));
                }
                let stands = |n: &&Node| apart.home(&blocks, &n.id) == Some(&b.name);
                let used = o.lines.iter().any(|l| l.from == b.name || l.to == b.name);
                // a module that groups took nothing from is there, whatever it holds: a table does nothing
                let took = |m: &Node| gone.iter().any(|x| apart.code.above(&[x]).iter().any(|up| *up == m.id));
                let whole = |m: &&Node| m.kind == NodeKind::Module && !m.library && (blocks.tests() || !m.test) && stands(m) && !took(m);
                // a module keeps a constant as it holds a function, also where a test alone reads it
                let left = |n: &Node| does(n) || keeps.contains(n.id.as_str());
                if !used && !g.nodes.iter().any(|m| whole(&m)) && !g.own_code(blocks.tests()).into_values().filter(stands).any(left) {
                    return wrong("has nothing left in it".into());
                }
            }
        }
        Ok(())
    });
    assert!(took.into_inner() > 300, "groups take from blocks");
}

/// What a group is called is a name and no more, also where a block beside it has that name: what each block is for, what it offers and
/// does, and each line are what they are under a name nothing else has. And no two things an outline names go by one name, the packages of
/// the rest of the program among them. Asked with a group by the name of each block of a program, which holds the block beside it, and by
/// the whole id of a function shown with another of its last name.
#[test]
fn a_group_by_the_name_of_a_block_changes_nothing_but_names() {
    // of the program and of each place in it, but for the one called `name`, which means the group where that has the name
    let said = |g: &Graph, name: &str, called: &str, grouping: &Grouping| -> Vec<Value> {
        let h = grouped(g, grouping);
        let facts = |blocks: &Blocks| {
            let o = Outline::of(g, blocks);
            let rest = o.blocks.iter().flat_map(|b| &b.packages).map(|p| p.name.as_str());
            let names: Vec<&str> = o.blocks.iter().map(|b| b.name.as_str()).chain(rest).collect();
            assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len(), "a group {called}: two of one name in {names:?}");
            let holds: BTreeMap<&str, String> =
                o.blocks.iter().map(|b| (b.name.as_str(), b.holds.join(" ").replace(&format!("group:{called}"), "the group"))).collect();
            let block = |b: &atlas_engine::outline::Outlined| {
                let offers: BTreeSet<(&str, usize)> = b.interface.iter().map(|n| (n.id.as_str(), n.uses)).collect();
                json!([holds[b.name.as_str()], b.doc, b.open, b.entries, b.touches, offers])
            };
            let mut blocks: Vec<String> = o.blocks.iter().map(|b| block(b).to_string()).collect();
            blocks.extend(o.lines.iter().map(|l| json!([holds[l.from.as_str()], holds[l.to.as_str()], l.uses]).to_string()));
            blocks.sort();
            json!(blocks)
        };
        let ids: BTreeSet<String> = h.levels().iter().flat_map(|l| l.blocks().iter().flat_map(|b| b.holds.clone())).collect();
        let places = ids.iter().filter(|id| *id != name && !id.starts_with("group:")).filter_map(|id| h.inside(id).ok());
        let groups = grouping.groups.iter().filter_map(|group| h.inside(&format!("group:{}", group.name)).ok());
        [h.top()].into_iter().chain(places).chain(groups).map(|blocks| facts(&blocks)).collect()
    };
    let alike = |program: &str, g: &Graph, called: &str, grouping: &dyn Fn(&str) -> Grouping| {
        let (one, other) = (said(g, called, called, &grouping(called)), said(g, called, "Nothing else", &grouping("Nothing else")));
        let differs = one.iter().zip(&other).find(|(a, b)| a != b);
        assert!(one.len() == other.len() && differs.is_none(), "{program}, a group {called}: {differs:?}");
    };
    let twins = python(&[
        ("fit/__init__.py", "def run() -> int:\n    return 1\n"),
        ("deep/__init__.py", ""),
        ("deep/score.py", "def run() -> int:\n    return 2\n"),
        ("web/__init__.py", ""),
        ("web/page.py", "import fit\nfrom deep import score\n\n\ndef main() -> int:\n    return fit.run() + score.run()\n"),
    ]);
    let both = |called: &str| Grouping {
        groups: [one("Both", &["fit.run", "deep.score.run"]), one(called, &["web"])].into_iter().flat_map(|g| g.groups).collect(),
    };
    alike("two functions of one name", &twins, "fit.run", &both);
    let mut met = 0;
    for (program, g) in graphs() {
        let (h, several) = (Hierarchy::of(g), g.parts.len() > 1);
        let top = h.top();
        for (i, b) in top.blocks().iter().enumerate() {
            let Some(other) = top.blocks().iter().enumerate().find(|(j, _)| *j != i).map(|(_, other)| other) else { continue };
            let id = if several { format!("part:{}", other.name) } else { other.holds[0].clone() };
            alike(program, g, &b.name, &|called| one(called, &[&id]));
            met += 1;
        }
    }
    assert!(met > 50, "{met} blocks beside a group of their name");
}

/// No line that ends at a group has the colour of a warning, in the text or the diagram, whatever runs back: a grouping says nothing of
/// what depends on what. The link of a cycle of the code's own blocks has it, and the words are the same.
#[test]
fn no_line_of_a_group_warns() {
    let (warned, silent) = (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));
    on_drawn_groupings(300, |g, grouping| {
        for blocks in asked(&grouped(g, grouping), g) {
            let o = Outline::of(g, &blocks);
            let group = |name: &String| o.blocks.iter().any(|b| b.group && b.name == *name);
            let against = o.cycles.iter().flat_map(|c| &c.links).filter(|l| l.against);
            let (of_groups, of_code): (Vec<_>, Vec<_>) = against.partition(|l| group(&l.from) || group(&l.to));
            let ink = Look { ink: |ink, s| if ink == Ink::Ask { format!("!{s}") } else { s.to_string() }, width: None };
            let (text, diagram) = (o.text(&ink), o.mermaid());
            let shown = of_code.iter().filter(|l| text.contains(&format!("!{} → {} {}", l.from, l.to, l.uses))).count();
            if (text.matches('!').count(), diagram.matches("linkStyle").count()) != (shown, of_code.len()) || shown != of_code.len() {
                return Err(format!("inside `{}`: a line warns that is none of {of_code:?}:\n{text}\n{diagram}", blocks.of()));
            }
            warned.fetch_add(of_code.len(), std::sync::atomic::Ordering::Relaxed);
            silent.fetch_add(of_groups.len(), std::sync::atomic::Ordering::Relaxed);
        }
        Ok(())
    });
    let (warned, silent) = (warned.into_inner(), silent.into_inner());
    assert!(warned > 5 && silent > 5, "cycles of the code and of groups are drawn: {warned}, {silent}");
}

/// No group goes unmentioned: each is a block of the outline, the place it is of or one on the way there, or is named beside the blocks
/// with where it stands. The name that is given opens that block, of which the group is one; of a group of test code alone it opens the
/// group; and one is empty exactly where nothing stands in it. The way on and the way to a group are one word to a shell. A group that is to
/// stand outside a block that is around nothing it holds is said to.
#[test]
fn a_group_that_is_not_drawn_is_named_where_it_stands() {
    // what a shell takes for the word after `before`, as POSIX reads single quotes
    let word = |text: &str, before: &str| -> String {
        let (mut out, mut quoted, mut chars) = (String::new(), false, text.split_once(before).expect("it is said").1.chars());
        while let Some(c) = chars.next() {
            match c {
                '\'' => quoted = !quoted,
                '\\' if !quoted => out.extend(chars.next()),
                ' ' | '`' if !quoted => break,
                c => {
                    assert!(quoted || c.is_alphanumeric() || "_-./:@%+,".contains(c), "a shell reads `{c}` in {text}");
                    out.push(c)
                }
            }
        }
        out
    };
    let met = std::sync::Mutex::new(BTreeMap::<Away, usize>::new());
    on_drawn_groupings(300, |g, grouping| {
        let h = grouped(g, grouping);
        let apart = Grouped::of(g, grouping);
        let ends: HashSet<&str> = g.dependences(true).iter().filter(|u| u.src != u.dst).flat_map(|u| [u.src, u.dst]).collect();
        for blocks in asked(&h, g) {
            let o = Outline::of(g, &blocks);
            let (text, diagram) = (o.text(&Look::plain()), o.mermaid());
            let wrong = |what: String| Err(format!("inside `{}`: {what}:\n{:?}\n{text}", blocks.of(), o.elsewhere));
            let shown: BTreeSet<&str> =
                o.blocks.iter().filter(|b| b.group).map(|b| b.name.as_str()).chain(o.group.then_some(o.of.as_str())).collect();
            let named: Vec<&str> = o.elsewhere.iter().flat_map(|e| &e.groups).map(String::as_str).collect();
            for group in apart.groups.keys() {
                let name = &group["group:".len()..];
                let times = usize::from(shown.contains(name)) + named.iter().filter(|n| **n == name).count();
                if times != 1 {
                    return wrong(format!("`{name}` is told {times} times"));
                }
            }
            for (group, out) in apart.outside.iter().filter_map(|(group, out)| Some((group, out.as_ref()?))) {
                let around = apart.names(group).iter().any(|id| apart.code.above(&[id]).contains(&out.as_str()));
                let said = o.unknown.iter().any(|u| u.apart && u.group == group["group:".len()..] && u.id == *out);
                if said == around {
                    return wrong(format!("`{group}` is to stand outside `{out}`, which is around something of it: {around}"));
                }
            }
            for e in &o.elsewhere {
                *met.lock().unwrap().entry(e.why).or_default() += e.groups.len();
                let start = if e.why == Away::Empty { "Nothing is left of the group" } else { "The group" };
                let says = |l: &&str| {
                    let all = e.groups.iter().all(|group| l.contains(group.as_str()));
                    l.starts_with(start) && all && (e.of.is_empty() || l.contains("--of ") && word(l, "--of ") == e.of)
                };
                if text.lines().find(says).filter(|line| diagram.contains(&format!("%% {line}\n"))).is_none() {
                    return wrong(format!("{e:?} is not said"));
                }
                let ids: Vec<String> = e.groups.iter().map(|group| format!("group:{group}")).collect();
                let code = g.own_code(true);
                let holds = |id: &String, test: bool| {
                    let own = code
                        .values()
                        .filter(|n| (does(n) || ends.contains(n.id.as_str())) && test == atlas_engine::test_code(n, |id| g.node(id)));
                    own.filter(|n| apart.stands(&n.id).contains(id)).count()
                };
                let said = match e.why {
                    // its one block is the place, or holds it
                    Away::Opened => ids.iter().all(|id| blocks.blocks().iter().any(|b| b.holds.iter().any(|h| apart.up(h).contains(id)))),
                    Away::Empty => ids.iter().all(|id| holds(id, true) + holds(id, false) == 0),
                    Away::Test => ids.iter().all(|id| holds(id, true) > 0 && holds(id, false) == 0),
                    Away::There => ids.iter().all(|id| apart.places[id].clone().unwrap_or_default() == e.at),
                };
                if !said {
                    return wrong(format!("{e:?} is not so"));
                }
                let opened = match e.of.as_str() {
                    "" => continue,
                    of => h.inside(of).map_err(|why| format!("`{of}` opens nothing: {why}"))?,
                };
                let there = Outline::of(g, &opened);
                let is_there = |group: &String| {
                    there.blocks.iter().any(|b| b.group && b.name == *group) || there.of == *group || there.asked == *group
                };
                // a place that holds one block alone is passed through, and test code is no block beside other code
                let counts = |id: &String| holds(id, false) > 0 || opened.tests();
                if !e.groups.iter().zip(&ids).all(|(group, id)| is_there(group) || !opened.asked().is_empty() || !counts(id)) {
                    return wrong(format!("{e:?}: it shows {:?}", there.blocks.iter().map(|b| &b.name).collect::<Vec<_>>()));
                }
            }
            if let Some(next) = &o.next {
                if word(text.rsplit("\n\n").next().unwrap_or_default(), "--of ") != *next {
                    return wrong(format!("the way on is `{next}`"));
                }
            }
        }
        Ok(())
    });
    let met = met.into_inner().unwrap();
    assert!([Away::Empty, Away::Opened, Away::There, Away::Test].iter().all(|why| met.get(why).is_some_and(|n| *n > 0)), "{met:?}");
}

/// In another group a group stands only where it is written in it. What a group takes from a package that someone put in another group
/// stands beside that one; written inside the other it stands in the package.
#[test]
fn a_group_stands_in_another_where_it_is_written_in_it() {
    let g = post("python");
    let shown = |grouping: &str, of: Option<&str>| -> BTreeMap<String, Vec<String>> {
        let h = grouped(&g, &Grouping::read(grouping).expect("a grouping"));
        let o = Outline::of(&g, &of.map_or_else(|| h.top(), |of| h.inside(of).expect("a place")));
        let taken = |b: &atlas_engine::outline::Outlined| b.without.iter().map(|t| format!("{} in {}", t.name, t.group)).collect();
        o.blocks.iter().filter(|b| !b.rest).map(|b| (b.name.clone(), taken(b))).collect()
    };
    let is = |blocks: &[(&str, &[&str])]| -> BTreeMap<String, Vec<String>> {
        blocks.iter().map(|(name, taken)| (name.to_string(), taken.iter().map(|t| t.to_string()).collect())).collect()
    };
    let beside = r#"{"groups": [{"name": "Runs", "holds": ["tariff.table"]}, {"name": "Scoring", "holds": ["tariff"]}]}"#;
    assert_eq!(shown(beside, None), is(&[("Runs", &[]), ("Scoring", &["tariff.table in Runs"]), ("desk", &[]), ("parcels", &[])]));
    let inside = r#"{"groups": [{"name": "Work", "holds": ["desk", "parcels", {"name": "Reading", "holds": ["reader", "parcel"]}]}]}"#;
    assert_eq!(shown(inside, Some("Work")), is(&[("desk", &[]), ("parcels", &[])]));
    let alone = r#"{"groups": [{"name": "Work", "holds": ["desk", {"name": "Reading", "holds": ["reader", "parcel"]}]}]}"#;
    assert_eq!(shown(alone, Some("Work")), is(&[("Reading", &[]), ("desk", &[])]));
}

/// A group stands in the smallest block that holds all of its code, and further out where it is said to stand outside of that: beside the
/// block it leaves, as far as the group it is written in reaches; in a program of several parts beside the parts, and in one of one part no
/// further than that. A block that is not around it says nothing, and one the program does not have is named beside the outline.
#[test]
fn a_group_stands_outside_the_block_it_leaves() {
    let parts = &graphs().iter().find(|(name, _)| name == "parts/python/clean").expect("a program of two parts").1;
    let post = post("python");
    let at = |g: &Graph, holds: &str, outside: &str| -> Vec<String> {
        let text = format!(r#"{{"groups": [{{"name": "Runs", "holds": [{holds}], "outside": "{outside}"}}]}}"#);
        let h = grouped(g, &Grouping::read(&text).expect("a grouping"));
        let shown = |level: &Blocks| level.blocks().iter().map(|b| b.name.clone()).collect::<Vec<_>>();
        let levels = [h.levels(), vec![h.top()]].concat();
        shown(levels.iter().find(|level| level.blocks().iter().any(|b| b.name == "Runs")).expect("the group is in a level"))
    };
    let table = r#""tariff.table""#;
    for (outside, beside) in [
        ("desk", ["Runs", "limits"].as_slice()),
        ("tariff", &["Runs", "desk", "parcels", "tariff"]),
        // the picture passes through the one package of the program, so outside that a group stands where its blocks do
        ("post", &["Runs", "desk", "parcels", "tariff"]),
        ("part:post", &["Runs", "desk", "parcels", "tariff"]),
    ] {
        let is = at(&post, table, outside);
        assert_eq!(is.iter().map(String::as_str).collect::<BTreeSet<_>>(), beside.iter().copied().collect(), "outside `{outside}`");
    }
    assert_eq!(at(parts, r#""billing.main.read""#, "part:billing"), ["billing", "orders", "Runs"], "beside the parts");
    // the one part of a program is all of it, and nothing stands around a group that holds that
    for outside in ["", r#", "outside": "tariff""#] {
        let all = format!(r#"{{"groups": [{{"name": "All", "holds": ["part:post"]{outside}}}]}}"#);
        let top = grouped(&post, &Grouping::read(&all).expect("a grouping")).top();
        assert!(top.blocks().iter().map(|b| b.name.as_str()).eq(["desk", "parcels", "tariff"]), "{top:?}");
    }
    let within = r#"{"groups": [{"name": "Work", "holds": ["tariff", {"name": "In", "holds": ["tariff.table"], "outside": "tariff"}]}]}"#;
    let within = grouped(&post, &Grouping::read(within).expect("a grouping"));
    let work = within.inside("Work").expect("a block");
    let work: BTreeSet<&str> = work.blocks().iter().map(|b| b.name.as_str()).collect();
    assert_eq!(work, ["In", "tariff"].into(), "in the group it is written in");
    let gone = r#"{"groups": [{"name": "Runs", "holds": ["desk"], "outside": "ledger"}]}"#;
    let gone = Outline::of(&post, &grouped(&post, &Grouping::read(gone).expect("a grouping")).top());
    assert!(gone.text(&Look::plain()).contains("No block, class or function goes by `ledger`, which the group Runs names."));
    // a part and its package go by one name, and which of the two a group stands in is said
    let ends = common::ends_alike();
    let stands = |outside: &str| {
        let text = format!(r#"{{"groups": [{{"name": "Runs", "holds": ["shop.web.page"]{outside}}}]}}"#);
        let h = grouped(&ends, &Grouping::read(&text).expect("a grouping"));
        Outline::of(&ends, &h.inside("part:web").expect("a part")).text(&Look::plain())
    };
    assert!(stands("").contains("in `shop.web`"), "{}", stands(""));
    let further = stands(r#", "outside": "shop""#);
    assert!(further.contains("in the part `shop`") && !further.contains("in `shop`"), "{further}");
}

/// An outline without the tests is that of the program as if they were not written. The tests of a package stand in the module they test, or
/// in the package's own module, which is then no block of the program: asked for by its name it shows the tests, and a group that holds
/// nothing else is a group of test code, told as one. A module that keeps a table is a block, also where a test is all that reads it.
#[test]
fn a_module_of_tests_alone_is_test_code() {
    let p = common::pair("outline/checked");
    let own = "post.tariff$";
    for g in [&p.clean, &p.shortcut] {
        let tariff = Hierarchy::of(g).inside("post.tariff").expect("a package");
        assert!(tariff.blocks().iter().map(|b| b.name.as_str()).eq(["rate", "weight", "zones"]), "the program is the same: {tariff:?}");
    }
    assert!(Hierarchy::of(&p.clean).inside(own).is_err(), "the tests stand with what they test");
    assert!(Hierarchy::of(&p.shortcut).inside(own).is_ok_and(|tests| tests.tests()), "and here in a module of their own");
    let h = grouped(&p.shortcut, &one("Own", &[own]));
    let away = Outline::of(&p.shortcut, &h.top()).elsewhere;
    assert!(away.iter().any(|e| e.why == Away::Test && e.groups == ["Own"]), "{away:?}");
}

// ---------- what a group can name ----------

/// The post office in `language`, the clean side of the pair `outline`.
fn post(language: &str) -> Graph {
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/outline").join(language).join("clean");
    analyze(&at, &Options::default()).expect("reads the post office")
}

fn one(name: &str, holds: &[&str]) -> Grouping {
    Grouping { groups: vec![group(name, holds.iter().map(|id| id.to_string()))] }
}

/// What an outline gives an id of, a group can hold by that id: each block of each level and of each module opened, and of the names of an
/// interface each class, each function and each module. A method and a constant stay with what holds them, and are refused with its name.
#[test]
fn an_id_an_outline_gives_is_one_a_group_can_hold() {
    let (mut held, mut stays) = (0, 0);
    for (name, g) in graphs() {
        let h = Hierarchy::of(g);
        let mut ids: BTreeMap<String, bool> = BTreeMap::new();
        let levels = h.levels();
        let opened = levels.iter().flat_map(|l| l.blocks()).filter_map(|b| h.inside(&b.holds[0]).ok());
        // of code that is no test's, as the levels are
        for level in opened.filter(|inside| !inside.tests()).chain(h.levels()) {
            let o = Outline::of(g, &level);
            for b in o.blocks.iter().filter(|b| !b.rest) {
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

/// A refusal is words that someone reads or an agent gets, and no text laid out in lines: of a method that many classes have it names the
/// first and says how many more, with a plain space between them.
#[test]
fn a_refusal_is_plain_words() {
    let classes: String = (0..8).map(|i| format!("class Shop{i}:\n    def sell(self) -> int:\n        return {i}\n\n\n")).collect();
    let g = python(&[("pack/__init__.py", ""), ("pack/shops.py", &classes)]);
    let Err(why) = Hierarchy::grouped(&g, &one("Runs", &["sell"])) else { panic!("a method stays with its class") };
    assert!(why.contains("Shop0`") && why.contains(", + 3, and stays with its class"), "{why}");
    assert!(why.chars().all(|c| !c.is_whitespace() || c == ' '), "{why:?}");
}

/// A name an outline prints is understood where it is of one block alone, in each language alike. One the program does not have, or has
/// several blocks of, is named beside the outline with its group, and the rest is drawn.
#[test]
fn a_name_is_understood_where_it_is_of_one_block() {
    let table = ("table itself", "post.tariff.table$");
    for (language, own) in [("python", table), ("rust", table), ("typescript", ("counter itself", "post.desk.counter$"))] {
        let g = post(language);
        let holds = |name: &str| -> Vec<String> {
            let h = grouped(&g, &one("Runs", &[name]));
            let level = h.levels().into_iter().find(|l| l.of() == "Runs").expect("the group has a level");
            level.blocks().iter().flat_map(|b| b.holds.clone()).collect()
        };
        for (name, id) in [
            ("tariff", "post.tariff"),
            ("tariff.table", "post.tariff.table"),
            own,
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
        (r#"{"groups": [{"name": "the rest", "holds": ["desk"]}]}"#, &["the rest"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["ledger"]}]}"#, &["Nothing is left", "ledger", "Runs"]),
        (r#"{"groups": []}"#, &["Nothing is left"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["desk"], "colour": "red"}]}"#, &["Runs", "`colour`"]),
        (r#"{"groups": [{"name": "Runs", "holds": [{"name": "In", "holds": ["desk"], "colour": "red"}]}]}"#, &["In", "`colour`"]),
        (r#"{"groups": [], "colour": "red"}"#, &["`colour`"]),
        (r#"{"groups": [{"name": "Runs"}]}"#, &["Runs", "`holds`"]),
        (r#"{"groups": [{"name": "Runs", "holds": [7]}]}"#, &["Runs", "7"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["desk"], "outside": 7}]}"#, &["Runs", "`outside`", "7"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["desk"], "outside": " "}]}"#, &["Runs", "`outside`"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["desk"], "outside": "Tariff.price"}]}"#, &["Runs", "outside", "method"]),
        (r#"{"groups": [{"name": "Runs", "holds": ["desk"]}"#, &["JSON", "line 1"]),
    ] {
        let why = refused(text);
        assert!(says.iter().all(|word| why.contains(word)), "{text}: {why}");
    }
}

/// A constant that no module imports is refused as one, and a name that methods of several classes have, or constants of several modules,
/// says so of the name: neither is told to be one of them.
#[test]
fn a_name_that_stays_is_refused_as_what_it_is() {
    let g = values();
    let refused = |name: &str| Hierarchy::grouped(&g, &one("Runs", &[name])).err().unwrap_or_else(|| panic!("`{name}` stays"));
    for name in ["pack.base.ROWS", "ROWS"] {
        let why = refused(name);
        assert!(["constant", "`pack.base`"].iter().all(|word| why.contains(word)), "{why}");
    }
    let why = refused("told");
    assert!(["method", "`pack.base.Bad`", "`pack.base.Shape`", "Name the class"].iter().all(|word| why.contains(word)), "{why}");
}

/// Of several blocks of one name the one that stands furthest out is meant, in a grouping and as the place, where there is one.
#[test]
fn a_name_means_the_outermost_of_its_blocks() {
    let file = |path: &str, text: &str| (path.to_string(), text.to_string());
    let modules = ["study/study", "web/page", "shop/page"].map(|at| file(&format!("pack/{at}.py"), "def run() -> int:\n    return 1\n"));
    let packages = ["", "study/", "web/", "shop/"].map(|at| file(&format!("pack/{at}__init__.py"), ""));
    let g = written(&manifest("python").into_iter().chain(modules).chain(packages).collect());
    let o = Outline::of(&g, &grouped(&g, &one("Runs", &["study", "page"])).top());
    assert!(o.blocks.iter().any(|b| b.name == "Runs" && b.holds == ["pack.study"]), "{:?}", o.blocks);
    assert_eq!(o.unknown.iter().map(|u| (u.id.as_str(), u.several.len())).collect::<Vec<_>>(), [("page", 2)]);
    let h = Hierarchy::of(&g);
    assert_eq!(h.inside("study"), h.inside("pack.study"));
    assert!(h.inside("page").expect_err("two blocks").contains("pack.shop.page"));
    // what a package writes in its own module is a name of the package, and stands further out than what a module of it writes
    for language in ["python", "rust", "typescript"] {
        let g = twice(language);
        let h = grouped(&g, &one("Runs", &["Config"]));
        let level = h.levels().into_iter().find(|l| l.of() == "Runs").expect("the group has a level");
        assert_eq!(level.blocks().iter().flat_map(|b| b.holds.clone()).collect::<Vec<_>>(), ["pack.Config"], "{language}");
        // of two that stand as far out none is meant, and it is said that they are two
        let why = Hierarchy::grouped(&g, &one("Runs", &["load"])).err().expect("two functions go by the name");
        assert!(
            ["`load`", "Runs", "2 of them", "pack.web.load", "pack.shop.load"].iter().all(|word| why.contains(word)),
            "{language}: {why}"
        );
        assert!(!why.contains("No block"), "{language}: {why}");
    }
}

/// A package that writes a class in its own module, with two modules that each write a class of that name and a function of one other.
fn twice(language: &str) -> Graph {
    let (own, module, at): (&str, &str, [&str; 3]) = match language {
        "python" => (
            "class Config:\n    def told(self) -> int:\n        return 1\n",
            "class Config:\n    def told(self) -> int:\n        return 2\n\n\ndef load() -> Config:\n    return Config()\n",
            ["pack/__init__.py", "pack/web.py", "pack/shop.py"],
        ),
        "rust" => (
            "pub mod shop;\npub mod web;\n\npub struct Config;\n\nimpl Config {\n    pub fn told(&self) -> i32 {\n        1\n    }\n}\n",
            "pub struct Config;\n\nimpl Config {\n    pub fn told(&self) -> i32 {\n        2\n    }\n}\n\npub fn load() -> Config {\n    Config\n}\n",
            ["src/lib.rs", "src/web.rs", "src/shop.rs"],
        ),
        _ => (
            "export class Config {\n  told(): number {\n    return 1;\n  }\n}\n",
            "export class Config {\n  told(): number {\n    return 2;\n  }\n}\n\nexport function load(): Config {\n  return new Config();\n}\n",
            ["src/index.ts", "src/web.ts", "src/shop.ts"],
        ),
    };
    let files = at.map(|file| (file.to_string(), if file == at[0] { own } else { module }.to_string()));
    written(&manifest(language).into_iter().chain(files).collect())
}

// ---------- a proposal, and the code that carries it out ----------

/// A program drawn by its definitions, each a function or a class in one of its modules, with what it runs of the others, what it reads of
/// them and of the constants the modules keep, and whether it writes a file; and where some of them are to stand. A constant stays with
/// its module, also one that every definition leaves.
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
    /// The definitions it reads as a value, and the constants, each by its module.
    reads: BTreeSet<usize>,
    constants: BTreeSet<usize>,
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
    /// to stand there; in a package that something comes to from another, in a group of the package's name that holds the package.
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
            let path = self.path(module);
            let group = group(&path[path.len() - 1], [self.id(module)].into_iter().chain(ids));
            if !self.packages || !self.entered().contains(&path[0]) {
                groups.push(group);
            } else {
                let package = path[0].clone();
                let held = packages.entry(package.clone()).or_insert_with(|| vec![Held::Code(format!("pack.{package}"))]);
                held.push(Held::Group(group));
            }
        }
        groups.extend(packages.into_iter().map(|(name, holds)| Group { holds, ..group(&name, []) }));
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
        let kept: BTreeSet<usize> = self.defs.iter().flat_map(|d| d.constants.iter().copied()).collect();
        let modules: BTreeSet<usize> = at.iter().chain(&kept).copied().collect();
        for &module in &modules {
            let here = |d: &&usize| at[**d] == module;
            let defs: Vec<usize> = (0..at.len()).collect();
            let mut asks: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
            for def in defs.iter().filter(here).map(|d| &self.defs[*d]) {
                let used = def.uses.iter().chain(&def.reads).map(|u| (at[*u], self.defs[*u].name(*u)));
                for (from, name) in used.chain(def.constants.iter().map(|m| (*m, format!("K{m}")))).filter(|(from, _)| *from != module) {
                    asks.entry(from).or_default().insert(name);
                }
            }
            let imports: String = asks.iter().map(|(from, names)| self.import(language, module, *from, names)).collect();
            let body: Vec<String> = defs.iter().filter(here).map(|&d| self.definition(language, d)).collect();
            let writes = defs.iter().filter(here).any(|d| self.defs[*d].writes);
            let (file, disk) = match language {
                "python" => (format!("pack/{}.py", self.path(module).join("/")), "from pathlib import Path\n"),
                "rust" => (format!("src/{}.rs", self.path(module).join("/")), "use std::fs;\n"),
                _ => (format!("src/{}.ts", self.path(module).join("/")), "import { writeFileSync } from \"node:fs\";\n"),
            };
            let constant = match language {
                _ if !kept.contains(&module) => String::new(),
                "python" => format!("K{module} = 3\n\n"),
                "rust" => format!("pub const K{module}: i32 = 3;\n\n"),
                _ => format!("export const K{module} = 3;\n\n"),
            };
            write(&file, format!("{}{imports}\n{constant}{}", if writes { disk } else { "" }, body.join("\n")));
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

    /// The definition `d`: it runs each it uses, a class by building a value and running its method, and reads the others by their names.
    fn definition(&self, language: &str, d: usize) -> String {
        let def = &self.defs[d];
        let name = def.name(d);
        let runs = def.uses.iter().map(|&u| match (self.defs[u].class, language) {
            (false, _) => format!(" + f{u}(x)"),
            (true, "python") => format!(" + C{u}(x).run{u}(x)"),
            (true, "rust") => format!(" + C{u}::new(x).run{u}(x)"),
            (true, _) => format!(" + new C{u}(x).run{u}(x)"),
        });
        let reads = def.reads.iter().map(|&u| match (self.defs[u].name(u), language) {
            (of, "python") => format!(" + len([{of}])"),
            (of, "rust") if self.defs[u].class => format!(" + std::mem::size_of::<{of}>() as i32"),
            (of, "rust") => format!(" + [{of}].len() as i32"),
            (of, _) => format!(" + [{of}].length"),
        });
        let runs: String = runs.chain(reads).chain(def.constants.iter().map(|m| format!(" + K{m}"))).collect();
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
    let some = |of: usize, most: usize| prop::collection::btree_set(0..of, 0..most);
    let def = (any::<bool>(), prop::bool::weighted(0.3), 0..MODULES, some(8, 4), some(8, 2), some(MODULES, 2));
    let moves = prop::collection::vec((0..8usize, 0..MODULES), 1..4);
    (prop::collection::vec(def, 3..8), any::<bool>(), moves).prop_map(|(defs, packages, moves)| {
        let many = defs.len();
        let of = |(i, (class, writes, module, uses, reads, constants))| {
            let others = |of: BTreeSet<usize>| of.into_iter().map(|u| u % many).filter(|u| *u != i).collect();
            Def { class, writes, module, uses: others(uses), reads: others(reads), constants }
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
    let mut runner = common::draws(48 * common::times(), "a proposal");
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
    asked.unwrap_or_else(|why| panic!("{why}\n{}", common::drawn_with()));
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
