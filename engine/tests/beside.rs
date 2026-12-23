//! Which file an import names is a function of the file that imports and the name, not of the name alone
//! (`docs/reference/mathematics.md`, "An import names a file").
//!
//! The program is two folders that each hold the same names: a package `exercises`, a module `windowing`, a module named as one
//! of the standard library, a script, a notebook and a script deeper in the folder. No code of the one names code of the other,
//! so reading them together is the union of reading each alone. The program is written in every form Python has for it: the
//! folders on the search path or not and in either order, named by identifiers or not, the package with an `__init__.py` or
//! without, its modules naming one another relatively or by their whole names, and a module of the same name at the root or not.
//!
//! The same is asked of two TypeScript folders that each hold a `utils`, and of two Rust crates that each hold a `harness`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use atlas_engine::{analyze, EdgeKind, Graph, Options};

/// `files` written to a directory of its own, `asked` of it read, and removed.
fn read_at(asked: &str, files: &[(String, String)]) -> Graph {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let nth = MADE.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf = std::env::temp_dir().join(format!("atlas-beside-{}-{nth}", std::process::id())).join("course");
    for (path, text) in files {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let g = analyze(&dir.join(asked), &Options::default());
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    g.expect("the program parses")
}

fn read(files: &[(String, String)]) -> Graph {
    read_at("", files)
}

/// What a graph says: its nodes, and its edges by their ends and kind.
fn said(g: &Graph) -> BTreeSet<String> {
    let nodes = g.nodes.iter().map(|n| format!("{} {:?}", n.id, n.kind));
    nodes.chain(g.edges.iter().map(|e| format!("{} -{:?}-> {}", e.src, e.kind, e.dst))).collect()
}

/// The edges between code of the folder `from` and code of `to`.
fn between<'g>(g: &'g Graph, from: &str, to: &str) -> Vec<(&'g str, &'g str)> {
    let within = |id: &str, folder: &str| id.split('.').any(|p| p == folder);
    g.edges.iter().filter(|e| within(&e.src, from) && within(&e.dst, to)).map(|e| (e.src.as_str(), e.dst.as_str())).collect()
}

/// A form the program is written in.
#[derive(Clone, Copy, Debug)]
struct Form {
    /// Whether the folders are on the search path the project configures, and in which order.
    path: Option<Order>,
    /// The folders' names.
    names: [&'static str; 2],
    /// Whether `exercises` holds an `__init__.py`.
    package: bool,
    /// Whether the modules of `exercises` name one another relatively.
    relative: bool,
    /// Whether the root holds a module `windowing` as well.
    root: bool,
}

#[derive(Clone, Copy, Debug)]
enum Order {
    Forward,
    Backward,
}

const PLAIN: Form = Form { path: None, names: ["one", "two"], package: true, relative: true, root: false };

impl Form {
    fn every() -> Vec<Form> {
        let mut out = vec![];
        for path in [None, Some(Order::Forward), Some(Order::Backward)] {
            for names in [["one", "two"], ["1_one", "2_two"]] {
                for (package, relative) in [(true, true), (true, false), (false, true), (false, false)] {
                    for root in [false, true] {
                        out.push(Form { path, names, package, relative, root });
                    }
                }
            }
        }
        out
    }

    /// The program with the folders `present`.
    fn files(&self, present: &[&str]) -> Vec<(String, String)> {
        let mut path: Vec<String> = present.iter().map(|d| format!("{d:?}")).collect();
        if let Some(Order::Backward) = self.path {
            path.reverse();
        }
        let configured = self.path.map(|_| format!("\n[tool.ty.environment]\nextra-paths = [{}]\n", path.join(", "))).unwrap_or_default();
        let mut out = vec![("pyproject.toml".to_string(), format!("[project]\nname = \"course\"\nversion = \"0.1.0\"\n{configured}"))];
        if self.root {
            out.push(("windowing.py".to_string(), WINDOWING.to_string()));
        }
        for d in present {
            let mut add = |path: &str, text: &str| out.push((format!("{d}/{path}"), text.to_string()));
            add("windowing.py", WINDOWING);
            add("calendar.py", CALENDAR);
            add("run.py", RUN);
            add("deep/again.py", AGAIN);
            add("book.ipynb", &notebook(&["%matplotlib inline\nfrom exercises.study import study", "study().fit(3)"]));
            if self.package {
                add("exercises/__init__.py", "");
            }
            add("exercises/harness.py", HARNESS);
            add("exercises/study.py", &STUDY.replace("HARNESS", if self.relative { ".harness" } else { "exercises.harness" }));
        }
        out
    }

    /// What the folder at `i` says when it is read on its own, under the name `x`.
    fn alone(&self, i: usize) -> BTreeSet<String> {
        said(&read(&self.files(&[self.names[i]]))).into_iter().map(|s| s.replace(&format!("{}.", self.names[i]), "x.")).collect()
    }
}

const WINDOWING: &str =
    "class Window:\n    def width(self) -> int:\n        return 1\n\n\ndef window(n: int) -> Window:\n    return Window()\n";
const CALENDAR: &str = "def week() -> int:\n    return 7\n";
const HARNESS: &str =
    "class Harness:\n    def fit(self, n: int) -> int:\n        return n\n\n\ndef harness() -> Harness:\n    return Harness()\n";
const STUDY: &str = "from HARNESS import Harness, harness\n\n\nclass Study(Harness):\n    def twice(self, n: int) -> int:\n        \
                     return self.fit(n) + self.fit(n)\n\n\ndef study() -> Study:\n    harness().fit(1)\n    return Study()\n";
const RUN: &str =
    "import windowing\nfrom calendar import week\nfrom exercises.study import Study, study\nfrom windowing import Window\n\n\n\
                   class Wide(Window):\n    pass\n\n\ndef best(s: Study) -> int:\n    return s.twice(week())\n\n\n\
                   def main() -> None:\n    best(study())\n    windowing.window(2).width()\n\n\nmain()\n";
const AGAIN: &str = "from windowing import window\n\n\ndef again() -> int:\n    return window(3).width()\n\n\nagain()\n";

fn notebook(cells: &[&str]) -> String {
    let cells: Vec<serde_json::Value> = cells
        .iter()
        .map(|c| serde_json::json!({"cell_type": "code", "execution_count": null, "metadata": {}, "outputs": [], "source": c}))
        .collect();
    serde_json::json!({"cells": cells, "metadata": {}, "nbformat": 4, "nbformat_minor": 4}).to_string()
}

/// The uses of the program's code, as it is written: each import goes to the package or the module beside it, and each value to
/// the class its type names there.
#[test]
fn an_import_names_what_stands_beside_it() {
    let plain = PLAIN.alone(0);
    for (from, kind, to) in [
        ("x.book", "Calls", "x.exercises.study.study"),
        ("x.book", "Calls", "x.exercises.harness.Harness.fit"),
        ("x.run.main", "Calls", "x.exercises.study.study"),
        ("x.run.main", "Calls", "x.windowing.window"),
        ("x.run.main", "Calls", "x.windowing.Window.width"),
        ("x.run.best", "Calls", "x.calendar.week"),
        ("x.run.best", "Calls", "x.exercises.study.Study.twice"),
        ("x.run.best", "Takes", "x.exercises.study.Study"),
        ("x.run.Wide", "Inherits", "x.windowing.Window"),
        ("x.deep.again.again", "Calls", "x.windowing.window"),
        ("x.deep.again.again", "Calls", "x.windowing.Window.width"),
        ("x.exercises.study.study", "Calls", "x.exercises.harness.harness"),
        ("x.exercises.study.study", "Calls", "x.exercises.harness.Harness.fit"),
        ("x.exercises.study.Study", "Inherits", "x.exercises.harness.Harness"),
    ] {
        assert!(plain.contains(&format!("{from} -{kind}-> {to}")), "{from} {kind} {to}, in {plain:#?}");
    }
    let past: Vec<&String> =
        plain.iter().filter(|s| ["exercises", "windowing", "calendar"].iter().any(|m| s.contains(&format!("ext:{m}")))).collect();
    assert!(past.is_empty(), "a name of the program's own past its code: {past:?}");
}

/// However the program is written, what a folder says is the same, and two folders that name nothing of one another say together
/// what each says alone.
#[test]
fn two_folders_together_are_the_union_of_each_alone() {
    let bare = |s: BTreeSet<String>| -> BTreeSet<String> {
        // the package's own module and the root's module are there or not by the form
        s.into_iter().filter(|s| !s.contains("exercises.__init__") && !s.contains("_root.")).collect()
    };
    let plain = bare(PLAIN.alone(0));
    for form in Form::every() {
        let [a, b] = form.names;
        let both = read(&form.files(&form.names));
        assert_eq!((between(&both, a, b), between(&both, b, a)), (vec![], vec![]), "{form:?}");
        let each: Vec<BTreeSet<String>> = [a, b].iter().map(|d| said(&read(&form.files(&[d])))).collect();
        let union: BTreeSet<String> = each.iter().flatten().cloned().collect();
        let both = said(&both);
        let (more, less): (Vec<_>, Vec<_>) = (both.difference(&union).collect(), union.difference(&both).collect());
        assert!(more.is_empty() && less.is_empty(), "{form:?}: together more {more:#?}, less {less:#?}");
        for i in 0..2 {
            let alone = bare(form.alone(i));
            let (more, less): (Vec<_>, Vec<_>) = (alone.difference(&plain).collect(), plain.difference(&alone).collect());
            assert!(more.is_empty() && less.is_empty(), "{form:?} {i}: more than the plain form {more:#?}, less {less:#?}");
        }
    }
}

/// A package that stands beside a script is a door like any other: a name taken from the package is the one its `__init__.py`
/// hands on or writes, also where a module of the package has that name too, and goes to the same code as the name taken from
/// where it is written.
#[test]
fn a_name_a_package_beside_hands_on_is_the_name_it_hands_on() {
    const READY: &str = "def ready() -> bool:\n    return True\n";
    const USE: &str =
        "\n\nclass Own(Harness):\n    pass\n\n\ndef main() -> None:\n    ready()\n    study().fit(1)\n    harness().fit(1)\n\n\nmain()\n";
    for names in [["one", "two"], ["1_one", "2_two"]] {
        for configured in [false, true] {
            let read = |imports: &str| {
                let paths = if configured { format!("\n[tool.ty.environment]\nextra-paths = {names:?}\n") } else { String::new() };
                let mut files = vec![("pyproject.toml".to_string(), format!("[project]\nname = \"course\"\nversion = \"0.1.0\"\n{paths}"))];
                for d in names {
                    let mut add = |path: &str, text: String| files.push((format!("{d}/{path}"), text));
                    add("exercises/__init__.py", format!("from .harness import Harness, harness\nfrom .study import study\n\n\n{READY}"));
                    add("exercises/harness.py", HARNESS.to_string());
                    add("exercises/study.py", STUDY.replace("HARNESS", ".harness"));
                    add("run.py", format!("{imports}{USE}"));
                }
                read(&files)
            };
            let door = read("from exercises import Harness, harness, ready, study\n");
            let written =
                read("from exercises import ready\nfrom exercises.harness import Harness, harness\nfrom exercises.study import study\n");
            let star = read("from exercises import *\n");
            for d in names {
                let used = |g: &Graph| -> BTreeSet<String> {
                    let run = format!("{d}.run.");
                    g.edges.iter().filter(|e| e.src.starts_with(&run)).map(|e| format!("{:?} {}", e.kind, e.dst)).collect()
                };
                for (kind, to) in [
                    ("Calls", "__init__.ready"),
                    ("Calls", "study.study"),
                    ("Calls", "harness.harness"),
                    ("Calls", "harness.Harness.fit"),
                    ("Inherits", "harness.Harness"),
                ] {
                    assert!(used(&door).contains(&format!("{kind} {d}.exercises.{to}")), "{configured} {to}: {:#?}", used(&door));
                }
                assert_eq!(used(&door), used(&written), "{configured}");
                assert_eq!(used(&door), used(&star), "{configured}");
            }
            assert_eq!((between(&door, names[0], names[1]), between(&door, names[1], names[0])), (vec![], vec![]));
        }
    }
}

/// A folder's own name is asked first, and a name only another folder holds goes there by the search path: the same script says
/// a use of the other folder where the path is configured, and none where it is not.
#[test]
fn a_name_only_the_path_holds_goes_there() {
    let files = |configured: &str| {
        let file = |p: &str, t: &str| (p.to_string(), t.to_string());
        vec![
            file("pyproject.toml", &format!("[project]\nname = \"course\"\nversion = \"0.1.0\"\n{configured}")),
            file("one/windowing.py", WINDOWING),
            file("one/harness.py", HARNESS),
            file("one/run.py", "from harness import harness\n\nharness().fit(1)\n"),
            file("two/harness.py", HARNESS),
            file("two/run.py", "from harness import harness\nfrom windowing import window\n\nharness().fit(1)\nwindow(1).width()\n"),
        ]
    };
    let with = read(&files("\n[tool.ty.environment]\nextra-paths = [\"one\", \"two\"]\n"));
    assert_eq!(between(&with, "two", "one"), [("two.run", "one.windowing.window"), ("two.run", "one.windowing.Window.width")]);
    assert_eq!(between(&with, "one", "two"), []);
    let without = read(&files(""));
    assert_eq!((between(&without, "two", "one"), between(&without, "one", "two")), (vec![], vec![]));
    for own in [between(&with, "two", "two"), between(&without, "two", "two")] {
        assert!(own.contains(&("two.run", "two.harness.harness")) && own.contains(&("two.run", "two.harness.Harness.fit")), "{own:?}");
    }
}

/// One name at two depths of a folder: each file has the one nearest to it, also where the search path holds a third and where
/// another script needs that path.
#[test]
fn each_file_has_the_module_nearest_to_it() {
    const NEAR: &str = "class Near:\n    def by(self) -> int:\n        return 1\n\n\ndef near() -> Near:\n    return Near()\n";
    const FAR: &str = "from near import near\n\n\ndef far() -> int:\n    return near().by()\n";
    const RUN: &str = "from far import far\nfrom near import near\n\nfar()\nnear().by()\n";
    for paths in ["", "\n[tool.ty.environment]\nextra-paths = [\"one\", \"two\"]\n"] {
        let file = |p: &str, t: &str| (p.to_string(), t.to_string());
        let g = read(&[
            file("pyproject.toml", &format!("[project]\nname = \"course\"\nversion = \"0.1.0\"\n{paths}")),
            file("one/near.py", NEAR),
            file("one/far.py", FAR),
            file("one/deep/near.py", NEAR),
            file("one/deep/run.py", RUN),
            file("two/near.py", NEAR),
            file("three/run.py", RUN),
        ]);
        let calls = |from: &str| -> BTreeSet<&str> {
            g.edges.iter().filter(|e| e.kind == EdgeKind::Calls && e.src == from).map(|e| e.dst.as_str()).collect()
        };
        assert_eq!(calls("one.deep.run"), BTreeSet::from(["one.deep.near.Near.by", "one.deep.near.near", "one.far.far"]), "{paths}");
        assert_eq!(calls("one.far.far"), BTreeSet::from(["one.near.Near.by", "one.near.near"]), "{paths}");
        let third = if paths.is_empty() { BTreeSet::new() } else { BTreeSet::from(["one.far.far", "one.near.Near.by", "one.near.near"]) };
        assert_eq!(calls("three.run"), third, "{paths}");
    }
}

/// What one script needs of the search path answers no name of another: a name nothing on its way holds stays unanswered, and a
/// library's name stays the library's, also where the folder of a script read with that path holds a module of the name.
#[test]
fn a_folder_one_script_needs_answers_no_other() {
    const ONLY: &str = "class Only:\n    def by(self) -> int:\n        return 1\n\n\ndef only() -> Only:\n    return Only()\n";
    let file = |p: &str, t: &str| (p.to_string(), t.to_string());
    let g = read(&[
        file("pyproject.toml", "[project]\nname = \"course\"\nversion = \"0.1.0\"\n\n[tool.ty.environment]\nextra-paths = [\"two\"]\n"),
        file("one/windowing.py", WINDOWING),
        file("one/calendar.py", CALENDAR),
        file("one/helpers.py", "def helped() -> int:\n    return 1\n"),
        file("one/run.py", "from only import only\nfrom windowing import window\n\nonly().by()\nwindow(1).width()\n"),
        file("two/only.py", ONLY),
        file("two/windowing.py", WINDOWING),
        file(
            "three/run.py",
            "import calendar\n\nfrom helpers import helped\nfrom only import only\n\nonly().by()\nhelped()\ncalendar.week()\ncalendar.isleap(4)\n",
        ),
    ]);
    let calls = |from: &str| -> BTreeSet<&str> {
        let ends = g.edges.iter().filter(|e| e.kind == EdgeKind::Calls && e.src == from).map(|e| e.dst.as_str());
        ends.filter(|to| ["one.", "two.", "three."].iter().any(|d| to.starts_with(d))).collect()
    };
    assert_eq!(
        calls("one.run"),
        BTreeSet::from(["one.windowing.Window.width", "one.windowing.window", "two.only.Only.by", "two.only.only"])
    );
    assert_eq!(calls("three.run"), BTreeSet::from(["two.only.Only.by", "two.only.only"]));
}

/// A script that needs of two other folders what each holds, where both also hold a name of their own that each imports: no one
/// search path names both right, so what Atlas says of it is right or nothing, never the other folder's.
#[test]
fn an_import_never_names_the_wrong_folder() {
    let file = |p: &str, t: &str| (p.to_string(), t.to_string());
    let left = "from windowing import Window, window\n\n\ndef made() -> Window:\n    return window(1)\n";
    let g = read(&[
        file(
            "pyproject.toml",
            "[project]\nname = \"course\"\nversion = \"0.1.0\"\n\n[tool.ty.environment]\nextra-paths = [\"one\", \"two\"]\n",
        ),
        file("one/windowing.py", WINDOWING),
        file("one/left.py", left),
        file("two/windowing.py", WINDOWING),
        file("two/right.py", left),
        file("three/run.py", "import left\nimport right\n\nleft.made().width()\nright.made().width()\n"),
    ]);
    assert_eq!((between(&g, "one", "two"), between(&g, "two", "one")), (vec![], vec![]));
    assert!(between(&g, "one", "one").contains(&("one.left.made", "one.windowing.window")));
    assert!(between(&g, "two", "two").contains(&("two.right.made", "two.windowing.window")));
}

/// TypeScript: two folders with a module `utils`, imported relatively or by an alias each folder's configuration gives, say
/// together what each says alone.
#[test]
fn two_typescript_folders_are_the_union_of_each_alone() {
    const UTILS: &str = "export class Harness {\n  fit(n: number): number {\n    return n\n  }\n}\n\nexport function harness(): Harness {\n  return new Harness()\n}\n";
    let files = |present: &[&str], spec: &str, root: bool| {
        let config = |to: &str| format!("{{\"compilerOptions\": {{\"baseUrl\": \".\", \"paths\": {{\"@/*\": [\"{to}\"]}}}}}}");
        let mut out = vec![("package.json".to_string(), "{\"name\": \"course\", \"version\": \"1.0.0\"}".to_string())];
        // the root's configuration gives the alias as well, and another folder by it
        let shared = config(&format!("./{}/*", present[0]));
        out.push(("tsconfig.json".to_string(), if root { shared } else { "{}".to_string() }));
        for d in present {
            out.push((format!("{d}/tsconfig.json"), config("./*")));
            out.push((format!("{d}/utils.ts"), UTILS.to_string()));
            let main = format!(
                "import {{ harness }} from '{spec}'\n\nexport function main(): number {{\n  return harness().fit(1)\n}}\n\nmain()\n"
            );
            out.push((format!("{d}/main.ts"), main));
        }
        out
    };
    for spec in ["./utils", "@/utils"] {
        for root in [false, true] {
            for names in [["one", "two"], ["1_one", "2_two"]] {
                let both = read(&files(&names, spec, root));
                let each: BTreeSet<String> = names.iter().flat_map(|d| said(&read(&files(&[d], spec, root)))).collect();
                assert_eq!(said(&both), each, "{spec} {root} {names:?}");
                for d in names {
                    let calls = between(&both, d, d);
                    assert!(
                        calls.iter().any(|(a, b)| a.ends_with("main.main") && b.ends_with("utils.Harness.fit")),
                        "{spec} {root}: {calls:?}"
                    );
                }
            }
        }
    }
}

/// Rust: two crates of one workspace that each hold a module `harness`, named from the crate's root or from the module beside
/// it, say together what each says alone.
#[test]
fn two_rust_crates_are_the_union_of_each_alone() {
    const HARNESS: &str = "pub struct Harness;\n\nimpl Harness {\n    pub fn fit(&self, n: u32) -> u32 {\n        n\n    }\n}\n\npub fn harness() -> Harness {\n    Harness\n}\n";
    let files = |present: &[&str], from: &str| {
        let members: Vec<String> = present.iter().map(|d| format!("{d:?}")).collect();
        let mut out = vec![("Cargo.toml".to_string(), format!("[workspace]\nmembers = [{}]\nresolver = \"2\"\n", members.join(", ")))];
        for d in present {
            let mut add = |path: &str, text: String| out.push((format!("{d}/{path}"), text));
            add("Cargo.toml", format!("[package]\nname = \"{d}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"));
            add("src/lib.rs", "pub mod harness;\npub mod study;\n".to_string());
            add("src/harness.rs", HARNESS.to_string());
            add("src/study.rs", format!("use {from}::harness::{{harness, Harness}};\n\npub fn study() -> u32 {{\n    let h: Harness = harness();\n    h.fit(1)\n}}\n"));
        }
        out
    };
    for from in ["crate", "super"] {
        let both = read(&files(&["one", "two"], from));
        // a workspace is a program that holds its crates, so of the crates alone what they say is compared
        let of =
            |g: &Graph| -> BTreeSet<String> { said(g).into_iter().filter(|s| s.starts_with("one.") || s.starts_with("two.")).collect() };
        let each: BTreeSet<String> = ["one", "two"].iter().flat_map(|d| of(&read(&files(&[d], from)))).collect();
        assert_eq!(of(&both), each, "{from}");
        assert_eq!((between(&both, "one", "two"), between(&both, "two", "one")), (vec![], vec![]));
        for d in ["one", "two"] {
            let calls = between(&both, d, d);
            assert!(calls.contains(&(format!("{d}.study.study").as_str(), format!("{d}.harness.Harness.fit").as_str())), "{calls:?}");
        }
    }
}

/// The pair `beside`: two lessons that each hold a `readings` and an `exercises` of their own, and the same lessons where the
/// second leans on the first's `readings`, which only the search path brings it.
#[test]
fn a_lesson_that_leans_on_another_shows() {
    let at = |side: &str| Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/beside/python").join(side);
    let side = |s: &str| analyze(&at(s), &Options::default()).expect("the pair parses");
    let (clean, shortcut) = (side("clean"), side("shortcut"));
    let lessons = ["1_rain", "2_wind"];
    assert_eq!((between(&clean, lessons[0], lessons[1]), between(&clean, lessons[1], lessons[0])), (vec![], vec![]));
    assert_eq!(between(&shortcut, lessons[0], lessons[1]), []);
    assert!(!between(&shortcut, lessons[1], lessons[0]).is_empty());
    assert!(between(&shortcut, lessons[1], lessons[0]).iter().all(|(_, to)| to.starts_with("1_rain.readings.")), "only `readings` crosses");
    // what each lesson does with its own package is the same on both sides
    let own = |g: &Graph| -> BTreeSet<String> { between(g, "2_wind", "exercises").iter().map(|(a, b)| format!("{a} {b}")).collect() };
    assert!(!own(&clean).is_empty());
    assert_eq!(own(&clean), own(&shortcut));
}
