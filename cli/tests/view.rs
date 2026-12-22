//! The page `atlas-code view` writes: the graph `atlas-code analyze` writes, with the findings `atlas-code check`
//! lists, each at a node the picture knows.

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

/// Atlas run in the workspace root, keeping what it keeps in a cache of the tests' own.
fn atlas(args: &[&str]) -> String {
    let cache = std::env::temp_dir().join(format!("atlas-view-cache-{}", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_atlas-code"))
        .args(args)
        .current_dir(root())
        .env("XDG_CACHE_HOME", cache)
        .output()
        .expect("atlas runs");
    String::from_utf8(out.stdout).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("atlas-view-{}-{name}", std::process::id()))
}

/// The project a page draws: its graph, flow and findings.
fn page_of(repo: &str) -> Value {
    let out = scratch(&format!("{}.html", repo.replace(|c: char| !c.is_alphanumeric(), "-")));
    atlas(&["view", repo, "--no-open", "--out", out.to_str().unwrap()]);
    let html = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    let data = &html[html.find("window.DATA = ").expect("the page holds its data") + "window.DATA = ".len()..];
    let data: Value = serde_json::Deserializer::from_str(data).into_iter().next().unwrap().unwrap();
    data["projects"].as_object().unwrap().values().next().unwrap().clone()
}

/// What `atlas-code check --json` prints: one document, a report per part, each part's findings in turn.
fn checked(repo: &str) -> Vec<Value> {
    let text = atlas(&["check", repo, "--json"]);
    let report: Value = serde_json::from_str(&text).expect("one JSON document");
    report["parts"].as_array().unwrap().iter().flat_map(|r| r["findings"].as_array().unwrap().clone()).collect()
}

fn analyzed(repo: &str) -> Value {
    let out = scratch(&format!("{}.json", repo.replace('/', "-")));
    atlas(&["analyze", repo, "-o", out.to_str().unwrap()]);
    let g = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let _ = std::fs::remove_file(&out);
    g
}

/// A page holds the findings `atlas-code check` lists, part by part, and each is about a node of the
/// graph it draws; that graph is the one `atlas-code analyze` reads, its parts merged and joined.
#[test]
fn a_page_holds_what_check_finds() {
    for repo in ["engine/tests/fixture", "engine/tests/fixture-parts"] {
        let mut page = page_of(repo);
        let findings = page["findings"].as_array().cloned().unwrap_or_default();
        assert!(!findings.is_empty(), "{repo} has findings to mark");
        assert_eq!(findings, checked(repo), "{repo}: the page's findings are check's, with the same values");
        let nodes: Vec<&str> = page["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap()).collect();
        for f in &findings {
            assert!(nodes.contains(&f["node"].as_str().unwrap()), "{repo}: {} is a node of the picture", f["node"]);
        }
        let g = page.as_object_mut().unwrap();
        for k in ["flow", "findings", "open", "view"] {
            g.remove(k);
        }
        assert!(Value::Object(g.clone()) == analyzed(repo), "{repo}: the page draws the graph `atlas-code analyze` reads");
    }
}

/// Without `--out`, what Atlas makes goes to `.atlas/` at the top of the git repository the
/// subject is in, read from a folder below it; the folder ignores itself, so git never sees it.
#[test]
fn what_atlas_makes_goes_to_atlas_at_the_top_of_the_repository() {
    let repo = scratch("made");
    let package = repo.join("src").join("made");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::write(repo.join("pyproject.toml"), "[project]\nname = \"made\"\nversion = \"0\"\n").unwrap();
    std::fs::write(package.join("__init__.py"), "def go() -> int:\n    return 1\n").unwrap();
    atlas(&["view", package.to_str().unwrap(), "--no-open"]);
    atlas(&["analyze", package.to_str().unwrap()]);
    let made = repo.join(".atlas");
    let mut names: Vec<String> = std::fs::read_dir(&made).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    names.sort();
    let ignore = std::fs::read_to_string(made.join(".gitignore")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&repo);
    assert_eq!(names, [".gitignore", "graph.json", "index", "made.html"]);
    assert!(ignore.lines().any(|l| l == "*"), "the folder ignores itself: {ignore:?}");
}

/// `--view` is the page's view: the page opens in it as given, and a member the page does not know
/// is refused before anything is read.
#[test]
fn view_opens_the_page_in_the_view_it_names() {
    let out = scratch("in-view.html");
    let view = r#"{"route":"fixture.cli.build","open":{"steps":["fixture.cli.build/2"]}}"#;
    atlas(&["view", "engine/tests/fixture", "--no-open", "--out", out.to_str().unwrap(), "--view", view]);
    let html = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    let data = &html[html.find("window.DATA = ").expect("the page holds its data") + "window.DATA = ".len()..];
    let data: Value = serde_json::Deserializer::from_str(data).into_iter().next().unwrap().unwrap();
    assert_eq!(data["projects"]["fixture"]["view"], serde_json::from_str::<Value>(view).unwrap());
    let refused = Command::new(env!("CARGO_BIN_EXE_atlas-code"))
        .args(["view", "engine/tests/fixture", "--no-open", "--view", r#"{"route":"fixture.cli.build","opne":{}}"#])
        .current_dir(root())
        .output()
        .unwrap();
    assert!(!refused.status.success());
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(said.contains("--view") && said.contains("unknown field `opne`"), "{said}");
}

/// An `--out` in a folder that does not exist yet makes that folder, for the page and the graph.
#[test]
fn out_makes_the_folders_it_names() {
    let repo = scratch("out");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(repo.join("pyproject.toml"), "[project]\nname = \"out\"\nversion = \"0\"\n").unwrap();
    std::fs::write(repo.join("out.py"), "def go() -> int:\n    return 1\n").unwrap();
    let page = repo.join("site").join("deep").join("index.html");
    let graph = repo.join("graphs").join("graph.json");
    atlas(&["view", repo.to_str().unwrap(), "--no-open", "--out", page.to_str().unwrap()]);
    atlas(&["analyze", repo.to_str().unwrap(), "-o", graph.to_str().unwrap()]);
    let (page_made, graph_made) = (page.is_file(), graph.is_file());
    let _ = std::fs::remove_dir_all(&repo);
    assert!(page_made, "the page is written to {}", page.display());
    assert!(graph_made, "the graph is written to {}", graph.display());
}

/// A folder is a set of the modules of its program, never a program of its own (`docs/reference/mathematics.md`, "One
/// fine plan, every picture its image", the focus): the page of a folder draws the graph of the project around it, by the
/// same names. A folder that is a project is that project, whatever holds it, and a package with no project of its own
/// language around it is read alone.
#[test]
fn a_folder_is_read_with_the_project_around_it() {
    let repo = scratch("around");
    for (file, text) in [
        ("package.json", "{ \"name\": \"tools\", \"private\": true }\n"),
        ("app/__init__.py", "def run() -> int:\n    return 1\n"),
        ("api/pyproject.toml", "[project]\nname = \"api\"\nversion = \"0\"\n"),
        ("api/src/api/__init__.py", ""),
        ("api/src/api/serve.py", "from api.inner.count import count\n\n\ndef serve() -> int:\n    return count(2)\n"),
        ("api/src/api/inner/__init__.py", ""),
        ("api/src/api/inner/count.py", "def count(n: int) -> int:\n    return n + 1\n"),
        ("api/data/names.txt", "one\n"),
    ] {
        let at = repo.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    let functions = |folder: &str| -> Vec<String> {
        let page = page_of(repo.join(folder).to_str().unwrap());
        let nodes = page["nodes"].as_array().unwrap().iter().filter(|n| n["kind"] == "function");
        nodes.map(|n| n["id"].as_str().unwrap().to_string()).collect()
    };
    let project = functions("api");
    assert_eq!(project, ["api.inner.count.count", "api.serve.serve"], "a project is read as it is");
    for folder in ["api/src", "api/src/api", "api/src/api/inner", "api/data"] {
        assert_eq!(functions(folder), project, "{folder} is a place in its project");
    }
    assert_eq!(functions("app"), ["app.run"], "a package no project of its language holds is read alone");
    let _ = std::fs::remove_dir_all(&repo);
}
