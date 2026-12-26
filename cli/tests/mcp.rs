//! `atlas-code mcp` spoken to as a client would: one JSON-RPC message per line.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

/// Send `msgs` to a fresh server in the workspace root, keeping what it keeps in a cache of the
/// tests' own, and collect its replies.
fn session(msgs: &[Value]) -> Vec<Value> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let cache = std::env::temp_dir().join(format!("atlas-mcp-cache-{}", std::process::id()));
    let mut child = Command::new(env!("CARGO_BIN_EXE_atlas-code"))
        .arg("mcp")
        .current_dir(root)
        .env("XDG_CACHE_HOME", cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("atlas-code mcp starts");
    let mut stdin = child.stdin.take().unwrap();
    for m in msgs {
        writeln!(stdin, "{m}").unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn call(id: u64, name: &str, args: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } })
}

fn text(reply: &Value) -> &str {
    reply["result"]["content"][0]["text"].as_str().unwrap_or("")
}

#[test]
fn a_client_initializes_lists_and_calls() {
    let replies = session(&[
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "0" } } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        call(3, "check", json!({ "path": "engine/tests/fixture", "principle": "choices" })),
        call(4, "explain", json!({ "principle": "sums" })),
        call(5, "route", json!({ "path": "engine/tests/fixture", "entry": "build" })),
        call(6, "explain", json!({ "principle": "kiss" })),
        call(7, "nothing", json!({})),
    ]);
    assert_eq!(replies.len(), 7, "a notification gets no answer");
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18", "the client's version, when spoken");
    assert!(replies[0]["result"]["instructions"].as_str().unwrap().contains("coaches"));
    let tools: Vec<&str> = replies[1]["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        tools,
        [
            "principles",
            "check",
            "revelation",
            "seals",
            "unseal",
            "explain",
            "outline",
            "routes",
            "route",
            "choices",
            "view",
            "changes",
            "shown",
            "look",
            "vision",
            "prophetize",
            "annotate",
            "notes",
            "resolve"
        ]
    );
    assert!(text(&replies[2]).contains("prepare tests `mode`"), "{}", text(&replies[2]));
    assert!(!text(&replies[2]).contains("\ndoors ·"), "only the principle asked for");
    assert!(text(&replies[3]).starts_with("A sum type is unwrapped where it arises."));
    assert_ne!(replies[4]["result"]["isError"], true, "{}", text(&replies[4]));
    assert!(text(&replies[4]).contains("fixture.cli.build"), "the route tool returns the requested entry: {}", text(&replies[4]));
    assert_eq!(replies[5]["result"]["isError"], true, "an unknown principle is the tool's error, said in words");
    assert_eq!(replies[6]["error"]["code"], -32602, "an unknown tool is a protocol error");
}

/// `check` with `json: true` gives the findings as data, the document `atlas-code check --json` prints: per
/// part its findings, each with what it is about, by role and id.
#[test]
fn check_gives_the_findings_as_data() {
    let replies = session(&[call(1, "check", json!({ "path": "engine/tests/fixture", "json": true }))]);
    assert_ne!(replies[0]["result"]["isError"], true, "{}", text(&replies[0]));
    let doc: Value = serde_json::from_str(text(&replies[0])).unwrap_or_else(|e| panic!("{e}: {}", text(&replies[0])));
    let findings: Vec<&Value> =
        doc["parts"].as_array().expect("parts").iter().flat_map(|p| p["findings"].as_array().expect("findings")).collect();
    let about: Vec<&Value> = findings.iter().filter_map(|f| f["about"].as_array()).flatten().collect();
    assert!(!about.is_empty(), "some finding says what it is about: {doc:#}");
    assert!(about.iter().all(|a| a["role"].is_string() && a["id"].is_string()), "{about:?}");
}

/// An agent can request a route by its entry's id, and a route that is not there is the tool's
/// error, said in words.
#[test]
fn an_agent_can_read_a_route_by_its_entry() {
    let replies = session(&[
        call(1, "route", json!({ "path": "engine/tests/fixture", "entry": "fixture.cli.build" })),
        call(2, "route", json!({ "path": "engine/tests/fixture", "entry": "fixture.cli.nowhere" })),
    ]);
    assert_ne!(replies[0]["result"]["isError"], true, "{}", text(&replies[0]));
    assert!(text(&replies[0]).contains("fixture.cli.build"), "{}", text(&replies[0]));
    assert_eq!(replies[1]["result"]["isError"], true, "{}", text(&replies[1]));
}

/// `changes` over MCP: an agent sees what its edit did to the routes.
#[test]
fn changes_shows_an_edit() {
    let from = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../engine/tests/fixture-ts"));
    let repo = std::env::temp_dir().join(format!("atlas-mcp-changes-{}", std::process::id())).join("fixture-ts");
    let _ = std::fs::remove_dir_all(&repo);
    let mut stack = vec![from.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let dest = repo.join(p.strip_prefix(&from).unwrap());
            if p.is_dir() {
                stack.push(p);
            } else {
                std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
                std::fs::copy(&p, dest).unwrap();
            }
        }
    }
    let git = |args: &[&str]| {
        assert!(Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(["-c", "user.name=atlas", "-c", "user.email=atlas@example.org", "-c", "commit.gpgsign=false"])
            .args(args)
            .status()
            .unwrap()
            .success())
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "fixture"]);
    let regels = repo.join("src/server/regels.ts");
    let src = std::fs::read_to_string(&regels).unwrap().replace("[await vat(\"x\")]", "[\"x\"]");
    std::fs::write(&regels, src).unwrap();
    let replies = session(&[call(1, "changes", json!({ "path": repo.to_string_lossy() }))]);
    let t = text(&replies[0]);
    assert!(t.contains("~ API · POST /api/regels\n    - step server.regels.vat\n"), "{t}");
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}

/// An agent draws the picture it means: a view, written as a page the human opens.
#[test]
fn view_writes_the_page_in_a_view() {
    let out = std::env::temp_dir().join(format!("atlas-mcp-view-{}.html", std::process::id()));
    let shown = json!({ "route": "fixture.cli.build", "open": { "functions": ["fixture.build.Pipeline.run"] } });
    let replies = session(&[call(1, "view", json!({ "path": "engine/tests/fixture", "view": shown, "out": out.to_string_lossy() }))]);
    assert!(text(&replies[0]).starts_with("Wrote "), "{}", text(&replies[0]));
    let page = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    let data = &page[page.find("window.DATA = ").expect("the page holds its data") + "window.DATA = ".len()..];
    let data: Value = serde_json::Deserializer::from_str(data).into_iter().next().unwrap().unwrap();
    assert_eq!(data["projects"]["fixture"]["view"], shown, "the page opens in the view");
    // a view the page does not know is said, not drawn as no view at all
    let replies = session(&[call(1, "view", json!({ "path": "engine/tests/fixture", "view": { "rout": "fixture.cli.build" } }))]);
    assert_eq!(replies[0]["result"]["isError"], true);
    assert!(text(&replies[0]).contains("unknown field `rout`"), "{}", text(&replies[0]));
}

#[test]
fn invalid_utf8_line_gets_a_parse_error_and_the_next_line_is_read() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let cache = std::env::temp_dir().join(format!("atlas-mcp-cache-{}", std::process::id()));
    let mut child = Command::new(env!("CARGO_BIN_EXE_atlas-code"))
        .arg("mcp")
        .current_dir(root)
        .env("XDG_CACHE_HOME", cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("atlas mcp starts");
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"\xff\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n").unwrap();
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    let replies: Vec<Value> = String::from_utf8(out.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), 2, "a malformed line gets an error and does not end the session");
    assert_eq!(replies[0]["error"]["code"], -32700);
    assert_eq!(replies[1], json!({ "jsonrpc": "2.0", "id": 1, "result": {} }));
}

/// `look` takes the view `view` takes, so it names each part of one that `view` names: a part an agent reads of in the one
/// tool it can give the other.
#[test]
fn look_names_what_a_view_opens_as_view_does() {
    use atlas_engine::sight::{Opened, Sight};
    // the parts a view has, as the reader of one says them when it is handed another
    let expected = |said: String| -> Vec<String> { said.split('`').skip(3).step_by(2).map(str::to_string).collect() };
    let mut parts = expected(serde_json::from_value::<Sight>(json!({ "no part": 1 })).unwrap_err().to_string());
    parts.extend(expected(serde_json::from_value::<Opened>(json!({ "no part": 1 })).unwrap_err().to_string()));
    let replies = session(&[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })]);
    let says = |tool: &str, part: &str| {
        let tool = replies[0]["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == tool).unwrap();
        let said = tool["description"].as_str().unwrap();
        said.contains(&format!("`{part}`")) || said.contains(&format!("`open.{part}`"))
    };
    let named: Vec<&String> = parts.iter().filter(|p| says("view", p)).collect();
    assert!(named.iter().any(|p| *p == "libraries") && named.len() > 10, "{named:?} of {parts:?}");
    let missing: Vec<&&String> = named.iter().filter(|p| !says("look", p)).collect();
    assert!(missing.is_empty(), "`look` does not name {missing:?}");
}

/// The one project the page at `out` holds.
fn drawn(out: &std::path::Path) -> Value {
    let page = std::fs::read_to_string(out).unwrap();
    let data = &page[page.find("window.DATA = ").expect("the page holds its data") + 14..];
    let data: Value = serde_json::Deserializer::from_str(data).into_iter().next().unwrap().unwrap();
    data["projects"].as_object().unwrap().values().next().unwrap().clone()
}

/// The folders of a program, from its root, each around a file of its code.
fn folders_of(program: &Value, root: &std::path::Path) -> std::collections::BTreeSet<std::path::PathBuf> {
    let files = program["nodes"].as_array().unwrap().iter().filter(|n| n["library"] != true).filter_map(|n| n["file"].as_str());
    let below = files.filter_map(|f| std::path::Path::new(f).strip_prefix(root).ok());
    below.flat_map(|f| f.ancestors().skip(1).map(std::path::Path::to_path_buf).collect::<Vec<_>>()).collect()
}

/// The tools that take a folder read one program, the one `view` draws of it, and answer about what the folder holds:
/// `routes` the routes that start in it and `check` the findings that stand in it, as each is said of the whole program.
/// So an id either gives is one `view` opens on, asked of the same folder. Asked of every folder of a program, the folder
/// of its package among them, whose modules go by the names the program gives them.
#[test]
fn what_a_tool_says_of_a_folder_is_what_the_program_says_there() {
    let out = std::env::temp_dir().join(format!("atlas-mcp-folders-{}.html", std::process::id()));
    let subjects = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../engine/tests"));
    for subject in ["fixture", "pairs/folders/python/clean", "pairs/folders/typescript/clean"] {
        let root = atlas_engine::repo::Repo::real(&subjects.join(subject));
        let view = |id: u64, folder: &std::path::Path, view: Value| {
            call(id, "view", json!({ "path": root.join(folder), "view": view, "out": out }))
        };
        assert_ne!(session(&[view(1, std::path::Path::new(""), json!({}))])[0]["result"]["isError"], true);
        let program = drawn(&out);
        let files: std::collections::HashMap<&str, &std::path::Path> = program["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|n| Some((n["id"].as_str()?, std::path::Path::new(n["file"].as_str()?))))
            .collect();
        // the ids `routes` lists, and the findings `check` gives, of a folder
        let folders: Vec<std::path::PathBuf> = folders_of(&program, &root).into_iter().collect();
        let asked: Vec<Value> = folders
            .iter()
            .flat_map(|f| {
                [call(1, "routes", json!({ "path": root.join(f) })), call(2, "check", json!({ "path": root.join(f), "json": true }))]
            })
            .collect();
        let replies = session(&asked);
        let routes = |i: usize| -> std::collections::BTreeSet<String> {
            text(&replies[2 * i]).lines().filter_map(|l| Some(l.strip_suffix(')')?.rsplit_once("  (")?.1.to_string())).collect()
        };
        let findings = |i: usize| -> Vec<Value> {
            let said = text(&replies[2 * i + 1]);
            let doc: Value = serde_json::from_str(said).unwrap_or_else(|e| panic!("{subject}/{}: {e}: {said}", folders[i].display()));
            doc["parts"].as_array().unwrap().iter().flat_map(|p| p["findings"].as_array().unwrap().clone()).collect()
        };
        let whole = folders.iter().position(|f| f.as_os_str().is_empty()).unwrap();
        assert!(folders.len() > 2 && !routes(whole).is_empty(), "{subject}: {folders:?}");
        for (i, folder) in folders.iter().enumerate() {
            let here = |id: &str| files.get(id).is_some_and(|f| f.starts_with(root.join(folder)));
            let want: std::collections::BTreeSet<String> = routes(whole).into_iter().filter(|id| here(id)).collect();
            assert_eq!(routes(i), want, "{subject}/{}: the routes that start in it", folder.display());
            let want: Vec<Value> = findings(whole).into_iter().filter(|f| here(f["node"].as_str().unwrap())).collect();
            assert_eq!(findings(i), want, "{subject}/{}: the findings that stand in it", folder.display());
            let mut ids = routes(i);
            ids.extend(findings(i).iter().map(|f| f["node"].as_str().unwrap().to_string()));
            // one of each folder is enough: `view` finds every id in the one graph it reads
            for id in ids.iter().take(1) {
                let said = session(&[view(1, folder, json!({ "route": id }))]);
                assert_ne!(said[0]["result"]["isError"], true, "{subject}/{}: {id}: {}", folder.display(), text(&said[0]));
                assert_eq!(drawn(&out)["view"]["route"], json!(id), "{subject}/{}", folder.display());
            }
        }
    }
    let _ = std::fs::remove_file(&out);
}

/// A view names its route by an id of the program it is of: one the program does not have is refused by name, with where
/// the ids are listed, and no page is written, for a page would show the overview in its place. Asked of the program and
/// of a folder of it alike.
#[test]
fn a_view_of_a_route_the_program_does_not_have_is_refused_by_name() {
    let out = std::env::temp_dir().join(format!("atlas-mcp-nowhere-{}.html", std::process::id()));
    let _ = std::fs::remove_file(&out);
    for folder in ["engine/tests/fixture", "engine/tests/fixture/src/fixture"] {
        let said = session(&[call(1, "view", json!({ "path": folder, "view": { "route": "cli.nowhere" }, "out": out }))]);
        assert_eq!(said[0]["result"]["isError"], true, "{folder}: {}", text(&said[0]));
        assert!(text(&said[0]).contains("`cli.nowhere`") && text(&said[0]).contains("`routes`"), "{folder}: {}", text(&said[0]));
        assert!(!out.exists(), "{folder}: no page of another view is written");
    }
}

/// Nor is one of groups that are no grouping of the program: they are refused in the words the outline has for it.
#[test]
fn a_view_of_groups_the_program_does_not_have_is_refused_as_the_outline_refuses_them() {
    let out = std::env::temp_dir().join(format!("atlas-mcp-groups-{}.html", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let groups = json!([{"name": "Runs", "holds": ["fixture.build.Pipeline.run"]}]);
    let said = session(&[
        call(1, "outline", json!({ "path": "engine/tests/fixture", "groups": groups })),
        call(2, "view", json!({ "path": "engine/tests/fixture", "view": { "outline": true, "groups": groups }, "out": out })),
    ]);
    assert!(said.iter().all(|reply| reply["result"]["isError"] == true), "{said:?}");
    assert!(text(&said[0]).contains("`fixture.build.Pipeline`"), "{}", text(&said[0]));
    assert_eq!(text(&said[1]), text(&said[0]));
    assert!(!out.exists(), "no page of another view is written");
}

/// A folder a tool cannot answer about is named once, with what is wrong with it: one that is not there, whatever else the
/// tool was asked, and one the reading leaves out. Every tool that takes a folder says so in one form.
#[test]
fn a_folder_that_cannot_be_read_is_named_once_with_why() {
    let repo = std::env::temp_dir().join(format!("atlas-mcp-refused-{}", std::process::id())).join("shop");
    let _ = std::fs::remove_dir_all(&repo);
    for (file, text) in [
        ("pyproject.toml", "[project]\nname = \"shop\"\nversion = \"0.1.0\"\n"),
        ("src/shop/__init__.py", "def run() -> int:\n    return 1\n"),
        ("src/node_modules/left/index.js", "export const left = 1;\n"),
    ] {
        std::fs::create_dir_all(repo.join(file).parent().unwrap()).unwrap();
        std::fs::write(repo.join(file), text).unwrap();
    }
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    let tools = ["check", "routes", "route", "choices", "view", "changes", "revelation", "seals"];
    for (folder, why) in [("nowhere", "does not exist"), ("src/nowhere", "does not exist"), ("src/node_modules", "holds no file")] {
        let at = repo.join(folder);
        let asked = tools.map(|t| call(1, t, json!({ "path": at, "entry": "run", "rev": "HEAD~1" })));
        for (tool, reply) in tools.iter().zip(session(&asked)) {
            let said = text(&reply);
            assert_eq!(reply["result"]["isError"], true, "{tool} of {folder}: {said}");
            assert_eq!(said.matches(at.to_str().unwrap()).count(), 1, "{tool} names {folder} once: {said}");
            assert!(said.contains(why) && !said.contains("HEAD~1"), "{tool} says why it does not read {folder}: {said}");
        }
    }
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}

/// So do the tools that tell the prophecies and what an edit changed: `revelation` and `seals` list the prophecies that
/// stand in the folder, by the names the program gives them and with the built code that leans on them wherever it stands,
/// and `changes` lists the routes that start in the folder or run a step that changed in it, and no finding or step of
/// another folder. A prophecy and a step in each of two folders tell one folder from the other.
#[test]
fn prophecies_and_changes_are_told_of_the_folder_in_the_words_of_the_program() {
    let repo = std::env::temp_dir().join(format!("atlas-mcp-shop-{}", std::process::id())).join("shop");
    let _ = std::fs::remove_dir_all(&repo);
    let write = |file: &str, text: &str| {
        let file = repo.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write("pyproject.toml", "[project]\nname = \"shop\"\nversion = \"0.1.0\"\n");
    write("src/shop/__init__.py", "def prophecy(**_):\n    return lambda item: item\n");
    write("src/shop/stock/__init__.py", "");
    write("src/shop/stock/count.py", "def count(shelf: str) -> int:\n    return len(shelf)\n");
    write("src/shop/stock/plan.py", "from shop import prophecy\n\n\n@prophecy(sealed=\"#1\")\ndef order(n: int) -> int: ...\n");
    write("src/shop/sales/__init__.py", "");
    write("src/shop/sales/price.py", "def price(n: int) -> int:\n    return n * 2\n");
    write("src/shop/sales/plan.py", "from shop import prophecy\n\n\n@prophecy(sealed=\"#2\")\ndef rebate(n: int) -> int: ...\n");
    let main = "from shop.sales.price import price\nfrom shop.stock.count import count\nfrom shop.stock.plan import order\n\n\ndef main() -> None:\n    print(price(count(\"ab\")), order(1))\n\n\nif __name__ == \"__main__\":\n    main()\n";
    write("tools/day.py", main);
    let git = |args: &[&str]| {
        let mut git = Command::new("git");
        git.arg("-C").arg(&repo).args(["-c", "user.name=atlas", "-c", "user.email=atlas@example.org", "-c", "commit.gpgsign=false"]);
        assert!(git.args(args).status().unwrap().success());
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "shop"]);
    write("src/shop/stock/count.py", "def count(shelf: str, full: bool = False) -> int:\n    return len(shelf)\n");

    let tools = ["revelation", "seals", "changes"];
    let ask = |folder: &str| {
        let asked: Vec<Value> = tools.iter().map(|t| call(1, t, json!({ "path": repo.join(folder) }))).collect();
        session(&asked).iter().map(|r| text(r).to_string()).collect::<Vec<_>>()
    };
    let (whole, stock, sales) = (ask(""), ask("src/shop/stock"), ask("src/shop/sales"));
    for (i, tool) in tools.iter().enumerate() {
        let (own, other) =
            if *tool == "changes" { ("stock.count.count", "sales") } else { ("src/shop/stock/plan.py", "src/shop/sales/plan.py") };
        assert!(whole[i].contains(own), "{tool} of the program: {}", whole[i]);
        assert!(stock[i].contains(own), "{tool} of the folder it stands in, in the same words: {}", stock[i]);
        assert!(!stock[i].contains(other) && !sales[i].contains(own), "{tool} of the other folder: {}\n{}", stock[i], sales[i]);
    }
    // what leans on a prophecy may stand outside its folder
    let leans = |said: &str| said.lines().any(|l| l.contains("main"));
    assert!(leans(&whole[0]) && leans(&stock[0]) && !leans(&sales[0]), "{}\n{}\n{}", whole[0], stock[0], sales[0]);
    // a folder without code holds no prophecy, and the tools say so of it by name
    write("data/items.csv", "item\n");
    for (tool, said) in tools.iter().zip(ask("data")).take(2) {
        assert!(
            said.contains(repo.join("data").to_str().unwrap()) && said.contains("no code"),
            "{tool} of a folder without code: {said:?}"
        );
    }
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}
