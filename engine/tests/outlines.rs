//! The outline the page draws, held to the engine's (docs/reference/mathematics.md, "Outline"). The page takes the quotient
//! itself, from the finest cut the engine hands it (`outline::cut::Cut`), so that opening a block needs no server: `outlineOf` in
//! `viewer/plan.js`, run in node (`outlines.mjs`). Every program under `pairs` and `plans` is asked, for the program, for each
//! of its blocks, and for the sets of open blocks reached by opening one block after another: each block, each line and the
//! order in each frame are those of `Outline::of`. And each folder on the disk opens on the outline `atlas-code outline` tells
//! of it (`Hierarchy::folder`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use atlas_engine::outline::cut::Cut;
use atlas_engine::outline::{Block, Blocks, Hierarchy, Outline, Outlined};
use atlas_engine::parts::analyze_repo;
use atlas_engine::sight::Sight;
use atlas_engine::story::{Start, Starts};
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
    let programs: Vec<Value> = asked.iter().map(|(g, views)| json!({"data": page(g), "views": views})).collect();
    let answers = node("outlines.mjs", &[], &programs);
    serde_json::from_value(answers).expect("a list for each program")
}

/// What a script beside this file prints of `programs`, asked of the page's model.
fn node(script: &str, more: &[&str], programs: &[Value]) -> Value {
    static NTH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = NTH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("atlas-outlines-{}-{nth}.json", std::process::id()));
    std::fs::write(&file, serde_json::to_string(programs).expect("is data")).expect("writes what is asked");
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = Command::new("node")
        .args([here.join("tests").join(script), here.join("../viewer/plan.js")])
        .args(more.iter().map(|m| here.join(m)))
        .arg(&file)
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
            "entries": b["entries"], "touches": b["touches"], "rest": b.get("rest").is_some(),
            "packages": b.get("packages").cloned().unwrap_or(json!([]))});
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

/// The blocks of a place by their ids, with the rest of the program around them, as `Blocks::new` is given them.
#[derive(Clone)]
struct Place {
    of: String,
    blocks: Vec<Block>,
    rest: Vec<String>,
    tests: bool,
}

impl Place {
    fn of(level: Blocks, are_parts: bool) -> Place {
        let id = |b: &Block| if are_parts { format!("part:{}", b.name) } else { b.holds[0].clone() };
        let blocks = level.blocks().iter().map(|b| Block { name: id(b), ..b.clone() }).collect();
        Place { of: level.of().to_string(), blocks, rest: level.rest().map_or(vec![], |r| r.holds.clone()), tests: level.tests() }
    }

    /// The outline of `held` in this place, each block by the name `Blocks::new` gives it.
    fn outline(&self, g: &Graph, held: &[Block], rest: &[String]) -> Outline {
        let named = |b: &Block| Block { name: b.name.trim_start_matches("part:").to_string(), ..b.clone() };
        Outline::of(g, &Blocks::new(&self.of, held.iter().map(named).collect(), rest.to_vec(), self.tests))
    }
}

/// The blocks of a picture and the frames they stand in: the place asked of, and each block opened in it.
#[derive(Clone)]
struct Opened {
    place: Place,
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

/// What stands in the block `id`. A module may go by the name of its part, and that name is the part's: what stands in the module
/// is its level where it is a package, else its classes beside its own code.
fn within(h: &Hierarchy, g: &Graph, id: &str) -> Result<Blocks, String> {
    if let Some(part) = id.strip_prefix("part:") {
        return h.inside(part);
    }
    if !parts(g).contains(id) {
        return h.inside(id);
    }
    let class = |n: &&atlas_engine::Node| {
        n.kind == atlas_engine::NodeKind::Class && !n.library && n.module == id && n.id.rsplit_once('.').is_some_and(|(up, _)| up == id)
    };
    // a package's level is the last that goes by the name, after the part's own
    let package = h.levels().into_iter().skip(1 + g.parts.len()).find(|l| l.of() == id);
    if let Some(level) = package {
        return Ok(level);
    }
    let held = g.nodes.iter().filter(class).map(|n| n.id.clone()).chain([format!("{id}$")]);
    Ok(Blocks::new(id, held.map(|id| Block { name: id.clone(), holds: vec![id] }).collect(), vec![], false))
}

/// A level of one block that is no test code is passed through: the outline of what stands in it, with the same rest around it.
fn through(h: &Hierarchy, g: &Graph, level: Blocks) -> Blocks {
    match level.blocks() {
        [one] if !level.tests() => {
            match within(h, g, &if level.of().is_empty() { format!("part:{}", one.name) } else { one.holds[0].clone() }) {
                Ok(inside) if inside.blocks().iter().any(|b| b.holds != one.holds && b.holds != [format!("{}$", one.holds[0])]) => {
                    let rest = level.rest().map_or(vec![], |r| r.holds.clone());
                    through(h, g, Blocks::new(inside.of(), Place::of(inside.clone(), false).blocks, rest, inside.tests()))
                }
                _ => level,
            }
        }
        _ => level,
    }
}

/// What stands in the block `id`.
fn inside(h: &Hierarchy, g: &Graph, id: &str) -> Place {
    let level = within(h, g, id).unwrap_or_else(|e| panic!("{id}: {e}"));
    itself(Place::of(through(h, g, level), false), id)
}

/// A block `id` that holds nothing but its own code is the one block of its place.
fn itself(mut place: Place, id: &str) -> Place {
    if let [one] = place.blocks.as_mut_slice() {
        if one.holds == [format!("{id}$")] {
            *one = Block { name: id.to_string(), holds: vec![id.to_string()] };
        }
    }
    place
}

/// The parts of a program of several.
fn parts(g: &Graph) -> BTreeSet<&str> {
    g.parts.iter().filter(|_| g.parts.len() > 1).map(|p| p.id.as_str()).collect()
}

/// The places a program is asked at, each with the view that names it: the program, and each part and package of it.
fn places(g: &Graph) -> Vec<(Value, Place)> {
    let h = Hierarchy::of(g);
    let top = h.top();
    let several = !parts(g).is_empty();
    let are_parts = several && top.of().is_empty();
    let mut out = vec![(json!({}), Place::of(top, are_parts))];
    for (i, level) in h.levels().into_iter().enumerate() {
        for b in Place::of(level, several && i == 0).blocks {
            // a block of no code, a Makefile's targets, stands in no outline; a module that goes by the name of a part is asked for
            // by no name, since the name is the part's
            let code = |id: &String| {
                g.nodes.iter().any(|n| !n.library && (n.module == id.trim_end_matches('$') || n.module.starts_with(&format!("{id}."))))
            };
            if !b.holds.iter().any(code) || parts(g).contains(b.name.as_str()) {
                continue;
            }
            let view = b.name.strip_prefix("part:").map_or_else(|| json!({"focus": [b.name]}), |part| json!({"part": part}));
            out.push((view, inside(&h, g, &b.name)));
        }
    }
    out
}

/// What is broken between the page's answer and the engine's, for one view.
fn broken(g: &Graph, o: &Opened, page: &Value) -> Option<String> {
    let (blocks, lines, ..) = said(&o.place.outline(g, &o.closed(), &o.place.rest));
    if page["blocks"] != blocks {
        let (a, b) = (page["blocks"].as_object()?, blocks.as_object()?);
        let differs = a.keys().chain(b.keys()).find(|k| a.get(*k) != b.get(*k))?;
        let (theirs, ours) = (a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
        if theirs != ours {
            return Some(format!("blocks: the page has {theirs:?}, the engine {ours:?}"));
        }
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
        let level = o.place.outline(g, &held, &[]);
        let (_, _, layers, cycles) = said(&level);
        // an opened block stands in the order as the closed one it was
        let renamed = |v: &Value| {
            let mut text = v.to_string();
            for (closed, opened) in &opened {
                text = text.replace(&format!("\"{closed}\""), &format!("\"{opened}\""));
            }
            text
        };
        let held = |b: &Outlined| b.holds.join("+");
        let names: BTreeMap<String, &str> =
            level.blocks.iter().map(|b| (opened.get(&held(b)).cloned().unwrap_or(held(b)), b.name.as_str())).collect();
        if json!(names) != frame["names"] {
            return Some(format!("names in `{id}`: the page says {}, the engine {}", frame["names"], json!(names)));
        }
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
    let closed = |(view, place): (Value, Place)| (view, Opened { place, open: BTreeMap::new() });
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
            let h = Hierarchy::of(g);
            let mut on = vec![];
            for ((place, o), answer) in asks.iter().zip(answers) {
                views += 1;
                if let Some(why) = broken(g, o, answer) {
                    faults.push(format!("{name} {}: {why}", o.view(place)));
                    continue;
                }
                let opens = answer["opens"].as_array().expect("what opens").iter().map(|id| id.as_str().expect("an id"));
                for id in opens.take(if round == 0 { usize::MAX } else { 1 }) {
                    let mut o = o.clone();
                    o.open.insert(id.to_string(), inside(&h, g, id).blocks);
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

/// The folders the program's files lie in, but for those above them all.
fn folders(g: &Graph) -> BTreeSet<PathBuf> {
    let files: Vec<&Path> = g.nodes.iter().filter(|n| !n.library && !n.file.is_empty()).map(|n| Path::new(&n.file)).collect();
    let above = |d: &&Path| !d.as_os_str().is_empty() && !files.iter().all(|f| f.starts_with(d));
    files.iter().flat_map(|f| f.ancestors().skip(1)).filter(above).map(Path::to_path_buf).collect()
}

/// A folder is one place, whichever way it is asked about: the outline a page opens on for it (`Starts::outline`) is the one
/// `atlas-code outline` tells of it, of the same blocks with the same rest around them. Going on to the flowchart keeps the place: where the folder is a focus there, its outline is of those
/// blocks, in the same part.
#[test]
fn a_folder_opens_on_the_outline_the_text_tells_of_it() {
    let (mut asked, mut focused) = (vec![], 0);
    for (name, g) in graphs() {
        let (h, starts) = (Hierarchy::of(g), Starts::of(g));
        let mut views: Vec<(Value, Opened)> = vec![];
        for folder in folders(g) {
            let lies = |f: &str| Path::new(f).starts_with(&folder);
            let view = starts.outline(&lies);
            if let Start::View(flowchart) = starts.flowchart(&lies, false) {
                assert_eq!(
                    Sight { outline: true, ..flowchart },
                    view,
                    "{name}: {}: the flowchart of the folder is of its place",
                    folder.display()
                );
                focused += 1;
            }
            let level = through(&h, g, h.folder(&lies));
            let are_parts = level.of().is_empty() && !parts(g).is_empty();
            let of = level.of().to_string();
            let place = Place::of(level, are_parts);
            let place = if view.focus.is_empty() { place } else { itself(place, &of) };
            views.push((serde_json::to_value(&view).expect("a view is data"), Opened { place, open: BTreeMap::new() }));
        }
        asked.push((name, g, views));
    }
    let questions: Vec<(&Graph, Vec<Value>)> =
        asked.iter().map(|(_, g, views)| (*g, views.iter().map(|(v, _)| v.clone()).collect())).collect();
    let mut faults = vec![];
    for ((name, g, views), answers) in asked.iter().zip(drawn(&questions)) {
        for ((view, place), answer) in views.iter().zip(&answers) {
            faults.extend(broken(g, place, answer).map(|why| format!("{name} {view}: {why}")));
        }
    }
    let shown = faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} folders open on another outline than the text tells:\n{shown}", faults.len());
    assert!(focused > 20, "{focused} folders are a focus");
}

/// What the picture says by where a thing stands is what the outline says: in every frame the layers of the order stand one below
/// another, each on one height, so a line between two of them runs down and the blocks of a cycle stand side by side; a line
/// crosses no other block and no title; every word stands in its box. And opening a block moves nothing past another box: what
/// is not opened keeps its place in the order of its layer. Asked by the layout engine the page has, of every program, for the
/// program and each of its folders, with each block opened and one more in it.
#[test]
fn an_outline_stands_in_its_order_and_opening_a_block_keeps_it() {
    let programs: Vec<Value> = graphs()
        .iter()
        .map(|(name, g)| json!({"name": name, "data": page(g), "views": places(g).into_iter().map(|(view, _)| view).collect::<Vec<_>>()}))
        .collect();
    let answer = node("outlines_laid.mjs", &["../viewer/vendor/elk.bundled.js"], &programs);
    let faults: Vec<&str> = answer["faults"].as_array().expect("what is broken").iter().filter_map(Value::as_str).collect();
    let shown = faults.iter().take(12).copied().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} faults in {} pictures:\n{shown}", faults.len(), answer["laid"]);
    assert!(answer["opened"].as_u64() > Some(200), "{} blocks opened in {} pictures", answer["opened"], answer["laid"]);
}

/// The page asks the kind of a place of places it makes itself (a directory files fold into), so it reads it from the id
/// (`worldKindOf`); the engine says it of its own (`Place::kind`). They are one function, and a kind is drawn with one glyph:
/// what a block touches and what the flowchart draws are told in the same words and signs.
#[test]
fn a_place_is_of_one_kind_and_a_kind_has_one_glyph() {
    let mut places: BTreeMap<String, (String, &str)> = BTreeMap::new();
    for (_, g) in graphs() {
        for touch in g.nodes.iter().flat_map(|n| &n.touches) {
            let place = touch.drawn().place;
            for p in std::iter::successors(Some(&place), |p| p.coarse.as_deref()) {
                places.insert(p.id.clone(), (p.kind().to_string(), p.glyph));
            }
        }
    }
    let kinds: BTreeSet<&str> = places.values().map(|(kind, _)| kind.as_str()).collect();
    assert!(kinds.len() > 6, "the programs touch few kinds of places: {kinds:?}");
    let ids: Vec<&String> = places.keys().collect();
    let said = node("outlines.mjs", &[], &[json!({"data": page(&graphs()[0].1), "places": ids})]);
    let differ: Vec<String> = (places.iter().zip(said[0].as_array().expect("a kind for each")))
        .filter(|((_, (kind, _)), said)| said.as_str() != Some(kind))
        .map(|((id, (kind, _)), said)| format!("{id}: the engine says {kind}, the page {said}"))
        .collect();
    assert!(differ.is_empty(), "{} places of two kinds:\n{}", differ.len(), differ.join("\n"));
    let mut glyphs: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (kind, glyph) in places.values() {
        glyphs.entry(kind).or_default().insert(glyph);
    }
    glyphs.retain(|_, g| g.len() > 1);
    assert!(glyphs.is_empty(), "kinds of more than one glyph: {glyphs:?}");
}
