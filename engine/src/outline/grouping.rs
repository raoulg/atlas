//! What someone says stands together: groups, each a name and what it holds, as they are given and before any program is asked
//! (`docs/reference/mathematics.md`, "Grouping"). Where a group stands is the program's to say (`outline::tree`).

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// The name an outline has for the block that is the rest of the program.
pub(super) const REST: &str = "the rest";

/// Groups, as someone gives them. As data it is the list of them, which is what a file's `groups` and a view's hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grouping {
    pub groups: Vec<Group>,
}

impl Serialize for Grouping {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.groups.serialize(s)
    }
}

/// Refused in the words of `Grouping::of`.
impl<'de> Deserialize<'de> for Grouping {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Grouping, D::Error> {
        Grouping::of(&Value::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

/// A name, and what stands together under it.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub holds: Vec<Held>,
    /// A block around what it holds that it does not stand in: it stands further out, in what that block stands in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outside: Option<String>,
}

/// What a group holds: a piece of the program, by its id or by the name an outline prints of it, or a group written inside it.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
pub enum Held {
    Code(String),
    Group(Group),
}

impl Grouping {
    /// Whether it says nothing: a view with it is the one without.
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// The grouping a text gives as JSON, `{"groups": [{"name": "Runs", "holds": ["shop.orders", "shop.web.page"]}]}`.
    pub fn read(text: &str) -> Result<Grouping, String> {
        const FORM: &str = "`{\"groups\": [{\"name\": \"..\", \"holds\": [\"..\"]}]}`";
        let data: Value = serde_json::from_str(text).map_err(|e| format!("The grouping is no JSON: {e}. It has the form {FORM}."))?;
        let members = data.as_object().ok_or(format!("A grouping has the form {FORM}."))?;
        if let Some(other) = members.keys().find(|k| *k != "groups") {
            return Err(format!("A grouping has no member `{other}`. It has the form {FORM}."));
        }
        Grouping::of(members.get("groups").ok_or(format!("The grouping has no `groups`. It has the form {FORM}."))?)
    }

    /// The grouping of a list of groups, as data.
    pub fn of(groups: &Value) -> Result<Grouping, String> {
        let groups = groups.as_array().ok_or("`groups` is a list of groups, each with a `name` and what it `holds`.")?;
        Ok(Grouping { groups: groups.iter().map(|g| Group::of(g, "`groups`")).collect::<Result<_, _>>()? })
    }
}

/// A name as an outline says it, on one line.
fn on_a_line(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Group {
    /// The group `data` gives, `within` the list it stands in.
    fn of(data: &Value, within: &str) -> Result<Group, String> {
        let members =
            data.as_object().ok_or_else(|| format!("In {within} stands {data}, which is no group: it has a `name` and `holds`."))?;
        let name = match members.get("name") {
            Some(Value::String(name)) if !name.trim().is_empty() => on_a_line(name),
            None | Some(Value::String(_)) => {
                let holds = members.get("holds").map_or("nothing".to_string(), Value::to_string);
                return Err(format!("A group in {within} has no name: the one that holds {holds}."));
            }
            Some(other) => return Err(format!("The name of a group in {within} is {other}, which is no text.")),
        };
        if name == REST {
            return Err(format!("A group in {within} has the name `{REST}`, by which an outline says what stands around its blocks."));
        }
        if let Some(other) = members.keys().find(|k| !["name", "holds", "outside"].contains(&k.as_str())) {
            return Err(format!(
                "The group `{name}` has a member `{other}`. A group has a `name`, what it `holds` and, where it stands further out than that, the block it stands `outside`."
            ));
        }
        let held = |h: &Value| match h {
            Value::String(id) => Ok(Held::Code(on_a_line(id))),
            Value::Object(_) => Group::of(h, &format!("the group `{name}`")).map(Held::Group),
            other => Err(format!("The group `{name}` holds {other}, which is no id and no group.")),
        };
        let holds = members.get("holds").and_then(Value::as_array);
        let holds = holds.ok_or_else(|| format!("The group `{name}` has no list `holds`: the ids of what stands in it."))?;
        let holds = holds.iter().map(held).collect::<Result<_, _>>()?;
        let outside = match members.get("outside") {
            None => None,
            Some(Value::String(id)) if !id.trim().is_empty() => Some(on_a_line(id)),
            Some(other) => return Err(format!("The group `{name}` stands `outside` {other}, which is the id of no block.")),
        };
        Ok(Group { name, holds, outside })
    }

    /// What it holds, as it is written, for a message.
    pub(super) fn said(&self) -> String {
        let held = self.holds.iter().map(|h| match h {
            Held::Code(id) => format!("`{id}`"),
            Held::Group(inner) => format!("the group `{}`", inner.name),
        });
        held.collect::<Vec<_>>().join(", ")
    }
}
