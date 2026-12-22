//! The outline: what the blocks of a program use of one another (`docs/reference/mathematics.md`, "Uses", "Outline",
//! "Interface of a block" and "One direction"). The laws are asked of every program under `pairs` and `plans`, at every
//! level its picture has; the pair `pairs/outline` holds, in each language, what an outline lays bare.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use atlas_engine::look::Look;
use atlas_engine::outline::{Block, Blocks, Hierarchy, Outline, Outlined};
use atlas_engine::parts::analyze_repo;
use atlas_engine::principles::check;
use atlas_engine::{EdgeKind, EntryKind, Graph, Node, NodeKind, Options};

use proptest::prelude::*;

mod common;

use common::Pair;

// ---------- the pair: three packages in an order ----------

fn post(language: &str) -> Pair {
    common::pair(&format!("outline/{language}"))
}

/// The outline of the program's one part.
fn top(g: &Graph) -> Outline {
    Outline::of(g, &Hierarchy::of(g).top())
}

fn block<'o>(o: &'o Outline, name: &str) -> &'o Outlined {
    o.blocks.iter().find(|b| b.name == name).unwrap_or_else(|| panic!("a block `{name}` among {:?}", names_of(&o.blocks)))
}

fn names_of(blocks: &[Outlined]) -> Vec<&str> {
    blocks.iter().map(|b| b.name.as_str()).collect()
}

fn interface(o: &Outline, name: &str) -> BTreeSet<String> {
    block(o, name).interface.iter().map(|n| n.name.clone()).collect()
}

fn layer(o: &Outline, name: &str) -> usize {
    o.layers.iter().position(|l| l.iter().any(|b| b == name)).unwrap_or_else(|| panic!("`{name}` in a layer of {:?}", o.layers))
}

fn weight(o: &Outline, from: &str, to: &str) -> usize {
    o.lines.iter().find(|l| l.from == from && l.to == to).map_or(0, |l| l.uses)
}

/// Three packages in an order, each reached by one or two names: the desk takes parcels in, a parcel knows its price by the
/// tariff. In the shortcut the desk works the price out itself, past what the two offer, and the tariff asks the parcels'
/// reader for a zone, which runs back up.
fn an_outline_tells_the_sides_apart(language: &str, reads: &str, priced: &[&str]) {
    let p = post(language);
    let (c, s) = (top(&p.clean), top(&p.shortcut));
    // the order holds on the clean side, and each package is its one or two names
    assert!(c.cycles.is_empty(), "{:?}", c.cycles);
    assert!(layer(&c, "desk") < layer(&c, "parcels") && layer(&c, "parcels") < layer(&c, "tariff"), "{:?}", c.layers);
    assert_eq!(interface(&c, "parcels"), BTreeSet::from(["Parcel".to_string(), reads.to_string()]));
    assert_eq!(interface(&c, "tariff"), priced.iter().map(|n| n.to_string()).collect());
    // the shortcut's desk reaches past both: every name of the clean side is still there, and more beside them
    for package in ["parcels", "tariff"] {
        let (offered, reached) = (interface(&c, package), interface(&s, package));
        assert!(reached.is_superset(&offered) && reached.len() > offered.len(), "{package}: {offered:?} then {reached:?}");
        let open = |o: &Outline| (block(o, package).open.used, block(o, package).open.of);
        assert!(open(&s).0 > open(&c).0 && open(&s).1 == open(&c).1, "{package}: {:?} then {:?}", open(&c), open(&s));
    }
    // and the use that runs back leaves the two without an order: one cycle, side by side, its thinnest link the one that runs
    // back, with the line it is written on
    let [cycle] = s.cycles.as_slice() else { panic!("one cycle: {:?}", s.cycles) };
    assert_eq!(cycle.blocks.iter().map(String::as_str).collect::<BTreeSet<_>>(), BTreeSet::from(["parcels", "tariff"]));
    assert_eq!(layer(&s, "parcels"), layer(&s, "tariff"));
    assert!(layer(&s, "desk") < layer(&s, "tariff"), "{:?}", s.layers);
    let back = &cycle.links[0];
    assert_eq!((back.from.as_str(), back.to.as_str()), ("tariff", "parcels"), "{:?}", cycle.links);
    assert!(cycle.links.windows(2).all(|w| w[0].uses <= w[1].uses), "{:?}", cycle.links);
    let text = std::fs::read_to_string(Path::new(&p.shortcut.project_root).join(&back.file)).expect("reads the file it names");
    let line = text.lines().nth(back.line as usize - 1).expect("the file has the line");
    assert!(line.contains(&format!("{}(", back.used)), "{}:{} says {line:?}, not a call of {}", back.file, back.line, back.used);
}

#[test]
fn an_outline_tells_the_sides_apart_in_python() {
    an_outline_tells_the_sides_apart("python", "read_parcel", &["CURRENCY", "Tariff"]);
}

#[test]
fn an_outline_tells_the_sides_apart_in_rust() {
    an_outline_tells_the_sides_apart("rust", "read_parcel", &["CURRENCY", "Tariff"]);
}

#[test]
fn an_outline_tells_the_sides_apart_in_typescript() {
    an_outline_tells_the_sides_apart("typescript", "readParcel", &["Tariff"]);
}

/// What a block is for is the first sentence its author wrote about it, wherever the author wraps it: the parcels' in each
/// language, which goes on into the second line, and stops where the sentence does.
#[test]
fn a_block_is_for_what_its_first_sentence_says() {
    for language in ["python", "rust", "typescript"] {
        let o = top(&post(language).clean);
        assert_eq!(block(&o, "parcels").doc, "Parcels, and how a line of text says one.", "{language}");
        assert_eq!(block(&o, "tariff").doc, "What a parcel costs.", "{language}");
    }
}

proptest! {
    /// Where an author wraps a line says nothing: the first sentence is the same however its paragraph is wrapped, whatever
    /// sentences, paragraphs and lists come after it, and nothing of it is left out.
    #[test]
    fn a_first_sentence_is_one_however_it_is_wrapped(
        words in proptest::collection::vec("[a-z]{1,8}(, [a-z]{2,5}|\\.[a-z]{2}| \\(e\\.g\\. [a-z]{3}\\)| `[A-Z][a-z]+\\.[a-z]+`)?", 1..14),
        breaks in proptest::collection::vec(any::<bool>(), 40),
        ends in prop_oneof![Just("."), Just("!"), Just("?"), Just("")],
        after in prop_oneof![Just(""), Just("\n\nMore of it."), Just("\n- a list"), Just("\n@param it"), Just("\n:param it: that")],
        second in any::<bool>(),
    ) {
        let sentence = format!("The {}{ends}", words.join(" "));
        let more = if second && !ends.is_empty() { " Then more of it." } else { "" };
        let mut at = breaks.iter().cycle();
        let wrapped: String = format!("{sentence}{more}").chars().map(|c| if c == ' ' && *at.next().unwrap() { '\n' } else { c }).collect();
        prop_assert_eq!(atlas_engine::tree::first_sentence(&format!("\n{wrapped}{after}")), sentence);
    }
}

/// An import is the trace of a use: each name it brings counts where no code of the importing module uses what that name names,
/// and only there. The clean desk imports from the packages that hand them on `Parcel`, its reader, `Tariff` and the name of the
/// currency, a value the graph holds no use of: the tariff's line weighs the uses of `Tariff` and the one import of the currency,
/// which is written in the same module. The shortcut's desk imports the bound of a weight from the module it stands in as well.
fn an_import_counts_where_it_is_the_only_trace(language: &str) {
    let p = post(language);
    let uses = |g: &Graph, to: &str| {
        let into = format!("post.{to}.");
        let from = |e: &&atlas_engine::Edge| e.kind != EdgeKind::Imports && e.src.starts_with("post.desk") && e.dst.starts_with(&into);
        g.edges.iter().filter(from).count()
    };
    let (c, s) = (top(&p.clean), top(&p.shortcut));
    assert_eq!(weight(&c, "desk", "parcels"), uses(&p.clean, "parcels"), "{language}: both names are used");
    assert_eq!(weight(&c, "desk", "tariff"), uses(&p.clean, "tariff") + 1, "{language}: the currency beside them");
    assert_eq!(weight(&s, "desk", "tariff"), uses(&p.shortcut, "tariff") + 2, "{language}: the currency and the bound");
    // each is offered by its own name, as written where it is: the package that hands the currency on is no name of its own
    let offered = |o: &Outline| -> BTreeMap<String, usize> {
        let values = block(o, "tariff").interface.iter().filter(|n| n.name.chars().all(|c| c.is_ascii_uppercase()));
        values.map(|n| (n.id.clone(), n.uses)).collect()
    };
    let (currency, heaviest) = (("post.tariff.table.CURRENCY".to_string(), 1), ("post.tariff.limits.HEAVIEST".to_string(), 1));
    assert_eq!(offered(&c), BTreeMap::from([currency.clone()]), "{language}");
    assert_eq!(offered(&s), BTreeMap::from([currency, heaviest]), "{language}");
}

#[test]
fn an_import_counts_where_it_is_the_only_trace_in_python() {
    an_import_counts_where_it_is_the_only_trace("python");
}

#[test]
fn an_import_counts_where_it_is_the_only_trace_in_rust() {
    an_import_counts_where_it_is_the_only_trace("rust");
}

/// What the world runs is counted apart: the command starts in the desk, which no block uses, so the desk opens nothing to
/// another block, has no interface, and says its one command.
#[test]
fn an_entry_is_counted_apart() {
    for language in ["python", "rust", "typescript"] {
        let g = post(language).clean;
        let o = top(&g);
        let commands: Vec<(&str, usize)> = o
            .blocks
            .iter()
            .flat_map(|b| b.entries.iter().filter(|e| e.kind == EntryKind::Cli).map(|e| (b.name.as_str(), e.labels.len())))
            .collect();
        let [(holder, 1)] = commands[..] else { panic!("{language}: one command: {commands:?}") };
        assert!(block(&o, holder).interface.is_empty() && block(&o, holder).open.used == 0, "{language}: {:?}", block(&o, holder));
    }
}

/// The blocks inside a block, with the rest of the program around them: asked by name, by id or by the folder it lies in, it is
/// one answer. The rest says who uses the place, and stands in no layer and in no cycle.
#[test]
fn a_block_is_opened_by_its_name_its_id_or_its_folder() {
    let g = post("python").shortcut;
    let h = Hierarchy::of(&g);
    let by_name = h.inside("parcels").expect("a block of the program");
    let folder = Path::new(&g.project_root).join("src/post/parcels");
    assert_eq!(by_name, h.inside("post.parcels").expect("its id"));
    assert_eq!(by_name, h.folder(&|file| Path::new(file).starts_with(&folder)));
    let o = Outline::of(&g, &by_name);
    let rest = o.blocks.iter().find(|b| b.rest).expect("the rest of the program");
    assert_eq!(rest.holds.iter().cloned().collect::<BTreeSet<_>>(), BTreeSet::from(["post.desk".to_string(), "post.tariff".to_string()]));
    assert!(o.lines.iter().any(|l| l.from == rest.name) && o.lines.iter().any(|l| l.to == rest.name), "{:?}", o.lines);
    assert!(o.layers.iter().flatten().all(|b| *b != rest.name) && o.cycles.iter().all(|c| !c.blocks.contains(&rest.name)), "{o:?}");
    // a folder that holds the whole program is the program
    assert_eq!(h.folder(&|_| true), h.top());
}

/// A name opens the block of the program that goes by it, also where a test goes by the same name: test code stands outside an
/// outline that does not ask for it. Two blocks of the program under one name are refused, each named by its id.
#[test]
fn a_name_means_the_program_before_its_tests() {
    let (mut beside, mut twice) = (0, 0);
    for (program, g) in graphs() {
        let h = Hierarchy::of(g);
        let test = |id: &str| {
            let own = |n: &&Node| n.kind == NodeKind::Module && !n.library;
            g.nodes.iter().filter(own).filter(|n| format!("{}.", n.id).starts_with(&format!("{id}."))).all(|n| n.test)
        };
        let mut by_name: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for id in h.levels().iter().flat_map(|l| l.blocks()).flat_map(|b| &b.holds).filter(|id| !id.ends_with('$')) {
            by_name.entry(id.rsplit('.').next().unwrap_or(id).to_string()).or_default().insert(id.clone());
        }
        // a name that is an id, of a part, a package or a module, means that one
        let id = |name: &String| {
            g.node(name).is_some() || h.levels().iter().any(|l| l.of() == name || l.blocks().iter().any(|b| b.holds.contains(name)))
        };
        for (name, ids) in by_name.iter().filter(|(name, _)| !id(name)) {
            let own: Vec<&String> = ids.iter().filter(|id| !test(id)).collect();
            match own.as_slice() {
                [] => {}
                [one] => {
                    assert_eq!(h.inside(name), h.inside(one), "{program}: `{name}` of {ids:?}");
                    beside += usize::from(ids.len() > 1);
                }
                several => {
                    let said = h.inside(name).expect_err("several blocks go by the name");
                    assert!(several.iter().all(|id| said.contains(&format!("`{id}`"))), "{program}: {said}");
                    twice += 1;
                }
            }
        }
    }
    assert!(beside > 0 && twice > 0, "the pairs hold a name of the program and of a test, and one of two blocks: {beside}, {twice}");
}

/// A block no program holds is refused by its name, with the names there are.
#[test]
fn an_unknown_block_is_refused_by_name() {
    let g = post("python").clean;
    let h = Hierarchy::of(&g);
    let said = h.inside("ledger").expect_err("the program holds no ledger");
    assert!(said.contains("`ledger`") && ["desk", "parcels", "tariff"].iter().all(|b| said.contains(b)), "{said}");
}

/// A module opens into its classes and its own code beside them, the last of the levels a program has.
#[test]
fn a_module_opens_into_its_classes_and_its_own_code() {
    let g = post("python").shortcut;
    let o = Outline::of(&g, &Hierarchy::of(&g).inside("post.tariff.table").expect("a module"));
    let own: Vec<Vec<String>> = o.blocks.iter().filter(|b| !b.rest).map(|b| b.holds.clone()).collect();
    assert_eq!(own, [vec!["post.tariff.table.Tariff".to_string()], vec!["post.tariff.table$".to_string()]]);
}

/// A method stands where it is written: `drawn` in the module on drawing on both sides, which holds and offers that one function.
/// The shortcut writes it on `Shape`, a type of another module, so it goes by its class and its own name there, and the module
/// that holds the type offers the type and nothing of the drawing.
#[test]
fn a_method_stands_where_it_is_written() {
    let p = common::pair("outline/written");
    for (g, drawn) in [(&p.clean, "drawn"), (&p.shortcut, "Shape.drawn")] {
        let o = top(g);
        assert_eq!(interface(&o, "draw"), BTreeSet::from([drawn.to_string()]));
        assert_eq!(interface(&o, "shape"), BTreeSet::from(["Shape".to_string()]));
        let open = |name: &str| (block(&o, name).open.used, block(&o, name).open.of);
        assert_eq!((open("draw"), open("shape")), ((1, 1), (1, 2)), "`drawn` is run from outside `draw`, `square` from outside `shape`");
    }
}

/// A folder that holds a part and a package of another, both called `web`: the page and the code that answers it. Each block
/// goes by a name of its own, so the page stands apart from the package it shares a name with, and the use that runs back in the
/// shortcut puts the two packages in a cycle and not the page.
#[test]
fn two_blocks_of_one_name_are_told_apart() {
    let folder = |side: &str| {
        let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/outline/nested").join(side);
        let g = analyze_repo(&[at.clone()], &Options::default()).expect("reads both parts");
        Outline::of(&g, &Hierarchy::of(&g).folder(&|file| Path::new(file).starts_with(at.join("shop"))))
    };
    let (c, s) = (folder("clean"), folder("shortcut"));
    for o in [&c, &s] {
        let names: BTreeSet<&str> = names_of(&o.blocks).into_iter().collect();
        assert_eq!(names, BTreeSet::from(["the rest", "orders", "shop.web", "web"]), "each by the least that tells it apart");
        assert_eq!(block(o, "web").open.of, 2, "`web` is the page");
        assert!(o.lines.iter().all(|l| l.from != "web" && l.to != "web"), "no code of the page uses the server's: {:?}", o.lines);
    }
    assert!(c.cycles.is_empty() && layer(&c, "shop.web") < layer(&c, "orders"), "{:?}", c.layers);
    let [cycle] = s.cycles.as_slice() else { panic!("one cycle: {:?}", s.cycles) };
    assert_eq!(cycle.blocks, ["orders", "shop.web"]);
}

// ---------- the laws, on every program under the pairs and the plans ----------

/// Every program below `dir`: a directory with a manifest, and one that holds several beside one another, but for the two sides of
/// a pair, a repository of several parts.
fn programs(dir: &Path, out: &mut Vec<PathBuf>) {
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
        programs(&d, out);
    }
}

/// The programs, each with its graph, read once for all the laws.
fn graphs() -> &'static [(String, Graph)] {
    static READ: OnceLock<Vec<(String, Graph)>> = OnceLock::new();
    READ.get_or_init(|| {
        let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
        let mut dirs = vec![];
        for d in ["pairs", "plans"] {
            programs(&tests.join(d), &mut dirs);
        }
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

/// The sets of blocks that say all of a program: its outermost level, the inside of each block of a level, and what each folder
/// and file of it holds, with the rest around them.
fn whole(g: &Graph) -> Vec<Blocks> {
    let h = Hierarchy::of(g);
    let mut out = vec![h.top()];
    out.extend(h.levels().iter().flat_map(|l| l.blocks()).flat_map(|b| &b.holds).filter_map(|id| h.inside(id).ok()));
    let files = g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library).map(|n| Path::new(&n.file));
    let below = |p: &&Path| p.starts_with(&g.project_root);
    let places: BTreeSet<&Path> = files.flat_map(|f| f.ancestors().take_while(below).collect::<Vec<_>>()).collect();
    out.extend(places.into_iter().map(|place| h.folder(&|file| Path::new(file).starts_with(place))));
    out
}

/// Every set of blocks a program has: each level of its picture, and the sets that say all of it.
fn asked(g: &Graph) -> Vec<Blocks> {
    Hierarchy::of(g).levels().into_iter().chain(whole(g)).collect()
}

/// What `law` says is broken, over every program and every set of its blocks.
fn on_every_program(law: impl Fn(&Graph, &Blocks) -> Result<(), String>) {
    let mut broken = vec![];
    for (name, g) in graphs() {
        for blocks in asked(g) {
            if let Err(why) = law(g, &blocks) {
                broken.push(format!("{name}, inside `{}`: {why}", blocks.of()));
            }
        }
    }
    assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
}

/// The blocks of a set are a cut of the program: no two go by one name, the rest of the program included, no id is held by two,
/// and each module of the program stands in one of them but where it was not asked for: a test's, and what lies outside a level
/// that is asked without its rest. A package's own module that holds no code has nothing to stand for in a cut: what it hands on
/// is what its modules hold.
#[test]
fn a_set_of_blocks_cuts_the_program() {
    let mut broken = vec![];
    for (name, g) in graphs() {
        let first = g.parts.first().map_or(g.root.clone(), |p| p.id.clone());
        let levels: Vec<(Blocks, bool)> = Hierarchy::of(g).levels().into_iter().map(|b| (b, false)).collect();
        for (blocks, whole) in levels.into_iter().chain(whole(g).into_iter().map(|b| (b, true))) {
            let all: Vec<&Block> = blocks.blocks().iter().chain(blocks.rest()).collect();
            let (names, ids): (BTreeSet<&str>, BTreeSet<&str>) =
                (all.iter().map(|b| b.name.as_str()).collect(), all.iter().flat_map(|b| &b.holds).map(String::as_str).collect());
            if names.len() < all.len() || ids.len() < all.iter().map(|b| b.holds.len()).sum() {
                broken.push(format!("{name}, inside `{}`: one name or one id for two blocks: {all:?}", blocks.of()));
            }
            let part = |n: &Node| if n.part.is_empty() { first.clone() } else { n.part.clone() };
            let inside = |n: &Node| {
                blocks.of().is_empty() || part(n) == blocks.of() || format!("{}.", n.id).starts_with(&format!("{}.", blocks.of()))
            };
            let below = |m: &str| g.nodes.iter().any(|n| n.kind == NodeKind::Module && n.id.starts_with(&format!("{m}.")));
            let door = |n: &Node| below(&n.id) && n.touches.is_empty() && g.nodes.iter().all(|x| x.id == n.id || x.module != n.id);
            let module = |n: &&Node| n.kind == NodeKind::Module && !n.library && (blocks.tests() || !n.test) && !door(n);
            for n in g.nodes.iter().filter(module) {
                if home(g, &blocks, &n.id).is_none() && (whole || inside(n)) {
                    broken.push(format!("{name}, inside `{}`: `{}` stands in none of {names:?}", blocks.of(), n.id));
                }
            }
        }
    }
    assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
}

/// Whatever blocks a set is made of, it is a cut: no name and no id stands for two blocks, and each id that is given stands in
/// one of them.
#[test]
fn no_set_holds_two_blocks_of_one_name() {
    let name = || prop::sample::select(vec!["web", "shop.web", "web (web)", "the rest", "shop.web$", "a.web"]);
    let ids = || prop::collection::vec(prop::sample::select(vec!["web", "shop.web", "a.web", "shop.web$", "b", "c"]), 0..3);
    let held = prop::collection::vec((name(), ids()), 0..6);
    proptest!(|(held in held, rest in ids())| {
        let strings = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        let given: BTreeSet<&str> = held.iter().flat_map(|(_, ids)| ids).chain(&rest).copied().collect();
        // a block goes by the id it holds, or by a name of its own
        let own = |name: &str, ids: &[&str]| if let [id] = ids { id.to_string() } else { name.to_string() };
        let blocks = held.iter().map(|(name, ids)| Block { name: own(name, ids), holds: strings(ids) }).collect();
        let set = Blocks::new("", blocks, strings(&rest), false);
        let all: Vec<&Block> = set.blocks().iter().chain(set.rest()).collect();
        prop_assert_eq!(all.iter().map(|b| &b.name).collect::<BTreeSet<_>>().len(), all.len(), "{:?}", &all);
        let ids: Vec<&str> = all.iter().flat_map(|b| &b.holds).map(String::as_str).collect();
        prop_assert_eq!(ids.len(), given.len(), "{:?}", &all);
        prop_assert_eq!(ids.into_iter().collect::<BTreeSet<_>>(), given);
    });
}

/// A cycle stands in the outline of a level exactly where `layers` asks about one on it, and its links weigh as much in the
/// finding as in the outline, in the same order: the finding says of each link the number the outline does.
#[test]
fn a_cycle_is_one_exactly_where_layers_asks() {
    let mut met = 0;
    for (name, g) in graphs() {
        let mut outlined: Vec<(BTreeSet<String>, Vec<usize>)> = vec![];
        for level in Hierarchy::of(g).levels() {
            let id = |b: &String| {
                let b = level.blocks().iter().find(|x| x.name == *b).expect("a block of the level");
                if level.of().is_empty() {
                    b.name.clone()
                } else {
                    b.holds[0].clone()
                }
            };
            let cycles = Outline::of(g, &level).cycles;
            outlined.extend(cycles.iter().map(|c| (c.blocks.iter().map(id).collect(), c.links.iter().map(|l| l.uses).collect())));
        }
        // the numbers a finding says, one for each link
        let weight = |line: &String| line.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).next_back();
        let findings = check(g).into_iter().filter(|f| f.principle == "layers");
        let mut asked: Vec<(BTreeSet<String>, Vec<usize>)> = findings
            .map(|f| {
                let links = f.evidence.iter().filter(|e| e.contains('→'));
                (f.about("block").iter().map(|b| b.to_string()).collect(), links.filter_map(weight).collect())
            })
            .collect();
        outlined.sort();
        asked.sort();
        assert_eq!(outlined, asked, "{name}");
        met += asked.len();
    }
    assert!(met > 5, "the pairs hold cycles of every kind: {met}");
}

/// Two blocks are in one cycle exactly where each is reached from the other along the lines, the rest of the program apart; every
/// other line runs from a layer to one below it, and a block stands no lower than its lowest user asks.
#[test]
fn an_order_holds_exactly_where_there_is_no_cycle() {
    on_every_program(|g, blocks| {
        let o = Outline::of(g, blocks);
        let rest: HashSet<&str> = o.blocks.iter().filter(|b| b.rest).map(|b| b.name.as_str()).collect();
        let inner: Vec<&str> = o.blocks.iter().map(|b| b.name.as_str()).filter(|b| !rest.contains(b)).collect();
        let next =
            |a: &str| o.lines.iter().filter(|l| l.from == a).map(|l| l.to.as_str()).filter(|b| !rest.contains(b)).collect::<Vec<_>>();
        let reached = |a: &str| {
            let (mut seen, mut open) = (HashSet::new(), next(a));
            while let Some(b) = open.pop() {
                if seen.insert(b.to_string()) {
                    open.extend(next(b));
                }
            }
            seen
        };
        let reach: HashMap<&str, HashSet<String>> = inner.iter().map(|b| (*b, reached(b))).collect();
        let cycle = |b: &str| o.cycles.iter().position(|c| c.blocks.iter().any(|x| x == b));
        let at = |b: &str| o.layers.iter().position(|l| l.iter().any(|x| x == b));
        for &a in &inner {
            for &b in &inner {
                let round = a != b && reach[a].contains(b) && reach[b].contains(a);
                let one = a != b && cycle(a).is_some() && cycle(a) == cycle(b);
                if round != one {
                    return Err(format!("`{a}` and `{b}`: each reaches the other {round}, in one cycle {one}"));
                }
            }
            if at(a).is_none() {
                return Err(format!("`{a}` stands in no layer: {:?}", o.layers));
            }
        }
        for l in o.lines.iter().filter(|l| !rest.contains(l.from.as_str()) && !rest.contains(l.to.as_str())) {
            let same = cycle(&l.from).is_some() && cycle(&l.from) == cycle(&l.to);
            let ok = if same { at(&l.from) == at(&l.to) } else { at(&l.from) < at(&l.to) };
            if !ok {
                return Err(format!("{} → {} does not run down {:?}", l.from, l.to, o.layers));
            }
        }
        Ok(())
    });
}

/// The interface of a block is empty exactly when no line ends at it. More: each use that crosses into the block names one thing
/// of it, so its names weigh together what the lines into it weigh, and each name what its users' lines say of it.
#[test]
fn an_interface_is_the_image_of_the_lines_into_a_block() {
    on_every_program(|g, blocks| {
        let o = Outline::of(g, blocks);
        for b in &o.blocks {
            let into: Vec<_> = o.lines.iter().filter(|l| l.to == b.name).collect();
            // it offers only what it holds: a piece of the graph, or a name of a module it holds
            let piece =
                |id: &str| if g.node(id).is_some() { id.to_string() } else { id.rsplit_once('.').map_or("", |(m, _)| m).to_string() };
            if let Some(n) = b.interface.iter().find(|n| home(g, blocks, &piece(&n.id)) != Some(b.name.as_str())) {
                return Err(format!("`{}` offers `{}`, which stands in {:?}", b.name, n.id, home(g, blocks, &piece(&n.id))));
            }
            if b.interface.is_empty() != into.is_empty() {
                return Err(format!("`{}` offers {:?}, and {} lines end at it", b.name, b.interface, into.len()));
            }
            let mut by_line: BTreeMap<(&str, &str), usize> = BTreeMap::new();
            for l in &into {
                if l.uses != l.names.iter().map(|n| n.uses).sum::<usize>() {
                    return Err(format!("{} → {} weighs {}, its names {:?}", l.from, l.to, l.uses, l.names));
                }
                for n in &l.names {
                    *by_line.entry((&n.id, &l.from)).or_default() += n.uses;
                }
            }
            let mut by_name: BTreeMap<(&str, &str), usize> = BTreeMap::new();
            for n in &b.interface {
                if n.uses != n.by.iter().map(|u| u.uses).sum::<usize>() {
                    return Err(format!("`{}` is used {} times, by {:?}", n.name, n.uses, n.by));
                }
                by_name.extend(n.by.iter().map(|u| ((n.id.as_str(), u.block.as_str()), u.uses)));
            }
            if by_name != by_line {
                return Err(format!("`{}` offers {by_name:?}, its lines carry {by_line:?}", b.name));
            }
            if !b.interface.windows(2).all(|w| (std::cmp::Reverse(w[0].uses), &w[0].name) <= (std::cmp::Reverse(w[1].uses), &w[1].name)) {
                return Err(format!("`{}`: by use, then by name: {:?}", b.name, b.interface));
            }
        }
        Ok(())
    });
}

/// The uses that count, worked out apart from the engine: by kind, both ends the program's own code and no test (but where
/// `tests` asks for it), and of the names an import brings those no code of the module it stands in uses. Of a constant or an
/// alias the graph holds no use, so its import always counts.
fn counted(g: &Graph, tests: bool) -> Vec<Use> {
    let nodes: HashMap<&str, &Node> = g.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let module = |id: &str| nodes.get(id).map_or("", |n| if n.kind == NodeKind::Module { n.id.as_str() } else { n.module.as_str() });
    let own = |id: &str| nodes.get(id).is_some_and(|n| !n.library && n.kind != NodeKind::External);
    let test = |id: &str| !tests && atlas_engine::test_code(nodes[id], |x| nodes.get(x).copied());
    let all: Vec<_> = g.uses().into_iter().filter(|u| own(u.src) && own(u.dst) && u.kind != EdgeKind::Mutates).collect();
    // what a name stands for: itself and what is in it, and for a package what its module imports from below it
    fn names(target: &str, used: &str, module: &dyn Fn(&str) -> String, imports: &dyn Fn(&str) -> Vec<String>, deep: usize) -> bool {
        let below = format!("{target}.");
        if module(target) != target {
            return used == target || used.starts_with(&below);
        }
        module(used) == target
            || (deep > 0 && imports(target).iter().any(|x| x.starts_with(&below) && names(x, used, module, imports, deep - 1)))
    }
    let pieces = |m: &str| -> Vec<String> {
        all.iter().filter(|u| u.kind == EdgeKind::Imports && u.src == m && u.via.is_none()).map(|u| u.dst.to_string()).collect()
    };
    let named = |target: &str, used: &str| names(target, used, &|x| module(x).to_string(), &pieces, 9);
    let does = |m: &str, target: &str| all.iter().any(|u| u.kind != EdgeKind::Imports && module(u.src) == m && named(target, u.dst));
    all.iter()
        .filter(|u| !test(u.src) && !test(u.dst))
        .filter(|u| u.kind != EdgeKind::Imports || u.via.is_some() || !does(module(u.src), u.dst))
        .map(|u| (u.src.to_string(), u.dst.to_string(), u.kind, u.via.map(str::to_string)))
        .collect()
}

/// The block of `blocks` a piece of the code stands in, worked out apart from the engine: the one that names the innermost of
/// what the piece stands in. `pkg$` is the package's own module.
fn home<'b>(g: &Graph, blocks: &'b Blocks, id: &str) -> Option<&'b str> {
    let n = g.node(id)?;
    let module = if n.kind == NodeKind::Module { n.id.as_str() } else { n.module.as_str() };
    let class = if n.kind == NodeKind::Class { Some(n.id.as_str()) } else { n.cls.as_deref() };
    let inner = class.filter(|c| g.node(c).is_some_and(|c| c.module == module));
    let depth = |held: &str| match held.strip_suffix('$') {
        Some(own) => (own == module).then_some(own.len() + 1),
        None if inner.is_some_and(|c| c == held || c.starts_with(&format!("{held}.")) || c.starts_with(&format!("{held}::")))
            && held.len() > module.len() =>
        {
            Some(held.len() + 1)
        }
        None => (module == held || module.starts_with(&format!("{held}."))).then_some(held.len()),
    };
    let all = blocks.blocks().iter().chain(blocks.rest());
    all.flat_map(|b| b.holds.iter().map(move |h| (b, h))).filter_map(|(b, h)| Some((depth(h)?, b.name.as_str()))).max().map(|(_, b)| b)
}

/// A use: who uses, what, of which kind, and by what it is held or named (`Reliance::via`).
type Use = (String, String, EdgeKind, Option<String>);

/// The weights of the lines, and the functions of each block another block runs.
type Quotient = (BTreeMap<(String, String), usize>, BTreeMap<String, BTreeSet<String>>);

/// What building `class` runs: the function that fills in the value, the class's own or the nearest base's. A function on the
/// class that gives one (`of`, `read`) runs only where it is called.
fn initializer(g: &Graph, class: &str) -> Option<String> {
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

/// The quotient of the uses that count by `block`, worked out apart from the engine.
fn quotient(g: &Graph, tests: bool, block: &dyn Fn(&str) -> Option<String>) -> Quotient {
    let (mut lines, mut runs): Quotient = Default::default();
    let function = |id: &str| g.node(id).is_some_and(|n| matches!(n.kind, NodeKind::Function | NodeKind::Method));
    let apart = |a: &str, b: &str| block(a).zip(block(b)).filter(|(a, b)| a != b);
    for (src, dst, kind, _) in counted(g, tests) {
        let run = match kind {
            EdgeKind::Calls => Some(dst.clone()).filter(|f| function(f)),
            EdgeKind::Instantiates => initializer(g, &dst),
            _ => None,
        };
        if let Some((f, (_, b))) = run.and_then(|f| Some((f.clone(), apart(&src, &f)?))) {
            runs.entry(b).or_default().insert(f);
        }
        if let Some(line) = apart(&src, &dst) {
            *lines.entry(line).or_default() += 1;
        }
    }
    (lines, runs)
}

fn said(o: &Outline) -> Quotient {
    let lines = o.lines.iter().map(|l| ((l.from.clone(), l.to.clone()), l.uses)).collect();
    let runs = o.blocks.iter().filter(|b| b.open.used > 0).map(|b| (b.name.clone(), b.open.functions.iter().cloned().collect())).collect();
    (lines, runs)
}

/// The uses that count are the program's own code's: of the kinds that make one piece depend on another, no test's unless it is
/// asked for, and an import where it is the only trace (`Graph::dependences`), worked out apart from the engine.
#[test]
fn what_counts_is_the_use_and_not_its_trace() {
    for (name, g) in graphs() {
        for tests in [false, true] {
            let dependences = g.dependences(tests);
            let mut said: Vec<Use> =
                dependences.iter().map(|u| (u.src.to_string(), u.dst.to_string(), u.kind, u.via.map(str::to_string))).collect();
            let mut apart = counted(g, tests);
            said.sort();
            apart.sort();
            assert_eq!(said, apart, "{name}, with the tests: {tests}");
        }
    }
}

/// An outline is the quotient of the uses that count by its blocks, the one an image worked out apart from it.
#[test]
fn an_outline_is_the_quotient_of_the_uses() {
    on_every_program(|g, blocks| {
        let apart = quotient(g, blocks.tests(), &|id| home(g, blocks, id).map(str::to_string));
        let o = said(&Outline::of(g, blocks));
        if o != apart {
            Err(format!("it says {o:?}, the uses {apart:?}"))
        } else {
            Ok(())
        }
    });
}

/// Quotients compose: the outline of a coarser set of blocks is the quotient of that of a finer one. Each block of a level is
/// refined into the blocks inside it, with what stands in none of them a block of its own; the lines, names and functions of
/// the finer outline, taken together by the block they refine, are the coarser one's. A name is refined as a block is: a method
/// that goes by itself where its class stands in another block goes by its class where one block holds both.
#[test]
fn the_outline_of_a_coarser_set_is_the_quotient_of_a_finer_one() {
    let refined = std::sync::atomic::AtomicUsize::new(0);
    on_every_program(|g, blocks| {
        let h = Hierarchy::of(g);
        // what a block holds that another block of the set names is that one's (a class beside its module's own code)
        let named: HashSet<&String> = blocks.blocks().iter().chain(blocks.rest()).flat_map(|b| &b.holds).collect();
        let mut coarse_of: BTreeMap<Vec<String>, String> = BTreeMap::new();
        let mut finer = vec![];
        for b in blocks.blocks().iter().chain(blocks.rest()) {
            for id in &b.holds {
                let inside = h.inside(id).map(|i| i.blocks().to_vec()).unwrap_or_default();
                refined.fetch_add(inside.len(), std::sync::atomic::Ordering::Relaxed);
                // each piece named by what it holds, which no other piece of the finer set does
                for holds in
                    inside.into_iter().map(|i| i.holds).filter(|holds| !holds.iter().any(|h| named.contains(h))).chain([vec![id.clone()]])
                {
                    coarse_of.insert(holds.clone(), b.name.clone());
                    finer.push(Block { name: holds.join(" "), holds });
                }
            }
        }
        let coarse = Outline::of(g, blocks);
        let fine = Blocks::new(blocks.of(), finer, vec![], blocks.tests());
        let coarse_of: HashMap<&str, &String> = fine.blocks().iter().map(|f| (f.name.as_str(), &coarse_of[&f.holds])).collect();
        let fine = Outline::of(g, &fine);
        let goes_by = |id: &str| {
            let class = g.node(id).and_then(|n| n.cls.clone()).filter(|c| home(g, blocks, c) == home(g, blocks, id));
            class.unwrap_or(id.to_string())
        };
        let mut lines: BTreeMap<(String, String), BTreeMap<String, usize>> = BTreeMap::new();
        for l in &fine.lines {
            let (a, b) = (coarse_of[l.from.as_str()].clone(), coarse_of[l.to.as_str()].clone());
            if a != b {
                for n in &l.names {
                    *lines.entry((a.clone(), b.clone())).or_default().entry(goes_by(&n.id)).or_default() += n.uses;
                }
            }
        }
        let is: BTreeMap<(String, String), BTreeMap<String, usize>> = coarse
            .lines
            .iter()
            .map(|l| ((l.from.clone(), l.to.clone()), l.names.iter().map(|n| (n.id.clone(), n.uses)).collect()))
            .collect();
        if lines != is {
            return Err(format!("coarser {is:?}, the finer one together {lines:?}"));
        }
        // the functions it holds are the sum of the finer blocks', and those another block runs are run in the finer one too
        for b in &coarse.blocks {
            let parts: Vec<&Outlined> = fine.blocks.iter().filter(|f| *coarse_of[f.name.as_str()] == b.name).collect();
            let run: BTreeSet<&String> = parts.iter().flat_map(|f| &f.open.functions).collect();
            if parts.iter().map(|f| f.open.of).sum::<usize>() != b.open.of || !b.open.functions.iter().all(|f| run.contains(f)) {
                return Err(format!(
                    "`{}` holds {} functions, others run {:?} of them; the finer ones say {run:?}",
                    b.name, b.open.of, b.open.functions
                ));
            }
        }
        Ok(())
    });
    assert!(refined.into_inner() > 100, "the levels have finer ones");
}

/// What enters a place is what the rest of the program uses of the blocks in it: the interface of the closed block. An import that
/// names no more than a package (`from shop import web`) ends at the package itself, which is the place and none of the blocks in
/// it where its own module holds no code.
#[test]
fn what_enters_a_block_is_what_the_rest_uses_inside_it() {
    on_every_program(|g, blocks| {
        let h = Hierarchy::of(g);
        for b in blocks.blocks() {
            let [id] = b.holds.as_slice() else { continue };
            let Ok(inside) = h.inside(id) else { continue };
            // the block closed, everything else around it
            let around = inside.rest().map_or(vec![], |rest| rest.holds.clone());
            let closed = Blocks::new("", vec![Block { name: id.clone(), holds: vec![id.clone()] }], around, inside.tests());
            let (o, i) = (Outline::of(g, &closed), Outline::of(g, &inside));
            let names = |o: &Outline| {
                let mut out: BTreeMap<String, usize> = BTreeMap::new();
                let rest: HashSet<&str> = o.blocks.iter().filter(|b| b.rest).map(|b| b.name.as_str()).collect();
                for l in o.lines.iter().filter(|l| rest.contains(l.from.as_str())) {
                    for n in &l.names {
                        *out.entry(n.id.clone()).or_default() += n.uses;
                    }
                }
                out
            };
            let (mut whole, open) = (names(&o), names(&i));
            if home(g, &inside, id).is_none() {
                whole.remove(id);
            }
            if whole != open {
                return Err(format!("`{}` closed offers {whole:?}, open {open:?}", b.name));
            }
        }
        Ok(())
    });
}

/// The text and the diagram say the outline and no other: every block, every line with how often, and every cycle. The rest and
/// the blocks stand in the text in the order the outline gives them.
#[test]
fn the_text_and_the_diagram_say_the_outline() {
    on_every_program(|g, blocks| {
        let o = Outline::of(g, blocks);
        let (text, diagram) = (o.text(&Look::plain()), o.mermaid());
        let mut at = 0;
        for b in &o.blocks {
            let head = format!("\n\n{}", b.name);
            let ends = |i: usize| ["\n", " · "].iter().any(|after| text[i + head.len()..].starts_with(after));
            let next = text[at..].match_indices(&head).map(|(i, _)| at + i).find(|i| ends(*i));
            at = next.ok_or(format!("the text does not say `{}` in its place:\n{text}", b.name))?;
            let said = text[at + 2..].split("\n\n").next().unwrap_or_default();
            let uses = said.lines().find_map(|l| l.strip_prefix("  uses ")).unwrap_or_default();
            let said: BTreeSet<&str> = uses.trim().split(", ").filter(|u| !u.is_empty()).collect();
            let lines: Vec<String> = o.lines.iter().filter(|l| l.from == b.name).map(|l| format!("{} {}", l.to, l.uses)).collect();
            if said != lines.iter().map(String::as_str).collect() {
                return Err(format!("`{}` uses {lines:?}, and the text says {said:?}", b.name));
            }
        }
        let count = |what: &str| diagram.lines().filter(|l| l.contains(what)).count();
        let against = o.cycles.iter().flat_map(|c| &c.links).filter(|l| l.against).count();
        if (count("[\""), count("-->"), count("linkStyle")) != (o.blocks.len(), o.lines.len(), against) {
            return Err(format!("the diagram draws another outline:\n{diagram}"));
        }
        match o.cycles.iter().find(|c| !text.contains(&c.blocks.join(" ⇄ "))) {
            Some(c) => Err(format!("the text does not say the cycle {:?}:\n{text}", c.blocks)),
            None => Ok(()),
        }
    });
}
