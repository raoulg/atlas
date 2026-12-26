//! What the pair tests share.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use atlas_engine::decide::{prophetize, Prophetized};
use atlas_engine::principles::{check, Finding};
use atlas_engine::revelation::{revelation, Stand};
use atlas_engine::{analyze, flow, Both, EdgeKind, Graph, Options};
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

/// A number of the environment, `or` where it has none.
fn number(name: &str, or: u64) -> u64 {
    std::env::var(name).ok().filter(|n| !n.is_empty()).map_or(or, |n| n.parse().unwrap_or_else(|_| panic!("{name} is a number")))
}

/// How the groupings of `outlines.rs` and `grouping.rs` are drawn, in the names `sample.rs` has: from one seed, so that the suite asks the
/// same each time and turns red for what was changed; and from a fresh one, so many times as often, by the laws every night
/// (`.github/workflows/laws.yml`). A failure names both.
#[allow(dead_code)]
pub fn drawn_with() -> String {
    format!("drawn with ATLAS_SAMPLE_SEED={} ATLAS_SAMPLE_N={}", number("ATLAS_SAMPLE_SEED", 1), times())
}

/// So many times the ordinary draws are asked.
#[allow(dead_code)]
pub fn times() -> usize {
    number("ATLAS_SAMPLE_N", 1) as usize
}

/// What draws `cases` of `what`: a function of the seed and of `what`, so that a draw is the same whatever else is drawn.
#[allow(dead_code)]
pub fn draws(cases: usize, what: &str) -> TestRunner {
    let mut state = what.bytes().fold(number("ATLAS_SAMPLE_SEED", 1), |s, b| (s ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    // splitmix64, as `sample.rs` has it
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)).to_le_bytes()
    };
    let seed: Vec<u8> = (0..4).flat_map(|_| next()).collect();
    let config = Config { cases: cases as u32, failure_persistence: None, ..Config::default() };
    TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::ChaCha, &seed))
}

/// Callers each of whom makes a path whole alone, the disjunction `a ∨ b` as `Touch::by` holds it.
#[allow(dead_code)]
pub fn by<const N: usize>(callers: [&str; N]) -> BTreeSet<Both> {
    callers.into_iter().map(Both::one).collect()
}

/// A pair below `engine/tests/pairs`: the same program once as good practice writes it and once
/// with the usual shortcut.
#[allow(dead_code)]
pub struct Pair {
    pub clean: Graph,
    pub shortcut: Graph,
}

/// The pair at `dir` below `engine/tests/pairs` (`lens/python/club`), both its sides read.
#[allow(dead_code)]
pub fn pair(dir: &str) -> Pair {
    let side = |name: &str| {
        let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs").join(dir).join(name);
        analyze(&at, &Options::default()).unwrap_or_else(|e| panic!("reads {}: {e}", at.display()))
    };
    Pair { clean: side("clean"), shortcut: side("shortcut") }
}

/// The `side` of the pair at `dir` with `files` written over its own, read from a copy of its own.
#[allow(dead_code)]
pub fn pair_with(dir: &str, side: &str, files: &[(&str, String)]) -> Graph {
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let copy = std::env::temp_dir().join(format!("atlas-pair-{}-{nth}", std::process::id())).join(side);
    copy_tree(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs").join(dir).join(side), &copy);
    for (file, text) in files {
        assert!(copy.join(file).is_file(), "{dir}/{side} has a {file}");
        std::fs::write(copy.join(file), text).expect("writes the file");
    }
    let g = analyze(&copy, &Options::default()).expect("reads the copy");
    let _ = std::fs::remove_dir_all(copy.parent().expect("has a parent"));
    g
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("makes the directory");
    for e in std::fs::read_dir(from).expect("reads the directory").flatten() {
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy_tree(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), &dest).expect("copies the file");
        }
    }
}

/// The `clean` side of a prophecy pair, copied to a directory of its own named after `name`, that
/// the caller removes with its parent.
#[allow(dead_code)]
pub fn clean_copy(language: &str, name: &str) -> PathBuf {
    let pair = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/prophecy").join(language).join("clean");
    let copy = std::env::temp_dir().join(format!("atlas-{name}-{language}-{}", std::process::id())).join("clean");
    let _ = std::fs::remove_dir_all(copy.parent().expect("has a parent"));
    copy_tree(&pair, &copy);
    copy
}

/// The `clean` side of a prophecy pair with `addition` appended to its file `file`, as a vision
/// that is decided: what `prophetize` writes, and the revelation of the tree it is written into.
/// The pair itself stays as it is; the tree is a copy.
#[allow(dead_code)]
pub fn decided(language: &str, file: &str, addition: &str, supersedes: &[(&str, &str)]) -> (Prophetized, Vec<Stand>) {
    let pair = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/prophecy").join(language).join("clean");
    let copy = std::env::temp_dir().join(format!("atlas-prophetize-{language}-{}", std::process::id())).join("clean");
    let _ = std::fs::remove_dir_all(copy.parent().expect("has a parent"));
    copy_tree(&pair, &copy);
    let now = std::fs::read_to_string(copy.join(file)).expect("reads the file");
    let vision = BTreeMap::from([(PathBuf::from(file), Some(format!("{now}{addition}")))]);
    let supersedes: BTreeMap<String, String> = supersedes.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    let decided = prophetize(&copy, &vision, &supersedes, &Options::default()).expect("a vision that only adds is decided");
    for (rel, text) in &decided.files {
        std::fs::write(copy.join(rel), text).expect("writes the file");
    }
    let stands = revelation(&analyze(&copy, &Options::default()).expect("reads"));
    let _ = std::fs::remove_dir_all(copy.parent().expect("has a parent"));
    (decided, stands)
}

/// The `clean` side of a prophecy pair with `addition` appended to its file `file`, written to a
/// copy of its own that the caller removes: the copy, and what Atlas reads of it.
#[allow(dead_code)]
pub fn written(language: &str, file: &str, addition: &str) -> (PathBuf, atlas_engine::Graph) {
    let pair = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/prophecy").join(language).join("clean");
    let copy = std::env::temp_dir().join(format!("atlas-sealed-{language}-{}", std::process::id())).join("clean");
    let _ = std::fs::remove_dir_all(copy.parent().expect("has a parent"));
    copy_tree(&pair, &copy);
    let now = std::fs::read_to_string(copy.join(file)).expect("reads the file");
    std::fs::write(copy.join(file), format!("{now}{addition}")).expect("writes the file");
    let g = analyze(&copy, &Options::default()).expect("reads");
    (copy, g)
}

/// Of the function `id`, each parameter by its name, with the types among `types` its reader reads its type as holding
/// and the types the body's own code reads it as: how the tables pair (`tests/pairs/tables`) tells a table from the
/// lists it is cut into.
#[allow(dead_code)]
pub fn held_by_parameters(g: &Graph, id: &str, types: &[&str]) -> Vec<(String, Vec<String>, Vec<String>)> {
    let f = g.node(id).unwrap_or_else(|| panic!("no node {id}"));
    let short = |t: &str| t.rsplit('.').next().unwrap_or(t).to_string();
    f.params
        .iter()
        .filter(|p| !p.receiver)
        .map(|p| {
            let holds = types.iter().filter(|t| p.holds_type(t)).map(|t| t.to_string()).collect();
            let read = f.uses.iter().filter(|u| u.name == p.name && !u.ty.is_empty()).map(|u| short(&u.ty)).collect();
            (p.name.clone(), holds, read)
        })
        .collect()
}

/// The tables pair of `language`: the clean side looks a Plan up in one table by its Mode, which holds Plans; the
/// shortcut cuts the table into a list of modes and a list of plans, two values (#167).
#[allow(dead_code)]
pub fn a_table_is_one_value(language: &str, id: &str) {
    let tables = pair(&format!("tables/{language}"));
    let held = |g: &Graph| -> Vec<(String, Vec<String>, Vec<String>)> { held_by_parameters(g, id, &["Mode", "Plan"]) };
    let s = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(
        held(&tables.clean),
        [("plans".to_string(), s(&["Plan"]), s(&["Plan"])), ("mode".to_string(), s(&["Mode"]), s(&["Mode"]))],
        "the table holds Plans by their Mode: one value"
    );
    assert_eq!(
        held(&tables.shortcut),
        [
            ("modes".to_string(), s(&["Mode"]), s(&[])),
            ("plans".to_string(), s(&["Plan"]), s(&["Plan"])),
            ("mode".to_string(), s(&["Mode"]), s(&[]))
        ],
        "the modes and the plans are two values"
    );
}

/// The choices pair of `language`: what a mode means is one table the module keeps (`PLANS`), which the route's own code looks
/// its mode up in, a value from beyond of the Plans the table holds by their Mode; the shortcut keeps no table and tests the
/// mode in each function that needs it. A body's own code reads the module's table alike in every language (#171): each name
/// the route `id` reads that is none of its parameters, by the type it holds.
#[allow(dead_code)]
pub fn a_module_s_table_is_a_value_the_body_reads(language: &str, id: &str) {
    let choices = pair(&format!("choices/{language}"));
    let modular = |g: &Graph| -> Vec<(String, String)> {
        let f = g.node(id).unwrap_or_else(|| panic!("no node {id}"));
        let declared = |name: &str| f.params.iter().any(|p| p.name == name);
        let short = |t: &str| t.rsplit('.').next().unwrap_or(t).to_string();
        f.uses
            .iter()
            .filter(|u| !u.ty.is_empty() && !u.name.is_empty() && !declared(&u.name))
            .map(|u| (u.name.clone(), short(&u.ty)))
            .collect()
    };
    assert_eq!(modular(&choices.clean), [("PLANS".to_string(), "Plan".to_string())], "the route looks its mode up in the module's table");
    assert!(modular(&choices.shortcut).iter().all(|(n, _)| n != "PLANS"), "the shortcut keeps no table");
}

/// The choices pair of `language`, its functions in the module `module`: `run` hands `report` the settings it is handed
/// through their field `level` and `finished` through `mode` (`report(job, settings.level, finished(job, settings.mode))`).
/// A call is handed the value a projection is of (#121), and the graph keeps the field it reads beside it, the same in every
/// language (#172): which parameter of `report` and `finished` the settings fill, and through which field.
#[allow(dead_code)]
pub fn a_call_names_the_field_a_projection_reads(language: &str, module: &str) {
    let choices = pair(&format!("choices/{language}"));
    let run = choices.clean.node(&format!("{module}.run")).unwrap_or_else(|| panic!("no node {module}.run"));
    let through = |to: &str| -> Vec<(atlas_engine::Slot, String)> {
        let to = format!("{module}.{to}");
        let settings = run.sites.iter().filter(|s| s.to == to).flat_map(|s| &s.hands).filter(|h| h.name == "settings");
        settings.flat_map(|h| h.through.clone()).collect()
    };
    let at = |n: u32, field: &str| vec![(atlas_engine::Slot::At(n), field.to_string())];
    assert_eq!(through("report"), at(1, "level"), "report's level is the settings' level");
    assert_eq!(through("finished"), at(1, "mode"), "finished's mode is the settings' mode");
}

/// The choices pair of `language`, its functions in the module `module`: the shortcut's `Runner.batch` chooses by a field of the
/// instance it runs on (`self.mode == "parallel"`), `retries` by the parameter it is handed whole (`mode == "parallel"`). A
/// condition names the field it tests (`Node::tests`, #184), the same in every language: `mode` of the instance for `batch`,
/// no field for `retries`.
#[allow(dead_code)]
pub fn a_condition_names_the_field_it_tests(language: &str, module: &str) {
    let choices = pair(&format!("choices/{language}"));
    let tests = |id: &str| -> Vec<(String, String)> {
        let n = choices.shortcut.node(&format!("{module}.{id}")).unwrap_or_else(|| panic!("no node {module}.{id}"));
        n.tests.iter().map(|t| (t.on.ty.clone(), t.field.clone())).collect()
    };
    assert_eq!(tests("Runner.batch"), [(format!("{module}.Runner"), "mode".to_string())], "a field of the instance");
    assert_eq!(tests("retries"), [], "a value read whole names no field");
}

/// The projections pair of `language` (`tests/pairs/projections`), its classes in the module `module`: a chart lends another
/// its title and its width, handing each as a field of its own (`other.take(self.title, self.size.width)`), or binding them to
/// names first (`t = self.title; s = self.size; other.take(t, s.width)`). A projection bound to a name first is still the
/// projection (#121, #174): both forms fill `take`'s parameters through the same fields, the name's own after those it is
/// bound to, in every language.
#[allow(dead_code)]
pub fn a_projection_bound_to_a_name_is_still_the_projection(language: &str, module: &str) {
    let projections = pair(&format!("projections/{language}"));
    let through = |g: &Graph| -> Vec<(atlas_engine::Slot, String)> {
        let lend = g.node(&format!("{module}.Chart.lend")).unwrap_or_else(|| panic!("no node {module}.Chart.lend"));
        let take = format!("{module}.Chart.take");
        lend.sites.iter().filter(|s| s.to == take).flat_map(|s| &s.hands).flat_map(|h| h.through.clone()).collect()
    };
    let fields = vec![(atlas_engine::Slot::At(0), "title".to_string()), (atlas_engine::Slot::At(1), "size.width".to_string())];
    assert_eq!(through(&projections.clean), fields, "handed as fields of its own");
    assert_eq!(through(&projections.shortcut), fields, "bound to names first");
}

/// The facts of the finest plan the viewer's model builds of every route of `g`, as `tests/plans.rs` writes them
/// (`tests/plans.mjs`, run in node): with a `budget`, of the plan cut as a large program's is (`ATLAS_FINE_BUDGET`).
#[allow(dead_code)]
pub fn planned(g: &Graph, name: &str, budget: Option<usize>) -> BTreeMap<String, BTreeSet<String>> {
    planned_routes(g, name, budget, &[])
}

/// The facts of the finest plan of each of `routes` (`planned`), any function drawn as a route; every entry of `g` where
/// none is named.
#[allow(dead_code)]
pub fn planned_routes(g: &Graph, name: &str, budget: Option<usize>, routes: &[&str]) -> BTreeMap<String, BTreeSet<String>> {
    let mut data = serde_json::to_value(g).expect("the graph is data");
    data["flow"] = serde_json::to_value(flow::of(g)).expect("the flow is data");
    let file = std::env::temp_dir().join(format!("atlas-planned-{}-{name}-{budget:?}.json", std::process::id()));
    std::fs::write(&file, data.to_string()).expect("writes the data");
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut node = Command::new("node");
    if let Some(b) = budget {
        node.env("ATLAS_FINE_BUDGET", b.to_string());
    }
    let out = node
        .arg(here.join("tests/plans.mjs"))
        .arg(here.join("../viewer/plan.js"))
        .arg(&file)
        .args(routes)
        .output()
        .expect("node runs the viewer's model: the test needs node on the PATH");
    let _ = std::fs::remove_file(&file);
    assert!(out.status.success(), "{name}: the model fails\n{}", String::from_utf8_lossy(&out.stderr));
    let read: BTreeMap<String, serde_json::Value> = serde_json::from_slice(&out.stdout).expect("the model prints JSON");
    read.into_iter()
        .map(|(r, v)| (r, v["facts"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()))
        .collect()
}

/// The ends pair of `language` (`tests/pairs/ends`): a route ends at what it gives its caller, whatever its type (sentence
/// 3; `docs/reference/mathematics.md`, "A route's domain and codomain"). Closed, the route `loudest` gives back the loudest
/// level: a value of no type of the code's, which rests in Memory of the type its signature gives (`number`), and the box
/// of that type is where the route ends, labelled by it, never contracted to a wire whose taker is beyond the plan. A
/// record built from its fields (`Level`, no initializer of its own) is a route whose door is its constructor: it ends at
/// the class it builds. The shortcut prints the loudest level instead of giving it back: its route ends at the screen, and
/// gives its caller no value, and the record is the same record.
#[allow(dead_code)]
pub fn a_route_ends_at_what_it_gives_back(language: &str, number: &str) {
    let p = pair(&format!("ends/{language}"));
    let route = |g: &Graph, name: &str| {
        g.nodes.iter().find(|n| n.entry.is_some() && n.name == name).unwrap_or_else(|| panic!("{language}: no route {name}")).id.clone()
    };
    for (side, g) in [("clean", &p.clean), ("shortcut", &p.shortcut)] {
        let (loudest, level) = (route(g, "loudest"), route(g, "Level"));
        let gives = planned_routes(g, &format!("ends-{language}-{side}"), None, &["--gives", &loudest, &level]);
        let of = |r: &str| gives.get(r).cloned().unwrap_or_default();
        assert_eq!(of(&level), BTreeSet::from(["Level".to_string()]), "{language} {side}: the record's route ends at the record it builds");
        if side == "clean" {
            assert_eq!(of(&loudest), BTreeSet::from([number.to_string()]), "{language}: the route ends at the {number} it gives back");
        } else {
            assert!(!of(&loudest).contains(number), "{language} shortcut: the route gives its caller no {number}");
            assert!(
                of(&loudest).iter().any(|x| x.starts_with("Screen")),
                "{language} shortcut: the route ends at the screen: {:?}",
                of(&loudest)
            );
        }
    }
}

/// The budgets a route is planned at: uncut, and cut as a large program's plan is cut.
#[allow(dead_code)]
pub const BUDGETS: [Option<usize>; 4] = [None, Some(1), Some(2), Some(3)];

/// What the plan of a route takes from beyond it that is none of the route's own parameters (`params`), by type and name:
/// each value a line takes that no occurrence made, so that it has no moment (`docs/reference/mathematics.md`, "One fine
/// plan, every picture its image": a name its function does not declare, a module's constant, is what the module holds).
#[allow(dead_code)]
pub fn from_beyond(facts: &BTreeSet<String>, params: &[String]) -> BTreeSet<String> {
    facts
        .iter()
        .filter_map(|f| f.strip_prefix("line ")?.split(" > ").next())
        .filter(|v| !v.contains('@') && !v.contains(' '))
        .filter(|v| v.split_once('·').is_some_and(|(_, name)| !params.iter().any(|p| p == name.split('#').next().unwrap_or(name))))
        .map(String::from)
        .collect()
}

/// The parameters of the function `id`, by name.
#[allow(dead_code)]
pub fn parameters(g: &Graph, id: &str) -> Vec<String> {
    g.node(id).unwrap_or_else(|| panic!("no node {id}")).params.iter().filter(|p| !p.receiver).map(|p| p.name.clone()).collect()
}

/// What each step of a route's closed picture takes from beyond the route, by the value and the step: the values a line
/// takes that no occurrence made, but the route's own parameters (`from_beyond`), each with the step of the route the line
/// ends in or below (`docs/reference/mathematics.md`, "The closed picture is the pushforward of the fine one").
#[allow(dead_code)]
pub fn taken_from_beyond(facts: &BTreeSet<String>, params: &[String]) -> BTreeSet<(String, String)> {
    let beyond = from_beyond(facts, params);
    facts
        .iter()
        .filter_map(|f| f.strip_prefix("line ")?.split_once(" > "))
        .filter(|(v, _)| beyond.contains(*v))
        .map(|(v, to)| {
            let at = [" reached", " value"].iter().fold(to, |at, channel| at.strip_suffix(channel).unwrap_or(at));
            (v.to_string(), at.split('/').take(2).collect::<Vec<_>>().join("/"))
        })
        .collect()
}

/// The recursion pair of `language` (`tests/pairs/recursion`): `split` takes a node's own items from `items_of` and the rest
/// from `below`, which splits each child in turn, so that `below` calls `split` again, a call into a function the route is
/// already inside; `climb` enters a recursion of three (`deeper`, `rest`, `kids`) at two of its functions. Every value is
/// made by the body that names it: a recursive occurrence stays closed, a step whose body is drawn in the frame it stands in,
/// so it takes only what its call hands it (the child, the floor) and none of the values the body that holds it made by other
/// names (no line from the outer call's `mine` into the inner call), and no value the bodies make comes from beyond the route
/// (#237). The shortcut reads the module's floor (`FLOOR`), which alone comes from beyond. So uncut and at every budget the
/// plan is cut at, in every language; and the cut changes how much of the plan is held, never its picture: each step of the
/// closed route takes from beyond what it takes uncut, also where the function a step beyond the cut calls is on the path of
/// one occurrence of it and not of another (`climb`).
#[allow(dead_code)]
pub fn a_recursive_call_takes_what_its_call_hands_it(language: &str) {
    let p = pair(&format!("recursion/{language}"));
    for (side, g, beyond) in [("clean", &p.clean, vec![]), ("shortcut", &p.shortcut, vec!["Floor·FLOOR".to_string()])] {
        let want: BTreeSet<String> = beyond.into_iter().collect();
        let mut uncut = BTreeMap::new();
        for budget in BUDGETS {
            let at = format!("{language}, budget {budget:?}, {side}");
            let plans = planned(g, &format!("recursion-{language}-{side}"), budget);
            for route in ["tree.split", "tree.climb"] {
                let (facts, params) = (&plans[route], parameters(g, route));
                assert_eq!(from_beyond(facts, &params), want, "{at}: what comes from beyond {route}");
                let taken = taken_from_beyond(facts, &params);
                match budget {
                    None => drop(uncut.insert(route, taken)),
                    Some(_) => assert_eq!(taken, uncut[route], "{at}: what each step of {route} takes from beyond, cut and uncut"),
                }
                for r in facts.iter().filter_map(|f| f.strip_prefix("step ")?.strip_suffix(" recursive")) {
                    // what the call into the function the route is inside hands it, by name: the call in the body of the
                    // step around it, through the choices between them
                    let segs: Vec<&str> = r.split('/').collect();
                    let (callee, caller) = (segs[segs.len() - 1], segs[..segs.len() - 1].iter().rev().find(|s| !s.starts_with('?')));
                    let caller = g.node(&format!("tree.{}", caller.expect("a caller"))).unwrap_or_else(|| panic!("{at}: no caller of {r}"));
                    let handed: BTreeSet<&str> = caller
                        .sites
                        .iter()
                        .filter(|s| s.to == format!("tree.{callee}"))
                        .flat_map(|s| &s.hands)
                        .map(|h| h.name.as_str())
                        .collect();
                    let taken: BTreeSet<&str> = facts
                        .iter()
                        .filter_map(|f| f.strip_prefix("line ")?.strip_suffix(&format!(" > {r} value")))
                        .map(|v| v.split_once('·').map_or(v, |(_, n)| n).split(['@', '#']).next().unwrap_or(v))
                        .collect();
                    assert!(!taken.is_empty() && taken.is_subset(&handed), "{at}: {r} takes {taken:?}, its call hands it {handed:?}");
                }
            }
        }
    }
}

/// The literals pair of `language` (`tests/pairs/literals`): a list gathered by a function the body hands it to (`collect_into`),
/// made empty by a literal in `literal` (`vec![]`, `[]`) and by a call handed nothing in `call` (`Vec::new()`, `list()`, `new
/// Array<Item>()`). The two forms say the same thing, and Atlas draws them alike (CLAUDE.md, "Isomorphic is the same"): the graph
/// says that the body binds the name by a literal (`Node::binds`), the plan holds the value the body made in the route's
/// frame, and the plan of one is the plan of the other once the call that takes nothing and makes the list is contracted into
/// the list it makes (a homotopy, `mathematics.md`, rule 6). Nothing comes from beyond either route. The shortcut seeds the
/// list from the module's (`SEED`), which alone comes from beyond (#237). So in every language, and what comes from beyond
/// also at every budget the plan is cut at.
#[allow(dead_code)]
pub fn a_list_made_by_a_literal_is_made_by_the_body(language: &str, literal: &str, call: &str, constant: &str) {
    let p = pair(&format!("literals/{language}"));
    let binds = |g: &Graph, f: &str| -> Vec<(String, usize)> {
        g.node(&format!("gather.{f}"))
            .unwrap_or_else(|| panic!("no node gather.{f}"))
            .binds
            .iter()
            .map(|b| (b.name.clone(), b.arms.len()))
            .collect()
    };
    assert_eq!(binds(&p.clean, literal), [("items".to_string(), 0)], "{language}: the body binds the list by a literal");
    assert_eq!(binds(&p.clean, call), [], "{language}: a step makes the list");
    assert_eq!(binds(&p.shortcut, constant), [], "{language}: the list is the module's");
    for budget in BUDGETS {
        let at = format!("{language}, budget {budget:?}");
        let clean = planned(&p.clean, &format!("literals-{language}-clean"), budget);
        let (by_literal, by_call) = (&clean[&format!("gather.{literal}")], &clean[&format!("gather.{call}")]);
        assert_eq!(from_beyond(by_literal, &parameters(&p.clean, &format!("gather.{literal}"))), BTreeSet::new(), "{at}: {literal}");
        assert_eq!(from_beyond(by_call, &parameters(&p.clean, &format!("gather.{call}"))), BTreeSet::new(), "{at}: {call}");
        let shortcut = &planned(&p.shortcut, &format!("literals-{language}-shortcut"), budget)[&format!("gather.{constant}")];
        let want: BTreeSet<String> = ["Item·SEED".to_string()].into_iter().collect();
        assert_eq!(from_beyond(shortcut, &parameters(&p.shortcut, &format!("gather.{constant}"))), want, "{at}: {constant}");
        // the call that takes nothing and makes the list, contracted into the list it makes; a cut depends on how many occurrences
        // a plan holds, which the call adds, so the two plans are held to each other uncut
        if budget.is_some() {
            continue;
        }
        let lines_into = |s: &str| by_call.iter().any(|f| f.starts_with("line ") && f.ends_with(&format!(" > {s} value")));
        let makers: Vec<&str> = by_call
            .iter()
            .filter_map(|f| f.strip_prefix("step "))
            .filter(|s| {
                !lines_into(s) && by_call.iter().any(|f| f.starts_with(&format!("line {s} > ")) && f.contains(&format!("·items@{s} ")))
            })
            .collect();
        let [maker] = makers[..] else { panic!("{at}: one call makes the list in {call}: {makers:?}") };
        let contracted: BTreeSet<String> = by_call
            .iter()
            .filter(|f| *f != &format!("step {maker}") && !f.starts_with(&format!("line {maker} > ")))
            .map(|f| f.replace(&format!("@{maker} "), &format!("@{call}/~items ")).replace(call, literal))
            .collect();
        assert_eq!(by_literal, &contracted, "{at}: {literal} draws as {call} does");
    }
}

/// The locals pair of `language` (`tests/pairs/locals`): `pair` binds `both` to a list it writes of what it is handed, an
/// expression no step makes that is no name and no projection of one. A local is bound by the body's own code whatever
/// expression binds it, in every language (CLAUDE.md, "Isomorphic is the same"): the graph says the body binds it
/// (`Node::binds`), and it is never a module's name, so nothing comes from beyond the clean route. The shortcut writes the
/// module's quiet level into the list in place of a second it is handed: that level alone comes from beyond (#318). So at
/// every budget the plan is cut at.
#[allow(dead_code)]
pub fn a_local_is_bound_by_the_bodys_own_code(language: &str, pair_fn: &str) {
    let p = pair(&format!("locals/{language}"));
    for (side, g, beyond) in [("clean", &p.clean, vec![]), ("shortcut", &p.shortcut, vec!["Level·QUIET".to_string()])] {
        let leaf = g.node(&format!("signal.{pair_fn}")).unwrap_or_else(|| panic!("{language} {side}: no node signal.{pair_fn}"));
        let binds: Vec<(&str, usize)> = leaf.binds.iter().map(|b| (b.name.as_str(), b.arms.len())).collect();
        assert_eq!(binds, [("both", 0)], "{language} {side}: the body binds the list by its own code");
        let want: BTreeSet<String> = beyond.into_iter().collect();
        for budget in BUDGETS {
            let plans = planned(g, &format!("locals-{language}-{side}"), budget);
            let route = &plans["signal.paired"];
            assert_eq!(from_beyond(route, &parameters(g, "signal.paired")), want, "{language} {side}, budget {budget:?}: from beyond");
        }
    }
}

/// The parents pair of `language`: `summarise` (`read`) reads the data file `~/data/{name}` and hands its path to `log` (`log`),
/// which writes the log in the directory the file lies in. The clean side takes that directory with the path library
/// (`Path.parent`, `Path::parent`, `path.dirname`), which all go to one function on the graph, and the directory of a path is
/// the path without its last part, also where that part is a value the code does not say: the log rests in the directory the
/// data file is read from (#284). The shortcut cuts the path's text at its last `/`, which no code says is a directory: the log
/// is written, in a directory the code does not name, and never in the data files' directory. So in every language.
///
/// Both sides add to the log (`OpenOptions::new().append(true).create(true).open(..)`, `open(.., "a")`,
/// `appendFileSync`): an append writes what the file holds in each language, and the path its opening call is handed is
/// followed as a write's is (#300). A touch is named by the path its call is handed as the code builds it, so where that
/// path is fully known it names the place itself, never a literal or an expression of the call (#301).
#[allow(dead_code)]
pub fn a_parent_drops_the_last_part_of_a_path(language: &str, read: &str, log: &str) {
    let p = pair(&format!("parents/{language}"));
    // the places a function's touches of a kind reach, each once however many operations reach it (the opening of a
    // file, and what goes through the file)
    let places = |g: &Graph, id: &str, kind: &str| -> Vec<String> {
        let n = g.node(id).unwrap_or_else(|| panic!("{language}: no node {id}"));
        let at: BTreeSet<String> = n.touches.iter().filter(|t| t.kind_name() == kind).map(|t| t.artifact.clone()).collect();
        at.into_iter().collect()
    };
    for (side, g) in [("clean", &p.clean), ("shortcut", &p.shortcut)] {
        let read = places(g, read, "disk_read");
        let [dir] = &read[..] else { panic!("{language} {side}: one directory the data file is read from: {read:?}") };
        assert!(dir.ends_with('/') && dir.len() > 1, "{language} {side}: the data file's name is not said, its directory is: {dir}");
        let written = places(g, log, "disk_write");
        assert_eq!(written.len(), 1, "{language} {side}: the log is one place: {written:?}");
        let beside = written[0].strip_prefix(dir.as_str()).is_some_and(|name| !name.contains('/'));
        assert_eq!(beside, side == "clean", "{language} {side}: the log {written:?} in the data files' directory {dir}");
        let node = g.node(log).unwrap_or_else(|| panic!("{language}: no node {log}"));
        let t = node.touches.iter().find(|t| t.kind_name() == "disk_write").expect("the log is written");
        let op = atlas_engine::effects::fs_op(&t.op);
        assert_eq!(op, atlas_engine::effects::FsOp::Data, "{language} {side}: the append `{}` writes what the log holds", t.op);
        if !t.artifact.contains('{') {
            let named = atlas_engine::paths::place(&vec![atlas_engine::paths::Seg::Lit(t.what.clone())], &t.op);
            assert_eq!(
                named.as_ref(),
                Some(&t.artifact),
                "{language} {side}: the log at a known place is named by it, not by `{}`",
                t.what
            );
        }
        // a route that reaches no caller of the log sees its calls as read: the opening and what goes through the file are
        // one place there too, never one named by what is written (`docs/reference/mathematics.md`, "A door keeps its place")
        let read: BTreeSet<(String, String)> =
            node.instead.iter().filter(|t| t.kind_name() == "disk_write").map(|t| (t.what.clone(), t.artifact.clone())).collect();
        assert!(read.len() <= 1, "{language} {side}: the log as read is one place: {read:?}");
    }
}

/// The closures pair: a function written in a body (a closure, a lambda, a `def` inside a `def`) and called there by the
/// name the body keeps it by is a function, and its parameter is what each call hands it, as a module's function's
/// parameter is what its callers hand it (#239, CLAUDE.md, "Isomorphic is the same"). The clean side reads a project's
/// settings through a function of the module, `text(root, "knot.toml")`; the shortcut writes the same function in the
/// body, `text("knot.toml")`. Each of `functions` reads the same files on both sides: the files the calls name, never a
/// hole named by the parameter.
#[allow(dead_code)]
pub fn a_closures_parameter_is_what_its_calls_hand_it(language: &str, functions: &[&str]) {
    let p = pair(&format!("closures/{language}"));
    // the files a function reads: its own touches, and those it hands a callee the place of
    let read = |g: &Graph, f: &str| -> BTreeSet<String> {
        g.nodes
            .iter()
            .flat_map(|n| n.touches.iter().filter(move |t| n.id == f || t.by.contains(&Both::one(f))))
            .filter(|t| t.kind_name() == "disk_read")
            .map(|t| t.artifact.clone())
            .collect()
    };
    for f in functions {
        let (clean, shortcut) = (read(&p.clean, f), read(&p.shortcut, f));
        assert!(!clean.is_empty() && clean.iter().all(|a| !a.contains("{name}")), "{language}: {f} reads named files: {clean:?}");
        assert_eq!(shortcut, clean, "{language}: {f} reads what a function of the module reads");
    }
}

/// The sockets pair (#302, #323): a connection is a door to the place it is opened at, and keeps that place wherever it
/// is handed (`docs/reference/mathematics.md`, "A door keeps its place"). The client's `main` (in the module `ask`)
/// connects to the greeter's address and hands the connection to `hear`; the server's `served` listens at the address
/// and hands each connection it accepts to the functions of `server`. A client that writes to an address and a server
/// that reads at it meet at one place: every place the server's connections reach is the one the client's do, a place
/// the code names, made whole where each door is opened. Gives that place.
#[allow(dead_code)]
pub fn a_connection_keeps_its_place(language: &str, server: [&str; 2], served: &str, ask: &str) -> BTreeSet<String> {
    let p = pair(&format!("sockets/{language}"));
    let mut places = BTreeSet::new();
    for (side, g) in [("clean", &p.clean), ("shortcut", &p.shortcut)] {
        let net = |f: &str| -> Vec<atlas_engine::Touch> {
            let n = g.node(f).unwrap_or_else(|| panic!("{language}: no node {f}"));
            n.touches.iter().filter(|t| t.kind_name() == "net").cloned().collect()
        };
        let reached = |fs: &[String], opened: &str| -> BTreeSet<String> {
            let at: Vec<atlas_engine::Touch> = fs.iter().flat_map(|f| net(f)).collect();
            assert!(at.iter().all(|t| t.by == by([opened])), "{language} {side}: made whole where the door is opened: {at:#?}");
            at.iter().map(|t| t.artifact.clone()).collect()
        };
        let (main, hear) = (format!("{ask}.main"), format!("{ask}.hear"));
        let server = reached(&server.map(String::from), served);
        let client = reached(&[hear], &main);
        assert_eq!(server, client, "{language} {side}: the two ends of a connection meet at one place");
        assert!(client.len() == 1 && !client.contains(""), "{language} {side}: the place is one the code names: {client:?}");
        let connected: BTreeSet<String> = net(&main).iter().map(|t| t.artifact.clone()).collect();
        assert_eq!(connected, client, "{language} {side}: a connection handed on reaches the place it is opened at");
        places.extend(client);
    }
    places
}

/// The ways each of a function's touches of the disk goes and the places they reach, with the functions that make each
/// whole: `(kind, operation, place, by)`, in no order.
#[allow(dead_code)]
pub fn disk(g: &Graph, id: &str) -> Vec<(String, String, String, BTreeSet<Both>)> {
    let n = g.node(id).unwrap_or_else(|| panic!("no node {id}"));
    let mut out: Vec<_> = n
        .touches
        .iter()
        .filter(|t| t.kind_name().starts_with("disk"))
        .map(|t| (t.kind_name().to_string(), t.op.clone(), t.artifact.clone(), t.by.clone()))
        .collect();
    out.sort();
    out
}

/// The handles pair (#323): a file is a door to the place it is opened at, and keeps that place wherever it is handed
/// (`docs/reference/mathematics.md`, "A door keeps its place"), as a socket does. The clean `main` opens the data file
/// and the report and hands each to the function that reads it or writes it; the shortcut's `count` and `emit` open
/// their own. An operation through a file is a touch of its own at the file it was opened at, never folded into the
/// opening: the shortcut's `count` is the clean `main`'s opening and the clean `count`'s read, one place, the same
/// operations. The place is made whole where the file is opened: by `main` on the clean side, which names the files, so
/// `places` asks nothing, and by each function itself on the shortcut, which `places` asks.
#[allow(dead_code)]
pub fn a_file_handed_on_keeps_its_place(language: &str) {
    a_file_handed_on_keeps_its_place_in(language, "tally");
}

/// The handles pair of `language` (`a_file_handed_on_keeps_its_place`), its functions in `module`.
#[allow(dead_code)]
pub fn a_file_handed_on_keeps_its_place_in(language: &str, module: &str) {
    let p = pair(&format!("handles/{language}"));
    let (c, s) = (&p.clean, &p.shortcut);
    let at = |f: &str| format!("{module}.{}", f.trim_start_matches("tally."));
    let places = |g: &Graph| -> Vec<String> {
        atlas_engine::principles::check(g).into_iter().filter(|f| f.principle == "places").map(|f| f.node).collect()
    };
    assert!(places(c).is_empty(), "{language} clean: main names the files: {:?}", places(c));
    assert_eq!(places(s), [at("tally.count"), at("tally.emit")], "{language} shortcut: each function decides its own file");
    let opened = disk(c, &at("tally.main"));
    for (f, kind) in [("tally.count", "disk_read"), ("tally.emit", "disk_write")] {
        let f = &at(f);
        let through = disk(c, f);
        let opening: Vec<_> = opened.iter().filter(|t| t.0 == kind).cloned().collect();
        let [(_, _, file, _)] = &opening[..] else { panic!("{language}: main opens one file to {kind}: {opened:?}") };
        assert!(!file.is_empty(), "{language}: the file main opens is one the code names");
        assert!(!through.is_empty(), "{language} clean: {f} reaches the file it is handed");
        for (k, op, place, made) in &through {
            assert_eq!((k.as_str(), place), (kind, file), "{language} clean: `{op}` in {f} is at the file main opened");
            assert_eq!(
                made,
                &BTreeSet::from([Both::one(&at("tally.main"))]),
                "{language} clean: `{op}` in {f} is made whole where the file is opened"
            );
        }
        // the shortcut opens the file where it goes through it: the same operations at the same place
        let unmade = |ts: Vec<(String, String, String, BTreeSet<Both>)>| -> Vec<(String, String, String)> {
            let mut out: Vec<_> = ts.into_iter().map(|(k, op, place, _)| (k, op, place)).collect();
            out.sort();
            out
        };
        assert_eq!(unmade(disk(s, f)), unmade(opening.into_iter().chain(through).collect()), "{language}: {f} opens what main opened");
    }
}

/// A fact of a route's plan with the route's name written as `R`, in its moments and its occurrences, so that the facts of
/// two routes can be compared: `line Level·first > R/draw value` of `line Level·first > named/draw value`.
#[allow(dead_code)]
pub fn route_renamed(fact: &str, route: &str) -> String {
    let moment = |m: &str| match m.strip_prefix(route) {
        Some("") => "R".to_string(),
        Some(rest) if rest.starts_with('/') => format!("R{rest}"),
        _ => m.to_string(),
    };
    let token = |t: &str| match t.split_once('@') {
        Some((value, m)) => format!("{value}@{}", moment(m)),
        None => moment(t),
    };
    fact.split(' ').map(token).collect::<Vec<_>>().join(" ")
}

/// The lookups pair of `language` (`tests/pairs/lookups`, #346): a lookup the language's library writes as a method or a
/// call (`xs.first()`, `m.get(k)`, `next(iter(xs))`, `d.get(k)`, `xs.at(0)`) is the projection its subscript is (`xs[0]`,
/// `m[k]`, `d[k]`): no step, a part of the collection glued into the call that takes it, so that a name bound to it stands
/// for the collection (`mathematics.md`, "A projection bound to a name first is still the projection"). Each of `twins`
/// writes one lookup once by its subscript and once by its method, and the two are one route: each step of one is handed
/// and gives what the same step of the other does, and the two plans are one, uncut and at every budget the plan is cut at.
/// A list the route changes in place before it looks a part up (`pushed`) holds the value the change gave (#355), and the
/// part looked up is a part of that value in both; a change of the part a route looks up (`added`, `grown`) is the same
/// change in both, which changes the collection as a change to a part changes the whole (#374,
/// `a_change_of_a_part_changes_the_whole`). The clean side looks up in the collections it is handed, so nothing comes
/// from beyond; the shortcut looks up in the collections its module keeps, which come from beyond in both twins, or from
/// the module's place where the route changes them, a write of that place. Where the language writes the two forms on two
/// kinds of collection (TypeScript's record and `Map`), the shortcut's module keeps one table under two names, `tables`
/// (the method's, the subscript's). So in every language.
#[allow(dead_code)]
pub fn a_lookup_is_the_projection_its_subscript_is(language: &str, twins: &[(&str, &str)], tables: &[(&str, &str)]) {
    // a value of the method's twin by the name the subscript's twin gives its table
    let tabled = |x: String| tables.iter().fold(x, |x, (m, s)| x.replace(&format!("·{m}"), &format!("·{s}")));
    let p = pair(&format!("lookups/{language}"));
    for (side, g) in [("clean", &p.clean), ("shortcut", &p.shortcut)] {
        let at = format!("{language} {side}");
        let node = |f: &str| g.node(&format!("signal.{f}")).unwrap_or_else(|| panic!("{at}: no node signal.{f}"));
        let handed = |f: &str| -> Vec<(String, String, BTreeSet<String>, BTreeSet<String>)> {
            let hand = |h: &atlas_engine::Held| tabled(format!("{}·{} {:?} {:?} {}", h.ty, h.name, h.fills, h.through, h.param));
            let site = |s: &atlas_engine::Site| {
                (s.to.clone(), s.op.clone(), s.hands.iter().map(hand).collect(), s.gives.iter().map(hand).collect())
            };
            node(f).sites.iter().map(site).collect()
        };
        for (subscript, method) in twins {
            let steps = handed(subscript);
            // a step that reads what the module keeps, where the route writes it, reads its place (`ROWS.lock()`)
            let place = node(subscript).touches.iter().any(|t| t.kind == atlas_engine::World::Global);
            let values = |(_, _, h, _): &(String, String, BTreeSet<String>, BTreeSet<String>)| !h.is_empty();
            let all = if place { steps.iter().any(values) } else { steps.iter().all(values) };
            assert!(!steps.is_empty() && all, "{at}: {subscript}'s steps are handed values");
            assert_eq!(handed(method), steps, "{at}: each step of {method} is handed and gives what the same step of {subscript} does");
        }
        for budget in BUDGETS {
            let at = format!("{at}, budget {budget:?}");
            let plans = planned(g, &format!("lookups-{language}-{side}"), budget);
            let route = |r: &str| &plans[&format!("signal.{r}")];
            let facts = |r: &str| -> BTreeSet<String> { route(r).iter().map(|f| tabled(route_renamed(f, r))).collect() };
            for (subscript, method) in twins {
                assert_eq!(facts(method), facts(subscript), "{at}: {method}'s plan is {subscript}'s");
                let beyond = from_beyond(route(subscript), &parameters(g, &format!("signal.{subscript}")));
                let place = route(subscript).iter().any(|f| f.starts_with("line Global("));
                match side {
                    "clean" => assert!(beyond.is_empty() && !place, "{at}: {subscript} takes nothing from beyond: {beyond:?}"),
                    _ => assert!(!beyond.is_empty() || place, "{at}: {subscript} looks up in a collection the module keeps"),
                }
            }
        }
    }
}

/// The lookups pair of `language` (`tests/pairs/lookups`, #374): a change of a part a subscript or a lookup picks is a
/// change of the collection it is picked from, also where a name is bound to the part (`row = rows[0];
/// row.append(level)`), as a lens puts the part back into its whole (`mathematics.md`, "Lenses"). Each of `routes`
/// changes the row it picks and then shows the rows: the step that changes the row is handed the rows and what it adds,
/// and gives the rows anew, which the step after it is handed. In the plan, uncut and at every budget, the change takes
/// what the graph hands it, and the step after it takes what the change gave and nothing else. The routes of `kept`
/// change, on the shortcut, rows the module keeps: the change is a write of the module's value, which the route's own
/// arrow writes and reads, and the change takes the rows from there or from the step that hands them on (a guard on a
/// `Mutex`); no other route touches a value of the module. So in every language.
#[allow(dead_code)]
pub fn a_change_of_a_part_changes_the_whole(language: &str, routes: &[&str], kept: &[&str]) {
    let p = pair(&format!("lookups/{language}"));
    let named = |hs: &[atlas_engine::Held]| -> BTreeSet<String> { hs.iter().map(|h| h.name.clone()).collect() };
    for (side, g) in [("clean", &p.clean), ("shortcut", &p.shortcut)] {
        let mut steps: BTreeMap<&str, (String, String, BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
        for r in routes {
            let at = format!("{language} {side} {r}");
            let n = g.node(&format!("signal.{r}")).unwrap_or_else(|| panic!("{at}: no node signal.{r}"));
            let changing: Vec<usize> = (0..n.sites.len()).filter(|i| n.sites[*i].changes).collect();
            let [c] = changing[..] else { panic!("{at}: one step changes the row: {:?}", n.sites) };
            let (change, after) =
                (&n.sites[c], n.sites.get(c + 1).unwrap_or_else(|| panic!("{at}: a step shows the rows after the change")));
            let (hands, gives) = (named(&change.hands), named(&change.gives));
            assert!(
                !gives.is_empty() && gives.is_subset(&hands),
                "{at}: `{}` gives anew what it is handed: {hands:?}, {gives:?}",
                change.op
            );
            assert!(hands.len() > gives.len(), "{at}: `{}` is handed what it adds besides the rows: {hands:?}", change.op);
            assert_eq!(named(&after.hands), gives, "{at}: the step after `{}` is handed the rows it gave", change.op);
            let module: BTreeSet<(String, Option<atlas_engine::Dir>)> =
                n.touches.iter().filter(|t| t.kind == atlas_engine::World::Global).map(|t| (t.artifact.clone(), t.dir)).collect();
            match side == "shortcut" && kept.contains(r) {
                true => {
                    let written: BTreeSet<&String> =
                        module.iter().filter(|(_, d)| *d == Some(atlas_engine::Dir::Write)).map(|(a, _)| a).collect();
                    assert_eq!(written.len(), 1, "{at}: the change writes the rows the module keeps: {module:?}");
                    assert!(module.iter().all(|(a, _)| written.contains(a)), "{at}: the route touches the module's rows alone: {module:?}");
                }
                false => assert!(module.is_empty(), "{at}: the route touches no value of the module: {module:?}"),
            }
            let label =
                |s: &atlas_engine::Site| if s.op.is_empty() { s.to.rsplit('.').next().unwrap_or("").to_string() } else { s.op.clone() };
            let adds: BTreeSet<String> = hands.difference(&gives).cloned().collect();
            steps.insert(r, (format!("{r}/{}", label(change)), format!("{r}/{}", label(after)), hands, adds));
        }
        for budget in BUDGETS {
            let plans = planned(g, &format!("parts-{language}-{side}"), budget);
            for r in routes {
                let at = format!("{language} {side} {r}, budget {budget:?}");
                let facts = &plans[&format!("signal.{r}")];
                let (changing, showing, hands, adds) = &steps[r];
                let into = |to: &str| -> BTreeSet<String> {
                    let end = format!(" > {to} value");
                    facts.iter().filter_map(|f| f.strip_prefix("line ")?.strip_suffix(&end)).map(String::from).collect()
                };
                let out = |from: &str| -> BTreeSet<String> {
                    let start = format!("{from} > ");
                    facts
                        .iter()
                        .filter_map(|f| f.strip_prefix("line ")?.strip_prefix(&start)?.strip_suffix(" value"))
                        .map(String::from)
                        .collect()
                };
                // a value of the plan by the name it holds: `rows` of `Level·rows@grown/~rows`
                let name = |v: &String| v.split('@').next().and_then(|t| t.rsplit('·').next()).unwrap_or("").to_string();
                let taken: BTreeSet<String> = into(changing).iter().map(name).collect();
                // the module's rows come in at the route's own arrow, from the module's place, unless a step hands them on
                match side == "shortcut" && kept.contains(r) {
                    true => assert!(
                        adds.is_subset(&taken) && taken.is_subset(hands),
                        "{at}: {changing} takes what it adds, and nothing it is not handed: {facts:#?}"
                    ),
                    false => assert_eq!(&taken, hands, "{at}: {changing} takes what it is handed: {facts:#?}"),
                }
                let made = out(changing);
                assert!(
                    !made.is_empty() && made.iter().all(|v| v.ends_with(&format!("@{changing}"))),
                    "{at}: {changing} gives the rows anew: {made:?}"
                );
                assert_eq!(into(showing), made, "{at}: {showing} takes the rows {changing} gave");
                let module = facts.iter().any(|f| f.contains("Global("));
                let both = facts.iter().any(|f| f.starts_with(&format!("line {r} > Global(")))
                    && facts.iter().any(|f| f.starts_with("line Global("));
                match side == "shortcut" && kept.contains(r) {
                    true => assert!(both, "{at}: the route's own arrow writes and reads the module's rows: {facts:#?}"),
                    false => assert!(!module, "{at}: no value of the module: {facts:#?}"),
                }
            }
        }
    }
}

/// The locals pair of `language` (`tests/pairs/locals`), its routes `named` and `written`: `named` binds the gap between two
/// levels and the two side by side to names before it hands each to a step (`gap = first.db - second.db; draw(gap)`, `both =
/// [first, second]; show(both)`), and `written` writes each where its step is handed it. What the language's own code
/// computes of names with no call has no moment of its own, and binding it to a name adds no arrow: the name stands for the
/// names it is computed of (#328, `mathematics.md`, "One fine plan"), and is still the body's own (`Node::binds`). So each
/// step of `named` is handed what the same step of `written` is handed, by the same parameters and through the same fields;
/// and in the plan, uncut and at every budget, each step of one route takes what the same step of the other takes. The
/// body's own code reads those names where it reads the name, never where it binds it (#343, `Steps::read_here`): in the
/// plan, uncut and at every budget, the own arrow of one route takes what the other's takes. The shortcut computes both of
/// the module's quiet level in place of the second level it is handed: that level alone comes from beyond, and every step
/// of either route takes it. So in every language.
#[allow(dead_code)]
pub fn a_name_computed_of_names_stands_for_them(language: &str) {
    let p = pair(&format!("locals/{language}"));
    let renamed = route_renamed;
    for (side, g, beyond) in [("clean", &p.clean, vec![]), ("shortcut", &p.shortcut, vec!["Level·QUIET".to_string()])] {
        let at = format!("{language} {side}");
        let node = |f: &str| g.node(&format!("signal.{f}")).unwrap_or_else(|| panic!("{at}: no node signal.{f}"));
        let binds: BTreeSet<(&str, usize)> = node("named").binds.iter().map(|b| (b.name.as_str(), b.arms.len())).collect();
        assert_eq!(binds, BTreeSet::from([("both", 0), ("gap", 0)]), "{at}: the body binds both names by its own code");
        let handed = |f: &str| -> Vec<(String, BTreeSet<String>)> {
            let hand = |h: &atlas_engine::Held| format!("{}·{} {:?} {:?} {}", h.ty, h.name, h.fills, h.through, h.param);
            node(f).sites.iter().map(|s| (s.to.clone(), s.hands.iter().map(hand).collect())).collect()
        };
        let named = handed("named");
        assert!(named.len() == 2 && named.iter().all(|(_, h)| !h.is_empty()), "{at}: each step of named is handed values: {named:?}");
        assert_eq!(named, handed("written"), "{at}: a step handed a name is handed what the value written in its place hands");
        let uses = |f: &str| -> BTreeSet<String> {
            node(f).uses.iter().map(|u| format!("{}·{} {:?} {}", u.ty, u.name, u.arms, u.param)).collect()
        };
        assert_eq!(uses("named"), uses("written"), "{at}: the body reads what the value written in its place reads");
        let want: BTreeSet<String> = beyond.into_iter().collect();
        for budget in BUDGETS {
            let at = format!("{at}, budget {budget:?}");
            let plans = planned(g, &format!("computed-{language}-{side}"), budget);
            let route = |r: &str| &plans[&format!("signal.{r}")];
            // what the steps take, and what the route draws but its own arrow
            let of_steps = |r: &str| -> BTreeSet<String> {
                route(r).iter().filter(|f| !f.ends_with(&format!(" > {r} value"))).map(|f| renamed(f, r)).collect()
            };
            assert_eq!(of_steps("named"), of_steps("written"), "{at}: each step takes what the value written in its place hands");
            // the route's own arrow: what goes into the point on its border
            let own = |r: &str| -> BTreeSet<String> {
                route(r).iter().filter(|f| f.starts_with("line ") && f.ends_with(&format!(" > {r} value"))).map(|f| renamed(f, r)).collect()
            };
            assert!(!own("written").is_empty(), "{at}: written's own arrow takes its parameters");
            assert_eq!(own("named"), own("written"), "{at}: the route's own arrow takes what the value written in its place hands");
            for r in ["named", "written"] {
                let params = parameters(g, &format!("signal.{r}"));
                assert_eq!(from_beyond(route(r), &params), want, "{at}: {r} from beyond");
                let steps: Vec<String> = route(r).iter().filter_map(|f| f.strip_prefix("step ")).map(String::from).collect();
                let taken: BTreeSet<(String, String)> = taken_from_beyond(route(r), &params).into_iter().filter(|(_, s)| s != r).collect();
                let every: BTreeSet<(String, String)> =
                    want.iter().flat_map(|v| steps.iter().map(move |s| (v.clone(), s.clone()))).collect();
                assert_eq!(taken, every, "{at}: {r}'s steps take from beyond");
            }
        }
    }
}

/// The line `line` of a body with the annotation of the local it binds taken out: `both: list[Level] = v` as `both = v`, `let
/// both: Vec<Level> = v` as `let both = v`, `const both: Level[] = v` as `const both = v`. A line that binds no annotated local
/// (a signature, a field, a parameter's default) is kept.
fn unannotated(line: &str) -> String {
    let body = line.trim_start();
    let indent = &line[..line.len() - body.len()];
    let binder = ["let mut ", "let ", "const "].into_iter().find(|b| body.starts_with(b)).unwrap_or("");
    let rest = &body[binder.len()..];
    let name = rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
    let local = !indent.is_empty() && !name.is_empty() && !["def", "fn", "function", "pub", "readonly"].contains(&name);
    match (local, rest[name.len()..].starts_with(": "), rest.find(" = ")) {
        (true, true, Some(eq)) => format!("{indent}{binder}{name}{}", &rest[eq..]),
        _ => line.to_string(),
    }
}

/// An annotation names a type, never a value the body reads (#356): a function's uses are the same with and without the
/// annotations of its locals. Each side of the locals pair of `language` is read as written and read again with every
/// local's annotation taken out (`unannotated`), and every function's `Node::uses` of one reading is the other's.
#[allow(dead_code)]
pub fn an_annotation_is_no_read(language: &str) {
    for side in ["clean", "shortcut"] {
        let at = format!("{language} {side}");
        let pair = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/locals").join(language).join(side);
        let copy = std::env::temp_dir().join(format!("atlas-unannotated-{language}-{side}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&copy);
        copy_tree(&pair, &copy);
        let file = copy.join(match language {
            "python" => "src/signal/__init__.py",
            "rust" => "src/lib.rs",
            _ => "src/index.ts",
        });
        let text = std::fs::read_to_string(&file).expect("reads the source");
        let bare: Vec<String> = text.lines().map(unannotated).collect();
        assert!(text.lines().zip(&bare).any(|(a, b)| a != b), "{at}: the pair annotates a local");
        std::fs::write(&file, bare.join("\n") + "\n").expect("writes the source");
        let annotated = analyze(&pair, &Options::default()).expect("reads the pair");
        let without = analyze(&copy, &Options::default()).expect("reads the copy");
        let _ = std::fs::remove_dir_all(&copy);
        let uses = |g: &Graph| -> BTreeMap<String, Vec<String>> {
            g.nodes
                .iter()
                .filter(|n| !n.uses.is_empty())
                .map(|n| (n.id.clone(), n.uses.iter().map(|u| format!("{}·{} {:?} {}", u.ty, u.name, u.arms, u.param)).collect()))
                .collect()
        };
        let (with, bare) = (uses(&annotated), uses(&without));
        assert!(!with.is_empty(), "{at}: the pair's functions use values");
        assert_eq!(with, bare, "{at}: a function's uses are the same with and without the annotations of its locals");
    }
}

/// The twice pair: a name bound once and used twice is one value (#324). The clean side writes each kind of its stock in a
/// folder named by the kind, in a file named by it (`root / kind / f"{kind}.csv"`, `root.join(kind).join(format!(..))`,
/// `join(root, kind, `${kind}.csv`)`); the shortcut keeps the folders and the files' names in two lists it walks by one index
/// it counts (`FOLDERS[i]`, `NAMES[i]`). Substitution replaces every occurrence of a variable by the same term, so every
/// place the clean side writes names one kind in its folder and in its file, and every kind is written; the shortcut's two
/// lists are two variables, every combination a place, among them a file of one kind in the folder of another. So in every
/// language.
#[allow(dead_code)]
pub fn a_name_bound_once_is_one_value(language: &str, id: &str) {
    let p = pair(&format!("twice/{language}"));
    for (side, g) in [("clean", &p.clean), ("shortcut", &p.shortcut)] {
        let n = g.node(id).unwrap_or_else(|| panic!("{language}: no node {id}"));
        let places: BTreeSet<&str> = n
            .touches
            .iter()
            .filter(|t| t.kind_name() == "disk_write" && t.artifact.ends_with(".csv"))
            .map(|t| t.artifact.as_str())
            .collect();
        // the kind the folder of a place names, and the kind its file names
        let named: BTreeSet<(&str, &str)> = places
            .iter()
            .map(|place| match place.rsplit('/').collect::<Vec<_>>()[..] {
                [file, folder, ..] => (folder, file.trim_end_matches(".csv")),
                _ => panic!("{language} {side}: {place} is a file in a folder"),
            })
            .collect();
        for kind in ["books", "games"] {
            assert!(named.contains(&(kind, kind)), "{language} {side}: {kind} is written in its folder: {places:?}");
        }
        let mixed = named.iter().any(|(folder, file)| folder != file);
        assert_eq!(mixed, side == "shortcut", "{language} {side}: a file of one kind in the folder of another: {places:?}");
    }
}

/// Whether the path `p`, its parts written out, is held by the pattern `pattern`: `*` and a hole hold one part, `**` any
/// number of parts, none as well, and a name itself.
#[allow(dead_code)]
fn holds(pattern: &[&str], p: &[&str]) -> bool {
    match (pattern.first(), p.first()) {
        (Some(&"**"), _) => holds(&pattern[1..], p) || (!p.is_empty() && holds(pattern, &p[1..])),
        (Some(x), Some(y)) if *x == "*" || x.starts_with('{') || x == y => holds(&pattern[1..], &p[1..]),
        (None, None) => true,
        _ => false,
    }
}

/// The trees pair: a recursion that lists a directory and hands each entry below it back to the walk walks the tree, and
/// over the recursion its parameter is the least fixpoint of the extension, `D/**`: through one function that calls itself
/// (#325, `copy_tree`), and through two that call each other in turn, a cycle of the call graph (#345, `mirror` lists a
/// folder and hands each entry to `mirror_entry`, which hands a folder back to `mirror`). The clean side copies every file
/// below `data` to the same place below `backup`, and mirrors every file below `photos` into `archive`, going into each
/// folder it lists; the shortcut copies the files at the top alone, and its `mirror_entry` passes a folder over. `walks`
/// names, for each walk, the function that copies a file and the folders it copies from and to. What `main` makes the
/// clean copy read and write holds a file at every depth below the one folder and below the other, and nothing outside
/// them; the shortcut's holds the top alone. So in every language.
#[allow(dead_code)]
pub fn a_walk_of_a_tree_is_one_place_at_every_depth(language: &str, walks: &[(&str, &str, &str)], main: &str) {
    let p = pair(&format!("trees/{language}"));
    for (side, g) in [("clean", &p.clean), ("shortcut", &p.shortcut)] {
        for (id, from, to) in walks {
            let n = g.node(id).unwrap_or_else(|| panic!("{language}: no node {id}"));
            // the files a copy reads or writes as `main` hands the copy its folders, each alternative a pattern
            let patterns = |kind: &str| -> Vec<&str> {
                n.touches
                    .iter()
                    .filter(|t| t.kind_name() == kind && t.by.contains(&Both::one(main)) && !t.what.ends_with('/'))
                    .flat_map(|t| t.what.split('|'))
                    .collect()
            };
            for (kind, root) in [("disk_read", *from), ("disk_write", *to)] {
                let patterns = patterns(kind);
                let held = |path: &[&str]| patterns.iter().any(|t| holds(&t.split('/').collect::<Vec<_>>(), path));
                for depth in 1..=20 {
                    let file: Vec<&str> = std::iter::once(root).chain(std::iter::repeat_n("sub", depth - 1)).chain(["f.csv"]).collect();
                    assert_eq!(held(&file), side == "clean" || depth == 1, "{language} {side} {id}: {kind} {file:?} by {patterns:?}");
                    let outside: Vec<&str> = ["elsewhere"].into_iter().chain(file[1..].iter().copied()).collect();
                    assert!(!held(&outside), "{language} {side} {id}: {kind} {outside:?}, outside {root}, by {patterns:?}");
                }
            }
        }
    }
}

/// The keys pair of `language`: `main` lists the notes in `notes` and reads each back by its key, where it lies within the
/// folder. The clean side takes the key with the language's own operation (`relative_to`, `strip_prefix`, `path.relative`)
/// and `read` joins it back to the folder: `root.join(note.strip_prefix(root))` is `note` (#352, `mathematics.md`, "Paths as
/// terms"), so what `main` makes `read` read is the notes it listed. The shortcut cuts the key out of the path's text by its
/// length, a value Atlas does not follow, so what it reads is a name of its own below the folder, never the notes it listed.
/// So in every language.
#[allow(dead_code)]
pub fn a_key_joined_back_to_its_root_is_the_note(language: &str) {
    let p = pair(&format!("keys/{language}"));
    for (side, g) in [("clean", &p.clean), ("shortcut", &p.shortcut)] {
        let main = g.node("notes.main").unwrap_or_else(|| panic!("{language} {side}: no node notes.main"));
        let listed: BTreeSet<String> =
            main.touches.iter().filter(|t| t.kind_name() == "disk_read").map(|t| format!("{}*", t.what)).collect();
        assert_eq!(listed, BTreeSet::from(["notes/*".to_string()]), "{language} {side}: what main lists");
        let read = g.node("notes.read").unwrap_or_else(|| panic!("{language} {side}: no node notes.read"));
        let by_main: BTreeSet<String> = read
            .touches
            .iter()
            .filter(|t| t.kind_name() == "disk_read" && t.by.contains(&Both::one("notes.main")))
            .map(|t| t.what.clone())
            .collect();
        assert_eq!(by_main == listed, side == "clean", "{language} {side}: read by main {by_main:?}, listed {listed:?}");
    }
}

/// The locals pair of `language`, its route `gathered`: the clean side writes the two levels out once in the list it shows
/// (`both = [first, second]`), the shortcut writes the first and pushes the second onto the list it named (`both = [first];
/// both.append(second)`, `both.push(second)`). A change in place is the name bound anew by a step (#327: `p.push(x)` is `p =
/// p.join(x)`), a call that changes what it runs on, `T × A → T`: it takes the value the name holds and gives it anew. So a
/// name a step changes in place holds a value of its own and stands for nothing (#355, `mathematics.md`, "One fine plan"):
/// the body's own code makes it where it binds the name, the change is handed that value and never the names the binding
/// computed it of, and each step after the change is handed what the change gave. The clean side's name stands for the two
/// levels (#328). How the body builds the list changes what its steps take, never what crosses the route's border: the
/// route's own arrow takes on the shortcut what it takes on the clean side. So in the graph, and in the plan uncut and at
/// every budget, in every language.
#[allow(dead_code)]
pub fn a_name_changed_in_place_holds_a_value_of_its_own(language: &str) {
    let p = pair(&format!("locals/{language}"));
    let (route, at) = ("gathered", language.to_string());
    let node = |g: &'_ Graph| g.node(&format!("signal.{route}")).unwrap_or_else(|| panic!("{at}: no node signal.{route}")).clone();
    let named = |hs: &[atlas_engine::Held]| -> BTreeSet<String> { hs.iter().map(|h| h.name.clone()).collect() };
    let names = |xs: &[&str]| -> BTreeSet<String> { xs.iter().map(|x| x.to_string()).collect() };
    // the graph: the clean side's step is handed the two levels; the shortcut's change is handed the list's own value and the
    // level it pushes, and gives the list anew, which alone the step after it is handed
    let (clean, shortcut) = (node(&p.clean), node(&p.shortcut));
    let [shown] = &clean.sites[..] else { panic!("{at} clean: one step: {:?}", clean.sites) };
    assert_eq!(named(&shown.hands), names(&["first", "second"]), "{at} clean: the list stands for the two levels");
    let [change, after] = &shortcut.sites[..] else { panic!("{at} shortcut: the change and the step after it: {:?}", shortcut.sites) };
    assert!(change.changes, "{at} shortcut: `{}` changes the list in place", change.op);
    assert_eq!(named(&change.hands), names(&["both", "second"]), "{at} shortcut: the change is handed the list's value");
    assert_eq!(named(&change.gives), names(&["both"]), "{at} shortcut: the change gives the list anew");
    assert_eq!(named(&after.hands), names(&["both"]), "{at} shortcut: the step after the change is handed what it gave");
    for (side, n) in [("clean", &clean), ("shortcut", &shortcut)] {
        let binds: BTreeSet<String> = n.binds.iter().map(|b| b.name.clone()).collect();
        assert_eq!(binds, names(&["both"]), "{at} {side}: the body binds the list by its own code");
    }
    for budget in BUDGETS {
        let at = format!("{at}, budget {budget:?}");
        let clean = &planned(&p.clean, &format!("inplace-{language}-clean"), budget)[&format!("signal.{route}")];
        let shortcut = &planned(&p.shortcut, &format!("inplace-{language}-shortcut"), budget)[&format!("signal.{route}")];
        // what goes into a box of the plan, and what comes out of it
        let into = |facts: &BTreeSet<String>, to: &str| -> BTreeSet<String> {
            let end = format!(" > {to} value");
            facts.iter().filter_map(|f| f.strip_prefix("line ")?.strip_suffix(&end)).map(String::from).collect()
        };
        let out = |facts: &BTreeSet<String>, from: &str| -> BTreeSet<String> {
            let start = format!("{from} > ");
            facts.iter().filter_map(|f| f.strip_prefix("line ")?.strip_prefix(&start)?.strip_suffix(" value")).map(String::from).collect()
        };
        let steps = |facts: &BTreeSet<String>| -> BTreeSet<String> {
            facts.iter().filter_map(|f| f.strip_prefix("step ")).map(String::from).collect()
        };
        let step =
            |s: &atlas_engine::Site| format!("{route}/{}", if s.op.is_empty() { s.to.rsplit('.').next().unwrap_or("") } else { &s.op });
        let (shows, changing, showing) = (step(shown), step(change), step(after));
        assert_eq!(steps(clean), names(&[&shows]), "{at} clean: one step");
        assert_eq!(into(clean, &shows), names(&["Level·first", "Level·second"]), "{at} clean: {shows} takes the two levels");
        assert_eq!(steps(shortcut), names(&[&changing, &showing]), "{at} shortcut: the change and the step after it");
        // the step after the change takes what the change gave: the list's own value, made by the change
        let made = out(shortcut, &changing);
        assert_eq!(made, names(&[&format!("Level·both@{changing}")]), "{at} shortcut: the change gives the list anew");
        assert_eq!(into(shortcut, &showing), made, "{at} shortcut: {showing} takes what the change gave");
        // the change takes the list's value, which the body made where it binds the name, no step, and the level it pushes
        let taken = into(shortcut, &changing);
        let bound: Vec<&String> =
            taken.iter().filter(|v| v.split_once('@').is_some_and(|(v, m)| v == "Level·both" && !steps(shortcut).contains(m))).collect();
        assert_eq!(bound.len(), 1, "{at} shortcut: the change takes the value the body binds the list to: {taken:?}");
        assert_eq!(taken, names(&[bound[0], "Level·second"]), "{at} shortcut: the change takes the list and the level it pushes");
        // the list stands for nothing: no step takes the level the binding computed it of
        for s in steps(shortcut) {
            assert!(!into(shortcut, &s).contains("Level·first"), "{at} shortcut: {s} takes the level the list was bound to");
        }
        // the route's border: its own arrow takes what it takes on the clean side
        assert_eq!(into(shortcut, route), into(clean, route), "{at}: the route's own arrow takes what the clean side's takes");
    }
}

/// The locals pair's shortcut in `language`: a function of the program's that changes what it is handed (`add`, in Rust
/// handed it as `&mut`) changes it in place as a method that changes what it runs on does (#355). `lent` hands the list to
/// `add`, which pushes the level onto it; `gathered` pushes it itself (`push`, `append`: `change`). With the function
/// closed, the plan cut below its body, the two routes are one plan: the change takes the list's own value and the level,
/// and the step after it takes what the change gave. The list stands for nothing, so no step takes the level it was bound
/// to. So at every budget that cuts the function, in every language.
#[allow(dead_code)]
pub fn a_name_a_function_changes_holds_a_value_of_its_own(language: &str, add: &str, change: &str) {
    let p = pair(&format!("locals/{language}"));
    // a fact of a route with its name written as `R` and its change as `C`
    let renamed = |fact: &str, route: &str, change: &str| fact.replace(&format!("{route}/{change}"), "R/C").replace(route, "R");
    for budget in [Some(1), Some(2)] {
        let plans = planned(&p.shortcut, &format!("inplace-{language}-lent"), budget);
        let route =
            |r: &str, change: &str| -> BTreeSet<String> { plans[&format!("signal.{r}")].iter().map(|f| renamed(f, r, change)).collect() };
        let lent = route("lent", add);
        assert_eq!(lent, route("gathered", change), "{language}, budget {budget:?}: `{add}` changes the list in place");
        assert!(
            !lent.iter().any(|f| f.starts_with("line Level·first > R/")),
            "{language}, budget {budget:?}: the list stands for nothing: {lent:#?}"
        );
    }
}

/// The locals pair in `language`: a choice's value is what its arms make of it (#366). `chosen` gives the first level, and
/// the second beside it where it is loud. The clean side binds the list the choice gives (`if loud { vec![first, second] }
/// else { vec![first] }`), a choice whose arms run no step: the body's own list, in the route's frame, which the step after
/// it takes. The shortcut binds a list of the first and pushes the second onto it in one arm: the change takes the body's
/// own list, which stands in the route's frame and not in the arm's, and makes it anew at the choice's moment, which the
/// step after the choice takes, never the list the change was handed. So in the finest plan and at every budget.
#[allow(dead_code)]
pub fn a_name_changed_in_one_arm_is_the_choices_value(language: &str) {
    let p = pair(&format!("locals/{language}"));
    let (route, at) = ("chosen", language.to_string());
    let node = |g: &'_ Graph| g.node(&format!("signal.{route}")).unwrap_or_else(|| panic!("{at}: no node signal.{route}")).clone();
    let (clean, shortcut) = (node(&p.clean), node(&p.shortcut));
    let [shown] = &clean.sites[..] else { panic!("{at} clean: one step: {:?}", clean.sites) };
    let [change, after] = &shortcut.sites[..] else { panic!("{at} shortcut: the change and the step after it: {:?}", shortcut.sites) };
    assert!(change.changes && !change.arms.is_empty(), "{at} shortcut: `{}` changes the list in one arm", change.op);
    assert!(after.arms.is_empty(), "{at} shortcut: the step after the choice is in no arm");
    let label = |s: &atlas_engine::Site| if s.op.is_empty() { s.to.rsplit('.').next().unwrap_or("").to_string() } else { s.op.clone() };
    let (shows, changing, showing) =
        (format!("{route}/{}", label(shown)), format!("{route}/?1/{}", label(change)), format!("{route}/{}", label(after)));
    let (own, chosen) = (format!("Level·both@{route}/~both"), format!("Level·both@{route}/?1"));
    for budget in BUDGETS {
        let at = format!("{at}, budget {budget:?}");
        let clean = &planned(&p.clean, &format!("arm-{language}-clean"), budget)[&format!("signal.{route}")];
        let shortcut = &planned(&p.shortcut, &format!("arm-{language}-shortcut"), budget)[&format!("signal.{route}")];
        let into = |facts: &BTreeSet<String>, to: &str| -> BTreeSet<String> {
            let end = format!(" > {to} value");
            facts.iter().filter_map(|f| f.strip_prefix("line ")?.strip_suffix(&end)).map(String::from).collect()
        };
        let names = |xs: &[&str]| -> BTreeSet<String> { xs.iter().map(|x| x.to_string()).collect() };
        // the clean side: the body's own choice, no frame, and the list it binds
        assert!(!clean.iter().any(|f| f.starts_with("choice ")), "{at} clean: a choice whose arms run no step has no frame: {clean:#?}");
        assert_eq!(into(clean, &shows), names(&[&own]), "{at} clean: {shows} takes the list the body binds");
        assert!(clean.contains(&format!("home {own} {route}")), "{at} clean: the body's list stands in the route's frame");
        // the shortcut: the change in the arm takes the body's own list and makes it anew at the choice's moment
        assert!(shortcut.contains(&format!("choice {route}/?1")), "{at} shortcut: the choice is a frame of its own: {shortcut:#?}");
        assert_eq!(
            into(shortcut, &changing),
            names(&[&own, "Level·second"]),
            "{at} shortcut: {changing} takes the body's list and the level"
        );
        assert!(
            shortcut.contains(&format!("line {changing} > {chosen} value")),
            "{at} shortcut: {changing} makes the choice's value: {shortcut:#?}"
        );
        assert_eq!(into(shortcut, &showing), names(&[&chosen]), "{at} shortcut: {showing} takes the choice's value");
        assert!(
            shortcut.contains(&format!("home {own} {route}")),
            "{at} shortcut: the body's list stands in the route's frame, not the arm's"
        );
        assert!(shortcut.contains(&format!("home {chosen} {route}")), "{at} shortcut: the choice's value stands in the route's frame");
    }
}

/// The unset pair: the name of a variable of the environment is a term like any other (`docs/reference/mathematics.md`,
/// "Paths as terms"), so a lookup whose name a caller hands is completed through the callers by the substitution that
/// completes a path built from a parameter, never by one of its own. `keep(name, text)` writes to the file the variable
/// `name` names, which it asks `setting(name)` for; `save_report` hands it `"REPORT"` and `save_log` `"LOG"`, and
/// `show_report` reads the report from the file its own lookup names, the name written in it. The lookup commutes with
/// what is handed: what `keep` writes for `save_report` and what `show_report` reads are one place, and what it writes
/// for `save_log` is another; every place `keep` writes is one a caller names. So on both sides, the clean one asking
/// for the variable and the shortcut falling back to the empty path, which names nothing (#248), and in every language.
#[allow(dead_code)]
pub fn a_variable_a_caller_names_is_that_variable(language: &str, keep: &str, save_report: &str, save_log: &str, show_report: &str) {
    let p = pair(&format!("unset/{language}"));
    for (side, g) in [("clean", &p.clean), ("shortcut", &p.shortcut)] {
        // the places a function's touches of one kind reach, with the callers that make each whole
        let touches = |id: &str, kind: &str| -> Vec<(String, BTreeSet<Both>)> {
            let n = g.node(id).unwrap_or_else(|| panic!("{language} {side}: no node {id}"));
            n.touches.iter().filter(|t| t.kind_name() == kind).map(|t| (t.place().id, t.by.clone())).collect()
        };
        let written = touches(keep, "disk_write");
        assert!(
            written.iter().all(|(_, b)| !b.is_empty()),
            "{language} {side}: `{keep}` writes only where a caller names the variable: {written:?}"
        );
        let for_caller =
            |caller: &str| -> BTreeSet<String> { written.iter().filter(|(_, b)| *b == by([caller])).map(|(p, _)| p.clone()).collect() };
        let (report, log) = (for_caller(save_report), for_caller(save_log));
        let read: BTreeSet<String> = touches(show_report, "disk_read").into_iter().map(|(p, _)| p).collect();
        assert_eq!(read.len(), 1, "{language} {side}: `{show_report}` reads one file: {read:?}");
        assert_eq!(report, read, "{language} {side}: what `{keep}` writes for `{save_report}` is what `{show_report}` reads");
        assert_eq!(log.len(), 1, "{language} {side}: `{keep}` writes one file for `{save_log}`: {log:?}");
        assert!(report.is_disjoint(&log), "{language} {side}: two variables are two places: {report:?}, {log:?}");
    }
}

/// A program in `language` that writes a report to `data/reports/report.txt`, the path written in the writer itself
/// (`helpers` none) or through `helpers` functions, each of which hands its parameter to the next and gives back what
/// that gives (every other one through a name it binds first). The program is written to a directory of its own, which
/// the caller removes.
fn factored(language: &str, helpers: Option<usize>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atlas-factored-{language}-{helpers:?}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let step = |k: usize| format!("step{k}");
    let mut files: Vec<(&str, String)> = vec![];
    match language {
        "rust" => {
            let mut code = "use std::path::{Path, PathBuf};\n\n".to_string();
            let place = match helpers {
                None => r#"Path::new("data").join("reports").join("report.txt")"#.to_string(),
                Some(n) => {
                    code += "fn step0(root: &Path) -> PathBuf {\n    root.join(\"reports\").join(\"report.txt\")\n}\n\n";
                    for k in 1..=n {
                        let body =
                            if k % 2 == 1 { format!("let p = {}(root);\n    p", step(k - 1)) } else { format!("{}(root)", step(k - 1)) };
                        code += &format!("fn {}(root: &Path) -> PathBuf {{\n    {body}\n}}\n\n", step(k));
                    }
                    format!(r#"{}(Path::new("data"))"#, step(n))
                }
            };
            code += &format!("pub fn save(text: &str) -> std::io::Result<()> {{\n    std::fs::write({place}, text)\n}}\n");
            files.push(("Cargo.toml", "[package]\nname = \"archive\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n".into()));
            files.push(("src/lib.rs", code));
        }
        "python" => {
            let mut code = "from pathlib import Path\n\n\n".to_string();
            let place = match helpers {
                None => r#"Path("data") / "reports" / "report.txt""#.to_string(),
                Some(n) => {
                    code += "def step0(root: Path) -> Path:\n    return root / \"reports\" / \"report.txt\"\n\n\n";
                    for k in 1..=n {
                        let body = if k % 2 == 1 {
                            format!("p = {}(root)\n    return p", step(k - 1))
                        } else {
                            format!("return {}(root)", step(k - 1))
                        };
                        code += &format!("def {}(root: Path) -> Path:\n    {body}\n\n\n", step(k));
                    }
                    format!(r#"{}(Path("data"))"#, step(n))
                }
            };
            code += &format!("def save(text: str) -> None:\n    with open({place}, \"w\") as out:\n        out.write(text)\n");
            files.push(("pyproject.toml", "[project]\nname = \"archive\"\nversion = \"0.1.0\"\nrequires-python = \">=3.12\"\n".into()));
            files.push(("src/archive/__init__.py", String::new()));
            files.push(("src/archive/report.py", code));
        }
        "typescript" => {
            let mut code = "import { writeFileSync } from \"node:fs\";\nimport { join } from \"node:path\";\n\n".to_string();
            let place = match helpers {
                None => r#"join("data", "reports", "report.txt")"#.to_string(),
                Some(n) => {
                    code += "function step0(root: string): string {\n  return join(root, \"reports\", \"report.txt\");\n}\n\n";
                    for k in 1..=n {
                        let body = if k % 2 == 1 {
                            format!("const p = {}(root);\n  return p;", step(k - 1))
                        } else {
                            format!("return {}(root);", step(k - 1))
                        };
                        code += &format!("function {}(root: string): string {{\n  {body}\n}}\n\n", step(k));
                    }
                    format!(r#"{}("data")"#, step(n))
                }
            };
            code += &format!("export function save(text: string): void {{\n  writeFileSync({place}, text);\n}}\n");
            files.push((
                "package.json",
                "{\n  \"name\": \"archive\",\n  \"version\": \"0.1.0\",\n  \"private\": true,\n  \"type\": \"module\"\n}\n".into(),
            ));
            files.push(("src/index.ts", code));
        }
        _ => panic!("no program written in {language}"),
    }
    for (file, text) in files {
        let at = dir.join(file);
        std::fs::create_dir_all(at.parent().expect("has a parent")).expect("makes the directory");
        std::fs::write(at, text).expect("writes the file");
    }
    dir
}

/// A function's return is a term of its parameters, evaluated once as its summary and written into at each call with
/// what the call hands (`docs/reference/mathematics.md`, "A function's return is its summary"), so how the code is
/// factored does not move a place (#396): the report a function writes through a path it builds in place and the same
/// path built through a chain of helpers, of every length here, are one place, the place the code says.
#[allow(dead_code)]
pub fn a_path_through_helpers_is_the_path_in_place(language: &str) {
    let written = |helpers: Option<usize>| -> BTreeSet<String> {
        let dir = factored(language, helpers);
        let g = analyze(&dir, &Options::default()).unwrap_or_else(|e| panic!("{language}: reads {}: {e}", dir.display()));
        let _ = std::fs::remove_dir_all(&dir);
        g.nodes.iter().flat_map(|n| n.touches.iter()).filter(|t| t.kind_name() == "disk_write").map(|t| t.artifact.clone()).collect()
    };
    let in_place = written(None);
    assert!(
        in_place.iter().any(|p| p.ends_with("data/reports/report.txt")),
        "{language}: the report written in place is at the place the code says: {in_place:?}"
    );
    for helpers in [1, 2, 5, 13, 34] {
        assert_eq!(written(Some(helpers)), in_place, "{language}: the report through {helpers} helpers is the report written in place");
    }
}

/// A sum written in place is its variants (`docs/reference/mathematics.md`, "Coproducts"): what writes it uses them, and
/// nothing of a module that writes the same union elsewhere or gives it a name (#391). The desk pair
/// (`sums/desk/{python,typescript}`) is a shop of three packages. `orders.find` gives `Order | Missing` and the desk's
/// `found` takes it; `billing.pay` gives `Paid | Refused`, which the desk names `Outcome` and `told` takes by that name.
/// On the clean side the desk uses the orders and the billing, and neither uses the desk. The shortcut keeps `Missing`
/// with the desk's words, so what `find` gives is made of a type of the desk's: orders and desk are a cycle through that
/// type, and billing is in none.
#[allow(dead_code)]
pub fn a_union_written_in_place_is_used_as_its_variants(language: &str) {
    let p = pair(&format!("sums/desk/{language}"));
    let sum = |missing: &str| atlas_engine::model::sum::of(&["shop.orders.model.Order".to_string(), missing.to_string()]);
    let (clean, shortcut) = (sum("shop.orders.model.Missing"), sum("shop.desk.words.Missing"));
    let outcome = "shop.desk.counter.Outcome";
    for (g, side, order) in [(&p.clean, "clean", &clean), (&p.shortcut, "shortcut", &shortcut)] {
        let edge = |src: &str, dst: &str, kind: EdgeKind| g.edges.iter().any(|e| e.src == src && e.dst == dst && e.kind == kind);
        for (makes, takes, one) in [("orders.model.find", "found", order.as_str()), ("billing.payment.pay", "told", outcome)] {
            assert!(edge(&format!("shop.{makes}"), one, EdgeKind::Returns), "{language}/{side}: {makes} gives {one}");
            assert!(edge(&format!("shop.desk.counter.{takes}"), one, EdgeKind::Takes), "{language}/{side}: {takes} takes {one}");
        }
    }
    let cycles = |g: &Graph| -> Vec<Finding> { check(g).into_iter().filter(|f| f.principle == "layers").collect() };
    let none = cycles(&p.clean);
    assert!(
        none.is_empty(),
        "{language}/clean: no package uses one that uses it: {:?}",
        none.iter().map(|f| &f.evidence).collect::<Vec<_>>()
    );
    let real = cycles(&p.shortcut);
    let [cycle] = real.as_slice() else { panic!("{language}/shortcut: one cycle: {real:#?}") };
    assert_eq!(cycle.about("block"), ["shop.desk", "shop.orders"], "{language}/shortcut");
    let (from, to) = (cycle.about("from"), cycle.about("to"));
    assert!(from.contains(&"shop.orders.model.find") && to.contains(&"shop.desk.words.Missing"), "{language}/shortcut: {from:?} to {to:?}");
}

/// Code that writes a union in place uses its variants, so built code that writes one with a prophecy in it leans on the
/// prophecy (#391), as code that names the prophecy alone does: `check` asks about that function, which has a line in the
/// code, and the revelation lists it. The addition is written to the clean side of the archive (`prophecy/{language}`),
/// where nothing leans on the `Store` to come.
#[allow(dead_code)]
pub fn a_union_with_a_prophecy_in_it_leans_on_the_prophecy(language: &str, file: &str, addition: &str) {
    let copy = clean_copy(language, "union");
    let now = std::fs::read_to_string(copy.join(file)).expect("reads the file");
    std::fs::write(copy.join(file), format!("{now}{addition}")).expect("writes the file");
    let g = analyze(&copy, &Options::default()).expect("reads");
    let _ = std::fs::remove_dir_all(copy.parent().expect("has a parent"));
    let kept = &g.nodes.iter().find(|n| n.name == "kept").expect("the function is in the graph").id;
    let store = &g.nodes.iter().find(|n| n.name == "Store").expect("the Store is in the graph").id;
    let asked: Vec<Finding> = check(&g).into_iter().filter(|f| f.principle == "prophecy").collect();
    let [leans] = asked.as_slice() else { panic!("{language}: one function leans: {asked:#?}") };
    assert_eq!((&leans.node, leans.about("leans_on")), (kept, vec![store.as_str()]), "{language}");
    assert!(leans.file.ends_with(file) && leans.line > 1, "{language}: {}:{}", leans.file, leans.line);
    let stands = revelation(&g);
    let store = stands.iter().find(|s| s.id == *store).expect("the Store is a prophecy");
    assert_eq!(store.leaned_on_by, [kept.clone()], "{language}");
}

/// Where `place`, a folder or a file below `side`, stands in the flowchart of `g`, the program read there.
#[allow(dead_code)]
pub fn started(g: &Graph, side: &Path, place: &str) -> atlas_engine::story::Start {
    let place = std::fs::canonicalize(side.join(place)).unwrap_or_else(|e| panic!("{place}: {e}"));
    let inside = |f: &str| std::fs::canonicalize(f).is_ok_and(|f| f.starts_with(&place));
    atlas_engine::story::Starts::of(g).flowchart(&inside, place.is_file())
}

/// The folders pair: a shop whose `code` folder holds a package `stock` and a package `sales` with a package `price` in
/// it, and the same shop with every module side by side (`shortcut`). A folder stands in the flowchart as the coarsest blocks that lie
/// wholly inside it (`docs/reference/mathematics.md`, "One fine plan, every picture its image", the focus), here asked of
/// the hierarchy the code has (`flow::units`): no block of the focus holds a module outside the folder, every module in
/// the folder lies in one, and what stands around a block lies partly outside. So a package is one block, its sub-package
/// closed in it, and the folder of the packages is a focus on them. A folder without code is the overview, as one that
/// holds the whole program does: in the shortcut that is every folder with code, since no folder there tells one part of
/// the shop from another.
#[allow(dead_code)]
pub fn a_folder_opens_on_its_coarsest_blocks(language: &str, code: &str) {
    use atlas_engine::story::Start;
    let Pair { clean, shortcut } = pair(&format!("folders/{language}"));
    let at = |side: &str| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/folders").join(language).join(side);
    let units = flow::units(&clean);
    let holds = |u: &str, m: &str| m == u.trim_end_matches('$') || (!u.ends_with('$') && m.starts_with(&format!("{u}.")));
    let packages = ["", "/stock", "/sales", "/sales/price"].map(|p| format!("{code}{p}"));
    for folder in &packages {
        let Start::View(view) = started(&clean, &at("clean"), folder) else { panic!("{language}: {folder} opens on a focus") };
        let place = std::fs::canonicalize(at("clean").join(folder)).unwrap();
        // the modules that define something, each with whether it lies in the folder
        let held: BTreeMap<&str, bool> = clean
            .nodes
            .iter()
            .filter(|n| !n.library && n.kind != atlas_engine::NodeKind::Module && !n.file.is_empty())
            .map(|n| (n.module.as_str(), std::fs::canonicalize(&n.file).is_ok_and(|f| f.starts_with(&place))))
            .collect();
        let of = |u: &str| held.iter().filter(|(m, _)| holds(u, m)).map(|(m, inside)| (*m, *inside)).collect::<Vec<_>>();
        for u in &view.focus {
            assert!(of(u).iter().all(|(_, inside)| *inside), "{language}: {folder}: {u} lies wholly in the folder");
            let around = units.kids.iter().find(|(_, kids)| kids.contains(u));
            if let Some((parent, _)) = around {
                assert!(of(parent).iter().any(|(_, inside)| !inside), "{language}: {folder}: {parent} around {u} lies in it too");
            }
        }
        for (m, _) in held.iter().filter(|(_, inside)| **inside) {
            assert_eq!(view.focus.iter().filter(|u| holds(u, m)).count(), 1, "{language}: {folder}: {m} lies in one of its blocks");
        }
        let whole = folder != code;
        assert_eq!(view.focus.len() == 1, whole, "{language}: {folder}: a package is one block, a folder of packages each of them");
    }
    for (side, g, whole) in [("clean", &clean, "."), ("shortcut", &shortcut, "."), ("shortcut", &shortcut, code)] {
        assert_eq!(started(g, &at(side), "data"), Start::Overview, "{language}: {side}: a folder without code");
        assert_eq!(started(g, &at(side), whole), Start::Overview, "{language}: {side}: {whole} holds all of the program");
    }
}

/// In the flowchart a folder is read as a file is: a package that defines types and no function runs nothing to focus on, and
/// stands as its own box in the overview, as each of its modules does on its own. `at` names the block by a module: every type the place
/// defines lies in it, and nothing the program defines elsewhere does.
#[allow(dead_code)]
pub fn a_package_of_types_opens_on_its_box(language: &str, package: &str) {
    use atlas_engine::story::Start;
    let g = pair(&format!("folders/{language}")).clean;
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/folders").join(language).join("clean");
    let modules = std::fs::read_dir(at.join(package)).unwrap().flatten().map(|e| format!("{package}/{}", e.file_name().to_string_lossy()));
    let modules: Vec<String> = modules.filter(|m| !m.contains("__init__")).collect();
    assert!(modules.len() > 1, "{language}: {package} holds several modules: {modules:?}");
    for place in modules.iter().map(String::as_str).chain([package]) {
        let Start::Box { view, at: named } = started(&g, &at, place) else { panic!("{language}: {place} opens on a box") };
        assert_eq!(view, atlas_engine::sight::Sight::default(), "{language}: {place}: the box stands in the overview");
        let place = std::fs::canonicalize(at.join(place)).unwrap();
        for n in g.nodes.iter().filter(|n| !n.library && n.kind == atlas_engine::NodeKind::Class) {
            let (inside, below) = (std::fs::canonicalize(&n.file).unwrap().starts_with(&place), format!("{}.", n.module));
            assert_eq!(below.starts_with(&format!("{named}.")), inside, "{language}: {}: {} and {named}", place.display(), n.id);
        }
    }
}

/// A module on its own opens on the focus on it, with the folds of its signature open, so that its picture reads
/// `takes → module → gives` type by type: every type its functions take or make that is no door of its own stands in a
/// library, or at a home, the view opens. It is the same whether the module lies in a package or beside the others: the
/// folds around it are all that differs.
#[allow(dead_code)]
pub fn a_module_opens_on_its_signature(language: &str, clean: &str, shortcut: &str) {
    use atlas_engine::story::Start;
    let sides = pair(&format!("folders/{language}"));
    for (side, g, file) in [("clean", &sides.clean, clean), ("shortcut", &sides.shortcut, shortcut)] {
        let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/folders").join(language).join(side);
        let Start::View(view) = started(g, &at, file) else { panic!("{language}: {side}: {file} opens on a focus") };
        let place = std::fs::canonicalize(at.join(file)).unwrap();
        let modules: BTreeSet<&str> = g
            .nodes
            .iter()
            .filter(|n| !n.library && !n.module.is_empty() && std::fs::canonicalize(&n.file).is_ok_and(|f| f == place))
            .map(|n| n.module.as_str())
            .collect();
        assert_eq!(view.focus.iter().map(String::as_str).collect::<BTreeSet<_>>(), modules, "{language}: {side}: {file} is one module");
        // the frames around it, and the program: where a type it shares with other code can stand
        let homes: BTreeSet<String> = flow::units(g)
            .kids
            .keys()
            .filter(|p| modules.iter().any(|m| m.starts_with(&format!("{p}."))))
            .map(|p| format!("~n:unit:{p}"))
            .chain(["~".to_string()])
            .collect();
        let types = atlas_engine::families::families(g);
        let signature = types
            .makes
            .iter()
            .chain(&types.takes)
            .filter(|(_, by)| by.iter().any(|f| g.node(f).is_some_and(|n| modules.contains(n.module.as_str()))));
        let libraries = signature.filter_map(|(t, _)| types.library.get(types.kind.get(t).unwrap_or(t))).cloned();
        assert_eq!(view.open.libraries, homes.into_iter().chain(libraries).collect(), "{language}: {side}: {file}'s signature is open");
    }
}

/// Every program below `dirs`, as `below` finds them.
#[allow(dead_code)]
pub fn programs(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = vec![];
    for d in dirs {
        below(d, &mut out);
    }
    out
}

/// Two parts, of which the one ends in the names of the other: beside the package `web` with a function `page` and a module `form` stands a
/// package `shop` with a package `web` in it, which has a module `page` and a module `form`.
#[allow(dead_code)]
pub fn ends_alike() -> Graph {
    let form = "from pathlib import Path\n\n\ndef filled(x: int) -> int:\n    return x\n\n\nPath(\"started.txt\").write_text(\"now\")\n";
    let page = "def page(x: int) -> int:\n    return x\n";
    let manifest = "[project]\nname = \"pack\"\nversion = \"0.1.0\"\n";
    let root = std::env::temp_dir().join(format!("atlas-ends-{}", std::process::id()));
    for (file, text) in [
        ("one/pyproject.toml", manifest),
        ("one/web/__init__.py", page),
        ("one/web/form.py", form),
        ("two/pyproject.toml", manifest),
        ("two/shop/__init__.py", ""),
        ("two/shop/web/__init__.py", form),
        ("two/shop/web/page.py", "def show(x: int) -> int:\n    return x\n"),
        ("two/shop/web/form.py", form),
    ] {
        let file = root.join(file);
        std::fs::create_dir_all(file.parent().expect("has a folder")).expect("makes the folder");
        std::fs::write(file, text).expect("writes the file");
    }
    let g = atlas_engine::parts::analyze_repo(&[root.clone()], &atlas_engine::Options::default()).expect("reads the program");
    let _ = std::fs::remove_dir_all(&root);
    g
}

/// Every program below `dir`: a directory with a manifest, and one that holds several beside one another, but for the two sides of
/// a pair, a repository of several parts.
fn below(dir: &Path, out: &mut Vec<PathBuf>) {
    let manifest = |d: &Path| ["pyproject.toml", "Cargo.toml", "package.json"].iter().any(|m| d.join(m).is_file());
    if manifest(dir) {
        out.push(dir.to_path_buf());
        return;
    }
    let named = |d: &Path| d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut dirs: Vec<PathBuf> =
        std::fs::read_dir(dir).expect("reads the directory").flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    dirs.retain(|d| !["node_modules", "typings", "target", "vendor", ".atlas"].contains(&named(d).as_str()));
    if dirs.iter().filter(|d| manifest(d) && !["clean", "shortcut"].contains(&named(d).as_str())).count() > 1 {
        out.push(dir.to_path_buf());
    }
    for d in dirs {
        below(&d, out);
    }
}

/// What building `class` runs: the function that fills in the value, the class's own or the nearest base's. A function on the
/// class that gives one (`of`, `read`) runs only where it is called.
#[allow(dead_code)]
pub fn initializer(g: &Graph, class: &str) -> Option<String> {
    let mut near = vec![class.to_string()];
    for _ in 0..g.nodes.len() {
        let fills = |c: &String| g.nodes.iter().find(|n| n.ctor && !n.on_class && n.cls.as_ref() == Some(c)).map(|n| n.id.clone());
        if let Some(own) = near.iter().find_map(fills) {
            return Some(own);
        }
        near = g.edges.iter().filter(|e| e.kind == EdgeKind::Inherits && near.contains(&e.src)).map(|e| e.dst.clone()).collect();
    }
    None
}

/// The grouping pair: two groupings of one program, the clean post office of the pair `outline` in `language`, read by the names an
/// outline prints, which every language has alike. Who takes a parcel in stands above what prices it. In the shortcut `surcharge`, a
/// function of the tariff, stands with the reader that knows the zones, and the two groups use one another: the outline names that
/// function's use, `Tariff.price → surcharge`, with the line it is written on.
#[allow(dead_code)]
pub fn a_grouping_tells_the_use_that_runs_back(language: &str) {
    use atlas_engine::outline::{grouping::Grouping, Hierarchy, Outline};
    let g = pair(&format!("outline/{language}")).clean;
    let outline = |side: &str| -> Outline {
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/grouping").join(side).with_extension("json");
        let grouping = Grouping::read(&std::fs::read_to_string(file).expect("reads the grouping")).expect("is a grouping");
        Outline::of(&g, &Hierarchy::grouped(&g, &grouping).expect("is a grouping of the program").top())
    };
    let (c, s) = (outline("clean"), outline("shortcut"));
    let groups = |o: &Outline| o.blocks.iter().filter(|b| b.group).map(|b| b.name.clone()).collect::<BTreeSet<_>>();
    let both = BTreeSet::from(["Intake".to_string(), "Pricing".to_string()]);
    assert_eq!((groups(&c), groups(&s)), (both.clone(), both.clone()), "{language}");
    let layer = |name: &str| c.layers.iter().position(|l| l.iter().any(|b| b == name)).expect("a layer");
    assert!(c.cycles.is_empty() && layer("Intake") < layer("Pricing"), "{language}: {:?}", c.layers);
    let [cycle] = s.cycles.as_slice() else { panic!("{language}: one cycle: {:?}", s.cycles) };
    assert_eq!(cycle.blocks.iter().cloned().collect::<BTreeSet<_>>(), both, "{language}");
    let back = &cycle.links[0];
    assert_eq!((back.from.as_str(), back.to.as_str(), back.uses, back.against), ("Pricing", "Intake", 1, true), "{language}");
    assert_eq!((back.user.as_str(), back.used.as_str()), ("Tariff.price", "surcharge"), "{language}");
    let text = std::fs::read_to_string(Path::new(&g.project_root).join(&back.file)).expect("reads the file it names");
    let line = text.lines().nth(back.line as usize - 1).expect("the file has the line");
    assert!(line.contains("surcharge("), "{language}: {}:{} says {line:?}", back.file, back.line);
    // the block it was taken from says so
    let taken = |o: &Outline| o.blocks.iter().flat_map(|b| b.without.clone()).map(|t| (t.id, t.group)).collect::<Vec<_>>();
    assert_eq!((taken(&c), taken(&s)), (vec![], vec![("post.tariff.table.surcharge".into(), "Intake".into())]), "{language}");
}
