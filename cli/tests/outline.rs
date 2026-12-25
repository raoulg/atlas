//! `atlas-code outline` and the MCP tool `outline`: one answer, whoever asks and however the place is named.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::{json, Value};

const PAIR: &str = "engine/tests/pairs/outline/python/shortcut";

/// Atlas run in the workspace root with a cache of the tests' own, `input` on its standard input.
fn atlas(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_atlas-code"))
        .args(args)
        .current_dir(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/..")))
        .env("ATLAS_NO_UPDATE_CHECK", "1")
        .env("XDG_CACHE_HOME", std::env::temp_dir().join(format!("atlas-outline-cache-{}", std::process::id())))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("atlas runs");
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

/// What the command prints; what it says on its way out where it refuses.
fn command(args: &[&str]) -> Result<String, String> {
    command_of(args, "")
}

/// `command`, with `input` on its standard input.
fn command_of(args: &[&str], input: &str) -> Result<String, String> {
    let out = atlas(&[&["outline"], args].concat(), input);
    match out.status.code() {
        Some(0) => Ok(String::from_utf8(out.stdout).unwrap()),
        Some(2) => Err(String::from_utf8(out.stderr).unwrap()),
        status => panic!("{args:?} ends with {status:?}"),
    }
}

/// What the tool answers.
fn tool(args: Value) -> Result<String, String> {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "outline", "arguments": args } });
    let out = atlas(&["mcp"], &format!("{msg}\n"));
    let reply: Value = serde_json::from_slice(&out.stdout).expect("one reply");
    let said = reply["result"]["content"][0]["text"].as_str().expect("text").to_string();
    if reply["result"]["isError"] == json!(true) {
        Err(said)
    } else {
        Ok(said)
    }
}

/// A person and an agent get one answer, in each of the forms it is given in.
#[test]
fn the_command_and_the_tool_say_one_thing() {
    for (flag, form) in [(None, "text"), (Some("--json"), "json"), (Some("--mermaid"), "mermaid")] {
        let args: Vec<&str> = [PAIR].into_iter().chain(flag).collect();
        let (person, agent) = (command(&args).unwrap(), tool(json!({ "path": PAIR, "as": form })).unwrap());
        assert_eq!(person.trim_end(), agent.trim_end(), "as {form}");
    }
}

/// The inside of a block is one answer, asked by its folder, by its name, by its id, by its folder below the place asked of or
/// by a file where the block is a module: a folder is read with the program it lies in.
#[test]
fn a_place_is_one_place_however_it_is_named() {
    let folder = format!("{PAIR}/src/post/parcels");
    let said = command(&[&folder]).unwrap();
    assert!(said.contains("reader") && said.contains("the rest"), "{said}");
    for of in ["parcels", "post.parcels", "src/post/parcels", &folder] {
        assert_eq!(command(&[PAIR, "--of", of]).unwrap(), said, "--of {of}");
    }
    assert_eq!(tool(json!({ "path": folder })).unwrap().trim_end(), said.trim_end());
    let file = format!("{PAIR}/src/post/parcels/reader.py");
    assert_eq!(command(&[&file]).unwrap(), command(&[PAIR, "--of", "post.parcels.reader"]).unwrap());
}

/// A block the program does not have is refused by its name, with the names there are: status 2 to a person, an error to an agent.
#[test]
fn an_unknown_block_is_refused() {
    for said in [command(&[PAIR, "--of", "ledger"]), tool(json!({ "path": PAIR, "of": "ledger" }))] {
        let said = said.expect_err("no block of that name");
        assert!(["ledger", "desk", "parcels", "tariff"].iter().all(|b| said.contains(b)), "{said}");
    }
}

/// A grouping of the post office's packages, `{"groups": ..}`.
fn grouping() -> Value {
    json!({ "groups": [
        { "name": "Intake", "holds": ["post.desk", "post.parcels.reader"] },
        { "name": "Pricing", "holds": ["post.tariff", "post.parcels.parcel"] },
    ] })
}

/// A file of its own that holds `text`, for as long as it is asked about.
struct Given(PathBuf);

impl Given {
    fn of(name: &str, text: &str) -> Given {
        let file = std::env::temp_dir().join(format!("atlas-{name}-{}.json", std::process::id()));
        std::fs::write(&file, text).expect("writes the grouping");
        Given(file)
    }

    fn path(&self) -> &str {
        self.0.to_str().expect("a path of text")
    }
}

impl Drop for Given {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A grouping is one, given in a file, on standard input or by an agent as data, in each form of the answer, and of whatever place is
/// asked: the program, a group by its name, a folder. It is kept nowhere: the next outline is the code's.
#[test]
fn a_grouping_is_one_however_it_is_given() {
    let before = command(&[PAIR]).unwrap();
    let (grouping, folder) = (grouping(), format!("{PAIR}/src/post"));
    let file = Given::of("grouping", &grouping.to_string());
    for of in [None, Some("Pricing"), Some("post.desk"), Some("src/post/tariff")] {
        for (flag, form) in [(None, "text"), (Some("--json"), "json"), (Some("--mermaid"), "mermaid")] {
            let place: Vec<&str> = of.iter().flat_map(|of| ["--of", *of]).chain(flag).collect();
            let from_file = command(&[&[PAIR, "--groups", file.path()], place.as_slice()].concat());
            let from_input = command_of(&[&[PAIR, "--groups", "-"], place.as_slice()].concat(), &grouping.to_string());
            let mut asked = json!({ "path": PAIR, "as": form, "groups": grouping["groups"] });
            if let Some(of) = of {
                asked["of"] = json!(of);
            }
            assert_eq!(from_file, from_input, "--of {of:?} as {form}");
            assert_eq!(
                from_file.map(|said| said.trim_end().to_string()),
                tool(asked).map(|said| said.trim_end().to_string()),
                "{of:?} as {form}"
            );
        }
    }
    let said = command(&[PAIR, "--groups", file.path()]).unwrap();
    assert!(said.contains("a group: ") && said != before, "{said}");
    assert_eq!(command(&[&folder, "--groups", file.path()]).unwrap(), said, "a folder is the place it is without a grouping");
    assert_eq!(command(&[PAIR]).unwrap(), before);
}

/// What is no grouping is refused to a person with the file it is in, and to an agent as an error, both with what is wrong.
#[test]
fn a_grouping_that_is_none_is_refused() {
    let twice = json!({ "groups": [{ "name": "Intake", "holds": ["desk"] }, { "name": "Pricing", "holds": ["post.desk"] }] });
    let colour = json!({ "groups": [{ "name": "Intake", "holds": ["desk"], "colour": "red" }] });
    for (grouping, says) in [(twice, vec!["post.desk", "Intake", "Pricing"]), (colour, vec!["Intake", "colour"])] {
        let file = Given::of("no-grouping", &grouping.to_string());
        let person = command(&[PAIR, "--groups", file.path()]).expect_err("no grouping");
        let agent = tool(json!({ "path": PAIR, "groups": grouping["groups"] })).expect_err("no grouping");
        assert!(says.iter().all(|word| person.contains(word) && agent.contains(word)), "{person}\n{agent}");
    }
    let file = Given::of("no-json", "{");
    let said = command(&[PAIR, "--groups", file.path()]).expect_err("no JSON");
    assert!(said.contains(file.path()) && said.contains("line 1"), "{said}");
    assert!(command(&[PAIR, "--groups", "no-such-file.json"]).expect_err("no file").contains("no-such-file.json"));
}
