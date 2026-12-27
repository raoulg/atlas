//! How Rust writes the names a module's code reads and the names it binds (`crate::names`), and which items of a module are pieces of
//! the graph.

use std::collections::HashMap;

use indexmap::IndexMap;
use tree_sitter::Node as TsNode;

use super::body::{formats, inline_names};
use super::module::{from_file, items, path_parts, path_to_id, placed, resolve, Module};
use crate::body::Range;
use crate::builder::GraphBuilder;
use crate::knowledge;
use crate::model::{NodeKind, Resolved};
use crate::names::{at_the_top, names, Around, Names, Read, Scope, Syntax, Taken};
use crate::tree::{named_children, text};

const SYNTAX: Syntax = Syntax {
    names: &["identifier", "type_identifier", "crate", "super", "self"],
    skipped: &["use_declaration", "extern_crate_declaration", "visibility_modifier", "inner_attribute_item", "label", "lifetime"],
    before: &["attribute_item"],
    functions: &[],
    label,
    path,
    binds,
    written: |n, around, src| {
        let among_tokens = n.kind() == "string_literal" && around.up(0).is_some_and(|p| p.kind() == "token_tree");
        match among_tokens && formats(n, src) {
            true => inline_names(text(n, src)).into_iter().map(|(name, _)| vec![name]).collect(),
            false => vec![],
        }
    },
};

/// The paths of the grammar: `lines::LIMIT`, as a value and as a type.
const PATHS: &[&str] = &["scoped_identifier", "scoped_type_identifier"];

fn range(n: TsNode) -> Range {
    (n.start_byte(), n.end_byte())
}

/// Whether the name `n` names nothing of the module where it stands: a part of a path that starts elsewhere, an associated type or
/// function by the name its trait gives it, and among the tokens of a macro a field or the name of an item declared there. Of the tokens of an attribute only those of a
/// `derive` are names, and an attribute of the language's own is none.
fn label(n: TsNode, around: &Around, src: &[u8]) -> bool {
    let Some(p) = around.up(0) else { return false };
    let named = around.field(0) == Some("name");
    match p.kind() {
        k if PATHS.contains(&k) => named,
        "type_binding" | "associated_type" | "function_signature_item" | "enum_variant" | "function_item" | "type_item" | "const_item" => {
            named
        }
        "attribute" => knowledge::RUST_ATTRIBUTES.contains(&text(n, src)),
        "token_tree" => {
            let kind = |by| around.beside(0, by).map_or("", |s| s.kind());
            let field = matches!(kind(-1), "." | "::") || matches!(kind(1), ":" | "=");
            let declared = matches!(kind(-1), "mod" | "fn" | "struct" | "enum" | "trait" | "type");
            let mut out = around.all().skip_while(|p| p.kind() == "token_tree");
            let attribute = out.next().filter(|p| p.kind() == "attribute").and_then(|a| a.named_child(0));
            field || declared || attribute.is_some_and(|a| text(a, src) != "derive") || imported(around)
        }
        _ => false,
    }
}

/// Whether a name among the tokens of a macro stands in a `use` written there: in its braces, which follow `::` nowhere else, or in the
/// path right after the word.
fn imported(around: &Around) -> bool {
    let trees = around.all().take_while(|p| p.kind() == "token_tree").count();
    let braces = (1..trees).any(|up| around.beside(up, -1).is_some_and(|s| s.kind() == "::"));
    let mut before = (1..).map_while(|by| around.beside(0, -by)).map(|s| s.kind());
    braces || before.find(|k| !matches!(*k, "identifier" | "::" | "self" | "super" | "crate" | "as")) == Some("use")
}

/// The names after `n` in the path it starts: `LIMIT` of `lines::LIMIT`, `new` of `Vec::<Line>::new`, among a macro's tokens as well.
fn path<'s>(_: TsNode, around: &Around, src: &'s [u8]) -> Vec<&'s str> {
    let mut out = vec![];
    if around.up(0).is_some_and(|p| p.kind() == "token_tree") {
        let mut at = 1;
        while let (Some(_), Some(name)) =
            (around.beside(0, at).filter(|s| s.kind() == "::"), around.beside(0, at + 1).filter(|n| n.is_named()))
        {
            out.push(text(name, src));
            at += 2;
        }
        return out;
    }
    for (up, p) in around.all().enumerate() {
        match (p.kind(), around.field(up)) {
            (k, Some("path")) if PATHS.contains(&k) => out.extend(p.child_by_field_name("name").map(|name| text(name, src))),
            ("generic_type" | "generic_type_with_turbofish", Some("type")) | ("generic_function", Some("function")) => {}
            _ => break,
        }
    }
    out
}

/// The names the pattern `p` binds: `x` of `Some(x)`, `side` and `y` of `Shape { side, at: y }`. What it takes apart it reads, and in a
/// pattern that may not match (`tried`) the constant or the variant it is held against, which are written with a capital.
fn bound<'t>(p: TsNode<'t>, tried: bool, src: &[u8], out: &mut Vec<TsNode<'t>>) {
    match p.kind() {
        "identifier" if !(tried && text(p, src).starts_with(char::is_uppercase)) => out.push(p),
        "shorthand_field_identifier" => out.push(p),
        "identifier" | "scoped_identifier" | "range_pattern" | "macro_invocation" => {}
        _ => {
            let read = [p.child_by_field_name("type"), p.child_by_field_name("condition")];
            named_children(p).into_iter().filter(|c| !read.contains(&Some(*c))).for_each(|c| bound(c, tried, src, out));
        }
    }
}

/// The names `n` binds, each with where it is meant: an item in the block or the module it stands in, a `let` in the rest of its
/// block, a parameter in its function, the names of a pattern in what runs where it matches.
fn binds<'t>(n: TsNode<'t>, around: &Around<'_, 't>, src: &[u8]) -> Vec<(TsNode<'t>, Scope)> {
    let (parent, mut found) = (around.up(0), vec![]);
    let field = |f: &str| n.child_by_field_name(f);
    let mut pattern = |p: Option<TsNode<'t>>, tried: bool| p.into_iter().for_each(|p| bound(p, tried, src, &mut found));
    let end = |n: Option<TsNode>| n.map_or(0, |n| n.end_byte());
    let over = match n.kind() {
        "function_item"
        | "function_signature_item"
        | "struct_item"
        | "enum_item"
        | "union_item"
        | "trait_item"
        | "type_item"
        | "const_item"
        | "static_item"
        | "mod_item"
        | "macro_definition"
        | "impl_item" => {
            let own = parent.map_or("", |p| p.kind());
            // what an `impl` or a trait names is a name of its type
            let associated = own == "declaration_list" && around.up(1).is_some_and(|p| p.kind() != "mod_item");
            let here = if own == "block" { parent.map(range).map(Scope::Within) } else { Some(Scope::Module).filter(|_| !associated) };
            let name = field("name").zip(here);
            let declared = field("type_parameters")
                .map(named_children)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|t| t.child_by_field_name("name").or_else(|| (t.kind() == "type_identifier").then_some(t)));
            return name.into_iter().chain(declared.map(|t| (t, Scope::Within(range(n))))).collect();
        }
        "parameter" => {
            pattern(field("pattern"), false);
            (n.start_byte(), end(around.up(1)))
        }
        "closure_parameters" => {
            named_children(n).into_iter().filter(|p| p.kind() != "parameter").for_each(|p| pattern(Some(p), false));
            (n.start_byte(), end(parent))
        }
        "let_declaration" => {
            pattern(field("pattern"), field("alternative").is_some());
            (n.end_byte(), end(parent))
        }
        "for_expression" => {
            pattern(field("pattern"), false);
            field("body").map_or((0, 0), range)
        }
        "match_arm" => {
            pattern(field("pattern"), true);
            range(n)
        }
        // `if let Some(x) = y && x > 1 { .. }`: the rest of the condition and what runs where it holds
        "let_condition" => {
            pattern(field("pattern"), true);
            let holds = around.all().find_map(|p| match p.kind() {
                "if_expression" => Some(end(p.child_by_field_name("consequence"))),
                "while_expression" | "match_arm" => Some(p.end_byte()),
                _ => None,
            });
            (n.end_byte(), holds.unwrap_or(n.end_byte()))
        }
        _ => return vec![],
    };
    found.into_iter().map(|name| (name, Scope::Within(over))).collect()
}

/// The names of the module `m`, with the items of it that are nodes of the graph as pieces, by their ids: its functions and types,
/// their methods, and an `impl` as its type where the module writes that. A function written twice, for one feature and for all else,
/// is one node. Test code that is no piece reads nothing for the module around it (`tested`), and `super` in a module written in
/// place (`mod tests { .. }`) is the module around it, whose names it has. `globbed` is what a glob of its `use`s brings by a name.
pub(super) fn names_of<'m>(
    m: &'m Module,
    modules: &IndexMap<String, Module>,
    store: &GraphBuilder,
    crate_ids: &HashMap<String, String>,
    tested: &dyn Fn(usize) -> bool,
    globbed: &dyn Fn(&Taken, &str) -> Option<String>,
) -> (Names<'m>, Vec<String>) {
    let (mut ids, mut pieces): (Vec<String>, HashMap<Range, usize>) = Default::default();
    let mut piece = |d: TsNode, id: String| {
        if store.nodes.get(&id).is_some_and(|n| n.module == m.id && n.kind != NodeKind::Module) {
            pieces.insert(range(d), ids.len());
            ids.push(id);
        }
    };
    let root = m.tree.root_node();
    let named = |d: TsNode, of: &str| d.child_by_field_name("name").map(|name| format!("{of}.{}", text(name, &m.src)));
    for item in items(root) {
        let id = match item.kind() {
            "impl_item" => {
                let of = path_parts(item.child_by_field_name("type"), &m.src);
                resolve(m, &of, modules, &store.nodes, crate_ids).and_then(Resolved::code)
            }
            _ => named(item, &m.id),
        };
        let Some(id) = id else { continue };
        let methods = item.child_by_field_name("body").filter(|_| matches!(item.kind(), "impl_item" | "trait_item")).map(named_children);
        for f in methods.unwrap_or_default() {
            named(f, &id).into_iter().for_each(|id| piece(f, id));
        }
        piece(item, id);
    }
    // a name that a body or a module written in place takes from the module that is the file is one that module has
    let around = |name: &str, id: &str| id.strip_prefix(m.id.as_str()).and_then(|rest| rest.strip_prefix('.')) == Some(name);
    let mut taken = m.taken.clone();
    taken.iter_mut().for_each(|t| t.names.retain(|name, id| !around(name, id)));
    let globbed = |taken: &Taken, name: &str| globbed(taken, name).filter(|id| !around(name, id));
    let mut read = names(root, &m.src, &SYNTAX, &pieces, &taken, &globbed);
    read.reads.retain(|r| r.by.is_some() || !tested(r.at));
    let places = placed(root, &m.src);
    let placed: Vec<Range> = places.iter().map(|(_, body)| (body.start_byte(), body.end_byte())).collect();
    // in a module written in place a path starts at the modules in it before those around it, and with a crate only where the module
    // has none of that name
    let has = |name: &str| read.own.contains(name) || at_the_top(&m.taken, name).is_some();
    let first = |r: &Read| {
        let around = places.iter().zip(&placed).rev().filter(|(_, (from, to))| (*from..*to).contains(&r.at)).map(|((place, _), _)| place);
        let of = around.map(|place| format!("{place}.{}", r.path[0])).find(|of| places.iter().any(|(place, _)| place == of));
        let krate = crate_ids.get(r.path[0]).filter(|_| !has(r.path[0]));
        of.map(|of| format!("{}.{of}.*", m.id)).or_else(|| krate.map(|id| format!("{id}.*")))
    };
    let firsts: Vec<_> = read.reads.iter().map(|r| Some(r).filter(|r| r.taken.is_none() && r.path.len() > 1).and_then(first)).collect();
    for (r, first) in read.reads.iter_mut().zip(firsts).filter(|(_, first)| first.is_some()) {
        r.taken = first;
    }
    // the words a path starts with name a module: `super::super` of `super::super::LIMIT`
    let words = |r: &Read| r.path.iter().take_while(|p| matches!(**p, "crate" | "self" | "super")).count();
    read.reads.retain(|r| r.path.len() > words(r));
    for r in read.reads.iter_mut().filter(|r| words(r) > 0) {
        from_file(&mut r.path, r.at, &placed, "self");
        let named: Vec<String> = r.path[..words(r)].iter().map(|p| p.to_string()).collect();
        r.taken = Some(format!("{}.*", path_to_id(m, &named, crate_ids, &|_| false)));
        r.path.drain(..named.len() - 1);
    }
    (read, ids)
}
