//! The outline the page draws, held to the engine's (docs/reference/mathematics.md, "Outline"). The page takes the quotient
//! itself, from the finest cut the engine hands it (`outline::Cut`), so that opening a block needs no server: `outlineOf` in
//! `viewer/plan.js`, run in node (`outlines.mjs`). Every program under `pairs` and `plans` is asked, for the program, for each
//! of its folders, and for the sets of open blocks reached by opening one block after another: each block, each line and the
//! order in each frame are those of `Outline::of`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use atlas_engine::outline::{Block, Blocks, Cut, Hierarchy, Outline};
use atlas_engine::parts::analyze_repo;
use atlas_engine::{flow, Graph, Options};
use serde_json::{json, Value};

mod common;

/// The programs, each with its graph, read once for all the laws.
fn graphs() -> &'static [(String, Graph)] {
    static READ: OnceLock<Vec<(String, Graph)>> = OnceLock::new();
    READ.get_or_init(|| {
        let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
        let dirs = common::programs(&["pairs", "plans"].map(|d| tests.join(d)));
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut read: Vec<(String, Graph)> = std::thread::scope(|s| {
            let work = || {
                let mut out = vec![];
                while let Some(dir) = dirs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let g = analyze_repo(&[dir.clone()], &Options::default()).unwrap_or_else(|e| panic!("reads {}: {e}", dir.display()));
                    out.push((dir.strip_prefix(&tests).unwrap_or(dir).to_string_lossy().into_owned(), g));
                }
                out
            };
            let threads: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
            threads.into_iter().flat_map(|t| t.join().expect("reads")).collect()
        });
        read.sort_by(|a, b| a.0.cmp(&b.0));
        assert!(read.len() > 100, "{} programs", read.len());
        read
    })
}

/// A graph as the page is handed it.
fn page(g: &Graph) -> Value {
    let mut data = serde_json::to_value(g).expect("the graph is data");
    data["flow"] = serde_json::to_value(flow::of(g)).expect("the flow is data");
    data["uses"] = serde_json::to_value(g.between_modules()).expect("the uses are data");
    data["outline"] = serde_json::to_value(Cut::of(g)).expect("the cut is data");
    data
}

/// What the page's model says of `views`, one list for each program.
fn drawn(asked: &[(&Graph, Vec<Value>)]) -> Vec<Vec<Value>> {
    static NTH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = NTH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("atlas-outlines-{}-{nth}.json", std::process::id()));
    let programs: Vec<Value> = asked.iter().map(|(g, views)| json!({"data": page(g), "views": views})).collect();
    std::fs::write(&file, serde_json::to_string(&programs).expect("is data")).expect("writes what is asked");
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = Command::new("node")
        .args([here.join("tests/outlines.mjs"), here.join("../viewer/plan.js"), file.clone()])
        .output()
        .expect("node runs (it is on the PATH in CI)");
    let _ = std::fs::remove_file(&file);
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
}

fn key(b: &Block) -> String {
    b.holds.join("+")
}

/// `Outline::of` as the model says its own: each block by what it holds.
fn said(o: &Outline) -> (Value, Value, Value, Value) {
    let keys: BTreeMap<&str, String> = o.blocks.iter().map(|b| (b.name.as_str(), b.holds.join("+"))).collect();
    let mut data = serde_json::to_value(o).expect("an outline is data");
    let at = |v: &Value| json!(keys[v.as_str().expect("a name")]);
    let mut blocks = serde_json::Map::new();
    for b in data["blocks"].as_array_mut().expect("its blocks") {
        for n in b["interface"].as_array_mut().expect("its interface") {
            for by in n["by"].as_array_mut().expect("who uses it") {
                by["block"] = at(&by["block"]);
            }
            n["by"].as_array_mut().expect("who uses it").sort_by_key(|by| by["block"].to_string());
        }
        let k = at(&b["name"]);
        let one = json!({"doc": b.get("doc").cloned().unwrap_or(json!("")), "interface": b["interface"], "open": b["open"],
            "entries": b["entries"], "touches": b["touches"], "rest": b.get("rest").is_some()});
        blocks.insert(k.as_str().expect("a key").to_string(), one);
    }
    let mut lines: Vec<Value> = data["lines"].as_array().expect("its lines").clone();
    for l in &mut lines {
        l["from"] = at(&l["from"]);
        l["to"] = at(&l["to"]);
    }
    let layers = data["layers"].as_array().expect("its layers").iter().map(|l| l.as_array().expect("a layer").iter().map(at).collect());
    let layers: Vec<Vec<Value>> = layers.collect();
    let cycles: Vec<Value> = data["cycles"]
        .as_array()
        .expect("its cycles")
        .iter()
        .map(|c| {
            let links = c["links"].as_array().expect("its links");
            let link =
                |l: &Value| json!({"from": at(&l["from"]), "to": at(&l["to"]), "uses": l["uses"], "against": l.get("against").is_some()});
            let telling = links.iter().find(|l| l.get("against").is_some());
            json!({"blocks": c["blocks"].as_array().expect("its blocks").iter().map(at).collect::<Vec<_>>(),
                "links": links.iter().map(link).collect::<Vec<_>>(),
                "telling": telling.map(|l| vec![json!({"user": l["user"], "used": l["used"], "line": l["line"]})])})
        })
        .collect();
    (Value::Object(blocks), json!(sorted(lines)), json!(layers), json!(cycles))
}

fn sorted(mut lines: Vec<Value>) -> Vec<Value> {
    lines.sort_by_key(|l| (l["from"].to_string(), l["to"].to_string()));
    lines
}

/// The blocks of a picture and the frames they stand in: the place asked of, and each block opened in it.
#[derive(Clone)]
struct Opened {
    place: Blocks,
    /// The opened blocks by their ids, each with what stands in it.
    open: BTreeMap<String, Vec<Block>>,
}

impl Opened {
    /// The blocks that are closed: those of the place, each opened one replaced by its own.
    fn closed(&self) -> Vec<Block> {
        let mut out = vec![];
        let mut todo: Vec<(Option<&str>, &Block)> = self.place.blocks.iter().rev().map(|b| (None, b)).collect();
        while let Some((within, b)) = todo.pop() {
            match self.open.get_key_value(&b.name).filter(|(id, _)| within != Some(id)) {
                Some((id, held)) => todo.extend(held.iter().rev().map(|b| (Some(id.as_str()), b))),
                None => out.push(b.clone()),
            }
        }
        out
    }

    /// The view that asks for it: the place's, and what is open.
    fn view(&self, place: &Value) -> Value {
        let (p, u): (Vec<&String>, Vec<&String>) = self.open.keys().partition(|id| id.starts_with("part:"));
        let mut v = place.clone();
        v["open"] = json!({"parts": p.iter().map(|id| &id[5..]).collect::<Vec<_>>(), "units": u});
        v
    }
}

/// `blocks` by their ids: a part as `part:X`, any other block by the one id it holds.
fn by_id(blocks: Vec<Block>, are_parts: bool) -> Vec<Block> {
    blocks.into_iter().map(|b| Block { name: if are_parts { format!("part:{}", b.name) } else { b.holds[0].clone() }, ..b }).collect()
}

/// A level of one block that is no test code is passed through: the outline of what stands in it, with the same rest around it.
fn through(h: &Hierarchy, level: Blocks) -> Blocks {
    match level.blocks.as_slice() {
        [one] if !level.tests => match h.inside(&one.holds[0]) {
            Ok(inside) if inside.blocks.iter().any(|b| b.holds != one.holds && b.holds != [format!("{}$", one.holds[0])]) => {
                through(h, Blocks { rest: level.rest, ..inside })
            }
            _ => level,
        },
        _ => level,
    }
}

/// What stands in the block `id`, by their ids; a block that holds nothing but itself is the one block of its place.
fn inside(h: &Hierarchy, id: &str) -> Blocks {
    let mut inside = through(h, h.inside(id.trim_start_matches("part:")).unwrap_or_else(|e| panic!("{id}: {e}")));
    if let [one] = inside.blocks.as_mut_slice() {
        if one.holds == [format!("{id}$")] {
            one.holds = vec![id.to_string()];
        }
    }
    Blocks { blocks: by_id(inside.blocks, false), ..inside }
}

/// The parts of a program of several.
fn parts(g: &Graph) -> BTreeSet<&str> {
    g.parts.iter().filter(|_| g.parts.len() > 1).map(|p| p.id.as_str()).collect()
}

/// The places a program is asked at, each with the view that names it: the program, and each part and package of it.
fn places(g: &Graph) -> Vec<(Value, Blocks)> {
    let h = Hierarchy::of(g);
    let top = through(&h, h.top());
    let several = !parts(g).is_empty();
    let are_parts = several && top.of == h.top().of;
    let mut out = vec![(json!({}), Blocks { blocks: by_id(top.blocks, are_parts), ..top })];
    for (i, level) in h.levels().into_iter().enumerate() {
        for b in by_id(level.blocks, several && i == 0) {
            // a block of no code, a Makefile's targets, stands in no outline; a module that goes by the name of a part is asked for
            // by no name, since the name is the part's
            let code = |id: &String| {
                g.nodes.iter().any(|n| !n.library && (n.module == id.trim_end_matches('$') || n.module.starts_with(&format!("{id}."))))
            };
            if !b.holds.iter().any(code) || parts(g).contains(b.name.as_str()) {
                continue;
            }
            let view = b.name.strip_prefix("part:").map_or_else(|| json!({"focus": [b.name]}), |part| json!({"part": part}));
            out.push((view, inside(&h, &b.name)));
        }
    }
    out
}

/// What is broken between the page's answer and the engine's, for one view.
fn broken(g: &Graph, o: &Opened, page: &Value) -> Option<String> {
    let whole = Blocks { blocks: o.closed(), ..o.place.clone() };
    let (blocks, lines, ..) = said(&Outline::of(g, &whole));
    if page["blocks"] != blocks {
        let (a, b) = (page["blocks"].as_object()?, blocks.as_object()?);
        let differs = a.keys().chain(b.keys()).find(|k| a.get(*k) != b.get(*k))?;
        return Some(format!("block `{differs}`: the page says {}, the engine {}", json!(a.get(differs)), json!(b.get(differs))));
    }
    let theirs = json!(sorted(page["lines"].as_array()?.clone()));
    if theirs != lines {
        return Some(format!("lines: the page says {theirs}, the engine {lines}"));
    }
    for frame in page["frames"].as_array()? {
        let id = frame["of"].as_str()?;
        let held = if id.is_empty() { o.place.blocks.clone() } else { o.open.get(id)?.clone() };
        let opened: BTreeMap<String, String> =
            held.iter().filter(|b| o.open.contains_key(&b.name) && b.name != id).map(|b| (key(b), format!("opened {}", b.name))).collect();
        let (_, _, layers, cycles) = said(&Outline::of(g, &Blocks { blocks: held, rest: None, ..o.place.clone() }));
        // an opened block stands in the order as the closed one it was
        let renamed = |v: &Value| {
            let mut text = v.to_string();
            for (closed, opened) in &opened {
                text = text.replace(&format!("\"{closed}\""), &format!("\"{opened}\""));
            }
            text
        };
        if frame["layers"].to_string() != renamed(&layers) {
            return Some(format!("layers in `{id}`: the page says {}, the engine {}", frame["layers"], renamed(&layers)));
        }
        if serde_json::from_str::<Value>(&renamed(&cycles)).ok()? != frame["cycles"] {
            return Some(format!("cycles in `{id}`: the page says {}, the engine {}", frame["cycles"], renamed(&cycles)));
        }
    }
    None
}

/// The page's outline is the engine's, for every place of a program and for every set of open blocks reached from it by opening
/// one block after another: each block of the place alone, and then every block, until none is left that opens.
#[test]
fn the_outline_the_page_draws_is_the_engines() {
    let programs = graphs();
    let closed = |(view, place): (Value, Blocks)| (view, Opened { place, open: BTreeMap::new() });
    let mut asked: Vec<Vec<(Value, Opened)>> = programs.iter().map(|(_, g)| places(g).into_iter().map(closed).collect()).collect();
    let (mut faults, mut views, mut opened) = (vec![], 0, 0);
    // each round opens one block more: a view of the first round branches into one for each of its blocks, a later one goes on
    // with its first
    for round in 0..12 {
        let questions: Vec<(&Graph, Vec<Value>)> =
            programs.iter().zip(&asked).map(|((_, g), views)| (g, views.iter().map(|(place, o)| o.view(place)).collect())).collect();
        let answers = drawn(&questions);
        let mut next = vec![];
        for (((name, g), asks), answers) in programs.iter().zip(&asked).zip(&answers) {
            let (h, parts) = (Hierarchy::of(g), parts(g));
            let mut on = vec![];
            for ((place, o), answer) in asks.iter().zip(answers) {
                views += 1;
                if let Some(why) = broken(g, o, answer) {
                    faults.push(format!("{name} {}: {why}", o.view(place)));
                    continue;
                }
                let opens = answer["opens"].as_array().expect("what opens").iter().map(|id| id.as_str().expect("an id"));
                for id in opens.filter(|id| !parts.contains(id)).take(if round == 0 { usize::MAX } else { 1 }) {
                    let mut o = o.clone();
                    o.open.insert(id.to_string(), inside(&h, id).blocks);
                    on.push((place.clone(), o));
                    opened += 1;
                }
            }
            next.push(on);
        }
        asked = next;
        if asked.iter().all(Vec::is_empty) {
            break;
        }
    }
    assert!(
        faults.is_empty(),
        "{} of {views} views broken:\n{}",
        faults.len(),
        faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
    );
    assert!(opened > 200, "{opened} blocks opened in {views} views");
}
