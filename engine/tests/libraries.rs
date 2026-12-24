//! A library the project uses is read as code, as far as the project's calls reach into it.

use std::path::PathBuf;

use atlas_engine::model::sum;
use atlas_engine::{analyze, flow, principles, EdgeKind, Graph, NodeKind, Options};

fn fixture() -> Graph {
    rounds(1)
}

/// The fixture, read `libraries` rounds into its libraries.
fn rounds(libraries: usize) -> Graph {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixture-lib");
    analyze(&repo, &Options { libraries, ..Options::default() }).expect("fixture parses")
}

fn edge(g: &Graph, src: &str, dst: &str, kind: EdgeKind) -> bool {
    g.edges.iter().any(|e| e.src == src && e.dst == dst && e.kind == kind)
}

/// The project's calls go into the library's own functions, which read the disk as the
/// project's would; what the library holds but the project does not reach is not drawn. A
/// library exists as far as the project reaches it: each round one call further into it, with the
/// types those functions take, give and run on.
#[test]
fn a_library_is_read_as_far_as_the_project_reaches() {
    let (g, two) = (fixture(), rounds(2));
    let node = |id: &str| g.nodes.iter().find(|n| n.id == id);
    let load = node("plotkit.data.load").expect("the function the app calls is read");
    assert!(load.library, "a library's function is marked as one");
    // the library as the dependency it is: the directory its code is read from, which its files lie under
    assert!(load.file.starts_with(&g.libraries["plotkit"].dir), "{:?}", g.libraries);
    assert!(load.touches.iter().any(|t| t.kind_name() == "disk_read"), "{:?}", load.touches);
    assert!(edge(&g, "app.main.main", "plotkit.data.load", EdgeKind::Calls));
    assert!(node("plotkit.data.unused").is_none(), "a function nothing reaches is not drawn");
    assert!(node("plotkit.figures.BarPlot").is_none(), "a class the project never builds is not drawn");
    assert!(node("plotkit.data.Pipeline").is_some(), "the type a function the project calls gives");
    // a call on a subclass into its base's method reaches the subclass's override, one call further
    assert!(node("plotkit.figures.LinePlot.build").is_none() && two.node("plotkit.figures.LinePlot.build").is_some());
    // a class handed to code Atlas reads is built there, one call further
    assert!(node("plotkit.data.Double").is_none() && edge(&two, "plotkit.data.standard", "plotkit.data.Double", EdgeKind::Instantiates));
}

/// What a library calls in another library stays that library's call, and a package with
/// compiled code is not read.
#[test]
fn only_the_libraries_the_project_calls_are_read() {
    let g = fixture();
    assert!(g.nodes.iter().all(|n| !n.id.starts_with("otherlib")), "a library of a library is not read");
    assert!(g.nodes.iter().all(|n| !n.id.starts_with("compiled")), "a package with compiled code is not read");
}

/// A library's code is not the project's to change: `atlas check` does not judge it.
#[test]
fn a_library_is_not_judged() {
    let g = fixture();
    let findings = principles::check(&g);
    assert!(findings.iter().all(|f| !f.node.starts_with("plotkit")), "{:?}", findings.iter().map(|f| &f.node).collect::<Vec<_>>());
}

/// A body's calls are its steps, in the order they run: what each reaches, the class of the
/// value a method runs on, what it is handed and gives back by the names that hold them, and a
/// library's operation Atlas does not read where the body names its result.
#[test]
fn a_body_lists_its_calls() {
    let g = fixture();
    let main = g.nodes.iter().find(|n| n.id == "app.main.main").unwrap();
    let to: Vec<&str> = main.sites.iter().map(|s| if s.to.is_empty() { s.op.as_str() } else { s.to.as_str() }).collect();
    assert_eq!(
        to,
        [
            "plotkit.data.load",
            "plotkit.data.lines",
            "plotkit.data.standard",
            "plotkit.figures.Settings",
            "plotkit.figures.LinePlot",
            "plotkit.figures.BasePlot.plot",
            "fast"
        ],
        "{:#?}",
        main.sites
    );
    let held = |ty: &str, name: &str| atlas_engine::Held::new(ty, name);
    let settings = &main.sites[3];
    assert_eq!(settings.gives, [held("plotkit.figures.Settings", "settings")]);
    let plot = &main.sites[5];
    assert_eq!(plot.on, "plotkit.figures.LinePlot", "a method called on a subclass's value runs on that subclass");
    assert!(main.sites[4].hands.contains(&held("plotkit.figures.Settings", "settings")));
    // a value whose type ty does not know is followed by the name that holds it
    let fast = &main.sites[6];
    assert_eq!((fast.hands.clone(), fast.gives.clone()), (vec![held("plotkit.figures.Settings", "settings")], vec![held("", "shown")]));
    // in the library's own body, a call on `self` says so
    let base = g.nodes.iter().find(|n| n.id == "plotkit.figures.BasePlot.plot").unwrap();
    assert!(base.sites.iter().any(|s| s.to == "plotkit.figures.BasePlot.build" && s.on_receiver), "{:#?}", base.sites);
}

/// A project written to a directory of its own with the library it calls beside it, where ty
/// finds it as it finds an environment's, read `libraries` rounds deep, and removed.
fn written(name: &str, files: &[(&str, &str)], libraries: usize) -> Graph {
    // each project has a directory of its own: two tests may write one of the same name at once
    static WRITTEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = WRITTEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("atlas-libraries-{name}-{libraries}-{}-{nth}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest =
        format!("[project]\nname = \"{name}\"\nversion = \"0.1.0\"\n\n[tool.ty.environment]\nextra-paths = [\"site-packages\"]\n");
    for (path, text) in std::iter::once(&("pyproject.toml", manifest.as_str())).chain(files) {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let g = analyze(&dir, &Options { libraries, ..Options::default() });
    let _ = std::fs::remove_dir_all(&dir);
    g.expect("the project parses")
}

/// What lies beyond the rounds is glued into the library's function at the border: the project
/// calls `save`, whose file is written two calls deeper, in functions the graph does not hold.
/// `save` is one arrow that writes the file the project hands it, drawn at its own call that
/// leads there, so the project's route reaches the place. Where the rounds reach the function
/// that writes, the touch is that function's own, not `save`'s. Of the library's file the graph
/// keeps the text its nodes show, each line where it was.
#[test]
fn what_lies_beyond_the_rounds_is_the_border_functions() {
    let padding = "# a line of the library's own\n".repeat(70);
    let store = format!(
        "from pathlib import Path\n\n\ndef save(path: str, text: str) -> None:\n    prepare(path, text)\n\n\n{padding}\ndef prepare(path: str, text: str) -> None:\n    write(path, text.strip())\n\n\ndef write(path: str, text: str) -> None:\n    Path(path).write_text(text)\n"
    );
    let files: &[(&str, &str)] = &[
        ("src/deep/__init__.py", ""),
        ("src/deep/main.py", "from deepkit.store import save\n\n\ndef main() -> None:\n    save(\"out.txt\", \"rows\")\n"),
        ("site-packages/deepkit/__init__.py", ""),
        ("site-packages/deepkit/store.py", &store),
    ];
    let (one, three) = (written("deep", files, 1), written("deep", files, 3));
    assert!(
        one.node("deepkit.store.prepare").is_none() && one.node("deepkit.store.write").is_none(),
        "what lies beyond the rounds is not drawn"
    );
    let save = one.node("deepkit.store.save").expect("the function the project calls");
    let wrote = save
        .touches
        .iter()
        .find(|t| t.kind_name() == "disk_write")
        .unwrap_or_else(|| panic!("the border writes what its code beyond writes: {:?}", save.touches));
    assert_eq!(wrote.artifact, "out.txt", "at the path the project hands it: {wrote:?}");
    let call = save.sites.iter().find(|s| s.to == "deepkit.store.prepare").expect("save's call into what lies beyond");
    assert_eq!(wrote.line, call.line, "drawn at the border's call that leads there");
    // the project's route reaches the place
    let reached = one.reach("deep.main.main");
    assert!(reached.contains(&save.id));
    let in_route: Vec<(&str, &str)> =
        save.touches_in("deep.main.main", &|f| reached.contains(f)).into_iter().map(|t| (t.kind_name(), t.artifact.as_str())).collect();
    assert!(in_route.contains(&("disk_write", "out.txt")), "{in_route:?}");
    // `main` hands the library its own `out.txt`: where that lives is `main`'s decision
    let found = principles::check(&one);
    assert!(found.iter().any(|f| f.node == "deep.main.main" && f.principle == "places"), "{found:#?}");
    assert!(found.iter().all(|f| f.node != "deep.main.main" || f.principle == "places"), "main leaves a file behind");
    // the rounds reach the function that writes: the touch is its own
    assert!(three.node("deepkit.store.write").unwrap().touches.iter().any(|t| t.kind_name() == "disk_write"));
    assert!(
        three.node("deepkit.store.save").unwrap().touches.iter().all(|t| t.kind_name() != "disk_write"),
        "a function's own arrow is not what it reaches"
    );
    // the text the graph keeps of the library's file
    let text: Vec<&str> = one.files[&save.file].split('\n').collect();
    assert_eq!(text.len(), store.split('\n').count(), "each line where it was");
    assert!(
        text.contains(&"def save(path: str, text: str) -> None:") && !text.contains(&"def write(path: str, text: str) -> None:"),
        "{text:?}"
    );
}

/// What a library's module holds that is no function or class of its code (a class it makes by a call) is the library's, by the
/// library's name for it, whether the module is read as code or not.
#[test]
fn a_name_past_a_librarys_code_is_the_librarys_at_every_depth() {
    let main = "from tally.rows import Base, load\n\n\nclass Own(Base):\n    pass\n\n\ndef main() -> Own:\n    load()\n    return Own()\n";
    let rows = "def _made() -> type:\n    return type(\"Base\", (), {})\n\n\nBase = _made()\n\n\ndef load() -> int:\n    return 1\n";
    let files: &[(&str, &str)] = &[
        ("src/till/__init__.py", ""),
        ("src/till/main.py", main),
        ("site-packages/tally/__init__.py", ""),
        ("site-packages/tally/rows.py", rows),
    ];
    let of = |libraries: usize| -> Vec<(EdgeKind, String)> {
        let g = written("till", files, libraries);
        g.edges.iter().filter(|e| e.src == "till.main.Own").map(|e| (e.kind, e.dst.clone())).collect()
    };
    let past = of(0);
    assert!(past.iter().any(|(kind, to)| *kind == EdgeKind::Inherits && to.ends_with("tally.rows.Base")), "{past:?}");
    assert_eq!(of(1), past);
}

/// The project `till`, which calls the library `tally`. Both write unions in place, over one module of the library and over
/// two. The project calls into `tally.rows` and `tally.count`, which are read as code, and not into `tally.faults`, whose
/// types are names past the code. The library names one of the unions (`Kept`), and three types stand in its unions alone:
/// `Full` of a module that is read, `Torn` of one that is not, and `Far` of a library of its own. And the project names
/// something of `tally.rows` that the module does not define (`Ghost`).
fn till() -> Graph {
    let files: &[(&str, &str)] = &[
        ("src/till/__init__.py", ""),
        (
            "src/till/main.py",
            "from tally.count import between, beyond, either, inside, named, torn\nfrom tally.faults import Lost\nfrom tally.rows import Blank, Ghost, Rows, fresh\n\n\ndef one(rows: Rows | Blank) -> None:\n    either(rows)\n    inside(fresh())\n\n\ndef two(rows: Rows | Lost, ghost: Ghost) -> None:\n    between(rows)\n    named(rows)\n    beyond(rows)\n    torn(rows)\n",
        ),
        ("site-packages/tally/__init__.py", ""),
        (
            "site-packages/tally/rows.py",
            "class Rows:\n    pass\n\n\nclass Blank:\n    pass\n\n\nclass Full:\n    pass\n\n\ndef fresh() -> Rows: ...\n",
        ),
        ("site-packages/tally/faults.py", "class Lost:\n    pass\n\n\nclass Torn:\n    pass\n"),
        (
            "site-packages/tally/count.py",
            "from abroad import Far\nfrom tally.faults import Lost, Torn\nfrom tally.rows import Blank, Full, Rows\n\nKept = Rows | Lost\n\n\ndef either(rows: Rows | Blank) -> None: ...\n\n\ndef inside(rows: Rows | Full | Blank) -> Rows | Full: ...\n\n\ndef between(rows: Rows | Lost) -> Rows | Full | Lost: ...\n\n\ndef named(rows: Kept) -> None: ...\n\n\ndef beyond(rows: Rows | Far) -> None: ...\n\n\ndef torn(rows: Rows | Torn) -> None: ...\n",
        ),
    ];
    written("till", files, 1)
}

/// A sum written in place is the library's exactly where only the library's code writes it, whether its variants stand in
/// one module of the library or in two: what the project writes is the project's, though every type in it is the library's.
/// And the name a library gives a union is the library's: the project's own code, which writes the union in place, does not
/// say it.
#[test]
fn a_sum_only_the_library_writes_is_the_librarys() {
    let g = till();
    let sums: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).filter(|id| sum::is(id)).collect();
    let writers = |id: &str| g.edges.iter().filter(|e| e.dst == id).map(|e| g.node(&e.src).unwrap()).collect::<Vec<_>>();
    for id in &sums {
        let library = writers(id).iter().all(|f| f.library);
        assert_eq!(g.node(id).unwrap().library, library, "{id}, which {:?} write", writers(id).iter().map(|f| &f.id).collect::<Vec<_>>());
    }
    let (theirs, ours): (Vec<&&str>, Vec<&&str>) = sums.iter().partition(|id| g.node(id).unwrap().library);
    let modules = |ids: &[&&str]| ids.iter().map(|id| g.node(id).unwrap().module.as_str()).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(modules(&theirs), ["", "tally.rows"].into(), "the library writes sums over one module and over two: {theirs:?}");
    assert_eq!(modules(&ours), ["", "tally.rows"].into(), "and so does the project: {ours:?}");
    assert!(edge(&g, "tally.count.named", "tally.count.Kept", EdgeKind::Takes), "the library names one: {:#?}", g.edges);
    assert!(!edge(&g, "till.main.two", "tally.count.Kept", EdgeKind::Takes), "which the project does not");
}

/// A sum written in place is its variants and nothing else (`docs/reference/mathematics.md`, "Coproducts"), so a graph that
/// holds one holds them, each a type of the sum: what of a library the project reaches by a signature that writes a union
/// it reaches as by one that writes its types apart. So the sum is of the library all of them are of, and of none where they
/// are of two.
#[test]
fn a_librarys_sum_is_held_with_its_variants() {
    let g = till();
    let libraries = flow::of(&g).types.library;
    let sums: Vec<&str> = g.nodes.iter().map(|n| n.id.as_str()).filter(|id| sum::is(id)).collect();
    for id in &sums {
        for v in sum::variants(id) {
            assert!(g.node(v).is_some() && edge(&g, id, v, EdgeKind::Variant), "{id} holds {v}");
        }
        let far = sum::variants(id).any(|v| v == "ext:abroad.Far");
        assert_eq!(libraries.get(*id).map(String::as_str), (!far).then_some("tally"), "{id}");
    }
    for alone in ["tally.rows.Full", "ext:tally.faults.Torn", "ext:abroad.Far"] {
        let by: Vec<&str> = g.edges.iter().filter(|e| e.dst == alone && e.kind != EdgeKind::Contains).map(|e| e.src.as_str()).collect();
        assert!(
            !by.is_empty() && by.iter().all(|s| sum::is(s) && g.node(s).unwrap().library),
            "a union of the library's names {alone}: {by:?}"
        );
    }
}

/// What no module of the graph defines, a name past the code, no module uses of another (`Graph::between_modules`), also
/// where the module it is asked of is a library's that was read.
#[test]
fn a_name_no_module_defines_is_no_use_of_a_module() {
    let g = till();
    let ghost = g.nodes.iter().find(|n| n.kind == NodeKind::External && n.name == "Ghost").expect("the name is past the code");
    assert!(g.node(&ghost.module).is_some_and(|m| m.library), "its module was read: {ghost:#?}");
    assert!(g.uses().iter().any(|u| u.src == "till.main.two" && u.dst == ghost.id), "the project names it");
    let named: Vec<&str> = g
        .between_modules()
        .iter()
        .flat_map(|m| &m.by)
        .flat_map(|(_, us)| us)
        .flat_map(|(a, b)| [*a, *b])
        .map(|i| g.nodes[i].id.as_str())
        .collect();
    assert!(named.contains(&"tally.rows.Rows"), "what the module defines, the project uses of it");
    let past: Vec<&&str> = named.iter().filter(|id| g.node(id).unwrap().kind == NodeKind::External).collect();
    assert!(past.is_empty(), "{past:?}");
}
