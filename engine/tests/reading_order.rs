//! A function's own facts are a function of its body and of what settles them, never of the order in which the bodies
//! beside it are read (#341). Two readings that differ only in what is read besides a function give that function the
//! same facts, the names of the values no name holds among them (`#0`: one call's result handed straight to the call
//! around it, `size(parse(text))`, named by the step that makes it). A function is changed when its own arrow differs
//! (`docs/reference/mathematics.md`, "Yoneda: what changed"), and what is read beside it is no part of that arrow. Each
//! law reads one program twice in one directory and compares the functions both readings hold as the graph's JSON
//! writes them.
//!
//! The graph itself is a function of what the modules hold, never of the order they are read in (#391): modules are read in
//! the order of their names, so a program whose modules trade names is read in another order, and its graph is the first
//! one's with those names traded. That law is asked of programs `proptest` draws, written in Python and in TypeScript
//! (`Drawn`).
//!
//! The program of the other laws is the package `shop`, with the library `tally` where its environment keeps it (`site-packages`, as
//! `tests/fixture-lib`): `shop.orders` makes values no name holds and calls into `tally.count`, which calls into
//! `tally.rows`, a module only the library calls.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use atlas_engine::principles::check;
use atlas_engine::{analyze, model, EdgeKind, Graph, NodeKind, Options};
use proptest::prelude::*;

const PROJECT: &str =
    "[project]\nname = \"shop\"\nversion = \"0.1.0\"\nrequires-python = \">=3.12\"\n\n[tool.ty.environment]\nextra-paths = [\"site-packages\"]\n";

const ORDERS: &str = r#"from pathlib import Path

from tally.count import standard, total


class Order:
    def __init__(self, text: str) -> None:
        self.text = text


def parse(text: str) -> Order:
    return Order(text.strip())


def size(order: Order) -> int:
    return len(order.text)


def report(path: Path) -> None:
    print(size(parse(path.read_text())))


def tallied(path: Path) -> int:
    standard()
    return total(path)
"#;

const COUNT: &str = r#"from pathlib import Path

from tally.rows import clean, split


def total(path: Path) -> int:
    return len(split(clean(path.read_text())))


class Pipeline:
    def __init__(self) -> None:
        self.steps: list[str] = []

    def add(self, step: str) -> "Pipeline":
        self.steps.append(step)
        return self


def standard() -> Pipeline:
    return Pipeline().add("double").add("halve")
"#;

const ROWS: &str = r#"def clean(text: str) -> str:
    return text.strip()


def split(text: str) -> list[str]:
    return [line for line in text.splitlines() if line]
"#;

/// Functions the program does without, each making values no name holds, for a module read before `shop.orders` and
/// one read after it, whichever order the reader takes.
const AUDIT: (&str, &str) = (
    "def audit(text: str) -> str:\n    return text.upper()\n",
    "\n\ndef shout(text: str) -> int:\n    return len(audit(audit(text.strip())))\n",
);
const ZONES: (&str, &str) = (
    "def zone(text: str) -> str:\n    return text.lower()\n",
    "\n\ndef whisper(text: str) -> int:\n    return len(zone(zone(text.strip())))\n",
);

/// The program `shop`, written to a directory of its own named after `name`, which the caller removes.
fn shop(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atlas-reading-order-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let files = [
        ("pyproject.toml", PROJECT),
        ("src/shop/__init__.py", ""),
        ("src/shop/orders.py", ORDERS),
        ("src/shop/audit.py", AUDIT.0),
        ("src/shop/zones.py", ZONES.0),
        ("site-packages/tally/__init__.py", ""),
        ("site-packages/tally/count.py", COUNT),
        ("site-packages/tally/rows.py", ROWS),
    ];
    for (file, text) in files {
        write(&dir.join(file), text);
    }
    dir
}

fn write(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn read(dir: &Path, libraries: usize) -> Graph {
    analyze(dir, &Options { libraries, ..Options::default() }).expect("the program parses")
}

/// The facts of every node under `module` that `g` holds, by id, as the graph's JSON writes them.
fn facts(g: &Graph, module: &str) -> BTreeMap<String, serde_json::Value> {
    g.nodes
        .iter()
        .filter(|n| n.id.strip_prefix(module).is_some_and(|rest| rest.starts_with('.')))
        .map(|n| (n.id.clone(), serde_json::to_value(n).unwrap()))
        .collect()
}

/// How many names of values no name holds a node's facts write (`#0`), so that a law is never asked of functions
/// without one.
fn unnamed(fact: &serde_json::Value) -> usize {
    match fact {
        serde_json::Value::Array(xs) => xs.iter().map(unnamed).sum(),
        serde_json::Value::Object(m) => {
            let own = m.get("name").and_then(|n| n.as_str()).is_some_and(|n| n.starts_with('#'));
            usize::from(own) + m.values().map(unnamed).sum::<usize>()
        }
        _ => 0,
    }
}

/// A function added to two other modules of the program, one read before `shop.orders` and one after it, changes no
/// fact of a function of `shop.orders`: not the names of the values its steps hand on by no name.
#[test]
fn a_function_added_to_another_module_renames_no_value() {
    let dir = shop("added");
    let before = read(&dir, 1);
    for (file, (_, more)) in [("src/shop/audit.py", AUDIT), ("src/shop/zones.py", ZONES)] {
        let file = dir.join(file);
        let text = std::fs::read_to_string(&file).unwrap();
        write(&file, &format!("{text}{more}"));
    }
    let after = read(&dir, 1);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(before.node("shop.audit.shout").is_none() && after.node("shop.audit.shout").is_some(), "the second reading reads more");
    let (was, is) = (facts(&before, "shop.orders"), facts(&after, "shop.orders"));
    assert!(was.values().map(unnamed).sum::<usize>() > 0, "shop.orders makes values no name holds: {was:#?}");
    for (id, fact) in &was {
        assert_eq!(Some(fact), is.get(id), "{id} is the same function in both readings");
    }
}

/// Reading a library one round deeper (`tally.rows`, which only the library calls) changes no fact of a function both
/// readings keep and whose body that round does not settle: every one but `tally.count.total`, whose calls go into
/// `tally.rows`. Among them is `standard`, read after `total` and handing on values no name holds.
#[test]
fn a_library_read_deeper_renames_no_value_of_a_function_it_keeps() {
    let dir = shop("deeper");
    let (shallow, deep) = (read(&dir, 1), read(&dir, 2));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(shallow.node("tally.rows.clean").is_none() && deep.node("tally.rows.clean").is_some(), "the second reading reads more");
    let kept = |g: &Graph| {
        let mut out = facts(g, "shop.orders");
        out.extend(facts(g, "tally.count").into_iter().filter(|(id, _)| id != "tally.count.total"));
        out
    };
    let (was, is) = (kept(&shallow), kept(&deep));
    let standard = was.get("tally.count.standard").expect("the program keeps standard");
    assert!(unnamed(standard) > 0, "standard makes values no name holds: {standard:#}");
    for (id, fact) in &was {
        assert_eq!(Some(fact), is.get(id), "{id} is the same function in both readings");
    }
}

/// A type as a signature writes it: one type, a union of types in the order it writes them, or a name given to a union.
#[derive(Clone, Debug)]
enum Said {
    One(usize),
    Union(Vec<usize>),
    Named(usize),
}

/// A program of the four modules `MODULES` in the package `flat`: types, names given to unions of them, and functions
/// whose signatures say them, each in a module. A module imports what it writes of another and nothing else. No two names
/// are given to one union: which of the two a union written in place is, the code does not say.
#[derive(Clone, Debug)]
struct Drawn {
    types: Vec<usize>,
    names: Vec<(usize, Vec<usize>)>,
    functions: Vec<(usize, Vec<Said>, Said)>,
}

const MODULES: [&str; 4] = ["north", "east", "south", "west"];

/// How a language with a union a signature writes in place writes a program of `Drawn`: the files beside its modules, the
/// file of a module, and each form in it.
struct Syntax {
    language: &'static str,
    beside: &'static [(&'static str, &'static str)],
    file: fn(&str) -> String,
    /// The name `.1` of the module `.0`.
    imports: fn(&str, &str) -> String,
    class: fn(usize) -> String,
    /// The name given to a union.
    names: fn(usize, &str) -> String,
    /// A function, what it takes and what it gives.
    function: fn(usize, &str, &str) -> String,
}

const LANGUAGES: [Syntax; 2] = [
    Syntax {
        language: "python",
        beside: &[
            ("pyproject.toml", "[project]\nname = \"flat\"\nversion = \"0.1.0\"\nrequires-python = \">=3.12\"\n"),
            ("src/flat/__init__.py", ""),
        ],
        file: |module| format!("src/flat/{module}.py"),
        imports: |module, name| format!("from flat.{module} import {name}\n"),
        class: |t| format!("class T{t}:\n    pass\n"),
        names: |a, union| format!("A{a} = {union}\n"),
        function: |f, takes, gives| format!("def f{f}({takes}) -> {gives}:\n    raise NotImplementedError\n"),
    },
    Syntax {
        language: "typescript",
        beside: &[(
            "package.json",
            "{\n  \"name\": \"flat\",\n  \"version\": \"0.1.0\",\n  \"private\": true,\n  \"type\": \"module\"\n}\n",
        )],
        file: |module| format!("src/{module}.ts"),
        imports: |module, name| format!("import type {{ {name} }} from \"./{module}.js\";\n"),
        class: |t| format!("export class T{t} {{\n  readonly t{t} = {t};\n}}\n"),
        names: |a, union| format!("export type A{a} = {union};\n"),
        function: |f, takes, gives| format!("export function f{f}({takes}): {gives} {{\n  throw new Error();\n}}\n"),
    },
];

/// A union of two or three of `types` types, written in some order.
fn union(types: usize) -> impl Strategy<Value = Vec<usize>> {
    proptest::sample::subsequence((0..types).collect::<Vec<_>>(), 2..=3).prop_shuffle()
}

fn drawn() -> impl Strategy<Value = Drawn> {
    let types = proptest::collection::vec(0..MODULES.len(), 3..7);
    let named = types.prop_flat_map(|types| {
        let names = proptest::collection::vec((0..MODULES.len(), union(types.len())), 0..3);
        (Just(types), names)
    });
    named.prop_flat_map(|(types, mut names)| {
        let mut seen = BTreeSet::new();
        names.retain(|(_, u)| seen.insert(u.iter().copied().collect::<BTreeSet<_>>()));
        let (n, k) = (types.len(), names.len());
        let said = move || {
            let name = if k > 0 { (0..k).prop_map(Said::Named).boxed() } else { (0..n).prop_map(Said::One).boxed() };
            prop_oneof![2 => (0..n).prop_map(Said::One), 4 => union(n).prop_map(Said::Union), 1 => name]
        };
        let functions = proptest::collection::vec((0..MODULES.len(), proptest::collection::vec(said(), 0..3), said()), 1..7);
        (Just(types), Just(names), functions).prop_map(|(types, names, functions)| Drawn { types, names, functions })
    })
}

impl Drawn {
    /// The modules each module names something of: the module of each type and of each name its text writes.
    fn names_of(&self, module: usize) -> BTreeSet<(usize, String)> {
        let mut out = BTreeSet::new();
        let union = |ts: &[usize]| ts.iter().map(|t| (self.types[*t], format!("T{t}"))).collect::<Vec<_>>();
        for (_, ts) in self.names.iter().filter(|(m, _)| *m == module) {
            out.extend(union(ts));
        }
        for (_, takes, gives) in self.functions.iter().filter(|(m, _, _)| *m == module) {
            for said in takes.iter().chain([gives]) {
                match said {
                    Said::One(t) => out.extend(union(&[*t])),
                    Said::Union(ts) => out.extend(union(ts)),
                    Said::Named(a) => out.extend([(self.names[*a].0, format!("A{a}"))]),
                }
            }
        }
        out.retain(|(m, _)| *m != module);
        out
    }

    /// The text of `module` as `write` writes it, the modules called `called`. What it imports stands in the order of the
    /// names it imports, so that a module's text keeps its lines whatever the others are called.
    fn text(&self, write: &Syntax, module: usize, called: &[&str; 4]) -> String {
        let union = |ts: &[usize]| ts.iter().map(|t| format!("T{t}")).collect::<Vec<_>>().join(" | ");
        let said = |s: &Said| match s {
            Said::One(t) => format!("T{t}"),
            Said::Union(ts) => union(ts),
            Said::Named(a) => format!("A{a}"),
        };
        let mut imports: Vec<(String, usize)> = self.names_of(module).into_iter().map(|(m, name)| (name, m)).collect();
        imports.sort();
        let mut out: String = imports.iter().map(|(name, m)| (write.imports)(called[*m], name)).collect();
        for (t, _) in self.types.iter().enumerate().filter(|(_, m)| **m == module) {
            out += &(write.class)(t);
        }
        for (a, (_, ts)) in self.names.iter().enumerate().filter(|(_, (m, _))| *m == module) {
            out += &(write.names)(a, &union(ts));
        }
        for (f, (_, takes, gives)) in self.functions.iter().enumerate().filter(|(_, (m, _, _))| *m == module) {
            let takes = takes.iter().enumerate().map(|(i, s)| format!("p{i}: {}", said(s))).collect::<Vec<_>>().join(", ");
            out += &(write.function)(f, &takes, &said(gives));
        }
        out
    }

    /// What Atlas reads of the program as `syntax` writes it, the modules called `called`.
    fn read(&self, syntax: &Syntax, called: &[&str; 4]) -> Graph {
        static READ: AtomicUsize = AtomicUsize::new(0);
        let nth = READ.fetch_add(1, Ordering::Relaxed);
        let top = std::env::temp_dir().join(format!("atlas-reading-order-drawn-{}-{nth}", std::process::id()));
        let dir = top.join("flat");
        for (file, text) in syntax.beside {
            write(&dir.join(file), text);
        }
        for (m, name) in called.iter().enumerate() {
            write(&dir.join((syntax.file)(name)), &self.text(syntax, m, called));
        }
        let g = read(&dir, 0);
        let _ = std::fs::remove_dir_all(&top);
        g
    }
}

/// What a graph says, in no order: its nodes by id, but for the file each stands in and a module's own name, which say
/// what the module is called, and a written sum's name as the set of its variants' (the modules' names order those of two
/// modules); and its edges.
fn says(g: &Graph) -> (BTreeMap<String, serde_json::Value>, BTreeSet<(String, String, EdgeKind, Option<String>)>) {
    let node = |n: &model::Node| {
        let mut n = n.clone();
        n.file.clear();
        if n.kind == NodeKind::Module {
            n.name.clear();
        }
        if model::sum::is(&n.id) {
            let names: BTreeSet<&str> = n.name.split(" | ").collect();
            n.name = names.into_iter().collect::<Vec<_>>().join(" | ");
        }
        (n.id.clone(), serde_json::to_value(&n).unwrap())
    };
    (g.nodes.iter().map(node).collect(), g.edges.iter().map(|e| (e.src.clone(), e.dst.clone(), e.kind, e.via.clone())).collect())
}

/// What each module reaches by naming what others hold, and so on through them.
fn reaches(p: &Drawn) -> Vec<BTreeSet<usize>> {
    let direct: Vec<BTreeSet<usize>> = (0..MODULES.len()).map(|m| p.names_of(m).into_iter().map(|(m, _)| m).collect()).collect();
    let mut out = direct.clone();
    for _ in 0..MODULES.len() {
        out = out.iter().map(|r| r.iter().copied().chain(r.iter().flat_map(|m| direct[*m].iter().copied())).collect()).collect();
    }
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// The order in which a program's modules are read is no part of its graph: the program whose modules trade names is
    /// read in another order, and its graph is the first one's with those names traded.
    #[test]
    fn a_program_read_in_another_order_is_the_same_graph(p in drawn(), called in Just(MODULES).prop_shuffle()) {
        for syntax in &LANGUAGES {
            let (mut one, other) = (p.read(syntax, &MODULES), p.read(syntax, &called));
            one.rename(&|id| {
                let mut parts: Vec<&str> = id.split('.').collect();
                if let Some(m) = parts.get(1).and_then(|m| MODULES.iter().position(|x| x == m)) {
                    parts[1] = called[m];
                }
                parts.join(".")
            });
            let ((nodes, edges), (others, other_edges)) = (says(&one), says(&other));
            prop_assert_eq!(nodes, others, "{}", syntax.language);
            prop_assert_eq!(edges, other_edges, "{}", syntax.language);
        }
    }

    /// Two modules stand in a cycle exactly where each names what the other holds, itself or through modules it names: a
    /// union written in place names its types, and no module that writes it too or gives it a name.
    #[test]
    fn a_cycle_is_one_of_what_the_modules_name(p in drawn()) {
        let reach = reaches(&p);
        let cycles: BTreeSet<BTreeSet<String>> = (0..MODULES.len())
            .map(|a| (0..MODULES.len()).filter(|b| *b == a || (reach[a].contains(b) && reach[*b].contains(&a))).collect::<Vec<_>>())
            .filter(|c| c.len() > 1)
            .map(|c| c.into_iter().map(|m| format!("flat.{}", MODULES[m])).collect())
            .collect();
        for syntax in &LANGUAGES {
            let g = p.read(syntax, &MODULES);
            let found: BTreeSet<BTreeSet<String>> = check(&g)
                .into_iter()
                .filter(|f| f.principle == "layers")
                .map(|f| f.about("block").into_iter().map(str::to_string).collect())
                .collect();
            prop_assert_eq!(&found, &cycles, "{}", syntax.language);
        }
    }
}
