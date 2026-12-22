//! The finest plan the viewer builds of a route, held to the plan its code implies. The oracle in the page holds the
//! pictures of a route to one another: each is a quotient of one finest plan `F`, and opening a box refines it. Whether
//! `F` says what the code does is this test's question (docs/reference/mathematics.md, "One fine plan, every picture its
//! image"). Beside a program can lie a `.plan` file (`clean.plan` beside `clean/`), written from the code and the
//! mathematics, never from what Atlas draws: for each route it names, the route's occurrences, its values by type, name
//! and moment, its lines by channel, the frame each value stands in and the side of each place. The viewer's model
//! (`viewer/plan.js`) builds the plans in node from the data a page is handed (`plans.mjs`), and every fact of the file
//! must hold, and no other.
//!
//! Every route of every program under `pairs` and `plans` is also asked for its pictures, for every set of open steps
//! (each subset while there are few, else each step and each pair): the oracle (opening one more box refines the
//! picture) and the quotient (each line of the picture counts the fine lines that cross a block's border, by channel,
//! and each box stands where it stands with every step open); and each closed family opens into a frame with the id of
//! its box for each value it stands for, as the page draws the frame (the walk's rule); and each class, picked as the set of
//! its values, opens the families it cuts in two until no box is lit in part and none of its values is lost, and a family lit
//! whole opens into lit boxes only (the filter first, mathematics.md "Saturation"); and each box of files folded into a
//! directory opens in one step to what lies below it, every other file standing where it stood; and the picture the model
//! hands the page, its siblings that draw alike merged into one box, has both ends of every line among its boxes and joins
//! only siblings that draw the same lines, calls among them (#412); and a place on the disk that lies in another the
//! picture draws stands in the outermost of them that is closed, or in the frame of the innermost where all are open
//! (#381). The pictures are asked again of
//! the plan cut as a large program's is cut, at a few small budgets (`ATLAS_FINE_BUDGET`): a step beyond the cut is the
//! image of its body, and each of its lines counts the fine lines its body draws there. Opening a step beyond the cut plans
//! it anew, so the oracle, which opens a box of one plan, does not hold it: each such step of the closed picture is opened
//! as the page opens it, and the picture it opens to must refine the one it was cut in.
//!
//! What Atlas gets wrong today is marked in the file with the issue that tracks it: `known #N FACT` for a fact that does
//! not hold, `known #N extra FACT` for one Atlas has and should not, `known #N fault TEXT` for a fault of the pictures
//! (before any route, of every route of the program), and `known #N VIEW TEXT` for a fault of the program's views that its
//! law (`overview`, `focus`, `kinds`, `views` or `ends`) finds. The test reports each and passes, and fails once it holds or is
//! gone, so that the mark goes with the fix.

use atlas_engine::model::sum;
use atlas_engine::{diff, flow, parts, EdgeKind, Graph, Node, NodeKind, Options};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// A fact Atlas gets wrong today, and the issue that tracks it.
struct Known {
    issue: String,
    fact: String,
    /// a fact Atlas has and should not
    extra: bool,
    /// a fault of the pictures, matched as part of the fault's text
    fault: bool,
    /// the law of the views that finds the fault, for a fault of the program's views
    view: Option<String>,
}

/// What a `.plan` file says of one route.
#[derive(Default)]
struct Expected {
    facts: BTreeSet<String>,
    known: Vec<Known>,
}

/// A `.plan` file: the faults known of every route of the program and of its views, and the routes it writes down, in its
/// order.
#[derive(Default)]
struct Plan {
    faults: Vec<Known>,
    views: Vec<Known>,
    routes: Vec<(String, Expected)>,
}

/// The laws of the views, each by the word its marks carry and the flag `plans.mjs` is asked with.
const VIEW_LAWS: [&str; 6] = ["overview", "focus", "names", "kinds", "views", "ends"];

fn read_plan(path: &Path) -> Plan {
    let text = std::fs::read_to_string(path).expect("reads the plan");
    let mut plan = Plan::default();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.split(" # ").next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        if let Some(route) = line.strip_prefix("route ") {
            plan.routes.push((route.trim().to_string(), Expected::default()));
            continue;
        }
        let at = || format!("{}:{}", path.display(), i + 1);
        let known = (words[0] == "known").then(|| {
            let issue = words.get(1).filter(|w| w.starts_with('#')).unwrap_or_else(|| panic!("{}: known names its issue", at()));
            let (extra, fault) = (words.get(2) == Some(&"extra"), words.get(2) == Some(&"fault"));
            let view = words.get(2).filter(|w| VIEW_LAWS.contains(w)).map(|w| w.to_string());
            let fact = words[if extra || fault || view.is_some() { 3 } else { 2 }..].join(" ");
            Known { issue: issue.to_string(), fact, extra, fault: fault || view.is_some(), view }
        });
        match (known, plan.routes.last_mut()) {
            (Some(k), _) if k.view.is_some() => plan.views.push(k),
            (Some(k), None) if k.fault => plan.faults.push(k),
            (_, None) => panic!("{}: a fact before its route", at()),
            (Some(k), Some((_, e))) => {
                if !k.extra && !k.fault {
                    e.facts.insert(k.fact.clone());
                }
                e.known.push(k);
            }
            (None, Some((_, e))) => {
                e.facts.insert(words.join(" "));
            }
        }
    }
    plan
}

/// A fact that says one thing of its subject (where a value stands, which side a place is on) is compared by its
/// subject: another frame or side is the same fact, wrong.
fn subject(fact: &str) -> Option<String> {
    let w: Vec<&str> = fact.split(' ').collect();
    (matches!(w[0], "home" | "side") && w.len() > 2).then(|| w[..w.len() - 1].join(" "))
}

/// A graph as the page is handed it, with its flow and what its modules use of one another.
fn page(graph: &Graph) -> serde_json::Value {
    let mut data = serde_json::to_value(graph).expect("the graph is data");
    data["flow"] = serde_json::to_value(flow::of(graph)).expect("the flow is data");
    data["uses"] = serde_json::to_value(graph.between_modules()).expect("the uses are data");
    data
}

/// `ATLAS_PLANS_DATA=dir` keeps each program's data there, for `node plans.mjs ../viewer/plan.js DATA ROUTE` by hand.
fn keep(program: &Path, data: &str) {
    if let Ok(keep) = std::env::var("ATLAS_PLANS_DATA") {
        let name = program.to_string_lossy().replace(['/', '\\', ':'], "_");
        let short = name.rsplit_once("tests_").map_or(name.as_str(), |(_, s)| s);
        std::fs::write(Path::new(&keep).join(format!("{short}.json")), data).expect("keeps the data");
    }
}

/// The page's data of two readings of a program: their union, and how its things stand to them.
fn compared(before: &Path, after: &Path) -> String {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let read = |p: &Path| parts::analyze_parts(&[p.to_path_buf()], &Options::default()).expect("reads the program");
    let (graph, diff) = diff::union("compared", read(before), read(after));
    let mut data = page(&graph);
    data["diff"] = serde_json::to_value(&diff).expect("how the union stands to its readings is data");
    let data = data.to_string();
    keep(&before.with_file_name(format!("{}-to-{}", name(before), name(after))), &data);
    data
}

/// The page's data of a program: its graph and its flow.
fn data(program: &Path) -> String {
    let graph = parts::analyze_repo(&[program.to_path_buf()], &Options::default()).expect("reads the program");
    let data = page(&graph).to_string();
    keep(program, &data);
    data
}

/// What the viewer's model builds of a program: for each route but its tests, the facts of its finest plan and the faults
/// of its pictures.
fn built(program: &Path) -> BTreeMap<String, (BTreeSet<String>, Vec<String>)> {
    modelled(program, &data(program), None)
}

/// What the viewer's model builds of a program's data, its plan cut at about `budget` steps as a large program's is cut
/// (`ATLAS_FINE_BUDGET`), or at its own budget.
fn modelled(program: &Path, data: &str, budget: Option<usize>) -> BTreeMap<String, (BTreeSet<String>, Vec<String>)> {
    asked(program, data, budget, &[])
}

/// What the viewer's model says of a program's data, asked as `plans.mjs` is asked: of its routes, or with `--overview`, of
/// its overview.
fn asked(program: &Path, data: &str, budget: Option<usize>, args: &[&str]) -> BTreeMap<String, (BTreeSet<String>, Vec<String>)> {
    let name = program.to_string_lossy().replace(['/', '\\', ':'], "_");
    // each asking has a file of its own: two tests ask one program the same question at once
    static ASKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!(
        "atlas-plans-{}-{nth}-{name}-{budget:?}-{}.json",
        std::process::id(),
        args.first().unwrap_or(&"")
    ));
    std::fs::write(&file, data).expect("writes the data");
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut node = Command::new("node");
    if let Some(b) = budget {
        node.env("ATLAS_FINE_BUDGET", b.to_string());
    }
    let out = node
        .arg(here.join("tests/plans.mjs"))
        .arg(here.join("../viewer/plan.js"))
        .arg(&file)
        .args(args)
        .output()
        .expect("node runs the viewer's model: the test needs node on the PATH");
    let _ = std::fs::remove_file(&file);
    assert!(out.status.success(), "{}: the model fails\n{}", program.display(), String::from_utf8_lossy(&out.stderr));
    let read: BTreeMap<String, serde_json::Value> = serde_json::from_slice(&out.stdout).expect("the model prints JSON");
    let strings = |v: &serde_json::Value| -> Vec<String> {
        v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
    };
    read.into_iter().map(|(r, v)| (r, (strings(&v["facts"]).into_iter().collect(), strings(&v["faults"])))).collect()
}

/// The programs under `dir`: each directory with a manifest that no directory above it, up to `dir`, holds (the parts
/// of a program are read with it).
fn programs(dir: &Path, out: &mut Vec<PathBuf>) {
    let manifest = |d: &Path| ["pyproject.toml", "Cargo.toml", "package.json"].iter().any(|m| d.join(m).is_file());
    if manifest(dir) {
        out.push(dir.to_path_buf());
        return;
    }
    let mut dirs: Vec<PathBuf> =
        std::fs::read_dir(dir).expect("reads the directory").flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for d in dirs {
        if !matches!(d.file_name().and_then(|n| n.to_str()), Some("node_modules" | "typings" | "target" | ".atlas")) {
            programs(&d, out);
        }
    }
}

/// How a route's finest plan stands to what is written down: what fails, and what is known to.
fn compare(expected: &Expected, facts: &BTreeSet<String>, fails: &mut Vec<String>, known: &mut Vec<String>) {
    let marked = |f: &str| expected.known.iter().find(|k| !k.extra && !k.fault && k.fact == f);
    let excused: BTreeSet<String> = expected.known.iter().filter(|k| !k.extra && !k.fault).filter_map(|k| subject(&k.fact)).collect();
    let actual = |f: &str| {
        subject(f).and_then(|s| facts.iter().find(|a| subject(a).as_deref() == Some(s.as_str()))).map(|a| format!(" (Atlas: {a})"))
    };
    for f in &expected.facts {
        match (facts.contains(f), marked(f)) {
            (true, Some(k)) => fails.push(format!("holds now, so the mark goes: known {} {f}", k.issue)),
            (false, Some(k)) => known.push(format!("{} {f}{}", k.issue, actual(f).unwrap_or_default())),
            (false, None) => fails.push(format!("missing {f}{}", actual(f).unwrap_or_default())),
            (true, None) => {}
        }
    }
    for a in facts.iter().filter(|a| !expected.facts.contains(*a)) {
        // a frame or side other than the one written down is reported where it is missing
        if subject(a).is_some_and(|s| excused.contains(&s) || expected.facts.iter().any(|f| subject(f).as_deref() == Some(s.as_str()))) {
            continue;
        }
        match expected.known.iter().find(|k| k.extra && &k.fact == a) {
            Some(k) => known.push(format!("{} extra {a}", k.issue)),
            None => fails.push(format!("extra {a}")),
        }
    }
    for k in expected.known.iter().filter(|k| k.extra && !facts.contains(&k.fact)) {
        fails.push(format!("gone now, so the mark goes: known {} extra {}", k.issue, k.fact));
    }
}

/// The faults of a route's pictures, against those known of it.
fn faults_of(marks: &[&Known], faults: &[String], fails: &mut Vec<String>, known: &mut Vec<String>) {
    for f in faults {
        match marks.iter().find(|k| f.contains(&k.fact)) {
            Some(k) => known.push(format!("{} fault {f}", k.issue)),
            None => fails.push(format!("fault {f}")),
        }
    }
}

/// The faults one law of the views finds of every program, against the marks of that law: what fails, a mark whose fault is
/// gone among it.
fn views_hold(law: &str) -> Vec<String> {
    views_said(law).0
}

/// What one law of the views says of every program: its faults, against the marks of that law, and what it finds of the
/// programs themselves, each by the program it is of.
fn views_said(law: &str) -> (Vec<String>, Vec<String>) {
    let (tests, all) = all_programs();
    let (next, fails, findings) = (AtomicUsize::new(0), Mutex::new(vec![]), Mutex::new(vec![]));
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    let flag = format!("--{law}");
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                while let Some(program) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let name = program.strip_prefix(&tests).unwrap().display().to_string();
                    let file = program.with_extension("plan");
                    let plan = if file.is_file() { read_plan(&file) } else { Plan::default() };
                    let marks: Vec<&Known> = plan.views.iter().filter(|k| k.view.as_deref() == Some(law)).collect();
                    let (mut f, mut known) = (vec![], vec![]);
                    let said = asked(program, &data(program), None, &[&flag]);
                    findings.lock().unwrap().extend(said.values().flat_map(|(x, _)| x).map(|x| format!("{name}: {x}")));
                    let faults: Vec<String> = said.into_values().flat_map(|(_, x)| x).collect();
                    faults_of(&marks, &faults, &mut f, &mut known);
                    for k in marks.iter().filter(|k| !faults.iter().any(|x| x.contains(&k.fact))) {
                        f.push(format!("gone now, so the mark goes: known {} {law} {}", k.issue, k.fact));
                    }
                    let mut fails = fails.lock().unwrap();
                    fails.extend(f.into_iter().map(|x| format!("{name}: {x}")));
                    for k in known {
                        println!("{name}: known {k}");
                    }
                }
            });
        }
    });
    let mut findings = findings.into_inner().unwrap();
    findings.sort();
    (fails.into_inner().unwrap(), findings)
}

/// The programs under `pairs` and `plans`; `ATLAS_PLANS=pairs/pipeline` keeps only those under that path.
fn all_programs() -> (PathBuf, Vec<PathBuf>) {
    let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut all = vec![];
    for dir in ["pairs", "plans"] {
        programs(&tests.join(dir), &mut all);
    }
    if let Ok(only) = std::env::var("ATLAS_PLANS") {
        all.retain(|p| p.strip_prefix(&tests).is_ok_and(|r| r.starts_with(&only)));
    }
    (tests, all)
}

/// A sum written in place is its variants (`docs/reference/mathematics.md`, "Coproducts"), so a quotient sends it where it
/// sends them: it stands in a module, a package, a part or a library exactly when all its variants stand there, and no
/// module holds it, nor any line of the code. A library stands in no part of the repository. So for each one of every
/// program, in the graph and in the page: the units that hold it, the one whose hue its boxes take, and the smallest package
/// or module of the code that holds it, which its box says it stands in, and nothing where there is none.
#[test]
fn a_sum_written_in_place_stands_where_all_its_variants_do() {
    fn one<T: PartialEq>(blocks: impl IntoIterator<Item = Option<T>>) -> Option<T> {
        let all: Vec<Option<T>> = blocks.into_iter().collect();
        let same = all.windows(2).all(|w| w[0] == w[1]);
        all.into_iter().next().flatten().filter(|_| same)
    }
    let (tests, all) = all_programs();
    // for each sort of block, whether the variants of a sum of the programs stand in one, or not
    let mut seen: BTreeSet<(&str, bool)> = BTreeSet::new();
    for program in &all {
        let name = program.strip_prefix(&tests).unwrap().display().to_string();
        let g = parts::analyze_repo(&[program.to_path_buf()], &Options::default()).expect("reads the program");
        let (nodes, flow) = (g.index(), flow::of(&g));
        let sums: Vec<&Node> = g.nodes.iter().filter(|n| sum::is(&n.id)).collect();
        if sums.is_empty() {
            continue;
        }
        let page = modules_said(program, &g);
        let units: BTreeSet<&String> = flow.units.tops.iter().flat_map(|(_, us)| us).chain(flow.units.kids.values().flatten()).collect();
        let in_unit = |m: &str, u: &str| match u.strip_suffix('$') {
            Some(own) => m == own,
            None => m == u || m.strip_prefix(u).is_some_and(|rest| rest.starts_with('.')),
        };
        for n in sums {
            let variants: Vec<&Node> = sum::variants(&n.id).map(|v| nodes[v]).collect();
            assert!(n.file.is_empty() && n.span.is_none(), "{name}: {} is of no line", n.id);
            assert!(!g.edges.iter().any(|e| e.kind == EdgeKind::Contains && e.dst == n.id), "{name}: no module holds {}", n.id);
            let some = |s: &'_ str| (!s.is_empty()).then(|| s.to_string());
            let module = one(variants.iter().map(|v| some(&v.module)));
            assert_eq!(some(&n.module), module, "{name}: the module of {}", n.id);
            // the repository's own code: what it defines, no name past it and no library read as code
            let own = |v: &Node| v.kind != NodeKind::External && !v.library;
            let part = one(variants.iter().map(|v| some(&v.part).filter(|_| own(v))));
            assert_eq!(some(&n.part), part, "{name}: the part of {}", n.id);
            let of = |id: &str| flow.types.library.get(id).cloned();
            let library = one(variants.iter().map(|v| of(&v.id)));
            assert_eq!(of(&n.id), library, "{name}: the library of {}", n.id);
            // the page: each unit that holds every variant, the top one, and the smallest package or module of the code
            let said = |word: &str| -> BTreeSet<&str> {
                let of_sum =
                    |f: &'_ String| f.strip_prefix(word)?.strip_prefix(' ')?.strip_suffix(n.id.as_str())?.strip_suffix(' ').map(str::len);
                page.iter().filter_map(|f| of_sum(f).map(|len| &f[word.len() + 1..word.len() + 1 + len])).collect()
            };
            assert_eq!(said("part"), some(&n.part).iter().map(String::as_str).collect(), "{name}: the part the page says of {}", n.id);
            let holds = |u: &&String| variants.iter().all(|v| own(v) && in_unit(&v.module, u));
            let held: BTreeSet<&str> = units.iter().copied().filter(holds).map(String::as_str).collect();
            assert_eq!(said("in"), held, "{name}: the packages that hold {}", n.id);
            let tops = flow.units.tops.iter().flat_map(|(_, us)| us).filter(holds).map(String::as_str);
            assert_eq!(said("hue"), tops.collect(), "{name}: the package whose hue {} takes", n.id);
            let steps: Vec<Vec<&str>> = variants.iter().map(|v| v.module.split('.').collect()).collect();
            let shared = (0..steps[0].len()).take_while(|i| steps.iter().all(|s| s.get(*i) == steps[0].get(*i))).count();
            let smallest = steps[0][..shared].join(".");
            let on = (shared > 0 && variants.iter().all(|v| own(v))).then_some(smallest.as_str());
            assert_eq!(said("on"), on.into_iter().collect(), "{name}: where the box of {} says it stands", n.id);
            seen.extend([("module", module.is_some()), ("package", !held.is_empty() && module.is_none()), ("library", library.is_some())]);
            if variants.iter().all(|v| own(v)) {
                seen.insert(("part", part.is_some()));
            }
        }
    }
    if std::env::var("ATLAS_PLANS").is_err() {
        assert_eq!(seen.len(), 8, "the programs hold sums of one block and of none, of every sort: {seen:?}");
    }
}

/// Sets of types whose sum written in place has an id its variants are read from: their ids hold brackets, a bar inside them
/// (a shape), a quote that opens none (a prime, an apostrophe in a folder's name) and a bracket that nothing closes.
const VARIANTS: [&[&str]; 6] = [
    &["shop.model.Frame", "shop.model.Missing"],
    &["ext:jaxtyping.Float[Tensor, b d]", "ext:jaxtyping.Int[Tensor, b | d]"],
    &["ext:jaxtyping.Float[Tensor, a (b | c) | d]", "ext:jaxtyping.Float[Tensor, b' d]", "ext:jaxtyping.Int[Tensor, b']"],
    &["shop.(own | all).[id].page.Paid", "shop.don't.model.Frame", "shop.don't.model.Rows"],
    &["shop.a(b.Frame", "shop.c.Rows"],
    &["shop.a).Frame", "shop.c].Rows", "shop.d[e.Paid"],
];

/// The id of a sum written in place says its variants and no other (`model::sum`): those it is the sum of.
#[test]
fn the_id_of_a_sum_says_its_variants() {
    for vs in VARIANTS {
        let id = sum::of(&vs.iter().map(|v| v.to_string()).collect::<Vec<_>>());
        assert_eq!(sum::variants(&id).collect::<Vec<_>>(), vs, "{id}");
    }
}

/// And the page reads them from it as the engine does (`sumVariants`).
#[test]
fn the_page_reads_the_variants_of_a_sum_from_its_id() {
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/plans/unions-over-packages");
    let ids = VARIANTS.map(|vs| sum::of(&vs.iter().map(|v| v.to_string()).collect::<Vec<_>>()));
    let args: Vec<&str> = std::iter::once("--variants").chain(ids.iter().map(String::as_str)).collect();
    let said = asked(&program, &data(&program), None, &args);
    for (id, vs) in ids.iter().zip(VARIANTS) {
        assert_eq!(said[id].0, vs.iter().map(|v| v.to_string()).collect(), "{id}");
    }
}

/// What the page says of the modules of a program and of its sums written in place, and no fault of it (`plans.mjs`,
/// `--modules`).
fn modules_said(program: &Path, g: &Graph) -> BTreeSet<String> {
    let mut said = asked(program, &page(g).to_string(), None, &["--modules"]);
    let (facts, faults) = said.remove("@modules").expect("the model answers");
    assert!(faults.is_empty(), "{}: {faults:#?}", program.display());
    facts
}

/// Every module of every program can be selected, and what its panel says is what the graph says: of two modules, that one
/// uses the other exactly where the code in it uses something of the other (`Graph::uses`), each use counted once; and of
/// one, that it defines the classes and functions written in it. A sum written in place is written in no module, and code
/// that writes it uses its variants, whichever other module writes it too.
#[test]
fn a_module_says_what_the_graph_says_of_it() {
    let (tests, all) = all_programs();
    let mut related = 0;
    for program in &all {
        let name = program.strip_prefix(&tests).unwrap().display().to_string();
        let g = parts::analyze_repo(&[program.to_path_buf()], &Options::default()).expect("reads the program");
        let nodes = g.index();
        let module = |id: &str| {
            let n = nodes.get(id).filter(|n| n.kind != NodeKind::External)?;
            nodes.get(if n.kind == NodeKind::Module { id } else { n.module.as_str() }).filter(|m| m.kind == NodeKind::Module).map(|m| &m.id)
        };
        let mut uses: BTreeMap<(&String, &String), usize> = BTreeMap::new();
        for u in g.uses() {
            if let (Some(a), Some(b)) = (module(u.src), module(u.dst)) {
                if a != b {
                    *uses.entry((a, b)).or_default() += 1;
                }
            }
        }
        related += uses.len();
        let modules = g.nodes.iter().filter(|n| n.kind == NodeKind::Module).map(|n| format!("module {}", n.id));
        let defined = |n: &&Node| matches!(n.kind, NodeKind::Class | NodeKind::Function) && !n.library && !sum::is(&n.id);
        let defines = g.nodes.iter().filter(defined).map(|n| format!("defines {} {}", n.module, n.id));
        let expected: BTreeSet<String> =
            modules.chain(defines).chain(uses.into_iter().map(|((a, b), n)| format!("uses {a} > {b} {n}"))).collect();
        let said: BTreeSet<String> = modules_said(program, &g)
            .into_iter()
            .filter(|f| ["module ", "defines ", "uses "].iter().any(|word| f.starts_with(word)))
            .collect();
        assert_eq!(said, expected, "{name}");
    }
    assert!(related > 0 || std::env::var("ATLAS_PLANS").is_ok(), "modules of the programs use one another");
}

/// Every plan written down holds of the plan the viewer builds, and every picture of every route is the image of its
/// plan, but what is marked as known, each with its issue.
#[test]
fn the_finest_plan_says_what_the_code_does() {
    let (tests, all) = all_programs();
    let (mut report, mut failed, mut written) = (vec![], 0, 0);
    for program in &all {
        let name = program.strip_prefix(&tests).unwrap().display().to_string();
        let file = program.with_extension("plan");
        let plan = if file.is_file() { read_plan(&file) } else { Plan::default() };
        let built = built(program);
        let (mut fails, mut known) = (vec![], vec![]);
        for (route, _) in plan.routes.iter().filter(|(r, _)| !built.contains_key(r)) {
            fails.push(format!("the plan writes down {route}, a route Atlas does not read"));
        }
        let mut faulted = BTreeSet::new();
        for (route, (facts, faults)) in &built {
            let expected = plan.routes.iter().find(|(r, _)| r == route).map(|(_, e)| e);
            let (mut f, mut k) = (vec![], vec![]);
            if let Some(e) = expected {
                compare(e, facts, &mut f, &mut k);
                written += 1;
            }
            let marks: Vec<&Known> =
                plan.faults.iter().chain(expected.into_iter().flat_map(|e| e.known.iter())).filter(|k| k.fault).collect();
            faults_of(&marks, faults, &mut f, &mut k);
            faulted.extend(marks.iter().filter(|m| faults.iter().any(|x| x.contains(&m.fact))).map(|m| m.fact.clone()));
            fails.extend(f.into_iter().map(|x| format!("{route}: {x}")));
            known.extend(k.into_iter().map(|x| format!("{route}: {x}")));
        }
        for (route, e) in &plan.routes {
            for k in e.known.iter().filter(|k| k.fault && !faulted.contains(&k.fact)) {
                fails.push(format!("{route}: gone now, so the mark goes: known {} fault {}", k.issue, k.fact));
            }
        }
        for k in plan.faults.iter().filter(|k| !faulted.contains(&k.fact)) {
            fails.push(format!("gone now, so the mark goes: known {} fault {}", k.issue, k.fact));
        }
        report.push(format!(
            "{name}: {} routes, {} written down, {} known, {} failing",
            built.len(),
            plan.routes.len(),
            known.len(),
            fails.len()
        ));
        report.extend(known.iter().map(|k| format!("    known {k}")));
        report.extend(fails.iter().map(|f| format!("    FAILS {f}")));
        failed += fails.len();
    }
    println!("{}", report.join("\n"));
    assert!(written > 0 || std::env::var("ATLAS_PLANS").is_ok(), "there are plans to hold");
    assert!(failed == 0, "{failed} facts of the plans do not hold:\n{}", report.join("\n"));
}

/// The budgets the plans are cut at as a large program's plan is cut, each small enough to cut the small programs here.
const BUDGETS: [usize; 3] = [1, 2, 3];

/// Cut as a large program's plan is cut (`ATLAS_FINE_BUDGET`), every picture of every route is still the image of its
/// plan: a step beyond the cut is the image of its body (`cutArrow`), each of its lines counting the fine lines its body
/// draws there (#169). The facts are not asked of a cut plan, which holds less of `F` than the finest one does; the faults
/// known of a program are known here too. The programs are read and modelled side by side, each at every budget.
#[test]
fn every_picture_of_a_cut_plan_is_its_image() {
    let (tests, all) = all_programs();
    let (next, fails) = (AtomicUsize::new(0), Mutex::new(vec![]));
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                while let Some(program) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let name = program.strip_prefix(&tests).unwrap().display().to_string();
                    let file = program.with_extension("plan");
                    let plan = if file.is_file() { read_plan(&file) } else { Plan::default() };
                    let data = data(program);
                    for budget in BUDGETS {
                        for (route, (_, faults)) in modelled(program, &data, Some(budget)) {
                            let expected = plan.routes.iter().find(|(r, _)| *r == route).map(|(_, e)| e);
                            let marks: Vec<&Known> =
                                plan.faults.iter().chain(expected.into_iter().flat_map(|e| e.known.iter())).filter(|k| k.fault).collect();
                            let (mut f, mut known) = (vec![], vec![]);
                            faults_of(&marks, &faults, &mut f, &mut known);
                            fails.lock().unwrap().extend(f.into_iter().map(|x| format!("{name}, budget {budget}, {route}: {x}")));
                        }
                    }
                }
            });
        }
    });
    let fails = fails.into_inner().unwrap();
    assert!(fails.is_empty(), "{} faults of the cut plans:\n{}", fails.len(), fails.join("\n"));
}

/// The overview is the image of one fine plan of generators, as a route's pictures are of theirs (mathematics.md, "One fine
/// plan, every picture its image"; #69): for every set of open packages and parts of every program, each line of the picture
/// counts the fine lines it stands for, a type internal to a closed package draws none, a call goes between the blocks of its
/// ends, opening one more box refines the picture (the oracle), the picture is a function of the set of open boxes, and the
/// picture the page draws, its siblings merged, has both ends of every line and every call among its boxes and joins only
/// siblings that draw the same lines (`plans/siblings-call`, #412). The
/// faults known of a program are known here too. All of it holds of the overview without the test code as well, which is the
/// image of the fiber of the plan where the code is no test code (mathematics.md, "A filter: the program without its test
/// code"; #400): its fine plan, built from the code without its test code, is the fiber of the fine plan with it, taken on
/// that plan, and for every set of open packages its picture is the image of that fiber.
#[test]
fn every_package_view_is_the_image_of_its_plan() {
    let fails = views_hold("overview");
    assert!(fails.is_empty(), "{} faults of the overviews:\n{}", fails.len(), fails.join("\n"));
}

/// A focus is the fiber of the overview's fine plan `F₀` over the packages in it, with the rest of the code around it, and
/// its picture is the image of that fiber under the map the open boxes define, as the overview's is of `F₀` (mathematics.md,
/// "One fine plan, every picture its image", the focus; #399). For every set of packages in focus (each subset while there are few,
/// else each alone and each pair) and every set of open boxes (its packages and the rest): the focus's fine plan is the fiber
/// of `F₀` as the test restates it; each line counts the fine lines it stands for, a type internal to a closed package draws
/// none, each call goes between the blocks of its ends, opening one more box refines the picture, the picture is a function
/// of the set of open boxes, and every line of the picture the page draws ends at a box it draws; a package of the focus drawn
/// closed has at its border the type boxes the overview draws at its border (`plans/focus-shapes`: four ranks of one tensor
/// type, each named otherwise by the package that takes it), its libraries and the homes of the program's own types closed
/// in both and opened in both; and a type box stands where the overview puts it: a type's home is a fact of `F₀`, the same
/// in every view. All of it with the test code and without it.
#[test]
fn every_focus_is_the_image_of_a_fiber_of_the_overviews_plan() {
    let fails = views_hold("focus");
    assert!(fails.is_empty(), "{} faults of the focus:\n{}", fails.len(), fails.join("\n"));
}

/// A name that is a block of `F₀` names itself, and one the hierarchy passes through names the blocks of its code
/// (mathematics.md, "One fine plan, every picture its image", the focus; #497): for every module of every program, every
/// package around one, each part and its own package, the focus on the name draws the picture of the focus on the block of that
/// name, else on the outermost packages of `F₀` whose code goes by it, closed and opened. Where one block of a package holds
/// all its code, beside a module of constants (`plans/limits-beside`), the two names draw the same code. A focus is the set of
/// those blocks, so a shift-click does the same whether the set is given by the name or by its blocks: a block inside it
/// narrows the focus to it, the block that is all of it is let go, and one of the rest is added.
#[test]
fn a_name_in_focus_is_the_blocks_of_its_code() {
    let fails = views_hold("names");
    assert!(fails.is_empty(), "{} faults of the names in focus:\n{}", fails.len(), fails.join("\n"));
}

/// A place of the repository and the name of its code are one set of modules, so they name the same blocks (mathematics.md,
/// "One fine plan, every picture its image", the focus; #497): for every module of every program and every package around
/// one, whose files hold no other code, the focus those files are in the flowchart (`Starts::flowchart`), a file for a module
/// in one of its own and a folder for the rest, is on the blocks the page reads in the name (`blocksNamed`). The outline has
/// blocks of its own, and is asked the same in `outlines.rs`.
#[test]
fn a_place_starts_at_the_blocks_its_name_names() {
    use atlas_engine::story::{Start, Starts};
    let (tests, all) = all_programs();
    let faults = |program: &PathBuf| -> (usize, Vec<String>) {
        let graph = parts::analyze_repo(&[program.clone()], &Options::default()).expect("reads the program");
        let starts = Starts::of(&graph);
        let modules: Vec<(&str, &str)> = graph
            .nodes
            .iter()
            .filter(|n| n.kind == atlas_engine::NodeKind::Module && !n.library && !n.file.is_empty())
            .map(|n| (n.id.as_str(), n.file.as_str()))
            .collect();
        let around = |id: &str| id.match_indices('.').map(|(i, _)| id[..i].to_string()).collect::<Vec<_>>();
        let names: BTreeSet<String> = modules.iter().flat_map(|(id, _)| around(id).into_iter().chain([id.to_string()])).collect();
        let by = |name: &str, id: &str| id == name || id.starts_with(&format!("{name}."));
        let focus_of = |name: &String| -> Option<BTreeSet<String>> {
            let files: BTreeSet<&str> = modules.iter().filter(|(id, _)| by(name, id)).map(|(_, f)| *f).collect();
            if modules.iter().any(|(id, f)| files.contains(f) && !by(name, id)) {
                return None;
            }
            match starts.flowchart(&|f: &str| files.contains(f), files.len() == 1) {
                Start::View(view) if !view.focus.is_empty() => Some(view.focus.into_iter().collect()),
                _ => None,
            }
        };
        let started: BTreeMap<String, BTreeSet<String>> = names.iter().filter_map(|n| Some((n.clone(), focus_of(n)?))).collect();
        if started.is_empty() {
            return (0, vec![]);
        }
        let args: Vec<&str> = ["--blocks"].into_iter().chain(started.keys().map(String::as_str)).collect();
        let named = asked(program, &page(&graph).to_string(), None, &args);
        let program = program.strip_prefix(&tests).unwrap().display();
        let differ = started.iter().filter(|(name, focus)| **focus != named[*name].0);
        let told = differ.map(|(name, f)| format!("{program}: the place of {name} starts at {f:?}, the name names {:?}", named[name].0));
        (started.len(), told.collect())
    };
    let (next, found) = (AtomicUsize::new(0), Mutex::new((0, vec![])));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                while let Some(program) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (places, told) = faults(program);
                    let mut found = found.lock().unwrap();
                    found.0 += places;
                    found.1.extend(told);
                }
            });
        }
    });
    let (places, mut fails) = found.into_inner().unwrap();
    fails.sort();
    assert!(places > 0, "no place of a program starts at a focus");
    assert!(fails.is_empty(), "{} places start elsewhere than their names:\n{}", fails.len(), fails.join("\n"));
}

/// Two readings of a program are drawn through one map (mathematics.md, "Yoneda: what changed"; #497): a comparison is one
/// graph, the union of the two readings, and the marks of its picture are those of the direct arrows, never of how a reading
/// folded. In the overview and in a focus on each package, closed and opened (`comparisonFaults`), a type stands in one box
/// whichever reading holds it, at the home it has in the union, and a box and a line are in the readings whose arrows they
/// stand for. The two readings are `plans/two-readings`, where a library's one type becomes two, a type goes, the users of a
/// type move, a folder that is only made gets a file, a class gains a method and a base a class, and every program of the
/// pairs written well and with the shortcut; each both ways, so that what comes in one goes in the other.
#[test]
fn two_readings_are_drawn_through_one_map() {
    let (tests, all) = all_programs();
    let mut asked_of = vec![];
    for program in &all {
        let folder = program.parent().unwrap();
        let other = |a: &str, b: &str| (program.file_name().unwrap() == a && folder.join(b).is_dir()).then(|| folder.join(b));
        if let Some(b) = other("before", "after").or_else(|| other("clean", "shortcut")) {
            asked_of.extend([(program.clone(), b.clone()), (b, program.clone())]);
        }
    }
    assert!(!asked_of.is_empty(), "no program has two readings");
    let (next, fails) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                while let Some((a, b)) = asked_of.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let name = |p: &Path| p.strip_prefix(&tests).unwrap().display().to_string();
                    let said = asked(b, &compared(a, b), None, &["--compared"]);
                    let found = said.into_values().flat_map(|(_, x)| x).map(|x| format!("{} to {}: {x}", name(a), name(b)));
                    fails.lock().unwrap().extend(found);
                }
            });
        }
    });
    let mut fails = fails.into_inner().unwrap();
    fails.sort();
    assert!(fails.is_empty(), "{} faults of the comparisons:\n{}", fails.len(), fails.join("\n"));
}

/// The files below a directory.
fn files(dir: &Path) -> Vec<PathBuf> {
    let found = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path());
    found.flat_map(|p| if p.is_dir() { files(&p) } else { vec![p] }).collect()
}

/// The folders of each of the `projects` of `repo` whose picture is another in the whole than where their project is read
/// alone, with the difference. Each reading draws the folder as it stands in the flowchart, in the whole by the view that names its part;
/// the whole holds a name that two parts hold under where each lies, and says it so.
fn drawn_otherwise(repo: &Path, projects: &[&str]) -> Vec<String> {
    use atlas_engine::sight::Sight;
    use atlas_engine::story::{Start, Starts};
    let read = |dir: &Path| parts::analyze_repo(&[dir.to_path_buf()], &Options::default()).expect("reads the program");
    let whole = read(repo);
    assert_eq!(whole.parts.len(), projects.len(), "{}: {:?}", repo.display(), whole.parts.iter().map(|p| &p.id).collect::<Vec<_>>());
    // the view a folder is in the flowchart, none where it is a route
    let opens = |g: &atlas_engine::Graph, folder: &Path| {
        let folder = std::fs::canonicalize(folder).unwrap();
        match Starts::of(g).flowchart(&|f| std::fs::canonicalize(f).is_ok_and(|f| f.starts_with(&folder)), false) {
            Start::View(view) | Start::Box { view, .. } => Some(view),
            Start::Overview => Some(Sight::default()),
            Start::Route(_) => None,
        }
    };
    // the pictures of views of one program, each by its view as JSON
    let pictures = |dir: &Path, views: BTreeSet<&String>| {
        let args: Vec<&str> = std::iter::once("--picture").chain(views.into_iter().map(String::as_str)).collect();
        asked(dir, &data(dir), None, &args)
    };
    let said = |view: &Sight| serde_json::to_string(view).unwrap();
    let mut asks: Vec<(PathBuf, &str, String, String)> = vec![];
    for at in projects {
        let dir = repo.join(at);
        let own = read(&dir);
        let folders: BTreeSet<PathBuf> =
            files(&dir).iter().flat_map(|f| f.ancestors().skip(1).map(Path::to_path_buf).collect::<Vec<_>>()).collect();
        for folder in folders.into_iter().filter(|p| p.starts_with(&dir)) {
            // a folder without code is no place the graph can name the part of, and a route is one in both
            if let (Some(a), Some(b)) = (opens(&own, &folder), opens(&whole, &folder).filter(|b| b.part.is_some())) {
                asks.push((folder, at, said(&a), said(&b)));
            }
        }
    }
    let together = pictures(repo, asks.iter().map(|(_, _, _, b)| b).collect());
    let mut out = vec![];
    for at in projects {
        let of: Vec<_> = asks.iter().filter(|(_, of, _, _)| of == at).collect();
        let alone = pictures(&repo.join(at), of.iter().map(|(_, _, a, _)| a).collect());
        assert!(!of.is_empty(), "{}: {at} has a folder that opens on a view", repo.display());
        for (folder, _, a, b) in of {
            let here = &alone[a].0;
            let there: BTreeSet<String> = together[b].0.iter().map(|f| f.replace(&format!("{at}/"), "")).collect();
            assert!(!here.is_empty(), "{} draws something", folder.display());
            if *here != there {
                let says = |x: &BTreeSet<String>, y: &BTreeSet<String>| x.difference(y).cloned().collect::<Vec<_>>().join("; ");
                let folder = folder.strip_prefix(repo).unwrap().display();
                out.push(format!("{folder}: alone it has {}, in the whole {}", says(here, &there), says(&there, here)));
            }
        }
    }
    out
}

/// A part read alone draws its fiber in the whole where nothing the picture shows of it is known only through another part
/// (mathematics.md, "One fine plan, every picture its image", the focus; #497). So a folder draws the same boxes and lines
/// wherever it is asked about: from the command line, which reads the project it lies in, and in the page of the whole
/// repository, where the view names the part. Asked of every folder of each part of three repositories assembled from the
/// pairs: of two Python projects, of a project in each of two languages, and of two whose web client requests the server's
/// routes, an address in the world in both. What is known only through another part makes the two differ, on both sides of
/// the border: of a workspace of two crates, the one that uses the other's types reads them alone as a library's, and the
/// one whose types are used does not know alone the class the other composes them into, whose family they are of in the
/// whole.
#[test]
fn a_part_alone_draws_its_fiber_in_the_whole() {
    let pairs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs");
    let top = std::env::temp_dir().join(format!("atlas-plans-parts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    let write = |at: PathBuf, text: &[u8]| {
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    };
    let copied = |from: PathBuf, to: PathBuf| match from.is_dir() {
        true => files(&from).iter().for_each(|f| write(to.join(f.strip_prefix(&from).unwrap()), &std::fs::read(f).unwrap())),
        false => write(to, &std::fs::read(from).unwrap()),
    };
    // each repository by its projects, and what each holds, from the pairs
    let repos = [
        ("projects", ["shop", "billing"], vec![("shop", "folders/python/clean"), ("billing", "parts/python/clean/billing")]),
        ("languages", ["backend", "frontend"], vec![("backend", "folders/python/clean"), ("frontend", "folders/typescript/clean")]),
        (
            "requests",
            ["server", "client"],
            vec![("server/pyproject.toml", "requests/pyproject.toml"), ("server/src", "requests/src"), ("client", "requests/clean")],
        ),
    ];
    let mut faults = vec![];
    for (name, projects, holds) in repos {
        let repo = top.join(name);
        // the stubs a project reads its library from, beside it and no code of the repository's
        for (at, from) in holds.iter().chain(&[("typings", "folders/python/typings")]) {
            copied(pairs.join(from), repo.join(at));
        }
        write(repo.join(".gitignore"), b"typings/\n");
        faults.extend(drawn_otherwise(&repo, &projects).into_iter().map(|x| format!("{name}/{x}")));
    }
    let crates = top.join("crates");
    for (at, text) in [
        ("Cargo.toml", "[workspace]\nmembers = [\"stock\", \"till\"]\n"),
        ("stock/Cargo.toml", "[package]\nname = \"stock\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("stock/src/lib.rs", "pub mod order;\npub mod shelf;\n"),
        ("stock/src/shelf.rs", "pub struct Shelf {\n    pub items: Vec<String>,\n}\n\npub fn fill(items: Vec<String>) -> Shelf {\n    Shelf { items }\n}\n"),
        (
            "stock/src/order.rs",
            "use crate::shelf::Shelf;\n\npub struct Order {\n    pub item: String,\n}\n\npub fn order(shelf: &Shelf, item: &str) -> Order {\n    \
             Order { item: shelf.items.iter().find(|i| *i == item).cloned().unwrap_or_default() }\n}\n",
        ),
        (
            "till/Cargo.toml",
            "[package]\nname = \"till\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nstock = { path = \"../stock\" }\n",
        ),
        (
            "till/src/main.rs",
            "mod desk;\nmod post;\n\nfn main() {\n    let shelf = desk::open();\n    let order = desk::ask(&shelf, \"tea\");\n    \
             post::send(shelf, order);\n}\n",
        ),
        (
            "till/src/desk.rs",
            "use stock::order::{order, Order};\nuse stock::shelf::{fill, Shelf};\n\npub fn open() -> Shelf {\n    fill(vec![])\n}\n\n\
             pub fn ask(shelf: &Shelf, item: &str) -> Order {\n    order(shelf, item)\n}\n",
        ),
        (
            "till/src/post.rs",
            "use stock::order::Order;\nuse stock::shelf::Shelf;\n\npub struct Parcel {\n    pub shelf: Shelf,\n    pub order: Order,\n}\n\n\
             pub fn send(shelf: Shelf, order: Order) -> Parcel {\n    Parcel { shelf, order }\n}\n",
        ),
    ] {
        write(crates.join(at), text.as_bytes());
    }
    let differ = drawn_otherwise(&crates, &["stock", "till"]);
    let _ = std::fs::remove_dir_all(&top);
    assert!(faults.is_empty(), "{} faults of a part alone:\n{}", faults.len(), faults.join("\n"));
    for part in ["stock", "till"] {
        assert!(differ.iter().any(|x| x.starts_with(&format!("{part}:"))), "{part} shares code with the other part: {differ:#?}");
    }
}

/// The routes of a kind are a fiber of the program (mathematics.md, "One fine plan, every picture its image", the routes
/// of a kind): with a kind picked, the overview's fine plan is `F₀` over the code the kind's routes reach. It is a part of
/// `F₀`, each function in the frame it has there with no line to a type it lacks there, and its functions are those the
/// routes of the kind run, each route planned on its own as its page plans it.
#[test]
fn the_routes_of_a_kind_are_a_fiber_of_the_overview() {
    let fails = views_hold("kinds");
    assert!(fails.is_empty(), "{} faults of the routes of a kind:\n{}", fails.len(), fails.join("\n"));
}

/// Every view the page draws is the image of its fine plan through one function, `plan()`, on one view state `V`
/// (mathematics.md, "One fine plan, every picture its image", the view state; #437). For every program the law walks that state: each view (the overview and each
/// part alone, each focus, each kind, each route), with the test code and without, at the closed picture, at each box of
/// each coordinate of `V.open` alone and at sets of them all drawn from a seed (`ATLAS_VIEWS_SEED`). Each picture has both
/// ends of every line among its boxes, opening one more box refines it (the oracle), each line counts the fine lines it
/// stands for and each box stands where its plan puts it (a type at its home in `F₀`); a coordinate the view does not read
/// leaves its picture as it is, and drawn again after every other state, each picture is the one it was. The keys of `V`
/// are read from the page: a coordinate the law does not walk is a fault.
#[test]
fn every_view_state_draws_the_image_of_its_plan() {
    let fails = views_hold("views");
    assert!(fails.is_empty(), "{} faults of the view states:\n{}", fails.len(), fails.join("\n"));
}

/// A route starts at an entry point and ends at a place, and both are visible (sentence 3): every route closed whose
/// code gives something (a value back, whatever its type, a change, a write, a request,
/// an error), as the graph says and no plan, gives a value, a place it changes or a call it makes. A route whose code gives
/// nothing and changes nothing ends at the terminal object, no place: a finding of the program, which the law says and does
/// not fail on (mathematics.md, "The terminal object").
#[test]
fn every_route_ends_at_a_place() {
    let (fails, findings) = views_said("ends");
    for f in &findings {
        println!("finding {f}");
    }
    assert!(fails.is_empty(), "{} routes end at no place:\n{}", fails.len(), fails.join("\n"));
}

/// Test code is not saturated by the package quotient, so the fiber and the quotient do not commute (mathematics.md,
/// "Saturation"): in each language, a package that holds test code beside ordinary code (`plans/overview-tests`: a pytest
/// file, a `#[cfg(test)] mod tests`, a `*.test.ts` beside the store) is a box both overviews draw, with other lines. A filter
/// taken on the quotient keeps or drops a box whole, and so cannot draw the fiber's picture: this box is the counterexample.
#[test]
fn test_code_cuts_a_package_in_two() {
    let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut all = vec![];
    programs(&tests.join("plans/overview-tests"), &mut all);
    assert_eq!(all.len(), 3, "a program in each language");
    for program in &all {
        let asked = asked(program, &data(program), None, &["--overview"]);
        let facts = asked.values().flat_map(|(facts, _)| facts.iter()).collect::<Vec<_>>();
        assert!(facts.iter().any(|f| f.starts_with("cut unit:")), "{}: no package is cut in two by the test code", program.display());
    }
}

/// The hierarchy goes on below a module, by class and by base class (mathematics.md, "Currying: a class is the arrow it
/// carries"). The pair `pairs/blocks` writes two pools once as good practice does, two classes that keep the promise of one
/// base, and once with the shortcut, two classes that share no base and name their method each its own way. A class that
/// holds a constructor and a method is a block of both in either program: the instance between them is internal to it. Only
/// the promise the code states makes the block above them: the clean side has the base's block, holding the functions of
/// both classes and the method the base declares, which a call into the family runs as one of theirs, beside the module's
/// one other function (a base that held every function of its module would be the module),
/// and the shortcut has none, since Atlas draws no family the code does not name. The quotient by base class has one more
/// class, the code that names no base: beside a base's block it is a block of its own (the module's two other functions on
/// the clean side), and where no base has a block there is nothing to set it apart from. That each block closes to
/// the image of what it holds is asked of every pair by `every_package_view_is_the_image_of_its_plan`.
#[test]
fn the_classes_of_one_base_are_one_block_and_a_class_is_the_block_of_its_functions() {
    let pair = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/blocks/python");
    let blocks = |side: &str| -> BTreeSet<String> {
        let program = pair.join(side);
        let asked = asked(&program, &data(&program), None, &["--overview"]);
        asked.values().flat_map(|(facts, _)| facts.iter()).filter(|f| f.starts_with("block ")).cloned().collect()
    };
    let (clean, shortcut) = (blocks("clean"), blocks("shortcut"));
    for side in [&clean, &shortcut] {
        for class in ["MeanPool", "LastPool"] {
            assert!(
                side.contains(&format!("block cls:pools.pooling.{class} 2")),
                "{class} is the block of its constructor and its method: {side:?}"
            );
        }
    }
    assert!(
        clean.contains("block fam:pools.pooling.Pool@pools.pooling 5"),
        "the classes that keep Pool's promise are one block, with the method Pool declares for them: {clean:?}"
    );
    assert!(clean.contains("block fam:~none@pools.pooling 2"), "beside a base's block, what names no base is one block: {clean:?}");
    assert!(
        !shortcut.iter().any(|f| f.starts_with("block fam:")),
        "classes that share no base are no family, and nothing is set apart from one: {shortcut:?}"
    );
}

/// How many levels the route of `a_step_beyond_the_cut_is_made_without_unfolding_its_body` calls down, each twice.
const LEVELS: usize = 40;

/// A step beyond the cut is the image of its body unfolded to its leaves, made without unfolding it: once for each function,
/// call and set of callers that make its paths whole (mathematics.md, "One fine plan, every picture its image"). Its subject
/// is a program whose route calls each of `LEVELS` levels twice, handing one value down by its name: unfolded, its body has
/// 2^40 occurrences. A model that kept anything of the body as it unfolds (an occurrence, a line, a group of values a step
/// takes) could not plan it; one that makes each step's arrow once for each call does, at every budget that cuts it, and
/// every picture of the cut plan is its image (#379).
#[test]
fn a_step_beyond_the_cut_is_made_without_unfolding_its_body() {
    let program = std::env::temp_dir().join(format!("atlas-plans-fanout-{}", std::process::id()));
    std::fs::create_dir_all(program.join("src")).expect("makes the program's directory");
    std::fs::write(program.join("Cargo.toml"), "[package]\nname = \"fanout\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n")
        .expect("writes the manifest");
    let mut code = String::from(
        "struct Config {\n    out: String,\n}\n\nfn main() {\n    let config = Config { out: String::from(\"out.txt\") };\n    level0(&config);\n}\n",
    );
    for i in 0..LEVELS {
        code += &format!("\nfn level{i}(config: &Config) {{\n    level{0}(config);\n    level{0}(config);\n}}\n", i + 1);
    }
    code += &format!("\nfn level{LEVELS}(config: &Config) {{\n    std::fs::write(&config.out, \"done\").unwrap();\n}}\n");
    std::fs::write(program.join("src").join("main.rs"), code).expect("writes the program");
    let data = data(&program);
    let mut fails = vec![];
    for budget in BUDGETS {
        let built = modelled(&program, &data, Some(budget));
        assert!(built.contains_key("fanout.main"), "the model plans the route at budget {budget}");
        fails.extend(
            built.into_iter().flat_map(|(route, (_, faults))| faults.into_iter().map(move |f| format!("budget {budget}, {route}: {f}"))),
        );
    }
    let _ = std::fs::remove_dir_all(&program);
    assert!(fails.is_empty(), "{} faults of the cut plans:\n{}", fails.len(), fails.join("\n"));
}

/// An opened group of places (the storage quotient) splits into its places, and they fold further into their directories
/// (mathematics.md, "Places by the type that holds them"): the page draws an opened group by `foldGroups` of the viewer's
/// model. For groups and folds drawn from a seed, every member of a group is a box the picture draws, no box stands in two
/// groups, a directory stands in a group only where every file it folds is that group's, and every place a group holds
/// stays in the picture, as itself in the group or as the directory it folds into beside it.
#[test]
fn an_opened_group_holds_its_files_as_the_disk_folds_them() {
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/plans/overview-packages");
    let file = std::env::temp_dir().join(format!("atlas-fold-groups-{}.json", std::process::id()));
    std::fs::write(&file, data(&program)).expect("writes the data");
    let check = r#"
        const fs = require("node:fs");
        const [planJs, dataJson] = process.argv.slice(1);
        const D = JSON.parse(fs.readFileSync(dataJson, "utf8"));
        const foldGroups = new Function("D", "window", fs.readFileSync(planJs, "utf8") + "\nreturn foldGroups;")(D, {});
        let a = 7;
        const random = () => { a = (a + 0x6d2b79f5) >>> 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
        const pick = n => Math.floor(random() * n);
        const faults = [];
        for (let round = 0; round < 500; round++) {
          // files f0.., places that are no file p0.., directories d0..; each file folds into a directory or stands as itself
          const files = [...Array(1 + pick(8)).keys()].map(i => `f${i}`), others = [...Array(pick(3)).keys()].map(i => `p${i}`);
          const into = new Map(files.map(f => [f, random() < 0.7 ? `d${pick(3)}` : f]));
          const to = k => into.get(k) ?? k;
          const drawnBoxes = new Set([...files.map(to), ...others].filter(() => random() < 0.95));
          const drawn = k => drawnBoxes.has(k);
          const groups = new Map();
          for (const k of [...files, ...others]) { const g = pick(4); if (g < 2) { if (!groups.has(`g${g}`)) groups.set(`g${g}`, new Set()); groups.get(`g${g}`).add(k); } }
          const out = foldGroups(groups, files, to, drawn), seen = new Map();
          for (const [g, ks] of out) for (const k of ks) {
            if (!drawn(k)) faults.push(`${round}: ${g} holds ${k}, which the picture does not draw`);
            if (seen.has(k)) faults.push(`${round}: ${k} stands in ${seen.get(k)} and in ${g}`);
            seen.set(k, g);
            for (const f of files) if (to(f) === k && f !== k && ![...(groups.get(g) || [])].includes(f)) faults.push(`${round}: ${g} holds ${k}, which folds ${f}, no file of ${g}`);
          }
          for (const [g, ks] of groups) for (const k of ks) if (drawn(to(k)) && !out.get(g).has(to(k)) && !(to(k) !== k && [...out.values()].every(s => !s.has(to(k))))) faults.push(`${round}: ${k} of ${g} is lost`);
        }
        process.stdout.write(JSON.stringify(faults.slice(0, 20)));
    "#;
    let out = Command::new("node")
        .arg("-e")
        .arg(check)
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../viewer/plan.js"))
        .arg(&file)
        .output()
        .expect("node runs the viewer's model: the test needs node on the PATH");
    let _ = std::fs::remove_file(&file);
    assert!(out.status.success(), "the model fails\n{}", String::from_utf8_lossy(&out.stderr));
    let faults: Vec<String> = serde_json::from_slice(&out.stdout).expect("the check prints JSON");
    assert!(faults.is_empty(), "{} faults of opened groups:\n{}", faults.len(), faults.join("\n"));
}

/// What the page draws of a program's routes beside their plans, as `plans.mjs --drawn` reads it.
fn drawn(program: &Path, routes: &[&str]) -> serde_json::Value {
    let file =
        // named by the whole path: two tests running at once may each draw a side named `clean`
        std::env::temp_dir().join(format!("atlas-drawn-{}-{}.json", std::process::id(), program.to_string_lossy().replace(['/', '\\', ':'], "_")));
    std::fs::write(&file, data(program)).expect("writes the data");
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out = Command::new("node")
        .arg(here.join("tests/plans.mjs"))
        .arg(here.join("../viewer/plan.js"))
        .arg(&file)
        .arg("--drawn")
        .args(routes)
        .output()
        .expect("node runs the viewer's model: the test needs node on the PATH");
    let _ = std::fs::remove_file(&file);
    assert!(out.status.success(), "{}: the model fails\n{}", program.display(), String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).expect("the model prints JSON")
}

/// A design draws what its module is built from and what the search may leave out (mathematics.md, "The receiver is a
/// channel of its own", "A decorator is part of the definition", "Shapes"): under the route, the fields of the
/// configuration each stage reads (`receiverReads`), through what the constructor set (`self.block` built of
/// `config.hidden`); the choice a library option names carries the option's name where the option's stage runs on the
/// module, and no other choice does, not one of a script that calls the stage; the input carries the name the route gives
/// it; and the shapes button opens every rank family into the axes its signature names, and closes them again, shown
/// where opening tells something.
#[test]
fn a_design_draws_its_configuration_its_options_and_its_shapes() {
    let pairs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/designs/python");
    let strings = |v: &serde_json::Value| -> Vec<String> {
        v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
    };
    let clean = drawn(&pairs.join("clean"), &["heads.design.Head.forward", "_root.show.explain"]);
    let head = &clean["heads.design.Head.forward"];
    let fields = |step: &str| -> Vec<(String, bool)> {
        head["config"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| row["type"] == "heads.design.Config")
            .flat_map(|row| row["steps"].as_array().into_iter().flatten())
            .filter(|s| s["step"] == step)
            .flat_map(|s| s["fields"].as_array().into_iter().flatten())
            .map(|f| (f["name"].as_str().unwrap_or("").to_string(), f["option"].as_bool().unwrap_or(false)))
            .collect()
    };
    assert!(
        fields("heads.design.Head.hidden").contains(&("hidden".into(), false)),
        "the row holds the field the hidden stage's block was built of: {head}"
    );
    assert!(fields("heads.design.Head.skip").contains(&("skip".into(), true)), "the field that decides the option is marked: {head}");
    let titles = strings(&head["closed"]["titles"]);
    for option in ["skip", "gate"] {
        assert!(
            titles.iter().any(|t| t.starts_with(&format!("option {option} · if "))),
            "the {option} choice is named by its option: {titles:?}"
        );
    }
    let script = strings(&clean["_root.show.explain"]["closed"]["titles"]);
    assert!(
        !script.is_empty() && script.iter().all(|t| !t.starts_with("option")),
        "a script's choice that calls a stage is no choice of the option: {script:?}"
    );
    let (closed, open) = (strings(&head["closed"]["labels"]), strings(&head["open"]["labels"]));
    assert!(closed.iter().any(|l| l.ends_with(" · x")), "the input carries the name the route gives it: {closed:?}");
    assert_eq!(head["button"], true, "two shapes in one family: the button shows");
    assert!(
        closed.iter().all(|l| !l.contains(" × ")) && open.iter().any(|l| l.contains("batch × hidden")),
        "opening reads the shapes as their axes: {closed:?} {open:?}"
    );
    let bare = drawn(&pairs.join("shortcut"), &["heads.design.Head.forward"]);
    let titles = strings(&bare["heads.design.Head.forward"]["closed"]["titles"]);
    assert!(!titles.is_empty() && titles.iter().all(|t| !t.starts_with("option")), "a bare condition names no option: {titles:?}");
    let single = drawn(&pairs.join("single"), &["scales.design.Scale.forward"]);
    assert_eq!(single["scales.design.Scale.forward"]["button"], false, "one family of one shape: opening tells nothing, no button");
}

/// What every arrow of a frame shares is the frame's, and a value one step makes and another takes stands on its line
/// (mathematics.md; #484), on the pair `stages`: the clean side defines every stage under one wrapper, so drawn compact the
/// route's frame says the wrapper once and no stage says it again; the shortcut leaves `clip` out from under it, so the frame
/// says no wrapper, and each stage that has one says it itself. On both sides the readings each stage hands the next stand
/// on the lines between them.
#[test]
fn a_frame_says_once_what_every_step_in_it_shares() {
    let pairs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/stages/python");
    let route = "pipeline.main";
    let field =
        |v: &serde_json::Value, f: &str| -> Vec<serde_json::Value> { v[route]["compact"][f].as_array().cloned().unwrap_or_default() };
    let guarded = |s: &serde_json::Value| s["guards"].as_array().is_some_and(|g| !g.is_empty());

    let clean = drawn(&pairs.join("clean"), &[route]);
    let frames = field(&clean, "frames");
    let frame = frames.iter().find(|f| f["shares"]["guards"].is_array()).unwrap_or_else(|| panic!("a frame says the wrapper: {frames:?}"));
    assert!(
        frame["shares"]["guards"].as_array().unwrap().iter().any(|g| g == "pipeline.timed"),
        "the frame names the wrapper every stage is defined under: {frame}"
    );
    let steps = field(&clean, "steps");
    assert!(steps.len() >= 4 && steps.iter().all(guarded), "every stage is guarded: {steps:?}");
    assert!(steps.iter().all(|s| s["framed"]["guards"] == true), "no stage says the wrapper again: {steps:?}");
    assert!(!field(&clean, "lines").is_empty(), "the readings stand on the lines between the stages");

    let bare = drawn(&pairs.join("shortcut"), &[route]);
    let frames = field(&bare, "frames");
    assert!(frames.iter().all(|f| !f["shares"]["guards"].is_array()), "one stage is unguarded: no frame says a wrapper: {frames:?}");
    let steps = field(&bare, "steps");
    let clip =
        steps.iter().find(|s| s["functions"].to_string().contains("pipeline.clip")).unwrap_or_else(|| panic!("clip is a stage: {steps:?}"));
    assert!(!guarded(clip), "clip is defined under no wrapper: {clip}");
    assert!(
        steps.iter().filter(|s| guarded(s)).count() >= 3 && steps.iter().filter(|s| guarded(s)).all(|s| s["framed"]["guards"] != true),
        "each guarded stage says its wrapper itself: {steps:?}"
    );
    assert!(!field(&bare, "lines").is_empty(), "the readings stand on the lines between the stages");
}
