//! How Python writes the names a module's code reads and the names it binds (`crate::names`), and which definitions of a module are
//! pieces of the graph.

use std::collections::HashMap;

use tree_sitter::Node as TsNode;

use super::module::{iter_defs, top_assignments, Module};
use crate::body::Range;
use crate::builder::GraphBuilder;
use crate::knowledge;
use crate::names::{names, Around, Names, Scope, Syntax};
use crate::tree::{field_children, named_children, parent, span, text, walk};

const SYNTAX: Syntax = Syntax {
    names: &["identifier"],
    skipped: &["import_statement", "import_from_statement", "future_import_statement"],
    // a decorator stands in the definition it is of (`decorated_definition`)
    before: &[],
    functions: &["function_definition", "lambda"],
    label: |n, around, _| {
        let first = |p: TsNode| p.named_child(0).is_some_and(|c| c.id() == n.id());
        around.up(0).is_some_and(|p| match p.kind() {
            "attribute" => around.field(0) == Some("attribute"),
            "keyword_argument" => around.field(0) == Some("name"),
            "keyword_pattern" => first(p),
            "dotted_name" => !first(p),
            "global_statement" | "nonlocal_statement" => true,
            _ => false,
        })
    },
    path,
    binds,
    written: annotated,
};

fn range(n: TsNode) -> Range {
    (n.start_byte(), n.end_byte())
}

/// The names after `n` in the path it starts: `b` and `c` of `a.b.c`, an expression as a pattern (`case Role.ADMIN`). What every module
/// has is no name one writes: `lines.__file__` names the module `lines`.
fn path<'s>(n: TsNode, around: &Around, src: &'s [u8]) -> Vec<&'s str> {
    if let Some(p) = around.up(0).filter(|p| p.kind() == "dotted_name") {
        return named_children(p).into_iter().filter(|c| c.id() != n.id()).map(|c| text(c, src)).collect();
    }
    let through = |(up, p): &(usize, TsNode)| p.kind() == "attribute" && around.field(*up) == Some("object");
    let names = around.all().enumerate().take_while(through).filter_map(|(_, p)| Some(text(p.child_by_field_name("attribute")?, src)));
    names.take_while(|name| !knowledge::PYTHON_MODULE_NAMES.contains(name)).collect()
}

/// The names the target `n` of a binding binds: `a` and `b` of `a, (*b, c.d, e[0])`, whose last two change a value they read.
fn targets<'t>(n: Option<TsNode<'t>>, out: &mut Vec<TsNode<'t>>) {
    let Some(n) = n else { return };
    match n.kind() {
        "identifier" => out.push(n),
        "attribute" | "subscript" | "call" => {}
        _ => named_children(n).into_iter().for_each(|c| targets(Some(c), out)),
    }
}

/// Where a name bound at the end of `n` is meant, which stands in the nodes `around` it, the innermost first: all over the function it
/// is bound in, wherever in it; the rest of the class; or the module.
fn scope<'t>(n: TsNode, mut around: impl Iterator<Item = TsNode<'t>>) -> Scope {
    let holds = around.find_map(|p| match p.kind() {
        "function_definition" => Some(Scope::Within(range(p.child_by_field_name("body")?))),
        "lambda" => Some(Scope::Within(range(p))),
        "class_definition" => Some(Scope::Class((n.end_byte(), p.end_byte()))),
        _ => None,
    });
    holds.unwrap_or(Scope::Module)
}

/// Where the import `st` gives the name `name`: where it stands, but for a name the function around it says is the module's (`global`).
pub(super) fn import_scope(st: TsNode, name: &str, src: &[u8]) -> Scope {
    let around = || std::iter::successors(parent(st), |p| parent(*p));
    let function = around().find(|p| matches!(p.kind(), "function_definition" | "class_definition"));
    let says = |s: TsNode| named_children(s).into_iter().any(|n| text(n, src) == name);
    match function.is_some_and(|f| walk(f, &["global_statement"]).into_iter().any(says)) {
        true => Scope::Module,
        false => scope(st, around()),
    }
}

/// The names `n` binds, each with where it is meant.
fn binds<'t>(n: TsNode<'t>, around: &Around<'_, 't>, _: &[u8]) -> Vec<(TsNode<'t>, Scope)> {
    let mut found = vec![];
    let here = || scope(n, around.all());
    let parent = around.up(0).map_or("", |p| p.kind());
    let over = match n.kind() {
        "assignment" | "augmented_assignment" | "for_statement" => {
            targets(n.child_by_field_name("left"), &mut found);
            here()
        }
        "named_expression" => {
            targets(n.child_by_field_name("name"), &mut found);
            here()
        }
        // `with open(p) as f`, `except Bad as why`, and in a pattern `case Shape() as s`
        "as_pattern" => {
            targets(n.child_by_field_name("alias").or_else(|| named_children(n).pop()), &mut found);
            here()
        }
        "for_in_clause" => {
            targets(n.child_by_field_name("left"), &mut found);
            Scope::Within(around.up(0).map_or((0, 0), range))
        }
        // a pattern of one name takes what it is held against (`case x`), but for the class of `case Shape(..)`
        "dotted_name" if n.named_child_count() == 1 && parent != "class_pattern" => {
            targets(Some(n), &mut found);
            here()
        }
        "splat_pattern" => {
            targets(Some(n), &mut found);
            here()
        }
        "global_statement" => {
            let body = around.all().find(|p| p.kind() == "function_definition").and_then(|f| f.child_by_field_name("body"));
            targets(Some(n), &mut found);
            Scope::Given(body.map_or((0, 0), range))
        }
        "lambda" => {
            targets(n.child_by_field_name("parameters"), &mut found);
            Scope::Within(range(n))
        }
        "function_definition" | "class_definition" => {
            let name = n.child_by_field_name("name").into_iter().map(|name| (name, here()));
            let mut out: Vec<_> = name.chain(parameters(n).into_iter().map(|p| (p, Scope::Within(range(n))))).collect();
            let body = Scope::Within(n.child_by_field_name("body").map_or((0, 0), range));
            for p in n.child_by_field_name("parameters").map(named_children).unwrap_or_default() {
                let name = p.child_by_field_name("name").or_else(|| (p.kind() == "identifier").then_some(p));
                // `x: int`, `*args`: the name is the first part
                targets(name.or_else(|| p.named_child(0)), &mut found);
            }
            out.extend(found.into_iter().map(|p| (p, body)));
            return out;
        }
        "type_alias_statement" => {
            let name = n.child_by_field_name("left").and_then(first_name).into_iter().map(|name| (name, here()));
            return name.chain(parameters(n).into_iter().map(|p| (p, Scope::Within(range(n))))).collect();
        }
        _ => return vec![],
    };
    found.into_iter().map(|name| (name, over)).collect()
}

/// The type parameters `n` declares: `T` of `def f[T: Shape](..)`, of `type Pair[T] = ..`.
fn parameters(n: TsNode) -> Vec<TsNode> {
    let left = n.child_by_field_name("left").map(named_children).unwrap_or_default().into_iter().flat_map(named_children);
    let written = field_children(n, "type_parameters").into_iter().chain(left.filter(|c| c.kind() == "type_parameter"));
    written.flat_map(named_children).filter_map(first_name).collect()
}

/// The first name written in `n`.
fn first_name(n: TsNode) -> Option<TsNode> {
    std::iter::successors(Some(n), |n| n.named_child(0)).find(|n| n.kind() == "identifier")
}

/// The paths a quoted annotation names (`"list[base.Money]"`): not the values a `Literal` lists or what `Annotated` says of a type,
/// nor words that are no expression (`Float[Tensor, "batch dim"]`).
fn annotated<'s>(n: TsNode, around: &Around, src: &'s [u8]) -> Vec<Vec<&'s str>> {
    if n.kind() != "string_content" {
        return vec![];
    }
    let mut within = around.all().take_while(|p| !matches!(p.kind(), "block" | "module")).collect::<Vec<_>>().into_iter().skip(1);
    let lists = |p: &TsNode| {
        let head = p.named_child(0).filter(|_| matches!(p.kind(), "generic_type" | "subscript")).map(|h| text(h, src));
        head.is_some_and(|h| matches!(h.rsplit('.').next(), Some("Literal" | "Annotated")))
    };
    let (written, in_name) = (text(n, src), |c: char| c.is_alphanumeric() || c == '_' || c == '.');
    let words = written.split_whitespace().collect::<Vec<_>>();
    let apart = words.windows(2).any(|w| w[0].ends_with(in_name) && w[1].starts_with(in_name));
    if apart || !within.clone().any(|p| p.kind() == "type") || within.any(|p| lists(&p)) {
        return vec![];
    }
    let paths = written.split(|c: char| !in_name(c)).map(|p| p.trim_matches('.'));
    paths.filter(|p| p.starts_with(|c: char| c.is_alphabetic() || c == '_')).map(|p| p.split('.').collect()).collect()
}

/// The names of the module `m`, with the definitions of it that are nodes of the graph as pieces, by their ids: its functions, its
/// classes and their methods, each with its decorators, and the unions it names (`Result = Fit | Failed`).
pub(super) fn names_of<'m>(m: &'m Module, store: &GraphBuilder) -> (Names<'m>, Vec<String>) {
    let (mut ids, mut pieces): (Vec<String>, HashMap<Range, usize>) = Default::default();
    let mut piece = |d: TsNode, id: String| {
        let whole = d.parent().filter(|p| p.kind() == "decorated_definition").unwrap_or(d);
        if store.nodes.contains_key(&id) {
            pieces.insert(range(whole), ids.len());
            ids.push(id);
        }
    };
    let name = |d: TsNode| d.child_by_field_name("name").map_or("", |n| text(n, &m.src));
    for (_, d) in iter_defs(m.tree.root_node(), &m.src) {
        let id = format!("{}.{}", m.id, name(d));
        piece(d, id.clone());
        let body = d.child_by_field_name("body").filter(|_| d.kind() == "class_definition");
        for (_, f) in body.map(|body| iter_defs(body, &m.src)).unwrap_or_default() {
            piece(f, format!("{id}.{}", name(f)));
        }
    }
    let aliases = named_children(m.tree.root_node()).into_iter().filter(|s| s.kind() == "type_alias_statement");
    for a in aliases.chain(top_assignments(m)) {
        let id = a.child_by_field_name("left").and_then(first_name).map(|name| format!("{}.{}", m.id, text(name, &m.src)));
        if let Some(id) = id.filter(|id| store.nodes.get(id).is_some_and(|n| n.span == span(a))) {
            piece(a, id);
        }
    }
    (names(m.tree.root_node(), &m.src, &SYNTAX, &pieces, &m.taken, &|_, _| None), ids)
}
