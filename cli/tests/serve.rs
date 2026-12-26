//! `atlas-code serve` and `atlas-code mcp` sharing one page: the page says what it shows and an agent reads
//! it, an agent points at a box and the page goes there once, and a note the reader writes is
//! resolved by an agent, never by its reading alone, and opened again by the reader. The page follows the code: a changed file is drawn
//! anew, and the page knows which drawing it is. what an agent has in view is drawn beside the
//! working tree, and what it says of a box is shown on it.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use serde_json::{json, Value};

/// A Python program in a repository of its own, one per test.
fn repository(test: &str) -> PathBuf {
    let repo = std::env::temp_dir().join(format!("atlas-serve-{}-{test}", std::process::id())).join("spots");
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(repo.join("src/spots")).unwrap();
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::write(repo.join("pyproject.toml"), "[project]\nname = \"spots\"\nversion = \"0.1.0\"\n").unwrap();
    std::fs::write(repo.join("src/spots/__init__.py"), "def count(n: int) -> int:\n    return n + 1\n").unwrap();
    repo
}

/// A process a test started, ended with the test however the test ends.
struct Served(Child);

impl std::ops::Deref for Served {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.0
    }
}

impl std::ops::DerefMut for Served {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.0
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// How long a test waits for an answer before it fails.
const ANSWER: std::time::Duration = std::time::Duration::from_secs(120);

/// What `child` writes to its standard output until it ends, which it must within `seconds`.
fn output(mut child: Child, seconds: u64) -> Vec<u8> {
    let mut stdout = child.stdout.take().unwrap();
    let reading = std::thread::spawn(move || {
        let mut out = vec![];
        let _ = stdout.read_to_end(&mut out);
        out
    });
    let mut child = Served(child);
    assert!(ends_within(&mut child, seconds), "atlas-code mcp answers within {seconds} s");
    reading.join().unwrap()
}

/// The server, and the address it serves at, read from what it says when it starts.
fn serve(repo: &Path) -> (Served, String) {
    serve_with(repo, &[])
}

/// The server, started with `more` arguments; its standard input is a pipe the test holds.
fn serve_with(repo: &Path, more: &[&str]) -> (Served, String) {
    let cache = std::env::temp_dir().join(format!("atlas-serve-cache-{}", std::process::id()));
    let mut child = Command::new(env!("CARGO_BIN_EXE_atlas-code"))
        .args(["serve", "--no-open", "--port", "0"])
        .args(more)
        .arg(repo)
        .env("XDG_CACHE_HOME", cache)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("atlas-code serve starts");
    let lines = BufReader::new(child.stderr.take().unwrap()).lines().map_while(Result::ok);
    let child = Served(child);
    let line = lines.take(8).find(|l| l.contains("http://")).expect("the server says where it serves");
    let at = line.split("http://").nth(1).and_then(|r| r.split('/').next()).unwrap_or_else(|| panic!("an address: {line}")).to_string();
    (child, at)
}

/// A connection to the server, which fails the test when an answer does not come in time.
fn connect(at: &str) -> TcpStream {
    let conn = TcpStream::connect(at).unwrap();
    conn.set_read_timeout(Some(ANSWER)).unwrap();
    conn
}

/// A request as the page sends it, from the page itself when `own`: the status line and the body.
fn send(at: &str, method: &str, path: &str, body: Option<&Value>, own: bool) -> (String, String) {
    ask(at, method, path, body, if own { "X-Atlas: 1\r\n" } else { "" })
}

/// A request with the headers `more`, as a browser adds them: the status line and the body.
fn ask(at: &str, method: &str, path: &str, body: Option<&Value>, more: &str) -> (String, String) {
    let mut conn = connect(at);
    let body = body.map(Value::to_string).unwrap_or_default();
    write!(
        conn,
        "{method} {path} HTTP/1.1\r\nHost: {at}\r\n{more}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut text = String::new();
    conn.read_to_string(&mut text).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_string(), body.to_string())
}

/// What a browser says of a request a page of this address made, or one the reader made at the
/// address bar, and of one a page of another site made.
const SAME: &str = "Sec-Fetch-Site: same-origin\r\n";
const READER: &str = "Sec-Fetch-Site: none\r\n";
const ELSEWHERE: &str = "Sec-Fetch-Site: cross-site\r\n";

/// One tool of `atlas-code mcp`, called on `repo`: its text.
fn tool(repo: &Path, name: &str, mut args: Value) -> String {
    args["path"] = json!(repo.to_str().unwrap());
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    let mut child = Command::new(env!("CARGO_BIN_EXE_atlas-code")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    writeln!(child.stdin.take().unwrap(), "{call}").unwrap();
    let reply: Value = serde_json::from_slice(&output(child, ANSWER.as_secs())).unwrap();
    reply["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{reply}")).to_string()
}

fn complete(at: &str) -> (String, String) {
    for _ in 0..300 {
        let (_, body) = send(at, "GET", "/api/drawn", None, false);
        let state: Value = serde_json::from_str(&body).unwrap();
        if state["phase"] == "ready" {
            let (_, page) = send(at, "GET", "/", None, false);
            return (state["drawn"].as_str().unwrap().to_string(), page);
        }
        assert_ne!(state["phase"], "failed", "{state}");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("the complete page was not served");
}

fn snapshot(at: &str) -> Value {
    serde_json::from_str(&send(at, "GET", "/api/snapshot", None, false).1).unwrap()
}

#[test]
fn the_page_and_the_agent_share_one_view() {
    let repo = repository("shared");
    let (mut server, at) = serve(&repo);

    let (_, page) = complete(&at);
    assert!(page.contains("/api/snapshot"), "the viewer requests its current reading");
    assert_eq!(snapshot(&at)["projects"]["spots"]["served"], true);
    let (history, page) = send(&at, "GET", "/history", None, false);
    assert!(history.contains("200") && page.contains("Atlas history"), "the history beside the page: {history}");
    // a page to keep runs an analysis: for the page's own link, or its reader, never for another site
    let export = |more: &str| {
        let mut conn = connect(&at);
        write!(conn, "GET /export?v=%7B%22route%22%3A%22spots.count%22%7D HTTP/1.1\r\nHost: {at}\r\n{more}\r\n").unwrap();
        let mut export = String::new();
        conn.read_to_string(&mut export).unwrap();
        export
    };
    for refused in ["", ELSEWHERE, "Sec-Fetch-Site: same-site\r\n", "Referer: https://example.org/\r\n"] {
        assert!(export(refused).starts_with("HTTP/1.1 403"), "a page of another site runs no analysis: {refused:?}");
    }
    let kept = export(SAME);
    assert!(kept.contains("Content-Disposition: attachment; filename=\"spots.html\""), "the page to keep as a file");
    assert!(
        kept.contains("\"view\":{\"route\":\"spots.count\"}") && !kept.contains("\"served\":true"),
        "opened in the reader's view, and needing no server"
    );
    assert!(export(READER).starts_with("HTTP/1.1 200") && export("X-Atlas: 1\r\n").starts_with("HTTP/1.1 200"));
    let (history, _) = ask(&at, "GET", "/view?b=worktree", None, ELSEWHERE);
    assert!(history.contains("403"), "nor does a reading of the history: {history}");
    let shown = json!({"view": {"route": "spots.count"}, "selected": "spots.count", "boxes": [{"id": "spots.count", "label": "count"}], "lines": []});
    let (refused, _) = send(&at, "POST", "/api/shown", Some(&shown), false);
    assert!(refused.contains("403"), "a page of another site changes nothing: {refused}");
    assert!(send(&at, "POST", "/api/shown", Some(&shown), true).0.contains("200"));
    let read = tool(&repo, "shown", json!({}));
    assert!(
        read.contains("\"route\":\"spots.count\"") && read.contains("count (spots.count)") && read.contains("Selected: spots.count"),
        "{read}"
    );

    tool(&repo, "look", json!({"view": {"route": "spots.count"}, "at": "spots.count"}));
    assert!(ask(&at, "GET", "/api/look", None, ELSEWHERE).0.contains("403"), "a page of another site takes no look");
    assert!(send(&at, "GET", "/api/look", None, false).0.contains("403"));
    let (_, look) = ask(&at, "GET", "/api/look", None, SAME);
    assert_eq!(serde_json::from_str::<Value>(&look).unwrap(), json!({"view": {"route": "spots.count"}, "at": "spots.count"}));
    assert!(ask(&at, "GET", "/api/look", None, SAME).0.contains("204"), "the page goes there once");

    let note = json!({"on": "spots.count", "label": "count", "view": {"route": "spots.count"}, "text": "why one more?"});
    let (_, kept) = send(&at, "POST", "/api/notes", Some(&note), true);
    let id = serde_json::from_str::<Value>(&kept).unwrap()["id"].as_u64().unwrap();
    let state = || serde_json::from_str::<Value>(&send(&at, "GET", "/api/notes", None, false).1).unwrap()[0]["state"].clone();
    assert_eq!(state(), "open");
    let listed = tool(&repo, "notes", json!({}));
    assert!(listed.contains("why one more?"), "{listed}");
    assert!(listed.contains(&format!("Its place: http://{at}/#v=")) && listed.contains("at=spots.count"), "a link to its place: {listed}");
    assert_eq!(state(), "seen", "reading a note marks it seen, and leaves it unresolved");
    assert!(tool(&repo, "notes", json!({})).contains("why one more?"), "a seen note is still open");
    tool(&repo, "resolve", json!({"id": id, "commit": "3a2b1c9"}));
    assert_eq!(state(), "resolved");
    let after = tool(&repo, "notes", json!({}));
    assert!(after.contains("No open notes") && after.contains("Resolved while the page is served"), "{after}");
    let (beyond, _) = send(&at, "POST", "/api/notes/reopen", Some(&json!({"id": (1u64 << 32) + id, "text": "again"})), true);
    assert!(!beyond.contains("200"), "2³² + {id} names no note: {beyond}");
    assert_eq!(state(), "resolved", "and opens none");
    let (_, again) = send(&at, "POST", "/api/notes/reopen", Some(&json!({"id": id, "text": "how does that make it one more?"})), true);
    assert_eq!(serde_json::from_str::<Value>(&again).unwrap()["text"], "why one more?\nhow does that make it one more?");
    assert_eq!(state(), "open", "the reader opened it again, for the agent to read anew");
    tool(&repo, "resolve", json!({"id": id}));

    let ignored = std::fs::read_to_string(repo.join(".atlas/.gitignore")).unwrap_or_default();
    server.kill().ok();
    // the next page starts without the notes resolved before it
    let (mut next, at) = serve(&repo);
    assert_eq!(send(&at, "GET", "/api/notes", None, false).1, "[]", "no graveyard");
    next.kill().ok();
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
    assert!(ignored.lines().any(|l| l == "*"), "what the page and the agent share stays out of git");
}

/// An agent brings a grouping to the page and reads back the one that stands there: the page is handed the groups as they are given, and
/// what it shows goes back to the agent with them, in the form `look` takes, and into the page a reader keeps. One that is no grouping of
/// the code is refused in the words the outline refuses it in, and the page is asked to look nowhere. The code is that of the folder that is
/// served, a repository or a project in one, wherever in the repository the agent runs.
#[test]
fn a_grouping_goes_to_the_page_and_back() {
    let repo = repository("groups");
    std::fs::write(repo.join("src/spots/draw.py"), "from spots import count\n\n\ndef draw(n: int) -> int:\n    return count(n)\n").unwrap();
    let (_server, at) = serve(&repo);
    complete(&at);
    let looked = || ask(&at, "GET", "/api/look", None, SAME);
    let view = json!({"outline": true, "focus": ["group:Pictures & <b>"], "groups": [
        {"name": "Pictures & <b>", "holds": ["draw", {"name": "Zählen", "holds": ["spots.count"]}]},
    ]});
    tool(&repo, "look", json!({"view": view}));
    assert_eq!(serde_json::from_str::<Value>(&looked().1).unwrap()["view"], view, "the page goes to the groups as they are given");
    let shown = json!({"view": view, "selected": "", "boxes": [], "lines": []});
    assert!(send(&at, "POST", "/api/shown", Some(&shown), true).0.contains("200"));
    let told = tool(&repo, "shown", json!({}));
    let told: Value = serde_json::from_str(told.lines().next().and_then(|l| l.strip_prefix("View: ")).expect("the view")).unwrap();
    assert_eq!(told, view, "and the agent reads them back");
    let v: String = view.to_string().bytes().map(|b| format!("%{b:02X}")).collect();
    let (status, kept) = ask(&at, "GET", &format!("/export?v={v}"), None, SAME);
    assert!(status.contains("200"), "{status}");
    assert_eq!(project_of(&kept)["view"], view, "a page to keep has them");

    for groups in [
        json!([{"name": "Runs", "holds": ["spots.count"]}, {"name": "Scoring", "holds": ["count"]}]),
        json!([{"name": "Runs", "holds": ["no.such"]}]),
        json!([{"name": "Runs"}]),
    ] {
        let why = tool(&repo, "outline", json!({"groups": groups}));
        let said = tool(&repo, "look", json!({"view": {"outline": true, "groups": groups}}));
        assert!(!why.is_empty() && said.contains(&why), "`look` says {said}, the outline {why}");
        assert!(looked().0.contains("204"), "the page stays where it is");
    }
    // from a folder of it with a manifest of its own, a group of code that lies elsewhere
    std::fs::create_dir_all(repo.join("tools/draw")).unwrap();
    std::fs::write(repo.join("tools/pyproject.toml"), "[project]\nname = \"tools\"\nversion = \"0.1.0\"\n").unwrap();
    std::fs::write(repo.join("tools/draw/__init__.py"), "def line(n: int) -> int:\n    return n\n").unwrap();
    let there = json!({"outline": true, "groups": [{"name": "Runs", "holds": ["spots.draw"]}]});
    let said = tool(&repo.join("tools"), "look", json!({"view": there}));
    assert_eq!(serde_json::from_str::<Value>(&looked().1).unwrap_or_default()["view"], there, "{said}");
    // a view with an empty grouping is the one without
    tool(&repo, "look", json!({"view": {"outline": true, "groups": []}}));
    assert_eq!(serde_json::from_str::<Value>(&looked().1).unwrap()["view"], json!({"outline": true}));

    // a project served by itself has the names of its own reading, where the whole repository has it beside another of its name
    for project in ["day", "night"] {
        std::fs::create_dir_all(repo.join(project).join("watch")).unwrap();
        std::fs::write(repo.join(project).join("pyproject.toml"), "[project]\nname = \"watch\"\nversion = \"0.1.0\"\n").unwrap();
        std::fs::write(repo.join(project).join("watch/__init__.py"), "").unwrap();
        std::fs::write(repo.join(project).join("watch/rounds.py"), "def walk(n: int) -> int:\n    return n\n").unwrap();
    }
    let night = json!({"outline": true, "groups": [{"name": "Runs", "holds": ["watch.rounds"]}]});
    let (_night, at) = serve(&repo.join("night"));
    complete(&at);
    for from in [repo.join("night"), repo.clone()] {
        let said = tool(&from, "look", json!({"view": night}));
        let look = ask(&at, "GET", "/api/look", None, SAME).1;
        assert_eq!(serde_json::from_str::<Value>(&look).unwrap_or_default()["view"], night, "from {}: {said}", from.display());
    }
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}

/// What the server has drawn: the name of the drawing a page shows.
/// Whether `child` has ended within `seconds`.
fn ends_within(child: &mut Child, seconds: u64) -> bool {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    while std::time::Instant::now() < until {
        if child.try_wait().unwrap().is_some() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

#[test]
fn a_server_started_by_a_program_ends_with_it() {
    let repo = repository("tethered");
    let (mut tethered, _) = serve_with(&repo, &["--exit-on-stdin-close"]);
    let (mut free, _) = serve(&repo);
    // the system closes a program's end of the pipe when the program ends, however it ends
    drop(tethered.stdin.take());
    drop(free.stdin.take());
    assert!(ends_within(&mut tethered, 10), "the server ends once its standard input closes");
    assert!(tethered.wait().unwrap().success());
    assert!(!ends_within(&mut free, 1), "a server started without the flag serves on, as from a terminal");
    free.kill().ok();
}

fn drawn(at: &str) -> Option<String> {
    let (_, body) = send(at, "GET", "/api/drawn", None, false);
    let state = serde_json::from_str::<Value>(&body).ok()?;
    (state["phase"] == "ready").then(|| state["drawn"].as_str().map(String::from)).flatten()
}

#[test]
fn the_page_follows_the_code() {
    let repo = repository("follows");
    let (mut server, at) = serve(&repo);

    let (first, page) = complete(&at);
    assert!(page.contains("/api/snapshot"), "the served viewer requests complete readings");
    assert_eq!(snapshot(&at)["projects"]["spots"]["drawn"], first);

    std::fs::write(
        repo.join("src/spots/__init__.py"),
        "def count(n: int) -> int:\n    return n + 1\n\n\ndef twice(n: int) -> int:\n    return count(count(n))\n",
    )
    .unwrap();
    let next = (0..60)
        .find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(500));
            drawn(&at).filter(|d| *d != first)
        })
        .expect("the server draws the changed code by itself");
    let updated = snapshot(&at);
    assert_eq!(updated["projects"]["spots"]["drawn"], next);
    assert!(updated["projects"]["spots"]["nodes"].to_string().contains("spots.twice"), "the snapshot holds the changed code");

    server.kill().ok();
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}

/// The page rests on what its reading asked of the working tree. A file no reader asks about (a
/// picture, a note) leaves the page as it was drawn; a file of code where the reader lists the code
/// is drawn, and so is another `.atlasignore`, which the listing leaves out.
#[test]
fn the_page_is_drawn_again_when_what_it_rests_on_changes() {
    let repo = repository("rests");
    std::fs::create_dir_all(repo.join("docs")).unwrap();
    std::fs::write(repo.join("docs/index.md"), "# spots\n").unwrap();
    let (mut server, at) = serve(&repo);
    let (first, _) = complete(&at);
    let next = |after: &str| {
        (0..60)
            .find_map(|_| {
                std::thread::sleep(std::time::Duration::from_millis(500));
                drawn(&at).filter(|d| d != after)
            })
            .expect("the server draws the change by itself")
    };

    std::fs::create_dir_all(repo.join("docs/img")).unwrap();
    std::fs::write(repo.join("docs/img/spots.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\"/>\n").unwrap();
    std::fs::write(repo.join("notes.txt"), "a note\n").unwrap();
    // the watch looks every second, and draws a change once it has stayed for a second
    std::thread::sleep(std::time::Duration::from_secs(5));
    let (_, body) = send(&at, "GET", "/api/drawn", None, false);
    let state: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(state["drawn"], first.as_str(), "a file no reader asks about draws nothing: {state}");
    assert_eq!(state["drawing"], false, "{state}");

    std::fs::write(repo.join("src/spots/twice.py"), "from spots import count\n\n\ndef twice(n: int) -> int:\n    return count(count(n))\n")
        .unwrap();
    let second = next(&first);
    assert!(snapshot(&at)["projects"]["spots"]["nodes"].to_string().contains("spots.twice.twice"), "the new module is drawn");

    std::fs::write(repo.join(".atlasignore"), "src/spots/twice.py  # a sketch\n").unwrap();
    next(&second);

    server.kill().ok();
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}

/// Beside the page, the files Atlas reads, each with what the graph defines in it: the code's file
/// holds its function, a file the graph defines nothing in is listed with none, and what git keeps
/// or ignores is not listed.
#[test]
fn the_files_are_listed_with_what_the_graph_defines_in_them() {
    let repo = repository("files");
    std::fs::write(repo.join("README.md"), "# spots\n").unwrap();
    std::fs::write(repo.join(".gitignore"), "out/\n").unwrap();
    std::fs::create_dir_all(repo.join("out")).unwrap();
    std::fs::write(repo.join("out/counts.csv"), "n\n1\n").unwrap();
    let (mut server, at) = serve(&repo);

    complete(&at);
    let (status, body) = send(&at, "GET", "/api/files", None, false);
    assert_eq!(status, "HTTP/1.1 200 OK");
    let listed: Value = serde_json::from_str(&body).unwrap();
    let files: Vec<&Value> = listed["files"].as_array().unwrap().iter().collect();
    let file = |path: &str| files.iter().find(|f| f["path"] == path).copied();
    let code = file("src/spots/__init__.py").expect("the code's file is listed");
    let named: Vec<&str> = code["facts"].as_array().unwrap().iter().filter_map(|f| f["name"].as_str()).collect();
    assert!(named.contains(&"count"), "the function is a fact of its file: {code}");
    assert!(
        code["facts"].as_array().unwrap().iter().all(|f| f["entry"].is_null() || f["entry"].is_string()),
        "each fact says what kind of route starts at it, if one does"
    );
    assert_eq!(file("README.md").expect("a file without code is listed")["facts"], json!([]));
    assert!(file("out/counts.csv").is_none(), "what git ignores is not listed");
    assert!(files.iter().all(|f| !f["path"].as_str().unwrap().starts_with(".git/")), "what git keeps is not listed");

    server.kill().ok();
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}

/// An agent shows a change as the files it would write, and the page draws the working tree
/// and the vision as one picture, the vision's step marked; the working tree stays as it was,
/// and once the vision is retracted the page draws the working tree alone.
#[test]
fn a_vision_is_drawn_beside_the_working_tree() {
    let repo = repository("vision");
    let (mut server, at) = serve(&repo);
    let (first, _) = complete(&at);

    let sketch = "def count(n: int) -> int:\n    return n + 1\n\n\ndef twice(n: int) -> int:\n    return count(count(n))\n";
    let told = tool(&repo, "vision", json!({"title": "count twice", "files": {"src/spots/__init__.py": sketch}}));
    assert!(told.starts_with("Envisioned: count twice."), "{told}");
    assert!(told.contains("+ Library · twice"), "what the vision does to the routes: {told}");
    assert!(!std::fs::read_to_string(repo.join("src/spots/__init__.py")).unwrap().contains("twice"), "the working tree stays");

    let next = (0..60)
        .find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(500));
            drawn(&at).filter(|d| *d != first)
        })
        .expect("the server draws the vision by itself");
    let page = snapshot(&at).to_string();
    assert!(page.contains(&format!("\"drawn\":\"{next}\"")), "the snapshot is the vision");
    assert!(
        page.contains("\"diff\":") && page.contains("\"subject\":\"count twice\"") && page.contains("spots.twice"),
        "A and B as one picture"
    );
    let (_, body) = send(&at, "GET", "/api/files", None, false);
    let listed: Value = serde_json::from_str(&body).unwrap();
    let code = listed["files"].as_array().unwrap().iter().find(|f| f["path"] == "src/spots/__init__.py").unwrap();
    let names: Vec<&str> = code["facts"].as_array().unwrap().iter().filter_map(|f| f["name"].as_str()).collect();
    assert!(names.contains(&"count") && names.contains(&"twice"), "a file of the vision is the file of the tree it stands for: {code}");

    assert!(tool(&repo, "vision", json!({"retract": true})).contains("retracted"));
    let alone = (0..60)
        .find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(500));
            drawn(&at).filter(|d| *d != next)
        })
        .expect("the server draws the working tree again");
    let page = snapshot(&at).to_string();
    assert!(page.contains(&format!("\"drawn\":\"{alone}\"")) && !page.contains("\"diff\":"), "the working tree alone");

    server.kill().ok();
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}

/// An agent says what the code does not, on a box or a line, and the page shows it in the agent's
/// words; a new annotation on the same box replaces the last, and an empty one takes it away.
#[test]
fn an_agent_annotates_a_box() {
    let repo = repository("annotate");
    let (mut server, at) = serve(&repo);
    let annotations = || serde_json::from_str::<Value>(&send(&at, "GET", "/api/annotations", None, false).1).unwrap();

    assert!(tool(&repo, "annotate", json!({"on": "spots.count", "text": "counts one up"})).contains("1 annotation"));
    assert_eq!(annotations(), json!([{"on": "spots.count", "text": "counts one up"}]));
    tool(&repo, "annotate", json!({"on": "spots.count", "text": "adds one"}));
    assert_eq!(annotations(), json!([{"on": "spots.count", "text": "adds one"}]), "the last word replaces the one before");
    tool(&repo, "annotate", json!({"on": "spots.count", "text": ""}));
    assert_eq!(annotations(), json!([]));

    server.kill().ok();
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}

/// An agent decides its vision: the files are written into the tree with what the vision adds
/// marked as prophecy, the vision is retracted, and the revelation lists what was decided. A
/// vision that replaces what exists is refused, and is left as it was.
#[test]
fn a_decided_vision_is_written_as_prophecy() {
    let repo = repository("prophetize");
    let init = repo.join("src/spots/__init__.py");
    let sketch = |body: &str| format!("def count(n: int) -> int:\n    {body}\n\n\ndef twice(n: int) -> int: ...\n");

    tool(&repo, "vision", json!({"title": "count twice", "files": {"src/spots/__init__.py": sketch("return n")}}));
    let refused = tool(&repo, "prophetize", json!({}));
    assert!(refused.contains("changes `spots.count`") && refused.contains("supersedes"), "{refused}");
    assert!(!std::fs::read_to_string(&init).unwrap().contains("twice"), "a refused vision writes nothing");
    assert!(repo.join(".atlas/vision.json").exists(), "and stays as it was");

    tool(&repo, "vision", json!({"title": "count twice", "files": {"src/spots/__init__.py": sketch("return n + 1")}}));
    let told = tool(&repo, "prophetize", json!({"supersedes": {"spots.twice": "spots.count"}}));
    assert!(told.contains("Marked as prophecies: spots.twice") && told.contains("no `prophecy` function"), "{told}");
    let written = std::fs::read_to_string(&init).unwrap();
    assert!(written.contains("@prophecy(supersedes=\"spots.count\")\ndef twice"), "{written}");
    assert!(!repo.join(".atlas/vision.json").exists(), "the vision is retracted");
    let revelation = tool(&repo, "revelation", json!({}));
    assert!(revelation.contains("twice  supersedes `spots.count`"), "{revelation}");
}

/// A seal is broken by name: `sealed=..` leaves the marker and nothing else changes. Which seals
/// can be broken is the issues' to say (`closed`, asked of GitHub with `gh`), so with none to ask
/// nothing is broken, and the seals are still listed.
#[test]
fn a_seal_is_broken_by_naming_it() {
    let repo = repository("unseal");
    let init = repo.join("src/spots/__init__.py");
    std::fs::write(
        &init,
        "def prophecy(**_: str):\n    return lambda item: item\n\n\n@prophecy(sealed=\"#7\", supersedes=\"spots.prophecy\")\ndef twice(n: int) -> int: ...\n",
    )
    .unwrap();
    let listed = tool(&repo, "seals", json!({}));
    assert!(listed.contains("1 sealed, 0 to break") && listed.contains("twice  sealed on #7"), "{listed}");
    assert_eq!(tool(&repo, "unseal", json!({"closed": true})), "No seal to break.");
    assert!(tool(&repo, "unseal", json!({})).contains("takes the `ids`"));
    let told = tool(&repo, "unseal", json!({"ids": ["spots.twice"]}));
    assert!(told.contains("Seals broken: spots.twice"), "{told}");
    let written = std::fs::read_to_string(&init).unwrap();
    assert!(written.contains("@prophecy(supersedes=\"spots.prophecy\")\ndef twice"), "{written}");
    assert!(tool(&repo, "seals", json!({})).contains("0 sealed"));
}

/// Several tools of one `atlas-code mcp` on `repo`, called in turn: each one's reply.
fn tools(repo: &Path, calls: &[(&str, Value)]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_atlas-code")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for (i, (name, args)) in calls.iter().enumerate() {
        let mut args = args.clone();
        args["path"] = json!(repo.to_str().unwrap());
        writeln!(stdin, "{}", json!({"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": {"name": name, "arguments": args}}))
            .unwrap();
    }
    drop(stdin);
    output(child, ANSWER.as_secs()).split(|b| *b == b'\n').filter(|l| !l.is_empty()).map(|l| serde_json::from_slice(l).unwrap()).collect()
}

/// The page and an agent writing notes at once lose none and mix none: while the page adds notes over
/// several connections at once (threads of `atlas-code serve`), an agent in another process (`atlas-code mcp`)
/// reads the notes and resolves the ones written before; every note is kept, under an id of its own,
/// and every resolution stays.
#[test]
fn the_page_and_an_agent_writing_at_once_lose_no_note() {
    let repo = repository("writers");
    let (mut server, at) = serve(&repo);
    let add = |text: String| {
        let note = json!({"on": "spots.count", "label": "count", "view": {}, "text": text});
        let (status, kept) = send(&at, "POST", "/api/notes", Some(&note), true);
        assert!(status.contains("200"), "{status}: {kept}");
        serde_json::from_str::<Value>(&kept).unwrap()["id"].as_u64().unwrap()
    };
    let first: Vec<u64> = (0..10).map(|i| add(format!("first {i}"))).collect();
    let calls: Vec<(&str, Value)> =
        first.iter().flat_map(|id| [("notes", json!({})), ("resolve", json!({"id": id, "commit": "3a2b1c9"}))]).collect();
    let replies = std::thread::scope(|s| {
        for t in 0..4 {
            let add = &add;
            s.spawn(move || {
                for i in 0..10 {
                    add(format!("page {t} note {i}"));
                }
            });
        }
        let agent = s.spawn(|| tools(&repo, &calls));
        agent.join().unwrap()
    });
    assert_eq!(replies.len(), calls.len());
    assert!(replies.iter().all(|r| r["result"]["isError"] == false), "{replies:?}");
    let all: Vec<Value> = serde_json::from_str(&send(&at, "GET", "/api/notes", None, false).1).unwrap();
    assert_eq!(all.len(), 10 + 4 * 10);
    let ids: std::collections::BTreeSet<u64> = all.iter().map(|n| n["id"].as_u64().unwrap()).collect();
    assert_eq!(ids.len(), all.len(), "every note has an id of its own");
    for t in 0..4 {
        for i in 0..10 {
            assert!(all.iter().any(|n| n["text"] == format!("page {t} note {i}")), "page {t} note {i} is kept");
        }
    }
    let resolved = all.iter().filter(|n| first.contains(&n["id"].as_u64().unwrap()));
    assert!(resolved.clone().all(|n| n["state"] == "resolved" && n["commit"] == "3a2b1c9"), "no resolution is lost");
    server.kill().ok();
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}

/// What `text` sent on a connection of its own is answered with: the status line. The text is sent
/// whole, whatever the server reads of it, and the connection is then closed for writing.
fn answered(at: &str, text: impl Into<Vec<u8>>) -> String {
    let (conn, text) = (TcpStream::connect(at).unwrap(), text.into());
    conn.set_read_timeout(Some(std::time::Duration::from_secs(20))).unwrap();
    conn.set_write_timeout(Some(std::time::Duration::from_secs(20))).unwrap();
    let mut writer = conn.try_clone().unwrap();
    let sent = std::thread::spawn(move || {
        let _ = writer.write_all(&text);
        let _ = writer.shutdown(std::net::Shutdown::Write);
    });
    let line = status_line(&conn);
    let _ = sent.join();
    line
}

/// The status line a connection is answered with, or what ended it.
fn status_line(conn: &TcpStream) -> String {
    let mut line = String::new();
    match BufReader::new(conn).read_line(&mut line) {
        Ok(_) => line.trim_end().to_string(),
        Err(e) => format!("no answer: {e}"),
    }
}

/// What a request may cost is bounded. A request that does not read as one, is too long or comes too
/// slowly is answered with why, within a bounded time; while as many connections as the server answers
/// at a time hold it, one more is told it is busy, and once they are answered it serves again.
#[test]
fn every_malformed_request_gets_a_bounded_answer() {
    let repo = repository("bounded");
    let (mut server, at) = serve(&repo);
    let head = |more: &str| format!("GET /api/drawn HTTP/1.1\r\nHost: {at}\r\n{more}\r\n");
    assert_eq!(answered(&at, head("")), "HTTP/1.1 200 OK", "a request that reads as one is answered");
    assert_eq!(answered(&at, head("Content-Length: nine\r\n")), "HTTP/1.1 400 Bad Request");
    let large = format!("POST /api/notes HTTP/1.1\r\nHost: {at}\r\nX-Atlas: 1\r\nContent-Length: {}\r\n\r\n", 5 << 20);
    assert_eq!(answered(&at, large), "HTTP/1.1 413 Content Too Large", "a body over the limit is refused, not cut");
    assert_eq!(answered(&at, head(&"X-Pad: 1\r\n".repeat(200))), "HTTP/1.1 431 Request Header Fields Too Large");
    assert_eq!(answered(&at, head(&format!("X-Pad: {}\r\n", "a".repeat(2 << 20)))), "HTTP/1.1 431 Request Header Fields Too Large");
    assert_eq!(answered(&at, format!("GET /{} HTTP/1.1\r\n", "a".repeat(2 << 20))), "HTTP/1.1 414 URI Too Long");
    let cut = format!("POST /api/notes HTTP/1.1\r\nHost: {at}\r\nX-Atlas: 1\r\nContent-Length: 10\r\n\r\nabc");
    assert_eq!(answered(&at, cut), "HTTP/1.1 400 Bad Request", "a body that ends before its length");
    assert_eq!(answered(&at, b"GET /\xff\xfe HTTP/1.1\r\n\r\n".to_vec()), "HTTP/1.1 400 Bad Request", "a head that is not text");

    // connections that send nothing, or stop halfway, hold the server until one more is told it is busy
    let mut held: Vec<TcpStream> = vec![];
    let busy = loop {
        assert!(held.len() < 1000, "the connections answered at a time are bounded");
        let conn = TcpStream::connect(&at).unwrap();
        conn.set_read_timeout(Some(std::time::Duration::from_millis(50))).unwrap();
        let mut start = [0; 1];
        match (&conn).read(&mut start) {
            Ok(n) => {
                conn.set_read_timeout(Some(std::time::Duration::from_secs(20))).unwrap();
                break String::from_utf8_lossy(&start[..n]).to_string() + &status_line(&conn);
            }
            Err(_) => held.push(conn),
        }
    };
    assert!(busy.starts_with("HTTP/1.1 503"), "{busy}");
    write!(&held[0], "POST /api/notes HTTP/1.1\r\nHost: {at}\r\nX-Atlas: 1\r\nContent-Length: 10\r\n\r\nabc").unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    for conn in &held {
        let left = until.saturating_duration_since(std::time::Instant::now()).max(std::time::Duration::from_millis(1));
        conn.set_read_timeout(Some(left)).unwrap();
        assert_eq!(status_line(conn), "HTTP/1.1 408 Request Timeout", "a request that stalls is answered in time");
    }
    drop(held);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let again = loop {
        let said = answered(&at, head(""));
        if said.ends_with("200 OK") || std::time::Instant::now() > until {
            break said;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    assert_eq!(again, "HTTP/1.1 200 OK", "once they are answered, the server serves again");
    server.kill().ok();
    let _ = std::fs::remove_dir_all(repo.parent().unwrap());
}

/// The project a page holds, from its HTML.
fn project_of(html: &str) -> Value {
    let data = &html[html.find("window.DATA = ").expect("the page holds its data") + "window.DATA = ".len()..];
    let data: Value = serde_json::Deserializer::from_str(data).into_iter().next().unwrap().unwrap();
    data["projects"].as_object().unwrap().values().next().unwrap().clone()
}

/// The code a route of `project` starts at, as the disk has it: its file and its span. A folder read alone names its
/// modules from itself, and read in its workspace from the workspace, so an id is no measure across the two.
fn site_of(project: &Value, id: &str) -> (PathBuf, Value) {
    let node = project["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).unwrap_or_else(|| panic!("no node {id}"));
    (std::fs::canonicalize(node["file"].as_str().unwrap()).unwrap(), node["span"].clone())
}

/// A click on a folder or a file in Studio's tree opens what `atlas-code view` opens for it: the start `serve` lists for
/// the place is the route the command line's page opens on, for a folder read alone and for a file read with its project.
#[test]
fn a_click_on_a_place_in_the_tree_opens_what_view_opens_for_it() {
    let pairs = subjects().join("pairs/designs/python");
    let top = std::env::temp_dir().join(format!("atlas-serve-{}-places", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    copied(&pairs.join("typings"), &top.join("typings"));
    for lesson in ["lesson", "inline"] {
        let repo = top.join(lesson);
        copied(&pairs.join(lesson), &repo);
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let (mut server, at) = serve(&repo);
        complete(&at);
        let (_, snapshot) = send(&at, "GET", "/api/snapshot", None, false);
        let served: Value = serde_json::from_str(&snapshot).unwrap_or_else(|e| panic!("{e}: {snapshot}"));
        let served = served["projects"].as_object().unwrap().values().next().unwrap().clone();
        let (_, body) = send(&at, "GET", "/api/files", None, false);
        let listed: Value = serde_json::from_str(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
        for (place, file) in [("exercises", false), ("exercises/designs.py", true), ("exercises/study.py", true)] {
            let start = if file {
                listed["files"].as_array().unwrap().iter().find(|f| f["path"] == place).unwrap()["opens"].clone()
            } else {
                listed["folders"][place].clone()
            };
            let out = top.join(format!("{lesson}-{}.html", place.replace('/', "-")));
            let made = Command::new(env!("CARGO_BIN_EXE_atlas-code"))
                .args(["view", "--no-open", "--out", out.to_str().unwrap(), repo.join(place).to_str().unwrap()])
                .env("XDG_CACHE_HOME", top.join("cache"))
                .output()
                .unwrap();
            assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
            let viewed = project_of(&std::fs::read_to_string(&out).unwrap());
            let clicked = start["route"].as_str().map(|id| site_of(&served, id));
            let opened = viewed["open"].as_str().map(|id| site_of(&viewed, id));
            if (lesson, place) == ("lesson", "exercises") {
                assert!(clicked.is_some(), "the lesson's folder opens on its module");
            }
            assert_eq!(clicked, opened, "{lesson}/{place}: the click opens {start}, the command line {}", viewed["open"]);
        }
        server.kill().ok();
    }
    let _ = std::fs::remove_dir_all(&top);
}

/// Where a place opens: a route, a view and a box pointed at, each left out where there is none, the view too where it says
/// nothing.
fn opening(route: &Value, view: &Value, at: &Value) -> Value {
    let said = |v: &Value| !v.is_null() && *v != json!({});
    [("route", route), ("view", view), ("at", at)].into_iter().filter(|(_, v)| said(v)).map(|(k, v)| (k.to_string(), v.clone())).collect()
}

/// Each folder of `repo` with where a click on it in the tree opens and where `atlas-code view` on it opens, and the
/// program the tree is of.
fn folders_opened(top: &Path, repo: &Path) -> (std::collections::BTreeMap<String, (Value, Value)>, Value) {
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    let (mut server, at) = serve(repo);
    complete(&at);
    let (_, snapshot) = send(&at, "GET", "/api/snapshot", None, false);
    let served: Value = serde_json::from_str(&snapshot).unwrap_or_else(|e| panic!("{e}: {snapshot}"));
    let served = served["projects"].as_object().unwrap().values().next().unwrap().clone();
    let (_, body) = send(&at, "GET", "/api/files", None, false);
    let listed: Value = serde_json::from_str(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
    // the folders the tree draws: each around a file it lists
    let folders: std::collections::BTreeSet<PathBuf> = listed["files"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|f| Path::new(f["path"].as_str().unwrap()).ancestors().skip(1).map(Path::to_path_buf).collect::<Vec<_>>())
        .filter(|f| !f.as_os_str().is_empty())
        .collect();
    let out = top.join("page.html");
    let opened = folders.iter().map(|folder| {
        let place = folder.components().map(|c| c.as_os_str().to_str().unwrap()).collect::<Vec<_>>().join("/");
        let made = Command::new(env!("CARGO_BIN_EXE_atlas-code"))
            .args(["view", "--no-open", "--out", out.to_str().unwrap(), repo.join(folder).to_str().unwrap()])
            .env("XDG_CACHE_HOME", top.join("cache"))
            .output()
            .unwrap();
        assert!(made.status.success(), "{place}: {}", String::from_utf8_lossy(&made.stderr));
        let viewed = project_of(&std::fs::read_to_string(&out).unwrap());
        let clicked = &listed["folders"][&place];
        (place, (opening(&clicked["route"], &clicked["view"], &clicked["at"]), opening(&viewed["open"], &viewed["view"], &viewed["at"])))
    });
    let opened = opened.collect();
    server.kill().ok();
    (opened, served)
}

/// Copy what lies in `from` to `to`.
fn copied(from: &Path, to: &Path) {
    for entry in walk(from) {
        let target = to.join(entry.strip_prefix(from).unwrap());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&entry, &target).unwrap();
    }
}

/// The subjects of the engine's tests.
fn subjects() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../engine/tests")
}

/// A click on any folder of a program opens what `atlas-code view <folder>` opens (`docs/reference/mathematics.md`,
/// "One fine plan, every picture its image", the focus): both read the folder as a place in its program and start it at
/// the outline of its coarsest blocks (`story::start`), a package, a package in a package, a folder of packages, one of
/// scripts and one of types alike; a folder without code, and one that holds all of the program, on the outline of the whole.
#[test]
fn a_click_on_a_folder_opens_what_the_command_line_opens() {
    let top = std::env::temp_dir().join(format!("atlas-serve-{}-folders", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    for (language, side) in [("python", "clean"), ("python", "shortcut"), ("typescript", "clean")] {
        copied(&subjects().join("pairs/folders").join(language), &top.join(language));
        let (opened, _) = folders_opened(&top, &top.join(language).join(side));
        assert!(opened.contains_key("data") && opened.contains_key("src"), "{language}/{side}: {opened:?}");
        for (place, (clicked, viewed)) in &opened {
            assert_eq!(clicked, viewed, "{language}/{side}/{place}: the click and the command line open one view");
        }
        for (place, (clicked, _)) in &opened {
            assert_eq!(clicked["view"]["outline"], true, "{language}/{side}/{place} opens on its outline: {clicked}");
        }
        let of_blocks = |place: &str| opened[place].0["view"]["focus"].is_array();
        assert!(!of_blocks("data"), "{language}/{side}: a folder without code is no place in the program");
        assert_eq!(of_blocks("src"), side == "clean", "{language}/{side}: the shortcut's `src` is the whole program");
        let model = opened.keys().find(|place| place.ends_with("/model")).map(|place| of_blocks(place));
        assert_eq!(model, (side == "clean").then_some(true), "{language}/{side}: a package of types is a place too");
    }
    let _ = std::fs::remove_dir_all(&top);
}

/// In a repository of several parts too: a part is the coarsest block it has (`docs/reference/mathematics.md`, "One fine
/// plan, every picture its image", the focus), so the click opens the command line's view with the part named. The tree is
/// of the whole repository, and the command line reads the one project the folder lies in, by the names it has alone: where
/// two parts hold one name, the whole holds each under where its part lies. A folder that is a part opens on that part
/// alone, one inside a part on its blocks in it, and one that holds every part on the whole program, where the command line,
/// which reads those, opens too. Asked of two Python projects, of a project in each of two languages, and of a project in
/// another, whose part requests its routes.
#[test]
fn a_click_in_a_repository_of_parts_opens_the_command_lines_view_with_the_part_named() {
    let top = std::env::temp_dir().join(format!("atlas-serve-{}-parts", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    let pairs = subjects().join("pairs");
    let repos = [
        (
            "projects",
            vec![("services/shop", pairs.join("folders/python/clean")), ("services/billing", pairs.join("parts/python/clean/billing"))],
        ),
        (
            "languages",
            vec![("services/backend", pairs.join("folders/python/clean")), ("services/frontend", pairs.join("folders/typescript/clean"))],
        ),
        ("joined", vec![(".", subjects().join("fixture-parts"))]),
    ];
    for (name, projects) in repos {
        let repo = top.join(name);
        for (at, from) in &projects {
            copied(from, &repo.join(at));
        }
        // the stubs the Python project reads its library from, beside it and no code of the repository's
        copied(&pairs.join("folders/python/typings"), &repo.join("services/typings"));
        std::fs::write(repo.join(".gitignore"), "typings/\n").unwrap();
        let (opened, whole) = folders_opened(&top, &repo);
        let real = std::fs::canonicalize(&repo).unwrap();
        let parts: Vec<(PathBuf, String)> = whole["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (std::fs::canonicalize(p["dir"].as_str().unwrap()).unwrap(), p["id"].as_str().unwrap().to_string()))
            .collect();
        assert_eq!(parts.len(), 2, "{name}: {parts:?}");
        let (mut alone, mut focused) = (0, 0);
        for (place, (clicked, viewed)) in &opened {
            let folder = real.join(place);
            // the part whose project is the innermost around the folder, none where the folder holds the projects of several
            let around = parts.iter().filter(|(dir, _)| folder.starts_with(dir)).max_by_key(|(dir, _)| dir.as_os_str().len());
            let lies = around.map_or(String::new(), |(dir, _)| dir.strip_prefix(&real).unwrap().to_string_lossy().replace('\\', "/"));
            // the names the part has alone
            let own: Value = serde_json::from_str(&clicked.to_string().replace(&format!("{lies}/"), "")).unwrap();
            let mut want = viewed.clone();
            if let Some((_, part)) = around.filter(|_| want["route"].is_null()) {
                if want["view"]["part"].is_null() {
                    let bare = part.strip_prefix(&format!("{lies}/")).unwrap_or(part);
                    want["view"]["part"] = json!(bare);
                }
                alone += usize::from(own["view"]["focus"].is_null());
                focused += usize::from(own["view"]["focus"].is_array());
            }
            assert_eq!(own, want, "{name}/{place}: the click opens the command line's view, the part named");
        }
        assert!(alone > 1 && (focused > 1 || name == "joined"), "{name}: folders that are a part and folders in one: {opened:?}");
        if name != "joined" {
            let whole = json!({"view": {"outline": true}});
            assert_eq!(opened["services"], (whole.clone(), whole), "{name}: a folder of every part opens on the whole program");
        }
    }
    let _ = std::fs::remove_dir_all(&top);
}

/// The files below `dir`, at any depth.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
        let path = entry.path();
        if path.is_dir() {
            files.extend(walk(&path));
        } else {
            files.push(path);
        }
    }
    files
}
