//! Which file an import names is a function of the file that imports and the name, not of the name alone
//! (`docs/reference/mathematics.md`, "An import names a file").
//!
//! The program is two folders that each hold the same names: a package `exercises`, a module `windowing`, a module named as one
//! of the standard library, a script, a notebook and a script deeper in the folder. No code of the one names code of the other,
//! so reading them together is the union of reading each alone. The program is written in every form Python has for it: the
//! folders on the search path or not and in either order, named by identifiers or not, the package with an `__init__.py` or
//! without, its modules naming one another relatively or by their whole names, a module of the same name at the root or not, and
//! the folder itself a package or not, which it says by an `__init__.py` or by how its script imports: by the names of what stands
//! beside it, through the folder's own name, or relatively and by those names where that fails.
//!
//! The same is asked of two TypeScript folders that each hold a `utils`, and of two Rust crates that each hold a `harness`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use atlas_engine::{analyze, EdgeKind, Graph, NodeKind, Options, World};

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
    /// Whether the folders hold an `__init__.py` themselves.
    marked: bool,
    /// How the folder's script imports what stands beside it.
    script: Script,
}

#[derive(Clone, Copy, Debug)]
enum Order {
    Forward,
    Backward,
}

/// The ways a script imports what stands beside it, each tried where the one before it fails.
#[derive(Clone, Copy, Debug)]
struct Script {
    /// `from .windowing import Window`
    relative: bool,
    /// `from one.windowing import Window`
    whole: bool,
    /// `from windowing import Window`
    short: bool,
}

const SHORT: Script = Script { relative: false, whole: false, short: true };
const WHOLE: Script = Script { relative: false, whole: true, short: false };
const EITHER: Script = Script { relative: true, whole: false, short: true };

const PLAIN: Form =
    Form { path: Some(Order::Forward), names: ["one", "two"], package: true, relative: true, root: false, marked: false, script: SHORT };

impl Form {
    fn every() -> Vec<Form> {
        let mut out = vec![];
        for path in [None, Some(Order::Forward), Some(Order::Backward)] {
            for (package, relative) in [(true, true), (true, false), (false, true), (false, false)] {
                for (root, marked) in [(false, false), (false, true), (true, false), (true, true)] {
                    for script in [SHORT, WHOLE, EITHER] {
                        out.push(Form { path, package, relative, root, marked, script, ..PLAIN });
                        // a folder whose name is no Python name is named through by no import
                        if !script.whole {
                            out.push(Form { path, names: ["1_one", "2_two"], package, relative, root, marked, script });
                        }
                    }
                }
            }
        }
        out
    }

    /// Whether the folder is a package, so that its script stands in the program under the folder's name.
    fn is_package(&self) -> bool {
        self.marked || self.script.relative || self.script.whole
    }

    /// The module of the folder that is named as one of the standard library. That name is the library's where the folder is not
    /// on the search path, so there the module has a name of its own.
    fn week(&self) -> &'static str {
        match self.path {
            Some(_) => "calendar",
            None => "weeks",
        }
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
            let imports = IMPORTS.replace("WEEK", self.week());
            // the same imports through `at`: the folder's own name, or the folder the script stands in
            let through = |at: &str| -> String {
                let folder = if at.is_empty() { "." } else { at };
                let one = |l: &str| match l.strip_prefix("from ") {
                    Some(rest) => format!("from {at}.{rest}\n"),
                    None => format!("from {folder} {l}\n"),
                };
                imports.lines().map(one).collect()
            };
            let indented = |s: &str| -> String { s.lines().map(|l| format!("    {l}\n")).collect() };
            let Script { relative, whole, short } = self.script;
            let ways = [(relative, through("")), (whole, through(d)), (short, imports.clone())];
            let ways: Vec<String> = ways.into_iter().filter_map(|(is_tried, way)| is_tried.then_some(way)).collect();
            let run = match &ways[..] {
                [first, then] => format!("try:\n{}except ImportError:\n{}", indented(first), indented(then)),
                one => one.concat(),
            };
            if self.marked {
                add("__init__.py", "");
            }
            add("windowing.py", WINDOWING);
            add(&format!("{}.py", self.week()), CALENDAR);
            add("run.py", &format!("{run}{RUN}"));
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
}

/// What the folder `d` says, under the name `x` and with its module of a week named `calendar`.
fn renamed(said: &BTreeSet<String>, d: &str) -> BTreeSet<String> {
    said.iter().map(|s| s.replace(&format!("{d}."), "x.").replace("x.weeks", "x.calendar")).collect()
}

/// What the plain form says of a folder.
fn plain() -> BTreeSet<String> {
    renamed(&said(&read(&PLAIN.files(&["one"]))), "one")
}

const WINDOWING: &str =
    "class Window:\n    def width(self) -> int:\n        return 1\n\n\ndef window(n: int) -> Window:\n    return Window()\n";
const CALENDAR: &str = "def week() -> int:\n    return 7\n";
const HARNESS: &str =
    "class Harness:\n    def fit(self, n: int) -> int:\n        return n\n\n\ndef harness() -> Harness:\n    return Harness()\n";
const STUDY: &str = "from HARNESS import Harness, harness\n\n\nclass Study(Harness):\n    def twice(self, n: int) -> int:\n        \
                     return self.fit(n) + self.fit(n)\n\n\ndef study() -> Study:\n    harness().fit(1)\n    return Study()\n";
const IMPORTS: &str = "import windowing\nfrom WEEK import week\nfrom exercises.study import Study, study\nfrom windowing import Window\n";
const RUN: &str = "\n\nclass Wide(Window):\n    pass\n\n\ndef best(s: Study) -> int:\n    return s.twice(week())\n\n\n\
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
    let plain = plain();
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

/// Two folders that name nothing of one another say together what each says alone, and what a folder says is the same however
/// the program is written: all of it where the project configures the folders, and what its files call and make where it does
/// not, since the definitions are there. A folder that a file marks as a package is asked only where it is configured.
#[test]
fn two_folders_together_are_the_union_of_each_alone() {
    let (plain, forms) = (plain(), Form::every());
    let at_once = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|s| {
        for some in forms.chunks(forms.len().div_ceil(at_once)) {
            s.spawn(|| some.iter().for_each(|form| is_the_union(form, &plain)));
        }
    });
}

/// `two_folders_together_are_the_union_of_each_alone` for one form, with what the plain form says of a folder.
fn is_the_union(form: &Form, plain: &BTreeSet<String>) {
    // what the code uses: that a package imports, its own module and the root's are there or not by the form, and a notebook
    // in a package is not read
    let used = |s: BTreeSet<String>| -> BTreeSet<String> {
        let form = ["-Imports->", "__init__", "_root."].into_iter().chain(form.marked.then_some("x.book"));
        let form: Vec<&str> = form.collect();
        s.into_iter().filter(|s| s.contains("->") && !form.iter().any(|f| s.contains(f))).collect()
    };
    let [a, b] = form.names;
    let both = read(&form.files(&form.names));
    assert_eq!((between(&both, a, b), between(&both, b, a)), (vec![], vec![]), "{form:?}");
    let each: Vec<BTreeSet<String>> = [a, b].iter().map(|d| said(&read(&form.files(&[d])))).collect();
    let union: BTreeSet<String> = each.iter().flatten().cloned().collect();
    let both = said(&both);
    let (more, less): (Vec<_>, Vec<_>) = (both.difference(&union).collect(), union.difference(&both).collect());
    assert!(more.is_empty() && less.is_empty(), "{form:?}: together more {more:#?}, less {less:#?}");
    // the script of a package has the root for its home, so a module there goes before the one beside the script
    if form.root && form.is_package() && !form.script.whole {
        return;
    }
    let configured = form.path.is_some();
    if !configured && form.marked {
        return;
    }
    let used = |s: BTreeSet<String>| used(s).into_iter().filter(|s| configured || is_taken(s)).collect::<BTreeSet<String>>();
    let plain = used(plain.clone());
    for (d, alone) in form.names.iter().zip(&each) {
        let alone = used(renamed(alone, d));
        let (more, less): (Vec<_>, Vec<_>) = (alone.difference(&plain).collect(), plain.difference(&alone).collect());
        assert!(more.is_empty() && less.is_empty(), "{form:?} {d}: more than the plain form {more:#?}, less {less:#?}");
    }
}

/// Whether a statement of `said` is of what a file calls or makes, which goes to where that is defined. A class a signature or a
/// base writes goes by the name its import binds, which is the project's where the search path holds it.
fn is_taken(statement: &str) -> bool {
    ["-Calls->", "-Instantiates->"].iter().any(|kind| statement.contains(kind))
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
                    let said = said(g).into_iter().filter(|s| s.starts_with(&run) && s.contains("->"));
                    said.filter(|s| configured || is_taken(s)).map(|s| s[s.find('-').unwrap()..].to_string()).collect()
                };
                for (kind, to) in [
                    ("Calls", "__init__.ready"),
                    ("Calls", "study.study"),
                    ("Calls", "harness.harness"),
                    ("Calls", "harness.Harness.fit"),
                    ("Inherits", "harness.Harness"),
                ] {
                    let line = format!("-{kind}-> {d}.exercises.{to}");
                    assert!(used(&door).contains(&line) || !configured && !is_taken(&line), "{configured} {to}: {:#?}", used(&door));
                }
                assert_eq!(used(&door), used(&written), "{configured}");
                assert_eq!(used(&door), used(&star), "{configured}");
            }
            assert_eq!((between(&door, names[0], names[1]), between(&door, names[1], names[0])), (vec![], vec![]));
        }
    }
}

/// A folder's own name is asked first, and a name only another folder holds goes there by the search path, for the script that
/// imports it and for one that only reaches it through another: the same script says a use of the other folder where the path is
/// configured, and none where it is not.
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
            file("two/made.py", "from windowing import Window, window\n\n\ndef made() -> Window:\n    return window(1)\n"),
            file("two/far.py", "from harness import harness\nfrom made import made\n\nharness().fit(1)\nmade().width()\n"),
        ]
    };
    let with = read(&files("\n[tool.ty.environment]\nextra-paths = [\"one\", \"two\"]\n"));
    let crossing: BTreeSet<(&str, &str)> = between(&with, "two", "one").into_iter().collect();
    for used in [("two.run", "window"), ("two.run", "Window.width"), ("two.made.made", "window"), ("two.far", "Window.width")] {
        assert!(crossing.contains(&(used.0, format!("one.windowing.{}", used.1).as_str())), "{used:?}: {crossing:?}");
    }
    assert!(crossing.iter().all(|(_, to)| to.starts_with("one.windowing.")), "{crossing:?}");
    assert_eq!(between(&with, "one", "two"), []);
    let without = read(&files(""));
    assert_eq!((between(&without, "two", "one"), between(&without, "one", "two")), (vec![], vec![]));
    for own in [between(&with, "two", "two"), between(&without, "two", "two")] {
        for script in ["two.run", "two.far"] {
            assert!(own.contains(&(script, "two.harness.harness")) && own.contains(&(script, "two.harness.Harness.fit")), "{own:?}");
        }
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

/// The project's manifest, with `paths` added to its search path.
fn manifest(paths: &[&str]) -> (String, String) {
    let added = if paths.is_empty() { String::new() } else { format!("\n[tool.ty.environment]\nextra-paths = {paths:?}\n") };
    ("pyproject.toml".to_string(), format!("[project]\nname = \"course\"\nversion = \"0.1.0\"\n{added}"))
}

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

/// Where the project configures the folders, a module of a folder that has a library's name is that module to every file of the
/// folder, and to the files that only reach it through another, also where the folder is a package: the program says what it says
/// where the module has a name of its own.
#[test]
fn a_module_with_a_librarys_name_is_the_one_beside_it_where_its_folder_is_configured() {
    let (written, turned) = (vec!["one", "two", "shared"], vec!["shared", "two", "one"]);
    for (paths, marked) in [(written.clone(), false), (turned.clone(), false), (written, true), (turned, true)] {
        let named = |name: &str| {
            let mut files = vec![manifest(&paths), file("shared/harness.py", HARNESS)];
            for d in ["one", "two"] {
                files.extend(marked.then(|| file(&format!("{d}/__init__.py"), "")));
                let made = format!("from {name} import Window, window\n\n\ndef made() -> Window:\n    return window(1)\n");
                files.push(file(&format!("{d}/{name}.py"), WINDOWING));
                files.push(file(&format!("{d}/frames.py"), &made));
                let run = "from frames import made\nfrom harness import harness\n\nmade().width()\nharness().fit(1)\n";
                files.push(file(&format!("{d}/run.py"), run));
            }
            read(&files)
        };
        let (own, library) = (named("shutters"), named("calendar"));
        let own: BTreeSet<String> = said(&own).iter().map(|s| s.replace("shutters", "calendar")).collect();
        assert!(own.contains("one.run -Calls-> one.calendar.Window.width"), "{own:#?}");
        assert!(own.contains("one.run -Calls-> shared.harness.Harness.fit"), "{own:#?}");
        assert_eq!(said(&library), own, "{paths:?} {marked}");
    }
}

/// What a file says of its own folder, which the project configures, does not hang on what another folder holds that it imports
/// from: where the two need the path for one name in two ways, the import across is what is lost.
#[test]
fn what_a_file_says_of_its_folder_is_its_own() {
    let own = |name: &str| {
        let made = format!("from {name} import Window, window\n\n\ndef made() -> Window:\n    return window(1)\n");
        let run = "from calendar import window\nfrom left import made\n\nwindow(1).width()\nmade().width()\n";
        let g = read(&[
            manifest(&["one", "two"]),
            file("one/calendar.py", WINDOWING),
            file("one/run.py", run),
            file(&format!("two/{name}.py"), WINDOWING),
            file("two/left.py", &made),
        ]);
        assert!(said(&g).contains("one.run -Calls-> two.left.made"), "{:#?}", said(&g));
        between(&g, "one", "one").into_iter().map(|(a, b)| format!("{a} {b}")).collect::<Vec<String>>()
    };
    let apart = own("shutters");
    assert!(apart.contains(&"one.run one.calendar.Window.width".to_string()), "{apart:?}");
    assert_eq!(own("calendar"), apart);
}

/// Where no one search path names right what a file and its imports import, what Atlas says of it is right or nothing: all it
/// says is what it says where the two folders share no name, and what it calls by the name an import binds is among that, since
/// the rule knows the module whether ty finds it or not. A name a function binds itself, by a parameter or an assignment, is no
/// import's.
#[test]
fn an_import_never_names_the_wrong_folder() {
    for (imports, first, second) in [
        ("import left\nimport right\n", "left.made", "right.made"),
        ("import left as l\nimport right as r\n", "l.made", "r.made"),
        ("from left import made\nfrom right import made as other\n", "made", "other"),
    ] {
        let named = |name: &str| {
            let made = |name: &str| format!("from {name} import Window, window\n\n\ndef made() -> Window:\n    return window(1)\n");
            let run = format!(
                "{imports}\n\ndef first() -> int:\n    return {first}().width()\n\n\ndef second() -> int:\n    return {second}().width()\n\n\n\
                 def handed(made) -> int:\n    return made().width()\n\n\n\
                 def kept(pick) -> int:\n    made = pick\n    return made().width()\n\n\nfirst()\nsecond()\n"
            );
            read(&[
                manifest(&["one", "two"]),
                file("one/calendar.py", WINDOWING),
                file("one/left.py", &made("calendar")),
                file(&format!("two/{name}.py"), WINDOWING),
                file("two/right.py", &made(name)),
                file("three/run.py", &run),
            ])
        };
        let apart: BTreeSet<String> = said(&named("shutters")).iter().map(|s| s.replace("shutters", "calendar")).collect();
        let clash = said(&named("calendar"));
        assert!(apart.contains("three.run.second -Calls-> two.calendar.Window.width"));
        for by_name in ["three.run.first -Calls-> one.left.made", "three.run.second -Calls-> two.right.made"] {
            assert!(apart.contains(by_name) && clash.contains(by_name), "{imports}{by_name}: {clash:#?}");
        }
        for own in ["three.run.handed -Calls-> ", "three.run.kept -Calls-> "] {
            assert!(!apart.iter().chain(&clash).any(|s| s.starts_with(own)), "{imports}{own}: {clash:#?}");
        }
        for beside in ["one.left.made -Calls-> one.calendar.window", "two.right.made -Calls-> two.calendar.window"] {
            assert!(clash.contains(beside), "{beside}: {clash:#?}");
        }
        let more: Vec<&String> = clash.difference(&apart).collect();
        assert!(more.is_empty(), "{imports}{more:#?}");
    }
}

/// The same where two names of one file ask the path for its places in another order: a library's name goes to what the
/// configuration adds before the project's own root, any other to the root first. What the file says is what it says where only
/// the files it names are there, or less: a module of the name in a folder above the file is not the one it imports, and a name
/// it binds itself is no import's.
#[test]
fn a_file_no_path_is_right_for_says_nothing_wrong() {
    let run = "import random\n\nimport thing\nfrom thing import window\n\n\ndef first() -> int:\n    return random.window(1).width()\n\n\n\
               def second() -> int:\n    return thing.window(1).width()\n\n\ndef handed(window) -> int:\n    return window(1)\n\n\n\
               def bound() -> int:\n    window = str\n    return window(1)\n\n\nfirst()\nsecond()\n";
    let with = |files: &[&str]| {
        let mut all = vec![manifest(&["ext"]), file("one/deep/run.py", run)];
        all.extend(files.iter().map(|f| file(f, WINDOWING)));
        said(&read(&all)).into_iter().filter(|s| s.starts_with("one.deep.run")).collect::<BTreeSet<String>>()
    };
    // a module of one file, or a package whose own file holds its code
    for random in ["random", "random/__init__"] {
        let of_random = format!("ext/{random}.py");
        let named = with(&[&of_random, "src/thing.py"]);
        let both = with(&[&of_random, "src/thing.py", "src/random.py", "ext/thing.py", "one/thing.py"]);
        let first = format!("one.deep.run.first -Calls-> ext.{}.window", random.replace('/', "."));
        for by_name in [first.as_str(), "one.deep.run.second -Calls-> src.thing.window"] {
            assert!(named.contains(by_name) && both.contains(by_name), "{by_name}: {both:#?}");
        }
        let more: Vec<&String> = both.difference(&named).collect();
        assert!(more.is_empty(), "{more:#?}");
    }
}

/// An import whose file ty cannot find (it names no file from which a relative import counts where the file's own name is no
/// Python name) costs a file what it says of that import, and nothing else.
#[test]
fn an_import_without_an_answer_costs_only_itself() {
    let named = |name: &str| {
        let text = "from windowing import window\n\nfrom .harness import harness\n\n\ndef study() -> int:\n    harness()\n    \
                    return window(1).width()\n\n\nstudy()\n";
        read(&[
            manifest(&[]),
            file("one/windowing.py", WINDOWING),
            file("one/exercises/harness.py", HARNESS),
            file(&format!("one/exercises/{name}.py"), text),
        ])
    };
    let of = |g: &Graph| -> BTreeSet<String> {
        let all = said(g).into_iter().map(|s| s.replace("2_study", "study"));
        all.filter(|s| s.starts_with("one.exercises.study.") && s.contains("one.windowing.")).collect()
    };
    let (found, without) = (of(&named("study")), of(&named("2_study")));
    assert!(found.contains("one.exercises.study.study -Calls-> one.windowing.Window.width"), "{found:#?}");
    assert_eq!(without, found);
}

/// What a function calls by the name an import binds does not hang on what another function imports by that name: a library that
/// is not found is not taken for the project's own function, whether the module imports it or the function that calls it.
#[test]
fn a_name_two_imports_bind_is_not_taken_for_the_other() {
    for main in [
        "from fastlib import go\n\n\ndef main() -> int:\n    return go()\n",
        "def main() -> int:\n    from fastlib import go\n\n    return go()\n",
    ] {
        let says = |other: &str| {
            let helpers = format!("def {other}() -> int:\n    return 1\n");
            let text = format!("{main}\n\ndef other() -> int:\n    from shop.helpers import {other}\n\n    return {other}()\n");
            let files = [manifest(&[]), file("shop/__init__.py", ""), file("shop/helpers.py", &helpers), file("shop/a.py", &text)];
            whole(&read(&files), "shop.a.main")
        };
        let apart = says("went");
        assert!(apart.iter().any(|n| n["sites"][0]["not_followed"] == true), "{apart:#?}");
        assert_eq!(says("go"), apart, "{main}");
    }
}

/// A script in a package that imports its neighbour by its short name finds it where the package is configured, and changes
/// nothing of what the package's other files say, which import one another relatively.
#[test]
fn a_script_in_a_package_changes_nothing_of_the_package() {
    for (d, marked) in [("one", false), ("one", true), ("1_one", false), ("1_one", true)] {
        let with = |script: bool| {
            let mut files = vec![
                manifest(&[d, &format!("{d}/exercises")]),
                file(&format!("{d}/exercises/__init__.py"), ""),
                file(&format!("{d}/exercises/harness.py"), HARNESS),
                file(&format!("{d}/exercises/study.py"), &STUDY.replace("HARNESS", ".harness")),
                file(&format!("{d}/run.py"), "from exercises.study import study\n\nstudy().twice(1)\n"),
            ];
            files.extend(marked.then(|| file(&format!("{d}/__init__.py"), "")));
            let own = "from harness import harness\n\nharness().fit(1)\n";
            files.extend(script.then(|| file(&format!("{d}/exercises/own.py"), own)));
            said(&read(&files))
        };
        let (script, others): (BTreeSet<String>, _) = with(true).into_iter().partition(|s| s.contains("exercises.own"));
        assert!(script.contains(&format!("{d}.exercises.own -Calls-> {d}.exercises.harness.Harness.fit")), "{d} {marked}: {script:#?}");
        let without = with(false);
        assert!(without.contains(&format!("{d}.run -Calls-> {d}.exercises.study.Study.twice")), "{d} {marked}: {without:#?}");
        assert_eq!(others, without, "{d} {marked}");
    }
}

/// The ways to import a module by its name say the same of what its importer does with it, whether a file says its package is
/// one or not: a call goes to the code of that module, and where the folder is configured a base class and a type do too.
#[test]
fn every_way_to_import_a_module_names_the_same_code() {
    let uses = |import: &str, by: &str| {
        format!(
            "{import}\n\n\nclass Own({by}.Study):\n    pass\n\n\ndef best(s: {by}.Study) -> int:\n    return s.twice(1)\n\n\n\
             def main() -> None:\n    best({by}.study())\n\n\nmain()\n"
        )
    };
    for names in [["one", "two"], ["1_one", "2_two"]] {
        for (marked, configured) in [(true, true), (false, true), (true, false), (false, false)] {
            let read = |import: &str, by: &str| {
                let mut files = vec![manifest(if configured { &names } else { &[] })];
                for d in names {
                    files.extend(marked.then(|| file(&format!("{d}/exercises/__init__.py"), "")));
                    files.push(file(&format!("{d}/exercises/harness.py"), HARNESS));
                    files.push(file(&format!("{d}/exercises/study.py"), &STUDY.replace("HARNESS", ".harness")));
                    files.push(file(&format!("{d}/run.py"), &uses(import, by)));
                }
                said(&read(&files)).into_iter().filter(|s| configured || is_taken(s)).collect::<BTreeSet<String>>()
            };
            let from = read("from exercises import study", "study");
            for (kind, of, to) in [("Calls", "main", "study"), ("Inherits", "Own", "Study"), ("Takes", "best", "Study")] {
                let line = format!("{}.run.{of} -{kind}-> {}.exercises.study.{to}", names[1], names[1]);
                assert!(from.contains(&line) || !configured && !is_taken(&line), "{marked} {line}: {from:#?}");
            }
            for (import, by) in [
                ("from exercises import study as s", "s"),
                ("import exercises.study", "exercises.study"),
                ("import exercises.study as s", "s"),
                ("import exercises.harness\nimport exercises.study", "exercises.study"),
            ] {
                let said = read(import, by);
                let (more, less): (Vec<_>, Vec<_>) = (said.difference(&from).collect(), from.difference(&said).collect());
                assert!(more.is_empty() && less.is_empty(), "{names:?} {marked} {import}: more {more:#?}, less {less:#?}");
            }
        }
    }
}

/// A stub answers for the module it describes and for no other of its name: a folder says the same whether another folder, or
/// one of stubs, holds a stub of that name or not.
#[test]
fn a_stub_answers_only_for_the_module_it_describes() {
    const STUB: &str = "class Other:\n    def height(self) -> int: ...\n\ndef window(n: int) -> Other: ...\n";
    let with = |stub: &[&str]| {
        let run = "from windowing import window\n\nwindow(1).width()\n";
        let mut files = vec![manifest(&["typings", "one", "two"]), file("typings/kit.pyi", "")];
        for d in ["one", "two"] {
            files.extend([file(&format!("{d}/windowing.py"), WINDOWING), file(&format!("{d}/run.py"), run)]);
        }
        files.extend(stub.iter().map(|s| file(s, STUB)));
        said(&read(&files)).into_iter().filter(|s| s.starts_with("two.")).collect::<BTreeSet<String>>()
    };
    let without = with(&[]);
    assert!(without.contains("two.run -Calls-> two.windowing.Window.width"), "{without:#?}");
    for stubs in [vec!["one/windowing.pyi"], vec!["typings/windowing.pyi"], vec!["one/windowing.pyi", "typings/windowing.pyi"]] {
        assert_eq!(with(&stubs), without, "{stubs:?}");
    }
}

/// A module the project only describes gives its importer the types it is described with, whichever way it is described: by a
/// stub where the module would stand, in a folder of stubs, or in a package of stubs beside the code. That goes for a library's
/// module and for one of the project's own.
#[test]
fn a_module_is_read_by_the_stub_that_describes_it() {
    const STUB: &str = "from typing import TypeVar\n\nT = TypeVar(\"T\")\n\ndef keep(x: T) -> T: ...\n";
    const RUN: &str = "from kit import keep\n\n\nclass Own:\n    def by(self) -> int:\n        return 1\n\n\nkeep(Own()).by()\n";
    for (path, own) in [
        ("one/kit.pyi", false),
        ("one/kit/__init__.pyi", false),
        ("kit.pyi", false),
        ("typings/kit.pyi", false),
        ("typings/kit/__init__.pyi", false),
        ("typings/kit-stubs/__init__.pyi", false),
        ("kit-stubs/__init__.pyi", false),
        ("one/kit/__init__.pyi", true),
        ("one/kit-stubs/__init__.pyi", true),
    ] {
        let mut files = vec![manifest(&["typings"]), file("typings/other.pyi", ""), file("one/run.py", RUN), file(path, STUB)];
        // the project's own module, which without its stub does not say what it gives
        files.extend(own.then(|| file("one/kit/__init__.py", "def keep(x):\n    return [x][0]\n")));
        let said = said(&read(&files));
        assert!(said.contains("one.run -Calls-> one.run.Own.by"), "{path}: {said:#?}");
    }
}

/// The project `app` with `files`, in an environment that has the library `kit`, whose code lies in the folder `code`, and says
/// where that is.
fn with_kit(code: &str, files: Vec<(String, String)>) -> Graph {
    let things = "class Thing:\n    def size(self) -> int:\n        return 1\n\n\ndef thing() -> Thing:\n    return Thing()\n";
    let up = "../".repeat(SITE.split('/').count());
    let kit = vec![
        file("app/pyproject.toml", "[project]\nname = \"app\"\nversion = \"0\"\nrequires-python = \">=3.13\"\n"),
        file(&format!("{SITE}/_kit.pth"), &if code == SITE { String::new() } else { format!("{up}{code}\n") }),
        file(&format!("{code}/kit/__init__.py"), "from .things import thing\n"),
        file(&format!("{code}/kit/things.py"), things),
    ];
    read_at("app", &[environment("app/").to_vec(), kit, files].concat())
}

/// The environment of the project in the folder `at` (`app/`, or none), without a library.
fn environment(at: &str) -> [(String, String); 2] {
    let site = SITE.trim_start_matches("app/");
    [
        file(&format!("{at}.venv/pyvenv.cfg"), "home = /usr/bin\nversion_info = 3.13.0\ninclude-system-site-packages = false\n"),
        file(&format!("{at}{site}/README.txt"), ""),
    ]
}

/// Where the environment of `app` keeps its libraries.
const SITE: &str = if cfg!(windows) { "app/.venv/Lib/site-packages" } else { "app/.venv/lib/python3.13/site-packages" };

/// The places a library's code may lie: with the others of the environment, in a folder of its own beside them, or beside the
/// project.
fn places_of_a_library() -> [String; 3] {
    [SITE.to_string(), "app/.venv/more".to_string(), "kit/src".to_string()]
}

/// A library is the same wherever its code lies, whether the project's root holds a module of a name its folders hold too or
/// not.
#[test]
fn a_library_is_the_same_wherever_its_code_lies() {
    let run = "from kit import thing\nfrom windowing import window\n\nwindow(1).width()\nthing().size()\n";
    for root in [false, true] {
        let mut files: Vec<(String, String)> = root.then(|| file("app/windowing.py", WINDOWING)).into_iter().collect();
        for d in ["one", "two"] {
            files.extend([file(&format!("app/{d}/windowing.py"), WINDOWING), file(&format!("app/{d}/run.py"), run)]);
        }
        let [first, others @ ..] = places_of_a_library().map(|code| said(&with_kit(&code, files.clone())));
        assert!(first.contains("one.run -Calls-> kit.things.Thing.size"), "{first:#?}");
        for other in others {
            assert_eq!(other, first, "{root}");
        }
    }
}

/// A name a library has, an installed one or the standard one, is not asked of a folder that is above the file and not on the
/// search path; and a folder among the libraries that holds no package does not have the name it goes by.
#[test]
fn a_name_is_a_librarys_before_it_is_one_of_a_folder_above() {
    let run =
        "import calendar\nfrom kit import thing\nfrom windowing import window\n\nthing().size()\nwindow(1).width()\ncalendar.week()\n";
    for code in places_of_a_library() {
        let with = |more: &[(&str, &str)]| -> BTreeSet<String> {
            let mut files = vec![file("app/one/windowing.py", WINDOWING), file("app/one/deep/run.py", run)];
            files.extend(more.iter().map(|(path, text)| file(path, text)));
            said(&with_kit(&code, files)).into_iter().filter(|s| s.starts_with("one.deep.run")).collect()
        };
        let plain = with(&[]);
        for used in ["kit.things.Thing.size", "one.windowing.Window.width"] {
            assert!(plain.contains(&format!("one.deep.run -Calls-> {used}")), "{code} {used}: {plain:#?}");
        }
        let thing = "def thing() -> int:\n    return 1\n";
        assert_eq!(with(&[("app/one/kit.py", thing), ("app/one/calendar.py", CALENDAR)]), plain, "{code}");
        assert_eq!(with(&[(&format!("{SITE}/windowing/notes.py"), "")]), plain, "{code}");
    }
}

/// What a program says without its environment is among what it says with it, and with an environment that lacks the library it
/// says the same as without: a module or a package named after a library, in a folder with an `__init__.py` or without, is not
/// taken for the library where nothing says that there is one. Neither by itself, which imports the library, a part of it or
/// nothing, nor by a file beside it that imports the library.
#[test]
fn a_program_says_no_more_without_its_environment() {
    for (import, thing) in [("import kit", "kit.thing"), ("import kit.things", "kit.things.thing"), ("from kit import thing", "thing")] {
        let uses = |import: &str, gives: &str| format!("{import}\n\n\nclass Box:\n    def open(self) -> int:\n        return {gives}\n");
        let box_of = "\n\ndef box() -> Box:\n    return Box()\n";
        for own in [uses(import, &format!("{thing}().size()")), uses("", "1")] {
            for (module, marked) in [("kit.py", true), ("kit/box.py", true), ("kit.py", false), ("kit/box.py", false)] {
                let mut files = vec![
                    file(&format!("app/clients/{module}"), &(own.clone() + box_of)),
                    file("app/clients/weather.py", &uses(import, &format!("{thing}().size()"))),
                    file("app/main.py", "from clients.kit import box\nfrom clients.weather import Box\n\nbox().open()\nBox().open()\n"),
                ];
                files.extend((module != "kit.py").then(|| file("app/clients/kit/__init__.py", "from .box import box\n")));
                files.extend(marked.then(|| file("app/clients/__init__.py", "")));
                let manifest = file("app/pyproject.toml", "[project]\nname = \"app\"\nversion = \"0\"\nrequires-python = \">=3.13\"\n");
                files.insert(0, manifest);
                let without = said(&read_at("app", &files));
                assert_eq!(said(&read_at("app", &[&environment("app/")[..], &files].concat())), without, "{import} {module} {marked}");
                let with = said(&with_kit(SITE, files));
                assert!(with.contains("clients.weather.Box.open -Calls-> kit.things.thing"), "{import} {module}: {with:#?}");
                assert!(without.contains("_root.main -Calls-> clients.weather.Box.open"), "{import} {module}: {without:#?}");
                let more: Vec<&String> = without.difference(&with).collect();
                assert!(more.is_empty(), "{import} {module} {marked}: {more:#?}\n{own}");
            }
        }
    }
}

/// All the graph says of the code of `module`: its nodes, whole but for the folder the program lies in, and the edges from them.
fn whole(g: &Graph, module: &str) -> Vec<serde_json::Value> {
    let within = |id: &str| id == module || id.strip_prefix(module).is_some_and(|rest| rest.starts_with('.'));
    let nodes = g.nodes.iter().filter(|n| within(&n.id)).map(|n| {
        let mut n = serde_json::to_value(n).unwrap();
        n.as_object_mut().unwrap().remove("file");
        n
    });
    nodes.chain(g.edges.iter().filter(|e| within(&e.src)).map(|e| serde_json::to_value(e).unwrap())).collect()
}

/// Where the project does not configure the folder, what a file says that imports a library is the same, its steps and its places
/// with it, whether a module or a package beside it has the library's name or another, and whether that module takes from the
/// library what the file takes, the library itself, or nothing. So it is with the library installed, with an environment that
/// lacks it and without one, and whether the folder is a package, by a file in it or by its use, or the file's home. The call of
/// the library is said: by the place it brings, or by a step that is not followed.
#[test]
fn a_module_with_a_librarys_name_changes_nothing_of_who_imports_the_library() {
    const API: &str = "class Response:\n    def raise_for_status(self) -> None:\n        pass\n\n\n\
                       def get(url: str, timeout: int) -> Response:\n    return Response()\n";
    let site = SITE.trim_start_matches("app/");
    let library = [
        file(&format!("{site}/requests/__init__.py"), "from .api import Response, get\n"),
        file(&format!("{site}/requests/api.py"), API),
        file(&format!("{site}/requests/adapters.py"), "class Retry:\n    def __init__(self, url: str, timeout: int):\n        pass\n"),
    ];
    let environments = [vec![], environment("").to_vec(), [&environment("")[..], &library].concat()];
    for (import, get) in [
        ("import requests", "requests.get"),
        ("import requests.api", "requests.api.get"),
        ("from requests import get", "get"),
        ("from requests import Response, get", "get"),
        ("from requests.adapters import Retry", "Retry"),
    ] {
        let gives = if import.contains("Response") { "Response" } else { "object" };
        let weather = format!(
            "{import}\n\n\ndef weather() -> {gives}:\n    answer = {get}(\"https://example.org/weather\", timeout=3)\n    \
             answer.raise_for_status()\n    return answer\n"
        );
        for (module, marked, used) in [
            ("NAME.py", true, true),
            ("NAME/own.py", true, true),
            ("NAME.py", false, true),
            ("NAME/own.py", false, true),
            ("NAME.py", false, false),
            ("NAME/own.py", false, false),
        ] {
            for environment in &environments {
                let named = |name: &str, own: &str| {
                    let door = (module != "NAME.py")
                        .then(|| file(&format!("clients/{name}/__init__.py"), &format!("{own}\n\nfrom .own import fetch\n")));
                    let main = format!("from clients.{name} import fetch\nfrom clients.weather import weather\n\nfetch()\nweather()\n");
                    let mut files = vec![
                        manifest(&[]),
                        file(
                            &format!("clients/{}", module.replace("NAME", name)),
                            &format!("{own}\n\n\ndef fetch() -> int:\n    return 1\n"),
                        ),
                        file("clients/weather.py", &weather),
                    ];
                    files.extend(door.into_iter().chain(environment.iter().cloned()));
                    files.extend(marked.then(|| file("clients/__init__.py", "")));
                    files.extend(used.then(|| file("main.py", &main)));
                    whole(&read(&files), "clients.weather")
                };
                let other = named("courier", "");
                let installed = environment.len() > 2;
                let said = other.iter().any(|n| {
                    let any =
                        |field: &str, holds: &dyn Fn(&serde_json::Value) -> bool| n[field].as_array().is_some_and(|x| x.iter().any(holds));
                    any("touches", &|t| t["artifact"] == "example.org")
                        || any("sites", &|s| s["op"] == get && (installed || s["not_followed"] == true))
                        || installed && n["dst"].as_str().is_some_and(|to| to.starts_with("requests."))
                });
                assert!(said, "{import} {installed}: {other:#?}");
                for own in ["import requests", "from requests import get", ""] {
                    assert_eq!(named("requests", own), other, "{import} {module} {marked} {used} {installed} {own}");
                }
            }
        }
    }
}

/// What a module defines, by a function or by a value it makes, is what a file beside it takes, whatever the module is called: a
/// library's name brings none of the library to it.
#[test]
fn a_module_that_defines_what_is_taken_is_the_one_it_is_taken_from() {
    for defined in ["def get(url: str) -> str:\n    return url\n", "import kit\n\nget = kit.get\n"] {
        let named = |name: &str| {
            let weather = format!("import {name}\n\n\ndef weather() -> str:\n    return {name}.get(\"https://example.org/weather\")\n");
            let main = format!("import clients.{name}\nfrom clients.weather import weather\n\nweather()\n");
            let files =
                [manifest(&[]), file(&format!("clients/{name}.py"), defined), file("clients/weather.py", &weather), file("main.py", &main)];
            let says: Vec<String> = whole(&read(&files), "clients.weather").iter().map(|n| n.to_string().replace(name, "x")).collect();
            says
        };
        assert_eq!(named("requests"), named("courier"), "{defined}");
    }
}

/// A script in a folder with an `__init__.py` finds a file beside it by its short name where the configuration names the folder.
/// Where it does not, the script says all but what it does with that file, with an environment that lacks the name or without one.
#[test]
fn a_script_in_a_package_has_its_neighbour_by_the_configuration() {
    let run = "from windowing import window\n\n\nclass Own:\n    def go(self) -> int:\n        return 1\n\n\n\
               def own() -> Own:\n    return Own()\n\n\nown().go()\nwindow(1).width()\n";
    for d in ["one", "1_one"] {
        let with = |paths: &[&str], installed: bool| {
            let mut files = vec![
                manifest(paths),
                file(&format!("{d}/__init__.py"), ""),
                file(&format!("{d}/windowing.py"), WINDOWING),
                file(&format!("{d}/run.py"), run),
                file(&format!("{d}/exercises/__init__.py"), ""),
                file(&format!("{d}/exercises/harness.py"), HARNESS),
                file(&format!("{d}/exercises/study.py"), &STUDY.replace("HARNESS", ".harness")),
            ];
            files.extend(installed.then(|| environment("")).into_iter().flatten());
            said(&read(&files))
        };
        let configured = with(&[d], false);
        assert!(configured.contains(&format!("{d}.run -Calls-> {d}.windowing.Window.width")), "{configured:#?}");
        let (neighbour, others): (BTreeSet<String>, BTreeSet<String>) =
            configured.into_iter().partition(|s| s.starts_with(&format!("{d}.run -")) && s.contains(&format!("> {d}.windowing")));
        assert!(!neighbour.is_empty() && others.contains(&format!("{d}.run -Calls-> {d}.run.Own.go")), "{others:#?}");
        for installed in [true, false] {
            assert_eq!(with(&[], installed), others, "{d} {installed}");
        }
    }
}

/// A folder of tests that mirrors a package, with a folder of the package's name in it, changes nothing of what the project's
/// other files say, whether there is an environment or not.
#[test]
fn a_folder_of_tests_that_mirrors_a_package_changes_nothing_of_the_others() {
    let uses = |name: &str| format!("from {name} import window\n\n\ndef use() -> int:\n    return window(1).width()\n");
    for installed in [true, false] {
        let with = |mirrored: bool| {
            let mut files = vec![
                manifest(&[]),
                file("server/shop/__init__.py", WINDOWING),
                file("server/shop/models.py", WINDOWING),
                file("server/scripts/seed.py", &uses("shop")),
                file("server/checks/models.py", &uses("shop.models")),
            ];
            files.extend(installed.then(|| environment("")).into_iter().flatten());
            if mirrored {
                files.extend([
                    file("tests/__init__.py", ""),
                    file("tests/shop/__init__.py", ""),
                    file("tests/shop/test_cart.py", &uses("shop")),
                ]);
            }
            said(&read(&files)).into_iter().filter(|s| !s.starts_with("tests")).collect::<BTreeSet<String>>()
        };
        let alone = with(false);
        assert!(alone.iter().any(|s| s.starts_with("server.scripts.seed.use -Calls-> ") && s.ends_with("Window.width")), "{alone:#?}");
        assert_eq!(with(true), alone, "{installed}");
    }
}

/// A folder of the project is on the path the same whether the configuration puts it there or the project's environment does, as
/// for a package that is installed to be edited: also where the folders beside it share a name with the root.
#[test]
fn a_folder_is_on_the_path_whichever_way_the_project_says_it() {
    let site = if cfg!(windows) { ".venv/Lib/site-packages" } else { ".venv/lib/python3.13/site-packages" };
    let up = "../".repeat(site.split('/').count());
    for kit in ["libs/kit", "my-libs/kit"] {
        for root in [false, true] {
            let project = |installed: bool| {
                let run = "from windowing import window\nfrom thing import harness\nfrom thing.harness import Harness\n\n\n\
                           class Own(Harness):\n    pass\n\n\nwindow(1).width()\nharness().fit(1)\n";
                let named = if installed { String::new() } else { format!("\n[tool.ty.environment]\nextra-paths = [\"{kit}\"]\n") };
                let mut files = vec![
                    file("pyproject.toml", &format!("[project]\nname = \"a\"\nversion = \"0\"\nrequires-python = \">=3.13\"\n{named}")),
                    file(".venv/pyvenv.cfg", "home = /usr/bin\nversion_info = 3.13.0\ninclude-system-site-packages = false\n"),
                    file(&format!("{site}/_kit.pth"), &if installed { format!("{up}{kit}\n") } else { String::new() }),
                    file(&format!("{kit}/thing/__init__.py"), "from .harness import harness\n"),
                    file(&format!("{kit}/thing/harness.py"), HARNESS),
                ];
                files.extend(root.then(|| file("windowing.py", WINDOWING)));
                for d in ["one", "two"] {
                    files.extend([file(&format!("{d}/windowing.py"), WINDOWING), file(&format!("{d}/run.py"), run)]);
                }
                said(&read(&files))
            };
            let configured = project(false);
            assert!(configured.iter().any(|s| s.starts_with("one.run -Calls->") && s.ends_with(".fit")), "{configured:#?}");
            assert!(configured.contains("two.run -Calls-> two.windowing.Window.width"), "{configured:#?}");
            assert_eq!(project(true), configured, "{kit} {root}");
        }
    }
}

/// Tests in folders named as the package they test, or in a file of that name, say the same as tests in folders of other names:
/// a path that does not hold the whole of the name a test imports is not the one the test runs with.
#[test]
fn tests_that_mirror_a_package_name_the_package() {
    for src in ["", "src/"] {
        let project = |mirror: &str| {
            let text = "from shop.cart import window\n\n\ndef test_window() -> None:\n    assert window(1).width() == 1\n";
            let mut files = vec![
                manifest(&[]),
                file(&format!("{src}shop/__init__.py"), ""),
                file(&format!("{src}shop/cart.py"), WINDOWING),
                file("tests/unit/test_cart.py", text),
            ];
            files.extend((!mirror.is_empty()).then(|| file(mirror, "")));
            said(&read(&files)).into_iter().filter(|s| s.contains("test_window -")).collect::<BTreeSet<String>>()
        };
        let apart = project("");
        assert!(apart.contains("tests.unit.test_cart.test_window -Calls-> shop.cart.Window.width"), "{apart:#?}");
        for mirror in ["tests/shop.py", "tests/shop/__init__.py", "tests/unit/shop.py", "tests/unit/shop/__init__.py"] {
            assert_eq!(project(mirror), apart, "{src:?} {mirror}");
        }
    }
}

/// No folder above the project is asked: what stands beside the project changes nothing of what it says.
#[test]
fn what_stands_beside_the_project_is_not_the_projects() {
    let run = "from windowing import window\n\nwindow(1).width()\n";
    let project = |under: &str| {
        let at = |(path, text): (String, String)| (format!("{under}{path}"), text);
        vec![at(manifest(&[])), at(file("one/windowing.py", WINDOWING)), at(file("one/run.py", run)), at(file("two/run.py", run))]
    };
    let alone = said(&read(&project("")));
    let mut beside = project("app/");
    beside.push(file("windowing.py", WINDOWING));
    assert_eq!(said(&read_at("app", &beside)), alone);
}

/// How the configuration of a TypeScript folder has its aliases.
#[derive(Clone, Copy, Debug)]
enum Aliases {
    /// It writes them.
    Written,
    /// It extends a file that writes them.
    Extended,
    /// It extends a list, of which an earlier file writes others and a later one extends the file that writes them.
    Listed,
    /// It extends one file that all folders extend, which counts them from the folder of the one that is asked.
    Shared,
    /// It writes them from the `baseUrl` of one it extends.
    Based,
}

impl Aliases {
    /// The configuration of the folder `d`, and the files beside the folder that it extends, for the alias `@/` of the folder.
    fn files(&self, d: &str) -> Vec<(String, String)> {
        let paths = |to: &str| format!("\"compilerOptions\": {{\"paths\": {{\"@/*\": [\"{to}/*\"]}}}}");
        let file = |path: String, text: String| (path, format!("{{{text}}}"));
        let extends = |of: &str| file(format!("{d}/tsconfig.json"), format!("\"extends\": {of}"));
        match self {
            Aliases::Written => vec![file(format!("{d}/tsconfig.json"), paths("."))],
            Aliases::Extended => {
                vec![extends(&format!("\"../tsconfig.{d}.json\"")), file(format!("tsconfig.{d}.json"), paths(&format!("./{d}")))]
            }
            Aliases::Listed => vec![
                extends(&format!("[\"../tsconfig.none.json\", \"../tsconfig.of.{d}.json\"]")),
                file("tsconfig.none.json".to_string(), paths("./nowhere")),
                file(format!("tsconfig.of.{d}.json"), format!("\"extends\": \"./tsconfig.{d}.json\"")),
                file(format!("tsconfig.{d}.json"), paths(&format!("./{d}"))),
            ],
            Aliases::Shared => {
                vec![extends("\"../tsconfig.shared.json\""), file("tsconfig.shared.json".to_string(), paths("${configDir}"))]
            }
            Aliases::Based => vec![
                file(format!("{d}/tsconfig.json"), format!("\"extends\": \"../tsconfig.base.json\", {}", paths(&format!("./{d}")))),
                file("tsconfig.base.json".to_string(), "\"compilerOptions\": {\"baseUrl\": \".\"}".to_string()),
            ],
        }
    }
}

/// A TypeScript program with the folders `present`, each a module `utils` and one that imports it as `spec`, with `aliases` for
/// how its configuration has its aliases, and none where it has none. `root` says whether the root's configuration gives the
/// alias as well, for the folder `one`.
fn typescript(present: &[&str], spec: &str, aliases: Option<Aliases>, root: bool) -> Graph {
    const UTILS: &str = "export class Harness {\n  fit(n: number): number {\n    return n\n  }\n}\n\nexport function harness(): Harness {\n  return new Harness()\n}\n";
    let mut files = vec![("package.json".to_string(), "{\"name\": \"course\", \"version\": \"1.0.0\"}".to_string())];
    let shared = "{\"compilerOptions\": {\"baseUrl\": \"./one\", \"paths\": {\"@/*\": [\"./*\"]}}}";
    files.push(("tsconfig.json".to_string(), if root { shared } else { "{}" }.to_string()));
    for d in present {
        files.extend(aliases.map_or_else(|| vec![(format!("{d}/tsconfig.json"), "{}".to_string())], |a| a.files(d)));
        files.push((format!("{d}/utils.ts"), UTILS.to_string()));
        let main =
            format!("import {{ harness }} from '{spec}'\n\nexport function main(): number {{\n  return harness().fit(1)\n}}\n\nmain()\n");
        files.push((format!("{d}/main.ts"), main));
    }
    read(&files)
}

/// TypeScript: two folders with a module `utils`, imported relatively or by an alias each folder's configuration gives, say
/// together what each says alone, and the same whichever way the configuration has the alias.
#[test]
fn two_typescript_folders_are_the_union_of_each_alone() {
    let relative = said(&typescript(&["one", "two"], "./utils", None, false));
    let uses = |g: &Graph, d: &str| between(g, d, d).iter().any(|(a, b)| a.ends_with("main.main") && b.ends_with("utils.Harness.fit"));
    for aliases in [Aliases::Written, Aliases::Extended, Aliases::Listed, Aliases::Shared, Aliases::Based] {
        for root in [false, true] {
            let both = typescript(&["one", "two"], "@/utils", Some(aliases), root);
            let each: BTreeSet<String> =
                ["one", "two"].iter().flat_map(|d| said(&typescript(&[d], "@/utils", Some(aliases), root))).collect();
            assert_eq!(said(&both), each, "{aliases:?} {root}");
            assert_eq!(said(&both), relative, "{aliases:?} {root}");
            assert!(uses(&both, "one") && uses(&both, "two"), "{aliases:?} {root}");
        }
    }
}

/// A folder's own configuration is the whole of what gives it aliases: where that has none and extends none, what the folder
/// says is the same whether a configuration above it gives the alias or not.
#[test]
fn a_typescript_configuration_has_nothing_of_the_one_above_it() {
    let (with, without) = (typescript(&["one", "two"], "@/utils", None, true), typescript(&["one", "two"], "@/utils", None, false));
    assert_eq!(said(&with), said(&without));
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

/// A folder the code puts on `sys.path`. The program is a file in `one/deep`, a script, a notebook or a test, that puts the folder
/// `tools` on the path and imports modules by their names; `beside.py`, which it imports; `brought.py` in `tools`, which it imports
/// too; and `apps/main.py`, which imports it. Each of them imports those modules, and `leans.py` only `beside.py`. Drawn is what each
/// folder holds, how the line is written and where it stands.
mod put {
    use super::*;
    use proptest::prelude::*;

    /// The modules a file imports, by their names: two that stand alone and two of a package.
    const MODULES: [&str; 4] = ["check", "rows", "shop.cart", "shop.pay"];

    fn last(module: &str) -> &str {
        module.rsplit('.').next().unwrap()
    }

    fn class(module: &str) -> String {
        last(module)[..1].to_uppercase() + &last(module)[1..]
    }

    /// The code of a module: a class, and a function that gives a value of it.
    fn code(module: &str) -> String {
        let (class, name) = (class(module), last(module));
        some_code(module) + &format!("\n\ndef make_{name}() -> {class}:\n    return {class}()\n")
    }

    /// The class alone.
    fn some_code(module: &str) -> String {
        format!("class {}:\n    def by(self) -> int:\n        return 1\n", class(module))
    }

    /// How a file imports a module and names what it takes from it.
    #[derive(Clone, Copy, Debug)]
    enum Takes {
        From,
        Whole,
        Renamed,
        Module,
    }

    impl Takes {
        fn import(self, module: &str) -> String {
            let name = last(module);
            match (self, module.rsplit_once('.')) {
                (Takes::Module, Some((package, _))) => format!("from {package} import {name}\n"),
                (Takes::Whole, _) | (Takes::Module, None) => format!("import {module}\n"),
                (Takes::From, _) => format!("from {module} import {}, make_{name}\n", class(module)),
                (Takes::Renamed, _) => format!("import {module} as the_{name}\n"),
            }
        }

        /// What a file does with a module: a base, a type of a signature, and a call of what a function of it gives.
        fn uses(self, module: &str) -> String {
            let (name, class) = (last(module), class(module));
            let by = match self {
                Takes::From => String::new(),
                Takes::Whole => format!("{module}."),
                Takes::Renamed => format!("the_{name}."),
                Takes::Module => format!("{name}."),
            };
            // the name the file has for the module means something else in a function
            let again = by.split('.').next().filter(|bound| !bound.is_empty());
            let again = again
                .map(|bound| format!("\n\ndef again_{name}({bound}: list) -> int:\n    return {bound}.count(1)\n"))
                .unwrap_or_default();
            format!(
                "\n\nclass Own{class}({by}{class}):\n    pass\n\n\ndef use_{name}(x: {by}{class}) -> int:\n    return x.by()\n\n\n\
                 def go_{name}() -> int:\n    return {by}make_{name}().by()\n\n\n\
                 def lend_{name}() -> {by}{class}:\n    return {by}make_{name}()\n{again}"
            )
        }

        /// Whether a folder that holds `holds` answers for all the file asks by the first name `top`: none of its imports fails there,
        /// as one from a module without the name does, and something it takes is there.
        fn is_answered(self, holds: &Holds, top: &str) -> bool {
            MODULES.iter().filter(|m| m.split('.').next() == Some(top) && holds.is_there(m)).fold(None, |so_far, m| {
                let is_whole = holds.modules.contains(m);
                let is_told = match self {
                    // a module without each of its names, from which they are imported
                    Takes::From if !is_whole => Some(false),
                    Takes::From => Some(true),
                    // the module itself, of its package
                    Takes::Module if m.contains('.') => Some(true),
                    // the module whole, of which something is used
                    _ => (is_whole || holds.part.contains(m)).then_some(true),
                };
                if so_far == Some(false) {
                    so_far
                } else {
                    is_told.or(so_far)
                }
            }) == Some(true)
        }
    }

    /// The file that imports what the folder holds.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Kind {
        Script,
        Notebook,
        /// A notebook with the name of a module it imports.
        Named,
        Test,
    }

    impl Kind {
        fn is_notebook(self) -> bool {
            matches!(self, Kind::Notebook | Kind::Named)
        }

        /// The file, and the module the graph has it as.
        fn at(self) -> (&'static str, &'static str) {
            match self {
                Kind::Script => ("one/deep/run.py", "one.deep.run"),
                Kind::Notebook => ("one/deep/book.ipynb", "one.deep.book"),
                Kind::Named => ("one/deep/check.ipynb", "one.deep.check"),
                Kind::Test => ("one/deep/test_run.py", "one.deep.test_run"),
            }
        }

        /// The file whose cells, or whose text, are `parts`.
        fn file(self, parts: &[&str]) -> (String, String) {
            let text = if self.is_notebook() { notebook(parts) } else { parts.concat() };
            file(self.at().0, &text)
        }
    }

    /// Every way a file in a folder `up` folders below the root writes the folder `d` of it, with what it needs above that.
    fn ways(kind: Kind, up: usize, d: &str) -> Vec<(String, String)> {
        let way = |above: &str, folder: &str| (above.to_string(), folder.to_string());
        let parent = ".parent".repeat(up);
        if kind.is_notebook() {
            let to = "../".repeat(up);
            return vec![
                way("", &format!("\"{to}{d}\"")),
                way("", &format!("str(Path(\"{to}\").resolve() / \"{d}\")")),
                way("", &format!("str(Path.cwd(){parent} / \"{d}\")")),
                way(&format!("ROOT = Path().resolve(){parent}\n"), &format!("os.path.join(str(ROOT), \"{d}\")")),
                way("", &format!("os.path.abspath(os.path.join(os.getcwd(), \"{to}{d}\"))")),
            ];
        }
        let to = "\"..\", ".repeat(up);
        vec![
            way("", &format!("str(Path(__file__).resolve().parents[{up}] / \"{d}\")")),
            way("", &format!("os.path.join(os.path.dirname(os.path.abspath(__file__)), {to}\"{d}\")")),
            way("", &format!("f\"{{Path(__file__).parent{parent}}}/{d}\"")),
            way(&format!("HERE = Path(__file__).resolve().parent\nROOT = HERE{parent}\n"), &format!("str(ROOT / \"{d}\")")),
            way(
                &format!("\n\ndef root() -> Path:\n    return Path(__file__).resolve().parents[{up}]\n\n\n"),
                &format!("str(root()) + \"/{d}\""),
            ),
            // what another file says
            way("from places import ROOT\n", &format!("str(ROOT / \"{d}\")")),
            // counted from the root, where the file's own folder has no such folder
            way("", &format!("\"{d}\"")),
            way("", &format!("os.path.normpath(\"./{d}\")")),
        ]
    }

    /// Every way to write that the folders `FOLDERS`, or each `FOLDER` of them, go on the path; the last gives each a name first.
    const FORMS: [&str; 14] = [
        "for d in [FOLDERS]:\n    sys.path.insert(0, d)\n",
        "sys.path.insert(1, FOLDER)\n",
        "sys.path.append(FOLDER)\n",
        "sys.path.extend([FOLDERS])\n",
        "sys.path += [FOLDERS]\n",
        "sys.path[:0] = [FOLDERS]\n",
        "sys.path = [FOLDERS, *sys.path]\n",
        "sys.path = sys.path + [FOLDERS]\n",
        "sys.path = [FOLDERS]\n",
        "import site\nsite.addsitedir(FOLDER)\n",
        "import sys as system\nsystem.path.append(FOLDER)\n",
        "from sys import path\npath.insert(0, FOLDER)\n",
        "if FOLDER not in sys.path:\n    sys.path.insert(0, FOLDER)\n",
        "folderN = FOLDER\nsys.path.append(folderN)\n",
    ];

    /// The line of the form `form` that puts `folders` on the path.
    fn line(form: &str, folders: &[&str]) -> String {
        match form {
            _ if form.contains("FOLDERS") => form.replace("FOLDERS", &folders.join(", ")),
            _ => (0..).zip(folders).map(|(n, d)| form.replace("FOLDER", d).replace('N', &format!("_{n}"))).collect(),
        }
    }

    /// Where the line stands.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Stands {
        /// Above the imports of the file, and below them.
        Above,
        Below,
        /// In a function that is called, and in one that is not.
        Called,
        Defined,
        /// Under a condition, and where an import fails.
        Under,
        Fails,
        /// Above the imports, and taken off again below them.
        Off,
        /// In a file that the file imports, in the one that imports it, in the `conftest.py` of the folder above, and in the
        /// `__init__.py` of its own.
        Imported,
        Importing,
        Shared,
        Package,
    }

    const STANDS: [Stands; 11] = [
        Stands::Above,
        Stands::Below,
        Stands::Called,
        Stands::Defined,
        Stands::Under,
        Stands::Fails,
        Stands::Off,
        Stands::Imported,
        Stands::Importing,
        Stands::Shared,
        Stands::Package,
    ];

    /// What a folder holds: modules, some of them with a part of their names or with nothing in them, and a package of some, by an
    /// `__init__.py` or without one.
    #[derive(Clone, Debug)]
    struct Holds {
        modules: Vec<&'static str>,
        part: Vec<&'static str>,
        hollow: Vec<&'static str>,
        marked: bool,
    }

    impl Holds {
        const NOTHING: Holds = Holds { modules: vec![], part: vec![], hollow: vec![], marked: false };

        /// The folder `d`, with files nothing imports: one of code, so that it is there, and the weights of a model, whose name ends
        /// as that of a file by which an environment names folders of libraries.
        fn files(&self, d: &str) -> Vec<(String, String)> {
            let mut files = vec![file(&format!("{d}/aside.py"), ""), file(&format!("{d}/model.pth"), "../other\n../../other\n")];
            let at = |m: &str, code: String| file(&format!("{d}/{}.py", m.replace('.', "/")), &code);
            files.extend(self.modules.iter().map(|m| at(m, code(m))));
            files.extend(self.part.iter().map(|m| at(m, some_code(m))));
            files.extend(self.hollow.iter().map(|m| at(m, String::new())));
            files.extend(self.marked.then(|| file(&format!("{d}/shop/__init__.py"), "")));
            files
        }

        fn is_there(&self, module: &str) -> bool {
            [&self.modules, &self.part, &self.hollow].iter().any(|m| m.contains(&module))
        }

        /// Whether something is there by the first name `top`.
        fn has_some(&self, top: &str) -> bool {
            top == "shop" && self.marked || MODULES.iter().any(|m| m.split('.').next() == Some(top) && self.is_there(m))
        }

        /// The same without what of it `is_out` says.
        fn without(&self, is_out: impl Fn(&str) -> bool) -> Holds {
            let left = |modules: &[&'static str]| modules.iter().copied().filter(|m| !is_out(m)).collect();
            let [modules, part, hollow] = [&self.modules, &self.part, &self.hollow].map(|m| left(m));
            Holds { modules, part, hollow, marked: self.marked && !is_out("shop") }
        }
    }

    fn holds() -> impl Strategy<Value = Holds> {
        // of each module: not there, with nothing in it, with a part of its names, or whole
        let each = proptest::collection::vec(0..8, MODULES.len());
        (each, any::<bool>()).prop_map(|(each, marked)| {
            let those = |is: fn(i32) -> bool| MODULES.into_iter().zip(&each).filter(|(_, n)| is(**n)).map(|(m, _)| m).collect();
            Holds { modules: those(|n| n > 2), part: those(|n| n == 2), hollow: those(|n| n == 1), marked }
        })
    }

    /// What a folder holds that mostly holds nothing.
    fn few() -> impl Strategy<Value = Holds> {
        prop_oneof![2 => Just(Holds::NOTHING), 1 => holds()]
    }

    /// A program, with the folder it puts on the path and another.
    #[derive(Clone, Debug)]
    struct Drawn {
        kind: Kind,
        takes: Takes,
        /// The folder's name: one an import can write, one it cannot, and one below another.
        d: &'static str,
        added: Holds,
        other: Holds,
        /// What the folder of the file holds, the one above it, and the root.
        home: Holds,
        above: Holds,
        root: Holds,
        /// Whether the folder of the file holds an `__init__.py`, so that names are counted from the one above it.
        packed: bool,
        form: &'static str,
        way: prop::sample::Index,
        stands: Stands,
    }

    prop_compose! {
        fn drawn()(
            kind in prop::sample::select(vec![Kind::Script, Kind::Notebook, Kind::Named, Kind::Test]),
            takes in prop::sample::select(vec![Takes::From, Takes::Whole, Takes::Renamed, Takes::Module]),
            d in prop::sample::select(vec!["tools", "2_tools", "ext/tools"]),
            added in holds(), other in holds(), home in few(), above in few(), root in few(), packed in any::<bool>(),
            form in prop::sample::select(FORMS.to_vec()), way in any::<prop::sample::Index>(), stands in prop::sample::select(STANDS.to_vec()),
        ) -> Drawn {
            // no file imports a notebook, and none is read that lies in a package
            let stands = match stands {
                Stands::Importing | Stands::Package if kind.is_notebook() => Stands::Above,
                _ => stands,
            };
            let packed = stands == Stands::Package || packed && !kind.is_notebook() && stands != Stands::Importing;
            let home = home.without(|m| kind == Kind::Named && m == "check");
            Drawn { kind, takes, d, added, other, home, above, root, packed, form, way, stands }
        }
    }

    impl Drawn {
        /// The line that puts `folders` of the root on the path, for a file `up` folders below it, with what it needs above it. For
        /// none of them it is no such line.
        fn line(&self, kind: Kind, up: usize, folders: &[&str]) -> (String, String) {
            if folders.is_empty() {
                return ("import sys\n".to_string(), "pass\n".to_string());
            }
            let ways: Vec<(String, String)> = folders
                .iter()
                .map(|d| {
                    let ways = ways(kind, up, d);
                    ways[self.way.index(ways.len())].clone()
                })
                .collect();
            let written: Vec<&str> = ways.iter().map(|(_, folder)| folder.as_str()).collect();
            (format!("import os\nimport sys\nfrom pathlib import Path\n{}\n", ways[0].0), line(self.form, &written))
        }

        /// Whether `apps/main.py` imports the file. No file imports a notebook; and one in a package that is imported by its whole
        /// name has its own name counted from the root.
        fn is_led_to(&self) -> bool {
            !self.kind.is_notebook() && !self.packed
        }

        /// Whether the file is in a program with the line: a test runner loads a `conftest.py` for a test alone.
        fn is_in(&self) -> bool {
            self.stands != Stands::Shared || self.kind == Kind::Test
        }

        /// The program that puts `folders` on the path, in a project that configures the folders `configured`.
        fn program(&self, configured: &[&str], folders: &[&str]) -> Graph {
            // with one of a name that a package has not
            let absent = "try:\n    from shop import absent\nexcept ImportError:\n    pass\n";
            let imports: String = MODULES.iter().map(|m| self.takes.import(m)).chain([absent.to_string()]).collect();
            let uses: String = MODULES.iter().map(|m| self.takes.uses(m)).collect();
            let within = |head: &str, line: &str| {
                let line: String = line.lines().map(|l| format!("    {l}\n")).collect();
                format!("{head}:\n{line}\n\n")
            };
            let (above, line) = self.line(self.kind, 2, folders);
            // a file of a package takes what stands beside it relatively
            let from = if self.packed { "from . " } else { "" };
            let own = match self.stands {
                Stands::Above => vec![above, line, imports.clone()],
                Stands::Below => vec![above, imports.clone(), line],
                Stands::Called => vec![above, format!("{}put()\n", within("def put() -> None", &line)), imports.clone()],
                Stands::Defined => vec![above, within("def put() -> None", &line), imports.clone()],
                Stands::Under => vec![above, within("if len(sys.argv) > 3", &line), imports.clone()],
                Stands::Fails => vec![above, format!("try:\n    import check\n{}", within("except ImportError", &line)), imports.clone()],
                Stands::Off => vec![above, line, imports.clone(), "sys.path.pop(0)\n".to_string()],
                Stands::Imported => vec![format!("{from}import context\n"), imports.clone()],
                _ => vec![imports.clone()],
            };
            let own: Vec<String> = own.into_iter().chain([format!("{from}import beside\nimport brought\n"), uses.clone()]).collect();
            let own: Vec<&str> = own.iter().map(String::as_str).collect();
            let leans = MODULES.map(last).map(|m| format!("\n\ndef go_{m}() -> int:\n    return beside.lend_{m}().by()\n")).concat();
            let elsewhere = |stands: Stands, up: usize| {
                let (above, line) = self.line(Kind::Script, up, folders);
                if self.stands == stands {
                    above + &line
                } else {
                    String::new()
                }
            };
            let run = if self.is_led_to() { format!("import {}\n", self.kind.at().1) } else { String::new() };
            let mut files = vec![
                manifest(configured),
                self.kind.file(&own),
                file("one/deep/beside.py", &format!("{imports}{uses}")),
                file("one/deep/context.py", &elsewhere(Stands::Imported, 2)),
                file("one/conftest.py", &elsewhere(Stands::Shared, 1)),
                file("apps/main.py", &format!("{}{run}{imports}{uses}", elsewhere(Stands::Importing, 1))),
                file("one/deep/leans.py", &format!("{from}import beside\n{leans}")),
                file("places.py", "from pathlib import Path\n\nROOT = Path(__file__).resolve().parent\n"),
                file("three/look.py", &format!("{imports}{uses}")),
                file(&format!("{}/brought.py", self.d), &format!("{imports}{uses}")),
            ];
            files.extend(self.packed.then(|| file("one/deep/__init__.py", &elsewhere(Stands::Package, 2))));
            for (d, holds) in
                [(self.d, &self.added), ("other", &self.other), ("one/deep", &self.home), ("one", &self.above), (".", &self.root)]
            {
                files.extend(holds.files(d));
            }
            read(&files)
        }
    }

    /// The folder in which a file finds `module`, by what the folders near it hold, the nearest first, and what those hold that are
    /// places for it because of the line, each with its name. All that the file asks for by one first name is asked of one place.
    fn found<'h>(
        takes: Takes,
        near: &[(&'h Holds, &'h str)],
        places: &[(&'h Holds, &'h str)],
        module: &str,
    ) -> Option<(&'h Holds, &'h str)> {
        let top = module.split('.').next().unwrap();
        let found = near.iter().find(|(holds, _)| holds.is_there(module)).copied().or_else(|| {
            let mut holding = places.iter().filter(|(holds, _)| takes.is_answered(holds, top));
            holding.next().filter(|_| holding.next().is_none() && !near.iter().any(|(holds, _)| holds.has_some(top))).copied()
        });
        found.filter(|(holds, _)| holds.is_there(module))
    }

    /// The uses the code of `g` has of the program's own code, but for those of the line's: a call or a type in one of the files
    /// that import the modules, and where it ends.
    fn uses(g: &Graph) -> BTreeSet<(String, String, String)> {
        let own: BTreeSet<&str> = g.nodes.iter().filter(|n| !n.library && n.kind != NodeKind::External).map(|n| n.id.as_str()).collect();
        let of_line = |id: &str| [".put", ".root", ".places", ".places.ROOT"].iter().any(|f| id.ends_with(f));
        let edges = g.edges.iter().filter(|e| e.kind != EdgeKind::Contains && own.contains(e.dst.as_str()));
        edges.filter(|e| !of_line(&e.src) && !of_line(&e.dst)).map(|e| (e.src.clone(), format!("{:?}", e.kind), e.dst.clone())).collect()
    }

    /// The uses that code of the module `id` has.
    fn of(uses: &BTreeSet<(String, String, String)>, id: &str) -> BTreeSet<(String, String, String)> {
        uses.iter().filter(|(src, ..)| src.strip_prefix(id).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))).cloned().collect()
    }

    /// The folders whose `module` the module `id` calls: by the function it takes from there, and by what that gives.
    fn called(uses: &BTreeSet<(String, String, String)>, id: &str, module: &str) -> [BTreeSet<String>; 2] {
        let to = |end: String| -> BTreeSet<String> {
            let from = format!("{id}.go_{}", last(module));
            uses.iter()
                .filter(|(src, kind, _)| *src == from && kind == "Calls")
                .filter_map(|(.., dst)| dst.strip_suffix(&end))
                .map(String::from)
                .collect()
        };
        [to(format!(".{module}.make_{}", last(module))), to(format!(".{module}.{}.by", class(module)))]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        /// An addition adds: every use a program has without such a line it has with it, to the same file, whatever the folders hold,
        /// however the line is written and wherever it stands.
        #[test]
        fn an_addition_adds(d in drawn(), two in any::<bool>()) {
            // of a package that stands at the root and in the added folder, a file in that folder is told either
            let d = Drawn { root: d.root.without(|m| m.starts_with("shop")), ..d };
            let folders: &[&str] = if two { &[d.d, "other"] } else { &[d.d] };
            let (with, without) = (uses(&d.program(&[], folders)), uses(&d.program(&[], &[])));
            let gone: Vec<_> = without.difference(&with).collect();
            prop_assert!(gone.is_empty(), "{:#?}", gone);
            // a file that no program with the line contains says what it says without it
            prop_assert_eq!(of(&with, "three.look"), of(&without, "three.look"));
        }

        /// A module that one place holds, and nothing the file has without it, is found there: by the file with the line, by one that
        /// leads to it and by those that either leads to, whichever of them has the line. Of two places that answer neither does, and
        /// one in which an import fails, or that has nothing the file takes, is none. Where one search path says all that of the
        /// file and of those it leads to, what the names give is found as well, by the file that leans on it too.
        #[test]
        fn a_name_one_place_holds_is_found_there(d in drawn(), two in any::<bool>()) {
            // a package that stands in two folders near the file may leave it without its types, with the line or without it; and what
            // a module near the file has not may be told of another with its name
            let lacks = |m: &str| {
                let each = [&d.added, &d.other, &d.home, &d.above, &d.root];
                each.iter().any(|holds| holds.is_there(m) && !holds.modules.contains(&m))
            };
            let alone = |holds: &Holds| holds.without(|m| m.starts_with("shop") || lacks(m));
            let d = Drawn { home: alone(&d.home), above: alone(&d.above), root: alone(&d.root), ..d };
            let folders: &[&str] = if two { &[d.d, "other"] } else { &[d.d] };
            let with = uses(&d.program(&[], folders));
            let (added, other, root) = ((&d.added, d.d), (&d.other, "other"), (&d.root, "_root"));
            let mut near = vec![(&d.home, "one.deep"), (&d.above, "one"), root];
            // names are counted from above a package, which a folder is by its `__init__.py` or by a file that names it
            if d.packed {
                near.remove(0);
            } else if d.is_led_to() {
                near.rotate_right(1);
            }
            let places: &[(&Holds, &str)] = if !d.is_in() { &[] } else if two { &[added, other] } else { &[added] };
            let near_added = [added, root];
            let find = |near: &[(&Holds, &str)], module: &str| {
                found(d.takes, near, places, module).map(|(holds, at)| (at.replace('/', "."), holds.modules.contains(&module), holds.part.contains(&module)))
            };
            // one search path has one file by a name, and a package with an `__init__.py` before the folders of its name
            let one_path = |m: &&str| {
                let (run, top) = (find(&near, m), m.split('.').next().unwrap());
                run == find(&near_added, m) && places.iter().filter(|(holds, _)| holds.has_some(top)).count() <= run.iter().count()
            };
            let is_typed = MODULES.iter().all(one_path);
            let of_added = format!("{}.brought", d.d.replace('/', "."));
            for module in MODULES {
                let within = |near| -> BTreeSet<String> { find(near, module).filter(|(_, has, _)| *has).map(|(at, ..)| at).into_iter().collect() };
                let (run, brought, main) = (within(&near), within(&near_added), within(&[root]));
                let is_said = |said: &BTreeSet<String>, is_all: bool, expected| said.is_subset(expected) && (!is_all || said == expected);
                for (id, expected) in [(d.kind.at().1, &run), ("one.deep.beside", &run), (&of_added, &brought), ("apps.main", &main)] {
                    if id == "apps.main" && !d.is_led_to() {
                        continue;
                    }
                    let [takes, gives] = called(&with, id, module);
                    let by_name = is_typed || matches!(d.takes, Takes::From);
                    prop_assert!(is_said(&takes, by_name, expected), "{} in {}: {:?}, not {:?}", module, id, takes, expected);
                    prop_assert!(is_said(&gives, is_typed, expected), "what {} gives in {}: {:?}, not {:?}", module, id, gives, expected);
                }
                // what is lent is of the class, which a module with a part of its names has
                let run: BTreeSet<String> = find(&near, module).filter(|(_, has, part)| *has || *part).map(|(at, ..)| at).into_iter().collect();
                let gives = &called(&with, "one.deep.leans", module)[1];
                prop_assert!(is_said(gives, is_typed, &run), "{} by what beside.py lends: {:?}, not {:?}", module, gives, run);
            }
        }

        /// The line says what the configuration says of a folder that no other holds a name of, and that has each: every use the program has with the
        /// folder among the project's `extra-paths`, but for those of a file no program with the line contains. So every form, every
        /// way to write the folder and every place where the line can stand say the same.
        #[test]
        fn a_line_says_what_the_configuration_says(d in drawn()) {
            let whole = d.added.without(|m| m != "shop" && !d.added.modules.contains(&m));
            let added = whole.without(|m| m.starts_with("shop") && !d.takes.is_answered(&whole, "shop"));
            let d = Drawn { added, home: Holds::NOTHING, above: Holds::NOTHING, root: Holds::NOTHING, other: Holds::NOTHING, ..d };
            let (with, configured) = (uses(&d.program(&[], &[d.d])), uses(&d.program(&[d.d], &[])));
            for id in [d.kind.at().1, "one.deep.beside", "one.deep.leans", "apps.main", &format!("{}.brought", d.d.replace('/', "."))] {
                if d.is_in() && (id != "apps.main" || d.is_led_to()) {
                    prop_assert_eq!(of(&with, id), of(&configured, id), "{}", id);
                }
            }
        }
    }

    /// Two modules of a package that import one another: a promise that both keep, and calls through what ty has to know a type as
    /// one for, an overload, a bound of a type variable, and `isinstance` with an enum.
    const BASE: &str = r#"from typing import TYPE_CHECKING, TypeVar, overload

if TYPE_CHECKING:
    from LIMITS import Level, Limit


class Rule:
    def join(self, other: "Limit") -> "Limit":
        raise NotImplementedError


T = TypeVar("T", bound="Limit")


def same(x: T) -> T:
    return x


@overload
def show(x: "Limit") -> "Limit": ...
@overload
def show(x: None) -> None: ...
def show(x):
    return x


def some() -> "Level | int":
    return 1
"#;

    const LIMITS: &str = r#"from enum import Enum

from CONTEXT import check
from BASE import Rule, same, show, some
from check import make_check


class Level(Enum):
    LOW = 1

    def by_some(self) -> None: ...


class Limit(Rule):
    def join(self, other: "Limit") -> "Limit":
        return other

    def by_same(self) -> None: ...

    def by_show(self) -> None: ...


def main() -> None:
    make_check().by()
    check.make_check()
    same(Limit()).by_same()
    show(Limit()).by_show()
    x = some()
    if isinstance(x, Level):
        x.by_some()
"#;

    /// The package at the root or in `src`, `top`, with the names of its modules written relatively or whole; `line` stands in the file
    /// at `stands`.
    fn round(top: &str, whole: bool, stands: &str, configured: &[&str], line: &str) -> Graph {
        let of = |module: &str| if whole { format!("app.deep.{module}") } else { format!(".{module}") };
        let at = |path: &str, text: &str| file(&format!("{top}{path}"), &format!("{}{text}", if path == stands { line } else { "" }));
        let main = "from app.deep import limits\nfrom check import make_check\n\n\n\
                    def main() -> None:\n    limits.main()\n    make_check().by()\n";
        read(&[
            manifest(configured),
            file("tools/check.py", &code("check")),
            at("app/__init__.py", ""),
            at("app/deep/__init__.py", ""),
            at("app/deep/context.py", "import check\n"),
            at("app/deep/base.py", &BASE.replace("LIMITS", &of("limits"))),
            at("app/deep/limits.py", &LIMITS.replace("CONTEXT", &of("context")).replace("BASE", &of("base"))),
            file("apps/main.py", main),
        ])
    }

    /// Files of a package that import one another round keep every use and every promise when one of them has the line, or what runs
    /// before them, or what they take relatively; and with it they say what the configuration says. A name that one of them takes from
    /// the place and hands on ends at that file where nothing says what it is, and with the line where the place writes it.
    #[test]
    fn an_addition_leaves_a_round_of_a_package_whole() {
        for top in ["", "src/"] {
            for whole in [true, false] {
                for stands in ["app/__init__.py", "app/deep/__init__.py", "app/deep/context.py", "app/deep/limits.py"] {
                    let line =
                        append("tools").replace("parents[1]", &format!("parents[{}]", (top.to_string() + stands).matches('/').count()));
                    let [without, with, configured] =
                        [(&[][..], ""), (&[], &line), (&["tools"], "")].map(|(folders, line)| round(top, whole, stands, folders, line));
                    let id = format!("{top}app, whole names: {whole}, the line in {stands}");
                    let [main, start] = ["app.deep.limits.main", "apps.main.main"].map(|id| of(&uses(&with), id));
                    for by in ["same", "show", "some"] {
                        assert!(main.iter().any(|(.., to)| to.ends_with(&format!(".by_{by}"))), "{id}: {by} in {main:#?}");
                    }
                    for uses in [&main, &start] {
                        assert!(uses.iter().any(|(.., to)| to == "tools.check.Check.by"), "{id}: {uses:#?}");
                    }
                    let (before, after) = (uses(&without), uses(&with));
                    // the file that writes the name, or by the name what is written there
                    let instead = |kind: &str| if kind == "Imports" { "tools.check" } else { "tools.check.make_check" };
                    let written = |by: &str, kind: &str| after.iter().any(|(src, _, to)| src == by && to == instead(kind));
                    let kept = |u: &(String, String, String)| after.contains(u) || (u.2 == "app.deep.context" && written(&u.0, &u.1));
                    assert_eq!(before.iter().filter(|u| !kept(u)).collect::<Vec<_>>(), Vec::<&(String, String, String)>::new(), "{id}");
                    assert_eq!(after, uses(&configured), "{id}");
                    assert!(with.nodes.iter().all(|n| n.breaks.is_none()), "{id}");
                }
            }
        }
    }

    /// What a file finds near it stays that where the place has the same name, or another folder near it, or a library, and what it
    /// takes from the place is found beside it, with what both give.
    #[test]
    fn what_stands_near_a_file_is_found_beside_what_a_place_adds() {
        for (module, others, configured) in [
            ("rows", &["tools/rows.py"][..], &[][..]),
            ("rows", &["rows.py"], &[]),
            ("rows", &["rows.py", "tools/rows.py"], &[]),
            ("shop.cart", &["tools/shop/pay.py"], &[]),
            ("shop.cart", &["tools/shop/__init__.py"], &[]),
            // only the path puts a module before the library of its name, and each of the two folders has one
            ("random", &["two/random.py", "two/look.py"], &["one", "two"]),
        ] {
            let run = [module, "check"].map(|m| Takes::From.import(m) + &Takes::From.uses(m)).concat();
            let near = file(&format!("one/{}.py", module.replace('.', "/")), &code(module));
            let mut files =
                vec![manifest(configured), near, file("tools/check.py", &code("check")), file("one/run.py", &(append("tools") + &run))];
            files.extend(others.iter().map(|at| match Path::new(at).file_stem().and_then(|s| s.to_str()) {
                Some("look") => file(at, &Takes::From.import(module)),
                Some(stem) if stem == last(module) => file(at, &code(module)),
                _ => file(at, ""),
            }));
            let with = uses(&read(&files));
            let at = |folder: &str| BTreeSet::from([folder.to_string()]);
            assert_eq!(called(&with, "one.run", module), [at("one"), at("one")], "{module}, {others:?}");
            assert_eq!(called(&with, "one.run", "check"), [at("tools"), at("tools")], "{module}, {others:?}");
        }
    }

    /// The line with which a file one folder below the root puts `folder` of it on the path.
    fn append(folder: &str) -> String {
        format!("import sys\nfrom pathlib import Path\n\nsys.path.append(str(Path(__file__).resolve().parents[1] / \"{folder}\"))\n")
    }

    /// What a library has, the standard one or one of the environment, is asked of no added folder, also where the library has only
    /// a part of a package: the file says of it what it says without the line, and what it takes from the folder is followed.
    #[test]
    fn what_a_library_has_is_asked_of_no_added_folder() {
        let site = SITE.trim_start_matches("app/");
        let run = "import random\nfrom check import make_check\nfrom google.cloud import Store\n\n\n\
                   def go(x: Store) -> float:\n    x.open()\n    make_check().by()\n    return random.random()\n";
        let store = "class Store:\n    def open(self) -> None: ...\n";
        let go = |line: String| -> BTreeSet<String> {
            let mut files = vec![
                manifest(&[]),
                file(&format!("{site}/google/cloud.py"), store),
                file("tools/google/cloud.py", store),
                file("tools/random.py", "def random() -> float:\n    return 0.5\n"),
                file("tools/check.py", &code("check")),
                file("one/run.py", &(line + run)),
            ];
            files.extend(environment(""));
            said(&read(&files)).into_iter().filter(|s| s.starts_with("one.run.go -")).collect()
        };
        let (with, without) = (go(append("tools")), go("import sys\n".to_string()));
        let new: Vec<&String> = with.difference(&without).collect();
        assert_eq!(new, ["one.run.go -Calls-> tools.check.Check.by", "one.run.go -Calls-> tools.check.make_check"], "{without:#?}");
        assert!(without.is_subset(&with), "{with:#?}");
        assert!(without.iter().any(|s| s.contains("google.cloud")), "{without:#?}");
    }

    /// A place answers for what a file asks by one first name where none of its imports fails there and something it takes is there. An
    /// import fails of a module that has not the name, or has no module below it. A module that is not there, and a name a package has
    /// not, tell nothing, and neither does a name the file uses of a module it imports whole and that is not there, which may mean
    /// something else where it stands. Where a place does not answer the file says what it says without the line.
    #[test]
    fn a_place_answers_where_no_import_fails_and_something_is_there() {
        const LOAD: &str = "def load() -> int:\n    return 1\n";
        let run = |takes: &str, uses: &str, line: &str| {
            let run = format!("{line}{takes}\n\n\ndef go() -> None:\n    {}\n", uses.replace("; ", "\n    "));
            let more = [file("tools/more/__init__.py", ""), file("tools/more/part.py", LOAD)];
            let files = [manifest(&[]), file("tools/kit.py", LOAD), file("one/run.py", &run)];
            said(&read(&[&files[..], &more].concat())).into_iter().filter(|s| s.starts_with("one.run")).collect::<BTreeSet<_>>()
        };
        for (takes, uses, to) in [
            ("import kit", "kit.load()", Some("kit")),
            ("from kit import load", "load()", Some("kit")),
            ("from kit import load, __file__", "load()", Some("kit")),
            ("from kit import load, save", "load(); save()", None),
            ("from kit import load\nfrom kit import save", "load(); save()", None),
            ("import kit\nfrom kit import save", "kit.load(); save()", None),
            ("import kit\nimport kit.part", "kit.load()", None),
            // what the file uses of it
            ("import kit", "kit.load(); kit.save()", Some("kit")),
            ("import kit as k", "k.load(); k.save()", Some("kit")),
            ("import kit\nfrom kit import load", "load(); kit.save()", Some("kit")),
            ("import kit", "kit.load(); print(kit.__version__, kit.__file__)", Some("kit")),
            ("import kit", "kit.load(); print([kit.size for kit in []])", Some("kit")),
            ("import kit", "kit.save()", None),
            ("import kit as k", "print(k.__version__, k.__file__)", None),
            // of a package
            ("import more.part", "more.part.load()", Some("more.part")),
            ("import more.part as p", "p.load(); p.save()", Some("more.part")),
            ("import more.part", "more.part.load(); more.part.save(); more.other()", Some("more.part")),
            ("from more import part", "part.load()", Some("more.part")),
            ("from more import part, absent", "part.load(); absent()", Some("more.part")),
            ("import more.part\nimport more.absent", "more.part.load()", Some("more.part")),
            ("from more.part import load\nfrom more.absent import save", "load(); save()", Some("more.part")),
            ("from more import part\nfrom more.part import save", "part.load(); save()", None),
            ("from more import part\nimport more.part.deep", "part.load()", None),
            ("from more import absent", "absent()", None),
            ("import more.absent", "more.absent.load()", None),
        ] {
            let with = run(takes, uses, &append("tools"));
            let calls: Vec<&String> = with.iter().filter(|s| s.starts_with("one.run.go -Calls-> tools.") && s.ends_with(".load")).collect();
            assert_eq!(calls, to.map(|to| format!("one.run.go -Calls-> tools.{to}.load")).iter().collect::<Vec<_>>(), "{takes}; {uses}");
            if to.is_none() {
                assert_eq!(with, run(takes, uses, "import sys\n"), "{takes}; {uses}");
            }
        }
        // of a library with the name of a module that has nothing the file uses of it, the file reads what it reads without the line
        for (takes, uses) in [
            ("import requests", "requests.get(URL)"),
            ("import requests as r", "print(r.__file__, r.__version__); r.get(URL)"),
            ("import requests", "requests.get(URL); print([requests.size for requests in []])"),
            // to set a name on it is to take nothing from it
            ("import requests", "requests.load = None; requests.get(URL)"),
        ] {
            let reads = |line: &str| {
                let uses = uses.replace("URL", "\"https://example.org/a\"").replace("; ", "\n    ");
                let run = format!("{line}{takes}\n\n\ndef go() -> None:\n    {uses}\n");
                let g = read(&[manifest(&[]), file("tools/requests.py", LOAD), file("one/run.py", &run)]);
                g.nodes.iter().filter(|n| n.id == "one.run.go").flat_map(|n| &n.touches).filter(|t| t.kind == World::Net).count()
            };
            assert_eq!([reads(&append("tools")), reads("import sys\n")], [1, 1], "{takes}; {uses}");
        }
        // a package that has not what an import takes of it is not what is meant: a type is the library's, as it is without the line
        let typed = |line: &str| {
            let run = format!("{line}from more import Kind\n\n\ndef take(x: Kind) -> None:\n    pass\n");
            let files = [manifest(&[]), file("tools/more/__init__.py", ""), file("one/run.py", &run)];
            said(&read(&files)).into_iter().filter(|s| s.starts_with("one.run")).collect::<BTreeSet<_>>()
        };
        let with = typed(&append("tools"));
        assert!(with.iter().any(|s| s.ends_with(" ext:more.Kind")), "{with:#?}");
        assert_eq!(with, typed("import sys\n"));
        // a stub is no code: the module it stands for may have more
        let stub = "from kinds import Kind\n\n\ndef load() -> Kind: ...\n";
        let run = append("tools") + "from made import load, save\n\n\ndef go() -> int:\n    save()\n    return load().by()\n";
        let kinds = "class Kind:\n    def by(self) -> int:\n        return 1\n";
        let files = [manifest(&[]), file("tools/made.pyi", stub), file("tools/kinds.py", kinds), file("one/run.py", &run)];
        assert!(said(&read(&files)).contains("one.run.go -Calls-> tools.kinds.Kind.by"));
        // a module that is imported and not used, or for what every module has, is there too: it is in the program with the line
        for uses in ["pass", "print(kit.__file__, kit.__name__, kit.__doc__)"] {
            let run = append("tools") + &append("other") + &format!("import kit\n\n\ndef go() -> None:\n    {uses}\n");
            let kit = "from far import load\n\n\ndef lend() -> int:\n    return load()\n";
            let files = [manifest(&[]), file("tools/kit.py", kit), file("other/far.py", LOAD), file("one/run.py", &run)];
            assert!(said(&read(&files)).contains("tools.kit.lend -Calls-> other.far.load"), "{uses}");
        }
    }

    /// A module that itself imports what it is called means another by that name, and so does every file that asks for it: with the
    /// line the program says what it says without it, of the library it reads the network with too, also where it defines what it
    /// takes. What a file finds without the line it still means, by a module that asks for its own name to run, and the modules of a
    /// package may ask for that.
    #[test]
    fn a_module_that_imports_its_own_name_is_not_what_is_meant() {
        let fetch = |name: &str| format!("\n\n\ndef {name}(url: str, by: requests.Session) -> str:\n    return requests.get(url).text\n");
        let run =
            |name: &str| format!("from requests import {name}\n\n\ndef main() -> None:\n    {name}(\"https://example.org/a\", None)\n");
        let all = |g: &Graph| -> (BTreeSet<String>, Vec<(String, String)>) {
            let touches = g.nodes.iter().flat_map(|n| n.touches.iter().map(|t| (n.id.clone(), format!("{t:?}")))).collect();
            (said(g), touches)
        };
        for (at, own, name) in [
            ("one/requests.py", "one", "fetch"),
            ("one/requests.py", "one", "get"),
            ("tools/requests.py", "tools", "fetch"),
            ("tools/requests.py", "tools", "get"),
        ] {
            for import in ["import requests", "import requests.sessions", "from requests import sessions\nimport requests"] {
                let program = |line: &str| {
                    let files = [
                        manifest(&[]),
                        file(at, &(import.to_string() + &fetch(name))),
                        file("one/run.py", &(line.to_string() + &run(name))),
                    ];
                    all(&read(&files))
                };
                let (with, without) = (program(&append(own)), program(&append(own).replace("sys.path.append(", "print(")));
                let reads = |of: &str| without.1.iter().any(|(id, _)| id == &format!("{own}.requests.{of}"));
                assert!(name == "get" || reads(name), "{at}: {:#?}", without.1);
                let of_line = |s: &String| s.contains("one.run") && !s.contains("one.run.main");
                let but_line = |(said, touches): &(BTreeSet<String>, Vec<(String, String)>)| {
                    let said: Vec<String> = said.iter().filter(|s| !of_line(s)).cloned().collect();
                    let touches: Vec<(String, String)> = touches.iter().filter(|(id, _)| id != "one.run").cloned().collect();
                    (said, touches)
                };
                assert_eq!(but_line(&with), but_line(&without), "{at}, {import}, {name}");
            }
        }
        let kind = "class Kind:\n    def by(self) -> int:\n        return 1\n";
        let asks = "\n\ndef go(x: kit.Kind) -> int:\n    return x.by()\n";
        let itself = "\n\nif __name__ == \"__main__\":\n    import kit\n\n    kit.Kind().by()\n";
        for (at, code, asking) in [
            ("one/kit.py", kind.to_string() + itself, "one.run"),
            ("one/kit/__init__.py", format!("import kit\n\n\n{kind}{asks}"), "one.kit"),
            ("tools/kit/__init__.py", format!("import kit\n\n\n{kind}"), "one.run"),
        ] {
            let (own, run) = (at.split('/').next().unwrap(), format!("import kit\n{asks}"));
            let with = uses(&read(&[manifest(&[]), file(at, &code), file("one/run.py", &(append(own) + &run))]));
            let is_taken = |(src, kind, to): &(String, String, String)| {
                src.starts_with(asking) && kind == "Takes" && to.starts_with(&format!("{own}.kit.")) && to.ends_with(".Kind")
            };
            assert!(with.iter().any(is_taken), "{at}: {with:#?}");
        }
        // the folder of a package that has a library's name stands beside one of its modules, which asks the library
        let package = |line: &str| {
            let client =
                "from mcp import Parameters\nfrom mcp.client.stdio import connect\n\n\ndef run(p: Parameters) -> None:\n    connect(p)\n";
            let files = [
                manifest(&[]),
                file("browse/__init__.py", ""),
                file("browse/mcp/__init__.py", "def __getattr__(name: str) -> None: ...\n"),
                file("browse/mcp/client.py", client),
                file("browse/mcp/server.py", &(line.to_string() + "from browse.mcp.client import run\n\nrun(None)\n")),
            ];
            said(&read(&files)).into_iter().filter(|s| s.starts_with("browse.mcp.client")).collect::<Vec<_>>()
        };
        assert_eq!(package(&append("browse").replace("parents[1]", "parents[2]")), package(""));
    }

    /// A place that has a package and not the module that is taken from it is no answer: another place that has the module is the one,
    /// and where none has it, what the file finds elsewhere in the place is followed all the same.
    #[test]
    fn a_package_without_the_module_is_no_answer() {
        let run = |module: &str| {
            let run = [module, "check"].map(|m| Takes::From.import(m) + &Takes::From.uses(m)).concat();
            uses(&read(&[
                manifest(&[]),
                file("tools/shop/__init__.py", ""),
                file("tools/check.py", &code("check")),
                file("other/shop/__init__.py", ""),
                file("other/shop/cart.py", &code("cart")),
                file("one/run.py", &(append("tools") + &append("other") + &run)),
            ]))
        };
        let at = |folder: &str| BTreeSet::from([folder.to_string()]);
        assert_eq!(called(&run("shop.cart"), "one.run", "shop.cart")[0], at("other"));
        assert_eq!(called(&run("shop.absent"), "one.run", "check"), [at("tools"), at("tools")]);
    }

    /// A file is read with its own places and those of what it leads to, also where a file elsewhere has a place with another file by
    /// one of the names, or with a package that hides one.
    #[test]
    fn a_file_is_read_with_its_places_whatever_the_others_have() {
        let lends = "from check import Check\n\n\ndef lend() -> Check:\n    return Check()\n";
        let go = "from brought import lend\n\n\ndef go_check() -> int:\n    return lend().by()\n";
        let found = |files: &[(String, String)], module: &str| {
            called(&uses(&read(&[&[manifest(&[])], files].concat())), "one.run", module)[1].clone()
        };
        let another = [
            file("one/run.py", &(append("tools") + &append("other") + go)),
            file("tools/brought.py", lends),
            file("other/check.py", &code("check")),
            file("two/run.py", &(append("also") + go)),
            file("also/brought.py", "def lend() -> int:\n    return 1\n"),
        ];
        assert_eq!(found(&another, "check"), BTreeSet::from(["other".to_string()]));
        let hides = [
            file("one/run.py", &(append("tools") + &Takes::From.import("shop.cart") + &Takes::From.uses("shop.cart"))),
            file("tools/shop/cart.py", &code("shop.cart")),
            file("two/run.py", &(append("also") + "from shop import some\n")),
            file("also/shop/__init__.py", "some = 1\n"),
        ];
        assert_eq!(found(&hides, "shop.cart"), BTreeSet::from(["tools".to_string()]));
    }

    /// The folder above a path is the one Python has by how the path is written, also of `.` and of `..`, and a path that is made
    /// whole is so from the folder the file runs in, however deep that is. Each folder on the way has one of the same name with the
    /// same module in it, and so has the root, but where the folder is the one the program runs in, which the root may be too.
    #[test]
    fn the_way_up_is_the_one_python_has() {
        // how many steps up from the folder the notebook runs in the folder of the tools lies
        const WAYS: [(&str, usize); 31] = [
            ("str(Path('.').parent / 'tools')", 0),
            ("str(Path('..').parent / 'tools')", 0),
            ("str(Path('../').parent / 'tools')", 0),
            ("str(Path('../a').parents[1] / 'tools')", 0),
            ("str(Path('a').with_name('tools'))", 0),
            ("str(Path('..').with_name('tools'))", 0),
            ("os.path.join(os.path.dirname('a'), 'tools')", 0),
            ("str(Path('../a').parent / 'tools')", 1),
            ("str(Path('../a').with_name('tools'))", 1),
            ("os.path.dirname('../a') + '/tools'", 1),
            ("os.path.dirname('../') + '/tools'", 1),
            ("str(Path('..') / '..' / 'tools')", 2),
            ("str(Path.cwd().parent / 'tools')", 1),
            ("str(Path.cwd().parents[0] / 'tools')", 1),
            ("str(Path.cwd().parents[1] / 'tools')", 2),
            ("str(Path.cwd().parents[2] / 'tools')", 3),
            ("str(Path.cwd().with_name('tools'))", 1),
            ("str(Path.cwd().parent.with_name('tools'))", 2),
            ("str((Path.cwd() / '..').parent / 'tools')", 0),
            ("os.path.dirname(os.getcwd()) + '/tools'", 1),
            ("os.path.dirname(os.path.dirname(os.getcwd())) + '/tools'", 2),
            ("str(Path().resolve().parent / 'tools')", 1),
            ("str(Path('..').resolve().parent / 'tools')", 2),
            ("str(Path('.').absolute().parent / 'tools')", 1),
            ("str(Path('..').absolute() / 'tools')", 1),
            ("str(Path('..').absolute().parent / 'tools')", 0),
            ("os.path.dirname(os.path.abspath('')) + '/tools'", 1),
            ("os.path.dirname(os.path.realpath('.')) + '/tools'", 1),
            ("str(Path(os.path.abspath('..')).parent / 'tools')", 2),
            ("str(Path(os.path.realpath('..')).parents[0] / 'tools')", 2),
            ("os.path.abspath(os.path.join(os.getcwd(), '..', 'tools'))", 1),
        ];
        for depth in 1..=3 {
            // the folders from the notebook's own up to the one below the root
            let way: Vec<&str> =
                Path::new(["lessons/a", "lessons/a/b", "lessons/a/b/c"][depth - 1]).ancestors().map(|d| d.to_str().unwrap()).collect();
            for (folder, up) in WAYS.into_iter().filter(|(_, up)| *up <= depth) {
                let line = format!("import os\nimport sys\nfrom pathlib import Path\n\nsys.path.append({folder})\n");
                let run = notebook(&[&line, &Takes::From.import("check"), &Takes::From.uses("check")]);
                let mut files = vec![manifest(&[]), file(&format!("{}/book.ipynb", way[0]), &run)];
                let held = way.iter().filter(|d| !d.is_empty()).map(|d| format!("{d}/")).chain((up > 0).then(String::new));
                files.extend(held.map(|d| file(&format!("{d}tools/check.py"), &code("check"))));
                let named = |d: &str| d.replace('/', ".");
                let found = called(&uses(&read(&files)), &format!("{}.book", named(way[0])), "check");
                assert_eq!(found, [(); 2].map(|_| BTreeSet::from([format!("{}.tools", named(way[up]))])), "{folder} in {}", way[0]);
            }
        }
    }

    /// A folder is counted from the file that says it, however deep that is and however the way up is written, where each folder on
    /// the way and the root has one of its name.
    #[test]
    fn the_way_up_is_counted_from_the_file() {
        for up in 1..=3 {
            let here = ["lessons/a", "lessons/a/b", "lessons/a/b/c"][up - 1];
            for kind in [Kind::Notebook, Kind::Script] {
                // a script's folder is counted from its file, but for one of the root
                let is_own = |(above, d): &(String, String)| kind.is_notebook() || (above.to_string() + d).contains("__file__");
                for (above, d) in ways(kind, up, "tools").into_iter().filter(is_own) {
                    let line = format!("import os\nimport sys\nfrom pathlib import Path\n{above}\nsys.path.append({d})\n");
                    let run = [line.as_str(), &Takes::From.import("check"), &Takes::From.uses("check")];
                    let (name, text) = if kind.is_notebook() { ("run.ipynb", notebook(&run)) } else { ("run.py", run.concat()) };
                    let mut files = vec![manifest(&[]), file(&format!("{here}/{name}"), &text), file("tools/check.py", &code("check"))];
                    let way = Path::new(here).ancestors().filter_map(|d| d.to_str()).filter(|d| !d.is_empty());
                    files.extend(way.map(|d| file(&format!("{d}/tools/check.py"), &code("check"))));
                    let found = called(&uses(&read(&files)), &format!("{}.run", here.replace('/', ".")), "check");
                    assert_eq!(found, [(); 2].map(|_| BTreeSet::from(["lessons.tools".to_string()])), "{here}/{name}: {above}{d}");
                }
            }
        }
    }

    /// A folder the code does not say is no place: one whose name is bound again, by whatever statement and wherever, one that hangs
    /// on what the program is handed, and one of more than a value keeps. The names stay open.
    #[test]
    fn a_folder_the_code_does_not_say_is_no_place() {
        const TOOLS: &str = "sys.path.append(str(ROOT / \"tools\"))\n";
        let own = "ROOT = Path(__file__).resolve().parent\n";
        let program = |line: &str| {
            let run = "import os\nimport sys\nfrom pathlib import Path\n\n".to_string()
                + line
                + &Takes::From.import("check")
                + &Takes::From.uses("check");
            let held = ["tools", "one/tools", "other"].map(|d| file(&format!("{d}/check.py"), &code("check")));
            let mut files = vec![manifest(&[]), file("one/run.py", &run)];
            files.extend(held.into_iter().chain(["a", "b", "c"].map(|d| file(&format!("{d}/aside.py"), ""))));
            called(&uses(&read(&files)), "one.run", "check")
        };
        let found = |folders: &[&str]| [(); 2].map(|_| folders.iter().map(|d| d.to_string()).collect::<BTreeSet<_>>());
        assert_eq!(program(&format!("{own}{TOOLS}")), found(&["one.tools"]));
        for again in [
            "ROOT = ROOT.parent\n",
            "ROOT /= \"..\"\n",
            "for ROOT in [ROOT.parent]:\n    pass\n",
            "if len(sys.argv) > 3:\n    ROOT = ROOT.parent\n",
            "def up() -> None:\n    global ROOT\n    ROOT = ROOT.parent\n\n\nup()\n",
        ] {
            assert_eq!(program(&format!("{own}{again}{TOOLS}")), found(&[]), "{again}");
        }
        // the name is one folder or another, by which branch is taken: each is a place, and of two that hold the module neither answers
        let either = |then: &str, other: &str| {
            let folder = |d: &str| format!("    ROOT = Path(__file__).resolve().parents[1] / \"{d}\"\n");
            format!("if len(sys.argv) > 3:\n{}else:\n{}sys.path.append(str(ROOT))\n", folder(then), folder(other))
        };
        assert_eq!(program(&either("tools", "a")), found(&["tools"]));
        assert_eq!(program(&either("a", "tools")), found(&["tools"]));
        assert_eq!(program(&either("tools", "other")), found(&[]));
        assert_eq!(program(&either("a", "one").replace("sys.path", "ROOT = ROOT / \"tools\"\nsys.path")), found(&[]));
        // the body of a `try` and what an `except` of it binds, as with an `if`; what stands in its `finally` comes after both
        let fails = |then: &str, other: &str, last: &str| {
            let folder = |d: &str| format!("    ROOT = Path(__file__).resolve().parents[1] / \"{d}\"\n");
            format!("try:\n{}except NameError:\n{}{last}sys.path.append(str(ROOT))\n", folder(then), folder(other))
        };
        assert_eq!(program(&fails("tools", "a", "")), found(&["tools"]));
        assert_eq!(program(&fails("a", "tools", "")), found(&["tools"]));
        assert_eq!(program(&fails("tools", "other", "")), found(&[]));
        let last = "finally:\n    ROOT = Path(__file__).resolve().parents[1] / \"tools\"\n";
        assert_eq!(program(&fails("a", "b", last)), found(&[]));
        let each = |folders: &str| format!("for d in [{folders}]:\n    sys.path.append(str(Path(__file__).resolve().parents[1] / d))\n");
        assert_eq!(program(&each("\"a\", \"b\", \"tools\"")), found(&["tools"]));
        for line in [
            "sys.path.append(os.environ[\"TOOLS\"])\n",
            "sys.path.append(sys.argv[1] + \"/tools\")\n",
            "import argparse\nparser = argparse.ArgumentParser()\nparser.add_argument(\"--tools\", default=\"tools\")\n\
             args = parser.parse_args()\nsys.path.append(str(Path(__file__).resolve().parents[1] / args.tools))\n",
            &each("\"tools\", \"a\", \"b\", \"c\", \"other\""),
        ] {
            assert_eq!(program(line), found(&[]), "{line}");
        }
    }
}
