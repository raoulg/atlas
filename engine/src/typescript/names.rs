//! How TypeScript writes the names a module's code reads and the names it binds (`crate::names`), and which declarations of a module
//! are pieces of the graph.

use std::collections::HashMap;

use tree_sitter::Node as TsNode;

use super::body::pattern_names;
use super::module::Module;
use super::paths::function_node;
use crate::body::Range;
use crate::builder::GraphBuilder;
use crate::names::{names, Around, Names, Scope, Syntax};
use crate::tree::{named_children, text, walk};

const SYNTAX: Syntax = Syntax {
    names: &["identifier", "type_identifier", "shorthand_property_identifier"],
    // what a module exports by a list or takes from another it gives to others
    skipped: &["import_statement", "export_clause", "namespace_export"],
    before: &["decorator"],
    functions: &[],
    label,
    path,
    binds,
    written: |_, _, _| vec![],
};

/// What declares a name in the block or the module it stands in.
const DECLARES: &[&str] = &[
    "function_declaration",
    "generator_function_declaration",
    "function_signature",
    "class_declaration",
    "abstract_class_declaration",
    "interface_declaration",
    "type_alias_declaration",
    "enum_declaration",
    "internal_module",
    "module",
];

fn range(n: TsNode) -> Range {
    (n.start_byte(), n.end_byte())
}

/// Whether the name `n` names nothing of the module where it stands: a part of a path that starts elsewhere, an element of the page
/// (`<div>`), a name a type gives a part of its own, and the default a module exports, which it gives to others.
fn label(n: TsNode, around: &Around, src: &[u8]) -> bool {
    let (Some(p), field) = (around.up(0), around.field(0)) else { return false };
    match p.kind() {
        "nested_type_identifier" | "index_signature" | "type_predicate" => field == Some("name"),
        "infer_type" => true,
        "export_statement" => field == Some("value"),
        "jsx_opening_element" | "jsx_closing_element" | "jsx_self_closing_element" => {
            field == Some("name") && text(n, src).starts_with(char::is_lowercase)
        }
        _ => false,
    }
}

/// The names after `n` in the path it starts: `LIMIT` of `lines.LIMIT`, `Money` of the type `lines.Money`.
fn path<'s>(_: TsNode, around: &Around, src: &'s [u8]) -> Vec<&'s str> {
    let next = |(up, p): (usize, TsNode)| match (p.kind(), around.field(up)) {
        ("member_expression", Some("object")) => p.child_by_field_name("property").map(|name| text(name, src)),
        ("nested_type_identifier", Some("module")) => p.child_by_field_name("name").map(|name| text(name, src)),
        _ => None,
    };
    around.all().enumerate().map_while(next).collect()
}

/// The names `n` binds, each with where it is meant: a declaration in the block or the module it stands in, a `var` and a parameter in
/// the function, a loop's and a caught one in what they are of.
fn binds<'t>(n: TsNode<'t>, around: &Around<'_, 't>, _: &[u8]) -> Vec<(TsNode<'t>, Scope)> {
    let parent = around.up(0);
    let field = |f: &str| n.child_by_field_name(f);
    let over = |scope: Option<TsNode>| Scope::Within(scope.map_or((0, 0), range));
    // the block a declaration stands in, or the module
    let block = |out: usize| {
        let holds = around.all().skip(out).find(|p| !matches!(p.kind(), "export_statement" | "ambient_declaration"));
        holds.filter(|p| p.kind() != "program").map_or(Scope::Module, |p| Scope::Within(range(p)))
    };
    let (names, scope) = match n.kind() {
        // `const { load } = await import("./load")` names what another module writes
        "variable_declarator" if field("name").is_some_and(|p| p.kind() == "object_pattern") && imports(field("value")) => {
            (field("name"), Scope::Within((0, 0)))
        }
        "variable_declarator" if parent.is_some_and(|d| d.kind() == "variable_declaration") => {
            let function = around.all().find(|p| function_node(*p).is_some_and(|f| f.id() == p.id()));
            (field("name"), function.map_or(Scope::Module, |f| Scope::Within(range(f))))
        }
        "variable_declarator" => (field("name"), block(1)),
        "required_parameter" | "optional_parameter" => (field("pattern"), over(around.up(1))),
        "arrow_function" => (field("parameter"), over(Some(n))),
        "catch_clause" => (field("parameter"), over(Some(n))),
        "for_in_statement" if field("kind").is_some() => (field("left"), over(Some(n))),
        "type_parameter" => (field("name"), over(around.up(1))),
        "mapped_type_clause" => (field("name"), over(parent)),
        "function_expression" | "class" => (field("name"), over(Some(n))),
        k if DECLARES.contains(&k) => (field("name"), block(0)),
        _ => return vec![],
    };
    let mut found = vec![];
    if let Some(p) = names {
        match p.kind() {
            "type_identifier" => found.push(p),
            _ => pattern_names(p, &mut found),
        }
    }
    found.into_iter().map(|name| (name, scope)).collect()
}

/// Whether `value` takes a module as the program runs: `await import("./load")`.
fn imports(value: Option<TsNode>) -> bool {
    let calls = value.map(|v| walk(v, &["call_expression"])).unwrap_or_default();
    calls.iter().any(|c| c.child_by_field_name("function").is_some_and(|f| f.kind() == "import"))
}

/// The names of the module `m`, with the declarations of it that are nodes of the graph as pieces, by their ids: its functions and
/// types, their methods, and the unions it gives a name.
pub(super) fn names_of<'m>(m: &'m Module, store: &GraphBuilder) -> (Names<'m>, Vec<String>) {
    let (mut ids, mut pieces): (Vec<String>, HashMap<Range, usize>) = Default::default();
    let root = m.tree.root_node();
    let unions = named_children(root).into_iter().flat_map(|d| walk(d, &["type_alias_declaration"])).filter_map(|d| {
        let id = format!("{}.{}", m.id, text(d.child_by_field_name("name")?, &m.src));
        Some((range(d), id))
    });
    for (range, id) in unions.chain(m.defs.iter().cloned()).filter(|(_, id)| store.nodes.contains_key(id)) {
        pieces.insert(range, ids.len());
        ids.push(id);
    }
    (names(root, &m.src, &SYNTAX, &pieces), ids)
}
