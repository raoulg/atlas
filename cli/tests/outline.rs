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
    let out = atlas(&[&["outline"], args].concat(), "");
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
