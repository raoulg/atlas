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

use atlas_engine::look::Look;
use atlas_engine::outline::cut::Cut;
use atlas_engine::outline::grouping::Grouping;
use atlas_engine::outline::{Block, Blocks, Hierarchy, Outline, Outlined};
use atlas_engine::parts::analyze_repo;
use atlas_engine::sight::Sight;
use atlas_engine::story::{Start, Starts};
use atlas_engine::{flow, Graph, NodeKind, Options};
use proptest::prelude::*;
use proptest::sample::Index;
use proptest::strategy::ValueTree;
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
        read.push(("made/ends".to_string(), common::ends_alike()));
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

/// `Outline::of` the blocks `asked` as the model says its own: each block by what it holds.
fn said(g: &Graph, asked: &Blocks) -> (Value, Value, Value, Value) {
    let keys: BTreeMap<&str, String> = asked.blocks().iter().chain(asked.rest()).map(|b| (b.name.as_str(), key(b))).collect();
    let o = Outline::of(g, asked);
    let mut data = serde_json::to_value(&o).expect("an outline is data");
    let at = |v: &Value| json!(keys[v.as_str().expect("a name")]);
    let mut blocks = serde_json::Map::new();
    for (b, of) in data["blocks"].as_array_mut().expect("its blocks").iter_mut().zip(&o.blocks) {
        for n in b["interface"].as_array_mut().expect("its interface") {
            for by in n["by"].as_array_mut().expect("who uses it") {
                by["block"] = at(&by["block"]);
            }
            n["by"].as_array_mut().expect("who uses it").sort_by_key(|by| by["block"].as_str().map(str::to_string));
        }
        let k = at(&b["name"]);
        let one = json!({"doc": b.get("doc").cloned().unwrap_or(json!("")), "interface": b["interface"], "open": b["open"],
            "entries": b["entries"], "touches": b["touches"], "rest": b.get("rest").is_some(),
            "packages": of.packages.iter().map(|p| json!({"name": p.name, "holds": p.holds})).collect::<Vec<_>>(),
            "group": of.group, "called": of.called, "without": of.without});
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

/// The blocks of a place, with the rest of the program around them, as `Blocks::new` is given them.
#[derive(Clone)]
struct Place {
    of: String,
    /// The blocks passed through on the way in, after the one that was asked for.
    through: Vec<String>,
    blocks: Vec<Block>,
    rest: Vec<String>,
    tests: bool,
}

/// A block by its whole name, under which `Blocks::new` is given it: the id it holds, or the name of a part or a group.
fn whole_name(b: &Block) -> Block {
    let id = b.holds.first().map_or("", String::as_str);
    let name = b.name.strip_suffix(&format!(" ({id})")).unwrap_or(&b.name);
    let (path, last) = id.strip_suffix('$').map_or((id, Some(name)), |path| (path, name.strip_suffix(" itself")));
    let is_end = last.is_some_and(|last| path.strip_suffix(last).is_some_and(|up| up.is_empty() || up.ends_with('.')));
    Block { name: if b.holds.len() == 1 && is_end { id } else { name }.to_string(), holds: b.holds.clone() }
}

impl Place {
    fn of(level: &Blocks) -> Place {
        let blocks = level.blocks().iter().map(whole_name).collect();
        let through = level.way_in().skip(1).map(str::to_string).collect();
        Place { of: level.of().to_string(), through, blocks, rest: level.rest().map_or(vec![], |r| r.holds.clone()), tests: level.tests() }
    }

    /// The blocks `held` of the block `of` in this place, each by the name `Blocks::new` gives it.
    fn asked(&self, h: &Hierarchy, of: &str, held: &[Block], rest: &[String]) -> Blocks {
        h.blocks(of, held.to_vec(), rest.to_vec(), self.tests)
    }
}

/// The blocks of a picture and the frames they stand in: the place asked of, and each block opened in it.
#[derive(Clone)]
struct Opened {
    place: Place,
    /// The opened blocks by the ids the page has for them.
    open: BTreeMap<String, Inside>,
}

/// A block that is opened: what it holds, the place it opens on, and what groups took from it, as the outline of it says.
#[derive(Clone)]
struct Inside {
    holds: String,
    place: Place,
    without: Value,
}

impl Opened {
    /// The opened block that `b` is, but for those of `within`. A part and the one package it holds hold one thing, and the part is the
    /// one that stands further out.
    fn opened(&self, b: &Block, within: &[&str]) -> Option<(&String, &Vec<Block>)> {
        let is = self.open.iter().filter(|(id, inside)| inside.holds == key(b) && !within.contains(&id.as_str()));
        is.max_by_key(|(id, _)| id.starts_with("part:")).map(|(id, inside)| (id, &inside.place.blocks))
    }

    /// The blocks that are closed: those of the place, each opened one replaced by its own.
    fn closed(&self) -> Vec<Block> {
        let mut out = vec![];
        let mut todo: Vec<(Vec<&str>, &Block)> = self.place.blocks.iter().rev().map(|b| (vec![], b)).collect();
        while let Some((within, b)) = todo.pop() {
            match self.opened(b, &within) {
                Some((id, held)) => {
                    let within: Vec<&str> = within.iter().copied().chain([id.as_str()]).collect();
                    todo.extend(held.iter().rev().map(|b| (within.clone(), b)));
                }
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
    itself(Place::of(&level), id)
}

/// A block `id` that holds nothing but its own code is the one block of its place.
fn itself(mut place: Place, id: &str) -> Place {
    if let [one] = place.blocks.as_mut_slice() {
        if one.holds == [format!("{id}$")] && place.of == id {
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
    let mut out = vec![(json!({}), Place::of(&top))];
    for (i, level) in h.levels().into_iter().enumerate() {
        for b in level.blocks() {
            // a block of no code, a Makefile's targets, stands in no outline
            let code = |id: &String| {
                g.nodes.iter().any(|n| !n.library && (n.module == id.trim_end_matches('$') || n.module.starts_with(&format!("{id}."))))
            };
            if !b.holds.iter().any(code) {
                continue;
            }
            let part = Some(&b.name).filter(|_| several && i == 0);
            let view = part.map_or_else(|| json!({"focus": [b.holds[0]]}), |part| json!({"part": part}));
            out.push((view, inside(&h, &part.map_or_else(|| b.holds[0].clone(), |part| format!("part:{part}")))));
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
fn broken(g: &Graph, h: &Hierarchy, o: &Opened, page: &Value) -> Option<String> {
    // whether test code is in the picture is said by the place that is asked for, and by nothing that is opened or passed through in it
    if page_tests(page) != o.place.tests {
        return Some(format!("the page says of its tests {}, the engine {}", page["tests"], o.place.tests));
    }
    if page["through"] != json!(o.place.through) {
        return Some(format!("on the way in the page passes through {}, the engine through {:?}", page["through"], o.place.through));
    }
    let is_test = |id: &str| g.node(id).is_some_and(|n| n.kind != NodeKind::Module && atlas_engine::test_code(n, |id| g.node(id)));
    if let Some(k) = page["blocks"].as_object()?.keys().find(|k| !o.place.tests && is_test(k)) {
        return Some(format!("{k} is a block of tests"));
    }
    let of = o.place.of.as_str();
    let (mut blocks, lines, ..) = said(g, &o.place.asked(h, of, &o.closed(), &o.place.rest));
    let (closed, between, ..) = said(g, &o.place.asked(h, of, &o.place.blocks, &o.place.rest));
    for (k, rest) in closed.as_object()?.iter().filter(|(_, b)| b["rest"] == json!(true)) {
        blocks[k]["packages"] = rest["packages"].clone();
    }
    // what a closed block is without, it says in the frame it stands in: the own code of a module is one of the blocks of that module there
    let level = |place: &Place| o.place.asked(h, &place.of, &place.blocks, &[]);
    let frames: BTreeMap<&str, _> = o.open.iter().map(|(id, inside)| (id.as_str(), said(g, &level(&inside.place)))).collect();
    for (id, inside) in &o.open {
        for k in inside.place.blocks.iter().filter(|b| o.opened(b, &[id]).is_none()).map(key) {
            blocks[&k]["without"] = frames[id.as_str()].0[&k]["without"].clone();
        }
    }
    if page["blocks"] != blocks {
        let (a, b) = (page["blocks"].as_object()?, blocks.as_object()?);
        let differs = a.keys().chain(b.keys()).find(|k| a.get(*k) != b.get(*k))?;
        let (theirs, ours) = (a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
        if theirs != ours {
            return Some(format!("blocks: the page has {theirs:?}, the engine {ours:?}"));
        }
        let (one, other) = (a[differs].as_object()?, b[differs].as_object()?);
        let what = one.keys().find(|k| one.get(*k) != other.get(*k))?;
        return Some(format!("block `{differs}`: of its {what} the page says {}, the engine {}", one[what], json!(other.get(what))));
    }
    let theirs = json!(sorted(page["lines"].as_array()?.clone()));
    if theirs != lines {
        return Some(format!("lines: the page says {theirs}, the engine {lines}"));
    }
    for frame in page["frames"].as_array()? {
        let id = frame["of"].as_str()?;
        let place = if id.is_empty() { &o.place } else { &o.open.get(id)?.place };
        let held = &place.blocks;
        let opened: BTreeMap<String, String> =
            held.iter().filter_map(|b| Some((key(b), format!("opened {}", o.opened(b, &[id])?.0)))).collect();
        if !id.is_empty() && frame["through"] != json!(place.through) {
            return Some(format!("into `{id}` the page passes through {}, the engine through {:?}", frame["through"], place.through));
        }
        // an opened block says what it is without, as the place it is where it is asked for
        if let Some(inside) = o.open.get(id).filter(|inside| frame["without"] != inside.without) {
            return Some(format!("`{id}` opened is without {}, the engine {}", frame["without"], inside.without));
        }
        let (_, among, layers, cycles) = frames.get(id).cloned().unwrap_or_else(|| said(g, &level(place)));
        // an opened block stands in the order, and at the end of a line, as the closed one it was
        fn renamed(v: &Value, opened: &BTreeMap<String, String>) -> Value {
            match v {
                Value::String(at) => json!(opened.get(at).unwrap_or(at)),
                Value::Array(items) => items.iter().map(|v| renamed(v, opened)).collect(),
                // the words of the thinnest link name code, and no block
                Value::Object(of) => {
                    let of = of.iter().map(|(k, v)| (k.clone(), if k == "telling" { v.clone() } else { renamed(v, opened) }));
                    Value::Object(of.collect())
                }
                v => v.clone(),
            }
        }
        let (layers, cycles) = (renamed(&layers, &opened), renamed(&cycles, &opened));
        // the lines of a frame are those it has with everything in it closed, and the rest stands in the frame of the place alone
        let mut closed: Vec<Value> = if id.is_empty() { &between } else { &among }.as_array()?.clone();
        for l in &mut closed {
            for end in ["from", "to"] {
                l[end] = opened.get(l[end].as_str()?).map_or(l[end].clone(), |name| json!(name));
            }
        }
        let (theirs, closed) = (json!(sorted(frame["lines"].as_array()?.clone())), json!(sorted(closed)));
        if theirs != closed {
            return Some(format!("lines of `{id}`: the page says {theirs}, the engine {closed}"));
        }
        let called = level(place);
        let names: BTreeMap<String, &str> =
            called.blocks().iter().map(|b| (opened.get(&key(b)).cloned().unwrap_or(key(b)), b.name.as_str())).collect();
        if json!(names) != frame["names"] {
            return Some(format!("names in `{id}`: the page says {}, the engine {}", frame["names"], json!(names)));
        }
        if frame["layers"] != layers {
            return Some(format!("layers in `{id}`: the page says {}, the engine {layers}", frame["layers"]));
        }
        if frame["cycles"] != cycles {
            return Some(format!("cycles in `{id}`: the page says {}, the engine {cycles}", frame["cycles"]));
        }
    }
    None
}

/// The blocks of a page's answer that open, by their ids, each with what it holds.
fn opens(answer: &Value) -> Vec<(String, String)> {
    serde_json::from_value(answer["opens"].clone()).expect("what opens")
}

/// The views of a program: the groups of each, where it has some, the view that names its place, and what is opened there.
type Views = Vec<(Option<Value>, Value, Opened)>;

/// What is broken between the page and the engine in the views `asked`, one list for each program, and in those reached from them by
/// opening one block after another, `rounds` in all: each block of the place alone, and then every block, until none is left that
/// opens; with how many views were asked and how many blocks opened.
fn opening(mut asked: Vec<Views>, rounds: usize) -> (Vec<String>, usize, usize) {
    let programs = graphs();
    let (mut faults, mut views, mut opened) = (vec![], 0, 0);
    // each round opens one block more: a view of the first round branches into one for each of its blocks, a later one goes on
    // with its first
    for round in 0..rounds {
        let view = |(groups, place, o): &(Option<Value>, Value, Opened)| match groups {
            Some(groups) => with(&o.view(place), groups),
            None => o.view(place),
        };
        let questions: Vec<(&Graph, Vec<Value>)> =
            programs.iter().zip(&asked).map(|((_, g), views)| (g, views.iter().map(view).collect())).collect();
        let answers = drawn(&questions);
        views += asked.iter().map(Vec::len).sum::<usize>();
        let next: Vec<(Vec<String>, Views)> = of_each(&asked, |i, asks| {
            let (name, g) = &programs[i];
            let (mut faults, mut on) = (vec![], vec![]);
            for (ask, answer) in asks.iter().zip(&answers[i]) {
                let (groups, place, o) = ask;
                let h = groups.as_ref().map_or_else(|| Hierarchy::of(g), |groups| grouped(g, groups).expect("a grouping"));
                if let Some(why) = broken(g, &h, o, answer) {
                    faults.push(format!("{name} {}: {why}", view(ask)));
                    continue;
                }
                // the engine means the group by a name that the code has for an id too
                let names = groups.as_ref().map_or(vec![], names_of);
                let opens = opens(answer).into_iter().filter(|(id, _)| !names.contains(id));
                for (id, holds) in opens.take(if round == 0 { usize::MAX } else { 1 }) {
                    let mut o = o.clone();
                    let taken = groups.as_ref().and_then(|_| Some(json!(Outline::of(g, &h.inside(&id).ok()?).without)));
                    let opened = Inside { holds, place: inside(&h, &id), without: taken.unwrap_or_else(|| json!([])) };
                    o.open.insert(id, opened);
                    on.push((groups.clone(), place.clone(), o));
                }
            }
            (faults, on)
        });
        asked = next
            .into_iter()
            .map(|(broken, on)| {
                faults.extend(broken);
                opened += on.len();
                on
            })
            .collect();
        if asked.iter().all(Vec::is_empty) {
            break;
        }
    }
    (faults, views, opened)
}

/// Asks `law` of each of `items`, several at a time, and gives its answers in their order.
fn of_each<T: Sync, A: Send>(items: &[T], law: impl Fn(usize, &T) -> A + Sync) -> Vec<A> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, A)> = std::thread::scope(|s| {
        let work = || {
            let next = || Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).filter(|i| *i < items.len());
            std::iter::from_fn(next).map(|i| (i, law(i, &items[i]))).collect::<Vec<_>>()
        };
        let threads: Vec<_> = (0..std::thread::available_parallelism().map_or(4, |n| n.get())).map(|_| s.spawn(work)).collect();
        threads.into_iter().flat_map(|t| t.join().expect("asks the law")).collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, answer)| answer).collect()
}

fn none_of(faults: Vec<String>, what: &str) {
    let shown = faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} {what}, {}:\n{shown}", faults.len(), common::drawn_with());
}

/// The page's outline is the engine's, for every place of a program and for every set of open blocks reached from it by opening
/// one block after another.
#[test]
fn the_outline_the_page_draws_is_the_engines() {
    let closed = |(view, place): (Value, Place)| (None, view, Opened { place, open: BTreeMap::new() });
    let (faults, views, opened) = opening(graphs().iter().map(|(_, g)| places(g).into_iter().map(closed).collect()).collect(), 12);
    none_of(faults, &format!("of {views} views broken"));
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
            let of = level.of().to_string();
            let place = Place::of(&level);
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
        let h = Hierarchy::of(g);
        for ((view, place), answer) in views.iter().zip(&answers) {
            faults.extend(broken(g, &h, place, answer).map(|why| format!("{name} {view}: {why}")));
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
    assert!(around > 1, "{around} blocks are no box of the flowchart");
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
/// picture a person comes to by opening the blocks. A picture has a size, also where a group elsewhere has every block of it.
#[test]
fn an_outline_stands_in_its_order_and_opening_a_block_keeps_it() {
    // of one program in four with groups too, another four for another seed
    let nth = (0..4usize).new_tree(&mut common::draws(1, "one in four")).expect("is drawn").current();
    let views = |g: &Graph, of: &[Value]| {
        let grouped = of.iter().flat_map(|groups| some_places(g, groups, 1).into_iter().map(|view| with(&view, groups)));
        places(g).into_iter().map(|(view, _)| view).chain(grouped).collect::<Vec<_>>()
    };
    let programs: Vec<Value> = (graphs().iter().zip(drawn_on("laid out", 1, (0, 0))).enumerate())
        .map(|(i, ((name, g), of))| json!({"name": name, "data": page(g), "views": views(g, if i % 4 == nth { &of } else { &[] })}))
        .collect();
    let answer = node("outlines_laid.mjs", &["../viewer/vendor/elk.bundled.js"], &programs);
    let faults: Vec<&str> = answer["faults"].as_array().expect("what is broken").iter().filter_map(Value::as_str).collect();
    let shown = faults.iter().take(12).copied().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} faults in {} pictures, {}:\n{shown}", faults.len(), answer["laid"], common::drawn_with());
    assert!(answer["opened"].as_u64() > Some(200), "{} blocks opened in {} pictures", answer["opened"], answer["laid"]);
    assert!(answer["beside"].as_u64() > Some(200), "{} sets of blocks beside one another", answer["beside"]);
    assert!(answer["outside"].as_u64() > Some(100), "{} blocks with a group in them", answer["outside"]);
    assert!(answer["emptied"].as_u64() > Some(20), "{} places a group elsewhere has all of", answer["emptied"]);
}

/// What `outlines_held.mjs` found broken of the laws `laws` in the outlines of every program, for the program and each of its
/// folders, closed and with one block after another opened.
fn held(laws: &[&str]) {
    static ANSWER: OnceLock<Value> = OnceLock::new();
    let answer = ANSWER.get_or_init(|| {
        let views = |g: &Graph| places(g).into_iter().map(|(view, _)| view).collect::<Vec<_>>();
        let groupings = |g: &Graph, of: &[Value]| -> Vec<Value> {
            of.iter()
                .map(|groups| json!({"groups": groups, "places": some_places(g, groups, 2)}))
                .filter(|of| of["places"] != json!([]))
                .collect()
        };
        // one drawn, and a module with its own code beside it, two names the flowchart has one box for
        let twice = |g: &Graph| {
            let ids = ids(g);
            let both = ids.iter().map(|id| [id.clone(), format!("{id}$")]).find(|[_, own]| parts(g).len() < 5 && ids.contains(own));
            both.map(|both| json!([{"name": "Twice", "holds": both}]))
        };
        let programs: Vec<Value> = (graphs().iter().zip(drawn_on("held", 1, (0, 0))))
            .map(|((name, g), of)| {
                let of: Vec<Value> = of.into_iter().chain(twice(g)).collect();
                json!({"name": name, "data": page(g), "views": views(g), "groupings": groupings(g, &of)})
            })
            .collect();
        node("outlines_held.mjs", &[], &programs)
    });
    assert!(answer["asked"].as_u64() > Some(500), "{} views asked", answer["asked"]);
    assert!(answer["closed"].as_u64() > Some(200), "{} blocks closed", answer["closed"]);
    let faults: Vec<&str> =
        laws.iter().filter_map(|law| answer["faults"][law].as_array()).flatten().map(|why| why.as_str().expect("a sentence")).collect();
    let shown = faults.iter().take(12).copied().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} faults, {}:\n{shown}", faults.len(), common::drawn_with());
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

/// A line of more uses is thicker, on one scale for a place whatever is opened in it, and a link of a cycle never runs back the way it
/// came; a card stands in the window, beside the
/// picture where there is room; a page with a block opened stands where the names can be read and that block is whole; and one that is
/// pointed at comes into the window by the least move, which is none where it stands whole in it.
#[test]
fn the_measures_of_an_outline_follow_from_what_they_stand_for() {
    held(&["width", "curve", "card", "stand", "after", "sight"]);
}

/// A view has its groups (mathematics.md, "An outline as a picture", groups): its address is read back as it and gives the same picture,
/// a group goes by its name where no code has that for its id, a view with an empty grouping is the one without, each group is told in
/// the row above the picture, and the flowchart of a group is of the code it names and keeps the view.
#[test]
fn a_view_has_the_groups_it_is_drawn_with() {
    held(&["groups"]);
}

/// A group is told from a block of the code in the picture: by what it holds where a block has its purpose. A block says without what it
/// is and where that is now, and no line that ends at a group warns.
#[test]
fn a_group_and_what_it_took_are_marked() {
    held(&["marks"]);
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
/// innermost block that names it, so a block asked for beside one that holds it is no part of that one, closed or opened, and a block of
/// which that leaves nothing is none. Asked of the blocks of each place, and of a block beside one that stands in it and beside one that
/// stands in another, and of a part beside a package of its own; and of the program with a grouping drawn on it, and with all its parts but
/// the first in one group.
#[test]
fn several_blocks_are_the_outline_the_engine_has_of_them() {
    let ids = |page: &Value| page["place"].as_array().expect("its blocks").iter().filter_map(Value::as_str).map(str::to_string).collect();
    let programs = graphs();
    let mut groupings = drawn_on("beside", 1, (0, 0));
    for ((_, g), of) in programs.iter().zip(&mut groupings) {
        let parts: Vec<String> = parts(g).into_iter().map(|part| format!("part:{part}")).collect();
        of.retain(|_| parts.len() < 5);
        of.extend((2..5).contains(&parts.len()).then(|| json!([{"name": "Parts", "holds": parts[1..]}])));
        // and with the package a part has its name from in a group of its own, which leaves the part that name and the group
        let named =
            Cut::of(g).parts.into_iter().find_map(|(part, holds)| holds.into_iter().find(|id| part.strip_prefix("part:") == Some(id)));
        of.extend(named.filter(|_| parts.len() < 5).map(|id| json!([{"name": "Held", "holds": [id]}])));
    }
    let asked: Vec<(&Graph, Vec<Value>)> = programs
        .iter()
        .zip(&groupings)
        .map(|((_, g), of)| {
            let grouped = of.iter().flat_map(|groups| some_places(g, groups, 1).into_iter().map(|view| with(&view, groups)));
            (g, places(g).into_iter().map(|(view, _)| view).chain(grouped).collect())
        })
        .collect();
    let questions: Vec<(&Graph, Vec<Value>)> = programs
        .iter()
        .zip(&asked)
        .zip(drawn(&asked))
        .map(|(((_, g), (_, views)), answers)| {
            (g, views.iter().zip(&answers).flat_map(|(view, page)| beside_one_another(g, view, &ids(page))).collect())
        })
        .collect();
    let (mut faults, mut beside, mut in_groups) = (vec![], 0, 0);
    for (((name, _), (g, views)), answers) in programs.iter().zip(&questions).zip(drawn(&questions)) {
        for (view, page) in views.iter().zip(&answers) {
            beside += usize::from(page["beside"] == json!(true));
            in_groups += usize::from(view["groups"].is_array() && page["frames"].as_array().is_some_and(|frames| frames.len() > 1));
            let h = view.get("groups").map_or_else(|| Hierarchy::of(g), |groups| grouped(g, groups).expect("a grouping"));
            faults.extend(differs(g, &h, page, page_tests(page)).map(|why| format!("{name} {view}: {why}")));
        }
    }
    let shown = faults.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} faults, {}:\n{shown}", faults.len(), common::drawn_with());
    assert!(beside > 200, "{beside} pictures of blocks beside one another");
    assert!(in_groups > 200, "{in_groups} of a grouping with a block opened");
}

/// The views of the blocks `held` of the place `view` asks for beside one another, closed and with the one around another opened: of
/// `held`, of each beside the last that stands in it, and of that beside another.
fn beside_one_another(g: &Graph, view: &Value, held: &Vec<String>) -> Vec<Value> {
    let groups = view.get("groups");
    let h = groups.map_or_else(|| Hierarchy::of(g), |groups| grouped(g, groups).expect("a grouping"));
    let names = groups.map_or(vec![], names_of);
    let within = |id: &String| h.inside(id).ok().and_then(|b| b.blocks().last().map(|b| b.holds[0].clone())).filter(|k| k != id);
    let mut sets = vec![(held.iter().take(6).cloned().collect::<Vec<_>>(), vec![])];
    for (i, id) in held.iter().take(3).enumerate() {
        let Some(k) = within(id) else { continue };
        sets.push((vec![id.clone(), k.clone()], vec![id.clone()]));
        sets.extend(held.get(i + 1).map(|other| (vec![other.clone(), k.clone()], vec![other.clone(), id.clone()])));
    }
    // a part goes by the name one of its packages may have
    if held.iter().all(|id| id.starts_with("part:")) {
        let of = Cut::of(g).parts.into_iter().filter(|(part, _)| held.iter().take(6).any(|id| id == part));
        let named =
            |part: &str, holds: Vec<String>| holds.iter().find(|id| part.strip_prefix("part:") == Some(id)).or(holds.first()).cloned();
        sets.extend(of.filter_map(|(part, holds)| Some((vec![part.clone(), named(&part, holds)?], vec![part]))));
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
        [json!({"parts": [], "units": []}), json!({"parts": parts, "units": units})].map(|open| {
            let view = json!({"focus": ids.iter().map(named).collect::<Vec<_>>(), "beside": true, "open": open});
            groups.map_or(view.clone(), |groups| with(&view, groups))
        })
    };
    // the engine means the group by a name that the code has for an id too
    sets.into_iter().filter(|(ids, _)| ids.len() > 1 && !ids.iter().any(|id| names.contains(id))).flat_map(view).collect()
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
        if held > 1 || (held == 0 && opened == 0 && theirs.iter().any(code)) {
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
    differs(g, &Hierarchy::of(g), page, tests)
}

/// What is broken between a page's blocks and lines and the engine's of those blocks, with the rest around them.
fn differs(g: &Graph, h: &Hierarchy, page: &Value, tests: bool) -> Option<String> {
    let blocks = page["blocks"].as_object()?;
    if blocks.contains_key("") {
        return Some("a block holds nothing".into());
    }
    let holds = |k: &String| k.split('+').map(str::to_string).collect::<Vec<_>>();
    let rest = |b: &Value| b["rest"] == json!(true);
    // each block by the name it has in its frame, which a part keeps where it holds one package
    let names: BTreeMap<&String, &Value> =
        page["frames"].as_array()?.iter().filter_map(|frame| frame["names"].as_object()).flatten().collect();
    let held = blocks.iter().filter(|(_, b)| !rest(b)).map(|(k, _)| {
        let name = names.get(k).and_then(|name| name.as_str()).unwrap_or_default();
        whole_name(&Block { name: name.to_string(), holds: holds(k) })
    });
    let around = blocks.iter().filter(|(_, b)| rest(b)).flat_map(|(k, _)| holds(k)).collect();
    let (mut ours, lines, ..) = said(g, &h.blocks("", held.collect(), around, tests));
    // what a module's own code is without is said by the frame it stands in, which the law of one place holds (`broken`)
    let columns = usize::from(page["beside"] == json!(true));
    let own = page["frames"].as_array()?.iter().skip(columns).flat_map(|frame| frame["names"].as_object().into_iter().flatten());
    for k in own.map(|(k, _)| k).filter(|k| k.ends_with('$') && blocks.contains_key(*k)) {
        ours[k]["without"] = blocks[k]["without"].clone();
    }
    // and what is left of a part beside one of its blocks is without what groups took from the part, which the engine knows as a whole
    let left: Vec<&String> = blocks.iter().filter(|(k, b)| !rest(b) && holds(k).len() > 1).map(|(k, _)| k).collect();
    if !left.is_empty() {
        let top = Outline::of(g, &h.top()).blocks;
        let is_part = |k: &&String, b: &Outlined| !b.rest && holds(k).iter().all(|id| id.starts_with("group:") || b.holds.contains(id));
        for k in left {
            ours[k]["without"] = top.iter().find(|b| is_part(&k, b)).map_or(blocks[k]["without"].clone(), |part| json!(part.without));
        }
    }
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

// ---------- under a grouping ----------

/// The names of the groups that are drawn: words, what a page or a shell would read as something else, and one with a `.` and a `$`.
const NAMES: [&str; 4] = ["Runs", "<b>Scoring</b> & \"more\"", "a.b$", "l'été"];

/// How a piece of the program is named in a grouping: by its id, by an end of that, or something else goes in its place that a program
/// may have or not: a method, a constant, a function written in another, or nothing at all.
#[derive(Clone, Debug)]
enum Said {
    Id,
    End(Index),
    Other(Index),
}

/// A grouping as it is drawn on a program: what is named, anywhere or inside something named before it, how, and in which group; which
/// group is written in which; which stands outside a block that is around something it names, or outside one of any kind, or of none; and
/// whether one goes by the name of a block of the program.
#[derive(Clone, Debug)]
struct Drawn {
    names: Vec<(Index, Option<Index>, Said, usize)>,
    within: Vec<Option<Index>>,
    outside: Vec<Option<(u32, Index)>>,
    called: Option<Index>,
}

/// Of so many names in six by an end of the id, and so many of something else.
fn grouping((ends, others): (u32, u32)) -> impl Strategy<Value = Drawn> {
    let said = prop_oneof![6 => Just(Said::Id), ends => any::<Index>().prop_map(Said::End), others => any::<Index>().prop_map(Said::Other)];
    let names = prop::collection::vec((any::<Index>(), prop::option::of(any::<Index>()), said, 0..NAMES.len()), 1..9);
    let within = prop::collection::vec(prop::option::of(any::<Index>()), NAMES.len());
    let outside = prop::collection::vec(prop::option::weighted(0.3, (0..10u32, any::<Index>())), NAMES.len());
    (names, within, outside, prop::option::of(any::<Index>())).prop_map(|(names, within, outside, called)| Drawn {
        names,
        within,
        outside,
        called,
    })
}

/// The ids an outline of a program gives, at any level.
fn ids(g: &Graph) -> Vec<String> {
    let cut = Cut::of(g);
    let all: BTreeSet<String> =
        cut.top.into_iter().chain(cut.inside.into_iter().flat_map(|(id, held)| held.into_iter().chain([id]))).collect();
    all.into_iter().collect()
}

impl Drawn {
    /// The groups, as a view has them.
    fn on(&self, g: &Graph) -> Value {
        let ids = ids(g);
        let imported = g.edges.iter().filter_map(|e| Some(format!("{}.{}", e.dst, e.via.as_deref()?)));
        let others: Vec<String> = g.nodes.iter().map(|n| n.id.clone()).chain(imported).chain(["no.such".into()]).collect();
        let mut taken: Vec<&String> = vec![];
        let mut holds: Vec<Vec<Value>> = vec![vec![]; NAMES.len()];
        for (id, inside, said, group) in &self.names {
            let around = inside.filter(|_| !taken.is_empty()).map(|i| taken[i.index(taken.len())]);
            let below: Vec<&String> =
                ids.iter().filter(|id| around.is_none_or(|up| id.strip_prefix(up.as_str()).is_some_and(|rest| !rest.is_empty()))).collect();
            let Some(id) = below.get(id.index(below.len().max(1))).filter(|id| !taken.contains(id)) else { continue };
            taken.push(id);
            holds[*group].push(json!(match said {
                Said::Id => id.to_string(),
                Said::End(at) => {
                    let ends: Vec<usize> = id.match_indices('.').map(|(i, _)| i + 1).chain([0]).collect();
                    id[*at.get(&ends)..].to_string()
                }
                Said::Other(at) => at.get(&others).clone(),
            }));
        }
        let name = |i: usize| match self.called {
            Some(at) if i == 0 => at.get(&ids).trim_start_matches("part:").trim_end_matches('$').to_string(),
            _ => NAMES[i].to_string(),
        };
        // what an id stands in by its own words, and the parts
        let around = |holds: &[Value]| -> Vec<String> {
            let id = holds.first().and_then(Value::as_str).unwrap_or_default();
            let ups = id.match_indices(['.', '$']).map(|(i, _)| id[..i].to_string());
            ups.chain(g.parts.iter().map(|p| format!("part:{}", p.id))).collect()
        };
        let mut made: Vec<Value> = (holds.into_iter().enumerate())
            .map(|(i, holds)| {
                let mut group = json!({"name": name(i), "holds": holds});
                let blocks = |kind: &u32| if *kind < 8 { around(group["holds"].as_array().expect("a list")) } else { others.clone() };
                let out = self.outside[i].as_ref().map(|(kind, at)| (blocks(kind), at)).filter(|(of, _)| !of.is_empty());
                if let Some(out) = out.map(|(of, at)| json!(at.get(&of))) {
                    group["outside"] = out;
                }
                group
            })
            .collect();
        // a group is written in one drawn before it, so none in itself
        for i in (1..made.len()).rev() {
            if let Some(at) = self.within[i].map(|at| at.index(i)) {
                let inner = made.remove(i);
                made[at]["holds"].as_array_mut().expect("what it holds").push(inner);
            }
        }
        made.retain(|group| group["holds"] != json!([]));
        json!(made)
    }
}

/// `n` groupings drawn on each program for `what`, its pieces named as `said` has it (`grouping`). A program of a few parts has so many
/// times `n` as the draws are asked; one of many has as many places as some hundred others.
fn drawn_on(what: &str, n: usize, said: (u32, u32)) -> Vec<Vec<Value>> {
    let one = |name: &str, g: &Graph, i: usize| {
        let mut runner = common::draws(1, &format!("{what} {} {i}", name.replace('\\', "/")));
        grouping(said).new_tree(&mut runner).expect("is drawn").current().on(g)
    };
    let times = |g: &Graph| if parts(g).len() < 5 { n * common::times() } else { n };
    graphs().iter().map(|(name, g)| (0..times(g)).map(|i| one(name, g, i)).collect()).collect()
}

/// What the engine makes of the groups of a view: the blocks of the program with them, or its words where it refuses them.
fn grouped<'g>(g: &'g Graph, groups: &Value) -> Result<Hierarchy<'g>, String> {
    Hierarchy::grouped(g, &Grouping::of(groups)?)
}

/// The names of the groups of a view.
fn names_of(groups: &Value) -> Vec<String> {
    let of = |group: &Value| [vec![group["name"].as_str().expect("a name").to_string()], names_of(&group["holds"])].concat();
    groups.as_array().expect("a list").iter().filter(|group| group.is_object()).flat_map(of).collect()
}

/// The view `view` with the groups `groups`.
fn with(view: &Value, groups: &Value) -> Value {
    let mut view = view.clone();
    view["groups"] = groups.clone();
    view
}

/// What has not the form of groups, as an address written by hand may have it: no list, a group with no name, with no list of what it holds
/// or with a member no group has, and in one what is no id and no group.
fn malformed(id: &str) -> [Value; 9] {
    [
        json!({"name": "Runs", "holds": [id]}),
        json!([id]),
        json!([{"holds": [id]}]),
        json!([{"name": " ", "holds": [id]}]),
        json!([{"name": "Runs", "holds": id}]),
        json!([{"name": "Runs", "holds": [id], "why": "they run"}]),
        json!([{"name": "Runs", "holds": [id, 3]}]),
        json!([{"name": "Runs", "holds": [id], "outside": 3}]),
        json!([{"name": "Runs", "holds": [id], "outside": " "}]),
    ]
}

/// The last names that a block of the program shares with one of its test code: one that is named so is the program's.
fn shared_with_tests(g: &Graph) -> Vec<String> {
    let mut by: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    for id in ids(g) {
        let test = g.node(id.trim_end_matches('$')).is_some_and(|n| atlas_engine::test_code(n, |id| g.node(id)));
        by.entry(id.rsplit('.').next().unwrap_or(&id).to_string()).or_default()[usize::from(test)] += 1;
    }
    by.into_iter().filter(|(_, [own, tests])| *own == 1 && *tests > 0).map(|(name, _)| name).collect()
}

/// The page reads a grouping as the engine does (mathematics.md, "Grouping"), whatever stands in it: it refuses what the engine refuses, in
/// the same words but for what has not the form of groups, and draws the code as it is; and of what it draws it says what the engine says of
/// the names that are of no one block and of the groups nothing is left of.
#[test]
fn the_page_reads_a_grouping_as_the_engine_does() {
    let programs = graphs();
    let drawn_groups = drawn_on("read", 6, (3, 3));
    // the same names in two groups, two groups of one name, a group of none, and the name an outline has for the rest
    let wrong = |g: &Graph| {
        let id = &ids(g)[0];
        let group = |name: &str, holds: Value| json!({"name": name, "holds": holds});
        [
            json!([group("Runs", json!([id])), group("Scoring", json!([id]))]),
            json!([group("Runs", json!([id, group("Runs", json!([id]))]))]),
            json!([group("Runs", json!([]))]),
            json!([group("the rest", json!([id]))]),
            json!([group("Runs", json!([group("the rest", json!([id]))]))]),
            json!([group("  Two \n words ", json!([format!(" {id}")]))]),
        ]
        .into_iter()
        .chain(malformed(id))
        .chain(shared_with_tests(g).into_iter().map(|name| json!([group("Runs", json!([name]))])))
        .collect::<Vec<_>>()
    };
    let asked: Vec<(&Graph, Vec<Value>)> = programs
        .iter()
        .zip(&drawn_groups)
        .map(|((_, g), groups)| {
            (g, [json!({})].into_iter().chain(groups.iter().cloned().chain(wrong(g)).map(|of| with(&json!({}), &of))).collect())
        })
        .collect();
    let answers = drawn(&asked);
    let beside =
        ["No block, class or function goes by", " names, is the name of ", "Nothing is left of the group", " is to stand outside `"];
    let (refused, unknown) = (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));
    let faults: Vec<Vec<String>> = of_each(&asked, |i, (g, views)| {
        let mut out = vec![];
        for (view, page) in views.iter().zip(&answers[i]).skip(1) {
            let said: Vec<String> = serde_json::from_value(page["groups"].clone()).expect("what the page says");
            let ours = match grouped(g, &view["groups"]) {
                Err(why) => {
                    refused.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if ["blocks", "lines", "frames"].iter().any(|k| page[k] != answers[i][0][k]) {
                        out.push(format!("{} {view}: it is refused, and the picture is not the code's own", programs[i].0));
                    }
                    if malformed(&ids(g)[0]).contains(&view["groups"]) {
                        if !matches!(said.as_slice(), [one] if one.starts_with("The groups are not drawn. ")) {
                            out.push(format!("{} {view}: the page takes what is no grouping: {said:?}", programs[i].0));
                        }
                        continue;
                    }
                    vec![format!("The groups are not drawn. {why}")]
                }
                Ok(h) => {
                    let text = Outline::of(g, &h.top()).text(&Look::plain());
                    let said = text.lines().filter(|l| beside.iter().any(|words| l.contains(words)));
                    let said: Vec<String> = said.map(str::to_string).collect();
                    unknown.fetch_add(said.len(), std::sync::atomic::Ordering::Relaxed);
                    said
                }
            };
            if said != ours {
                out.push(format!("{} {view}: the page says {said:?}, the engine {ours:?}", programs[i].0));
            }
        }
        out
    });
    none_of(faults.into_iter().flatten().collect(), "groupings read otherwise");
    let (refused, unknown) = (refused.into_inner(), unknown.into_inner());
    assert!(refused > 100 && unknown > 100, "{refused} groupings refused, {unknown} names of no one block");
}

/// The places a program is asked at with the groups of `h` in it, each by its id, none of the whole, and the view that names it: the
/// program, each of its parts, and each block and group in which something may stand. A block of the code whose id is the name of a group is
/// none of them, since the engine means the group by it.
fn grouped_places(g: &Graph, h: &Hierarchy, groups: &Value) -> Vec<(String, Value)> {
    let names = names_of(groups);
    let parts = parts(g).into_iter().map(|part| (format!("part:{part}"), json!({"part": part})));
    let blocks = ids(g).into_iter().filter(|id| !id.starts_with("part:"));
    // a group of nothing the program has is none
    let is_one = |id: &String| h.inside(id).err().is_none_or(|why| why.starts_with("Nothing is left of"));
    let blocks: BTreeSet<String> = blocks.chain(names.iter().map(|name| format!("group:{name}")).filter(is_one)).collect();
    let holds = |id: &&String| g.node(id).is_none_or(|n| n.kind == NodeKind::Module) && !names.contains(id);
    let blocks = blocks.iter().filter(holds);
    [(String::new(), json!({}))].into_iter().chain(parts).chain(blocks.map(|id| (id.clone(), json!({"focus": [id]})))).collect()
}

/// The blocks of the place `id`, or why it is none: groups took all of it, or it is a module's own code, which holds no blocks.
fn blocks_at(h: &Hierarchy, id: &str) -> Result<Blocks, String> {
    if id.is_empty() {
        Ok(h.top())
    } else {
        h.inside(id)
    }
}

/// The program, up to `n` of its groups and `n` of its other places, each by the view that names it; none where the groups are no grouping
/// of it.
fn some_places(g: &Graph, groups: &Value, n: usize) -> Vec<Value> {
    let Ok(h) = grouped(g, groups) else { return vec![] };
    let (of_groups, others): (Vec<_>, Vec<_>) = grouped_places(g, &h, groups).into_iter().partition(|(id, _)| id.starts_with("group:"));
    others.into_iter().take(n + 1).chain(of_groups.into_iter().take(n)).map(|(_, view)| view).collect()
}

/// What is broken between what the page says of the groups beside the blocks of a closed place and what the engine does: what groups took
/// from the place, and which groups stand elsewhere than in the picture, where and why.
fn beside(g: &Graph, asked: &Blocks, page: &Value) -> Option<String> {
    let o = Outline::of(g, asked);
    let without = json!(o.without);
    if page["frames"][0]["without"] != without {
        return Some(format!("the page is without {}, the engine {without}", page["frames"][0]["without"]));
    }
    let told = |name: &Value, why: &Value, at: &Value| {
        let at = if ["there", "test"].iter().any(|w| json!(w) == *why) { at.as_str() } else { None };
        format!("{name} {why} {}", at.unwrap_or_default())
    };
    let ours: BTreeSet<String> =
        o.elsewhere.iter().flat_map(|e| e.groups.iter().map(|n| told(&json!(n), &json!(e.why), &json!(e.at)))).collect();
    let theirs = page["away"].as_array()?.iter().map(|a| told(&a["name"], &a["why"], &a["at"])).collect();
    (ours != theirs).then(|| format!("elsewhere the page has {theirs:?}, the engine {ours:?}"))
}

/// What is broken between the page and the engine under the groupings of each program, at up to `most` of its groups and `most` of its other
/// places, closed and with one block after another opened (`opening`): of the outline, and of what is said of the groups beside it.
fn under_groupings(groupings: &[Vec<Value>], most: usize, rounds: usize) -> (Vec<String>, usize, usize) {
    let asked: Vec<Vec<(Value, String, Value)>> = of_each(groupings, |i, of| {
        let g = &graphs()[i].1;
        let accepted = of.iter().filter_map(|groups| Some((groups, grouped(g, groups).ok()?)));
        let of_each = |(groups, h): (&Value, Hierarchy)| {
            let places = grouped_places(g, &h, groups).into_iter();
            let (of_groups, others): (Vec<_>, Vec<_>) = places.partition(|(id, _)| id.starts_with("group:"));
            let some = others.into_iter().take(most).chain(of_groups.into_iter().take(most));
            some.map(|(id, view)| (groups.clone(), id, view)).collect::<Vec<_>>()
        };
        accepted.flat_map(of_each).collect()
    });
    let views: Vec<(&Graph, Vec<Value>)> =
        graphs().iter().zip(&asked).map(|((_, g), of)| (g, of.iter().map(|(groups, _, view)| with(view, groups)).collect())).collect();
    let answers = drawn(&views);
    let told: Vec<(Vec<String>, Views)> = of_each(&asked, |i, of| {
        let (name, g) = &graphs()[i];
        let (mut faults, mut closed) = (vec![], vec![]);
        for ((groups, id, view), page) in of.iter().zip(&answers[i]) {
            let why = match blocks_at(&grouped(g, groups).expect("a grouping"), id) {
                Ok(asked) => {
                    closed.push((
                        Some(groups.clone()),
                        view.clone(),
                        Opened { place: itself(Place::of(&asked), id), open: BTreeMap::new() },
                    ));
                    beside(g, &asked, page)
                }
                // a block nothing is left of is none, and an outline of it shows none
                Err(why) if why.starts_with("Nothing is left of") => {
                    (page["place"] != json!([])).then(|| format!("nothing is left of it, and the page has {}", page["place"]))
                }
                Err(_) => (page["place"] != json!([id])).then(|| format!("it holds no blocks, and the page has {}", page["place"])),
            };
            faults.extend(why.map(|why| format!("{name} {}: {why}", with(view, groups))));
        }
        (faults, closed)
    });
    let (faults, closed): (Vec<Vec<String>>, Vec<Views>) = told.into_iter().unzip();
    let (broken, views, opened) = opening(closed, rounds);
    (faults.concat().into_iter().chain(broken).collect(), views, opened)
}

/// A package the picture passes through is a place by its name, wherever the groups put the part or the package it stands in: the page shows
/// the blocks the engine has there, or what stands in one that is alone.
#[test]
fn a_package_is_found_by_its_name_in_whatever_group_it_stands() {
    let mut groupings = drawn_on("passed", 4, (3, 0));
    // and each part, and the first block of each, in a group of a group
    for ((_, g), of) in graphs().iter().zip(&mut groupings) {
        let held = Cut::of(g).parts.into_iter().take(3).flat_map(|(part, holds)| [Some(part), holds.into_iter().next()]);
        of.extend(held.flatten().map(|id| json!([{"name": "Out", "holds": [{"name": "In", "holds": [id]}]}])));
    }
    let asked: Vec<Vec<(Value, Vec<String>)>> = of_each(&groupings, |i, of| {
        let g = &graphs()[i].1;
        let known: BTreeSet<String> = ids(g).into_iter().collect();
        let modules = g.nodes.iter().filter(|n| !n.library && n.kind == NodeKind::Module);
        let passed: BTreeSet<&str> = modules.filter_map(|n| Some(n.id.rsplit_once('.')?.0)).filter(|id| !known.contains(*id)).collect();
        let accepted = of.iter().filter_map(|groups| Some((groups, grouped(g, groups).ok()?)));
        let of_each = |(groups, h): (&Value, Hierarchy)| {
            let names = names_of(groups);
            let places =
                passed.iter().take(4).filter(|id| !names.iter().any(|name| name == **id)).filter_map(|id| Some((id, h.inside(id).ok()?)));
            let blocks = |b: &Blocks, id| itself(Place::of(b), id).blocks.into_iter().flat_map(|b| b.holds).collect::<Vec<_>>();
            places.map(|(id, asked)| (with(&json!({"focus": [id]}), groups), blocks(&asked, id))).collect::<Vec<_>>()
        };
        accepted.flat_map(of_each).collect()
    });
    let views: Vec<(&Graph, Vec<Value>)> =
        graphs().iter().zip(&asked).map(|((_, g), of)| (g, of.iter().map(|(view, _)| view.clone()).collect())).collect();
    let (mut faults, mut met) = (vec![], 0);
    for (((name, _), of), answers) in graphs().iter().zip(&asked).zip(drawn(&views)) {
        for ((view, blocks), page) in of.iter().zip(answers) {
            let shown: BTreeSet<&str> = page["place"].as_array().expect("a place").iter().filter_map(Value::as_str).collect();
            let is_in = |id: &str, block: &String| id == block || id.strip_prefix(block.as_str()).is_some_and(|rest| rest.starts_with('.'));
            let found =
                shown.iter().all(|id| blocks.iter().any(|b| is_in(id, b))) && blocks.iter().all(|b| shown.iter().any(|id| is_in(id, b)));
            if !found {
                faults.push(format!("{name} {view}: the page has {shown:?}, the engine {blocks:?}"));
            }
            met += 1;
        }
    }
    none_of(faults, "packages the page does not find by their names");
    assert!(met > 50, "{met} packages are passed through under a grouping");
}

/// The page's outline under a grouping is the engine's (mathematics.md, "An outline as a picture", groups): for groupings drawn at random,
/// at every place of a program, closed and with one block after another opened, each block, each line, the order in each frame and what is
/// said of the groups are those of the engine.
#[test]
fn the_outline_of_a_grouping_on_the_page_is_the_engines() {
    let mut groupings = drawn_on("outlined", 2, (3, 0));
    // one of a program of many parts, which has as many places as some hundred others
    graphs().iter().zip(&mut groupings).filter(|((_, g), _)| parts(g).len() >= 5).for_each(|(_, of)| of.truncate(1));
    // and in a program of a few parts the first package of each, which leaves the parts without it; and each package's own module alone in a
    // group, which is a way into that module, in a group that takes something it writes
    for ((_, g), of) in graphs().iter().zip(&mut groupings).filter(|((_, g), _)| parts(g).len() < 5) {
        let cut = Cut::of(g);
        let first: Vec<&String> = cut.parts.values().filter_map(|held| held.first()).collect();
        of.extend((!first.is_empty()).then(|| json!([{"name": "Firsts", "holds": first}])));
        let own = cut.inside.iter().filter(|(id, _)| id.ends_with('$'));
        let own = own.filter_map(|(own, held)| Some((own, held.iter().find(|id| *id != own)?)));
        let alone =
            |(i, (own, writes))| json!({"name": format!("Apart {i}"), "holds": [writes, {"name": format!("Alone {i}"), "holds": [own]}]});
        let alone: Vec<Value> = own.enumerate().map(alone).collect();
        of.extend((!alone.is_empty()).then(|| json!(alone)));
        // and parts as all of a group that has another part's name, whole and with one block left, the part's own code where it has any: a part
        // that holds one block is that block on the way in
        let took = |part: &str| -> Vec<&String> {
            let held: Vec<&String> = cut.inside.get(part).into_iter().flatten().collect();
            let own = |id: &&String| id.ends_with('$');
            held.iter().filter(|id| !own(id)).skip(usize::from(!held.iter().any(own))).copied().collect()
        };
        for ((part, holds), (other, others)) in cut.parts.iter().zip(cut.parts.iter().skip(1)).flat_map(|(a, b)| [(a, b), (b, a)]).take(4) {
            let named = |id: &str| json!({"name": other.trim_start_matches("part:"), "holds": [id]});
            let took = took(part);
            // the part, and the first package it holds, which may be all of it
            let left = [part].into_iter().chain(holds).take(2).map(|id| json!([named(id), {"name": "Took", "holds": took}]));
            of.push(json!([named(part)]));
            // and a part of which one group is all that stands in it, which has something of a package that went elsewhere
            let first = holds.first().and_then(|id| Some((id, cut.inside.get(id)?.iter().find(|k| *k != id)?)));
            of.extend(first.map(|(id, one)| json!([{"name": "Alone", "holds": [one], "outside": id}, {"name": "All", "holds": holds.iter().chain(others.first()).collect::<Vec<_>>()}])));
            of.extend(left.filter(|_| !took.is_empty()));
        }
        // and a group called as a block in another package is, by the least of its name: beside that block it stands in the rest
        let last = |id: &str| id.trim_end_matches('$').rsplit('.').next().unwrap_or(id).to_string();
        let mut opens = cut
            .top
            .iter()
            .filter(|id| !id.starts_with("part:"))
            .filter_map(|id| Some((id, cut.inside.get(id)?.iter().find(|k| *k != id)?)));
        let called = opens.next().and_then(|(id, held)| Some((cut.top.iter().find(|other| *other != id)?, last(held))));
        of.extend(called.map(|(other, name)| json!([{"name": name, "holds": [other]}])));
    }
    let (faults, views, opened) = under_groupings(&groupings, usize::MAX, 3);
    none_of(faults, &format!("of {views} views broken"));
    assert!(opened > 1000, "{opened} blocks opened in {views} views");
}

// ---------- the steps a reader takes on the groups ----------

/// The laws of a step that `outlines_steps.mjs` found broken, of steps drawn one after another on every program: from the program and a few
/// of its places, without groups and with some.
fn steps() -> &'static Value {
    static ANSWER: OnceLock<Value> = OnceLock::new();
    ANSWER.get_or_init(|| {
        let views = |g: &Graph, of: &[Value]| {
            let grouped = of.iter().flat_map(|groups| some_places(g, groups, 1).into_iter().map(|view| with(&view, groups)));
            some_places(g, &json!([{"name": "All", "holds": [ids(g)[0]]}]), 1).into_iter().take(2).chain(grouped).collect::<Vec<_>>()
        };
        let programs: Vec<Value> = (graphs().iter().zip(drawn_on("steps", 1, (3, 1))))
            .map(|((name, g), of)| json!({"name": name.replace('\\', "/"), "data": page(g), "views": views(g, &of)}))
            .collect();
        node("outlines_steps.mjs", &[], &programs)
    })
}

fn stepped(laws: &[&str]) {
    let answer = steps();
    let taken = |kind: &str| answer["taken"][kind].as_u64();
    assert!(["one", "into", "out", "apart", "called", "dropped"].iter().all(|kind| taken(kind) > Some(100)), "steps: {}", answer["taken"]);
    assert!(
        ["back", "ground", "beside", "never", "there"].iter().all(|kind| taken(kind) > Some(10)),
        "steps further out: {}",
        answer["taken"]
    );
    let faults: Vec<&str> =
        laws.iter().filter_map(|law| answer["faults"][law].as_array()).flatten().map(|why| why.as_str().expect("a sentence")).collect();
    let shown = faults.iter().take(12).copied().collect::<Vec<_>>().join("\n");
    assert!(faults.is_empty(), "{} faults, {}:\n{shown}", faults.len(), common::drawn_with());
}

/// A step and its undo give back the view as it was, and taken again it gives the view it gave, one after another and with a block opened
/// since, which stays open (mathematics.md, "An outline as a picture", steps).
#[test]
fn a_step_taken_back_gives_the_view_there_was() {
    stepped(&["back"]);
}

/// After a step, taken, taken back or taken again, the box that is lit shows what the step was about, and stands where it stood itself or where
/// what the step was about was shown before.
#[test]
fn a_step_lights_what_it_is_about_where_that_stood() {
    stepped(&["lit"]);
}

/// The row of the groups starts with the way back from the last step and the way to take it again, with how many are left, whatever the folds
/// and the groups in it are; and each group in it says where it stands.
#[test]
fn the_way_back_stands_before_all_a_step_can_change() {
    stepped(&["row"]);
}

/// What a step does is what it says and no more: every piece of the code stands in the groups the step puts it in, with those of the block
/// it moved in, and any other stands where it stood. So does the grouping written by hand, since a group holds what it names.
#[test]
fn a_step_moves_what_it_says_and_nothing_else() {
    stepped(&["moves", "refused"]);
}

/// A group that is taken out of a block stands in what is around that, by its button, dropped on the ground there or written so by hand, and
/// back in it stands where it did (mathematics.md, "Grouping", further out).
#[test]
fn a_group_is_taken_out_of_the_block_it_stands_in() {
    stepped(&["further"]);
}

/// What a gesture makes its button makes, and what the bar offers is what can be done with the blocks that are chosen.
#[test]
fn a_gesture_and_its_button_are_one_step() {
    stepped(&["gesture", "offered", "words"]);
}

/// After a step the view has no group that is gone, what was looked at is in the picture by the group it went into, and what the picture
/// does not show of the step is said.
#[test]
fn a_step_keeps_in_sight_what_it_is_about() {
    stepped(&["seen"]);
}

/// Every step gives a grouping the engine takes, each name of which is the id of one block, and its outline is the one the page draws.
#[test]
fn a_step_gives_a_grouping_the_engine_takes() {
    stepped(&["grouping"]);
    let given: Vec<Vec<Value>> = serde_json::from_value(steps()["given"].clone()).expect("groupings of each program");
    let refused = graphs().iter().zip(&given).flat_map(|((name, g), of)| {
        of.iter().filter_map(move |groups| grouped(g, groups).err().map(|why| format!("{name} {groups}: {why}")))
    });
    none_of(refused.collect(), "groupings refused");
    // of every program the last two, which come of as many steps as were taken
    let last: Vec<Vec<Value>> = given.iter().map(|of| of.iter().rev().take(2).cloned().collect()).collect();
    let (faults, views, opened) = under_groupings(&last, 2, 2);
    none_of(faults, &format!("of {views} views broken"));
    assert!(opened > 200, "{opened} blocks opened in {views} views");
}
