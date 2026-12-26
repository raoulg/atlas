//! What Atlas asks of its own code. Atlas is its own first subject (CLAUDE.md), and these are reviews of it, not laws:
//! Atlas's own design rules (the repository is read in one place, a route reads as its algebra), seen through Atlas's
//! reading of itself, and the findings `atlas check` asks of Atlas, each read. A failure here has two causes that one
//! assertion cannot tell apart, Atlas's code and a reader, so it is read before anything changes: never a reason to bend
//! Atlas's code to keep it quiet, nor to drop a rule it holds. The laws are elsewhere, on subjects made for them.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::OnceLock;

use atlas_engine::principles::check;
use atlas_engine::{analyze, EdgeKind, EntryKind, Graph, Options};

/// The Atlas workspace, read once for the reviews that read it.
fn atlas() -> &'static Graph {
    static G: OnceLock<Graph> = OnceLock::new();
    G.get_or_init(|| {
        analyze(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."), &Options::default()).expect("the Atlas workspace parses")
    })
}

/// How many calls of a node cross to each kind of place, by the names the graph's JSON gives them.
fn boundaries(n: &atlas_engine::Node) -> BTreeMap<&'static str, u32> {
    let mut out = BTreeMap::new();
    for t in &n.touches {
        *out.entry(t.kind_name()).or_insert(0) += t.n;
    }
    out
}

fn edges(g: &Graph, kind: EdgeKind) -> HashSet<(String, String)> {
    g.edges.iter().filter(|e| e.kind == kind).map(|e| (e.src.clone(), e.dst.clone())).collect()
}

/// The call positions from one function to the first occurrence of another, through its bodies.
fn first_call_path(g: &Graph, from: &str, target: &str) -> Option<Vec<usize>> {
    fn visit(g: &Graph, id: &str, target: &str, active: &mut HashSet<String>, path: &mut Vec<usize>) -> Option<Vec<usize>> {
        if !active.insert(id.to_string()) {
            return None;
        }
        if let Some(node) = g.node(id) {
            for (at, site) in node.sites.iter().enumerate() {
                path.push(at);
                let found = if site.to == target { Some(path.clone()) } else { visit(g, &site.to, target, active, path) };
                if found.is_some() {
                    return found;
                }
                path.pop();
            }
        }
        active.remove(id);
        None
    }
    visit(g, from, target, &mut HashSet::new(), &mut Vec::new())
}

/// The repository is read in one place, and a reader reads what was read (`engine/src/repo.rs`, CLAUDE.md).
#[test]
fn atlas_reads_its_repository_in_one_place() {
    let g = atlas();
    // the repository is read in one place, and a reader reads what was read
    assert!(boundaries(g.node("atlas-engine.repo.Repo.read").unwrap()).get("disk_read").is_some(), "the listing");
    assert!(boundaries(g.node("atlas-engine.repo.Repo.bytes").unwrap()).get("disk_read").is_some(), "a file's text, once");
    for reader in [
        "atlas-engine.rust.parse",
        "atlas-engine.typescript.parse",
        "atlas-engine.entries.read_makefile",
        "atlas-engine.language.Python.detect",
        "atlas-engine.language.Python.parse",
    ] {
        assert!(!boundaries(g.node(reader).unwrap()).contains_key("disk_read"), "{reader} reads the Repo, not the disk");
    }
    let test = |id: &str| g.node(id).and_then(|n| n.entry.as_ref()).map_or(false, |e| e.kind == EntryKind::Test);
    let readers: Vec<&str> = g
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Calls && e.dst == "atlas-engine.repo.Repo.read" && !test(&e.src))
        .map(|e| e.src.as_str())
        .collect();
    assert_eq!(
        readers,
        ["atlas-engine.language.read"],
        "the repository is read in one place, and what it is depends on nothing read after it"
    );
}

/// `analyze` reads a repository before parsing it; the parse returns a graph and takes its
/// options as an argument. Functions that arrange the reading contribute their own calls.
#[test]
fn atlas_reads_as_its_algebra() {
    let g = atlas();
    let read = first_call_path(g, "atlas-engine.analyze", "atlas-engine.repo.Repo.read").expect("the route reads a repository");
    let parse =
        first_call_path(g, "atlas-engine.analyze", "atlas-engine.language.Language.parse").expect("the route parses the repository");
    assert!(read < parse, "the repository is read before it is parsed: {read:?}, {parse:?}");
    let returns = edges(&g, EdgeKind::Returns);
    assert!(
        returns.contains(&("atlas-engine.language.Language.parse".into(), "atlas-engine.model.Graph".into())),
        "parse: Disk(repo) × Options -> Graph"
    );
    let takes = edges(&g, EdgeKind::Takes);
    assert!(
        takes.contains(&("atlas-engine.language.Language.parse".into(), "atlas-engine.options.Options".into())),
        "what a reading depends on is its argument, not a global"
    );
    let mutates = edges(&g, EdgeKind::Mutates);
    assert!(mutates.contains(&("atlas-engine.parts.assign".into(), "atlas-engine.model.Graph".into())), "assign: Graph -> Graph");
}

/// The view reads the repository and computes findings and flow before making and writing its
/// page. An opened branch may contain more calls without changing those dependencies.
#[test]
fn atlas_view_reads_as_its_algebra() {
    let g = atlas();
    let call = |target| first_call_path(g, "atlas-code.view", target).unwrap_or_else(|| panic!("atlas-code.view reaches {target}"));
    let read = call("atlas-engine.repo.Repo.read");
    let parse = call("atlas-engine.language.Language.parse");
    let findings = call("atlas-engine.principles.check_among");
    let flow = call("atlas-engine.flow.of");
    let page = call("atlas-code.page.Html.of");
    let write = call("atlas-code.page.Html.write");
    assert!(read < parse, "read before parse: {read:?}, {parse:?}");
    assert!(parse < findings && parse < flow, "graph before its findings and flow: {parse:?}, {findings:?}, {flow:?}");
    assert!(findings < page && flow < page && page < write, "the page is made from both before it is written");
    let returns = edges(g, EdgeKind::Returns);
    assert!(returns.contains(&("atlas-code.page.Html.of".into(), "atlas-code.page.Html".into())));
}

/// What `atlas check` asks of Atlas, each finding read: its principle, the node it is about, and
/// why it stands (a fault of Atlas's code, tracked in an issue, or a fault of the rule).
/// A finding is held by its principle and node, not its words: they name each function and type as the picture
/// does (`model::said`), so they move where another type comes to share a name with one they name
/// (`rust.body.Body.call`, `flow.Ix.step_of`), and why the finding stands does not.
const REVIEWED: &[(&str, &str, &str)] = &[
    (
        "layers",
        "atlas-engine",
        "`knowledge` names a type of `pytypes` in one table (`PYTHON_FILE_CLASSES`: `FileArg`, what a parameter is handed), and `pytypes` looks its facts up in `knowledge`: the type says a fact about a library, and its place is beside the table",
    ),
    (
        "layers",
        "atlas-engine.pytypes",
        "`Ty` asks `beside` how each file of the project is read, and `beside` asks ty's database, which `pytypes` writes beside `Ty`: the database (`TyDb`, `Setup`) has its place in a module below both",
    ),
    (
        "nothing",
        "atlas-code.serve.Server.progress",
        "`progress` writes the server's shared Progress value through a Mutex; Atlas does not trace the lock's interior mutation",
    ),
    (
        "nothing",
        "atlas-engine.repo.Repo.ask",
        "`ask` keeps a question among what a part's reading asked of the listing, a set the part holds through a Mutex, as `bytes` keeps the files it read; Atlas does not trace the lock's interior mutation",
    ),
    (
        "nothing",
        "atlas-engine.repo.Repo.rests_on",
        "`rests_on` keeps, through `ask`, the question whose answer a tool that looks on disk by itself depends on (ty, a project's modules); what it changes is the part's record of questions, behind a Mutex",
    ),
    (
        "choices",
        "atlas-engine.builder.GraphBuilder.declare",
        "`Declared` is a type already: the first test asks whether a name's first declaration, which has no node yet, starts its overloads, the `match` what a later one does, in one function",
    ),
    (
        "choices",
        "atlas-engine.flow.arrow_of",
        "`arrow_of` and `body_of` each read `NodeKind`, the type that says what a node is, for a question of their own (a class's arrow, an entry class's body); that a `Node` is one struct for every kind is #13",
    ),
    (
        "choices",
        "atlas-engine.python.body.link_body",
        "`link_body` and `Body::new` each read `NodeKind` for a question of their own (whether a body is a module's, whether a method runs on an instance or on its class); that a `Node` is one struct for every kind is #13",
    ),
    (
        "choices",
        "atlas-engine.rust.body.root",
        "`root`, `value_class` and `declared` read a name three ways: the name a value is a part of, the class of a value, the type a declaration gives it",
    ),
    (
        "choices",
        "atlas-engine.typescript.body.Body.holds_container",
        "`holds_container`, `collection`, `written`, `picked`, `picked_literal_at` and `roots_through` read an expression six ways: whether it holds a container, the collection it is, the type it is written with, the type of the part it picks, the element of an array it picks from, the names it may be a part of; tree-sitter's kind is the syntax's own sum, and each function asks it a question of its own",
    ),
    (
        "choices",
        "atlas-engine.rust.body.library_chain",
        "`library_chain`, `collection` and `held_root` read an expression three ways: the library value a chain of calls starts from, the collection a value is, the name a value is a part of through the lookups; tree-sitter's kind is the syntax's own sum, and each function asks it a question of its own",
    ),
    (
        "choices",
        "atlas-engine.rust.body.Body.call",
        "a call among a macro's tokens (`token_tree`) has a shape of its own: `call` dispatches on it, `call_hands` reads its arguments; one shape, two questions",
    ),
    (
        "choices",
        "atlas-engine.rust.paths.Eval.of",
        "`of` and `parsed` are two evaluations over different domains (the values an expression can have, the type a command line is parsed into) on the same kinds of expression",
    ),
    (
        "choices",
        "atlas-engine.python.paths.Eval.built",
        "`built` and `of` are two evaluations over the same kinds of expression: the class a value is and the calls that built it, the values it can have; tree-sitter's kind is the syntax's own sum, and each function asks it a question of its own",
    ),
    (
        "choices",
        "atlas-engine.typescript.paths.Eval.object",
        "`object`, `named_value`, `built` and `class_of` read an expression four ways: the object literal it is, the value a name stands for, the class it is with the calls that built it, the class alone; tree-sitter's kind is the syntax's own sum, and each function asks it a question of its own",
    ),
    (
        "choices",
        "atlas-engine.typescript.module.collect_types",
        "the TypeScript reader's functions each read a construct by tree-sitter's kind: a type name stands for one thing in a type, another in a member path",
    ),
    (
        "choices",
        "atlas-engine.typescript.body.Body.bucket_of",
        "the TypeScript reader's functions each read a construct by tree-sitter's kind: `bucket_of` asks where a value comes from, `chain_root` what a member chain stands on",
    ),
    (
        "choices",
        "atlas-engine.tests.common.mod.an_annotation_is_no_read",
        "a pair test is handed the language it reads by the name its test file gives it, and each helper asks that name a question of its own: `an_annotation_is_no_read` the file of the locals pair it rewrites, `factored` the program it writes; the language is the subject a law is held in, never a sum of the engine's",
    ),
    (
        "choices",
        "atlas-engine.tests.grouping.manifest",
        "a program drawn for a law is written in the language its test names, and each function asks that name for the one text it writes: the manifest, the file of a module, an import, a definition; the language is the subject the law is held in, as it is for the pairs' helpers",
    ),
    (
        "choices",
        "atlas-engine.typescript.libraries.Libraries.follow_in",
        "`\"default\"` is the language's name for the default export, read in two lines of one function",
    ),
    (
        "choices",
        "atlas-engine.paths.join",
        "`\"/\"` is a path's separator: the empty path is the unit of a path's join on either side, one law read in two lines of one function, and a join of text (`\"\"`) has no unit to drop",
    ),
    (
        "places",
        "atlas-code.run",
        "`run` is `main`'s body, split off so that what it holds drops before the exit status is returned: the command line's default repository, the directory it is run in, is the entry's decision, as it was `main`'s",
    ),
    (
        "choices",
        "atlas-engine.flow.body_of",
        "a method's call is resolved along the order of the class it runs on (`Ix::step_of`); a function's call, or a library operation the graph does not hold, runs itself: dispatch is a fact of methods alone",
    ),
    (
        "places",
        "atlas-engine.changes.envisioned",
        "a vision stands beside the repository's environment, `.venv`, where uv keeps a project's: the name is the convention's, the directory it is in the caller's (`{repo}/.venv`); `.venv` alone is the command line run in `.`",
    ),
    (
        "places",
        "atlas-code.serve.serve",
        "the page shows the repository's code, so `serve` listens on this machine alone: the loopback host is its own to fix, never a caller's; the port is the caller's (`--port`), else the repository's own, else one the system picks",
    ),
];

/// Atlas is its own first subject, and `atlas check` is a signal on it as on any code: never an
/// oracle, never a target. What it asks of Atlas is the reviewed list above; the test fails when
/// the findings change, so that each new one is read and each one gone is seen to go, not so that
/// the list stays short.
#[test]
fn atlas_findings_are_the_reviewed_ones() {
    let fs = check(atlas());
    let mut got: Vec<(&str, &str)> = fs.iter().map(|f| (f.principle.id(), f.node.as_str())).collect();
    let mut want: Vec<(&str, &str)> = REVIEWED.iter().map(|(p, n, _)| (*p, *n)).collect();
    got.sort();
    want.sort();
    let new: Vec<String> = fs
        .iter()
        .filter(|f| !want.contains(&(f.principle.id(), f.node.as_str())))
        .map(|f| format!("{} {} ({}:{}) {}", f.principle, f.node, f.file, f.line, f.what))
        .collect();
    let gone: Vec<&(&str, &str)> = want.iter().filter(|w| !got.contains(w)).collect();
    assert!(
        got == want,
        "Atlas's findings are not the reviewed ones; read each and say in REVIEWED why it stands\nnew: {new:#?}\ngone: {gone:#?}"
    );
}
