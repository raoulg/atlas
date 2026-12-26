//! The page `atlas-code view` writes: the graph `atlas-code analyze` writes, with the findings `atlas-code check`
//! lists, each at a node the picture knows.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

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
    page_since(repo, &[])
}

/// The project a page draws of `repo` between the revisions `range` names (`--since HEAD~1`), or as it is.
fn page_since(repo: &str, range: &[&str]) -> Value {
    let out = scratch(&format!("{}.html", repo.replace(|c: char| !c.is_alphanumeric(), "-")));
    atlas(&[&["view", repo, "--no-open", "--out", out.to_str().unwrap()], range].concat());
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
        // what the page holds beside the graph: what Atlas derives from it, and where the page opens
        let g = page.as_object_mut().unwrap();
        for k in ["flow", "uses", "outline", "findings", "open", "view"] {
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

/// A view with groups opens the page in it, whatever names are in it, and none of them is read as a part of the page. Groups that are
/// no grouping of the program are refused in the words `atlas-code outline --groups` refuses them in, and no page is written.
#[test]
fn a_view_opens_with_its_groups() {
    let out = scratch("grouped.html");
    let run = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_atlas-code")).args(args).current_dir(root()).output().unwrap();
    let view = |groups: &Value| {
        let view = serde_json::json!({"outline": true, "groups": groups}).to_string();
        (run(&["view", "engine/tests/fixture", "--no-open", "--out", out.to_str().unwrap(), "--view", &view]), view)
    };
    let groups = serde_json::json!([{"name": "</script><b>Runs</b>", "holds": ["fixture.cli", "fixture.build.Pipeline"]}]);
    let (made, given) = view(&groups);
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let html = std::fs::read_to_string(&out).unwrap();
    std::fs::remove_file(&out).unwrap();
    assert!(!html.contains("</script><b>Runs"), "a name ends no script");
    let data = &html[html.find("window.DATA = ").expect("the page holds its data") + "window.DATA = ".len()..];
    let data: Value = serde_json::Deserializer::from_str(data).into_iter().next().unwrap().unwrap();
    assert_eq!(data["projects"]["fixture"]["view"], serde_json::from_str::<Value>(&given).unwrap());

    let twice = serde_json::json!([{"name": "Runs", "holds": ["fixture.cli"]}, {"name": "Scoring", "holds": ["fixture.cli"]}]);
    let file = scratch("grouped.json");
    std::fs::write(&file, serde_json::json!({"groups": twice}).to_string()).unwrap();
    let outline = run(&["outline", "engine/tests/fixture", "--groups", file.to_str().unwrap()]);
    let _ = std::fs::remove_file(&file);
    let (refused, _) = view(&twice);
    assert!(!refused.status.success() && !out.exists(), "no page is written");
    assert_eq!(String::from_utf8_lossy(&refused.stderr), String::from_utf8_lossy(&outline.stderr));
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

/// The files below `dir`, at any depth.
fn files_below(dir: &std::path::Path) -> Vec<PathBuf> {
    let found = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path());
    found.flat_map(|p| if p.is_dir() { files_below(&p) } else { vec![p] }).collect()
}

/// A file of a revision is asked about by its place in the tree, wherever the revision was read from
/// (`docs/reference/mathematics.md`, "One fine plan, every picture its image", the focus). So a diff opens at the place the
/// folder is without one, where the two revisions have the same modules: the folder is asked its outline, and a comparison,
/// whose outline is not derived, its flowchart, on the same blocks; the root on the whole program. A folder whose module was deleted holds that module, which one revision has
/// and the tree does not: it is among the blocks in focus, and never in the rest. Asked of a diff with the working tree
/// and of one of two commits, of a folder of test code too.
#[test]
fn a_diff_opens_where_the_folder_does() {
    let top = scratch("diff");
    let _ = std::fs::remove_dir_all(&top);
    let from = root().join("engine/tests/pairs/folders/python");
    for file in files_below(&from) {
        let to = top.join(file.strip_prefix(&from).unwrap());
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(&file, &to).unwrap();
    }
    let repo = top.join("clean");
    let git = |args: &[&str]| {
        let mut git = Command::new("git");
        git.arg("-C").arg(&repo).args(["-c", "user.name=atlas", "-c", "user.email=atlas@example.org", "-c", "commit.gpgsign=false"]);
        assert!(git.args(args).status().unwrap().success(), "git {args:?}");
    };
    std::fs::create_dir_all(repo.join("tests")).unwrap();
    let test = "from shop.stock.count import table\n\n\ndef test_no_shelf() -> None:\n    assert table([]).empty\n";
    std::fs::write(repo.join("tests/test_count.py"), test).unwrap();
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "a shop"]);
    let (count, basket) = (repo.join("src/shop/stock/count.py"), repo.join("src/shop/sales/basket.py"));
    let edited = |file: &PathBuf, from: &str, to: &str| {
        let text = std::fs::read_to_string(file).unwrap().replace("\r\n", "\n");
        assert!(text.contains(from), "{}: {text}", file.display());
        std::fs::write(file, text.replace(from, to)).unwrap();
    };
    std::fs::write(&count, std::fs::read_to_string(&count).unwrap() + "\n\ndef none(shelf: Shelf) -> bool:\n    return shelf.count == 0\n")
        .unwrap();
    git(&["commit", "-q", "-am", "count a shelf that is empty"]);

    let opens = |folder: &str, range: &[&str]| {
        let page = page_since(repo.join(folder).to_str().unwrap(), range);
        assert_eq!(page["diff"].is_object(), !range.is_empty(), "{folder} {range:?}");
        // a package the picture passes through is a block of no level: its one name is that of the blocks in it
        let (mut view, cut) = (page["view"].clone(), &page["outline"]);
        if let Some([name]) = view["focus"].as_array().map(Vec::as_slice) {
            let levels = cut["inside"].as_object().into_iter().flatten().map(|(_, held)| held);
            let passed = levels.chain([&cut["top"]]).all(|held| !held.as_array().is_some_and(|ids| ids.contains(name)));
            if let Some(held) = name.as_str().and_then(|id| cut["inside"].get(id)).filter(|_| passed).cloned() {
                view["focus"] = held;
            }
        }
        json!([page["open"], view, page["at"]])
    };
    // the place a page is of: its part, its blocks (those in focus, or the one it points at; none for the whole program), and
    // whether it holds their test code
    let place = |opens: &Value| {
        let of = match (&opens[1]["focus"], &opens[2]) {
            (Value::Null, Value::Null) => json!([]),
            (Value::Null, at) => json!([at]),
            (focus, _) => focus.clone(),
        };
        json!([opens[1]["part"], of, opens[1]["tests"]])
    };
    let ranges: [&[&str]; 2] = [&["--since", "HEAD~1"], &["--since", "HEAD~1", "--until", "HEAD"]];
    for range in ranges {
        for folder in
            ["", "src/shop", "src/shop/stock", "src/shop/model", "src/shop/sales", "src/shop/sales/price", "tools", "tests", "data"]
        {
            let (diff, alone) = (opens(folder, range), opens(folder, &[]));
            assert_eq!(alone[1]["outline"], true, "{folder:?} opens on its outline");
            assert_eq!(diff[1]["outline"], Value::Null, "{folder:?} {range:?}: a comparison opens in the flowchart");
            assert_eq!(place(&diff), place(&alone), "{folder:?} {range:?}: the diff opens where the folder does");
            assert_eq!(alone[1]["tests"] == json!(true), folder == "tests", "{folder:?}: its test code where it holds no other: {alone}");
        }
        assert_eq!(opens("", range), json!([null, null, null]), "{range:?}: the root opens on the overview");
    }

    std::fs::remove_file(repo.join("src/shop/sales/price/rebate.py")).unwrap();
    edited(&basket, "from shop.sales.price.rebate import rebate\n", "");
    edited(&basket, " - rebate(basket)", "");
    git(&["commit", "-q", "-am", "no more rebates"]);
    for range in ranges {
        assert_eq!(opens("", range), json!([null, null, null]), "{range:?}: the root opens on the overview");
        for folder in ["src/shop/sales", "src/shop/sales/price"] {
            let view = opens(folder, range)[1].clone();
            let focus = view["focus"].as_array().unwrap_or_else(|| panic!("{folder} {range:?} opens on a focus: {view}"));
            let holds = |u: &str| "shop.sales.price.rebate" == u || "shop.sales.price.rebate".starts_with(&format!("{u}."));
            assert!(focus.iter().any(|u| holds(u.as_str().unwrap())), "{folder} {range:?} holds the module it lost: {view}");
        }
    }
    let _ = std::fs::remove_dir_all(&top);
}

/// A folder of the project with no file in its reading is no place in the picture: the command says so by the folder's
/// name, with the rule that leaves its files out, and draws no other page in its place. A folder with files and no code is
/// read, and opens on the whole program.
#[test]
fn a_folder_the_reading_leaves_out_is_refused_by_name() {
    let repo = scratch("left-out");
    let _ = std::fs::remove_dir_all(&repo);
    for (file, text) in [
        ("pyproject.toml", "[project]\nname = \"shop\"\nversion = \"0\"\n"),
        ("src/shop/__init__.py", "def run() -> int:\n    return 1\n"),
        (".gitignore", "out/\n"),
        ("out/made/run.py", "def made() -> int:\n    return 1\n"),
        ("src/node_modules/left/index.js", "export const left = 1;\n"),
        (".hidden/run.py", "def hidden() -> int:\n    return 1\n"),
        ("data/names.txt", "one\n"),
    ] {
        let at = repo.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::create_dir_all(repo.join("empty")).unwrap();
    let page = scratch("left-out.html");
    let view = |folder: &str| {
        let _ = std::fs::remove_file(&page);
        let run = Command::new(env!("CARGO_BIN_EXE_atlas-code"))
            .args(["view", "--no-open", "--out", page.to_str().unwrap(), repo.join(folder).to_str().unwrap()])
            .env("XDG_CACHE_HOME", scratch("left-out-cache"))
            .output()
            .unwrap();
        (run.status.success(), String::from_utf8_lossy(&run.stderr).to_string())
    };
    for (folder, why) in [
        ("out", ".gitignore"),
        ("out/made", ".gitignore"),
        ("src/node_modules", "`node_modules`"),
        (".hidden", "`.hidden`"),
        ("empty", "no file"),
    ] {
        let (drawn, said) = view(folder);
        assert!(!drawn && !page.exists(), "{folder} draws no page: {said}");
        assert!(said.contains(repo.join(folder).to_str().unwrap()) && said.contains(why), "{folder} is named, with why: {said}");
    }
    let (drawn, said) = view("data");
    assert!(drawn && page.exists(), "a folder without code is read: {said}");
    let _ = std::fs::remove_dir_all(&repo);
    let _ = std::fs::remove_file(&page);
}
