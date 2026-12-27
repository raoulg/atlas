//! What a picture has in sight: the question it asks, the fibers it keeps and the boxes it opens (`design.md` §1, "A
//! view is data"). The question is what flows, the flowchart, or what uses what, the outline (`outline`; `mathematics.md`,
//! "Outline"), and both are asked of one place. The fibers are the route, the kind of route, the part, the packages in focus
//! and, in the overview, the code that is no test code unless `tests` keeps it; the boxes opened are an order ideal of each forest the code is read into (parts into packages,
//! a route's steps into their bodies, families into their members, a place into the places it
//! stands for, a directory into its files). The page applies the fibers first, then the quotients
//! by the ideals' cuts (`view`), and writes its sight to its address after every drawing, so that a
//! picture is a link; `atlas-code view --view`, `atlas-code mcp`'s `view` and `look` hand a page the sight an
//! agent wrote.
//!
//! Its serde form is the page's: `{outline, route, kind, part, focus, beside, groups, tests, errors, receivers, compact, open: {parts, units,
//! steps, functions, families, places, dirs, classes, bases, flat, libraries}}`, every member optional, an empty one left out:
//! what no member names is closed, and a sight without `outline` is of the flowchart. A member the page does not know is refused, so that a sight misspelt is said, not drawn as no
//! sight at all; but `closed`, which a link can hold, is read and says nothing.

use std::collections::BTreeSet;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::model::EntryKind;
use crate::outline::grouping::Grouping;

/// The fibers a picture keeps and the boxes it opens.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Sight {
    /// The outline of the place `part` and `focus` name, instead of its flowchart: its blocks and what uses what among them,
    /// those of `open.parts` and `open.units` opened into their own (`mathematics.md`, "Outline"). It reads `tests` too; a
    /// route and a kind of route are fibers of the flowchart, and so are the other folds.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outline: bool,
    /// One route, by its entry's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    /// The code the routes of one kind reach: a fiber of the overview and of a focus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<EntryKind>,
    /// One part, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// What is in focus: a package or a function by its id, a class or a base class by its block (`cls:…`, `fam:…`). A package that is no
    /// block of the picture (a part's own package) names the blocks it is made of, and so does a part by its id, `part:shop`.
    /// A package's own module (`pkg$`) that holds no code is a block of the outline, and in the flowchart the package around it.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub focus: BTreeSet<String>,
    /// The outline sets the blocks in focus beside one another, each a column. Without it they are one place, as the blocks of a
    /// folder are, drawn as what stands in it (`mathematics.md`, "An outline as a picture"). It says nothing of fewer than two.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub beside: bool,
    /// The groups the outline is drawn with, each a name, what it holds and, where it stands further out than that, the block it
    /// stands outside, as `atlas-code outline --groups` takes them (`mathematics.md`, "Grouping"). In `focus` and `open.units` a group goes by its id, `group:Runs`, or by its name where no code
    /// has that for its id. The flowchart draws none of them; a group in focus is there the code it names.
    #[serde(default, skip_serializing_if = "Grouping::is_empty")]
    pub groups: Grouping,
    /// The overview keeps the test code. Without it, the overview is the fiber of the code that is no
    /// test code: no test, no code a reader marks as test code, no code in a test module.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tests: bool,
    /// A route's errors are drawn as boxes. Without it, an error that only leaves is counted on each step that hands it
    /// on (`mathematics.md`, "Errors counted on the arrow").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub errors: bool,
    /// A route draws a line from each value to the steps that run on it. Without it, such a step is named by the value
    /// (`model.forward`; `mathematics.md`, "The receiver is a channel of its own").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub receivers: bool,
    /// A route is drawn compact, top to bottom: a value one step makes and later steps take stands on its lines, and what
    /// every step of a frame shares is said once on the frame (`mathematics.md`, "String diagram: a value on its line").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compact: bool,
    #[serde(default, skip_serializing_if = "Opened::is_empty")]
    pub open: Opened,
    /// What a link says is closed. It says nothing: a box is closed where `open` does not name it.
    #[serde(default, skip_serializing, deserialize_with = "unsaid")]
    pub closed: (),
}

/// Reads a member that says nothing, whatever it holds.
fn unsaid<'de, D: serde::Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    serde::de::IgnoredAny::deserialize(d).map(|_| ())
}

/// The boxes opened, in each forest: a set closed downwards, since what is opened inside a closed
/// box does not show.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Opened {
    /// Parts, opened into their packages.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub parts: BTreeSet<String>,
    /// Packages, opened into what they hold.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub units: BTreeSet<String>,
    /// Steps of the route, by their path through it (`pkg.cli.build/2`).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub steps: BTreeSet<String>,
    /// Functions, every step that runs one opened at once.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub functions: BTreeSet<String>,
    /// Families of types, opened into their members.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub families: BTreeSet<String>,
    /// Places that stand for others, opened into them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub places: BTreeSet<String>,
    /// Directories, opened into their files.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub dirs: BTreeSet<String>,
    /// Classes, opened into their constructor and methods.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub classes: BTreeSet<String>,
    /// The classes of one base in one package (`pkg.Base@pkg.sub`), opened into the classes.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub bases: BTreeSet<String>,
    /// Packages opened by base class: each holds its functions itself, whatever module they are written in.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub flat: BTreeSet<String>,
    /// Libraries, by their names, and homes of the program's own types, by `~` and the frame (`~n:unit:pkg`, `~` for the
    /// whole picture), opened into the types the overview or the focus holds of them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub libraries: BTreeSet<String>,
}

impl Opened {
    /// Nothing opened: the coarsest picture of the fibers kept.
    pub fn is_empty(&self) -> bool {
        [
            &self.parts,
            &self.units,
            &self.steps,
            &self.functions,
            &self.families,
            &self.places,
            &self.dirs,
            &self.classes,
            &self.bases,
            &self.flat,
            &self.libraries,
        ]
        .iter()
        .all(|s| s.is_empty())
    }
}

/// A sight written as JSON, as the page's address and an agent write it.
impl FromStr for Sight {
    type Err = serde_json::Error;

    fn from_str(s: &str) -> Result<Sight, serde_json::Error> {
        serde_json::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sight_reads_and_writes_as_the_page_does() {
        let text = r#"{"route":"fixture.cli.build","open":{"functions":["fixture.build.Pipeline.run"]}}"#;
        let sight: Sight = text.parse().unwrap();
        assert_eq!(sight.route.as_deref(), Some("fixture.cli.build"));
        assert_eq!(serde_json::to_string(&sight).unwrap(), text, "what is not given is left out");
        assert_eq!(serde_json::to_string(&Sight::default()).unwrap(), "{}");
        let kind: Sight = r#"{"kind":"cli","focus":["a","a"]}"#.parse().unwrap();
        assert_eq!((kind.kind, kind.focus.len()), (Some(EntryKind::Cli), 1), "a set holds a package once");
        let compact = r#"{"route":"fixture.cli.build","compact":true}"#;
        assert_eq!(serde_json::to_string(&compact.parse::<Sight>().unwrap()).unwrap(), compact, "a route drawn compact says so");
        let outline = r#"{"outline":true,"focus":["a"],"open":{"units":["a.b"]}}"#;
        assert_eq!(serde_json::to_string(&outline.parse::<Sight>().unwrap()).unwrap(), outline, "an outline says so");
        let beside = r#"{"outline":true,"focus":["a","b.c"],"beside":true,"tests":true}"#;
        assert_eq!(serde_json::to_string(&beside.parse::<Sight>().unwrap()).unwrap(), beside, "blocks beside one another say so");
        let groups = r#"{"outline":true,"focus":["group:Runs"],"groups":[{"name":"Runs","holds":["a",{"name":"In","holds":["b.c"],"outside":"b"}]}]}"#;
        assert_eq!(serde_json::to_string(&groups.parse::<Sight>().unwrap()).unwrap(), groups, "groups stand as they are given");
        let none = r#"{"outline":true,"groups":[]}"#.parse::<Sight>().unwrap();
        assert_eq!(none, r#"{"outline":true}"#.parse().unwrap(), "an empty grouping is none");
        assert_eq!(serde_json::to_string(&none).unwrap(), r#"{"outline":true}"#);
        let flowchart: Sight = r#"{"focus":["a"],"open":{"units":["a.b"]}}"#.parse().unwrap();
        assert!(!flowchart.outline, "a sight that does not say which is of the flowchart");
    }

    /// A box is closed where `open` does not name it, so a link that names what is closed is the link without it.
    #[test]
    fn a_link_that_says_what_is_closed_opens_as_the_one_without() {
        let link: Sight = r#"{"focus":["a"],"closed":{"libraries":["torch"]}}"#.parse().unwrap();
        assert_eq!(link, r#"{"focus":["a"]}"#.parse().unwrap());
        assert_eq!(serde_json::to_string(&link).unwrap(), r#"{"focus":["a"]}"#, "it is not written again");
    }

    #[test]
    fn a_member_the_page_does_not_know_is_refused() {
        let e = "{\"rout\":\"x\"}".parse::<Sight>().unwrap_err().to_string();
        assert!(e.contains("unknown field `rout`"), "{e}");
        assert!("{\"open\":{\"step\":[\"x\"]}}".parse::<Sight>().is_err());
        assert!("{\"kind\":\"command\"}".parse::<Sight>().is_err(), "a kind is an entry's kind");
        // groups that have not the form are refused in the words the outline refuses them in
        let groups = serde_json::json!([{"name": "Runs"}]);
        let e = serde_json::json!({"outline": true, "groups": groups}).to_string().parse::<Sight>().unwrap_err().to_string();
        assert!(e.contains(&Grouping::of(&groups).unwrap_err()), "{e}");
    }
}
