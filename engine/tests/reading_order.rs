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

/// What a module defines under a name: a type, another name for one type, or a name for a union of types, which it writes by
/// their own names (no reader takes a union the program names through another name of a type for a sum).
#[derive(Clone, Debug, PartialEq)]
enum Is {
    Type,
    Alias(usize),
    Union(Vec<usize>),
}

/// A program of the four modules `MODULES` in the package `flat`: what each module defines (its module, the word of `WORDS`
/// it goes by, which no two of one module share, and what it is), with the types of the library `OUTSIDE` the program names,
/// whose module is the one after its own; the functions, each in a module with its signatures (one,
/// or several overloads), and the modules that rename what they import. A signature takes and gives what definitions it
/// names: one, or a union of two or more, in the order it writes them. A module imports what it writes of another and
/// nothing else.
#[derive(Clone, Debug)]
struct Drawn {
    defines: Vec<(usize, usize, Is)>,
    functions: Vec<(usize, Vec<Signature>)>,
    renames: Vec<bool>,
}

type Signature = (Vec<Vec<usize>>, Vec<usize>);

const MODULES: [&str; 4] = ["north", "east", "south", "west"];
/// A library Atlas does not read, whose name comes before the program's.
const OUTSIDE: &str = "abroad";
/// Few, so that two modules often define two things of one name.
const WORDS: [&str; 5] = ["Frame", "Rows", "Paid", "Refused", "Outcome"];

/// How a language with a union a signature writes in place writes a program of `Drawn`: the files beside its modules, the
/// file of a module, and each form in it.
struct Syntax {
    language: &'static str,
    /// Whether an import is a line of the graph: where it is none, a module that names another name of a type names the type.
    imported: bool,
    beside: &'static [(&'static str, &'static str)],
    file: fn(&str) -> String,
    /// What a module that declares overloads imports for them.
    overloads: &'static str,
    /// The module `.0` of the program, as an import writes it.
    module: fn(&str) -> String,
    /// The name `.1` of the module written `.0`, called `.2` here.
    imports: fn(&str, &str, &str) -> String,
    /// The type `.1`, with a member of its own that tells it from every other (`.0`).
    class: fn(usize, &str) -> String,
    /// The name `.0` given to a type or a union.
    names: fn(&str, &str) -> String,
    /// A signature apart from the body: of a function, what it takes and what it gives.
    overload: fn(usize, &str, &str) -> String,
    /// A function with its body: what it takes and what it gives, both none where its overloads say so.
    function: fn(usize, Option<(&str, &str)>) -> String,
}

const LANGUAGES: [Syntax; 2] = [
    Syntax {
        language: "python",
        imported: true,
        beside: &[
            ("pyproject.toml", "[project]\nname = \"flat\"\nversion = \"0.1.0\"\nrequires-python = \">=3.12\"\n"),
            ("src/flat/__init__.py", ""),
        ],
        file: |module| format!("src/flat/{module}.py"),
        overloads: "from typing import overload\n",
        module: |module| format!("flat.{module}"),
        imports: |module, name, here| match name == here {
            true => format!("from {module} import {name}\n"),
            false => format!("from {module} import {name} as {here}\n"),
        },
        class: |d, name| format!("class {name}:\n    own{d}: int = {d}\n"),
        names: |name, what| format!("{name} = {what}\n"),
        overload: |f, takes, gives| format!("@overload\ndef f{f}({takes}) -> {gives}: ...\n"),
        function: |f, says| match says {
            Some((takes, gives)) => format!("def f{f}({takes}) -> {gives}:\n    raise NotImplementedError\n"),
            None => format!("def f{f}(*args: object) -> object:\n    raise NotImplementedError\n"),
        },
    },
    Syntax {
        language: "typescript",
        imported: false,
        beside: &[(
            "package.json",
            "{\n  \"name\": \"flat\",\n  \"version\": \"0.1.0\",\n  \"private\": true,\n  \"type\": \"module\"\n}\n",
        )],
        file: |module| format!("src/{module}.ts"),
        overloads: "",
        module: |module| format!("./{module}.js"),
        imports: |module, name, here| match name == here {
            true => format!("import type {{ {name} }} from \"{module}\";\n"),
            false => format!("import type {{ {name} as {here} }} from \"{module}\";\n"),
        },
        class: |d, name| format!("export class {name} {{\n  readonly own{d} = {d};\n}}\n"),
        names: |name, what| format!("export type {name} = {what};\n"),
        overload: |f, takes, gives| format!("export function f{f}({takes}): {gives};\n"),
        function: |f, says| match says {
            Some((takes, gives)) => format!("export function f{f}({takes}): {gives} {{\n  throw new Error();\n}}\n"),
            None => format!("export function f{f}(...args: unknown[]): unknown {{\n  throw new Error();\n}}\n"),
        },
    },
];

/// A union of two or three of the first `types` definitions, which are types, written in some order, each by its own name or
/// by another the program gives it (`aliases`: what each is a name for).
fn union(types: usize, aliases: Vec<usize>) -> impl Strategy<Value = Vec<usize>> {
    let chosen = proptest::sample::subsequence((0..types).collect::<Vec<_>>(), 2..=3).prop_shuffle();
    (chosen, proptest::collection::vec(any::<prop::sample::Index>(), 3)).prop_map(move |(ts, by)| {
        let names = |t: usize| -> Vec<usize> {
            [t].into_iter().chain((0..aliases.len()).filter(|a| aliases[*a] == t).map(|a| types + a)).collect()
        };
        ts.iter().zip(&by).map(|(t, i)| *i.get(&names(*t))).collect()
    })
}

fn drawn() -> impl Strategy<Value = Drawn> {
    let outside = proptest::sample::subsequence((0..WORDS.len()).collect::<Vec<_>>(), 0..3);
    let shape = (3..7usize, outside).prop_flat_map(|(own, outside)| {
        // another name is one for a type of the program: Python's reader takes none for a library's from another module
        (Just(own), Just(outside), proptest::collection::vec(0..own, 0..4))
    });
    let defined = shape.prop_flat_map(|(own, outside, aliases)| {
        let unions = proptest::collection::vec(union(own + outside.len(), vec![]), 0..4);
        let places = proptest::sample::subsequence((0..MODULES.len() * WORDS.len()).collect::<Vec<_>>(), own + aliases.len() + 3);
        (Just((own, outside, aliases)), unions, places.prop_shuffle())
    });
    defined.prop_flat_map(|((own, outside, aliases), unions, places)| {
        let types = own + outside.len();
        let at = |p: usize| (p / WORDS.len(), p % WORDS.len());
        let past = outside.iter().map(|word| ((MODULES.len(), *word), Is::Type));
        let named = aliases.iter().map(|t| Is::Alias(*t)).chain(unions.iter().map(|u| Is::Union(u.clone())));
        let mut places = places.into_iter().map(at);
        let defines: Vec<(usize, usize, Is)> = (places.by_ref().take(own).map(|p| (p, Is::Type)).collect::<Vec<_>>().into_iter())
            .chain(past)
            .chain(named.zip(places).map(|(is, p)| (p, is)))
            .map(|((module, word), is)| (module, word, is))
            .collect();
        let n = defines.len();
        let said = move || prop_oneof![1 => (0..n).prop_map(|d| vec![d]), 2 => union(types, aliases.clone())];
        let signature = (proptest::collection::vec(said(), 0..3), said());
        let signatures = prop_oneof![3 => proptest::collection::vec(signature.clone(), 1), 1 => proptest::collection::vec(signature, 2..4)];
        let functions = proptest::collection::vec((0..MODULES.len(), signatures), 1..6);
        let renames = proptest::collection::vec(any::<bool>(), MODULES.len());
        (Just(defines), functions, renames).prop_map(|(defines, functions, renames)| Drawn { defines, functions, renames })
    })
}

impl Drawn {
    /// The definitions a module names: those of its own definitions and of its functions' signatures.
    fn named(&self, module: usize) -> BTreeSet<usize> {
        let defined = self.defines.iter().filter(|(m, ..)| *m == module).flat_map(|(_, _, is)| match is {
            Is::Type => vec![],
            Is::Alias(t) => vec![*t],
            Is::Union(ds) => ds.clone(),
        });
        let signatures = self.functions.iter().filter(|(m, _)| *m == module).flat_map(|(_, ss)| ss);
        defined.chain(signatures.flat_map(|(takes, gives)| takes.iter().chain([gives]).flatten().copied())).collect()
    }

    /// The name `module` writes a definition by: its word, or in a module that renames what it imports, or that has another
    /// thing of that word, a name no other has.
    fn called_in(&self, module: usize, d: usize) -> String {
        let word = |d: usize| WORDS[self.defines[d].1];
        let own = |d: usize| self.defines[d].0 == module;
        let taken =
            |w: &str| (0..self.defines.len()).any(|o| own(o) && word(o) == w) || self.named(module).iter().any(|o| *o < d && word(*o) == w);
        match own(d) || !(self.renames[module] || taken(word(d))) {
            true => word(d).to_string(),
            false => format!("{}{d}", word(d)),
        }
    }

    /// The text of `module` as `write` writes it, the modules called `called`. What it imports stands in the order it is
    /// defined in, so that a module's text keeps its lines whatever the others are called.
    fn text(&self, write: &Syntax, module: usize, called: &[&str; 4]) -> String {
        let said = |ds: &[usize]| ds.iter().map(|d| self.called_in(module, *d)).collect::<Vec<_>>().join(" | ");
        let own = |f: &&(usize, Vec<Signature>)| f.0 == module;
        let mut out = String::new();
        if self.functions.iter().filter(own).any(|(_, ss)| ss.len() > 1) {
            out += write.overloads;
        }
        for d in self.named(module).into_iter().filter(|d| self.defines[*d].0 != module) {
            let (m, word, _) = self.defines[d];
            let from = called.get(m).map_or(OUTSIDE.to_string(), |m| (write.module)(m));
            out += &(write.imports)(&from, WORDS[word], &self.called_in(module, d));
        }
        for (d, (_, word, is)) in self.defines.iter().enumerate().filter(|(_, (m, ..))| *m == module) {
            out += &match is {
                Is::Type => (write.class)(d, WORDS[*word]),
                Is::Alias(t) => (write.names)(WORDS[*word], &said(&[*t])),
                Is::Union(ds) => (write.names)(WORDS[*word], &said(ds)),
            };
        }
        for (f, (_, signatures)) in self.functions.iter().enumerate().filter(|(_, f)| own(f)) {
            let says = |(takes, gives): &Signature| {
                let takes: Vec<String> = takes.iter().enumerate().map(|(i, s)| format!("p{i}: {}", said(s))).collect();
                (takes.join(", "), said(gives))
            };
            match signatures.as_slice() {
                [one] => {
                    out += &{
                        let (takes, gives) = says(one);
                        (write.function)(f, Some((&takes, &gives)))
                    }
                }
                overloads => {
                    for (takes, gives) in overloads.iter().map(says) {
                        out += &(write.overload)(f, &takes, &gives);
                    }
                    out += &(write.function)(f, None);
                }
            }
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

    /// The types a definition stands for: itself, the one it is another name of, those of its union.
    fn types(&self, d: usize) -> BTreeSet<usize> {
        match &self.defines[d].2 {
            Is::Type => [d].into(),
            Is::Alias(t) => [*t].into(),
            Is::Union(ds) => ds.iter().flat_map(|d| self.types(*d)).collect(),
        }
    }

    /// The id of a definition, the modules called `called`.
    fn id(&self, d: usize, called: &[&str; 4]) -> String {
        let (module, word) = (self.defines[d].0, WORDS[self.defines[d].1]);
        called.get(module).map_or(format!("ext:{OUTSIDE}.{word}"), |m| format!("flat.{m}.{word}"))
    }
}

/// What a graph says, in no order: its nodes by id, but for the file each stands in, a module's own name and the name of a
/// sum written in place, which say what the modules are called; and its edges as the graph's JSON writes them.
fn says(g: &Graph) -> (BTreeMap<String, serde_json::Value>, BTreeSet<String>) {
    let node = |n: &model::Node| {
        let mut n = n.clone();
        n.file.clear();
        if n.kind == NodeKind::Module || model::sum::is(&n.id) {
            n.name.clear();
        }
        (n.id.clone(), serde_json::to_value(&n).unwrap())
    };
    (g.nodes.iter().map(node).collect(), g.edges.iter().map(|e| serde_json::to_string(e).unwrap()).collect())
}

/// What each module reaches by naming what others hold, and so on through them, as `syntax` shows it.
fn reaches(p: &Drawn, syntax: &Syntax) -> Vec<BTreeSet<usize>> {
    let types = |m: usize| {
        let own = |o: &usize| *o == m;
        let unions = p.defines.iter().filter(|(o, _, is)| own(o) && matches!(is, Is::Union(_))).flat_map(|(_, _, is)| match is {
            Is::Union(ds) => ds.clone(),
            _ => vec![],
        });
        let signatures = p.functions.iter().filter(|(o, _)| own(o)).flat_map(|(_, ss)| ss);
        let said = signatures.flat_map(|(takes, gives)| takes.iter().chain([gives]).flatten().copied());
        let through = |d: usize| if let Is::Alias(t) = p.defines[d].2 { t } else { d };
        unions.chain(said).map(through).collect::<BTreeSet<_>>()
    };
    let named = |m: usize| if syntax.imported { p.named(m) } else { types(m) };
    let of = |m: usize| named(m).into_iter().map(|d| p.defines[d].0).filter(|o| *o != m && *o < MODULES.len()).collect();
    let direct: Vec<BTreeSet<usize>> = (0..MODULES.len()).map(of).collect();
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
    /// union written in place names what it writes, and no module that writes it too or gives it a name.
    #[test]
    fn a_cycle_is_one_of_what_the_modules_name(p in drawn()) {
        for syntax in &LANGUAGES {
            let reach = reaches(&p, syntax);
            let both = |a: usize, b: usize| a == b || (reach[a].contains(&b) && reach[b].contains(&a));
            let cycles: BTreeSet<BTreeSet<String>> = (0..MODULES.len())
                .map(|a| (0..MODULES.len()).filter(|b| both(a, *b)).map(|m| format!("flat.{}", MODULES[m])).collect::<BTreeSet<_>>())
                .filter(|c| c.len() > 1)
                .collect();
            let g = p.read(syntax, &MODULES);
            let found: BTreeSet<BTreeSet<String>> = check(&g)
                .into_iter()
                .filter(|f| f.principle == "layers")
                .map(|f| f.about("block").into_iter().map(str::to_string).collect())
                .collect();
            prop_assert_eq!(&found, &cycles, "{}", syntax.language);
        }
    }

    /// What a signature uses is what it writes: of a union it writes in place the types, whatever name the program gives them
    /// and under whatever name it imports each, of a sum it names the sum, and both where it writes one type both ways.
    #[test]
    fn a_signature_uses_what_it_writes(p in drawn()) {
        for syntax in &LANGUAGES {
            let g = p.read(syntax, &MODULES);
            let uses = g.uses();
            for (f, (m, signatures)) in p.functions.iter().enumerate() {
                let f = format!("flat.{}.f{f}", MODULES[*m]);
                let writes = |ds: &Vec<usize>| -> Vec<String> {
                    let named = ds.len() == 1 && matches!(p.defines[ds[0]].2, Is::Union(_));
                    let types = ds.iter().flat_map(|d| if named { [*d].into() } else { p.types(*d) });
                    types.map(|d| p.id(d, &MODULES)).collect()
                };
                let takes = signatures.iter().flat_map(|(takes, _)| takes).flat_map(writes).collect::<BTreeSet<_>>();
                let gives = signatures.iter().flat_map(|(_, gives)| writes(gives)).collect::<BTreeSet<_>>();
                for (kind, written) in [(EdgeKind::Takes, takes), (EdgeKind::Returns, gives)] {
                    let used: BTreeSet<String> = uses.iter().filter(|u| u.src == f && u.kind == kind).map(|u| u.dst.to_string()).collect();
                    prop_assert_eq!(used, written, "{} {} {:?}", syntax.language, f, kind);
                }
            }
        }
    }

    /// A union written in place is the sum the program names for its types where it gives them one name, and else a sum of
    /// its own, whose name is theirs: in the order of the modules and of the lines that declare them, those of a library
    /// last, whatever order the signature writes them in, each with its module before it where two of them go by one word. What a signature takes and
    /// gives is these and no other type.
    #[test]
    fn a_union_written_in_place_is_the_one_the_program_names_once_or_its_variants(p in drawn()) {
        let of = |ds: &[usize]| ds.iter().flat_map(|d| p.types(*d)).collect::<BTreeSet<_>>();
        let named = |ts: &BTreeSet<usize>| -> Vec<usize> {
            (0..p.defines.len()).filter(|d| matches!(p.defines[*d].2, Is::Union(_)) && p.types(*d) == *ts).collect()
        };
        for syntax in &LANGUAGES {
            let g = p.read(syntax, &MODULES);
            for (f, (m, signatures)) in p.functions.iter().enumerate() {
                let f = format!("flat.{}.f{f}", MODULES[*m]);
                let is = |ds: &Vec<usize>| -> (String, Option<String>) {
                    let ts = of(ds);
                    match (ds.as_slice(), named(&ts).as_slice()) {
                        ([d], _) => (p.id(p.types(*d).into_iter().next().filter(|t| p.types(*t) == ts).unwrap_or(*d), &MODULES), None),
                        (_, [only]) => (p.id(*only, &MODULES), None),
                        _ => {
                            let ids: Vec<String> = ts.iter().map(|t| p.id(*t, &MODULES)).collect();
                            let mut declared: Vec<usize> = ts.into_iter().collect();
                            let word = |t: usize| WORDS[p.defines[t].1];
                            let module = |t: usize| MODULES.get(p.defines[t].0).copied();
                            declared.sort_by_key(|t| match module(*t) {
                                Some(m) => (false, m, *t),
                                None => (true, word(*t), 0),
                            });
                            let says = |t: &usize| match declared.iter().filter(|o| word(**o) == word(*t)).count() {
                                1 => word(*t).to_string(),
                                _ => format!("{}.{}", module(*t).unwrap_or(OUTSIDE), word(*t)),
                            };
                            (model::sum::of(&ids), Some(declared.iter().map(says).collect::<Vec<_>>().join(" | ")))
                        }
                    }
                };
                let takes: Vec<_> = signatures.iter().flat_map(|(takes, _)| takes).map(is).collect();
                let gives: Vec<_> = signatures.iter().map(|(_, gives)| is(gives)).collect();
                for (kind, said) in [(EdgeKind::Takes, takes), (EdgeKind::Returns, gives)] {
                    let found: BTreeSet<&str> = g.edges.iter().filter(|e| e.src == f && e.kind == kind).map(|e| e.dst.as_str()).collect();
                    prop_assert_eq!(found, said.iter().map(|(id, _)| id.as_str()).collect(), "{} {} {:?}", syntax.language, f, kind);
                    for (id, name) in said.iter().filter_map(|(id, name)| Some((id, name.as_ref()?))) {
                        prop_assert_eq!(&g.node(id).expect("the sum is of the graph").name, name, "{}", syntax.language);
                    }
                }
            }
        }
    }
}
