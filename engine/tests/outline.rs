//! The outline: what the blocks of a program use of one another (`docs/reference/mathematics.md`, "Uses", "Outline",
//! "Interface of a block" and "One direction"). The laws are asked of every program under `pairs` and `plans`, at every
//! level its picture has; the pair `pairs/outline` holds, in each language, what an outline lays bare.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use atlas_engine::look::Look;
use atlas_engine::outline::{Block, Blocks, Hierarchy, Outline, Outlined, GLANCE};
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
/// language, which goes on into the second line, and stops where the sentence does. What stands before the tariff's and is no
/// word about it does not hide it: a licence, a line to a tool, a title. A title of the imports is no word about the desk. A
/// project is for what the package of its name is for, whatever stands beside that package.
#[test]
fn a_block_is_for_what_its_first_sentence_says() {
    for language in ["python", "rust", "typescript"] {
        let o = top(&post(language).clean);
        assert_eq!(block(&o, "parcels").doc, "Parcels, and how a line of text says one.", "{language}");
        assert_eq!(block(&o, "tariff").doc, "What a parcel costs.", "{language}");
    }
    let desk = post("typescript").clean;
    let counter = desk.nodes.iter().find(|n| n.kind == NodeKind::Module && n.id.ends_with("counter")).expect("the desk's module");
    assert_eq!(counter.doc, "");
    let nested = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs/outline/nested/clean");
    let project = top(&analyze_repo(&[nested], &Options::default()).expect("reads both parts"));
    assert_eq!(block(&project, "shop").holds, ["shop", "timers"], "the project holds more than its package");
    assert_eq!(block(&project, "shop").doc, "A shop: its orders, and the page that shows them.");
}

proptest! {
    /// Where an author wraps a line says nothing: the first sentence is the same however its paragraph is wrapped, whatever title
    /// stands above it and whatever sentences, paragraphs and lists come after it, and nothing of it is left out: a point in a
    /// name, in code or behind an abbreviation ends no sentence, and behind the last of a row of letters it does.
    #[test]
    fn a_first_sentence_is_one_however_it_is_wrapped(
        words in proptest::collection::vec("[a-z]{1,8}(, [a-z]{2,5}|\\.[a-z]{2}| \\(e\\.g\\. [a-z]{3}\\)| `[A-Z][a-z]+\\.[a-z]+`| `[a-z]+\\. [A-Z][a-z]+`| ``[a-z]`\\. [A-Z]``| (Dr|[A-Z])\\. [A-Z][a-z]+| et al\\. [A-Z][a-z]+| \\(?(Fig|No)\\. [0-9])?", 1..14),
        title in prop_oneof![
            Just(""), Just("# Parcels\n\n"), Just("post.parcels\n~~~~~~~~~~~~\n\n"), Just("Parcels\n-------\n"),
            Just("=======\nParcels\n=======\n\n"),
        ],
        breaks in proptest::collection::vec(any::<bool>(), 40),
        last in prop_oneof![Just("it"), Just("N, S or V"), Just("S and V"), Just("`x.y.`")],
        ends in prop_oneof![Just("."), Just("!"), Just("?"), Just("")],
        after in prop_oneof![Just(""), Just("\n\nMore of it."), Just("\n- a list"), Just("\n@param it"), Just("\n:param it: that"), Just("\nArgs:\n    it: that")],
        second in any::<bool>(),
    ) {
        let sentence = format!("The {} of {last}{ends}", words.join(" "));
        let more = if second && !ends.is_empty() { " Then more of it." } else { "" };
        let mut at = breaks.iter().cycle();
        let wrapped: String = format!("{sentence}{more}").chars().map(|c| if c == ' ' && *at.next().unwrap() { '\n' } else { c }).collect();
        prop_assert_eq!(atlas_engine::tree::first_sentence(&format!("\n{title}{wrapped}{after}")), sentence);
    }
}

/// An import is the trace of a use: each name it brings counts where no code of the importing module uses what that name names,
/// and only there. The clean desk imports from the packages that hand them on `Parcel`, its reader, `Tariff` and the name of the
/// currency, and its code uses each of them, the constant as the class: so the lines weigh those uses, and no import beside them. The
/// shortcut's desk imports the bound of a weight from the module it stands in as well, which its code reads.
fn an_import_counts_where_it_is_the_only_trace(language: &str) {
    let p = post(language);
    let uses = |g: &Graph, to: &str| {
        let into = format!("post.{to}.");
        let from = |e: &&atlas_engine::Edge| e.kind != EdgeKind::Imports && e.src.starts_with("post.desk") && e.dst.starts_with(&into);
        g.edges.iter().filter(from).count()
    };
    let (c, s) = (top(&p.clean), top(&p.shortcut));
    assert_eq!(weight(&c, "desk", "parcels"), uses(&p.clean, "parcels"), "{language}: both names are used");
    assert_eq!(weight(&c, "desk", "tariff"), uses(&p.clean, "tariff"), "{language}: the currency among them");
    assert_eq!(weight(&s, "desk", "tariff"), uses(&p.shortcut, "tariff"), "{language}: the currency and the bound");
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

/// What a package hands on is one name with where it is written, however it hands it on: by its name, by a star or a glob, and
/// through as many modules as do. The till asks the shop's core for all it needs, and each name stands in the core's interface
/// once, by where it is written. `settings` is the value and no module, though the module it is written in has the same name: the
/// shop's door names it there, by a star in the shortcut, the till where it is handed on, and it is one name with two uses. A name the package brings in and
/// then sets itself is its own.
#[test]
fn a_name_handed_on_is_where_it_is_written() {
    let written = |g: &Graph| -> BTreeMap<String, usize> {
        let names = block(&top(g), "core").interface.iter().map(|n| (n.id.clone(), n.uses)).collect::<BTreeMap<_, _>>();
        names.into_iter().map(|(id, uses)| (id.trim_start_matches("shop.core.").to_string(), uses)).collect()
    };
    let is = |names: &[(&str, usize)]| -> BTreeMap<String, usize> { names.iter().map(|(n, uses)| (n.to_string(), *uses)).collect() };
    let (python, rust) = (common::pair("outline/handed/python"), common::pair("outline/handed/rust"));
    let settings = ("settings.settings", 2);
    let clean = [("money.CURRENCY", 1), ("money.VAT", 1), ("money.Unpriced", 1), ("money.priced", 1), settings];
    assert_eq!(written(&python.clean), is(&clean));
    let shortcut = [("coins.CURRENCY", 1), ("VAT", 1), ("faults.Unpriced", 1), ("money.priced", 1), settings];
    assert_eq!(written(&python.shortcut), is(&shortcut));
    assert_eq!(written(&rust.clean), is(&[("money.CURRENCY", 1), ("money.VAT", 1), ("money.Price", 1), settings]));
    assert_eq!(written(&rust.shortcut), is(&[("coins.CURRENCY", 1), ("money.VAT", 1), ("amounts.Price", 1), settings]));
}

/// The blocks of a place cover every end of every use in it, so a package's own module is one where a use starts or ends in it,
/// also where it holds no code. The core of the clean shop only hands on, and is none. The shortcut's writes two values, one it
/// makes of what `money` writes, and `money` takes the other back: they use one another, which `layers` asks about. Such a block
/// holds no functions and says the purpose of its package. The shop's own module writes a version that only a test takes, so in
/// the clean shop it is no block; the shortcut's writes the name the till says, and is one.
#[test]
fn a_package_s_own_module_is_a_block_where_a_use_ends_in_it() {
    let shop = common::pair("outline/handed/python");
    let core = |g: &Graph| Outline::of(g, &Hierarchy::of(g).inside("core").expect("the core"));
    let (c, s) = (core(&shop.clean), core(&shop.shortcut));
    // in Rust the core hands on a name of a module that goes by the same name (`pub mod settings; pub use settings::settings`)
    for c in [&c, &core(&common::pair("outline/handed/rust").clean)] {
        assert!(!names_of(&c.blocks).contains(&"core itself"), "{:?}", names_of(&c.blocks));
    }
    let own = block(&s, "core itself");
    assert_eq!((own.doc.as_str(), own.open.of), ("What the whole shop agrees on.", 0));
    assert_eq!(interface(&s, "core itself"), BTreeSet::from(["PLACES".to_string(), "VAT".to_string()]));
    assert_eq!(s.lines.iter().filter(|l| l.from == "core itself").map(|l| l.to.as_str()).collect::<Vec<_>>(), ["money"]);
    let cycles = |o: &Outline| o.cycles.iter().map(|c| c.blocks.clone()).collect::<Vec<_>>();
    assert_eq!((cycles(&c), cycles(&s)), (vec![], vec![vec!["core itself".to_string(), "money".to_string()]]));
    let asks = |g: &Graph| check(g).iter().filter(|f| f.principle == "layers").count();
    assert_eq!((asks(&shop.clean), asks(&shop.shortcut)), (0, 1));
    let blocks = |g: &Graph| top(g).blocks.into_iter().map(|b| b.name).collect::<BTreeSet<_>>();
    assert_eq!(blocks(&shop.clean), BTreeSet::from(["core", "door", "till"].map(String::from)));
    assert_eq!(blocks(&shop.shortcut), BTreeSet::from(["core", "door", "shop itself", "till"].map(String::from)));
}

/// The post office in one language, with the doors of its two packages: where the tariff's own module is written and what stands
/// above its body, and, file by file, the text that names the packages at their doors with the text that names each thing where it
/// is written, and leaves the parcels no door. `forms` are the bodies that hand on what the tariff offers, each with the body that
/// says the same and hands nothing on: none, or the code beside it, which uses one of the names.
struct Doors {
    language: &'static str,
    tariff: (&'static str, &'static str),
    past: &'static [(&'static str, &'static [(&'static str, &'static str)])],
    forms: &'static [(&'static str, &'static str)],
}

const DOORS: [Doors; 3] = [
    Doors {
        language: "python",
        tariff: ("src/post/tariff/__init__.py", "\"\"\"What a parcel costs.\"\"\"\n\n"),
        past: &[
            (
                "src/post/desk/counter.py",
                &[
                    ("post.parcels import Parcel, ", "post.parcels.parcel import Parcel\nfrom post.parcels.reader import "),
                    ("post.tariff import", "post.tariff.table import"),
                ],
            ),
            ("src/post/parcels/parcel.py", &[("post.tariff import", "post.tariff.table import")]),
            (
                "src/post/parcels/__init__.py",
                &[
                    ("from post.parcels.parcel import Parcel\nfrom post.parcels.reader import read_parcel\n", ""),
                    ("__all__ = [\"Parcel\", \"read_parcel\"]\n", ""),
                ],
            ),
        ],
        forms: &[
            ("from post.tariff.table import CURRENCY, Tariff\n\n__all__ = [\"CURRENCY\", \"Tariff\"]\n", ""),
            ("from .table import CURRENCY, Tariff\n", ""),
            ("from .table import *\n", ""),
            ("from .table import CURRENCY as CURRENCY, Tariff as Tariff\n", ""),
            (
                "from .table import CURRENCY, Tariff\n\n\ndef said() -> str:\n    return f\"in {CURRENCY}\"\n",
                "from .table import CURRENCY\n\n\ndef said() -> str:\n    return f\"in {CURRENCY}\"\n",
            ),
        ],
    },
    Doors {
        language: "rust",
        tariff: ("src/tariff/mod.rs", "//! What a parcel costs.\n\npub mod limits;\npub mod table;\n\n"),
        past: &[
            (
                "src/desk/counter.rs",
                &[
                    ("crate::parcels::{read_parcel, Parcel}", "crate::parcels::{parcel::Parcel, reader::read_parcel}"),
                    ("crate::tariff::{", "crate::tariff::table::{"),
                ],
            ),
            ("src/parcels/parcel.rs", &[("crate::tariff::Tariff", "crate::tariff::table::Tariff")]),
            (
                "src/parcels/mod.rs",
                &[
                    ("mod parcel;\nmod reader;", "pub mod parcel;\npub mod reader;"),
                    ("pub use parcel::Parcel;\npub use reader::read_parcel;\n", ""),
                ],
            ),
        ],
        forms: &[
            ("pub use table::{Tariff, CURRENCY};\n", ""),
            ("pub(crate) use table::{Tariff, CURRENCY};\n", ""),
            ("pub use table::*;\n", ""),
            (
                "pub use table::{Tariff, CURRENCY};\n\npub fn said() -> String {\n    format!(\"in {CURRENCY}\")\n}\n",
                "use table::CURRENCY;\n\npub fn said() -> String {\n    format!(\"in {CURRENCY}\")\n}\n",
            ),
        ],
    },
    Doors {
        language: "typescript",
        tariff: ("src/tariff/index.ts", "/** What a parcel costs. */\n"),
        past: &[
            (
                "src/desk/counter.ts",
                &[
                    (
                        "{ type Parcel, readParcel } from \"../parcels/index.js\"",
                        "type { Parcel } from \"../parcels/parcel.js\";\nimport { readParcel } from \"../parcels/reader.js\"",
                    ),
                    ("tariff/index.js", "tariff/table.js"),
                ],
            ),
            ("src/parcels/parcel.ts", &[("tariff/index.js", "tariff/table.js")]),
            (
                "src/parcels/index.ts",
                &[("export { Parcel } from \"./parcel.js\";\nexport { readParcel } from \"./reader.js\";\n", "")],
            ),
        ],
        forms: &[
            ("export { Tariff } from \"./table.js\";\n", ""),
            ("export * from \"./table.js\";\n", ""),
            ("import { Tariff } from \"./table.js\";\n\nexport { Tariff };\n", ""),
            (
                "import { Tariff } from \"./table.js\";\n\nexport { Tariff };\n\nexport function usual(): Tariff {\n  return new Tariff(1);\n}\n",
                "import { Tariff } from \"./table.js\";\n\nexport function usual(): Tariff {\n  return new Tariff(1);\n}\n",
            ),
        ],
    },
];

impl Doors {
    /// The post office with `body` in the tariff's own module, which who uses the packages asks at their doors, or, `past` them,
    /// where each name is written.
    fn read(&self, body: &str, past: bool) -> Graph {
        let pair = format!("outline/{}", self.language);
        let clean = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pairs").join(&pair).join("clean");
        let mut files = vec![(self.tariff.0, format!("{}{body}", self.tariff.1))];
        for (file, edits) in self.past.iter().filter(|_| past) {
            // git may lay the pair out with the platform's line ends
            let text = std::fs::read_to_string(clean.join(file)).expect("reads a file of the pair").replace("\r\n", "\n");
            let edited = edits.iter().fold(text, |text, (at_door, inside)| {
                assert!(text.contains(at_door), "{file} says {at_door:?}");
                text.replace(at_door, inside)
            });
            files.push((file, edited));
        }
        common::pair_with(&pair, "clean", &files)
    }
}

/// To hand a name on is no use, on either side: a door is an identity, which a composition passes by. The post office asked at the
/// doors of its packages, and the same one asked where each name is written, have one outline at every level: the uses between the
/// other blocks, what each offers, how much of each is open, and no block for the door. They differ in the names the packages
/// export and in nothing else, whichever of its language's forms a door is written in, and also where the door holds code of its
/// own: that uses what it uses, and what is handed on beside it adds nothing.
#[test]
fn a_door_that_hands_names_on_changes_no_use() {
    // every outline of the program but for its entries, and the names it exports
    let told = |g: &Graph| -> (BTreeMap<String, serde_json::Value>, BTreeSet<String>) {
        let h = Hierarchy::of(g);
        let levels = h.levels();
        let ids: BTreeSet<&String> = levels.iter().flat_map(|l| l.blocks()).flat_map(|b| &b.holds).collect();
        let inside: Vec<Blocks> = ids.iter().filter_map(|id| h.inside(id).ok()).collect();
        let outlines = levels.iter().chain(&inside).map(|blocks| {
            let mut o = Outline::of(g, blocks);
            o.blocks.iter_mut().for_each(|b| b.entries.clear());
            (format!("{} {:?}", o.of, names_of(&o.blocks)), serde_json::to_value(o).expect("an outline is data"))
        });
        let exports = g.nodes.iter().filter(|n| n.entry.as_ref().is_some_and(|e| e.kind == EntryKind::Export)).map(|n| n.id.clone());
        (outlines.collect(), exports.collect())
    };
    // the first place two pieces of data differ at
    fn apart(a: &serde_json::Value, b: &serde_json::Value, at: &str) -> Option<String> {
        use serde_json::Value::{Array, Object};
        match (a, b) {
            _ if a == b => None,
            (Object(x), Object(y)) if x.keys().eq(y.keys()) => x.iter().find_map(|(k, v)| apart(v, &y[k], &format!("{at}/{k}"))),
            (Array(x), Array(y)) if x.len() == y.len() => (0..x.len()).find_map(|i| apart(&x[i], &y[i], &format!("{at}/{i}"))),
            _ => Some(format!("{at}: with the door {a}, without {b}")),
        }
    }
    let mut broken = vec![];
    for doors in &DOORS {
        let language = doors.language;
        for (door, without) in doors.forms {
            let ((with, exported), (without, fewer)) = (told(&doors.read(door, false)), told(&doors.read(without, true)));
            for at in with.keys().chain(without.keys()).collect::<BTreeSet<_>>() {
                let why = with.get(at).zip(without.get(at)).map_or(Some("not in both".to_string()), |(a, b)| apart(a, b, ""));
                broken.extend(why.map(|why| format!("{language}, {door:?}, inside {at}{why}")));
            }
            assert!(fewer.is_subset(&exported), "{language}: {fewer:?} of {exported:?}");
        }
    }
    assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
}

/// What an import of a package's own module is, by what the module does with it (`mathematics.md`, "Uses"). It hands on what it
/// gives a second address and neither reads nor sets anew. Where the module reads the name, sets it anew or keeps it to itself,
/// and where the import names a module by the address it has, there is a use, told by what it names: by the code that reads the name, and
/// where none does by the import. A star or a glob is a use beside it where the module it takes every name of only hands on the name that
/// is read. In a module that is no package's own, the author says what it hands on.
#[test]
fn an_import_that_only_hands_on_is_no_use() {
    let (table, limits) = ("post.tariff.table", "post.tariff.limits");
    let (currency, heaviest) = ("post.tariff.table CURRENCY", "post.tariff.limits HEAVIEST");
    let uses = |g: Graph, module: &str| -> Vec<String> {
        let of: Vec<_> = g.dependences(false).into_iter().filter(|u| g.node(u.src).is_some_and(|n| n.module == module)).collect();
        of.iter().map(|u| u.value().map_or(u.dst.to_string(), |value| format!("{} {value}", u.dst))).collect()
    };
    let python: [(&str, &[&str]); 17] = [
        ("from .table import CURRENCY\n", &[]),
        ("from .table import CURRENCY as COIN\n", &[]),
        ("from .table import *\n", &[]),
        ("from . import limits as bounds\n", &[]),
        ("from .table import CURRENCY\n\nSAID = f\"in {CURRENCY}\"\n", &[currency]),
        ("from .table import *\n\nSAID = f\"in {CURRENCY}\"\n", &[currency]),
        ("from .table import CURRENCY\n\nCURRENCY = \"francs\"\n", &[currency]),
        ("from .table import CURRENCY\n\nif CURRENCY := \"francs\":\n    pass\n", &[currency]),
        ("from .table import CURRENCY\n\n\ndef CURRENCY():\n    return 1\n", &[currency]),
        ("from .table import CURRENCY\n\n\ndef said(CURRENCY):\n    return CURRENCY\n", &[]),
        ("from .table import CURRENCY\n\nSAID = dict(CURRENCY=1)\n", &[]),
        ("from .table import *\n\nSAID = HEAVIEST\n", &[table, heaviest]),
        ("from .table import *\nfrom .limits import HEAVIEST as CURRENCY\n\nSAID = CURRENCY\n", &[heaviest]),
        ("def said():\n    from .table import CURRENCY\n", &[currency]),
        ("from .table import CURRENCY\n\n\ndef said():\n    from .table import CURRENCY\n", &[currency]),
        ("from . import limits\n", &[limits]),
        ("import post.tariff.limits\n", &[limits]),
    ];
    for (body, said) in python {
        assert_eq!(uses(DOORS[0].read(body, false), "post.tariff"), said, "{body}");
    }
    let rust: [(&str, &[&str]); 23] = [
        ("pub use table::CURRENCY;\n", &[]),
        ("pub(super) use table::CURRENCY as COIN;\n", &[]),
        ("pub use table::*;\n", &[]),
        ("pub use table::CURRENCY;\n\npub fn said(of: &super::CURRENCY) {}\n", &["post CURRENCY"]),
        ("use table::CURRENCY;\n", &[currency]),
        ("pub(self) use table::CURRENCY;\n", &[currency]),
        ("pub use table::CURRENCY;\n\npub const SAID: &str = CURRENCY;\n", &[currency]),
        ("pub use table::CURRENCY;\n\npub fn said() -> String {\n    format!(\"in {CURRENCY}\")\n}\n", &[currency]),
        ("pub use table::CURRENCY;\n\npub const SAID: &str = self::CURRENCY;\n", &[currency]),
        ("pub use table::CURRENCY;\n\npub fn said(of: &super::Said) -> String {\n    format!(\"{}\", of.CURRENCY)\n}\n", &["post Said"]),
        ("mod CURRENCY;\n\npub use table::CURRENCY;\n", &[]),
        ("feature! {\n    pub use table::{CURRENCY, Tariff as Rate};\n}\n", &[]),
        ("feature! {\n    pub const SAID: &str = table::CURRENCY;\n}\n", &[currency]),
        ("pub use table::CURRENCY;\n\npub fn said() -> u8 {\n    let CURRENCY = 1;\n    CURRENCY\n}\n", &[]),
        ("pub use table::CURRENCY;\n\npub fn said(CURRENCY: u8) -> u8 {\n    CURRENCY\n}\n", &[]),
        ("pub use table::CURRENCY;\n\npub fn said() -> Option<u8> {\n    Some(1).map(|CURRENCY| CURRENCY)\n}\n", &[]),
        ("pub use table::CURRENCY;\n\npub fn said() -> &'static str {\n    let said = CURRENCY;\n    said\n}\n", &[currency]),
        (
            "pub use table::CURRENCY as Coin;\n\npub fn said(of: super::Pair) {\n    let super::Pair(Coin { .. }, _) = of;\n}\n",
            &["post Pair", currency],
        ),
        ("pub use table::CURRENCY;\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    const SAID: &str = CURRENCY;\n}\n", &[]),
        ("pub use table::*;\n\npub const SAID: &str = CURRENCY;\n", &[currency]),
        ("pub use table::*;\n\npub const CURRENCY: &str = \"francs\";\npub const SAID: &str = CURRENCY;\n", &[]),
        ("pub use table::*;\nuse limits::HEAVIEST as CURRENCY;\n\npub const SAID: f64 = CURRENCY;\n", &[heaviest]),
        ("pub use table::*;\nuse limits::HEAVIEST;\n\npub const SAID: f64 = HEAVIEST;\n", &[heaviest]),
    ];
    for (body, said) in rust {
        assert_eq!(uses(DOORS[1].read(body, false), "post.tariff"), said, "{body}");
    }
    let plain: [(&str, &[&str]); 5] = [
        ("from post.tariff import CURRENCY\n", &[currency]),
        ("from post.tariff import CURRENCY\n\n__all__ = [\"CURRENCY\"]\n", &[]),
        ("from post.tariff import CURRENCY as CURRENCY\n", &[]),
        ("from post.tariff.table import *\n", &[table]),
        ("from post.tariff.table import *\n\n__all__ = [\"CURRENCY\"]\n", &[]),
    ];
    for (body, said) in plain {
        let limits = ("src/post/tariff/limits.py", format!("{body}\nHEAVIEST = 30.0\n"));
        assert_eq!(uses(common::pair_with("outline/python", "clean", &[limits]), "post.tariff.limits"), said, "{body}");
    }
    // the door takes all that `limits` has: what a name its code reads is brought by, where `limits` hands it on in its turn
    let python = "from .limits import *\n\nSAID = CURRENCY\n";
    let rust = "pub use limits::*;\n\npub const SAID: &str = CURRENCY;\n";
    let outcome = "pub use limits::*;\n\npub fn said() -> Result<u8, u8> {\n    Ok(1)\n}\n";
    let in_turn: [(&Doors, &str, &str, &str, &[&str]); 5] = [
        (&DOORS[0], python, "src/post/tariff/limits.py", "from post.tariff.table import *\n", &[limits, currency]),
        (&DOORS[1], rust, "src/tariff/limits.rs", "pub use super::table::*;\n", &[limits, currency]),
        (&DOORS[1], rust, "src/tariff/limits.rs", "pub use super::table::CURRENCY;\n", &[limits, currency]),
        (&DOORS[1], outcome, "src/tariff/limits.rs", "pub use super::table::Tariff as Result;\n", &[limits, "post.tariff.table.Tariff"]),
        (&DOORS[1], outcome, "src/tariff/limits.rs", "use super::table::Tariff as Result;\n", &[]),
    ];
    for (doors, body, file, text, said) in in_turn {
        let files = [(doors.tariff.0, format!("{}{body}", doors.tariff.1)), (file, text.to_string())];
        let g = common::pair_with(&format!("outline/{}", doors.language), "clean", &files);
        assert_eq!(uses(g, "post.tariff"), said, "{body} of {text}");
    }
}

// ---------- what a body reads ----------

/// Definitions that use what the module `base` writes, in one language, each beside what it uses: `~` stands before each name of
/// `base`, for how the module that holds the definition writes it.
struct Reads {
    language: &'static str,
    /// The file of a module of the package, and how another module of it takes names of `base` (`{}`), or takes `base` and names one by it.
    file: &'static str,
    by_name: &'static str,
    by_module: (&'static str, &'static str),
    /// The files of the package beside its modules.
    around: &'static [(&'static str, &'static str)],
    /// What `base` writes: a constant, an alias, a function, two classes and an enum, each read as a value somewhere below.
    base: &'static str,
    /// The definitions of a function `f`, which read a name in a way of the language, or do more with it than read it.
    forms: &'static [(&'static str, &'static [&'static str])],
    /// Those that hide a name of `base` by one of their own, which they read.
    hidden: &'static [&'static str],
    /// The definitions in which a constant `~LIMIT` may as well be the function that gives it, `~limit()`: several of a module, and code
    /// of the module's own.
    constant: &'static [&'static str],
    /// A value `SEEN` that a function of its module changes, and an `f` that reads it.
    kept: &'static str,
}

const READS: [Reads; 3] = [
    Reads {
        language: "python",
        file: "pack/{}.py",
        by_name: "from pack.base import {}\n\n\n",
        by_module: ("from pack import base\n\n\n", "base."),
        around: &[("pyproject.toml", "[project]\nname = \"pack\"\nversion = \"0.1.0\"\n"), ("pack/__init__.py", "")],
        base: "from enum import Enum\n\nLIMIT = 3\nMoney = int\n\n\nclass Bad(Exception):\n    pass\n\n\nclass Shape:\n    side: int = 1\n\n    @classmethod\n    def of(cls, side: int) -> \"Shape\":\n        return cls()\n\n\nclass Role(Enum):\n    ADMIN = 1\n\n\ndef key(x: int) -> int:\n    return -x\n\n\ndef traced(f):\n    return f\n\n\ndef named(x: int):\n    return traced\n",
        forms: &[
            ("f = ~Shape | ~Bad\n", &["Bad", "Shape"]),
            ("def f(x: int) -> bool:\n    return x > ~LIMIT\n", &["LIMIT"]),
            ("def f(x: int) -> str:\n    return f\"{x} of {~LIMIT}\"\n", &["LIMIT"]),
            ("def f(x: int = ~LIMIT) -> int:\n    return x\n", &["LIMIT"]),
            ("def f(xs: list[int]) -> list[int]:\n    return [x for x in xs if x < ~LIMIT]\n", &["LIMIT"]),
            ("def f(xs: list[int]) -> list[int]:\n    return sorted(xs, key=lambda x: x % ~LIMIT)\n", &["LIMIT"]),
            ("def f(x: int) -> int:\n    def more() -> int:\n        return x + ~LIMIT\n\n    return more()\n", &["LIMIT"]),
            ("def f(x: int) -> int:\n    limit = ~LIMIT\n    limit += ~LIMIT\n    return limit\n", &["LIMIT"]),
            ("def f(x: ~Money) -> int:\n    return x\n", &["Money"]),
            ("def f(x: int) -> \"list[~Money]\":\n    return [x]\n", &["Money"]),
            ("def f(x: dict[~Shape, int]) -> int:\n    return len(x)\n", &["Shape"]),
            ("def f(x: int) -> int:\n    y: ~Money = x\n    return y\n", &["Money"]),
            ("def f(x: int) -> int:\n    try:\n        return x\n    except ~Bad as why:\n        return len(str(why))\n", &["Bad"]),
            ("def f(x: object) -> bool:\n    return isinstance(x, ~Shape)\n", &["Shape"]),
            ("def f(x: object) -> bool:\n    match x:\n        case ~Shape(side=1):\n            return True\n    return False\n", &["Shape"]),
            ("def f(x: ~Shape) -> bool:\n    return isinstance(x, ~Shape)\n", &["Shape"]),
            ("def f(x: int) -> bool:\n    return x == ~Role.ADMIN\n", &["Role"]),
            ("def f(x: object) -> bool:\n    match x:\n        case ~Role.ADMIN:\n            return True\n    return False\n", &["Role"]),
            ("def f(xs: list[int]) -> list[int]:\n    return sorted(xs, key=~key)\n", &["key"]),
            ("def f(x: int) -> object:\n    return {\"by\": ~key}\n", &["key"]),
            ("def f(xs: list[int]) -> list[int]:\n    return sorted(xs, key=~key) + [~key(1)]\n", &["key"]),
            ("def f(x: int) -> object:\n    return [~Shape(), ~Shape, isinstance(x, ~Shape)]\n", &["Shape"]),
            ("@~traced\ndef f(x: int) -> int:\n    return x\n", &["traced"]),
            ("@~named(~LIMIT)\ndef f(x: int) -> int:\n    return x\n", &["LIMIT", "named"]),
            ("class f:\n    top = ~LIMIT\n", &["LIMIT"]),
            ("class f(~Shape):\n    def more(self) -> int:\n        return ~LIMIT\n", &["LIMIT", "Shape"]),
            ("def f(LIMIT: int = ~LIMIT) -> int:\n    return LIMIT\n", &["LIMIT"]),
            // a method sees past its class
            ("class f:\n    LIMIT = 0\n\n    def many(self, x: int) -> bool:\n        return x > ~LIMIT\n", &["LIMIT"]),
        ],
        hidden: &[
            "def f(LIMIT: int) -> int:\n    return LIMIT\n",
            "def f(x: int) -> int:\n    LIMIT = x\n    return LIMIT\n",
            "def f(xs: list[int]) -> int:\n    for LIMIT in xs:\n        return LIMIT\n    return 0\n",
            "def f(xs: list[int]) -> list[int]:\n    return [LIMIT for LIMIT in xs]\n",
            "def f(xs: list[int]) -> list[int]:\n    return sorted(xs, key=lambda LIMIT: -LIMIT)\n",
            "def f(LIMIT: int) -> object:\n    return lambda x: x + LIMIT\n",
            "def f(LIMIT: int) -> int:\n    def more() -> int:\n        return LIMIT\n\n    return more()\n",
            "def f(x: str) -> str:\n    with open(x) as LIMIT:\n        return LIMIT.read()\n",
            "def f(x: int) -> str:\n    try:\n        return str(x)\n    except ValueError as LIMIT:\n        return str(LIMIT)\n",
            "def f(x: int) -> int:\n    if (LIMIT := x) > 1:\n        return LIMIT\n    return 0\n",
            "def f(x: object) -> object:\n    match x:\n        case [LIMIT]:\n            return LIMIT\n    return x\n",
            "def f(x: int) -> int:\n    def key(y: int) -> int:\n        return y\n\n    return max([x], key=key)\n",
            "def f(x: object) -> object:\n    return dict(LIMIT=x.LIMIT)\n",
            "from typing import Literal\n\n\ndef f(by: Literal[\"key\", \"row\"]) -> int:\n    return 1\n",
        ],
        constant: &[
            "def f(x: int) -> bool:\n    return x > ~LIMIT\n\n\ndef g(x: int) -> str:\n    return f\"{x + ~LIMIT} of {~LIMIT}\"\n",
            "class Line:\n    def many(self, x: int) -> bool:\n        return x > ~LIMIT\n\n    def few(self, x: int) -> bool:\n        return x < ~LIMIT\n",
            "TOP = ~LIMIT + 1\n\n\ndef f(x: int) -> int:\n    return x * ~LIMIT\n",
        ],
        kept: "SEEN: list[int] = []\n\n\ndef tell(x: int) -> None:\n    SEEN.append(x)\n\n\ndef f() -> int:\n    return len(SEEN)\n",
    },
    Reads {
        language: "rust",
        file: "src/{}.rs",
        by_name: "use crate::base::{{}};\n\n",
        by_module: ("use crate::base;\n\n", "base::"),
        around: &[
            ("Cargo.toml", "[package]\nname = \"pack\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ],
        base: "pub const LIMIT: i32 = 3;\npub static SAID: &str = \"in\";\npub type Money = i32;\n\npub trait Told {\n    fn told(&self) -> i32 {\n        1\n    }\n}\n\npub struct Shape {\n    pub side: i32,\n}\n\npub enum Role {\n    Admin,\n    Guest,\n}\n\npub fn key(x: i32) -> i32 {\n    -x\n}\n",
        forms: &[
            ("pub fn f(x: i32) -> bool {\n    x > ~LIMIT\n}\n", &["LIMIT"]),
            ("pub fn f(x: i32) -> String {\n    format!(\"{} of {}\", x, ~LIMIT)\n}\n", &["LIMIT"]),
            ("pub fn f(x: i32) {\n    assert!(x < ~LIMIT);\n}\n", &["LIMIT"]),
            ("pub fn f(x: i32) -> i32 {\n    let base = ~LIMIT;\n    x * base\n}\n", &["LIMIT"]),
            ("mod told {\n    pub fn f(x: i32) -> i32 {\n        x * super::~LIMIT\n    }\n}\n", &["LIMIT"]),
            ("pub fn f() -> String {\n    ~SAID.to_string()\n}\n", &["SAID"]),
            ("pub fn f(xs: Vec<i32>) -> Vec<i32> {\n    xs.into_iter().filter(|x| *x < ~LIMIT).collect()\n}\n", &["LIMIT"]),
            ("pub fn f(x: i32) -> bool {\n    match x {\n        ~LIMIT => true,\n        _ => false,\n    }\n}\n", &["LIMIT"]),
            ("pub fn f(x: [i32; ~LIMIT as usize]) -> usize {\n    x.len()\n}\n", &["LIMIT"]),
            ("pub fn f(x: ~Money) -> i32 {\n    x\n}\n", &["Money"]),
            ("pub fn f(x: Vec<(~Money, i32)>) -> usize {\n    x.len()\n}\n", &["Money"]),
            ("pub fn f(x: i32) -> i32 {\n    let y: ~Money = x;\n    y\n}\n", &["Money"]),
            ("pub fn f<T: ~Told>(x: T) -> i32 {\n    1\n}\n", &["Told"]),
            ("pub fn f(x: i32) -> Result<i32, ~Shape> {\n    Ok(x)\n}\n", &["Shape"]),
            ("pub fn f() -> usize {\n    Vec::<~Shape>::new().len()\n}\n", &["Shape"]),
            ("pub fn f(x: &~Role) -> bool {\n    matches!(x, ~Role::Admin)\n}\n", &["Role"]),
            ("pub fn f(x: i32) -> i32 {\n    let role = if x > 1 { ~Role::Admin } else { ~Role::Guest };\n    role as i32\n}\n", &["Role"]),
            ("pub fn f(xs: Vec<i32>) -> Vec<i32> {\n    xs.into_iter().map(~key).collect()\n}\n", &["key"]),
            ("pub fn f(x: i32) -> i32 {\n    let by: fn(i32) -> i32 = ~key;\n    by(x) + ~key(x)\n}\n", &["key"]),
            (
                "pub fn f(x: i32) -> i32 {\n    x * ~LIMIT\n}\n\n#[cfg(test)]\nmod told {\n    use super::{f, ~LIMIT};\n\n    pub fn g(x: i32) -> i32 {\n        f(x) * LIMIT\n    }\n}\n",
                &["LIMIT"],
            ),
            (
                "#[cfg(windows)]\npub fn f(x: i32) -> i32 {\n    x * ~LIMIT\n}\n\n#[cfg(not(windows))]\npub fn f(x: ~Money) -> i32 {\n    x\n}\n",
                &["LIMIT", "Money"],
            ),
            ("pub struct f {\n    pub side: ~Money,\n}\n", &["Money"]),
        ],
        hidden: &[
            "pub fn f(key: i32) -> i32 {\n    key\n}\n",
            "pub fn f(x: i32) -> i32 {\n    let key = x;\n    key\n}\n",
            "pub fn f(xs: Vec<i32>) -> i32 {\n    for key in xs {\n        return key;\n    }\n    0\n}\n",
            "pub fn f(xs: Vec<i32>) -> Vec<i32> {\n    xs.into_iter().map(|key| key + 1).collect()\n}\n",
            "pub fn f(key: i32) -> impl Fn(i32) -> i32 {\n    move |x| x + key\n}\n",
            "pub fn f(x: Option<i32>) -> i32 {\n    match x {\n        Some(key) => key,\n        None => 0,\n    }\n}\n",
            "pub fn f(x: Option<i32>) -> i32 {\n    if let Some(key) = x {\n        return key;\n    }\n    0\n}\n",
            "pub fn f(x: Option<i32>) -> i32 {\n    let Some(key) = x else { return 0 };\n    key\n}\n",
            "pub fn f(x: i32) -> String {\n    let key = x;\n    format!(\"{key} and {}\", key)\n}\n",
            "pub fn f<Money>(x: Money) -> Money {\n    x\n}\n",
            "pub fn f(x: i32) -> i32 {\n    let _said = stringify! {\n        mod key {}\n        struct Shape;\n        enum Role {}\n        trait Told {}\n        fn key() -> i32 {\n            1\n        }\n    };\n    x\n}\n",
            "pub fn f(x: i32) -> i32 {\n    const LIMIT: i32 = 1;\n\n    x * LIMIT\n}\n",
            "pub fn test() {}\n\n#[test]\nfn f() {\n    assert!(true);\n}\n",
            "pub struct f {\n    pub key: i32,\n}\n\nimpl f {\n    pub fn more(&self) -> i32 {\n        self.key\n    }\n}\n",
        ],
        constant: &[
            "pub fn f(x: i32) -> bool {\n    x > ~LIMIT\n}\n\npub fn g(x: i32) -> i32 {\n    x + ~LIMIT * ~LIMIT\n}\n",
            "pub struct Line;\n\nimpl Line {\n    pub fn many(&self, x: i32) -> bool {\n        x > ~LIMIT\n    }\n\n    pub fn few(&self, x: i32) -> bool {\n        x < ~LIMIT\n    }\n}\n",
        ],
        kept: "use std::sync::Mutex;\n\nstatic SEEN: Mutex<Vec<i32>> = Mutex::new(vec![]);\n\npub fn tell(x: i32) {\n    SEEN.lock().unwrap().push(x);\n}\n\npub fn f() -> usize {\n    SEEN.lock().unwrap().len()\n}\n",
    },
    Reads {
        language: "typescript",
        file: "src/{}.tsx",
        by_name: "import { {} } from \"./base.js\";\n\n",
        by_module: ("import * as base from \"./base.js\";\n\n", "base."),
        around: &[("package.json", "{ \"name\": \"pack\", \"version\": \"0.1.0\", \"type\": \"module\" }\n")],
        base: "export const LIMIT = 3;\nexport type Money = number;\n\nexport class Bad extends Error {}\n\nexport class Shape {\n  constructor(readonly side: number) {}\n}\n\nexport enum Role {\n  Admin,\n  Guest,\n}\n\nexport function key(x: number): number {\n  return -x;\n}\n\nexport function traced(of: unknown): void {\n  console.log(of);\n}\n",
        forms: &[
            ("export function f(x: number): boolean {\n  return x > ~LIMIT;\n}\n", &["LIMIT"]),
            ("@~traced\nexport class f {\n  side = 1;\n}\n", &["traced"]),
            ("export function f(x: number): string {\n  return `${x} of ${~LIMIT}`;\n}\n", &["LIMIT"]),
            ("export function f(x: number = ~LIMIT): number {\n  return x;\n}\n", &["LIMIT"]),
            ("export function f(xs: number[]): number[] {\n  return xs.filter((x) => x < ~LIMIT);\n}\n", &["LIMIT"]),
            ("export const f = (x: number): number => x * ~LIMIT;\n", &["LIMIT"]),
            ("export function f(x: number): object {\n  return { x, limit: ~LIMIT };\n}\n", &["LIMIT"]),
            ("export function f(x: ~Money): number {\n  return x;\n}\n", &["Money"]),
            ("export function f(x: Map<~Money, number>): number {\n  return x.size;\n}\n", &["Money"]),
            ("export function f(x: number): number {\n  const y: ~Money = x;\n  return y;\n}\n", &["Money"]),
            ("export function f(x: unknown): number {\n  return x as ~Money;\n}\n", &["Money"]),
            ("export function f(x: unknown): boolean {\n  return x instanceof ~Shape;\n}\n", &["Shape"]),
            ("export function f(x: number): number {\n  try {\n    return x;\n  } catch (why) {\n    return why instanceof ~Bad ? 1 : 0;\n  }\n}\n", &["Bad"]),
            ("export function f(x: number): boolean {\n  return x === ~Role.Admin;\n}\n", &["Role"]),
            ("export function f(x: number): boolean {\n  switch (x) {\n    case ~Role.Guest:\n      return true;\n  }\n  return false;\n}\n", &["Role"]),
            ("export function f(xs: number[]): number[] {\n  return xs.map(~key);\n}\n", &["key"]),
            ("export function f(xs: number[]): object {\n  return { by: ~key, first: ~key(xs[0]) };\n}\n", &["key"]),
            ("export function f(x: unknown): object {\n  return [new ~Shape(1), x instanceof ~Shape];\n}\n", &["Shape"]),
            ("export type f = ~Shape | ~Bad;\n", &["Bad", "Shape"]),
            ("export class f {\n  readonly top = ~LIMIT;\n}\n", &["LIMIT"]),
            ("export function f(x: number): number {\n  return ~key(x);\n}\n\nexport default ~key;\n", &["key"]),
        ],
        hidden: &[
            "export function f(LIMIT: number): number {\n  return LIMIT;\n}\n",
            "export function f(x: number): number {\n  const LIMIT = x;\n  return LIMIT;\n}\n",
            "export function f(xs: number[]): number {\n  for (const LIMIT of xs) return LIMIT;\n  return 0;\n}\n",
            "export function f(xs: number[]): number[] {\n  return xs.map((LIMIT) => LIMIT + 1);\n}\n",
            "export function f(xs: number[]): number[] {\n  return xs.map(LIMIT => LIMIT + 1);\n}\n",
            "export function f(x: number): number {\n  if (x > 1) {\n    var LIMIT = x;\n  }\n  return LIMIT;\n}\n",
            "export function div(x: number): number {\n  return x / 2;\n}\n\nexport function f(x: number) {\n  return <div>{x}</div>;\n}\n",
            "export function f(LIMIT: number): (x: number) => number {\n  return (x) => x + LIMIT;\n}\n",
            "export function f({ LIMIT }: { LIMIT: number }): number {\n  return LIMIT;\n}\n",
            "export function f(x: { LIMIT: number }): number {\n  const { LIMIT } = x;\n  return LIMIT;\n}\n",
            "export function f(x: number): string {\n  try {\n    return `${x}`;\n  } catch (LIMIT) {\n    return `${LIMIT}`;\n  }\n}\n",
            "export function f(x: number): string {\n  function key(y: number): number {\n    return y;\n  }\n  return typeof key;\n}\n",
            "export function f<Money>(x: Money): Money {\n  return x;\n}\n",
            "export function f(x: { LIMIT: number }): object {\n  return { LIMIT: x.LIMIT };\n}\n",
        ],
        constant: &[
            "export function f(x: number): boolean {\n  return x > ~LIMIT;\n}\n\nexport function g(x: number): string {\n  return `${x + ~LIMIT} of ${~LIMIT}`;\n}\n",
            "export class Line {\n  many(x: number): boolean {\n    return x > ~LIMIT;\n  }\n\n  few(x: number): boolean {\n    return x < ~LIMIT;\n  }\n}\n",
            "export const TOP = ~LIMIT + 1;\n\nexport function f(x: number): number {\n  return x * ~LIMIT;\n}\n",
        ],
        kept: "const SEEN: number[] = [];\n\nexport function tell(x: number): void {\n  SEEN.push(x);\n}\n\nexport function f(): number {\n  return SEEN.length;\n}\n",
    },
];

/// Where a definition stands that uses names of `base`: beside them, or in a module of its own, `work`, which takes each by its name or
/// the whole module.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stands {
    Beside,
    ByName,
    ByModule,
}

impl Reads {
    /// The program `pack` with `code` where it `stands`, and `names` the names of `base` it writes.
    fn program(&self, base: &str, code: &str, names: &[&str], stands: Stands) -> Graph {
        let plain = code.replace('~', "");
        let (base, work) = match stands {
            Stands::Beside => (format!("{base}\n\n{plain}"), String::new()),
            Stands::ByName => (base.to_string(), format!("{}{plain}", self.by_name.replace("{}", &names.join(", ")))),
            Stands::ByModule => (base.to_string(), format!("{}{}", self.by_module.0, code.replace('~', self.by_module.1))),
        };
        self.beside(&[("base", base), ("work", work)].map(|(name, text)| (self.file.replace("{}", name), text)))
    }

    /// The program of the modules `files`, each by its path and its text, in the package `pack`.
    fn beside(&self, files: &[(String, String)]) -> Graph {
        let modules: String = files
            .iter()
            .filter_map(|(file, _)| file.strip_prefix("src/")?.strip_suffix(".rs"))
            .map(|m| format!("pub mod {m};\n"))
            .collect();
        let around = self
            .around
            .iter()
            .map(|(file, text)| (*file, *text))
            .chain(Some(("src/lib.rs", modules.as_str())).filter(|_| !modules.is_empty()));
        written(&around.chain(files.iter().map(|(file, text)| (file.as_str(), text.as_str()))).collect::<Vec<_>>())
    }
}

/// What the code of the piece that goes by `name`, or of what is written in it, uses of the module `base`, by the names `base` gives
/// it, each as often as it counts.
fn used_of_base(g: &Graph, name: &str) -> Vec<String> {
    let of = |id: &str| id.strip_prefix("pack.base.").or(id.strip_prefix("pack.work.")).and_then(|own| own.split('.').next()) == Some(name);
    let own = |id: &str| id.strip_prefix("pack.base.").map(|own| own.split('.').next().unwrap_or_default().to_string());
    let uses = g.dependences(true).into_iter().filter(|u| of(u.src) && (u.dst == "pack.base" || own(u.dst).is_some_and(|to| to != name)));
    let mut used: Vec<String> =
        uses.map(|u| u.via.filter(|_| u.dst == "pack.base").map(str::to_string).or(own(u.dst)).unwrap_or_default()).collect();
    used.sort();
    used
}

/// A body that reads a name of the program uses it, whatever stands around the name: a constant, an alias, a class that is caught or
/// asked about, a member of an enum, a function that decorates or is handed on. It uses it once, however often it reads it and
/// whatever else it does with it. A definition moved to another module, with the import it then needs, has the uses it had: beside the
/// names, by their names, and through their module. The import is the trace of those uses, and is no use beside them.
#[test]
fn a_definition_has_the_uses_it_had_wherever_it_is_written() {
    let mut broken = vec![];
    for reads in &READS {
        for (code, names) in reads.forms {
            for stands in [Stands::Beside, Stands::ByName, Stands::ByModule] {
                let g = reads.program(reads.base, code, names, stands);
                let used = used_of_base(&g, "f");
                if used != *names {
                    broken.push(format!("{}, {stands:?}, uses {used:?} and not {names:?}:\n{code}", reads.language));
                }
                let module: Vec<_> = g.dependences(false).into_iter().filter(|u| u.src == "pack.work").collect();
                if !module.is_empty() {
                    broken.push(format!("{}, {stands:?}, the module beside it uses {module:?}:\n{code}", reads.language));
                }
            }
        }
    }
    assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
}

/// An attribute is read by the item it stands on, as a decorator is by its definition: in Rust a macro of another crate of the workspace.
#[test]
fn an_attribute_is_read_by_what_it_stands_on() {
    let g = written(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"marks\", \"app\"]\n"),
        ("marks/Cargo.toml", "[package]\nname = \"marks\"\nversion = \"0.1.0\"\n\n[lib]\nproc-macro = true\n"),
        (
            "marks/src/lib.rs",
            "use proc_macro::TokenStream;\n\n#[proc_macro_attribute]\npub fn traced(_: TokenStream, item: TokenStream) -> TokenStream {\n    item\n}\n",
        ),
        ("app/Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nmarks = { path = \"../marks\" }\n"),
        ("app/src/lib.rs", "use marks::traced;\n\n#[traced]\npub fn f(x: i32) -> i32 {\n    x\n}\n"),
    ]);
    let uses: Vec<_> = g.dependences(false).into_iter().map(|u| (u.src, u.kind, u.dst)).collect();
    assert_eq!(uses, [("app.f", EdgeKind::Reads, "marks.traced")]);
}

/// What an import in a body gives a name is meant in that body, and the innermost first: the body beside it takes the name from another
/// module, the module around it writes one of its own or takes one, and a parameter of the function around it has it.
#[test]
fn a_use_in_a_body_names_for_that_body() {
    let work = [
        "def f(x):\n    from pack.near import LIMIT\n\n    return x * LIMIT\n\n\ndef g(x):\n    from pack.far import LIMIT\n\n    return x * LIMIT\n\n\ndef h(x):\n    return x * LIMIT\n\n\ndef i(LIMIT):\n    def more():\n        from pack.near import LIMIT\n\n        return LIMIT\n\n    return more() * LIMIT\n",
        "pub fn f(x: i32) -> i32 {\n    use crate::near::LIMIT;\n\n    x * LIMIT\n}\n\npub fn g(x: i32) -> i32 {\n    use crate::far::LIMIT;\n\n    x * LIMIT\n}\n\npub fn h(x: i32) -> i32 {\n    x * LIMIT\n}\n\npub fn i(LIMIT: i32) -> i32 {\n    let more = {\n        use crate::near::LIMIT;\n\n        LIMIT\n    };\n    more * LIMIT\n}\n",
        "export async function f(x: number) {\n  const { LIMIT } = await import(\"./near.js\");\n  return x * LIMIT;\n}\n\nexport async function g(x: number) {\n  const { LIMIT } = await import(\"./far.js\");\n  return x * LIMIT;\n}\n\nexport function h(x: number) {\n  return x * LIMIT;\n}\n\nexport function i(LIMIT: number) {\n  const more = async () => {\n    const { LIMIT } = await import(\"./near.js\");\n    return LIMIT;\n  };\n  return [more, LIMIT];\n}\n",
    ];
    let constant = ["LIMIT = 3\n", "pub const LIMIT: i32 = 3;\n", "export const LIMIT = 3;\n"];
    for ((reads, work), constant) in READS.iter().zip(work).zip(constant) {
        let taken = reads.by_name.replace("{}", "LIMIT");
        for (own, home) in [(constant, "pack.work"), (taken.trim_end(), "pack.base")] {
            let written = |name: &str, text: String| (reads.file.replace("{}", name), text);
            let mut files = vec![written("work", format!("{own}\n\n\n{work}"))];
            files.extend(["base", "near", "far"].map(|name| written(name, constant.to_string())));
            let g = reads.beside(&files);
            let mut uses: Vec<_> = g.dependences(false).into_iter().map(|u| (u.src, u.dst, u.via)).collect();
            uses.sort();
            let of = [("pack.work.f", "pack.near"), ("pack.work.g", "pack.far"), ("pack.work.h", home), ("pack.work.i", "pack.near")];
            assert_eq!(uses, of.map(|(by, of)| (by, of, Some("LIMIT"))), "{}, {own}", reads.language);
        }
    }
}

/// What a module binds by a name is what the name means there, also where a piece of the program has the path of the module and that name:
/// a module below the package, or a function a module of tests writes in place. A name bound to a library's is none of the program's.
#[test]
fn a_name_is_what_its_module_binds_before_a_piece_of_that_path() {
    let (python, rust, typescript) = (&READS[0], &READS[1], &READS[2]);
    let titled = "import { expect, test } from \"vitest\";\n\ntest(\"test\", () => {\n  expect(1).toBe(1);\n});\n\ntest(\"other\", () => {\n  expect([test]).toBe(2);\n});\n";
    let cases: [(&Reads, &[(&str, &str)], &[(&str, &str, Option<&str>)]); 4] = [
        (
            python,
            &[
                ("pack/base.py", "LIMIT = 3\n"),
                ("pack/work/__init__.py", "from pack import base\n\n\ndef f(x):\n    return x * base.LIMIT\n"),
                ("pack/work/base.py", "LIMIT = 2\n"),
            ],
            &[("pack.work.f", "pack.base", Some("LIMIT"))],
        ),
        (
            rust,
            &[
                ("src/base.rs", "pub const LIMIT: i32 = 3;\n"),
                ("src/work.rs", "use crate::base;\n\npub fn f(x: i32) -> i32 {\n    x * base::LIMIT\n}\n\n#[cfg(test)]\nmod tests {\n    fn base() -> i32 {\n        1\n    }\n}\n"),
            ],
            &[("pack.work.f", "pack.base", Some("LIMIT"))],
        ),
        (
            rust,
            &[
                ("src/base.rs", ""),
                ("src/work.rs", "use std::task::ready;\n\npub fn f(x: std::task::Poll<i32>) -> std::task::Poll<i32> {\n    let y = ready!(x);\n    std::task::Poll::Ready(y)\n}\n\n#[cfg(test)]\nmod tests {\n    fn ready() -> i32 {\n        1\n    }\n}\n"),
            ],
            &[],
        ),
        (typescript, &[("src/work.test.ts", titled)], &[]),
    ];
    for (reads, files, said) in cases {
        let g = reads.beside(&files.iter().map(|(file, text)| (file.to_string(), text.to_string())).collect::<Vec<_>>());
        let uses: Vec<_> = g.dependences(true).into_iter().map(|u| (u.src, u.dst, u.via)).collect();
        assert_eq!(uses, said, "{}: {files:?}", reads.language);
    }
}

/// A path goes on through what only holds modules and has no code of its own: a folder is one whether an empty file stands for it or none
/// does, and a module written in place is, as the graph has it, the module around it. So the code uses what it did, by whatever path.
#[test]
fn a_path_goes_on_through_what_has_no_code_of_its_own() {
    let uses = |files: &[(&str, &str)]| {
        let mut uses: Vec<_> = written(files)
            .dependences(true)
            .into_iter()
            .map(|u| (u.src.to_string(), u.dst.to_string(), u.via.unwrap_or_default().to_string()))
            .collect();
        uses.sort();
        uses
    };
    let of = |said: &[(&str, &str, &str)]| {
        let mut said: Vec<_> = said.iter().map(|(by, of, name)| (by.to_string(), of.to_string(), name.to_string())).collect();
        said.sort();
        said
    };
    let manifest = ("pyproject.toml", "[project]\nname = \"pack\"\nversion = \"0.1.0\"\n");
    let limits = "LIMIT = 3\n\n\ndef key(x):\n    return x\n";
    for work in [
        "from pack.core.deep import limits\n\n\ndef f():\n    return limits.LIMIT\n\n\ndef g():\n    return [limits.key]\n",
        "from .core.deep import limits\n\n\ndef f():\n    return limits.LIMIT\n\n\ndef g():\n    return [limits.key]\n",
        "import pack.core.deep.limits\n\n\ndef f():\n    return pack.core.deep.limits.LIMIT\n\n\ndef g():\n    return [pack.core.deep.limits.key]\n",
        "import pack.core.deep.limits as by\n\n\ndef f():\n    return by.LIMIT\n\n\ndef g():\n    return [by.key]\n",
        "def f():\n    from pack.core.deep import limits\n    return limits.LIMIT\n\n\ndef g():\n    from pack.core.deep.limits import key\n    return [key]\n",
    ] {
        let said = of(&[("pack.work.f", "pack.core.deep.limits", "LIMIT"), ("pack.work.g", "pack.core.deep.limits.key", "")]);
        let files = [manifest, ("pack/__init__.py", ""), ("pack/core/deep/limits.py", limits), ("pack/work.py", work)];
        for stand in [&[][..], &["pack/core/__init__.py"], &["pack/core/deep/__init__.py"], &["pack/core/__init__.py", "pack/core/deep/__init__.py"]] {
            let files: Vec<_> = files.into_iter().chain(stand.iter().map(|file| (*file, ""))).collect();
            assert_eq!(uses(&files), said, "{stand:?}: {work}");
        }
    }

    let manifest = ("Cargo.toml", "[package]\nname = \"pack\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    let code = "pub const LIMIT: i32 = 3;\n\npub trait Key {\n    fn by(&self) -> i32;\n}\n";
    for work in [
        "use crate::core::limits;\n\npub fn f() -> i32 {\n    limits::LIMIT\n}\n\npub fn g<K: limits::Key>(k: K) -> K {\n    k\n}\n",
        "use crate::core::limits::{Key, LIMIT};\n\npub fn f() -> i32 {\n    LIMIT\n}\n\npub fn g<K: Key>(k: K) -> K {\n    k\n}\n",
        "pub fn f() -> i32 {\n    crate::core::limits::LIMIT\n}\n\npub fn g<K: crate::core::limits::Key>(k: K) -> K {\n    k\n}\n",
    ] {
        // the module `limits` in a file of its own, below a module in a file and below one written in place, and itself in place
        let inner = format!("pub mod limits {{\n{code}}}\n");
        let whole = format!("pub mod work;\npub mod core {{\n{inner}}}\n");
        for (home, files) in [
            (
                "pack.core.limits",
                vec![("src/lib.rs", "pub mod work;\npub mod core;\n"), ("src/core.rs", "pub mod limits;\n"), ("src/core/limits.rs", code)],
            ),
            (
                "pack.core.limits",
                vec![("src/lib.rs", "pub mod work;\npub mod core {\n    pub mod limits;\n}\n"), ("src/core/limits.rs", code)],
            ),
            ("pack.core", vec![("src/lib.rs", "pub mod work;\npub mod core;\n"), ("src/core.rs", inner.as_str())]),
            ("pack", vec![("src/lib.rs", whole.as_str())]),
        ] {
            let said = of(&[("pack.work.f", home, "LIMIT"), ("pack.work.g", &format!("{home}.Key"), "")]);
            let files: Vec<_> = files.into_iter().chain([manifest, ("src/work.rs", work)]).collect();
            assert_eq!(uses(&files), said, "{files:?}");
        }
    }
    // and what the module around it hands on of it
    for (hands, core) in [("pub use self::limits::{Key, LIMIT};\n", ""), ("pub use self::limits::*;\n", ""), ("", "limits::")] {
        let core_file = format!("{hands}pub mod limits {{\n{code}}}\n\npub fn own() -> i32 {{\n    {core}LIMIT\n}}\n");
        let work = "use crate::core::Key;\n\npub fn g<K: Key>(k: K) -> K {\n    k\n}\n";
        let files =
            [manifest, ("src/lib.rs", "pub mod work;\npub mod core;\n"), ("src/core.rs", core_file.as_str()), ("src/work.rs", work)];
        let by_hand = [("pack.core.own", "pack.core", "LIMIT"), ("pack.work.g", "pack.core.Key", "")];
        let said = if hands.is_empty() { &by_hand[..1] } else { &by_hand[..] };
        let got: Vec<_> = uses(&files).into_iter().filter(|(by, ..)| !hands.is_empty() || by.starts_with("pack.core")).collect();
        assert_eq!(got, of(said), "{core_file}");
    }
}

/// What code uses: each by the piece or the module, and the name where that is no piece.
type Uses = BTreeSet<(String, String)>;

/// The three names of a module, a constant, a class and a function, as uses of the module `home` that the graph keeps them in.
fn all_of(home: &str) -> Uses {
    [(home.to_string(), "LIMIT".to_string()), (format!("{home}.Kind"), String::new()), (format!("{home}.key"), String::new())].into()
}

fn one(of: &str, name: &str) -> Uses {
    [(of.to_string(), name.to_string())].into()
}

/// The modules that ask for names, each by its code and what the function in it uses, asked of the program of `files`: each uses what it
/// names, and nothing beside.
fn asks(files: &[(String, String)], file: &str, asks: Vec<(String, Uses)>) {
    let modules = asks.iter().enumerate().map(|(i, (code, _))| (file.replace("{}", &format!("ask{i}")), code.clone()));
    let mut files: Vec<(String, String)> = files.iter().cloned().chain(modules).collect();
    if let Some((_, root)) = files.iter_mut().find(|(file, _)| file == "src/lib.rs") {
        root.push_str(&(0..asks.len()).map(|i| format!("pub mod ask{i};\n")).collect::<String>());
    }
    let g = written(&files.iter().map(|(file, text)| (file.as_str(), text.as_str())).collect::<Vec<_>>());
    let uses = g.dependences(true);
    for (i, (code, said)) in asks.iter().enumerate() {
        let of = uses.iter().filter(|u| u.src == format!("pack.ask{i}.f"));
        let got: Uses = of.map(|u| (u.dst.to_string(), u.via.unwrap_or_default().to_string())).collect();
        let all =
            files.iter().filter(|(file, _)| !file.contains("ask")).map(|(file, text)| format!("--- {file}\n{text}")).collect::<String>();
        assert_eq!(&got, said, "{code}\nin the program\n{all}");
    }
}

/// A name is what its language says it is, whatever else in the program goes by it: a function and a module of one name, a module in a
/// file of its own or written in place, one that hands on all it has from elsewhere, a folder with a file that stands for it or without.
/// Every program in which `sign` of `home` is any of those that the language lets stand together, asked in every way a module is asked.
#[test]
fn a_name_is_what_its_language_says_whatever_else_goes_by_it() {
    let code = "pub const LIMIT: i32 = 3;\n\npub struct Kind;\n\npub fn key() -> i32 {\n    1\n}\n";
    let far = format!("{code}\npub fn sign() -> i32 {{\n    2\n}}\n");
    let whole = |at: &str| {
        format!("pub fn f() -> usize {{\n    let one: [fn() -> i32; 1] = [{at}key];\n    one.len() + std::mem::size_of::<{at}Kind>() + {at}LIMIT as usize\n}}\n")
    };
    // the module `sign` of `home`: how `home` writes it, the files below it, the path of its names, and where they are written
    let modules = [
        ("", vec![], "", ""),
        ("pub mod sign;\n", vec![("src/home/sign.rs", code.to_string())], "sign", "pack.home.sign"),
        ("pub mod sign {\n{code}}\n", vec![], "sign", "pack.home"),
        ("pub use crate::far as sign;\n", vec![], "sign", "pack.far"),
        ("pub mod sign {\n    pub use crate::far::{key, Kind, LIMIT};\n}\n", vec![], "sign", "pack.far"),
        ("pub mod sign {\n    pub use crate::far::*;\n}\n", vec![], "sign", "pack.far"),
        ("pub mod sign {\n    pub mod deep;\n}\n", vec![("src/home/sign/deep.rs", code.to_string())], "sign::deep", "pack.home.sign.deep"),
        ("pub mod sign {\n    pub mod deep {\n{code}}\n}\n", vec![], "sign::deep", "pack.home"),
        (
            "#[cfg(windows)]\npub mod sign {\n    pub use crate::far::{key, Kind, LIMIT};\n}\n\n#[cfg(not(windows))]\npub mod sign {\n{code}}\n",
            vec![],
            "sign",
            "pack.home",
        ),
    ];
    let functions = [
        ("", ""),
        ("pub fn sign() -> i32 {\n    1\n}\n", "pack.home.sign"),
        ("pub use crate::far::sign;\n", "pack.far.sign"),
        ("pub use crate::wide::*;\n", "pack.wide.sign"),
        ("macro_rules! sign {\n    () => {\n        1\n    };\n}\n", ""),
    ];
    for (module, below, path, home) in &modules {
        for (function, value) in &functions {
            // one name given by two `use`s of one module
            if module.starts_with("pub use") && function.ends_with("sign;\n") {
                continue;
            }
            let module = module.replace("{code}", code);
            let mut files = vec![
                ("Cargo.toml".to_string(), "[package]\nname = \"pack\"\nversion = \"0.1.0\"\nedition = \"2021\"\n".to_string()),
                ("src/lib.rs".to_string(), "pub mod far;\npub mod home;\npub mod wide;\n".to_string()),
                ("src/far.rs".to_string(), far.clone()),
                ("src/wide.rs".to_string(), "pub mod sign;\n\npub fn sign() -> i32 {\n    3\n}\n".to_string()),
                ("src/wide/sign.rs".to_string(), format!("{code}\npub mod deep {{\n{code}}}\n")),
                ("src/home.rs".to_string(), format!("{function}\n{module}")),
            ];
            files.extend(below.iter().map(|(file, text)| (file.to_string(), text.clone())));
            let mut said = vec![];
            if !path.is_empty() {
                let last = path.rsplit("::").next().unwrap_or_default();
                for code in [
                    whole(&format!("crate::home::{path}::")),
                    format!("use crate::home;\n\n{}", whole(&format!("home::{path}::"))),
                    format!("use crate::home::{path};\n\n{}", whole(&format!("{last}::"))),
                    format!("use crate::home::{path} as by;\n\n{}", whole("by::")),
                    format!("use crate::home::*;\n\n{}", whole(&format!("{path}::"))),
                    format!("use crate::home::{path}::{{key, Kind, LIMIT}};\n\n{}", whole("")),
                    format!("use crate::home::{path}::*;\n\n{}", whole("")),
                    whole("").replace("    let one", &format!("    use crate::home::{path}::{{key, Kind, LIMIT}};\n    let one")),
                ] {
                    said.push((code, all_of(home)));
                }
            }
            if !value.is_empty() {
                let whole = |at: &str| format!("pub fn f() -> [fn() -> i32; 1] {{\n    [{at}sign]\n}}\n");
                for code in [
                    whole("crate::home::"),
                    format!("use crate::home;\n\n{}", whole("home::")),
                    format!("use crate::home::sign;\n\n{}", whole("")),
                ] {
                    said.push((code, one(value, "")));
                }
            }
            // a module is no value, so what reads a value of its name, among a macro's tokens, reads none of it
            if function.is_empty() {
                said.push(("use crate::home::*;\n\npub fn f() -> bool {\n    cfg!(sign)\n}\n".to_string(), Uses::new()));
            }
            asks(&files, "src/{}.rs", said);
        }
    }

    let code = "LIMIT = 3\n\n\nclass Kind:\n    pass\n\n\ndef key(x):\n    return x\n";
    let whole = |at: &str| format!("def f():\n    return [{at}LIMIT, {at}Kind, {at}key]\n");
    // what `home` binds `sign` to: where names asked of it are written, or that it is a value or a function
    let bindings = [
        ("", None, None),
        ("def sign(x):\n    return x\n", Some(one("pack.home.sign", "")), Some(("pack.home.sign", ""))),
        ("class Box:\n    LIMIT = Kind = key = 1\n\n\nsign = Box()\n", Some(one("pack.home", "sign")), Some(("pack.home", "sign"))),
        ("from pack import far as sign\n", Some(all_of("pack.far")), None),
        ("from pack.far import key as sign\n", Some(one("pack.far.key", "")), Some(("pack.far.key", ""))),
        ("import json as sign\n", Some(one("pack.home", "sign")), None),
        ("import typing\n\nif typing.TYPE_CHECKING:\n    from pack.home import sign\nelse:\n    sign = object()\n", None, None),
    ];
    let folders: [(&[(&str, &str)], &str); 5] = [
        (&[], ""),
        (&[("pack/home/sign.py", code)], "sign"),
        (&[("pack/home/sign/__init__.py", code)], "sign"),
        (&[("pack/home/sign/limits.py", code)], "sign.limits"),
        (&[("pack/home/sign/__init__.py", ""), ("pack/home/sign/limits.py", code)], "sign.limits"),
    ];
    for (binding, names, value) in &bindings {
        // whether `sign` of `home` is the module below it: nothing else has the name, or `home` takes that module by it
        let is_below = binding.is_empty() || binding.contains("from pack.home import sign\n");
        for (below, path) in &folders {
            let mut files = vec![
                ("pyproject.toml".to_string(), "[project]\nname = \"pack\"\nversion = \"0.1.0\"\n".to_string()),
                ("pack/__init__.py".to_string(), String::new()),
                ("pack/far.py".to_string(), code.to_string()),
                ("pack/home/__init__.py".to_string(), binding.to_string()),
            ];
            files.extend(below.iter().map(|(file, text)| (file.to_string(), text.to_string())));
            let mut said = vec![];
            if !path.is_empty() {
                // the module of an import statement is found by its files, whatever the package binds
                let (above, last) =
                    path.rsplit_once('.').map_or(("pack.home".to_string(), *path), |(above, last)| (format!("pack.home.{above}"), last));
                for work in [
                    format!("from pack.home.{path} import LIMIT, Kind, key\n\n\n{}", whole("")),
                    format!("from .home.{path} import LIMIT, Kind, key\n\n\n{}", whole("")),
                    whole("").replace("    return", &format!("    from pack.home.{path} import LIMIT, Kind, key\n    return")),
                ] {
                    said.push((work, all_of(&format!("pack.home.{path}"))));
                }
                if is_below || path.contains('.') {
                    said.push((
                        format!("from {above} import {last}\n\n\n{}", whole(&format!("{last}."))),
                        all_of(&format!("pack.home.{path}")),
                    ));
                }
                if is_below {
                    for work in [
                        format!("import pack.home.{path}\n\n\n{}", whole(&format!("pack.home.{path}."))),
                        format!("import pack.home.{path} as by\n\n\n{}", whole("by.")),
                        format!("from pack import home\n\n\n{}", whole(&format!("home.{path}."))),
                    ] {
                        said.push((work, all_of(&format!("pack.home.{path}"))));
                    }
                }
            }
            if let Some(names) = names {
                for work in [
                    format!("from pack.home import sign\n\n\n{}", whole("sign.")),
                    format!("from pack import home\n\n\n{}", whole("home.sign.")),
                ] {
                    said.push((work, names.clone()));
                }
            }
            if let Some((of, name)) = value {
                for work in [
                    "from pack.home import sign\n\n\ndef f():\n    return [sign]\n",
                    "from pack import home\n\n\ndef f():\n    return [home.sign]\n",
                ] {
                    said.push((work.to_string(), one(of, name)));
                }
            }
            asks(&files, "pack/{}.py", said);
        }
    }

    let code = "export const LIMIT = 3;\n\nexport class Kind {}\n\nexport function key(x: number) {\n  return x;\n}\n";
    let whole = |at: &str| format!("export function f() {{\n  return [{at}LIMIT, {at}Kind, {at}key];\n}}\n");
    let bindings = [
        ("export const none = 1;\n", None, None),
        ("export function sign(x: number) {\n  return x;\n}\n", Some(one("pack.home.sign", "")), Some(("pack.home.sign", ""))),
        ("export const sign = { LIMIT: 1, Kind: 1, key: 1 };\n", Some(one("pack.home", "sign")), Some(("pack.home", "sign"))),
        ("export * as sign from \"../far.js\";\n", Some(all_of("pack.far")), None),
        ("import * as far from \"../far.js\";\nexport { far as sign };\n", Some(all_of("pack.far")), None),
        ("import * as sign from \"../far.js\";\nexport { sign };\n", Some(all_of("pack.far")), None),
        ("export { key as sign } from \"../far.js\";\n", Some(one("pack.far.key", "")), Some(("pack.far.key", ""))),
    ];
    let folders =
        [("", ""), ("src/home/sign.ts", "sign"), ("src/home/sign/index.ts", "sign/index"), ("src/home/sign/limits.ts", "sign/limits")];
    for (binding, names, value) in &bindings {
        for (below, path) in &folders {
            let mut files = vec![
                ("package.json".to_string(), "{ \"name\": \"pack\", \"version\": \"0.1.0\", \"type\": \"module\" }\n".to_string()),
                ("src/far.ts".to_string(), code.to_string()),
                ("src/hub.ts".to_string(), "export * from \"./home/index.js\";\nexport * as home from \"./home/index.js\";\n".to_string()),
                ("src/home/index.ts".to_string(), binding.to_string()),
            ];
            files.extend(Some((below.to_string(), code.to_string())).filter(|_| !below.is_empty()));
            let mut said = vec![];
            if !path.is_empty() {
                let of = format!("pack.home.{}", path.trim_end_matches("/index").replace('/', "."));
                said.push((format!("import {{ LIMIT, Kind, key }} from \"./home/{path}.js\";\n\n{}", whole("")), all_of(&of)));
                said.push((format!("import * as by from \"./home/{path}.js\";\n\n{}", whole("by.")), all_of(&of)));
            }
            let by = |whole: &dyn Fn(&str) -> String| {
                [
                    format!("import {{ sign }} from \"./home/index.js\";\n\n{}", whole("sign")),
                    format!("import {{ sign as by }} from \"./home/index.js\";\n\n{}", whole("by")),
                    format!("import * as home from \"./home/index.js\";\n\n{}", whole("home.sign")),
                    format!("import {{ sign }} from \"./hub.js\";\n\n{}", whole("sign")),
                    format!("import {{ home }} from \"./hub.js\";\n\n{}", whole("home.sign")),
                    format!("const {{ sign }} = await import(\"./home/index.js\");\n\n{}", whole("sign")),
                ]
            };
            if let Some(names) = names {
                said.extend(by(&|at| whole(&format!("{at}."))).map(|work| (work, names.clone())));
            }
            if let Some((of, name)) = value {
                said.extend(by(&|at| format!("export function f() {{\n  return [{at}];\n}}\n")).map(|work| (work, one(of, name))));
            }
            asks(&files, "src/{}.ts", said);
        }
    }
}

/// What a language and its libraries have goes by its own name beside a module of the program that has it too: a primitive type where the
/// module writes none of the names after it, and a crate that is named as one. And in a module written in place a path starts at the
/// modules in that one, before those that the file takes.
#[test]
fn a_name_is_the_nearest_that_has_it() {
    let code = "pub const LIMIT: i32 = 3;\n\npub struct Kind;\n\npub fn key() -> i32 {\n    1\n}\n";
    let files = [
        ("Cargo.toml", "[package]\nname = \"pack\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod home;\n"),
        ("src/home.rs", "pub mod mem;\npub mod str;\n"),
        ("src/home/mem.rs", code),
        ("src/home/str.rs", code),
    ];
    let files = files.map(|(file, text)| (file.to_string(), text.to_string()));
    let said = [
        ("use crate::home::*;\n\npub fn f() -> [fn(&str) -> String; 1] {\n    [str::to_owned]\n}\n", Uses::new()),
        ("use crate::home::*;\n\npub fn f() -> i32 {\n    str::LIMIT\n}\n", one("pack.home.str", "LIMIT")),
        ("use crate::home::str;\n\npub fn f() -> i32 {\n    str::LIMIT\n}\n", one("pack.home.str", "LIMIT")),
        (
            "extern crate core as mem;\nuse crate::home::*;\n\npub fn f() -> [fn() -> usize; 1] {\n    [mem::mem::size_of::<i32>]\n}\n",
            Uses::new(),
        ),
        ("use crate::home::*;\n\npub fn f() -> i32 {\n    mem::LIMIT\n}\n", one("pack.home.mem", "LIMIT")),
    ];
    asks(&files, "src/{}.rs", said.map(|(code, uses)| (code.to_string(), uses)).to_vec());

    let inner = format!(
        "use crate::home::mem;\n\nmod inner {{\n    mod mem {{\n{code}}}\n\n    pub fn f() -> i32 {{\n        mem::LIMIT\n    }}\n}}\n"
    );
    let whole = format!("{}pub mod work;\n", files[1].1);
    let files = files.iter().map(|(file, text)| (file.as_str(), if file == "src/lib.rs" { whole.as_str() } else { text.as_str() }));
    let g = written(&files.chain([("src/work.rs", inner.as_str())]).collect::<Vec<_>>());
    let of = g.dependences(true).into_iter().filter(|u| u.src == "pack.work.f");
    assert_eq!(of.map(|u| (u.dst.to_string(), u.via.unwrap_or_default().to_string())).collect::<Uses>(), one("pack.work", "LIMIT"));
}

/// A module is used alike in a file of its own and written in place in another: by what the code takes of it, and, where all of that is
/// written elsewhere, by the import that names it, which is then the only trace of it.
#[test]
fn a_module_is_used_alike_in_a_file_and_in_place() {
    let code = "pub const LIMIT: i32 = 3;\n\npub fn key() -> i32 {\n    1\n}\n";
    let f = |at: &str| format!("pub fn f() -> i32 {{\n    let one: [fn() -> i32; 1] = [{at}key];\n    one.len() as i32 + {at}LIMIT\n}}\n");
    let none = "pub fn f() -> i32 {\n    1\n}\n".to_string();
    for sign in [
        code.to_string(),
        "pub use crate::far::{key, LIMIT};\n".to_string(),
        "pub use crate::far::*;\n".to_string(),
        "pub use crate::far::key;\n\npub const LIMIT: i32 = 1;\n".to_string(),
    ] {
        for (import, body) in [
            ("use crate::home::sign;", f("sign::")),
            ("use crate::home::sign::*;", f("")),
            ("use crate::home::sign::{key, LIMIT};", f("")),
            ("use crate::home::sign::*;\nuse crate::home::other;", f("").replace("LIMIT", "LIMIT + other()")),
            ("use crate::home::sign::*;\nuse crate::home::other;", none.replace("    1", "    other()")),
            ("use crate::home::sign as _;", none.clone()),
            ("", f("crate::home::sign::")),
        ] {
            let work = format!("{import}\n\n{body}");
            let uses = |home: &str, more: &[(&str, &str)]| -> BTreeSet<(String, String)> {
                let files = [
                    ("Cargo.toml", "[package]\nname = \"pack\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
                    ("src/lib.rs", "pub mod far;\npub mod home;\npub mod work;\n"),
                    ("src/far.rs", code),
                    ("src/home.rs", home),
                    ("src/work.rs", &work),
                ];
                let g = written(&files.into_iter().chain(more.iter().copied()).collect::<Vec<_>>());
                let uses = g.dependences(true).into_iter().filter(|u| u.src.starts_with("pack.work"));
                uses.map(|u| (u.src.to_string(), u.dst.replace("pack.home.sign", "pack.home"))).collect()
            };
            let other = "pub fn other() -> i32 {\n    1\n}\n";
            let in_a_file = uses(&format!("pub mod sign;\n\n{other}"), &[("src/home/sign.rs", &sign)]);
            let in_place = uses(&format!("pub mod sign {{\n{sign}}}\n\n{other}"), &[]);
            assert_eq!(in_a_file, in_place, "{work}\nof\n{sign}");
        }
    }
}

/// The name a TypeScript module exports something under is one others take it by, and none of its own: its code goes by what it writes. And
/// `export * as ns` gives others the module by that name, and none of the names in it.
#[test]
fn a_name_exported_under_is_asked_from_outside() {
    let g = READS[2].beside(
        &[
            ("src/base.ts", "export const LIMIT = 3;\nexport const side = 1;\n"),
            ("src/work.ts", "const LIMIT = 2;\nconst most = 9;\n\nexport { most as LIMIT };\n\nexport function f(x: number) {\n  return x * LIMIT;\n}\n"),
            ("src/index.ts", "export * as sizes from \"./base.js\";\nexport * from \"./work.js\";\n"),
            (
                "src/desk.ts",
                "import * as all from \"./index.js\";\nimport { LIMIT, sizes } from \"./index.js\";\n\nexport function g(x: number) {\n  return x * LIMIT;\n}\n\nexport function h(x: number) {\n  return x * all.LIMIT;\n}\n\nexport function i(x: number) {\n  return x * all.sizes.LIMIT * sizes.side;\n}\n",
            ),
        ]
        .map(|(file, text)| (file.to_string(), text.to_string())),
    );
    let mut uses: Vec<_> = g.dependences(false).into_iter().map(|u| (u.src, u.dst, u.via.unwrap_or_default())).collect();
    uses.sort();
    let said = [
        ("pack.desk.g", "pack.work", "most"),
        ("pack.desk.h", "pack.work", "most"),
        ("pack.desk.i", "pack.base", "LIMIT"),
        ("pack.desk.i", "pack.base", "side"),
        ("pack.work.f", "pack.work", "LIMIT"),
    ];
    assert_eq!(uses, said);
}

/// A body that reads a module as a value uses that module where it uses nothing written in it; where it does, it names the module on the
/// way there, and that is the one use. What every module has (`__file__`) is written in none, so to read it is to read the module.
#[test]
fn a_module_that_is_read_is_used_where_nothing_in_it_is() {
    let codes = [("vars(base)", ""), ("base.__file__", ""), ("[vars(base), base.LIMIT]", "LIMIT"), ("[vars(base), base.key(1)]", "key")];
    for (code, used) in codes {
        let g = READS[0].program(READS[0].base, &format!("def f() -> object:\n    return {code}\n"), &[], Stands::ByModule);
        assert_eq!(used_of_base(&g, "f"), [used], "{code}");
    }
    // and one that is taken as the program runs gives the names it is taken apart by
    let code =
        "export async function f(x: number): Promise<number> {\n  const { LIMIT } = await import(\"./base.js\");\n  return x * LIMIT;\n}\n";
    let taken = |(file, text): &(&'static str, &'static str)| (*file, *text);
    let mut files: Vec<(&str, &str)> = READS[2].around.iter().map(taken).collect();
    files.extend([("src/base.ts", READS[2].base), ("src/work.ts", code)]);
    assert_eq!(used_of_base(&written(&files), "f"), ["LIMIT"]);
}

/// A name that a parameter, a local or a pattern of a body binds is not the module's: such a body uses nothing of `base`, also where it is
/// written beside the constant of that name. Neither does a label: a field, a keyword, a key.
#[test]
fn a_name_the_body_binds_is_not_the_module_s() {
    let mut broken = vec![];
    for reads in &READS {
        for code in reads.hidden {
            let used = used_of_base(&reads.program(reads.base, code, &[], Stands::Beside), "f");
            if !used.is_empty() {
                broken.push(format!("{}, uses {used:?}:\n{code}", reads.language));
            }
        }
    }
    // of a name that Python's `global` gives back to the module, the function around it says nothing
    let given = "def f(x: int) -> int:\n    LIMIT = x\n\n    def more() -> int:\n        global LIMIT\n        return LIMIT\n\n    return more() + LIMIT\n";
    assert_eq!(used_of_base(&READS[0].program(READS[0].base, given, &[], Stands::Beside), "f"), ["LIMIT"]);
    assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
}

/// A name that is only imported counts once, for the module that imports it: in the languages whose imports the graph has, whether the
/// name is of a constant, a class or a function, and also where a definition of the module hides it.
#[test]
fn a_name_that_is_only_imported_counts_once() {
    for reads in READS.iter().filter(|reads| reads.language != "typescript") {
        for name in ["LIMIT", "Money", "Shape", "key"] {
            for code in ["", reads.hidden[0], reads.hidden[1]] {
                let g = reads.program(reads.base, code, &[name], Stands::ByName);
                let uses: Vec<_> = g.dependences(false).into_iter().filter(|u| u.src.starts_with("pack.work")).collect();
                let [one] = uses.as_slice() else { panic!("{}, `{name}`: {uses:?}", reads.language) };
                let named = one.via.map_or(one.dst.to_string(), |via| format!("{}.{via}", one.dst));
                assert_eq!((one.src, one.kind, named), ("pack.work", EdgeKind::Imports, format!("pack.base.{name}")), "{}", reads.language);
            }
        }
    }
}

/// A value a module keeps and its functions change is a place where data rests: who reads it takes from that place, and uses no name of
/// the module by it.
#[test]
fn a_value_the_functions_change_is_a_place() {
    for reads in &READS {
        let g = reads.program(reads.base, reads.kept, &[], Stands::Beside);
        assert!(g.nodes.iter().any(|n| n.touches.iter().any(|t| t.artifact.ends_with("base.SEEN"))), "{}: the place", reads.language);
        assert_eq!(used_of_base(&g, "f"), Vec::<String>::new(), "{}", reads.language);
    }
}

/// What the page says one module uses of another (`Graph::between_modules`) is what counts between the pieces of the two, each use by its
/// kind: the uses the outline and `layers` weigh, with the tests among them.
#[test]
fn a_module_uses_what_its_pieces_use() {
    for (name, g) in graphs() {
        let module = |id: &str| g.node(id).map(|n| if n.kind == NodeKind::Module { n.id.clone() } else { n.module.clone() });
        let own = |id: &str| g.node(id).is_some_and(|n| !n.library);
        let mut said: Vec<(EdgeKind, &str, &str)> = vec![];
        for of in g.between_modules() {
            said.extend(
                of.by.iter().flat_map(|(kind, us)| us.iter().map(|(a, b)| (*kind, g.nodes[*a].id.as_str(), g.nodes[*b].id.as_str()))),
            );
        }
        said.retain(|(_, a, b)| own(a) && own(b));
        let written = |id: &str| module(id).is_some_and(|m| !m.is_empty());
        let across = |u: &atlas_engine::model::Reliance| module(u.src) != module(u.dst) && written(u.src) && written(u.dst);
        let mut counted: Vec<_> = g.dependences(true).into_iter().filter(across).map(|u| (u.kind, u.src, u.dst)).collect();
        said.sort_by_key(|(kind, a, b)| (format!("{kind:?}"), *a, *b));
        counted.sort_by_key(|(kind, a, b)| (format!("{kind:?}"), *a, *b));
        assert_eq!(said, counted, "{name}");
    }
}

/// A constant is a function without parameters (`mathematics.md`, "The terminal object"): a program with a constant, and the same with
/// the function that gives it in its place, called where the constant was read, have one outline at every level, but for the function
/// they count. The function is a block of its own in its module, where the constant stands in the module's own code. So the interface
/// of the block that holds it names the constant with who uses it, a class and a function of the same module among them.
#[test]
fn a_constant_is_a_function_without_parameters() {
    let mut told = 0;
    for reads in &READS {
        let (constant, function) = match reads.language {
            "python" => ("LIMIT = 3\n", "def limit() -> int:\n    return 3\n"),
            "rust" => ("pub const LIMIT: i32 = 3;\n", "pub const fn limit() -> i32 {\n    3\n}\n"),
            _ => ("export const LIMIT = 3;\n", "export function limit(): number {\n  return 3;\n}\n"),
        };
        // every outline by what it is of: its blocks with their interfaces, its lines, its layers and its cycles
        let outlines = |g: &Graph| -> BTreeMap<String, serde_json::Value> {
            let says = |name: &str| if name.eq_ignore_ascii_case("limit") { "base itself".to_string() } else { name.to_string() };
            let whole = |o: Outline| {
                let offers = |b: &Outlined| -> Vec<_> {
                    let by = |n: &atlas_engine::outline::Name| n.by.iter().map(|u| (says(&u.block), u.uses)).collect::<BTreeMap<_, _>>();
                    b.interface.iter().map(|n| (n.name.to_lowercase(), n.uses, by(n))).collect()
                };
                let blocks: BTreeMap<String, _> = o.blocks.iter().map(|b| (says(&b.name), offers(b))).collect();
                let names = |l: &atlas_engine::outline::Line| l.names.iter().map(|n| (n.name.to_lowercase(), n.uses)).collect::<Vec<_>>();
                let lines: BTreeMap<String, _> =
                    o.lines.iter().map(|l| (format!("{} {}", says(&l.from), says(&l.to)), (l.uses, names(l)))).collect();
                let set = |names: &[String]| names.iter().map(|n| says(n)).collect::<BTreeSet<_>>();
                let cycles: BTreeSet<_> =
                    o.cycles.iter().map(|c| (set(&c.blocks), c.links.iter().map(|l| l.uses).collect::<Vec<_>>())).collect();
                serde_json::json!([blocks, lines, o.layers.iter().map(|l| set(l)).collect::<Vec<_>>(), cycles])
            };
            let h = Hierarchy::of(g);
            let levels = h.levels();
            let ids: BTreeSet<&String> = levels.iter().flat_map(|l| l.blocks()).flat_map(|b| &b.holds).collect();
            let inside: Vec<Blocks> = ids.iter().filter_map(|id| h.inside(id).ok()).collect();
            let named = |blocks: &Blocks| format!("{}, the rest around it: {}", blocks.of(), blocks.rest().is_some());
            levels.iter().chain(&inside).map(|blocks| (named(blocks), whole(Outline::of(g, blocks)))).collect()
        };
        for code in reads.constant {
            // the module's own code that reads a constant beside it is one piece with it, and uses a function beside it
            let beside = [Stands::Beside].into_iter().filter(|_| !code.contains("TOP"));
            for stands in beside.chain([Stands::ByName, Stands::ByModule]) {
                let kept = reads.program(constant, code, &["LIMIT"], stands);
                let given = reads.program(function, &code.replace("~LIMIT", "~limit()"), &["limit"], stands);
                let (kept, given) = (outlines(&kept), outlines(&given));
                assert_eq!(kept, given, "{}, {stands:?}:\n{code}", reads.language);
                told += kept.values().filter(|o| o.to_string().contains("[[\"limit\",")).count();
            }
        }
    }
    assert!(told > 20, "the interfaces name the constant: {told}");
}

/// Atlas tells a constant kept where it is used from one another module's class reaches for, once the module is opened, in each
/// language. On the clean side the rate stands with the tariff that alone reads it, and the heaviest parcel in a module that the
/// parcels and the tariff both take it from. In the shortcut the parcels' class reaches into the tariff's constants for both. Closed,
/// the lines say how much, and opened, who.
#[test]
fn a_constant_kept_where_it_is_used_is_told_from_one_reached_for() {
    for language in ["python", "rust", "typescript"] {
        let p = common::pair(&format!("outline/kept/{language}"));
        let opened = |g: &Graph, module: &str| Outline::of(g, &Hierarchy::of(g).inside(module).expect("a module of the post office"));
        // who reads each constant of the tariff, the tariff's module opened
        let readers = |g: &Graph| -> BTreeMap<String, BTreeSet<String>> {
            let o = opened(g, "tariff");
            let own = &block(&o, "tariff itself").interface;
            own.iter().map(|n| (n.name.clone(), n.by.iter().map(|u| u.block.clone()).collect())).collect()
        };
        let who = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|n| n.to_string()).collect() };
        assert_eq!(readers(&p.clean), BTreeMap::from([("PER_KILO".to_string(), who(&["Tariff"]))]), "{language}");
        let (rate, heaviest) =
            (("PER_KILO".to_string(), who(&["Tariff", "the rest"])), ("HEAVIEST".to_string(), who(&["Tariff", "the rest"])));
        assert_eq!(readers(&p.shortcut), BTreeMap::from([rate, heaviest]), "{language}");
        // and the one that reaches is the class, not the module around it
        let reaches = |g: &Graph| -> BTreeMap<String, usize> {
            let o = opened(g, "parcels");
            o.lines.iter().filter(|l| l.to == "the rest").map(|l| (l.from.clone(), l.uses)).collect()
        };
        assert_eq!(reaches(&p.clean), BTreeMap::from([("Parcel".to_string(), 1)]), "{language}: the heaviest");
        assert_eq!(reaches(&p.shortcut), BTreeMap::from([("Parcel".to_string(), 2)]), "{language}: the heaviest and the rate");
    }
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
/// outline that does not ask for it. Of several blocks of the program under one name the one that stands furthest out is meant; where no
/// one does they are refused, each named by its id.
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
                // of several, the one that stands furthest out, where there is one
                several => {
                    let depth = |id: &&&String| id.matches('.').count();
                    let least = several.iter().map(|id| depth(&id)).min();
                    match several.iter().filter(|id| Some(depth(id)) == least).collect::<Vec<_>>().as_slice() {
                        [one] => assert_eq!(h.inside(name), h.inside(one), "{program}: `{name}` of {ids:?}"),
                        _ => {
                            let said = h.inside(name).expect_err("several blocks go by the name");
                            assert!(several.iter().all(|id| said.contains(&format!("`{id}`"))), "{program}: {said}");
                            twice += 1;
                        }
                    }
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

/// Whether a piece of the code says something of the block it stands in: a definition, or a module in which a use starts or ends (`ends`) or
/// that calls, touches the world or is run by it. A sum written in place is a class no module defines.
fn says(n: &Node, ends: &HashSet<String>) -> bool {
    match n.kind {
        NodeKind::Module => ends.contains(&n.id) || !n.touches.is_empty() || !n.sites.is_empty() || n.entry.is_some(),
        NodeKind::Class => n.id.starts_with(&format!("{}.", n.module)),
        _ => true,
    }
}

/// A module opens into its classes, its functions and its own code, the last of the levels a program has: each class and function that
/// is written in no other of them is a block, in the order of the module, and the module's own code is one where something of it is left
/// that says something (`says`). A module that holds neither is its own code.
#[test]
fn a_module_opens_into_its_classes_its_functions_and_its_own_code() {
    let (mut functions, mut own, mut without, mut alone) = (0, 0, 0, 0);
    for (name, g) in graphs() {
        let h = Hierarchy::of(g);
        let ends: HashSet<String> =
            counted(g, true).into_iter().filter(|(src, dst, ..)| src != dst).flat_map(|(src, dst, ..)| [src, dst]).collect();
        let holds_modules = |m: &str| g.nodes.iter().any(|n| n.kind == NodeKind::Module && n.id.starts_with(&format!("{m}.")));
        for m in g.nodes.iter().filter(|m| m.kind == NodeKind::Module && !m.library && !holds_modules(&m.id)) {
            let inside = h.inside(&m.id).unwrap_or_else(|why| panic!("{name}: {why}"));
            let code: Vec<&Node> = g.nodes.iter().filter(|n| !n.library && (n.id == m.id || n.module == m.id)).collect();
            let test = |n: &Node| !inside.tests() && atlas_engine::test_code(n, |id| g.node(id));
            let defines = |n: &&&Node| definition(g, n).is_some_and(|d| d == n.id);
            let mut is: Vec<String> = code.iter().filter(defines).filter(|n| !test(n)).map(|n| n.id.clone()).collect();
            let left = code.iter().filter(|n| definition(g, n).is_none() && !test(n)).any(|n| says(n, &ends));
            if left || !code.iter().any(|n| definition(g, n).is_some()) {
                is.push(format!("{}$", m.id));
            }
            let blocks: Vec<String> = inside.blocks().iter().flat_map(|b| b.holds.clone()).collect();
            assert_eq!(blocks, is, "{name}, inside `{}`", m.id);
            functions += blocks.iter().filter(|id| g.node(id).is_some_and(|n| n.kind == NodeKind::Function)).count();
            match (blocks.last().is_some_and(|id| id.ends_with('$')), blocks.len()) {
                (true, 1) => alone += 1,
                (true, _) => own += 1,
                (false, _) => without += 1,
            }
        }
    }
    let met = (functions, own, without, alone);
    assert!(functions > 500 && own > 50 && without > 50 && alone > 10, "the pairs hold modules of every kind: {met:?}");
}

/// Opened, a module says of its functions whether they stand in an order, in each language: on the clean side of the pair each is used by
/// the one above it alone, and in the shortcut two of them call each other round, so none of the two can be read without the other. Closed
/// the two sides are one: a use inside a block is no line.
#[test]
fn an_outline_of_functions_tells_an_order_from_a_round() {
    for language in ["python", "rust", "typescript"] {
        let p = common::pair(&format!("outline/opened/{language}"));
        let opened = |g: &Graph| Outline::of(g, &Hierarchy::of(g).inside("rounds").expect("the module on the rounds"));
        let (c, s) = (opened(&p.clean), opened(&p.shortcut));
        assert_eq!(
            names_of(&c.blocks).iter().collect::<BTreeSet<_>>(),
            names_of(&s.blocks).iter().collect(),
            "{language}: one set of functions"
        );
        assert!(c.cycles.is_empty() && c.layers.len() == 4, "{language}: {:?}", c.layers);
        let [round] = s.cycles.as_slice() else { panic!("{language}: one round: {:?}", s.cycles) };
        assert_eq!((round.blocks.len(), layer(&s, &round.blocks[0])), (2, layer(&s, &round.blocks[1])), "{language}: {:?}", s.layers);
        let closed =
            |g: &Graph| -> BTreeSet<(String, String, usize)> { top(g).lines.into_iter().map(|l| (l.from, l.to, l.uses)).collect() };
        assert_eq!(closed(&p.clean), closed(&p.shortcut), "{language}: closed they are one");
    }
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

/// The program of `files`, each by its path and its text, read from a folder of its own.
fn written(files: &[(&str, &str)]) -> Graph {
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("atlas-outline-{}-{nth}", std::process::id()));
    for (file, text) in files {
        let file = root.join(file);
        std::fs::create_dir_all(file.parent().expect("has a folder")).expect("makes the folder");
        std::fs::write(file, text).expect("writes the file");
    }
    let g = analyze_repo(std::slice::from_ref(&root), &Options::default()).expect("reads the program");
    let _ = std::fs::remove_dir_all(root);
    g
}

/// The sets of blocks that say all of a program: its outermost level, the inside of each block of a level, and what each folder
/// and file of it holds, with the rest around them; and of a module the blocks between it and what stands in it, its classes and all
/// else as one.
fn whole(g: &Graph) -> Vec<Blocks> {
    let h = Hierarchy::of(g);
    let mut out = vec![h.top()];
    out.extend(h.levels().iter().flat_map(|l| l.blocks()).flat_map(|b| &b.holds).filter_map(|id| h.inside(id).ok()));
    out.extend(out.iter().filter_map(|inside| of_classes(g, inside)).collect::<Vec<_>>());
    let files = g.nodes.iter().filter(|n| n.kind == NodeKind::Module && !n.library).map(|n| Path::new(&n.file));
    let below = |p: &&Path| p.starts_with(&g.project_root);
    let places: BTreeSet<&Path> = files.flat_map(|f| f.ancestors().take_while(below).collect::<Vec<_>>()).collect();
    out.extend(places.into_iter().map(|place| h.folder(&|file| Path::new(file).starts_with(place))));
    out
}

/// Of a module opened, `inside`, the coarser set of its classes and one block of all else in it. None where the module has no functions.
fn of_classes(g: &Graph, inside: &Blocks) -> Option<Blocks> {
    let class = |b: &&Block| g.node(&b.holds[0]).is_some_and(|n| n.kind == NodeKind::Class);
    let (classes, others): (Vec<&Block>, Vec<&Block>) = inside.blocks().iter().partition(class);
    others.iter().find(|b| g.node(&b.holds[0]).is_some_and(|n| n.kind == NodeKind::Function))?;
    let whole = classes.iter().map(|b| Block { name: b.holds[0].clone(), holds: b.holds.clone() });
    let one = Block { name: "all else".into(), holds: others.iter().flat_map(|b| b.holds.clone()).collect() };
    let rest = inside.rest().map_or(vec![], |rest| rest.holds.clone());
    Some(Blocks::new(inside.of(), whole.chain([one]).collect(), rest, inside.tests()))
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
/// and each module of the program, with each class and function in it, stands in one of them but where it was not asked for: a test's,
/// and what lies outside a level that is asked without its rest. The own code of a module, of a package's as of one that is opened,
/// stands in a set where it says something (`says`): a value it writes that others use, a name it hands on, a call it makes. One that
/// says nothing is no block.
#[test]
fn a_set_of_blocks_cuts_the_program() {
    let mut broken = vec![];
    let mut own = 0;
    for (name, g) in graphs() {
        let ends = [false, true].map(|tests| {
            let uses = counted(g, tests).into_iter().filter(|(src, dst, ..)| src != dst);
            uses.flat_map(|(src, dst, ..)| [src, dst]).collect::<HashSet<String>>()
        });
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
            let test = |n: &Node| !blocks.tests() && atlas_engine::test_code(n, |id| g.node(id));
            let bare =
                |n: &Node| below(&n.id) && n.touches.is_empty() && g.nodes.iter().all(|x| x.id == n.id || x.module != n.id || test(x));
            let ends = &ends[usize::from(blocks.tests())];
            // the own code of a module that says nothing: of a package's, and of one that stands in the set by what it holds
            let opened = |m: &str| ids.iter().any(|id| g.node(id).is_some_and(|d| d.kind != NodeKind::Module && d.module == m));
            let idle = |n: &Node| n.kind == NodeKind::Module && !says(n, ends) && (bare(n) || opened(&n.id));
            let asked = |n: &&Node| !n.library && n.kind != NodeKind::External && (n.kind == NodeKind::Module || says(n, ends));
            for n in g.nodes.iter().filter(asked).filter(|n| !test(n) && !idle(n)) {
                if home(g, &blocks, &n.id).is_none() && (whole || inside(n)) {
                    broken.push(format!("{name}, inside `{}`: `{}` stands in none of {names:?}", blocks.of(), n.id));
                }
            }
            // a level has the blocks of tests too, which an outline leaves out
            let of_tests = |m: &Node| !whole && g.nodes.iter().any(|x| x.module == m.id && x.id != m.id && test(x));
            for module in ids.iter().filter_map(|id| g.node(id.strip_suffix('$')?)).filter(|m| !of_tests(m)) {
                own += usize::from(bare(module));
                let code =
                    g.nodes.iter().filter(|n| home(g, &blocks, &n.id).is_some_and(|b| holds(&blocks, b, &format!("{}$", module.id))));
                if bare(module) && !says(module, ends) || opened(&module.id) && !code.into_iter().any(|n| !test(n) && says(n, ends)) {
                    broken.push(format!("{name}, inside `{}`: `{}$` stands for nothing", blocks.of(), module.id));
                }
            }
        }
    }
    assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
    assert!(own > 10, "the pairs hold packages whose own module holds no code and is used: {own}");
}

/// A folder is asked about by what lies in it: a module in it stands in one of the blocks, a package's own module among them, and
/// one outside it in the rest of the program.
#[test]
fn a_folder_holds_what_lies_in_it() {
    let (mut broken, mut own) = (vec![], 0);
    for (name, g) in graphs() {
        let h = Hierarchy::of(g);
        // a directory is a module too, of no file, where the language names it so
        let own_file = |n: &&Node| n.kind == NodeKind::Module && !n.library && !n.file.is_empty();
        let modules: Vec<&Node> = g.nodes.iter().filter(own_file).collect();
        let below = |p: &&Path| p.starts_with(&g.project_root);
        let files = modules.iter().map(|n| Path::new(&n.file));
        let folders: BTreeSet<&Path> = files.flat_map(|f| f.ancestors().skip(1).take_while(below).collect::<Vec<_>>()).collect();
        for folder in folders {
            let lies = |file: &str| Path::new(file).starts_with(folder);
            let blocks = h.folder(&lies);
            let Some(rest) = blocks.rest() else { continue };
            for n in &modules {
                let Some(at) = home(g, &blocks, &n.id) else { continue };
                own += usize::from(at != rest.name && at.ends_with(" itself"));
                if (at == rest.name) == lies(&n.file) {
                    broken.push(format!("{name}, the folder {}: `{}` stands in `{at}`", folder.display(), n.id));
                }
            }
        }
    }
    assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
    assert!(own > 10, "the folders hold a package's own module: {own}");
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
        // how much the uses of a name by a block say, the most first
        let mut ranks: BTreeMap<(String, &str), u8> = BTreeMap::new();
        for (src, dst, kind, via) in counted(g, blocks.tests()) {
            let (Some(from), Some(to)) = (home(g, blocks, &src), home(g, blocks, &dst)) else { continue };
            if from == to {
                continue;
            }
            let value = via.filter(|_| by_name(kind)).map(|v| format!("{dst}.{v}"));
            let class = g.node(&dst).and_then(|n| n.cls.clone()).filter(|c| home(g, blocks, c) == Some(to));
            let rank = rank(kind);
            let most = ranks.entry((value.or(class).unwrap_or(dst), from)).or_insert(rank);
            *most = rank.min(*most);
        }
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
            // the names stand by how often they are used, then by how much a use of them says, a call before a type and a type before
            // an import, then by themselves; those of a line by its own uses
            let says = |id: &str, from: Option<&str>| {
                let by = |((name, user), _): &(&(String, &str), &u8)| name == id && from.is_none_or(|from| *user == from);
                ranks.iter().filter(by).map(|(_, rank)| *rank).min()
            };
            let key = |uses: usize, id: &str, name: &str, from: Option<&str>| (std::cmp::Reverse(uses), says(id, from), name.to_string());
            let names: Vec<_> = b.interface.iter().map(|n| key(n.uses, &n.id, &n.name, None)).collect();
            if !names.is_sorted() {
                return Err(format!("`{}` offers its names in another order: {names:?}", b.name));
            }
            for l in &into {
                let names: Vec<_> = l.names.iter().map(|n| key(n.uses, &n.id, &n.name, Some(&l.from))).collect();
                if !names.is_sorted() {
                    return Err(format!("{} → {} says its names in another order: {names:?}", l.from, l.to));
                }
            }
        }
        Ok(())
    });
}

/// Whether a use of this kind says of a module which name of it is meant, where the graph holds no piece of that name (`Reliance::value`).
fn by_name(kind: EdgeKind) -> bool {
    matches!(kind, EdgeKind::Imports | EdgeKind::Reads)
}

/// How little a use says: what is called, built, extended or read says most, then a type that is taken, given or held, then what only an
/// import names.
fn rank(kind: EdgeKind) -> u8 {
    match kind {
        EdgeKind::Imports => 2,
        EdgeKind::Takes | EdgeKind::Returns | EdgeKind::Has | EdgeKind::Variant => 1,
        _ => 0,
    }
}

/// The uses that count, worked out apart from the engine: by kind, both ends the program's own code and no test (but where
/// `tests` asks for it), and of the names an import brings those the module does not only hand on (`Edge::hands_on`) and no code
/// of it uses: a constant or an alias where none reads it, by the module that writes it and its name.
fn counted(g: &Graph, tests: bool) -> Vec<Use> {
    let nodes: HashMap<&str, &Node> = g.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let module = |id: &str| nodes.get(id).map_or("", |n| if n.kind == NodeKind::Module { n.id.as_str() } else { n.module.as_str() });
    let own = |id: &str| nodes.get(id).is_some_and(|n| !n.library && n.kind != NodeKind::External);
    let test = |id: &str| !tests && atlas_engine::test_code(nodes[id], |x| nodes.get(x).copied());
    let all: Vec<_> = g.uses().into_iter().filter(|u| own(u.src) && own(u.dst) && u.kind != EdgeKind::Mutates).collect();
    // a constant is told from what the graph has a node of: `LIMIT` of `shop.lines` is `shop.lines LIMIT`
    let end = |u: &atlas_engine::Reliance| u.value().map_or(u.dst.to_string(), |value| format!("{} {value}", u.dst));
    // what a name stands for: itself and what is in it, and for a package what its module imports from below it
    fn names(target: &str, used: &str, module: &dyn Fn(&str) -> String, imports: &dyn Fn(&str) -> Vec<String>, deep: usize) -> bool {
        let below = format!("{target}.");
        if module(target) != target {
            return used == target || used.starts_with(&below);
        }
        module(used) == target
            || (deep > 0 && imports(target).iter().any(|x| x.starts_with(&below) && names(x, used, module, imports, deep - 1)))
    }
    let home = |x: &str| x.split_once(' ').map_or_else(|| module(x), |(module, _)| module).to_string();
    let brought = |m: &str| -> Vec<String> { all.iter().filter(|u| u.kind == EdgeKind::Imports && u.src == m).map(end).collect() };
    let named = |target: &str, used: &str| names(target, used, &home, &brought, 9);
    let does = |m: &str, target: &str| all.iter().any(|u| u.kind != EdgeKind::Imports && module(u.src) == m && named(target, &end(u)));
    let import = |u: &atlas_engine::Reliance, e: &atlas_engine::Edge| {
        e.kind == EdgeKind::Imports && e.src == u.src && e.dst == u.dst && e.via.as_deref() == u.via
    };
    let hands_on = |u: &atlas_engine::Reliance| g.edges.iter().any(|e| import(u, e) && e.hands_on);
    all.iter()
        .filter(|u| !test(u.src) && !test(u.dst))
        .filter(|u| u.kind != EdgeKind::Imports || !hands_on(u) && !does(module(u.src), &end(u)))
        .map(|u| (u.src.to_string(), u.dst.to_string(), u.kind, u.via.map(str::to_string)))
        .collect()
}

/// Whether the block of `blocks` that goes by `name` holds `id`.
fn holds(blocks: &Blocks, name: &str, id: &str) -> bool {
    blocks.blocks().iter().chain(blocks.rest()).any(|b| b.name == name && b.holds.iter().any(|h| h == id))
}

/// The class or function of its own module that a piece of the code is written in, the outermost, by the names of ids: itself, where it is
/// written in no other. None for a module, for a method of another module's class and for a sum written in place.
fn definition<'g>(g: &'g Graph, n: &Node) -> Option<&'g str> {
    let below = |up: &str| n.id.strip_prefix(up).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', ':']));
    let defines = |d: &&Node| matches!(d.kind, NodeKind::Class | NodeKind::Function) && d.module == n.module && !d.library;
    let around = g.nodes.iter().filter(defines).filter(|d| d.id.starts_with(&format!("{}.", d.module)) && below(&d.id));
    around.map(|d| d.id.as_str()).min_by_key(|id| id.len())
}

/// The block of `blocks` a piece of the code stands in, worked out apart from the engine: the one that names the innermost of
/// what the piece stands in. `x$` is the own code of a module: beside the classes and functions in it, and of a package's module with
/// all that is written there.
fn home<'b>(g: &Graph, blocks: &'b Blocks, id: &str) -> Option<&'b str> {
    let n = g.node(id)?;
    let module = if n.kind == NodeKind::Module { n.id.as_str() } else { n.module.as_str() };
    let within = definition(g, n);
    let package = || g.nodes.iter().any(|m| m.kind == NodeKind::Module && m.id.starts_with(&format!("{module}.")));
    let depth = |held: &str| match held.strip_suffix('$') {
        Some(own) => (own == module && (within.is_none() || package())).then_some(own.len() + 1),
        None if within.is_some_and(|d| d == held) => Some(usize::MAX),
        None => (module == held || module.starts_with(&format!("{held}."))).then_some(held.len()),
    };
    let all = blocks.blocks().iter().chain(blocks.rest());
    all.flat_map(|b| b.holds.iter().map(move |h| (b, h))).filter_map(|(b, h)| Some((depth(h)?, b.name.as_str()))).max().map(|(_, b)| b)
}

/// A use: who uses, what, of which kind, and by what it is held or named (`Reliance::via`).
type Use = (String, String, EdgeKind, Option<String>);

/// The weights of the lines, and the functions of each block another block runs.
type Quotient = (BTreeMap<(String, String), usize>, BTreeMap<String, BTreeSet<String>>);

/// The quotient of the uses that count by `block`, worked out apart from the engine.
fn quotient(g: &Graph, tests: bool, block: &dyn Fn(&str) -> Option<String>) -> Quotient {
    let (mut lines, mut runs): Quotient = Default::default();
    let function = |id: &str| g.node(id).is_some_and(|n| matches!(n.kind, NodeKind::Function | NodeKind::Method));
    let apart = |a: &str, b: &str| block(a).zip(block(b)).filter(|(a, b)| a != b);
    for (src, dst, kind, _) in counted(g, tests) {
        let run = match kind {
            EdgeKind::Calls => Some(dst.clone()).filter(|f| function(f)),
            EdgeKind::Instantiates => common::initializer(g, &dst),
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
/// refined into the blocks inside it, which are all of it: the lines, names and functions of the finer outline, taken together
/// by the block they refine, are the coarser one's, and none is left out. A name is refined as a block is: a method
/// that goes by itself where its class stands in another block goes by its class where one block holds both. So the lines of a closed
/// module are the sum of those of its classes, its functions and its own code, and its outline by its classes and one block for all
/// else is the image of the one inside it (`of_classes`).
#[test]
fn the_outline_of_a_coarser_set_is_the_quotient_of_a_finer_one() {
    let (refined, functions) = (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));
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
                let function = |b: &&Block| g.node(&b.holds[0]).is_some_and(|n| n.kind == NodeKind::Function);
                functions.fetch_add(inside.iter().filter(function).count(), std::sync::atomic::Ordering::Relaxed);
                let mut inside: Vec<Vec<String>> = inside.into_iter().map(|i| i.holds).collect();
                // the inside of a block leaves its test code out, which counts where the set asks for it
                if inside.is_empty() || blocks.tests() {
                    inside.push(vec![id.clone()]);
                }
                // each piece named by what it holds, which no other piece of the finer set does
                for holds in inside.into_iter().filter(|holds| !holds.iter().any(|h| *h != *id && named.contains(h))) {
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
    let (refined, functions) = (refined.into_inner(), functions.into_inner());
    assert!(refined > 100 && functions > 100, "the levels have finer ones, down to the functions: {refined}, {functions}");
}

/// What enters a place is what the rest of the program uses of the blocks in it, the interface of the closed block; and what
/// leaves it is what those blocks use of the rest. Opening the block neither loses a use nor brings one in.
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
            let names = |o: &Outline, enters: bool| {
                let mut out: BTreeMap<String, usize> = BTreeMap::new();
                let rest: HashSet<&str> = o.blocks.iter().filter(|b| b.rest).map(|b| b.name.as_str()).collect();
                for l in o.lines.iter().filter(|l| rest.contains(if enters { l.from.as_str() } else { l.to.as_str() })) {
                    for n in &l.names {
                        *out.entry(n.id.clone()).or_default() += n.uses;
                    }
                }
                out
            };
            for (says, enters) in [("offers", true), ("uses", false)] {
                let (whole, open) = (names(&o, enters), names(&i, enters));
                if whole != open {
                    return Err(format!("`{}` closed {says} {whole:?}, open {open:?}", b.name));
                }
            }
        }
        Ok(())
    });
}

/// A place that holds one block alone, that is no test code, is passed through to the first place that holds several, and the
/// answer says which was asked: it is what asking for that place gives. One block stands alone only where it holds none. Asked also of a
/// package of which nothing but its own module is no test code, which opens into the functions of that module.
#[test]
fn a_place_of_one_block_is_that_block_opened() {
    let mut passed = 0;
    let test = "from pack.sums import total\n\n\ndef test_total() -> None:\n    assert total(1) == 3\n";
    let own = written(&[
        ("pyproject.toml", "[project]\nname = \"pack\"\nversion = \"0.1.0\"\n"),
        ("pack/__init__.py", ""),
        ("pack/sums/__init__.py", "def price(x: int) -> int:\n    return 2 * x\n\n\ndef total(x: int) -> int:\n    return price(x) + 1\n"),
        ("pack/sums/test_total.py", test),
        ("pack/tests/__init__.py", ""),
        ("pack/tests/test_more.py", test),
    ]);
    assert_eq!(names_of(&top(&own).blocks), ["total", "price"]);
    for (name, g) in graphs().iter().chain([&("a package of its own module".to_string(), own)]) {
        let h = Hierarchy::of(g);
        for blocks in whole(g) {
            let opens = |b: &Block| h.inside(&b.holds[0]).is_ok_and(|inside| inside.blocks().len() > 1);
            if let ([only], false) = (blocks.blocks(), blocks.tests()) {
                assert!(!opens(only), "{name}, inside `{}`: `{}` stands alone, and holds blocks", blocks.of(), only.name);
            }
            if !blocks.asked().is_empty() {
                assert_ne!(blocks.asked(), "", "{name}");
                let place = h.inside(blocks.of()).expect("the place that is opened is one");
                assert_eq!(place.blocks(), blocks.blocks(), "{name}: `{}` for `{}`", blocks.of(), blocks.asked());
                passed += 1;
            }
        }
    }
    assert!(passed > 5, "the pairs hold places of one block: {passed}");
}

/// Opening a block gives blocks that are finer than it, never itself: what stands in each stands in it, and where there are
/// several each holds less than it does. A part is opened as a part, by an id of its own, also where a package or a module in
/// it goes by its name.
#[test]
fn opening_a_block_gives_finer_ones() {
    let mut alike = 0;
    for (name, g) in graphs() {
        let h = Hierarchy::of(g);
        let first = g.parts.first().map_or(g.root.clone(), |p| p.id.clone());
        let part = |n: &Node| if n.part.is_empty() { first.clone() } else { n.part.clone() };
        let code = |n: &&Node| !n.library && n.kind != NodeKind::External && n.kind != NodeKind::Module;
        let held = |blocks: &[Block]| -> Vec<BTreeSet<&str>> {
            let set =
                Blocks::new("", blocks.iter().map(|b| Block { name: b.holds.join(" "), holds: b.holds.clone() }).collect(), vec![], true);
            let at =
                |b: &Block| g.nodes.iter().filter(code).filter(|n| home(g, &set, &n.id) == Some(&b.name)).map(|n| n.id.as_str()).collect();
            set.blocks().iter().map(at).collect()
        };
        let ids = h.levels().into_iter().flat_map(|l| l.blocks().iter().flat_map(|b| b.holds.clone()).collect::<Vec<_>>());
        let parts = g.parts.iter().map(|p| format!("part:{}", p.id));
        for id in ids.chain(parts).collect::<BTreeSet<_>>() {
            let inner = h.inside(&id).unwrap_or_else(|why| panic!("{name}: {why}"));
            let whole: BTreeSet<&str> = match id.strip_prefix("part:") {
                Some(part_of) => g.nodes.iter().filter(code).filter(|n| part(n) == part_of).map(|n| n.id.as_str()).collect(),
                None => held(&[Block { name: id.clone(), holds: vec![id.clone()] }]).pop().unwrap_or_default(),
            };
            let finer = held(inner.blocks());
            let inside = finer.iter().all(|b| b.is_subset(&whole));
            let less = finer.len() < 2
                || inner.blocks().iter().zip(&finer).all(|(b, pieces)| pieces.len() < whole.len() || b.holds != [id.clone()]);
            assert!(inside && less, "{name}: `{id}` opened is {:?}", inner.blocks());
            // by its name, a part that holds a package or a module of that name beside others
            let bare = id.strip_prefix("part:").filter(|bare| g.node(bare).is_some());
            alike += usize::from(bare.is_some_and(|bare| h.inside(bare).as_ref() != Ok(&inner)));
        }
    }
    assert!(alike > 0, "the pairs hold a part with a module of its name in it");
}

/// The way on opens the block that holds the most functions of those that hold blocks, and there is none only where no block holds
/// any. It goes further in: the place itself, which a package's own module has among its blocks when it is opened, is no way on.
#[test]
fn the_way_on_opens_the_block_that_holds_the_most() {
    let ways = std::sync::atomic::AtomicUsize::new(0);
    on_every_program(|g, blocks| {
        let h = Hierarchy::of(g);
        let o = Outline::of(g, blocks);
        let several = |id: &str| h.inside(id).is_ok_and(|inside| inside.blocks().len() > 1);
        let whole = |b: &Outlined| match b.holds.as_slice() {
            [one] => Some(one.clone()),
            _ => g.parts.iter().map(|p| &p.id).find(|id| **id == b.name).map(|id| format!("part:{id}")),
        };
        let further = |id: &String| h.inside(id).is_ok_and(|inside| inside.of() != blocks.of() || inside.blocks() != blocks.blocks());
        let on = |b: &&Outlined| !b.rest && whole(b).is_some_and(|id| several(&id) && further(&id));
        let most = o.blocks.iter().filter(on).map(|b| b.open.of).max();
        let Some(next) = &o.next else {
            return most.map_or(Ok(()), |of| Err(format!("no way on, where a block of {of} functions holds blocks")));
        };
        ways.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let opened = h.inside(next).map_err(|why| format!("`{next}` opens nothing: {why}"))?;
        let from = o.blocks.iter().find(|b| Some(b.open.of) == most && b.name == *next || whole(b).as_deref() == Some(next));
        match from {
            Some(b) if several(next) && Some(b.open.of) == most && !opened.blocks().is_empty() && further(next) => Ok(()),
            _ => Err(format!("`{next}` is not the block that holds the most of {:?}", names_of(&o.blocks))),
        }
    });
    assert!(ways.into_inner() > 100, "the places have a way on");
}

/// The rest of the program is named by what of it uses the blocks or is used by them, worked out from the uses that count, and by
/// nothing else of it; no name of one is a block's.
#[test]
fn the_rest_is_named_by_what_has_a_use() {
    let (named, left_out) = (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));
    on_every_program(|g, blocks| {
        let o = Outline::of(g, blocks);
        let Some(rest) = o.blocks.iter().find(|b| b.rest) else { return Ok(()) };
        let around =
            Blocks::new("", rest.holds.iter().map(|id| Block { name: id.clone(), holds: vec![id.clone()] }).collect(), vec![], false);
        let of = |id: &str| home(g, &around, id).map(|name| around.blocks().iter().find(|b| b.name == name).unwrap().holds[0].clone());
        let inner = |id: &str| home(g, blocks, id).is_some_and(|b| b != rest.name);
        let mut met: BTreeSet<String> = BTreeSet::new();
        for (src, dst, ..) in counted(g, blocks.tests()) {
            for (a, b) in [(&src, &dst), (&dst, &src)] {
                met.extend(of(a).filter(|_| inner(b) && !inner(a)));
            }
        }
        named.fetch_add(met.len(), std::sync::atomic::Ordering::Relaxed);
        left_out.fetch_add(rest.holds.len() - met.len(), std::sync::atomic::Ordering::Relaxed);
        let said: BTreeSet<String> = rest.packages.iter().map(|p| p.holds.join(" ")).collect();
        let names: BTreeSet<&str> = rest.packages.iter().map(|p| p.name.as_str()).chain(names_of(&o.blocks)).collect();
        if said != met || names.len() != rest.packages.len() + o.blocks.len() {
            return Err(format!("the rest is named by {:?}, and {met:?} have a use", rest.packages));
        }
        Ok(())
    });
    assert!(named.into_inner() > 100 && left_out.into_inner() > 100, "the pairs hold packages with a use and without one");
}

/// What the world runs of a block is what it runs of the code it holds: a command, a route, a name exported to other programs. A
/// test, a class whose value runs and sketch code are ways into a picture, and no entry of a block.
#[test]
fn an_entry_is_what_the_world_runs() {
    let apart = std::sync::atomic::AtomicUsize::new(0);
    on_every_program(|g, blocks| {
        let mut runs: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        for n in g.nodes.iter().filter(|n| !n.library && (blocks.tests() || !atlas_engine::test_code(n, |id| g.node(id)))) {
            let (Some(e), Some(b)) = (&n.entry, home(g, blocks, &n.id)) else { continue };
            if [EntryKind::Test, EntryKind::Class, EntryKind::Prophecy].contains(&e.kind) {
                apart.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                continue;
            }
            runs.entry((b.to_string(), format!("{:?}", e.kind))).or_default().push(e.label.clone());
        }
        let o = Outline::of(g, blocks);
        let said: BTreeMap<(String, String), Vec<String>> =
            o.blocks.iter().flat_map(|b| b.entries.iter().map(|w| ((b.name.clone(), format!("{:?}", w.kind)), w.labels.clone()))).collect();
        if said == runs {
            Ok(())
        } else {
            Err(format!("it says {said:?}, the code {runs:?}"))
        }
    });
    assert!(apart.into_inner() > 100, "the pairs hold tests and classes whose values run");
}

/// A test is a way in from outside: the outermost level holds no block of test code alone, whatever the program keeps its tests
/// beside.
#[test]
fn no_block_of_tests_stands_on_top() {
    let mut beside = 0;
    for (name, g) in graphs() {
        let test = |b: &Block| {
            let own = |n: &&Node| n.kind == NodeKind::Module && !n.library;
            let held = |n: &&Node| b.holds.iter().any(|id| format!("{}.", n.id).starts_with(&format!("{}.", id.trim_end_matches('$'))));
            let mut held = g.nodes.iter().filter(own).filter(held).peekable();
            held.peek().is_some() && held.all(|n| n.test)
        };
        let h = Hierarchy::of(g);
        let (of, top) = (h.top().of().to_string(), h.top());
        assert!(!top.blocks().iter().any(test), "{name}: {:?}", top.blocks());
        beside += usize::from(h.levels().iter().any(|l| l.of() == of && l.blocks().iter().any(test)));
    }
    assert!(beside > 5, "the pairs hold programs with their tests beside them: {beside}");
}

/// A place of a block is one its code names, or is handed by code that is no test's: what a test hands it is the test's own. The
/// kind is touched all the same, as a whole where nothing else names a place.
#[test]
fn a_place_is_one_the_program_names() {
    let handed = std::sync::atomic::AtomicUsize::new(0);
    on_every_program(|g, blocks| {
        let test = |id: &str| !blocks.tests() && g.node(id).is_some_and(|n| atlas_engine::test_code(n, |id| g.node(id)));
        let mut kinds: BTreeMap<(&str, String), BTreeSet<String>> = BTreeMap::new();
        for n in g.nodes.iter().filter(|n| !n.library && !test(&n.id)) {
            let Some(b) = home(g, blocks, &n.id) else { continue };
            // a place that is only looked at to decide a choice is that choice's
            for (t, at) in n.touches.iter().map(|t| (t, t.drawn())).filter(|(_, at)| !at.test) {
                let kind = at.place.kind().to_string();
                let places = kinds.entry((b, kind.clone())).or_default();
                let own = t.by.is_empty() || t.by.iter().any(|callers| !callers.names().any(test));
                handed.fetch_add(usize::from(!own), std::sync::atomic::Ordering::Relaxed);
                if own {
                    let whole = ["w:Disk:in", "w:Disk:out", "w:open:process"].contains(&at.place.id.as_str());
                    places.insert(if whole { kind } else { at.place.label });
                }
            }
        }
        for ((_, kind), places) in kinds.iter_mut().filter(|(_, places)| places.is_empty()) {
            places.insert(kind.clone());
        }
        let o = Outline::of(g, blocks);
        let said: BTreeMap<(&str, String), BTreeSet<String>> = o
            .blocks
            .iter()
            .flat_map(|b| b.touches.iter().map(|k| ((b.name.as_str(), k.kind.clone()), k.places.iter().cloned().collect())))
            .collect();
        if said == kinds {
            Ok(())
        } else {
            Err(format!("it says {said:?}, the code {kinds:?}"))
        }
    });
    assert!(handed.into_inner() > 10, "tests of the pairs hand the program a place");
}

/// The file a shelf is read from: on the clean side the program names it and so does its outline, on the other only its test
/// does, so the outline says the disk and no place of it.
#[test]
fn a_file_only_a_test_names_is_no_place() {
    let p = common::pair("outline/tested");
    for (g, places) in [(&p.clean, "File(shelf.txt)"), (&p.shortcut, "Disk(read_shelf.path)")] {
        let o = top(g);
        let touches = &block(&o, "shelf").touches;
        assert_eq!(touches.iter().map(|k| (k.kind.as_str(), k.places.clone())).collect::<Vec<_>>(), [("Disk", vec![places.to_string()])]);
    }
    // the shortcut's desk lists whatever folder it runs in, which no word of it names: the disk as a whole
    let o = top(&p.shortcut);
    assert!(block(&o, "desk").touches.iter().any(|k| k.kind == "Disk" && k.places == ["Disk"]), "{:?}", block(&o, "desk").touches);
}

/// A class or a function holds no blocks: asked for by its name or its id, it is refused as what it is, with the module it stands
/// in, which is one that opens.
#[test]
fn a_class_holds_no_blocks() {
    let g = post("python").clean;
    let h = Hierarchy::of(&g);
    for (piece, what) in
        [("Tariff", "class"), ("post.tariff.table.Tariff", "class"), ("read_parcel", "function"), ("Tariff.price", "method")]
    {
        let said = h.inside(piece).expect_err("it holds no blocks");
        let module = if piece == "read_parcel" { "post.parcels.reader" } else { "post.tariff.table" };
        assert!([piece, what, module].iter().all(|word| said.contains(word)) && h.inside(module).is_ok(), "{piece}: {said}");
    }
}

/// Each link of a cycle is told by a use that crosses it, in its direction: code of the block that uses, and what it uses of the other. An
/// import tells it only where nothing but imports cross. The file, from the folder that holds the program, and the line are where the using
/// code stands. Of the uses that say as much it is the first of the cut by classes, in which a module's functions are of its own code: so the
/// outline inside a module, folded back, tells its lines by the uses the module does, and a finer cut changes nothing a coarser one says.
/// The links stand by what is in them, and one runs against the flow only where every other has more in it. How many cycles
/// have a tie for the thinnest, and how many links only imports cross.
fn links_are_told(g: &Graph, blocks: &Blocks, o: &Outline) -> Result<(usize, usize), String> {
    let (mut ties, mut imports) = (0, 0);
    let last = |id: &str| id.rsplit(['.', ':']).next().unwrap_or(id).to_string();
    for c in &o.cycles {
        for l in &c.links {
            let crossing: Vec<Use> = counted(g, blocks.tests())
                .into_iter()
                .filter(|(a, b, ..)| home(g, blocks, a) == Some(&l.from) && home(g, blocks, b) == Some(&l.to))
                .collect();
            let only_imports = crossing.iter().all(|u| u.2 == EdgeKind::Imports);
            // the pieces of the cut by classes, a module's own code before its classes
            let piece = |id: &str| {
                let n = g.node(id).unwrap();
                let class = |d: &&Node| d.kind == NodeKind::Class && d.module == n.module && !d.library;
                let below = |d: &&Node| n.id == d.id || n.id.strip_prefix(&d.id).is_some_and(|rest| rest.starts_with(['.', ':']));
                let module = if n.kind == NodeKind::Module { &n.id } else { &n.module };
                (module.clone(), g.nodes.iter().filter(class).filter(below).map(|d| d.id.clone()).max_by_key(String::len))
            };
            let first = crossing.iter().min_by_key(|u| (rank(u.2), piece(&u.0), piece(&u.1)));
            imports += usize::from(only_imports);
            let tells = |(src, dst, kind, via): &Use| {
                let (user, used) = (g.node(src).unwrap(), g.node(dst).unwrap());
                let named = via.clone().filter(|_| by_name(*kind)).unwrap_or_else(|| last(dst));
                let says = |said: &str, name: &str, n: &Node| {
                    said.contains(name) || n.cls.as_ref().is_some_and(|c| said.contains(&last(c))) || said.contains(&n.name)
                };
                // a name that is imported or read is written on the line its edge says, and other code within the piece that uses
                let edge = |e: &&atlas_engine::Edge| e.kind == *kind && (&e.src, &e.dst, &e.via) == (src, dst, via);
                let (from, to) = match kind {
                    EdgeKind::Imports | EdgeKind::Reads => {
                        g.edges.iter().find(edge).and_then(|e| e.line).map_or((0, 0), |line| (line, line))
                    }
                    _ => user.span.unwrap_or((1, u32::MAX)),
                };
                (only_imports || *kind != EdgeKind::Imports)
                    && says(&l.user, &last(src), user)
                    && says(&l.used, &named, used)
                    && Path::new(&user.file).ends_with(&l.file)
                    && Path::new(&l.file).is_relative()
                    && (from..=to.max(from)).contains(&l.line)
            };
            if l.uses != crossing.len() || !crossing.iter().any(tells) {
                return Err(format!("{l:?} is told by none of {crossing:?}"));
            }
            if !first.is_some_and(tells) {
                return Err(format!("{l:?} is not told by {first:?}, the first of {crossing:?}"));
            }
        }
        let fewest = c.links.iter().map(|l| l.uses).min();
        let thinnest: Vec<&str> = c.links.iter().filter(|l| Some(l.uses) == fewest).map(|l| l.from.as_str()).collect();
        ties += usize::from(thinnest.len() > 1);
        let against: Vec<&str> = c.links.iter().filter(|l| l.against).map(|l| l.from.as_str()).collect();
        if against != if thinnest.len() == 1 { thinnest.clone() } else { vec![] } || !c.links.windows(2).all(|w| w[0].uses <= w[1].uses) {
            return Err(format!("{:?} against the flow, the thinnest from {thinnest:?}", c.links));
        }
    }
    Ok((ties, imports))
}

#[test]
fn a_link_is_told_by_a_use_that_crosses_it() {
    let (ties, imports) = (std::sync::atomic::AtomicUsize::new(0), std::sync::atomic::AtomicUsize::new(0));
    on_every_program(|g, blocks| {
        let (tied, imported) = links_are_told(g, blocks, &Outline::of(g, blocks))?;
        ties.fetch_add(tied, std::sync::atomic::Ordering::Relaxed);
        imports.fetch_add(imported, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    });
    let (ties, imports) = (ties.into_inner(), imports.into_inner());
    assert!(ties > 0 && imports > 0, "the pairs hold a cycle of a tie, and a link of imports alone: {ties}, {imports}");
}

/// An import is written where its edge says: on the line that names what it brings, or that opens the statement that does, in
/// every language whose reader draws imports.
#[test]
fn an_import_stands_on_its_line() {
    let mut met: BTreeMap<&str, usize> = BTreeMap::new();
    let mut broken = vec![];
    for (name, g) in graphs() {
        for e in g.edges.iter().filter(|e| e.kind == EdgeKind::Imports) {
            // the lines of a notebook are its cells', which its file wraps in JSON
            let Some(src) = g.node(&e.src).filter(|n| !n.library && !n.file.ends_with(".ipynb")) else { continue };
            let text = std::fs::read_to_string(&src.file).expect("reads the file of a module");
            let extension = src.file.rsplit('.').next().unwrap_or_default();
            let line = e.line.and_then(|l| text.lines().nth(l as usize - 1)).unwrap_or_default().trim_start();
            let opens =
                ["from ", "import ", "use ", "pub use ", "pub(crate) use ", "pub(super) use "].iter().any(|word| line.starts_with(word));
            if !opens {
                broken.push(format!("{name}: {} imports {} on {:?}: {line:?}", e.src, e.dst, e.line));
            }
            *met.entry(if extension == "rs" { "rust" } else { "python" }).or_default() += 1;
        }
    }
    assert!(broken.is_empty(), "{} broken:\n{}", broken.len(), broken.join("\n"));
    assert!(["python", "rust"].iter().all(|l| met.get(l).is_some_and(|n| *n > 50)), "{met:?}");
}

/// What the text says of a block, taken apart: its rows, each what it lists.
fn rows(section: &str) -> Vec<Vec<String>> {
    let row = |l: &str| Some(l.strip_prefix("  ")?.split_once("  ")?.1.trim().split(", ").map(str::to_string).collect());
    section.lines().skip(1).filter_map(row).collect()
}

/// The text says the numbers and the names the data has, and no other, whatever words it puts around them. Every block stands in
/// its place in the order; with what it is for, how much of it the others use, and the names it offers, those left out as
/// a count, the entries by their number, the kinds of places, and each block it uses with how often. Of more blocks than a
/// reader oversees, each stands on a line with how often the others use it, which is all of its interface, how many of its
/// functions they run, where it holds any, and what it is for: a block of types or of constants is used as much as another.
/// Every cycle is said with its links, each with its number, its two pieces and where it is written. The diagram draws the same
/// blocks, lines and links.
fn says_the_outline(o: &Outline) -> Result<(), String> {
    let (text, diagram) = (o.text(&Look::plain()), o.mermaid());
    let wrong = |what: String| Err(format!("{what}:\n{text}"));
    let inner = o.blocks.iter().filter(|b| !b.rest).count();
    let brief = inner > GLANCE;
    let mut at = 0;
    for b in &o.blocks {
        let on_a_line = brief && !b.rest;
        let head = format!("{}{}", if on_a_line { "\n  " } else { "\n\n" }, b.name);
        let used = format!("{} of {}", b.open.used, b.open.of);
        let uses: usize = b.interface.iter().map(|n| n.uses).sum();
        let after = |i: usize| {
            let rest = text[i + head.len()..].split('\n').next().unwrap_or_default();
            if on_a_line {
                let numbers = rest.strip_suffix(&b.doc).unwrap_or(rest).split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty());
                let said: Vec<usize> = numbers.filter_map(|n| n.parse().ok()).collect();
                let has = [uses, b.open.used, b.open.of];
                rest.starts_with("  ") && said == has[..if b.open.of > 0 { 3 } else { 1 }]
            } else {
                rest.is_empty() || rest.starts_with(" · ")
            }
        };
        let found = text[at..].match_indices(&head).map(|(i, _)| at + i).find(|i| after(*i));
        let Some(found) = found else { return wrong(format!("the text does not say `{}` in its place", b.name)) };
        at = found + 1;
        let section = text[found..].trim_start_matches('\n').split(if on_a_line { "\n" } else { "\n\n" }).next().unwrap_or_default();
        if !section.lines().next().unwrap_or_default().ends_with(&b.doc) {
            return wrong(format!("`{}` is for {:?}", b.name, b.doc));
        }
        if on_a_line {
            continue;
        }
        let rows = rows(section);
        // the first of `names`, each with its number, and those left out as a count
        let lists = |names: &[(String, usize)], row: &Vec<String>| {
            let (more, shown): (Vec<&String>, Vec<&String>) = row.iter().partition(|item| item.starts_with("+ "));
            let left: usize = more.iter().filter_map(|m| m[2..].parse::<usize>().ok()).sum();
            let same =
                |(item, (name, uses)): (&&String, &(String, usize))| item.starts_with(name.as_str()) && item.ends_with(&format!(" {uses}"));
            shown.len() + left == names.len() && shown.iter().zip(names).all(same)
        };
        let mut uses: Vec<(String, usize)> = o.lines.iter().filter(|l| l.from == b.name).map(|l| (l.to.clone(), l.uses)).collect();
        uses.sort_by_key(|(_, uses)| std::cmp::Reverse(*uses));
        let offers: Vec<(String, usize)> = b.interface.iter().map(|n| (n.name.clone(), n.uses)).collect();
        for (what, names) in [("uses", uses), ("offers", if b.rest { vec![] } else { offers })] {
            if !names.is_empty() && !rows.iter().any(|row| lists(&names, row)) {
                return wrong(format!("`{}` {what} {names:?}", b.name));
            }
        }
        if b.rest {
            if !b.packages.iter().take(12).all(|p| section.contains(&p.name)) {
                return wrong(format!("the rest is {:?}", b.packages));
            }
            continue;
        }
        if b.open.of > 0 && !rows.iter().any(|row| row[0].starts_with(&used)) {
            return wrong(format!("`{}` is used {used}", b.name));
        }
        let numbers: Vec<String> = b.entries.iter().map(|w| format!("{} ", w.labels.len())).collect();
        let counts = |row: &Vec<String>| row.len() == numbers.len() && row.iter().zip(&numbers).all(|(item, n)| item.starts_with(n));
        if !numbers.is_empty() && !rows.iter().any(counts) {
            return wrong(format!("`{}` has the entries {:?}", b.name, b.entries));
        }
        let places = |row: &Vec<String>| {
            let says = |(item, k): (&String, &atlas_engine::outline::Kind)| item.starts_with(&k.kind) || k.places == [item.clone()];
            row.len() == b.touches.len() && row.iter().zip(&b.touches).all(says)
        };
        if !b.touches.is_empty() && !rows.iter().any(places) {
            return wrong(format!("`{}` touches {:?}", b.name, b.touches));
        }
    }
    for c in &o.cycles {
        if !text.contains(&c.blocks.join(" ⇄ ")) {
            return wrong(format!("the cycle {:?} is not said", c.blocks));
        }
        let said = |l: &&atlas_engine::outline::Link| {
            let (number, place) = (format!(" {} ", l.uses), format!("{}:{}", l.file, l.line));
            let words = [&l.from, &l.to, &number, &l.user, &l.used, &place];
            text.lines().any(|line| words.iter().all(|word| line.contains(word.as_str())))
        };
        let shown = c.links.iter().take_while(said).count();
        let left = c.links.len() - shown;
        if shown == 0 || left > 0 && !text.contains(&format!("\n  + {left}\n")) {
            return wrong(format!("{shown} of the links {:?} are said", c.links));
        }
    }
    let ends = text.trim_end().rsplit("\n\n").next().unwrap_or_default();
    if o.next.as_ref().is_some_and(|next| !ends.contains(next)) || !o.asked.is_empty() && !text.contains(&o.asked) {
        return wrong(format!("the way on is {:?}, and {:?} was asked", o.next, o.asked));
    }
    let count = |what: &str| diagram.lines().filter(|l| l.contains(what)).count();
    let against = o.cycles.iter().flat_map(|c| &c.links).filter(|l| l.against).count();
    if (count("[\""), count("-->"), count("linkStyle")) != (o.blocks.len(), o.lines.len(), against) {
        return Err(format!("the diagram draws another outline:\n{diagram}"));
    }
    Ok(())
}

#[test]
fn the_text_and_the_diagram_say_the_outline() {
    on_every_program(|g, blocks| says_the_outline(&Outline::of(g, blocks)));
}

/// What a module of a drawn program holds, each with how it calls: two functions, and two classes with a method each, in an order that is not
/// that of their names.
const CALLERS: [&str; 4] = ["take", "give", "Zinc.melt", "Alum.add"];

/// A program of small modules, drawn by its uses: each a call of the first function of a module by one of the `CALLERS` of another, or an
/// import of a constant of it.
fn drawn(modules: usize, uses: &BTreeSet<(usize, usize, Option<usize>)>) -> Graph {
    let module = |i: usize| format!("m{i}");
    let node = |id: String, kind: NodeKind, i: usize| Node {
        name: id.rsplit('.').next().unwrap_or_default().to_string(),
        cls: if kind == NodeKind::Method { id.rsplit_once('.').map(|(class, _)| class.to_string()) } else { None },
        id,
        kind,
        module: module(i),
        file: format!("/subject/m{i}.py"),
        span: Some((10 * i as u32 + 1, 10 * i as u32 + 9)),
        doc: if i % 3 == 0 { String::new() } else { format!("What module {i} is for.") },
        ..Default::default()
    };
    let line = |src: String, dst: String, kind: EdgeKind, via: Option<String>, line: Option<u32>| atlas_engine::Edge {
        src,
        dst,
        kind,
        via,
        weight: None,
        arms: vec![],
        uses: false,
        spelled: atlas_engine::Spelled::ByName,
        line,
        hands_on: false,
    };
    let holds = |i: usize| {
        CALLERS.iter().flat_map(move |name| match name.split_once('.') {
            Some((class, _)) => vec![(format!("m{i}.{class}"), NodeKind::Class), (format!("m{i}.{name}"), NodeKind::Method)],
            None => vec![(format!("m{i}.{name}"), NodeKind::Function)],
        })
    };
    let nodes = (0..modules)
        .flat_map(|i| [node(module(i), NodeKind::Module, i)].into_iter().chain(holds(i).map(move |(id, kind)| node(id, kind, i))));
    let holds = (0..modules).flat_map(|i| holds(i).map(move |(id, _)| line(module(i), id, EdgeKind::Contains, None, None)));
    // the graph has the uses by who uses, in the order they are written
    let mut uses: Vec<_> = uses.iter().filter(|(a, b, _)| a != b && *a.max(b) < modules).collect();
    uses.sort_by_key(|(a, b, by)| (a, by, b));
    let uses = uses.into_iter().map(|&(a, b, by)| match by {
        Some(by) => line(format!("m{a}.{}", CALLERS[by]), format!("m{b}.{}", CALLERS[0]), EdgeKind::Calls, None, None),
        None => line(module(a), module(b), EdgeKind::Imports, Some(format!("C{b}")), Some(10 * a as u32 + 2)),
    });
    Graph {
        root: "subject".into(),
        project_root: "/subject".into(),
        nodes: nodes.collect(),
        edges: holds.chain(uses).collect(),
        ..Default::default()
    }
}

proptest! {
    /// Of any program, whatever uses what in it and however many blocks it has: each link is told by a use that crosses it, the first of
    /// the cut by classes, and the text and the diagram say what the outline has, a cycle of many links and a set of many blocks too.
    #[test]
    fn a_drawn_program_is_told_and_said(
        modules in 1..22usize,
        uses in proptest::collection::btree_set((0..6usize, 0..6usize, proptest::option::of(0..CALLERS.len())), 0..24),
    ) {
        let g = drawn(modules, &uses);
        let held: Vec<Block> = (0..modules).map(|i| Block { name: format!("m{i}"), holds: vec![format!("m{i}")] }).collect();
        let blocks = Blocks::new("", held, vec![], false);
        let o = Outline::of(&g, &blocks);
        prop_assert_eq!(o.lines.iter().map(|l| l.uses).sum::<usize>(), uses.iter().filter(|(a, b, _)| a != b && *a.max(b) < modules).count());
        let told = links_are_told(&g, &blocks, &o);
        prop_assert!(told.is_ok(), "{:?}", told);
        let said = says_the_outline(&o);
        prop_assert!(said.is_ok(), "{}", said.unwrap_err());
    }
}

/// How wide a terminal is says nothing: the text has the same words at every width, and what a block lists, a name with its number,
/// is never broken over two lines.
#[test]
fn a_line_breaks_between_a_name_and_the_next() {
    on_every_program(|g, blocks| {
        let o = Outline::of(g, blocks);
        let plain = o.text(&Look::plain());
        for width in [30, 60, 100] {
            let narrow = o.text(&Look { width: Some(width), ..Look::plain() });
            if narrow.split_whitespace().ne(plain.split_whitespace()) {
                return Err(format!("at {width}:\n{narrow}\nand on one line:\n{plain}"));
            }
            let items = plain.split("\n\n").flat_map(rows).flatten().filter(|item| item.ends_with(|c: char| c.is_ascii_digit()));
            for item in items {
                if !narrow.lines().any(|line| line.contains(&item)) {
                    return Err(format!("`{item}` is broken at {width}:\n{narrow}"));
                }
            }
        }
        Ok(())
    });
}
