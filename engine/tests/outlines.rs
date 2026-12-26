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
use atlas_engine::{flow, Graph, NodeKind, Options};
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

/// What stands in the block `id`.
fn inside(h: &Hierarchy, id: &str) -> Place {
    let level = h.inside(id).unwrap_or_else(|e| panic!("{id}: {e}"));
    itself(Place::of(level, false), id)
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
            // a block of no code, a Makefile's targets, stands in no outline
            let code = |id: &String| {
                g.nodes.iter().any(|n| !n.library && (n.module == id.trim_end_matches('$') || n.module.starts_with(&format!("{id}."))))
            };
            if !b.holds.iter().any(code) {
                continue;
            }
            let view = b.name.strip_prefix("part:").map_or_else(|| json!({"focus": [b.name]}), |part| json!({"part": part}));
            out.push((view, inside(&h, &b.name)));
        }
    }
    // a package the picture passes through is a block of no level, and a place by its name
    let levels: BTreeSet<String> = h.levels().iter().flat_map(|l| l.blocks().iter().map(|b| b.name.clone())).collect();
    for id in Cut::of(g).inside.keys().filter(|id| !id.starts_with("part:") && !id.ends_with('$') && !levels.contains(*id)) {
        out.push((json!({"focus": [id]}), inside(&h, id)));
    }
    out
}

/// What is broken between the page's answer and the engine's, for one view. The rest of the program is a block of the frame of the place
/// alone, so its packages go by the names they have there, whatever is open.
fn broken(g: &Graph, o: &Opened, page: &Value) -> Option<String> {
    let (mut blocks, lines, ..) = said(&o.place.outline(g, &o.closed(), &o.place.rest));
    let (closed, ..) = said(&o.place.outline(g, &o.place.blocks, &o.place.rest));
    for (k, rest) in closed.as_object()?.iter().filter(|(_, b)| b["rest"] == json!(true)) {
        blocks[k]["packages"] = rest["packages"].clone();
    }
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
        let (_, among, layers, cycles) = said(&level);
        // an opened block stands in the order, and at the end of a line, as the closed one it was
        let renamed = |v: &Value| {
            let mut text = v.to_string();
            for (closed, opened) in &opened {
                text = text.replace(&format!("\"{closed}\""), &format!("\"{opened}\""));
            }
            text
        };
        // the lines of a frame are those it has with everything in it closed, and the rest stands in the frame of the place alone
        let closed = if id.is_empty() { said(&o.place.outline(g, &held, &o.place.rest)).1 } else { among };
        let mut closed: Vec<Value> = closed.as_array()?.clone();
        for l in &mut closed {
            for end in ["from", "to"] {
                l[end] = opened.get(l[end].as_str()?).map_or(l[end].clone(), |name| json!(name));
            }
        }
        let (theirs, closed) = (json!(sorted(frame["lines"].as_array()?.clone())), json!(sorted(closed)));
        if theirs != closed {
            return Some(format!("lines of `{id}`: the page says {theirs}, the engine {closed}"));
        }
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

/// The folders the program's files lie in, but for those above them all.
fn folders(g: &Graph) -> BTreeSet<PathBuf> {
    let files: Vec<&Path> = g.nodes.iter().filter(|n| !n.library && !n.file.is_empty()).map(|n| Path::new(&n.file)).collect();
    let above = |d: &&Path| !d.as_os_str().is_empty() && !files.iter().all(|f| f.starts_with(d));
    files.iter().flat_map(|f| f.ancestors().skip(1)).filter(above).map(Path::to_path_buf).collect()
}

/// A folder is one place, whichever way it is asked about: the outline a page opens on for it (`Starts::outline`) is the one
/// `atlas-code outline` tells of it, of the same blocks with the same rest around them. Going on to the flowchart keeps the
/// place: where the folder is a focus there, its outline is of those blocks, in the same part, and of the own modules of packages
/// that hold no code, which the flowchart has no box for.
#[test]
fn a_folder_opens_on_the_outline_the_text_tells_of_it() {
    let (mut asked, mut focused) = (vec![], 0);
    for (name, g) in graphs() {
        let (h, starts) = (Hierarchy::of(g), Starts::of(g));
        let boxes = boxes(g);
        let mut views: Vec<(Value, Opened)> = vec![];
        for folder in folders(g) {
            let lies = |f: &str| Path::new(f).starts_with(&folder);
            let view = starts.outline(&lies);
            if let Start::View(flowchart) = starts.flowchart(&lies, false) {
                // one that holds all the code of a part is that part there, also where a module without code lies outside it
                let box_of = |u: &&String| boxes.contains(*u) && !flowchart.focus.is_empty();
                let of = view.focus.iter().flat_map(|name| blocks_of(g, name)).filter(|u| box_of(&u)).collect();
                focused += usize::from(!flowchart.focus.is_empty());
                assert_eq!(
                    Sight { outline: true, ..flowchart.clone() },
                    Sight { focus: of, ..view.clone() },
                    "{name}: {}: the flowchart of the folder is of its place",
                    folder.display()
                );
            }
            let level = h.folder(&lies);
            let are_parts = level.of().is_empty() && !parts(g).is_empty();
            let of = level.of().to_string();
            let place = Place::of(level, are_parts);
            let place = if view.focus.is_empty() { place } else { itself(place, &of) };
            assert!(!view.beside, "{name}: {}: a folder is one place", folder.display());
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
            faults.extend(astray(g, view, answer).map(|why| format!("{name} {view}: {why}")));
            faults
                .extend((answer["beside"] == json!(true)).then(|| format!("{name} {view}: the folder's blocks stand beside one another")));
        }
    }
    let shown = faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} folders open on another outline than the text tells:\n{shown}", faults.len());
    assert!(focused > 20, "{focused} folders are a focus");
}

/// A folder and the name of its code are one place, so they have one outline (mathematics.md, "One fine plan, every picture its
/// image", the focus): for every package of every program whose files hold no other code, the outline its folder opens on has the
/// blocks and the lines of the one with its name in focus, and sets them beside one another where that one does.
#[test]
fn a_folder_and_the_name_of_its_code_have_one_outline() {
    let (mut asked, mut whose): (Vec<(&Graph, Vec<Value>)>, Vec<Vec<String>>) = (vec![], vec![]);
    for (_, g) in graphs() {
        let starts = Starts::of(g);
        let modules = g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library && !n.file.is_empty());
        let modules: Vec<(&str, &str)> = modules.map(|n| (n.id.as_str(), n.file.as_str())).collect();
        let names: BTreeSet<&str> = modules.iter().flat_map(|(id, _)| id.match_indices('.').map(|(i, _)| &id[..i])).collect();
        let (mut views, mut of) = (vec![], vec![]);
        for name in names {
            let by = |id: &str| id.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
            let files: BTreeSet<&str> = modules.iter().filter(|(id, _)| by(id)).map(|(_, f)| *f).collect();
            let folder = starts.outline(&|f: &str| files.contains(f));
            if folder.focus.is_empty() || modules.iter().any(|(id, f)| files.contains(f) && !by(id)) {
                continue;
            }
            let named = Sight { focus: BTreeSet::from([name.to_string()]), ..folder.clone() };
            views.extend([&folder, &named].map(|view| serde_json::to_value(view).expect("a view is data")));
            of.push(name.to_string());
        }
        asked.push((g, views));
        whose.push(of);
    }
    let (mut faults, mut several) = (vec![], 0);
    for (((name, _), of), answers) in graphs().iter().zip(&whose).zip(drawn(&asked)) {
        for (package, pair) in of.iter().zip(answers.chunks(2)) {
            several += usize::from(pair[0]["frames"][0]["names"].as_object().is_some_and(|names| names.len() > 1));
            if ["blocks", "lines", "beside"].iter().any(|k| pair[0][k] != pair[1][k]) {
                let blocks = |page: &Value| page["blocks"].as_object().map(|b| b.keys().cloned().collect::<Vec<_>>());
                faults.push(format!("{name}: the folder of {package} has {:?}, its name {:?}", blocks(&pair[0]), blocks(&pair[1])));
            }
        }
    }
    let shown = faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} folders have another outline than their names:\n{shown}", faults.len());
    assert!(several > 20, "{several} folders of several blocks");
}

/// A place is one in the outline and in the flowchart, though each has blocks the other has not: the flowchart of a block of the
/// outline is of the code in it, and of a package's own module that holds no code of the package around it. The view keeps the
/// name, so the way back is to the same block.
#[test]
fn the_flowchart_of_a_block_is_of_the_code_in_it() {
    let (programs, mut faults, mut around) = (graphs(), vec![], 0);
    let asked: Vec<(&Graph, Vec<Value>)> = programs
        .iter()
        .map(|(_, g)| (g, places(g).into_iter().map(|(view, _)| view).filter(|v| v["focus"].is_array()).collect()))
        .collect();
    for (((name, g), (_, views)), answers) in programs.iter().zip(&asked).zip(drawn(&asked)) {
        let boxes = boxes(g);
        for (view, answer) in views.iter().zip(&answers) {
            faults.extend(astray(g, view, answer).map(|why| format!("{name} {view}: {why}")));
            let own = view["focus"][0].as_str().filter(|id| id.ends_with('$') && !boxes.contains(*id));
            around += usize::from(own.is_some());
        }
    }
    let shown = faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} blocks have a flowchart of other code:\n{shown}", faults.len());
    assert!(around > 2, "{around} blocks are no box of the flowchart");
    held(&["names"]);
}

/// The blocks a name in focus stands for: itself, or the outermost ones of a package the picture passes through.
fn blocks_of(g: &Graph, name: &str) -> Vec<String> {
    let below = |u: &String| u.strip_prefix(name).is_some_and(|rest| rest.starts_with(['.', '$']));
    let tops: Vec<String> = flow::units(g).tops.into_iter().flat_map(|(_, tops)| tops).filter(below).collect();
    if tops.is_empty() || boxes(g).contains(name) {
        vec![name.to_string()]
    } else {
        tops
    }
}

/// The blocks the flowchart draws.
fn boxes(g: &Graph) -> BTreeSet<String> {
    let units = flow::units(g);
    units.tops.into_iter().flat_map(|(_, tops)| tops).chain(units.kids.into_values().flatten()).collect()
}

/// What code the flowchart of a focus has too much or too little, by the modules that hold it: of each name in focus, a part or a
/// block, the code in it, and of a package's own module without a box of its own the code of the package.
fn astray(g: &Graph, view: &Value, page: &Value) -> Option<String> {
    let boxes = boxes(g);
    let of = |id: &Value| id.as_str().map(|id| if boxes.contains(id) { id } else { id.trim_end_matches('$') }.to_string());
    let asked: Vec<String> = view["focus"].as_array()?.iter().filter_map(of).collect();
    let drawn: Vec<String> = page["flowchart"].as_array()?.iter().filter_map(|id| id.as_str().map(str::to_string)).collect();
    let stands = |m: &str, id: &String| match id.strip_suffix('$') {
        Some(own) => own == m,
        None => m.strip_prefix(id.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')),
    };
    let holds = |m: &&atlas_engine::Node| {
        !m.touches.is_empty() || g.edges.iter().any(|e| e.src == m.id && e.kind == atlas_engine::EdgeKind::Contains)
    };
    let modules = g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library).filter(holds);
    let first = g.parts.first().map_or("", |p| p.id.as_str());
    let within = |m: &atlas_engine::Node, id: &String| match id.strip_prefix("part:") {
        Some(part) => part == if m.part.is_empty() { first } else { m.part.as_str() },
        None => stands(&m.id, id),
    };
    let mut wrong = modules.filter(|m| asked.iter().any(|id| within(m, id)) != drawn.iter().any(|id| stands(&m.id, id)));
    wrong.next().map(|m| format!("the flowchart is of {drawn:?}, and {} is on one side alone", m.id))
}

/// A folder that holds all the files of the program is the program, and one that holds all the files of one of its parts is that
/// part, whatever stands in them: a part that holds constants alone is a part (`plans/limits-apart`).
#[test]
fn a_folder_that_holds_the_whole_is_the_whole() {
    let mut apart = 0;
    for (name, g) in graphs() {
        let (starts, h) = (Starts::of(g), Hierarchy::of(g));
        let whole = Sight { outline: true, ..Sight::default() };
        assert_eq!(starts.outline(&|_| true), whole, "{name}: all its files are the program");
        assert_eq!(h.folder(&|_| true), h.top(), "{name}: and the text tells of the program");
        for part in parts(g) {
            let own = |f: &str| !f.is_empty() && g.nodes.iter().any(|n| !n.library && n.part == part && n.file == f);
            let only = Sight { part: Some(part.to_string()), ..whole.clone() };
            assert_eq!(starts.outline(&own), only, "{name}: the files of {part} are the part");
            apart += 1;
        }
    }
    assert!(apart > 10, "{apart} parts");
}

/// What the picture says by where a thing stands is what the outline says: in every frame the layers of the order stand one below
/// another, each on one height, so a line between two of them runs down and the blocks of a cycle stand side by side; a line
/// crosses no other block and no title; every word stands in its box. And opening a block moves nothing past another box: what
/// is not opened keeps its place in the order of its layer. Asked by the layout engine the page has, of every program, for the
/// program and each of its folders, with each block opened, with one more in it and with one beside it. It is asked as the page asks
/// it, which lays out one graph at a time and keeps each layout for the next time its graph comes: so an address opens on the
/// picture a person comes to by opening the blocks.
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
    assert!(answer["beside"].as_u64() > Some(200), "{} sets of blocks beside one another", answer["beside"]);
}

/// What `outlines_held.mjs` found broken of the laws `laws` in the outlines of every program, for the program and each of its
/// folders, closed and with one block after another opened.
fn held(laws: &[&str]) {
    static ANSWER: OnceLock<Value> = OnceLock::new();
    let answer = ANSWER.get_or_init(|| {
        let views = |g: &Graph| places(g).into_iter().map(|(view, _)| view).collect::<Vec<_>>();
        let programs: Vec<Value> = graphs().iter().map(|(name, g)| json!({"name": name, "data": page(g), "views": views(g)})).collect();
        node("outlines_held.mjs", &[], &programs)
    });
    assert!(answer["asked"].as_u64() > Some(500), "{} views asked", answer["asked"]);
    assert!(answer["closed"].as_u64() > Some(200), "{} blocks closed", answer["closed"]);
    let faults: Vec<&str> =
        laws.iter().filter_map(|law| answer["faults"][law].as_array()).flatten().map(|why| why.as_str().expect("a sentence")).collect();
    let shown = faults.iter().take(12).copied().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} faults:\n{shown}", faults.len());
}

/// Opening a block and closing it undo each other: the view is what it was. A block closes with what is opened in it and with
/// nothing else, whatever was opened first, and the one opened last is where the page stands.
#[test]
fn a_block_closes_with_what_is_opened_in_it_and_nothing_else() {
    held(&["back", "closing", "last"]);
}

/// Outside an opened block stands the picture it had closed (mathematics.md, "An outline as a picture", opening): whatever is
/// opened, every other frame has the blocks, the order and the lines it had.
#[test]
fn opening_a_block_leaves_every_other_frame_as_it_was() {
    held(&["frames"]);
}

/// A line stands for the lines between the innermost blocks in the picture whose uses add up to its own, each of them under one
/// line; and pointing at a box shows each that starts or ends in it.
#[test]
fn the_lines_a_line_stands_for_add_up_to_it() {
    held(&["unfolds"]);
}

/// What the page draws is a function of the view and the data: a view that asks for the outline of two readings is drawn as
/// their flowchart, and goes on asking for the outline. An address says a view and is read back as that view; one that names a
/// place and no view is a flowchart's, and one that names nothing is where the reading starts.
#[test]
fn what_is_drawn_and_what_an_address_opens_follow_from_the_view() {
    held(&["drawn", "address"]);
}

/// A row of columns and a list are the order in one line: each block uses only what stands after it, the blocks of a cycle stand next
/// to one another, first the one that uses the others most; and a set of blocks has one such line, in whatever order it is asked for
/// and whatever is opened in it.
#[test]
fn blocks_in_one_line_stand_in_their_order() {
    held(&["line"]);
}

/// A name typed stands for the block that has it, a method's for the block it is written in, and the outline of what it stands for is
/// of that block.
#[test]
fn a_name_typed_stands_for_its_block() {
    held(&["called"]);
}

/// Blocks stand beside one another where the view says so and nowhere else (mathematics.md, "An outline as a picture", beside one
/// another): the same names with it and without it have the same blocks and the same lines, an address that says it is read back as
/// that view, the flowchart of the place keeps it, and it is gone with fewer than two blocks in focus.
#[test]
fn blocks_stand_beside_one_another_where_the_view_says_so() {
    held(&["beside"]);
}

/// The words on an outline say what its lines and its blocks say: the sentence on the order, how open a block is, the packages of
/// the rest on each side, and the lines of a block in the panel. A block among few says what it is for or that no one wrote it,
/// one among many its name alone; a function says its signature, as much of it as its card has room for, and what it gives first.
#[test]
fn an_outline_says_in_words_what_its_lines_say() {
    held(&["order", "openness", "glance", "rest", "panel", "signature"]);
}

/// What a piece stands in, as the page has it, is what the code says: the classes and functions it is written in or its module's own code,
/// which in the module of a package stands around what is written there, the module and the packages above it. A part is none of these:
/// the page is told what each holds, since a part may go by the name of a package in it.
#[test]
fn a_piece_stands_in_code() {
    let programs: Vec<Value> = graphs().iter().map(|(_, g)| json!({"data": page(g), "pieces": true})).collect();
    let answers: Vec<Vec<Vec<String>>> = serde_json::from_value(node("outlines.mjs", &[], &programs)).expect("a list for each program");
    let mut functions = 0;
    for ((name, g), pieces) in graphs().iter().zip(answers) {
        let package = |m: &str| g.nodes.iter().any(|n| n.kind == NodeKind::Module && n.id.starts_with(&format!("{m}.")));
        for frames in pieces {
            let written: Vec<&atlas_engine::Node> =
                frames.iter().map_while(|id| g.node(id)).take_while(|n| n.kind != NodeKind::Module).collect();
            let module = written.first().map_or_else(|| frames[0].strip_suffix('$').expect("a module's own code"), |n| n.module.as_str());
            assert!(
                written.iter().all(|n| n.module == module && matches!(n.kind, NodeKind::Class | NodeKind::Function)),
                "{name}: {written:?}"
            );
            let own = (written.is_empty() || package(module)).then(|| format!("{module}$"));
            let above: Vec<String> = module.match_indices('.').map(|(i, _)| module[..i].to_string()).chain([module.to_string()]).collect();
            let is: Vec<String> = written.iter().map(|n| n.id.clone()).chain(own).chain(above.into_iter().rev()).collect();
            assert_eq!(frames, is, "{name}");
            functions += usize::from(written.first().is_some_and(|n| n.kind == NodeKind::Function));
        }
    }
    assert!(functions > 500, "the finest cut has the functions: {functions}");
}

/// The outline of a place is of the whole program around it: whatever is asked for and opened, each end of each use stands in one
/// of its blocks or in the rest, the own module of a package that holds no code (`outline/handed`) and what stands beside a class
/// included.
#[test]
fn an_outline_holds_every_end_of_every_use() {
    held(&["ends"]);
}

/// The rows the blocks of a frame stand in keep their order however narrow the window is, and are its layers where the window has
/// room; the blocks no line touches have no order and stand in the grid that is drawn largest.
#[test]
fn the_rows_of_an_outline_keep_the_order_in_every_window() {
    held(&["rows"]);
}

/// A line of more uses is thicker, on one scale for a place whatever is opened in it; a card stands in the window, beside the
/// picture where there is room; and a page with a block opened stands where the names can be read and that block is whole.
#[test]
fn the_measures_of_an_outline_follow_from_what_they_stand_for() {
    held(&["width", "card", "stand"]);
}

/// The tests switch asks for the same outline with the test code in it: every module of the program stands in one block, or in
/// the rest, and each block and line is the engine's of those blocks. Without it no block is of test code, unless the place
/// holds no other.
#[test]
fn with_the_tests_an_outline_is_the_engines_of_the_whole_code() {
    let programs = graphs();
    let views = |g: &Graph| places(g).into_iter().map(|(view, _)| view).collect::<Vec<Value>>();
    let with = |v: &Value| {
        let mut v = v.clone();
        v["tests"] = json!(true);
        v
    };
    let views: Vec<Vec<Value>> = programs.iter().map(|(_, g)| views(g)).collect();
    let questions: Vec<(&Graph, Vec<Value>)> =
        programs.iter().zip(&views).map(|((_, g), vs)| (g, vs.iter().flat_map(|v| [with(v), v.clone()]).collect())).collect();
    let (mut faults, mut differ) = (vec![], 0);
    for (((name, g), views), answers) in programs.iter().zip(&views).zip(drawn(&questions)) {
        for (view, pair) in views.iter().zip(answers.chunks(2)) {
            differ += usize::from(pair[0]["blocks"] != pair[1]["blocks"]);
            for (page, tests) in [(&pair[0], true), (&pair[1], page_tests(&pair[1]))] {
                if let Some(why) = whole(g, page, tests) {
                    faults.push(format!("{name} {view} with{} its tests: {why}", if tests { "" } else { "out" }));
                }
            }
        }
    }
    let shown = faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} faults:\n{shown}", faults.len());
    assert!(differ > 20, "the tests make a difference to {differ} outlines");
}

/// Several blocks set beside one another, from any level, are the outline the engine has of them: each piece of the code stands in the
/// innermost block that names it, so a block asked for beside one that holds it is no part of that one, closed or opened. Asked of the
/// blocks of each place, and of a block beside one that stands in it and beside one that stands in another.
#[test]
fn several_blocks_are_the_outline_the_engine_has_of_them() {
    let ids = |page: &Value| page["place"].as_array().expect("its blocks").iter().filter_map(Value::as_str).map(str::to_string).collect();
    let programs = graphs();
    let views: Vec<Vec<Value>> = programs.iter().map(|(_, g)| places(g).into_iter().map(|(view, _)| view).collect()).collect();
    let asked: Vec<(&Graph, Vec<Value>)> = programs.iter().zip(&views).map(|((_, g), vs)| (g, vs.clone())).collect();
    let mut questions: Vec<(&Graph, Vec<Value>)> = vec![];
    for ((_, g), answers) in programs.iter().zip(drawn(&asked)) {
        let (h, mut sets) = (Hierarchy::of(g), vec![]);
        for page in &answers {
            let held: Vec<String> = ids(page);
            let within = |id: &String| h.inside(id).ok().and_then(|b| b.blocks().last().map(|b| b.holds[0].clone())).filter(|k| k != id);
            sets.push((held.iter().take(6).cloned().collect::<Vec<_>>(), vec![]));
            for (i, id) in held.iter().take(3).enumerate() {
                let Some(k) = within(id) else { continue };
                sets.push((vec![id.clone(), k.clone()], vec![id.clone()]));
                sets.extend(held.get(i + 1).map(|other| (vec![other.clone(), k.clone()], vec![other.clone(), id.clone()])));
            }
        }
        let named = |id: &String| {
            let class = g.node(id).is_some_and(|n| n.kind == NodeKind::Class);
            if class {
                format!("cls:{id}")
            } else {
                id.clone()
            }
        };
        let view = |(ids, open): (Vec<String>, Vec<String>)| {
            let (parts, units): (Vec<&String>, Vec<&String>) = open.iter().partition(|id| id.starts_with("part:"));
            let parts: Vec<&str> = parts.iter().map(|p| &p[5..]).collect();
            [json!({"parts": [], "units": []}), json!({"parts": parts, "units": units})]
                .map(|open| json!({"focus": ids.iter().map(named).collect::<Vec<_>>(), "beside": true, "open": open}))
        };
        questions.push((g, sets.into_iter().filter(|(ids, _)| ids.len() > 1).flat_map(view).collect()));
    }
    let (mut faults, mut beside) = (vec![], 0);
    for (((name, _), (g, views)), answers) in programs.iter().zip(&questions).zip(drawn(&questions)) {
        for (view, page) in views.iter().zip(&answers) {
            beside += usize::from(page["beside"] == json!(true));
            faults.extend(differs(g, page, page_tests(page)).map(|why| format!("{name} {view}: {why}")));
        }
    }
    let shown = faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} faults:\n{shown}", faults.len());
    assert!(beside > 200, "{beside} pictures of blocks beside one another");
}

/// Whether the page took the test code of a place without being asked, as it does where there is no other.
fn page_tests(page: &Value) -> bool {
    page["tests"] == json!(true)
}

/// What is broken between the page's blocks and the whole of the code, `tests` or not, and between them and the engine's.
fn whole(g: &Graph, page: &Value, tests: bool) -> Option<String> {
    if page_tests(page) != tests {
        return Some(format!("the page says of its tests {}", page["tests"]));
    }
    let blocks = page["blocks"].as_object()?;
    let holds = |k: &String| k.split('+').map(str::to_string).collect::<Vec<_>>();
    let stands = |inner: &str, id: &str| match id.strip_suffix('$') {
        Some(own) => own == inner,
        None => inner.strip_prefix(id).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')),
    };
    // of a module that is opened the classes and functions are blocks, each of them, and its own code is one more where it says something
    let ids: BTreeSet<String> = blocks.keys().flat_map(holds).collect();
    let written = |n: &&atlas_engine::Node| matches!(n.kind, NodeKind::Class | NodeKind::Function) && !n.library && n.module != n.id;
    let outermost = |n: &&atlas_engine::Node| n.id.strip_prefix(&format!("{}.", n.module)).is_some_and(|name| !name.contains(['.', ':']));
    let code = |n: &&atlas_engine::Node| tests || !atlas_engine::test_code(n, |id| g.node(id));
    for n in g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library && (tests || !n.test)) {
        let held = ids.iter().filter(|id| g.node(id).is_none_or(|n| n.kind == NodeKind::Module) && stands(&n.id, id)).count();
        let theirs: Vec<&atlas_engine::Node> = g.nodes.iter().filter(|m| m.module == n.id).filter(written).filter(outermost).collect();
        let opened = theirs.iter().filter(|m| ids.contains(&m.id)).count();
        if held > 1 || (held == 0 && opened == 0 && !theirs.is_empty()) {
            return Some(format!("the module {} stands in {held} blocks", n.id));
        }
        if opened > 0 && opened != theirs.iter().copied().filter(code).count() {
            return Some(format!("the module {} is opened into {opened} of {:?}", n.id, theirs.iter().map(|m| &m.id).collect::<Vec<_>>()));
        }
    }
    let test = |id: &String| {
        if let Some(n) = g.node(id).filter(|n| n.kind != NodeKind::Module) {
            return !code(&n);
        }
        let mut theirs = g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library && stands(&n.id, id)).peekable();
        theirs.peek().is_some() && theirs.all(|n| n.test)
    };
    if let Some(k) = blocks.keys().find(|k| !tests && holds(k).iter().all(test)) {
        return Some(format!("{k} is a block of tests"));
    }
    differs(g, page, tests)
}

/// What is broken between a page's blocks and lines and the engine's of those blocks, with the rest around them.
fn differs(g: &Graph, page: &Value, tests: bool) -> Option<String> {
    let blocks = page["blocks"].as_object()?;
    let holds = |k: &String| k.split('+').map(str::to_string).collect::<Vec<_>>();
    let rest = |b: &Value| b["rest"] == json!(true);
    let held = blocks.iter().filter(|(_, b)| !rest(b)).map(|(k, _)| {
        let names = &page["frames"][0]["names"];
        let holds = holds(k);
        Block { name: if holds.len() == 1 { holds[0].clone() } else { names[k].as_str().unwrap_or_default().to_string() }, holds }
    });
    let around = blocks.iter().filter(|(_, b)| rest(b)).flat_map(|(k, _)| holds(k)).collect();
    let (mut ours, lines, ..) = said(&Outline::of(g, &Blocks::new("", held.collect(), around, tests)));
    // the page names the packages of the rest apart from the blocks of the place, the engine from every block that is closed
    if page["frames"].as_array()?.len() > 1 {
        for (k, b) in blocks {
            if let Some(of) = ours.get_mut(k).filter(|of| of["rest"] == b["rest"]) {
                of["packages"] = b["packages"].clone();
            }
        }
    }
    if page["blocks"] != ours {
        let k = blocks.keys().find(|k| blocks.get(*k) != ours.get(*k))?;
        return Some(format!("block `{k}`: the page says {}, the engine {}", blocks[k], json!(ours.get(k))));
    }
    (json!(sorted(page["lines"].as_array()?.clone())) != lines)
        .then(|| format!("lines: the page says {}, the engine {lines}", page["lines"]))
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
