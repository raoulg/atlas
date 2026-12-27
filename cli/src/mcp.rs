//! `atlas-code mcp`: the engine as an MCP server over stdio, so a coding agent can check a
//! repository against Atlas's principles, ask why a principle matters, and read a route.
//!
//! The protocol is JSON-RPC 2.0, one message per line on stdin and stdout: `initialize`,
//! `ping`, `tools/list` and `tools/call`. A notification gets no answer.

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use anyhow::Result;
use atlas_engine::changes::{self, Changes};
use atlas_engine::look::Look;
use atlas_engine::outline::grouping::Grouping;
use atlas_engine::outline::Outline;
use atlas_engine::principles::Principle;
use atlas_engine::repo::Repo;
use atlas_engine::revelation::Stand;
use atlas_engine::sight::Sight;
use atlas_engine::{principles, remote, story, Graph, Options};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::page::{self, Tree};

/// Protocol versions this server speaks; a client asking for one gets it, else the newest.
const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Atlas reads a repository as the places where data rests (files, \
tables, types in memory, the screen) and the functions between them, and checks it against a \
handful of design principles. `check` finds where code and principle disagree, `explain` says \
why a principle matters and how it looks in Python and Rust, `outline` says what each block of the \
program is for, what it offers and what uses what, `routes` and `route` read what an \
entry point does, step by step, `view` writes the picture opened where you point (a route, \
the functions in it to open) as a page for the human, and `changes` shows what the working tree did to the routes, \
their places and the findings since a commit, or what one commit did against another: check a change against what it was meant to do. Atlas coaches: every finding ends in a question for the author. \
When you help a student, put that question to them and help them reason about the answer; let \
them make the change, then run `check` again to see the finding go. Python's types come from \
ty: a value whose type ty does not know (a function without a return annotation, a library \
without an installed environment) is not followed, and `check` asks for the annotation. Atlas \
sees Python best with the environment synced (`uv sync`) and Ruff's `ANN` rules on. When the \
person you work with runs `atlas-code serve`, their page and you share one view: `shown` says what \
they have open (read it when they say \"this box\" or \"here\"), `look` takes their page to a \
view or points at a box or a line (\"here, this one\"), and `notes` lists what they wrote on boxes \
and lines, each with a link to its place. Handle a note where you work, by a fix or by explaining \
it to them there (Atlas is no chat), then `resolve` it, with the commit if one fixed it; reading \
a note does not resolve it. Put a note worth keeping (a real bug) into an issue with its link, \
and give the issue to `resolve`. To ask whether to make a change, show it rather than describe it: \
`vision` the files the change would write, as sketch code (signatures, types, calls in order; \
bodies may stay empty), and the page draws the working tree and the vision as one picture, \
what you add, remove and change marked; `look` at the part you mean; once it is decided, `prophetize` \
writes it into the tree as prophecy, or `retract` takes it away. To say what the code does not (what a condition of `choices` means, what a step is \
for), `annotate` a box or a line; it shows on the page in your words. Sketch code kept in the tree, marked \
as not built yet, is a prophecy (`@prophecy(supersedes=..)` in Python, `#[doc = \"prophecy: ..\"]` in Rust, \
`@prophecy` in a TypeScript JSDoc): `revelation` lists them with what is left to build, and `check` asks \
about built code that leans on one.";

/// Answer every message on stdin until it closes, reading repositories with `opts`.
pub fn serve(opts: &Options) -> Result<()> {
    let mut stdout = std::io::stdout().lock();
    for line in std::io::stdin().lock().split(b'\n') {
        let line = line?;
        let line = match String::from_utf8(line) {
            Ok(line) => line,
            Err(e) => {
                writeln!(stdout, "{}", error(Value::Null, -32700, &format!("not UTF-8: {e}")))?;
                stdout.flush()?;
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let replies: Vec<Value> = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => batch.iter().filter_map(|m| answer(m, opts)).collect(),
            Ok(msg) => answer(&msg, opts).into_iter().collect(),
            Err(e) => vec![error(Value::Null, -32700, &format!("not JSON: {e}"))],
        };
        for r in replies {
            writeln!(stdout, "{r}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

/// The reply to one request; a notification, or a client's own reply, has none.
fn answer(msg: &Value, opts: &Options) -> Option<Value> {
    let method = msg.get("method").and_then(Value::as_str)?;
    let id = msg.get("id")?.clone();
    let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
    Some(match method {
        "initialize" => ok(id, initialize(&params)),
        "ping" => ok(id, json!({})),
        "tools/list" => ok(id, json!({ "tools": tools() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            // a tool that panics fails its own call; the server answers the next
            let called = crate::http::guarded(|| call(name, &args, opts))
                .unwrap_or_else(|said| Some(Err(format!("Atlas failed inside `{name}`: {said}. The other tools still answer."))));
            match called {
                Some(Ok(text)) => ok(id, json!({ "content": [{ "type": "text", "text": text }], "isError": false })),
                Some(Err(e)) => ok(id, json!({ "content": [{ "type": "text", "text": e }], "isError": true })),
                None => error(id, -32602, &format!("no tool called `{name}`")),
            }
        }
        _ => error(id, -32601, &format!("no method `{method}`")),
    })
}

fn initialize(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
    let version = VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "atlas", "version": crate::version::VERSION.as_str() },
        "instructions": INSTRUCTIONS,
    })
}

fn tools() -> Value {
    let path = json!({ "type": "string", "description": "The repository: its root, a folder in it, or a git URL (a `…/tree/<ref>/<folder>` URL names one folder). A folder is read with the project around it, so its ids are the program's, and the answer is about what the folder holds. Default: the directory the server runs in." });
    let read_only = json!({ "readOnlyHint": true, "openWorldHint": false });
    let local = json!({ "type": "string", "description": "The repository `atlas-code serve` serves: its root or a directory in it. Default: the directory the server runs in." });
    json!([
        {
            "name": "principles",
            "description": "The design principles Atlas checks, each with its id and what it asks of code.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": read_only,
        },
        {
            "name": "check",
            "description": "Check a repository against Atlas's principles. Each finding gives the file and line, what the graph shows, the evidence, and a question for the author. A finding the author has answered with a decision (`# atlas: ignore[changes] reason` in the code, or an entry of `.atlasignore`) is set aside and counted; a decision that sets nothing aside is listed as a question of its own.",
            "inputSchema": { "type": "object", "properties": {
                "path": path,
                "principle": { "type": "string", "description": "Only this principle's findings: an id from `principles`." },
                "json": { "type": "boolean", "description": "The findings as data, as `atlas-code check --json` prints them: each with `about`, the ids it is about by the part each plays (`breaks`, `variant`, `put`, `lost`), to read without the sentences, and one set aside with its `aside`, the decision that answers it." },
                "all": { "type": "boolean", "description": "List the findings set aside too, each with the decision that answers it." },
            } },
            "annotations": read_only,
        },
        {
            "name": "revelation",
            "description": "Every prophecy in the tree: sketch code marked as not built yet. For each, what it supersedes, how many bodies are left to write, whether it is veiled or sealed, and the built code that leans on it. The epic is done when nothing is left.",
            "inputSchema": { "type": "object", "properties": {
                "path": path,
            } },
            "annotations": read_only,
        },
        {
            "name": "seals",
            "description": "The sealed prophecies: sketch code whose shape waits on an open question (`sealed=\"#144\"`), each with its issue and whether GitHub says it is open or closed (asked with `gh`; unknown where that cannot be asked). A seal whose issue is closed can be broken with `unseal`.",
            "inputSchema": { "type": "object", "properties": {
                "path": path,
            } },
            "annotations": read_only,
        },
        {
            "name": "unseal",
            "description": "Break seals: take `sealed=..` out of the marker of each named prophecy, or of every sealed prophecy whose issue is closed, and nothing else. Do it when the question is answered, then sketch the shape. The files are left for the person to commit.",
            "inputSchema": { "type": "object", "properties": {
                "path": local,
                "ids": { "type": "array", "items": { "type": "string" }, "description": "The prophecies whose seals to break, by the ids `seals` lists." },
                "closed": { "type": "boolean", "description": "Break every seal whose issue is closed." },
            } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        },
        {
            "name": "explain",
            "description": "Why a principle matters: what it asks, its PEP or Rust idiom, how Atlas sees it, and an example.",
            "inputSchema": { "type": "object", "properties": {
                "principle": { "type": "string", "description": "An id from `principles`." },
            }, "required": ["principle"] },
            "annotations": read_only,
        },
        {
            "name": "outline",
            "description": "What each block of a program is for, what it offers and what uses what: its packages, or the blocks inside a folder or a block, in the order they use one another. Each says the names the others reach it by with how often, how many of its functions are used from outside (the fewer, the more of it can be read as closed), the entries the world runs, the kinds of places it touches, and what it uses. Blocks that use one another are named with their links, the thinnest first, each with its file and line. Of more than 15 blocks the text says of each only what it is for and how much of it the others use; it ends with the block to open next, for `of`. Read it before the code of a program you do not know, and after a change that moves code between packages. With `groups`, a few names with the code each holds, it is the outline that follows from that grouping: where a level holds more blocks than one can read, or to see what another division gives before any code is moved. What stands together is yours, and the lines, the interfaces, how open each group is and the order are the code's. As `mermaid` it is a flowchart for a page of documentation.",
            "inputSchema": { "type": "object", "properties": {
                "path": path,
                "of": { "type": "string", "description": "The blocks inside this one, by its name, its id or its folder; the rest of the program is one block around them. Default: the blocks the path holds. The name of a group shows what it holds." },
                "groups": { "type": "array", "description": "A grouping: each group a `name` and what it `holds`, e.g. `[{\"name\": \"Runs\", \"holds\": [\"shop.orders\", \"shop.web.page\"]}]`. It holds parts, packages, modules (`x$` is a module's own code), classes and functions, by the ids `json` gives or by a name the outline prints, and groups written inside it; to move a piece is to name it in another group. A group is a block of the outline, in the smallest block of the code that all of it stands in, or further out, in what the block it stands `outside` of stands in (`\"outside\": \"shop\"`, a new package made of modules of `shop`), and what no group names stands as itself. Nothing is written or kept: give it again to ask more of it.", "items": { "type": "object", "properties": {
                    "name": { "type": "string" },
                    "holds": { "type": "array", "items": { "type": ["string", "object"] } },
                    "outside": { "type": "string" },
                }, "required": ["name", "holds"] } },
                "as": { "type": "string", "enum": ["text", "json", "mermaid"], "description": "Default: text. `json` holds every name with who uses it and how often." },
            } },
            "annotations": read_only,
        },
        {
            "name": "routes",
            "description": "The routes into a repository: its CLI commands, scripts, library exports, MCP tools and tests.",
            "inputSchema": { "type": "object", "properties": { "path": path } },
            "annotations": read_only,
        },
        {
            "name": "route",
            "description": "What one route does, step by step in call order: each step's parameters, what it hands on, what it changes (↻), and what it reads, writes or prints. Alternatives share a number, lettered by branch (4.1a | 4.1b; past z: 4.1aa), and the overrides of a lettered step after a dash (2a-a).",
            "inputSchema": { "type": "object", "properties": {
                "path": path,
                "entry": { "type": "string", "description": "An entry's label or id, from `routes`." },
                "depth": { "type": "integer", "minimum": 1, "description": "How many levels of steps to open. Default: 2." },
            }, "required": ["entry"] },
            "annotations": read_only,
        },
        {
            "name": "choices",
            "description": "The choices a route makes, each where it is made, in call order: what decides each branch as the code writes it (`when not raw.exists()`, a `match` pattern, `otherwise`; a call through a table looked up by a value, `TABLE[key]()`, is a choice between the table's entries, each branch worded by the value and its key, `when config.activation is \"gelu\"`), and the steps each branch runs with the places they touch; a choice of one branch runs nothing otherwise. Atlas does not say what a condition means: read the conditions and say it, e.g. \"only on the first run\", or \"never true here\". The page draws each choice as a frame titled with its conditions, a table's as `one of · <value>`.",
            "inputSchema": { "type": "object", "properties": {
                "path": path,
                "entry": { "type": "string", "description": "The route, by an entry's id or label as `routes` lists them." },
            }, "required": ["entry"] },
            "annotations": read_only,
        },
        {
            "name": "view",
            "description": "Draw a repository in a view of your choosing and write it as a page the human can open: the same picture `atlas-code view` draws, opened where you point. A view is of the Flowchart, what a program does, or with `outline` (true) of the Outline, what its blocks are for and which use which: the blocks the `outline` tool tells of, laid out from the ones that use to the ones they use, each with its purpose, the names it offers, how much of it is used from outside and the places it touches. An outline reads `part` and `focus` (the place it is of: the program without them), `beside` (true: the blocks in `focus`, two or more parts, packages, modules, `cls:` classes or functions, by their ids, from any level, stand beside one another as columns, one for each name, what uses at the left of what it uses, with the rest of the program around them; without it they are one place), `tests`, the opened `parts` and `units` (each block opened into its own; a module opens into its classes and functions), and `groups` (the groups it is drawn with, each a `name` and what it `holds`, as `outline` takes them: a block of the picture each, told from the blocks of the code; in `focus` and `open.units` a group goes by its name, or as `group:Runs` where the code has that name too). Draw it to show how a program is put together, a flowchart to show what it does. A flowchart is JSON: `route` (an entry id from `routes`), and `open.functions` (the steps that run these functions are opened, as `route` lists them); also `kind` (the overview, or a focus, of only the code the routes of one kind reach: cli, export, script, notebook, route, mcp, make), `part`, `focus` (package ids; a part's own package is the packages it holds), `tests` (true: the overview keeps the test code, which it leaves out otherwise), `errors` (true: a route draws the errors its steps hand on as boxes, which it counts on each step otherwise), `receivers` (true: a route draws a line from a value to each step that runs on it, which it says by the step's name otherwise, `model.forward`), `compact` (true: a route drawn top to bottom, a value one step makes and later steps take standing on its lines and what every step of a frame shares said once on the frame), and the opened `parts`, `units` (packages), `families` (type ids), `places`, `classes` (class ids, each opened into its constructor and methods), `bases` (`base id@package id`, opened into the classes that keep that base's promise), `flat` (package ids, each grouped by base class instead of by module), `libraries` (library names, each opened, in the overview and in a focus, into the types of it the picture holds; `~` opens the program's own types that cross between packages, `~n:unit:<package id>` those that cross inside that package) and `places` (a kind of the world the overview draws closed, `w:~Disk~in` for the disk read, `w:~Disk~out` for the disk written). A focus draws what its functions take on the left and what they give on the right, each library and each home of the program's own types as one box until `libraries` opens it. Gives the file the page is in.",
            "inputSchema": { "type": "object", "properties": {
                "path": path,
                "view": { "type": "object", "description": "The view, e.g. `{\"route\": \"pkg.cli.build\", \"open\": {\"functions\": [\"pkg.build.Pipeline.run\"]}}`, `{\"outline\": true, \"focus\": [\"pkg\"]}`, `{\"outline\": true, \"focus\": [\"pkg.a\", \"pkg.b.c\"], \"beside\": true}`, or `{\"outline\": true, \"groups\": [{\"name\": \"Runs\", \"holds\": [\"pkg.a\", \"pkg.b.c\"]}]}`." },
                "out": { "type": "string", "description": "Where to write the page. Default: `.atlas/<project>.view.html` at the top of the git repository it is in, where you and the person you work with can open it." },
            }, "required": ["view"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        },
        {
            "name": "changes",
            "description": "What the working tree changes against a git revision, or what one revision changes against another: the routes added and removed, the steps and places each route gains and loses, and the findings raised and resolved. Use it after an edit to see whether the change does what it was meant to, or on a commit range to see what it did.",
            "inputSchema": { "type": "object", "properties": {
                "path": path,
                "rev": { "type": "string", "description": "The revision to compare from. Default: HEAD." },
                "until": { "type": "string", "description": "The revision to compare to. Default: the working tree." },
            } },
            "annotations": read_only,
        },
        {
            "name": "shown",
            "description": "What the person you work with has open in `atlas-code serve`: the view (`outline` where it is the Outline, else the Flowchart; route, opened sets, focus, and the `groups` it is drawn with, to give to `outline` or, changed, to `look`), the boxes and lines it draws, and the box they selected. Read it when they say \"this box\" or \"here\".",
            "inputSchema": { "type": "object", "properties": { "path": local } },
            "annotations": read_only,
        },
        {
            "name": "look",
            "description": "Point the page of `atlas-code serve` at something: \"look here, this box\". Give a view to go to (`{\"outline\": true, \"focus\": [..], \"beside\": true}` sets blocks beside one another, a column for each name; JSON as `view` takes it: `outline`, `route`, `open.functions`, `kind`, `part`, `focus`, `beside`, `groups`, `tests`, `errors`, `receivers`, `compact`, the opened `parts`, `units`, `families`, `places`, `classes`, `bases`, `flat`, `libraries`), a box or a line to point at, or both. A view is the whole of what the page shows, so to bring a grouping, or to change the one that stands there, give `groups` with the rest of the view as `shown` has it; a view without them has none. The open page goes there within a second, selects what it points at and makes it light up.",
            "inputSchema": { "type": "object", "properties": {
                "path": local,
                "view": { "type": "object", "description": "The view, e.g. `{\"route\": \"pkg.cli.build\", \"open\": {\"functions\": [\"pkg.build.Pipeline.run\"]}}`. `{\"outline\": true}` is the Outline of the program. Without it the page keeps its view." },
                "at": { "type": "string", "description": "A box by its id, or a line as `from>to`, as `shown` lists them; a function, a class or a module by its id is found in the box that holds it." },
            } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        },
        {
            "name": "vision",
            "description": "Show the person you work with what you plan, drawn beside what is: give the files your change would write, as sketch code (the signatures with their types and the calls in their order; bodies may be `...`, `todo!()` or `throw` — a sketch has to parse, not to build), and `atlas-code serve` draws the working tree and your vision as one picture, with what you add, remove and change marked, and a switch between the two. Use it to ask \"shall I do this?\" with a picture rather than in words, then `look` to point at the part you mean. It answers with what the vision does to the routes. A new vision replaces the last; `prophetize` writes it into the tree as prophecy once it is decided, `retract` takes it away.",
            "inputSchema": { "type": "object", "properties": {
                "path": local,
                "title": { "type": "string", "description": "What the vision is, in a line: shown beside it on the page." },
                "files": { "type": "object", "description": "Each file the vision writes, by its path from the repository's root, with its whole text; `null` for a file it removes. Files left out stay as they are.", "additionalProperties": { "type": ["string", "null"] } },
                "retract": { "type": "boolean", "description": "Take the vision away: the page draws the working tree alone again." },
            } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        },
        {
            "name": "prophetize",
            "description": "Decide the vision: write its files into the tree, every item the vision adds marked as a prophecy (sketch code kept in the tree, not built yet), and take the vision away. The files are left for the person to commit; no branch is opened. A vision that changes or removes something that exists is refused: the new item takes a new name and `supersedes` the old one. Answers with what was marked and what the person still has to do.",
            "inputSchema": { "type": "object", "properties": {
                "path": local,
                "supersedes": { "type": "object", "description": "For an added item by its id, the existing item it replaces: `{\"pkg.store.RasterStore\": \"pkg.store.RasterSink\"}`.", "additionalProperties": { "type": "string" } },
            } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        },
        {
            "name": "annotate",
            "description": "Say something on a box or a line of `atlas-code serve`'s page, in your own words: what a condition of `choices` means (\"only on the first run\"), what a step is for, why a place stands where it does. It shows as a mark on what it is on, with your words on hover, apart from what Atlas traces. Name what it is on as `shown` lists the boxes and lines (a choice's frame is a box). A new annotation on the same box replaces the last; an empty `text` takes it away.",
            "inputSchema": { "type": "object", "properties": {
                "path": local,
                "on": { "type": "string", "description": "A box by its id, or a line as `from>to`, as `shown` lists them." },
                "text": { "type": "string", "description": "What you say of it. Empty takes the annotation away." },
            }, "required": ["on"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        },
        {
            "name": "notes",
            "description": "The notes the person you work with wrote on boxes and lines of `atlas-code serve`'s page that no agent has resolved: what each is on, the view and commit it was written at, its text (a line for each time it was opened), and a link to its place. Reading marks them seen, not resolved. Handle each where you work, by a fix or by explaining, then `resolve` it; a note worth keeping (a real bug) goes into an issue with its link first. Also lists the notes resolved while this page is served.",
            "inputSchema": { "type": "object", "properties": { "path": local } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        },
        {
            "name": "resolve",
            "description": "Resolve a note from `notes`, once you have handled it: fixed it, or explained it to the person you work with where you work (Atlas is no chat). The page marks it resolved while it is served; they can reopen it with a new line. Give the commit that fixed it, if one did, and the issue you kept it in, if you made one.",
            "inputSchema": { "type": "object", "properties": {
                "path": local,
                "id": { "type": "integer", "description": "The note's number, from `notes`." },
                "commit": { "type": "string", "description": "The commit that fixed it, if one did." },
                "issue": { "type": "string", "description": "The link of the issue that keeps it, if you made one." },
            }, "required": ["id"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false },
        },
    ])
}

/// A tool's text, or what went wrong; `None` for a tool that does not exist.
fn call(name: &str, args: &Value, opts: &Options) -> Option<Result<String, String>> {
    let text = |k: &str| args.get(k).and_then(Value::as_str);
    Some(match name {
        "principles" => Ok(Principle::ALL.iter().map(|p| format!("{} · {}", p.id(), p.asks())).collect::<Vec<_>>().join("\n")),
        "explain" => {
            let id = text("principle").unwrap_or("");
            Principle::parse(id).and_then(principles::explain).map(str::to_string).ok_or_else(|| unknown_principle(id))
        }
        "check" => Asked::of(text("path"), opts).and_then(|folder| {
            let gs = folder.parts(opts)?;
            let asked: Vec<Principle> = match text("principle") {
                None => Principle::ALL.to_vec(),
                Some(id) => vec![Principle::parse(id).ok_or_else(|| unknown_principle(id))?],
            };
            let found: Vec<Vec<principles::Finding>> = atlas_engine::aside::check_all(&gs);
            // whether a decision sets anything aside is asked of every finding, whichever are shown
            let mut stale = atlas_engine::aside::stale(&gs.iter().zip(&found).map(|(g, f)| (g, f.as_slice())).collect::<Vec<_>>());
            stale.retain(|s| gs.iter().any(|g| folder.holds_line(g, &s.at)));
            let parts: Vec<(String, Vec<principles::Finding>)> = gs
                .iter()
                .zip(found)
                .filter_map(|(g, found)| {
                    let held = folder.held(g)?;
                    let here = found.into_iter().filter(|f| asked.contains(&f.principle) && held.has(&f.node));
                    Some((g.root.clone(), here.collect()))
                })
                .collect();
            if args.get("json").and_then(Value::as_bool) == Some(true) {
                let reports: Vec<Value> = parts.iter().map(|(root, findings)| json!({ "root": root, "findings": findings })).collect();
                return Ok(serde_json::to_string_pretty(&json!({ "parts": reports, "stale": stale })).unwrap_or_default());
            }
            let look = Look::plain();
            let mut reports: Vec<String> = parts.iter().map(|(root, findings)| principles::report(root, findings, &look)).collect();
            if args.get("all").and_then(Value::as_bool) == Some(true) {
                reports.extend(parts.iter().map(|(root, findings)| principles::set_aside(root, findings, &look)).filter(|r| !r.is_empty()));
            }
            let counted: Vec<(&str, &[principles::Finding])> = parts.iter().map(|(r, f)| (r.as_str(), f.as_slice())).collect();
            Ok(reports.join("\n") + &principles::summary(&counted, &asked, &look) + &atlas_engine::aside::report(&stale, &look))
        }),
        "revelation" => Asked::of(text("path"), opts).and_then(|folder| {
            let repo = here(text("path"));
            folder.told(opts, |g, stands| {
                let sealed = atlas_engine::revelation::seals(stands, &|i| crate::shared::issue_state(&repo, i));
                atlas_engine::revelation::report(&g.root, stands, &sealed)
            })
        }),
        "seals" => Asked::of(text("path"), opts).and_then(|folder| {
            let repo = here(text("path"));
            folder.told(opts, |g, stands| {
                let sealed = atlas_engine::revelation::seals(stands, &|i| crate::shared::issue_state(&repo, i));
                atlas_engine::revelation::seals_report(&g.root, &sealed)
            })
        }),
        "unseal" => {
            let repo = here(text("path"));
            let named: Vec<String> = args
                .get("ids")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let closed = args.get("closed").and_then(Value::as_bool) == Some(true);
            if named.is_empty() && !closed {
                return Some(Err(
                    "`unseal` takes the `ids` of the prophecies to break, or `closed` for every seal whose issue is closed.".into()
                ));
            }
            let parts = match Asked::of(text("path"), opts).and_then(|folder| folder.prophecies(opts)) {
                Ok(parts) => parts,
                Err(e) => return Some(Err(e)),
            };
            let mut broken = vec![];
            for (g, stands) in &parts {
                let mut ids: Vec<String> = named.iter().filter(|n| g.node(n).is_some()).cloned().collect();
                if closed {
                    let sealed = atlas_engine::revelation::seals(stands, &|i| crate::shared::issue_state(&repo, i));
                    ids.extend(sealed.iter().filter(|s| s.can_be_broken()).map(|s| s.id.clone()));
                }
                if ids.is_empty() {
                    continue;
                }
                let files = match atlas_engine::decide::unseal(g, &ids) {
                    Ok(f) => f,
                    Err(e) => return Some(Err(format!("{e}"))),
                };
                if let Err(e) = crate::shared::write_files(Path::new(&g.project_root), &files) {
                    return Some(Err(format!("Could not write the files: {e}")));
                }
                broken.extend(ids);
            }
            if broken.is_empty() {
                Ok("No seal to break.".into())
            } else {
                Ok(format!("Seals broken: {}. The files are left for you to commit; sketch the shape now.", broken.join(", ")))
            }
        }
        "outline" => Asked::of(text("path"), opts).and_then(|folder| {
            let g = folder.graph(opts)?;
            let groups = args.get("groups").filter(|groups| !groups.is_null()).map(Grouping::of).transpose()?;
            let o = Outline::of(&g, &crate::outline::asked(&g, &folder.at, text("of"), groups.as_ref())?);
            match text("as").unwrap_or("text") {
                "text" => Ok(o.text(&Look::plain())),
                "json" => serde_json::to_string_pretty(&o).map_err(|e| e.to_string()),
                "mermaid" => Ok(o.mermaid()),
                other => Err(format!("An outline is given as text, json or mermaid, not as `{other}`.")),
            }
        }),
        "routes" => Asked::of(text("path"), opts).and_then(|folder| {
            let g = folder.graph(opts)?;
            let held = folder.held(&g);
            let here = |id: &str| held.as_ref().is_some_and(|h| h.has(id));
            let rows: Vec<String> = story::entries(&g)
                .into_iter()
                .filter(|(_, _, id)| here(id))
                .map(|(k, label, id)| format!("{:<8} {label}  ({id})", story::kind_label(k)))
                .collect();
            Ok(if rows.is_empty() {
                "No entry points found: no CLI command, script, export, MCP tool or test.".into()
            } else {
                rows.join("\n")
            })
        }),
        "changes" => Asked::of(text("path"), opts).and_then(|folder| {
            let rev = text("rev").unwrap_or("HEAD");
            folder
                .changes(rev, text("until"), opts)
                .map(|c| atlas_engine::changes::report(&c))
                .map_err(|e| format!("Could not compare {} with {rev}: {e}", folder.at.display()))
        }),
        "view" => sight(args).and_then(|sight| view(text("path"), sight, text("out"), opts)),
        "shown" => Ok(shown(&here(text("path")))),
        "look" => sight(args).and_then(|view| {
            let at = text("at").filter(|a| !a.is_empty()).map(str::to_string);
            if view.is_none() && at.is_none() {
                return Err("`look` takes a `view` (`{\"route\": …, \"open\": {…}}`), a box or line to point `at`, or both.".into());
            }
            // groups are asked of the code before the page is, so that what is no grouping is refused here and the page keeps its picture: of
            // the folder that is served, wherever in its repository the agent runs, and where none was of the one the tools read
            if view.as_ref().is_some_and(|view| !view.groups.is_empty()) {
                let graph = match crate::shared::served(&here(text("path"))) {
                    Some(folder) => atlas_engine::parts::analyze_repo(&[folder], opts).map_err(|e| format!("{e:#}"))?,
                    None => Asked::of(text("path"), opts)?.graph(opts)?,
                };
                page::takes(&graph, view.as_ref())?;
            }
            crate::shared::look(&here(text("path")), &crate::shared::Look { view, at })
                .map(|_| "The page of `atlas-code serve` goes there when it next asks, within a second while it is open.".to_string())
                .map_err(|e| format!("Could not keep where to look: {e}"))
        }),
        "vision" => {
            let repo = here(text("path"));
            if args.get("retract").and_then(Value::as_bool) == Some(true) {
                return Some(
                    crate::shared::retract(&repo)
                        .map(|was| {
                            if was { "The vision is retracted; the page draws the working tree alone." } else { "There was no vision." }
                                .to_string()
                        })
                        .map_err(|e| format!("Could not retract the vision: {e}")),
                );
            }
            let files: std::collections::BTreeMap<PathBuf, Option<String>> = match args.get("files").and_then(Value::as_object) {
                Some(fs) if !fs.is_empty() => fs.iter().map(|(k, v)| (PathBuf::from(k), v.as_str().map(str::to_string))).collect(),
                _ => return Some(Err("`vision` takes the `files` the vision writes (a path from the repository's root to its text, or null to remove it), or `retract`.".into())),
            };
            let vision = crate::shared::Vision { title: text("title").unwrap_or("a vision").to_string(), files };
            let before = atlas_engine::parts::analyze_parts(&[repo.clone()], opts);
            let after = atlas_engine::changes::envisioned(&repo, &vision.files, opts).map(|v| v.parts);
            match (before, after) {
                (Ok(before), Ok(after)) => crate::shared::envision(&repo, &vision).map_err(|e| format!("Could not keep the vision: {e}")).map(|_| {
                    let c = atlas_engine::changes::between("working tree", Some("vision"), &before, &after);
                    format!(
                        "Envisioned: {}. The page of `atlas-code serve` draws it beside the working tree within a second; `look` points at what you mean.\n\n{}",
                        vision.title,
                        atlas_engine::changes::report(&c)
                    )
                }),
                (Err(e), _) | (_, Err(e)) => Err(format!("Could not read the vision: {e}")),
            }
        }
        "prophetize" => {
            let repo = here(text("path"));
            let Some(vision) = crate::shared::vision(&repo) else {
                return Some(Err("There is no vision to decide: show one with `vision` first.".into()));
            };
            let supersedes: std::collections::BTreeMap<String, String> = args
                .get("supersedes")
                .and_then(Value::as_object)
                .map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
                .unwrap_or_default();
            let prophetized = match atlas_engine::decide::prophetize(&repo, &vision.files, &supersedes, opts) {
                Ok(p) => p,
                Err(e) => return Some(Err(format!("{e}"))),
            };
            if let Err(e) = crate::shared::write_files(&repo, &prophetized.files) {
                return Some(Err(format!("Could not write the files: {e}")));
            }
            let _ = crate::shared::retract(&repo);
            let files: Vec<String> = prophetized.files.keys().map(|f| f.display().to_string()).collect();
            let mut said = format!(
                "Decided: {}. Written: {}. Marked as prophecies: {}. The files are left for you to commit; the vision is retracted.",
                vision.title,
                files.join(", "),
                if prophetized.marked.is_empty() { "nothing".to_string() } else { prophetized.marked.join(", ") }
            );
            for note in &prophetized.notes {
                said += &format!("\nNote: {note}");
            }
            Ok(said)
        }
        "annotate" => match text("on").filter(|o| !o.is_empty()) {
            Some(on) => crate::shared::annotate(&here(text("path")), on, text("text"))
                .map(|all| {
                    format!(
                        "The page of `atlas-code serve` shows {} annotation{} within a few seconds.",
                        all.len(),
                        if all.len() == 1 { "" } else { "s" }
                    )
                })
                .map_err(|e| format!("Could not keep the annotation: {e}")),
            None => {
                Err("`annotate` takes what it is `on` (a box's id or a line as `from>to`, as `shown` lists them) and the `text`.".into())
            }
        },
        "notes" => {
            let repo = here(text("path"));
            crate::shared::read_notes(&repo).map(|ns| notes(&repo, &ns)).map_err(|e| format!("Could not read the notes: {e:#}"))
        }
        "resolve" => match args.get("id").and_then(Value::as_u64).and_then(|id| u32::try_from(id).ok()) {
            Some(id) => {
                let given = |k: &str| text(k).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
                crate::shared::resolve(&here(text("path")), id, given("commit"), given("issue"))
                    .map_err(|e| format!("Could not resolve note {id}: {e}"))
                    .and_then(|n| {
                        n.map(|n| format!("Note {} on {} is resolved; the page marks it so while it is served. Tell the person you work with what you did.", n.id, n.label))
                            .ok_or_else(|| format!("No note {id}; `notes` lists them."))
                    })
            }
            None => Err("`resolve` takes a note's `id`, a number from `notes`, and the `commit` and `issue`, if any.".into()),
        },
        #[cfg(test)]
        "panic" => panic!("a tool made to panic"),
        "choices" => Asked::of(text("path"), opts).and_then(|folder| folder.graph(opts)).and_then(|g| {
            let entry = text("entry").unwrap_or("");
            story::choices(&g, entry).ok_or_else(|| format!("No route `{entry}` in {}; `routes` lists them.", g.root))
        }),
        "route" => Asked::of(text("path"), opts).and_then(|folder| folder.graph(opts)).and_then(|g| {
            let entry = text("entry").unwrap_or("");
            let depth = args.get("depth").and_then(Value::as_u64).unwrap_or(2) as usize;
            story::route(&g, entry, depth).ok_or_else(|| format!("No route `{entry}` in {}; `routes` lists them.", g.root))
        }),
        _ => return None,
    })
}

/// The sight a tool is handed as its `view`, if any.
fn sight(args: &Value) -> Result<Option<Sight>, String> {
    args.get("view").filter(|v| !v.is_null()).map(Sight::deserialize).transpose().map_err(|e| {
        format!("`view` is not a view the page knows ({e}): it holds `outline`, `route`, `kind`, `part`, `focus`, `beside`, `groups`, `tests`, `errors`, `receivers`, `compact` and `open`.")
    })
}

/// The page of the repository at `path` in `sight`, written to `out`, else to `.atlas/<project>.view.html`
/// at the top of the git repository it is in. A sight of a route the program does not have is refused: there is no
/// picture of it.
fn view(path: Option<&str>, sight: Option<Sight>, out: Option<&str>, opts: &Options) -> Result<String, String> {
    let folder = Asked::of(path, opts)?;
    let read = folder.read(|project| page::reading(project, opts, None, None))?;
    let findings = read.findings();
    let (graph, compared) = read.drawn();
    if let Some(route) = sight.as_ref().and_then(|s| s.route.as_deref()).filter(|r| graph.node(r).is_none()) {
        return Err(format!("No route `{route}` in {}; `routes` lists them.", graph.root));
    }
    page::takes(&graph, sight.as_ref())?;
    let flow = atlas_engine::flow::of(&graph);
    let opens = page::Opens::at(&graph, compared.as_ref(), std::slice::from_ref(&folder.at), sight, None);
    let html = page::Html::of(&graph, &flow, &findings, compared.as_ref(), &opens).map_err(|e| format!("Could not draw the page: {e}"))?;
    let home = folder.clone.is_none().then_some(folder.at.as_path());
    let out = out.map(PathBuf::from).unwrap_or_else(|| crate::home::made(home, &format!("{}.view.html", graph.root)));
    html.write(&out).map_err(|e| format!("Could not write the page: {e:#}"))?;
    Ok(format!(
        "Wrote {}. Open it in a browser, or hand the file to the person you work with; once open, its address holds the view, to share as a link.",
        out.display()
    ))
}

/// The repository `atlas-code serve` serves, as a tool names it: a directory, else where the server runs.
fn here(path: Option<&str>) -> PathBuf {
    PathBuf::from(path.unwrap_or("."))
}

/// What the page says it shows, as text: the view, the selected box, the boxes and the lines.
fn shown(repo: &Path) -> String {
    let Some(s) = crate::shared::shown(repo) else {
        return "No page has said what it shows: run `atlas-code serve` in the repository and open it.".into();
    };
    let list = |k: &str, f: &dyn Fn(&Value) -> String| {
        s.get(k).and_then(Value::as_array).map(|xs| xs.iter().map(|x| f(x)).collect::<Vec<_>>()).unwrap_or_default()
    };
    let str_of = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let boxes = list("boxes", &|b| format!("  {} ({})", str_of(b, "label"), str_of(b, "id")));
    let lines = list("lines", &|l| {
        format!(
            "  {} → {}{} [{}]",
            str_of(l, "from"),
            str_of(l, "to"),
            Some(str_of(l, "kind")).filter(|k| !k.is_empty()).map_or(String::new(), |k| format!(" ({k})")),
            str_of(l, "on")
        )
    });
    let mut out = format!("View: {}\n", s.get("view").map_or("{}".into(), Value::to_string));
    if let Some(sel) = s.get("selected").and_then(Value::as_str).filter(|x| !x.is_empty()) {
        out += &format!("Selected: {sel}\n");
    }
    out += &format!("{} boxes:\n{}\n", boxes.len(), boxes.join("\n"));
    out += &format!("{} lines:\n{}", lines.len(), lines.join("\n"));
    out
}

/// The notes an agent has not resolved, each with the link to its place, then those resolved while
/// the page is served, as text.
fn notes(repo: &Path, all: &[crate::shared::Note]) -> String {
    use crate::shared::State;
    let url = crate::shared::serving(repo);
    let place = |n: &crate::shared::Note| url.as_deref().map_or(String::new(), |u| format!("\n  Its place: {}", crate::shared::link(u, n)));
    let open: Vec<&crate::shared::Note> = all.iter().filter(|n| n.state != State::Resolved).collect();
    let mut out = if open.is_empty() {
        "No open notes.".to_string()
    } else {
        open.iter()
            .map(|n| {
                let lines: Vec<String> = n.text.lines().map(|l| format!("  {l}")).collect();
                format!(
                    "Note {} on {} ({}), written at {} in the view {}:\n{}{}",
                    n.id,
                    n.label,
                    n.on,
                    crate::shared::short(&n.rev),
                    n.view,
                    lines.join("\n"),
                    place(n)
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    let resolved: Vec<String> = all
        .iter()
        .filter(|n| n.state == State::Resolved)
        .map(|n| format!("  {} on {}: {}", n.id, n.label, n.text.lines().last().unwrap_or("")))
        .collect();
    if !resolved.is_empty() {
        out += &format!("\n\nResolved while the page is served:\n{}", resolved.join("\n"));
    }
    out
}

/// The repository a tool is handed: a path, or a URL cloned for as long as the tool runs.
fn located(path: Option<&str>) -> Result<(PathBuf, Option<remote::Clone>), String> {
    match path {
        Some(p) if remote::is_url(p) => remote::clone(p).map(|c| (c.dir.clone(), Some(c))).map_err(|e| format!("Could not fetch {p}: {e}")),
        p => Ok((PathBuf::from(p.unwrap_or(".")), None)),
    }
}

/// The folder a tool is asked about, and the project read for it (`page::project_around`): each tool reads the program
/// `view` draws, so an id one of them gives is an id of all, and answers about what the folder holds of it.
struct Asked {
    at: PathBuf,
    project: PathBuf,
    /// Whether the folder holds the project, and so all of the program, what lies in no file among it.
    whole: bool,
    clone: Option<remote::Clone>,
}

/// What a folder holds of a graph: all of it, or the nodes in its files and the places they touch, by id.
enum Held {
    All,
    These(HashSet<String>),
}

impl Held {
    fn has(&self, id: &str) -> bool {
        match self {
            Held::All => true,
            Held::These(ids) => ids.contains(id),
        }
    }
}

impl Asked {
    /// The folder at `path`, refused by its name where it is not there or the project's reading leaves it out.
    fn of(path: Option<&str>, opts: &Options) -> Result<Asked, String> {
        let (at, clone) = located(path)?;
        if Repo::resolved(&at).is_none() {
            return Err(format!("{} does not exist.", at.display()));
        }
        let project = page::project_around(&at, opts).map_err(|e| format!("{e:#}"))?;
        let whole = Repo::real(&project).starts_with(Repo::real(&at));
        Ok(Asked { at, project, whole, clone })
    }

    fn read<T>(&self, read: impl FnOnce(&[PathBuf]) -> Result<T>) -> Result<T, String> {
        read(std::slice::from_ref(&self.project)).map_err(|e| format!("Could not read {}: {e}", self.at.display()))
    }

    /// The program as one graph.
    fn graph(&self, opts: &Options) -> Result<Graph, String> {
        self.read(|project| atlas_engine::parts::analyze_repo(project, opts))
    }

    /// Each part's own graph, checked in its own language.
    fn parts(&self, opts: &Options) -> Result<Vec<Graph>, String> {
        self.read(|project| atlas_engine::parts::analyze_parts(project, opts))
    }

    /// What the folder holds of `g`; none where it holds nothing of it.
    fn held(&self, g: &Graph) -> Option<Held> {
        if self.whole {
            return Some(Held::All);
        }
        let ids = self.ids(g, &Tree::default());
        (!ids.is_empty()).then_some(Held::These(ids))
    }

    /// The nodes of `g` whose file lies in the folder, and the places they touch, by id; `tree` says where a file lies.
    fn ids(&self, g: &Graph, tree: &Tree) -> HashSet<String> {
        let folder = Repo::real(&self.at);
        let mut inside: HashMap<&str, bool> = HashMap::new();
        let mut ids = HashSet::new();
        for n in g.nodes.iter().filter(|n| !n.library && !n.file.is_empty()) {
            if *inside.entry(n.file.as_str()).or_insert_with(|| tree.place(&n.file).starts_with(&folder)) {
                ids.insert(n.id.clone());
                ids.extend(n.touches.iter().chain(&n.instead).map(|t| t.drawn().place.id));
            }
        }
        ids
    }

    /// Whether the folder holds a line of `g`, written `file:line` from its project root.
    fn holds_line(&self, g: &Graph, at: &str) -> bool {
        let file = at.rsplit_once(':').map_or(at, |(file, _)| file);
        self.whole || Repo::real(&Path::new(&g.project_root).join(file)).starts_with(Repo::real(&self.at))
    }

    /// The parts with code in the folder, each with the prophecies that stand in it, as they stand in the whole program.
    fn prophecies(&self, opts: &Options) -> Result<Vec<(Graph, Vec<Stand>)>, String> {
        let told = self.parts(opts)?.into_iter().filter_map(|g| {
            let held = self.held(&g)?;
            let stands = atlas_engine::revelation::revelation(&g).into_iter().filter(|s| held.has(&s.id)).collect();
            Some((g, stands))
        });
        Ok(told.collect())
    }

    /// What `report` says of the prophecies that stand in the folder, part by part; where it holds no code, that there are none.
    fn told(&self, opts: &Options, report: impl Fn(&Graph, &[Stand]) -> String) -> Result<String, String> {
        let parts = self.prophecies(opts)?;
        if parts.is_empty() {
            return Ok(format!("{} holds no code, so no prophecy stands in it.", self.at.display()));
        }
        Ok(parts.iter().map(|(g, stands)| report(g, stands)).collect::<Vec<_>>().join("\n"))
    }

    /// What changed in the folder from revision `a` to revision `b`, or to the working tree when there is none.
    fn changes(&self, a: &str, b: Option<&str>, opts: &Options) -> Result<Changes> {
        let (before, after) = (changes::laid_at(&self.project, Some(a), opts)?, changes::laid_at(&self.project, b, opts)?);
        let changed = changes::between(a, b, &before.parts, &after.parts);
        if self.whole {
            return Ok(changed);
        }
        let tree = Tree::of(&self.project, &[&before, &after]);
        let held: HashSet<String> = before.parts.iter().chain(&after.parts).flat_map(|g| self.ids(g, &tree)).collect();
        Ok(changed.within(&|id| held.contains(id)))
    }
}

fn unknown_principle(id: &str) -> String {
    let ids: Vec<&str> = Principle::ALL.iter().map(|p| p.id()).collect();
    format!("No principle `{id}`; the principles are {}.", ids.join(", "))
}

fn ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn called(id: u64, name: &str, args: Value) -> Value {
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}});
        answer(&msg, &Options::default()).expect("a call is answered")
    }

    /// A tool that panics fails its own call, with what the panic said, as any failed call does
    /// (`isError`); the server answers the next message as before.
    #[test]
    fn a_tool_that_panics_fails_its_call_and_the_server_goes_on() {
        let reply = called(1, "panic", json!({}));
        assert_eq!(reply["id"], 1);
        assert_eq!(reply["result"]["isError"], true, "{reply}");
        assert!(reply["result"]["content"][0]["text"].as_str().unwrap().contains("a tool made to panic"), "{reply}");
        let next = called(2, "principles", json!({}));
        assert_eq!((&next["id"], &next["result"]["isError"]), (&json!(2), &json!(false)), "{next}");
        let ping = answer(&json!({"jsonrpc": "2.0", "id": 3, "method": "ping"}), &Options::default()).unwrap();
        assert_eq!(ping["result"], json!({}));
    }

    /// A note's number is a `u32`: one beyond it names no note, and is refused rather than read as
    /// another (2³² + 1 as note 1).
    #[test]
    fn a_note_number_beyond_u32_is_refused() {
        let repo = std::env::temp_dir().join(format!("atlas-mcp-{}-beyond", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let note: crate::shared::Note = serde_json::from_value(json!({"on": "spots.count", "label": "count", "text": "why?"})).unwrap();
        let id = crate::shared::add(&repo, note).unwrap().id;
        let reply = called(1, "resolve", json!({"id": (1u64 << 32) + u64::from(id), "path": repo}));
        assert_eq!(reply["result"]["isError"], true, "{reply}");
        let notes = crate::shared::notes(&repo).unwrap();
        assert_eq!(notes[0].state, crate::shared::State::Open, "note {id} is left as it was");
        let _ = std::fs::remove_dir_all(&repo);
    }
}
