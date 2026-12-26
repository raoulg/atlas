//! Where a file call's file is: its path evaluated from the code, through the definitions ty
//! finds, and through the values a function's parameters are handed by its callers. An entry's
//! parameters hold their declared defaults (`@click.option(.., default=..)`).

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;
use tree_sitter::Node as TsNode;

use super::module::{call_path, dotted, Module, WRAPPERS};
use crate::pytypes::{Facts, FileArg, Param, Target, Types};
use crate::tree::{beneath, named_children, path_str, text, unquote, walk};

use crate::knowledge::{self, PathAttribute, PathFn, PathMethod};
use crate::paths::{
    applied, bound as named_by, chosen, cross, each, environment_named, held_by, hole, lit, or_else, parent, render, union, Summaries, MAX,
};
pub(super) use crate::paths::{Built, Seg};

/// How deep one frame's own expression is followed: a function's, a parameter's default, the value
/// a function gives an attribute, a module's. What another frame gives is that frame's summary
/// (`Summaries`), followed from its own start, so a path built through helpers is followed as far as
/// the same path written in place.
const DEPTH: u32 = 40;

/// Evaluates paths in the modules of one project.
pub(super) struct Eval<'a> {
    by_file: Rc<HashMap<String, &'a Module>>,
    types: &'a Types,
    root: &'a Path,
    /// The run of the program the paths are read for, where they are read for one (`folders`).
    run: Option<Run<'a>>,
    /// The files whose types that run asks for and that are not there.
    missed: RefCell<BTreeSet<String>>,
    /// What each expression read in a frame of its own gives (a function's returns, a parameter's default, the value a
    /// function gives an attribute, a constant), a term of that frame's parameters, made once in that frame.
    summaries: Summaries,
    /// What a function sets an attribute of the object it runs on to, where that is no parameter of
    /// its own (`self.root = Path("shelves") / name`), by the function's id and the attribute's: a term
    /// of its parameters, which its callers complete (`Callers::holds`).
    fields: RefCell<HashMap<(String, String), Vec<Built>>>,
}

/// One run of a program: the project's root and the folder the program runs in, by their paths on disk. Every path is read whole
/// in it, so that the folder above one is that folder.
#[derive(Clone, Copy)]
struct Run<'a> {
    root: &'a Path,
    at: &'a Path,
}

/// Whether the code says the path `b` itself: nothing in it is an input or a value the code does not decide.
fn said(b: &Built) -> bool {
    b.iter().all(|s| matches!(s, Seg::Lit(_) | Seg::Package(_)))
}

/// Where an expression is evaluated: its module, and the function it is in with that function's
/// parameters.
#[derive(Clone, Copy)]
pub(super) struct At<'a, 't> {
    pub m: &'a Module,
    pub scope: Option<TsNode<'t>>,
    pub params: &'a [String],
}

impl<'a, 't> At<'a, 't> {
    /// Where a definition written at `offset` in `m` is evaluated: in this scope when it is written
    /// inside it, else at the top of `m`.
    fn of_definition(self, m: &'a Module, offset: usize) -> At<'a, 't> {
        let inside = std::ptr::eq(m, self.m) && self.scope.map_or(false, |s| s.start_byte() <= offset && offset < s.end_byte());
        if inside {
            At { m, ..self }
        } else {
            At { m, scope: None, params: &[] }
        }
    }
}

impl<'a> Eval<'a> {
    pub fn new(modules: &'a IndexMap<String, Module>, types: &'a Types, root: &'a Path) -> Self {
        Eval {
            by_file: Rc::new(modules.values().map(|m| (path_str(&m.path), m)).collect()),
            types,
            root,
            run: None,
            missed: RefCell::default(),
            summaries: Summaries::default(),
            fields: RefCell::default(),
        }
    }

    /// The folders the expression at `range` of `m` may be in a run of the program in the folder `at`, where `root` is the project's,
    /// both by their paths on disk, as far as the code says them; none where it may be more than a value keeps. With the files whose
    /// types were asked for and are not there.
    pub fn folders(&self, m: &Module, range: (usize, usize), root: &'a Path, at: &'a Path) -> (Vec<PathBuf>, BTreeSet<String>) {
        let Some(e) = m.tree.root_node().descendant_for_byte_range(range.0, range.1) else { return Default::default() };
        let read = Eval {
            by_file: self.by_file.clone(),
            run: Some(Run { root, at }),
            missed: RefCell::default(),
            summaries: Summaries::default(),
            fields: RefCell::default(),
            ..*self
        };
        let scope = enclosing_def(e);
        let params: Vec<String> =
            scope.map(|d| parameters(d, &m.src, in_class(d)).into_iter().map(|(n, _)| n).collect()).unwrap_or_default();
        let values: Vec<Built> = read.of(At { m, scope, params: &params }, e, 0).iter().flat_map(chosen).collect();
        let folders = values.iter().filter(|b| values.len() < MAX && said(b)).map(|b| PathBuf::from(render(&read.whole(b)))).collect();
        (folders, read.missed.into_inner())
    }

    /// The path `b` in the run it is read for, from the folder the program runs in where it is relative.
    fn absolute(&self, b: &Built) -> Built {
        self.run.filter(|_| said(b)).map_or_else(|| b.clone(), |run| lit(&path_str(&run.at.join(render(b)))))
    }

    /// The path `b` whole, in the run it is read for: absolute, and without its `.` and `..`.
    fn whole(&self, b: &Built) -> Built {
        self.run.filter(|_| said(b)).map_or_else(|| b.clone(), |_| lit(&path_str(&path_clean::clean(render(&self.absolute(b))))))
    }

    /// The folder the path `b` is in; in a run the one Python has, by how the path is written: of `.` and of `..` it is `.`, and of a
    /// path that is made whole (`whole`) the folder above.
    fn above(&self, b: &Built) -> Built {
        if self.run.is_none() || !said(b) {
            return parent(b);
        }
        let up = Path::new(&render(b)).parent().map_or("/".to_string(), path_str);
        lit(if up.is_empty() { "." } else { &up })
    }

    /// The module's file, by its path in the project, and in a run of the program by its path on disk.
    fn file(&self, m: &Module) -> String {
        let file = m.path.strip_prefix(self.root).unwrap_or(&m.path);
        self.run.map_or_else(|| path_str(file), |run| path_str(&run.root.join(file)))
    }

    /// What ty says of the module's file.
    fn facts(&self, m: &Module) -> Option<&'a Facts> {
        let file = path_str(&m.path);
        let facts = self.types.of(&file);
        if facts.is_none() && self.run.is_some() {
            self.missed.borrow_mut().insert(file);
        }
        facts
    }

    fn def(&self, m: &Module, e: TsNode) -> Option<Target> {
        self.facts(m)?.def((e.start_byte(), e.end_byte())).cloned()
    }

    fn signature<'s>(&'s self, m: &Module, f: TsNode) -> Option<&'s [Param]> {
        self.facts(m)?.signature((f.start_byte(), f.end_byte()))
    }

    /// Whether calling `f` reaches a method of `pathlib`.
    fn of_pathlib(&self, m: &Module, f: TsNode) -> bool {
        self.facts(m).map_or(false, |x| {
            x.callees((f.start_byte(), f.end_byte()))
                .iter()
                .any(|c| matches!(&c.target, Target::Lib(m) if knowledge::PATH_LIBRARIES.contains(&m.as_str())))
        })
    }

    /// Whether ty types the value `e` as the class `class` of the library `lib`.
    fn of_class(&self, m: &Module, e: TsNode, lib: &str, class: &str) -> bool {
        self.facts(m).and_then(|x| x.value((e.start_byte(), e.end_byte()))).map_or(false, |v| {
            v.names.iter().any(|n| n == class)
                && v.classes.iter().any(|c| matches!(c, Target::Lib(x) if x == lib || x.starts_with(&format!("{lib}."))))
        })
    }

    /// Whether calling `f` reaches a function of the library `lib`, in its module or below it.
    fn of_library(&self, m: &Module, f: TsNode, lib: &str) -> bool {
        self.facts(m).map_or(false, |x| {
            x.callees((f.start_byte(), f.end_byte()))
                .iter()
                .any(|c| matches!(&c.target, Target::Lib(m) if m == lib || m.starts_with(&format!("{lib}."))))
        })
    }

    /// What the library's path function `f`, named `name`, makes of what it is handed, where ty
    /// finds the call goes into that library (knowledge::PYTHON_PATH_FUNCTIONS).
    fn path_function(&self, m: &Module, f: TsNode, name: &str) -> Option<PathFn> {
        let class = knowledge::PYTHON_PATH_CLASSES.iter().any(|(lib, c)| *c == name && self.of_library(m, f, lib));
        let function = || knowledge::PYTHON_PATH_FUNCTIONS.iter().find(|(lib, n, _)| *n == name && self.of_library(m, f, lib));
        if class {
            return Some(PathFn::Join);
        }
        function().map(|(_, _, k)| *k)
    }

    /// What the library's path function or method `f`, named `name`, makes of a path in the run it is read for, where it is read
    /// for one and ty finds the call goes into that library (knowledge::PYTHON_RUN_PATHS).
    fn run_path(&self, m: &Module, f: TsNode, name: &str) -> Option<PathFn> {
        self.run?;
        knowledge::PYTHON_RUN_PATHS.iter().find(|(lib, n, _)| *n == name && self.of_library(m, f, lib)).map(|(_, _, k)| *k)
    }

    /// The path function calling `f` is, as the evaluator reads the call: where ty finds the call
    /// goes into the library of the path class or the path function `f` names
    /// (knowledge::PYTHON_PATH_CLASSES, knowledge::PYTHON_PATH_FUNCTIONS), as `Path("data")` and
    /// `os.path.join("data", name)` do. A class or a function of the project's own of the same
    /// name is the project's.
    pub fn path_function_of(&self, m: &Module, f: TsNode) -> Option<PathFn> {
        self.path_function(m, f, &called(f, &m.src))
    }

    /// What the method `f` of a library's path, named `name`, makes of the path it is called on,
    /// where ty finds the call goes into that library (knowledge::PYTHON_PATH_METHODS).
    fn path_method(&self, m: &Module, f: TsNode, name: &str) -> Option<PathMethod> {
        if f.kind() != "attribute" {
            return None;
        }
        knowledge::PYTHON_PATH_METHODS.iter().find(|(lib, n, _)| *n == name && self.of_library(m, f, lib)).map(|(_, _, k)| *k)
    }

    /// What the attribute `e`, named `name`, is of the path it is on, where ty finds the attribute is
    /// defined in the path's library (knowledge::PYTHON_PATH_ATTRIBUTES).
    fn path_attribute(&self, m: &Module, e: TsNode, name: &str) -> Option<PathAttribute> {
        let Some(Target::Lib(module)) = self.def(m, e) else { return None };
        knowledge::PYTHON_PATH_ATTRIBUTES
            .iter()
            .find(|(lib, n, _)| *n == name && (module == *lib || module.starts_with(&format!("{lib}."))))
            .map(|(_, _, k)| *k)
    }

    /// Whether calling `f`, named `name`, reaches a library's function that gives the directory a
    /// package ships its files in (knowledge::PACKAGE_FILES): in the library's module or below it.
    fn gives_package_files(&self, m: &Module, f: TsNode, name: &str) -> bool {
        self.facts(m).map_or(false, |x| {
            x.callees((f.start_byte(), f.end_byte())).iter().any(|c| match &c.target {
                Target::Lib(module) => knowledge::PACKAGE_FILES
                    .iter()
                    .any(|(lib, fun)| *fun == name && (module == lib || module.starts_with(&format!("{lib}.")))),
                Target::Here { .. } => false,
            })
        })
    }

    /// The directory the package named `name` lies in, by its path in the project: the package's
    /// own directory, or the one a single module is in.
    fn package_dir(&self, name: &str) -> Option<String> {
        let m = self.by_file.values().find(|m| m.id == name)?;
        let file = self.file(m);
        Some(file.rsplit_once('/').map_or(".".to_string(), |(dir, _)| dir.to_string()))
    }

    fn callee_def(&self, m: &Module, f: TsNode) -> Option<(String, usize)> {
        let facts = self.facts(m)?;
        facts.callees((f.start_byte(), f.end_byte())).iter().find_map(|c| match &c.target {
            Target::Here { file, at } => Some((file.clone(), *at)),
            Target::Lib(_) => None,
        })
    }

    /// What a function of the package defined at `offset` in `file` gives back at call `c`: each
    /// `return` evaluated with the function's parameters bound to what `c` hands them, by place
    /// or by keyword, and to their defaults where it hands nothing.
    fn given(&self, at: At, file: &str, offset: usize, c: TsNode, depth: u32) -> Option<Vec<Built>> {
        let m = *self.by_file.get(file)?;
        let def = m.tree.root_node().descendant_for_byte_range(offset, offset)?.parent().filter(|d| d.kind() == "function_definition")?;
        let declared = parameters(def, &m.src, in_class(def));
        let names: Vec<String> = declared.iter().map(|(n, _)| n.clone()).collect();
        let summary = self.summaries.of(def.id(), || {
            let inner = At { m, scope: Some(def), params: &names };
            let body = def.child_by_field_name("body");
            let returns = body
                .map(|b| walk(b, &["return_statement"]))
                .unwrap_or_default()
                .into_iter()
                .filter(|r| enclosing_def(*r).map(|d| d.id()) == Some(def.id()));
            returns.filter_map(|r| named_children(r).into_iter().next()).fold(vec![], |acc, x| union(acc, self.of(inner, x, 0)))
        });
        if summary.is_empty() {
            return None;
        }
        let mut handed: HashMap<String, Vec<Built>> = HashMap::new();
        let mut i = 0;
        for a in c.child_by_field_name("arguments").map(named_children).unwrap_or_default().into_iter().filter(|a| a.kind() != "comment") {
            match a.kind() {
                "keyword_argument" => {
                    if let (Some(k), Some(v)) = (a.child_by_field_name("name"), a.child_by_field_name("value")) {
                        handed.insert(text(k, &at.m.src).to_string(), self.of(at, v, depth + 1));
                    }
                }
                "list_splat" | "dictionary_splat" => break,
                _ => {
                    if let Some(p) = names.get(i) {
                        handed.insert(p.clone(), self.of(at, a, depth + 1));
                    }
                    i += 1;
                }
            }
        }
        let value = |p: &str| match handed.get(p) {
            Some(v) => v.clone(),
            None => declared
                .iter()
                .find(|(n, _)| n == p)
                .and_then(|(_, d)| *d)
                .map(|d| self.summaries.of(d.id(), || self.of(At { m, scope: None, params: &[] }, d, 0)))
                .unwrap_or_else(|| vec![hole(p)]),
        };
        let given = applied(&summary, value);
        // what a method reads of the object it runs on, of the one the code says built it
        match c.child_by_field_name("function").filter(|f| f.kind() == "attribute").and_then(|f| f.child_by_field_name("object")) {
            Some(on) => Some(self.built_on(at, on, given, depth + 1)),
            None => Some(given),
        }
    }

    /// The field a class pattern takes out by the name `n` (`case Tree(d)`, `case Tree(dir=d)`), as what the constructor
    /// of the class holds by it: a class built from its fields (a dataclass) takes them out by place in the order it
    /// declares them, any class by keyword.
    fn taken_out(&self, m: &Module, n: TsNode) -> Option<Vec<Built>> {
        let mut x = n.parent()?;
        while matches!(x.kind(), "dotted_name" | "case_pattern") {
            x = x.parent()?;
        }
        let (class, field) = match x.kind() {
            "keyword_pattern" => {
                let pattern = std::iter::successors(x.parent(), |c| c.parent())
                    .find(|c| c.kind() != "case_pattern")
                    .filter(|c| c.kind() == "class_pattern")?;
                (pattern, text(named_children(x).into_iter().next()?, &m.src).to_string())
            }
            "class_pattern" => {
                let at = named_children(x)
                    .into_iter()
                    .filter(|c| c.kind() == "case_pattern")
                    .position(|c| c.start_byte() <= n.start_byte() && n.end_byte() <= c.end_byte())?;
                (x, at.to_string())
            }
            _ => return None,
        };
        let name = named_children(class).into_iter().find(|c| c.kind() == "dotted_name")?;
        let last = named_children(name).into_iter().last()?;
        let Target::Here { file, at } = self.def(m, last)? else { return None };
        let home = *self.by_file.get(&file)?;
        let def = home.tree.root_node().descendant_for_byte_range(at, at)?.parent().filter(|d| d.kind() == "class_definition")?;
        let id = function_id(home, def)?;
        let field = match field.parse::<usize>() {
            Ok(i) => {
                let body = def.child_by_field_name("body")?;
                let fields: Vec<String> = walk(body, &["assignment"])
                    .into_iter()
                    .filter(|a| a.child_by_field_name("type").is_some() && field_of(*a, &home.src).is_some_and(|c| c.id() == def.id()))
                    .filter_map(|a| a.child_by_field_name("left").map(|l| text(l, &home.src).to_string()))
                    .collect();
                fields.get(i)?.clone()
            }
            Err(_) => field,
        };
        Some(vec![vec![Seg::Held(format!("{id}.__init__"), field, vec![])]])
    }

    /// What the object a function sets up holds by `x`, where it is no parameter of that function (`fields`).
    pub fn field(&self, g: &str, x: &str) -> Option<Vec<Built>> {
        self.fields.borrow().get(&(g.to_string(), x.to_string())).cloned()
    }

    /// The class of the value `e` is and the calls that built it, where the code says which: a call of the
    /// class in the function `e` is in, a name the function binds once to one, or a call of one of the
    /// package's functions whose every return builds a value of one class (`open_archive()`), outward from the
    /// function the class is called in.
    fn built(&self, at: At, e: TsNode, depth: u32) -> Option<(String, Vec<String>)> {
        if depth > DEPTH {
            return None;
        }
        let e = beneath(e, WRAPPERS);
        let src = &at.m.src;
        let here = || function_id(at.m, at.scope?);
        match e.kind() {
            "call" => {
                let (file, offset) = self.callee_def(at.m, e.child_by_field_name("function")?)?;
                let m = *self.by_file.get(&file)?;
                let d = m.tree.root_node().descendant_for_byte_range(offset, offset)?.parent()?;
                let init =
                    d.kind() == "function_definition" && d.child_by_field_name("name").is_some_and(|n| text(n, &m.src) == "__init__");
                let class = match d.kind() {
                    "class_definition" => Some(d),
                    _ if init => d.parent().and_then(|b| b.parent()).filter(|c| c.kind() == "class_definition"),
                    _ => None,
                };
                if let Some(class) = class {
                    return Some((function_id(m, class)?, vec![here()?]));
                }
                if d.kind() != "function_definition" {
                    return None;
                }
                let names: Vec<String> = parameters(d, &m.src, in_class(d)).into_iter().map(|(n, _)| n).collect();
                let inner = At { m, scope: Some(d), params: &names };
                let returns = d
                    .child_by_field_name("body")
                    .map(|b| walk(b, &["return_statement"]))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|r| enclosing_def(*r).map(|x| x.id()) == Some(d.id()))
                    .filter_map(|r| named_children(r).into_iter().next());
                let mut each = returns.map(|r| self.built(inner, r, depth + 1));
                let first = each.next()??;
                each.all(|x| x.as_ref() == Some(&first)).then_some(())?;
                let (class, mut along) = first;
                along.push(here()?);
                Some((class, along))
            }
            "identifier" => {
                let scope = at.scope?;
                let name = text(e, src);
                if at.params.iter().any(|p| p == name) {
                    return None;
                }
                let binds: Vec<TsNode> = walk(scope, &["assignment", "augmented_assignment"])
                    .into_iter()
                    .filter(|a| a.child_by_field_name("left").is_some_and(|l| l.kind() == "identifier" && text(l, src) == name))
                    .collect();
                match binds.as_slice() {
                    [a] if a.kind() == "assignment" && a.end_byte() <= e.start_byte() => {
                        self.built(at, a.child_by_field_name("right")?, depth + 1)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// What `values` hold of the value `on` is, where the code says which calls built it (`built`).
    fn built_on(&self, at: At, on: TsNode, values: Vec<Built>, depth: u32) -> Vec<Built> {
        match self.built(at, on, depth) {
            Some((class, along)) => crate::paths::built_along(values, &class, &along),
            None => values,
        }
    }

    /// The values `e` can have.
    pub fn of(&self, at: At, e: TsNode, depth: u32) -> Vec<Built> {
        if depth > DEPTH {
            return vec![hole("…")];
        }
        let e = beneath(e, WRAPPERS);
        let src = &at.m.src;
        let named = || hole(dotted(Some(e), src).last().map(String::as_str).unwrap_or("value"));
        match e.kind() {
            "string" => self.string(at, e, depth),
            "concatenated_string" => named_children(e).into_iter().fold(vec![vec![]], |acc, s| cross(&acc, &self.string(at, s, depth), "")),
            "conditional_expression" => {
                let k = named_children(e);
                union(
                    k.first().map(|x| self.of(at, *x, depth + 1)).unwrap_or_default(),
                    k.get(2).map(|x| self.of(at, *x, depth + 1)).unwrap_or_default(),
                )
            }
            // `x or d`: `x`, or `d` where `x` says nothing
            "boolean_operator" if e.child_by_field_name("operator").map(|o| text(o, src)) == Some("or") => {
                let side = |f: &str| e.child_by_field_name(f).map(|x| self.of(at, x, depth + 1)).unwrap_or_default();
                or_else(side("left"), side("right"))
            }
            "boolean_operator" => named_children(e).into_iter().fold(vec![], |acc, x| union(acc, self.of(at, x, depth + 1))),
            "binary_operator" => {
                let (Some(l), Some(r)) = (e.child_by_field_name("left"), e.child_by_field_name("right")) else { return vec![named()] };
                let sep = match e.child_by_field_name("operator").map(|o| text(o, src)) {
                    Some("/") => "/",
                    Some("+") => "",
                    _ => return vec![named()],
                };
                cross(&self.of(at, l, depth + 1), &self.of(at, r, depth + 1), sep)
            }
            "identifier" => self.name(at, e, depth),
            "attribute" => {
                let (Some(obj), Some(attr)) = (e.child_by_field_name("object"), e.child_by_field_name("attribute")) else {
                    return vec![named()];
                };
                let name = text(attr, src);
                if self.path_attribute(at.m, e, name) == Some(PathAttribute::Parent) {
                    return self.of(at, obj, depth + 1).iter().map(|b| self.above(b)).collect();
                }
                match name {
                    // the path a listing's element is at: `entry.path` of `os.scandir(d)`'s `entry`
                    a if knowledge::ELEMENT_PATHS.iter().any(|(lib, class, name)| *name == a && self.of_class(at.m, obj, lib, class)) => {
                        self.of(at, obj, depth + 1)
                    }
                    // its name alone, below the directory listed: `entry.name`, `*`, as each name
                    // `os.listdir(d)` gives is
                    a if knowledge::ELEMENT_NAMES.iter().any(|(lib, class, name)| *name == a && self.of_class(at.m, obj, lib, class)) => {
                        vec![lit("*")]
                    }
                    a => self
                        .parsed(at, obj, a, depth)
                        .or_else(|| self.defined(at, e, depth).map(|values| self.built_on(at, obj, values, depth + 1)))
                        .unwrap_or_else(|| vec![named()]),
                }
            }
            "subscript" => {
                // `os.environ["DATA_DIR"]`: what the environment holds for the variable, where ty types
                // the mapping as the environment's and the code decides the variable's name; one no
                // code decides is a value the code gives no name
                let environ = e
                    .child_by_field_name("value")
                    .map_or(false, |v| knowledge::PYTHON_ENVIRONMENT.iter().any(|(lib, class, _)| self.of_class(at.m, v, lib, class)));
                if let Some(var) = e.child_by_field_name("subscript").filter(|_| environ) {
                    return vec![environment_named(&self.of(at, var, depth + 1)).unwrap_or_else(|| hole("value"))];
                }
                // `x.parents[n]`: the directory n + 1 levels up, where the attribute is the path's
                let v = e.child_by_field_name("value").filter(|v| v.kind() == "attribute");
                let parents = v.filter(|v| {
                    v.child_by_field_name("attribute").and_then(|a| self.path_attribute(at.m, *v, text(a, src)))
                        == Some(PathAttribute::Ancestors)
                });
                let n = e.child_by_field_name("subscript").and_then(|s| text(s, src).parse::<usize>().ok());
                match (parents.and_then(|v| v.child_by_field_name("object")), n) {
                    (Some(obj), Some(n)) => {
                        self.of(at, obj, depth + 1).iter().map(|b| (0..=n).fold(b.clone(), |b, _| self.above(&b))).collect()
                    }
                    // `d[k]` for each `k` of `d` is one of the values `d` holds; a key looked up at
                    // run time is not decided by the code
                    _ => match e.child_by_field_name("value").filter(|v| self.ranges_over(e, *v, src)) {
                        Some(v) => {
                            let held = self.of(at, v, depth + 1);
                            if held.iter().all(|b| matches!(b.as_slice(), [Seg::Hole(_)])) {
                                vec![hole(dotted(Some(v), src).last().map(String::as_str).unwrap_or("value"))]
                            } else {
                                held
                            }
                        }
                        None => self.looked_up(at, e, depth).unwrap_or_else(|| vec![named()]),
                    },
                }
            }
            "call" => self.call(at, e, depth),
            // a socket's address, a host and a port: `("127.0.0.1", 7878)` is `127.0.0.1:7878`
            "tuple" if self.port(at, e).is_some() => {
                let host = named_children(e).into_iter().next().map(|h| self.of(at, h, depth + 1)).unwrap_or_default();
                cross(&host, &[lit(&self.port(at, e).unwrap_or_default())], ":")
            }
            // a collection of paths is the paths it can hold; iterating it yields one of them
            "list" | "tuple" | "set" => named_children(e).into_iter().fold(vec![], |acc, x| union(acc, self.of(at, x, depth + 1))),
            // a mapping holds its values: `{p.name: p for p in dirs}` holds `dirs`
            "dictionary" => named_children(e).into_iter().fold(vec![], |acc, x| union(acc, self.of(at, x, depth + 1))),
            "dictionary_comprehension" => e.child_by_field_name("body").map(|b| self.of(at, b, depth + 1)).unwrap_or_default(),
            "pair" => e.child_by_field_name("value").map(|v| self.of(at, v, depth + 1)).unwrap_or_default(),
            "list_splat" => named_children(e).first().map(|x| self.of(at, *x, depth + 1)).unwrap_or_default(),
            "list_comprehension" | "set_comprehension" | "generator_expression" => {
                e.child_by_field_name("body").map(|b| self.of(at, b, depth + 1)).unwrap_or_default()
            }
            "none" => vec![],
            _ => vec![hole("value")],
        }
    }

    /// `d[k]`, `d` a collection the code writes out where it stands or where `d` is defined (a
    /// mapping, a list, a tuple) or one that holds another's elements (`sorted(ps)`): the value `k`
    /// picks where the code decides `k` and `d` is written out, else one of the values `d` holds, as
    /// `for k in d: d[k]` is.
    fn looked_up(&self, at: At, e: TsNode, depth: u32) -> Option<Vec<Built>> {
        let (v, k) = (e.child_by_field_name("value")?, e.child_by_field_name("subscript")?);
        let key = match self.of(at, k, depth + 1).as_slice() {
            [b] if crate::paths::known(b) => Some(crate::paths::render(b)),
            _ => None,
        };
        let index = text(k, &at.m.src).parse::<i64>().ok();
        let values = self.collection(at, v, key.as_deref(), index, depth)?;
        (!values.iter().all(|b| matches!(b.as_slice(), [Seg::Hole(_)]))).then_some(values)
    }

    /// The values of the collection `v` that the key or index picks, where the code writes `v` out
    /// or makes it of another's elements, here or in the assignment that defines `v`; all of them
    /// where neither picks one.
    fn collection(&self, at: At, v: TsNode, key: Option<&str>, index: Option<i64>, depth: u32) -> Option<Vec<Built>> {
        let held = |x: TsNode, src: &[u8]| match x.kind() {
            "dictionary" | "list" | "tuple" | "list_comprehension" | "dictionary_comprehension" => true,
            "call" => x
                .child_by_field_name("function")
                .map_or(false, |f| call_path(f, src).last().is_some_and(|l| knowledge::SAME_ELEMENTS.contains(&l.as_str()))),
            _ => false,
        };
        if held(v, &at.m.src) {
            return Some(self.picked(at, v, key, index, depth));
        }
        let (at, right) = self.assigned(at, v)?;
        held(right, &at.m.src).then(|| self.picked(at, right, key, index, depth))
    }

    /// What the assignment that defines the name `v` gives it, with where that is evaluated: the
    /// `{..}` of `KINDS = {..}` for `KINDS`, in this module or the one it is imported from; none
    /// where `v` is no name an assignment defines.
    fn assigned<'s, 't>(&'s self, at: At<'s, 't>, v: TsNode) -> Option<(At<'s, 't>, TsNode<'s>)> {
        if !matches!(v.kind(), "identifier" | "attribute") {
            return None;
        }
        let Target::Here { file, at: offset } = self.def(at.m, v)? else { return None };
        let m = *self.by_file.get(&file)?;
        let mut n = m.tree.root_node().descendant_for_byte_range(offset, offset)?;
        if n.kind() != "identifier" {
            n = n.parent().filter(|p| p.kind() == "identifier").unwrap_or(n);
        }
        let a = n.parent().filter(|a| a.kind() == "assignment" && a.child_by_field_name("left").map(|l| l.id()) == Some(n.id()))?;
        Some((at.of_definition(m, offset), a.child_by_field_name("right")?))
    }

    /// The keys of the mapping `v` is, as a loop goes over them (`for k in d`, `for k in d.keys()`,
    /// `for k in sorted(d)`): each key as built, where the code writes the mapping out here or in the
    /// assignment that defines `v`; none where `v` is no mapping the code writes out whole.
    fn keys(&self, at: At, v: TsNode, depth: u32) -> Option<Vec<Built>> {
        if depth > DEPTH {
            return None;
        }
        let src = &at.m.src;
        match v.kind() {
            "dictionary" => {
                let entries: Vec<TsNode> = named_children(v).into_iter().filter(|x| x.kind() != "comment").collect();
                // a mapping unpacked into it (`**base`) has keys of its own
                if entries.iter().any(|x| x.kind() != "pair") {
                    return None;
                }
                let keys = entries.iter().filter_map(|p| p.child_by_field_name("key"));
                Some(keys.fold(vec![], |acc, k| union(acc, self.of(at, k, depth + 1))))
            }
            "call" => {
                let f = v.child_by_field_name("function")?;
                let args = positional(v.child_by_field_name("arguments")?);
                if f.kind() == "attribute" && f.child_by_field_name("attribute").is_some_and(|a| text(a, src) == "keys") && args.is_empty()
                {
                    return self.keys(at, f.child_by_field_name("object")?, depth + 1);
                }
                // the elements of what it is handed: `sorted(d)`
                let same = call_path(f, src).last().is_some_and(|l| knowledge::SAME_ELEMENTS.contains(&l.as_str()));
                match args.as_slice() {
                    [d] if same => self.keys(at, *d, depth + 1),
                    _ => None,
                }
            }
            // a name: the keys of what the assignment that defines it gives it
            _ => {
                let (at, right) = self.assigned(at, v)?;
                self.keys(at, right, depth + 1)
            }
        }
    }

    /// What a key or an index picks of a collection the code writes out (a mapping by a key its
    /// pairs write, a list or a tuple by its place), else every value it holds.
    fn picked(&self, at: At, held: TsNode, key: Option<&str>, index: Option<i64>, depth: u32) -> Vec<Built> {
        let picked = match held.kind() {
            "dictionary" => key.and_then(|key| {
                named_children(held).into_iter().filter(|p| p.kind() == "pair").find(|p| {
                    p.child_by_field_name("key").map_or(false, |x| match self.of(at, x, depth + 1).as_slice() {
                        [b] => crate::paths::known(b) && crate::paths::render(b) == key,
                        _ => false,
                    })
                })
            }),
            "list" | "tuple" => index.and_then(|i| {
                let items: Vec<TsNode> = named_children(held).into_iter().filter(|x| x.kind() != "comment").collect();
                let i = if i < 0 { items.len() as i64 + i } else { i };
                usize::try_from(i).ok().and_then(|i| items.get(i).copied())
            }),
            _ => None,
        };
        self.of(at, picked.unwrap_or(held), depth + 1)
    }

    /// The elements a call of the language's own runs the function `f` it is handed on, where its
    /// parameter `slot` is the one an element fills (knowledge::PYTHON_EACH): what the call goes over
    /// holds.
    fn on_each(&self, at: At, f: TsNode, slot: usize, depth: u32) -> Option<Vec<Built>> {
        let src = &at.m.src;
        // where the call is handed `f`: by a keyword, or by its place
        let (args, keyword, place) = match f.parent()? {
            k if k.kind() == "keyword_argument" => (k.parent()?, k.child_by_field_name("name").map(|n| text(n, src)), None),
            a if a.kind() == "argument_list" => (a, None, positional(a).iter().position(|x| x.id() == f.id())),
            _ => return None,
        };
        let call = args.parent().filter(|c| c.kind() == "call")?;
        let callee = call.child_by_field_name("function")?;
        let name =
            call_path(callee, src).last().cloned().or_else(|| callee.child_by_field_name("attribute").map(|a| text(a, src).to_string()))?;
        let each = knowledge::PYTHON_EACH.iter().find(|e| {
            e.name == name
                && e.element as usize == slot
                && match e.function {
                    knowledge::Handed::Key(w) => keyword == Some(w),
                    knowledge::Handed::At(i) => place == Some(i),
                }
        })?;
        let over = match each.over {
            Some(i) => *positional(args).get(i)?,
            None => callee.child_by_field_name("object")?,
        };
        Some(self.of(at, over, depth + 1))
    }

    /// What the parameter `param`, at `slot`, of a function defined in a body is handed where the
    /// body calls it by the name `kept` it keeps the function by: a function written as a value
    /// (`read = lambda name: open(root / name)`) or defined in the body (`def read(name: str)`),
    /// called with `read("pyproject.toml")`. Each call's argument, as a function's parameter is what
    /// its callers hand it; a call is the name's where ty finds the name defined at `kept`.
    fn called_with(&self, at: At, kept: TsNode, slot: usize, param: &str, depth: u32) -> Option<Vec<Built>> {
        let src = &at.m.src;
        // the body the function is defined in: around the definition `kept` names, or the assignment
        let owner = kept.parent().filter(|d| d.kind() == "function_definition").unwrap_or(kept);
        let scope = enclosing_def(owner).unwrap_or_else(|| at.m.tree.root_node());
        let file = path_str(&at.m.path);
        let mut out: Vec<Built> = vec![];
        for call in walk(scope, &["call"]) {
            let Some(callee) = call.child_by_field_name("function").filter(|c| c.kind() == "identifier") else { continue };
            if !matches!(self.def(at.m, callee), Some(Target::Here { file: ref d, at }) if *d == file && at == kept.start_byte()) {
                continue;
            }
            let Some(args) = call.child_by_field_name("arguments") else { continue };
            let handed = positional(args).get(slot).copied().or_else(|| keyword(args, src, param));
            if let Some(a) = handed {
                out = union(out, self.of(at, a, depth + 1));
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// Whether the key of the subscript `e` of `value` is bound by a loop over `value`'s keys:
    /// `for k in d`, `for k in sorted(d)`, `for k in d.keys()`.
    fn ranges_over(&self, e: TsNode, value: TsNode, src: &[u8]) -> bool {
        let Some(key) = e.child_by_field_name("subscript").filter(|k| k.kind() == "identifier").map(|k| text(k, src)) else {
            return false;
        };
        let mut over = |mut it: TsNode| loop {
            match it.kind() {
                "call" => {
                    let f = it.child_by_field_name("function");
                    let named = f.map(|f| text(f, src).rsplit('.').next().unwrap_or("").to_string()).unwrap_or_default();
                    let inner = if f.map_or(false, |f| f.kind() == "attribute") && named == "keys" {
                        f.and_then(|f| f.child_by_field_name("object"))
                    } else if knowledge::SAME_ELEMENTS.contains(&named.as_str()) {
                        it.child_by_field_name("arguments").and_then(|a| named_children(a).first().copied())
                    } else {
                        None
                    };
                    match inner {
                        Some(i) => it = i,
                        None => return text(it, src) == text(value, src),
                    }
                }
                _ => return text(it, src) == text(value, src),
            }
        };
        let mut n = e.parent();
        while let Some(a) = n {
            if matches!(a.kind(), "for_in_clause" | "for_statement")
                && a.child_by_field_name("left").map_or(false, |l| text(l, src) == key)
                && a.child_by_field_name("right").map_or(false, &mut over)
            {
                return true;
            }
            if matches!(a.kind(), "list_comprehension" | "set_comprehension" | "dictionary_comprehension" | "generator_expression") {
                if named_children(a).into_iter().any(|c| {
                    c.kind() == "for_in_clause"
                        && c.child_by_field_name("left").map_or(false, |l| text(l, src) == key)
                        && c.child_by_field_name("right").map_or(false, &mut over)
                }) {
                    return true;
                }
            }
            n = a.parent();
        }
        false
    }

    /// A string literal, an f-string's holes evaluated: one value for each the holes can hold.
    fn string(&self, at: At, s: TsNode, depth: u32) -> Vec<Built> {
        let parts: Vec<TsNode> = named_children(s);
        if !parts.iter().any(|p| p.kind() == "interpolation") {
            return vec![lit(&unquote(text(s, &at.m.src)))];
        }
        let mut out: Vec<Built> = vec![vec![]];
        for p in parts {
            let piece = match p.kind() {
                "string_content" | "escape_sequence" => vec![lit(text(p, &at.m.src))],
                "interpolation" => named_children(p).first().map(|x| self.of(at, *x, depth + 1)).unwrap_or_else(|| vec![hole("value")]),
                _ => continue,
            };
            out = cross(&out, &piece, "");
        }
        out
    }

    fn name(&self, at: At, e: TsNode, depth: u32) -> Vec<Built> {
        let name = text(e, &at.m.src);
        if name == "__file__" {
            return vec![vec![Seg::Package(self.file(at.m))]];
        }
        let named = self.local(at.m, e).unwrap_or_else(|| name.to_string());
        // a name the pattern of the case it is read in takes out of the value matched: that case's, whichever case
        // binds the name first
        if let Some(v) = captured(e, name, &at.m.src).and_then(|c| self.taken_out(at.m, c)) {
            return named_by(&named, v);
        }
        self.defined(at, e, depth).map(|v| named_by(&named, v)).unwrap_or_else(|| vec![hole(name)])
    }

    /// The name a value bound in a function goes by beyond it: the binding's with the function's
    /// (`main.folder`, `Store.open.root`), as a parameter's is (`analyze.dir`), so that two functions'
    /// `file`s are two values. None for a module's name.
    fn local(&self, m: &Module, e: TsNode) -> Option<String> {
        let Target::Here { file, at: offset } = self.def(m, e)? else { return None };
        let home = *self.by_file.get(&file)?;
        let n = home.tree.root_node().descendant_for_byte_range(offset, offset)?;
        let f = enclosing_def(n)?;
        let src = &home.src;
        let mut owner = text(f.child_by_field_name("name")?, src).to_string();
        let mut p = f.parent();
        while let Some(x) = p.filter(|x| x.kind() != "class_definition" && x.kind() != "function_definition") {
            p = x.parent();
        }
        if let Some(class) = p.filter(|x| x.kind() == "class_definition").and_then(|c| c.child_by_field_name("name")) {
            owner = format!("{}.{owner}", text(class, src));
        }
        Some(format!("{owner}.{}", text(n, src)))
    }

    /// An attribute of the object a command-line parser gives (`args.out`): the option, holding the
    /// default of the argument that declares it, what the program runs with when its command line
    /// leaves it out. The attribute is named by the argument's `dest`, else its longest
    /// `--option` (`-` as `_`), else its positional name.
    fn parsed(&self, at: At, obj: TsNode, name: &str, depth: u32) -> Option<Vec<Built>> {
        let Target::Here { file, at: offset } = self.def(at.m, obj)? else { return None };
        let m = *self.by_file.get(&file)?;
        let facts = self.facts(m)?;
        let assigned = m.tree.root_node().descendant_for_byte_range(offset, offset)?.parent().filter(|p| p.kind() == "assignment")?;
        let right = assigned.child_by_field_name("right")?;
        let value = facts.value((right.start_byte(), right.end_byte()))?;
        let of_lib = |t: &Target, lib: &str| matches!(t, Target::Lib(l) if l == lib || l.starts_with(&format!("{lib}.")));
        let parser = knowledge::ARG_PARSERS
            .iter()
            .find(|p| value.names.iter().any(|n| n == p.namespace) && value.classes.iter().any(|c| of_lib(c, p.package)))?;
        for call in walk(m.tree.root_node(), &["call"]) {
            let Some(f) = call.child_by_field_name("function").filter(|f| f.kind() == "attribute") else { continue };
            if f.child_by_field_name("attribute").map(|a| text(a, &m.src)) != Some(parser.declares)
                || !facts.callees((f.start_byte(), f.end_byte())).iter().any(|c| of_lib(&c.target, parser.package))
            {
                continue;
            }
            let (mut flags, mut dest, mut default) = (vec![], None, None);
            for a in call.child_by_field_name("arguments").map(named_children).unwrap_or_default() {
                match a.kind() {
                    "string" => flags.push(unquote(text(a, &m.src))),
                    "keyword_argument" => match a.child_by_field_name("name").map(|k| text(k, &m.src)) {
                        Some(k) if k == parser.dest => dest = a.child_by_field_name("value").map(|v| unquote(text(v, &m.src))),
                        Some(k) if k == parser.default => default = a.child_by_field_name("value"),
                        _ => {}
                    },
                    _ => {}
                }
            }
            let option = |f: &String| f.trim_start_matches('-').replace('-', "_");
            let declared = dest
                .or_else(|| flags.iter().filter(|f| f.starts_with("--")).max_by_key(|f| f.len()).map(option))
                .or_else(|| flags.iter().find(|f| !f.starts_with('-')).cloned())
                .or_else(|| flags.first().map(option));
            if declared.as_deref() == Some(name) {
                return default
                    .map(|d| crate::paths::option(name, self.of(At { m, scope: enclosing_def(call), params: &[] }, d, depth + 1)));
            }
        }
        None
    }

    /// The values of what a name or attribute is defined as. In a run of the program a name that the branches of an `if` bind, or a
    /// `try` and what it does with a failure, has the value of each, and one that is bound again is not said: which of its values it
    /// has there hangs on what runs before.
    fn defined(&self, at: At, e: TsNode, depth: u32) -> Option<Vec<Built>> {
        let Target::Here { file, at: offset } = self.def(at.m, e)? else { return None };
        let bound = if self.run.is_some() { bindings(self.by_file.get(&file)?, offset)? } else { vec![offset] };
        bound.into_iter().map(|offset| self.follow(at, &file, offset, depth)).reduce(|a, b| Some(union(a?, b?)))?
    }

    /// What the definition whose name is written at `offset` in `file` holds: an assignment's
    /// value, a property's or function's `return`, a parameter of the function being evaluated.
    fn follow(&self, at: At, file: &str, offset: usize, depth: u32) -> Option<Vec<Built>> {
        let m = *self.by_file.get(file)?;
        let mut n = m.tree.root_node().descendant_for_byte_range(offset, offset)?;
        if n.kind() != "identifier" {
            n = n.parent().filter(|p| p.kind() == "identifier").unwrap_or(n);
        }
        let name = text(n, &m.src).to_string();
        let within = |s: Option<TsNode>| s.map_or(false, |s| std::ptr::eq(m, at.m) && s.start_byte() <= offset && offset < s.end_byte());
        let mut p = n.parent()?;
        if p.kind() == "attribute" {
            p = p.parent()?;
        }
        // `case Tree(d)`: what the constructor of the class matched holds by the field the pattern takes out
        if let Some(held) = self.taken_out(m, n) {
            return Some(held);
        }
        // `with open(p) as f`: `f` is what the context gives, the file at `p`
        if p.kind() == "as_pattern_target" {
            let value = p.parent().filter(|a| a.kind() == "as_pattern").and_then(|a| named_children(a).into_iter().next())?;
            let here = at.of_definition(m, offset);
            return self.placed_later(here, value, n, depth).or_else(|| Some(self.of(here, value, depth + 1)));
        }
        match p.kind() {
            // `conn, _ = listener.accept()`: the element of what the pattern takes apart, where the
            // code says it
            "pattern_list" | "tuple_pattern" if p.parent().is_some_and(|a| a.kind() == "assignment") => {
                let i = named_children(p).iter().position(|x| x.id() == n.id())?;
                let right = p.parent()?.child_by_field_name("right")?;
                self.element(at.of_definition(m, offset), right, i, depth)
            }
            // `x |= ..` defines `x` as the assignment before it does, with what it adds
            "augmented_assignment" => {
                let first = enclosing_def(p).or_else(|| Some(m.tree.root_node())).and_then(|d| {
                    walk(d, &["assignment"])
                        .into_iter()
                        .find(|a| a.child_by_field_name("left").map_or(false, |l| l.kind() == "identifier" && text(l, &m.src) == name))
                })?;
                self.follow(at, file, first.child_by_field_name("left")?.start_byte(), depth + 1)
            }
            // `for m in mappen`: one of the paths `mappen` holds; a mapping, gone over, gives its keys
            "for_in_clause" | "for_statement" if p.child_by_field_name("left").map(|l| l.id()) == Some(n.id()) => {
                let (here, right) = (at.of_definition(m, offset), p.child_by_field_name("right")?);
                let values = self.keys(here, right, depth + 1).unwrap_or_else(|| self.of(here, right, depth + 1));
                // an iterable of nothing known leaves the name the code gives the element
                (!values.iter().all(|b| matches!(b.as_slice(), [Seg::Hole(_)]))).then(|| each(values))
            }
            // a field a value is built from (a dataclass's, a model's): what its builders hand it
            "assignment" if p.child_by_field_name("type").is_some() && field_of(p, &m.src).is_some() => {
                let class = field_of(p, &m.src)?;
                let id = function_id(m, class)?;
                Some(vec![vec![Seg::Held(format!("{id}.__init__"), name, vec![])]])
            }
            "assignment" => {
                let right = p.child_by_field_name("right")?;
                let here = at.of_definition(m, offset);
                // set in another function from what it was handed (`self.cache_dir = Path(cache_dir)`
                // in `__init__`): what that function's callers hand it
                match enclosing_def(p).filter(|_| here.scope.is_none()).and_then(|d| function_id(m, d).map(|id| (d, id))) {
                    Some((d, id)) => {
                        let names: Vec<String> = parameters(d, &m.src, in_class(d)).into_iter().map(|(n, _)| n).collect();
                        let vals = self.summaries.of(right.id(), || self.of(At { m, scope: Some(d), params: &names }, right, 0));
                        // a parameter held as it is handed is the parameter; anything else the function
                        // makes of its parameters is the attribute it sets, whose start its code says
                        if let [b] = vals.as_slice() {
                            if let [Seg::Param(_)] = b.as_slice() {
                                return Some(vals.into_iter().map(|b| held_by(&id, b)).collect());
                            }
                        }
                        let attribute = format!("self.{name}");
                        self.fields.borrow_mut().insert((id.clone(), attribute.clone()), vals);
                        Some(vec![vec![Seg::Held(id, attribute, vec![])]])
                    }
                    None => {
                        let value = |depth: u32| {
                            // a door made without a place takes the one a later call on it names
                            if let Some(placed) = self.placed_later(here, right, n, depth) {
                                return placed;
                            }
                            let mut values = self.of(here, right, depth + 1);
                            // what the same function adds to it afterwards (`x |= {..}`, `x += [..]`)
                            if let Some(d) = enclosing_def(p) {
                                for aug in walk(d, &["augmented_assignment"]) {
                                    let same = aug.child_by_field_name("left").map(|l| l.kind() == "identifier" && text(l, &m.src) == name);
                                    if let (Some(true), Some(r)) = (same, aug.child_by_field_name("right")) {
                                        values = union(values, self.of(here, r, depth + 1));
                                    }
                                }
                            }
                            values
                        };
                        // a value the module keeps: made once, in the module's own frame
                        let kept = here.scope.is_none() && enclosing_def(p).is_none();
                        Some(if kept { self.summaries.of(right.id(), || value(0)) } else { value(depth) })
                    }
                }
            }
            "function_definition" => {
                let body = p.child_by_field_name("body")?;
                let returns: Vec<TsNode> =
                    walk(body, &["return_statement"]).into_iter().filter(|r| enclosing_def(*r).map(|d| d.id()) == Some(p.id())).collect();
                let here = At { m, scope: Some(p), params: &[] };
                Some(
                    returns
                        .into_iter()
                        .filter_map(|r| named_children(r).into_iter().next())
                        .fold(vec![], |acc, x| union(acc, self.of(here, x, depth + 1))),
                )
            }
            // the parameter of a function handed to be called on each element of a collection
            // (`sorted(ps, key=lambda p: ..)`): one of the elements, as in `for p in ps`
            "lambda_parameters" => {
                let slot = named_children(p).iter().position(|x| x.id() == n.id())?;
                let (here, lambda) = (at.of_definition(m, offset), p.parent().filter(|l| l.kind() == "lambda")?);
                // or the function written as a value is kept by a name the body calls it by
                let kept = || {
                    lambda.parent().filter(|a| a.kind() == "assignment")?.child_by_field_name("left").filter(|l| l.kind() == "identifier")
                };
                let values = match self.on_each(here, lambda, slot, depth) {
                    Some(elements) => each(elements),
                    None => self.called_with(here, kept()?, slot, &name, depth)?,
                };
                (!values.iter().all(|b| matches!(b.as_slice(), [Seg::Hole(_)]))).then_some(values)
            }
            "parameters"
            | "default_parameter"
            | "typed_parameter"
            | "typed_default_parameter"
            | "list_splat_pattern"
            | "dictionary_splat_pattern" => {
                // a parameter of a function defined in another's body: what that body hands it
                let (list, item) = if p.kind() == "parameters" { (p, n) } else { (p.parent()?, p) };
                let def = list.parent().filter(|d| d.kind() == "function_definition");
                let outer = def.filter(|d| !in_class(*d)).and_then(enclosing_def);
                if let (Some(d), Some(outer)) = (def, outer) {
                    let names: Vec<String> = parameters(outer, &m.src, in_class(outer)).into_iter().map(|(n, _)| n).collect();
                    let there = At { m, scope: Some(outer), params: &names };
                    let slot = named_children(list).iter().filter(|x| x.kind() != "comment").position(|x| x.id() == item.id());
                    if let Some(v) = slot.and_then(|s| self.called_with(there, d.child_by_field_name("name")?, s, &name, depth)) {
                        return Some(v);
                    }
                }
                Some(vec![if within(at.scope) && at.params.contains(&name) { vec![Seg::Param(name)] } else { hole(&name) }])
            }
            _ => None,
        }
    }

    fn call(&self, at: At, c: TsNode, depth: u32) -> Vec<Built> {
        let src = &at.m.src;
        let Some(f) = c.child_by_field_name("function") else { return vec![hole("call")] };
        // `sorted(p for p in ps)`: the generator is the argument list
        let args: Vec<TsNode> = match c.child_by_field_name("arguments") {
            Some(a) if a.kind() == "generator_expression" => vec![a],
            a => a.map(named_children).unwrap_or_default().into_iter().filter(|a| a.kind() != "comment").collect(),
        };
        let positional: Vec<TsNode> =
            args.iter().copied().filter(|a| !matches!(a.kind(), "keyword_argument" | "list_splat" | "dictionary_splat")).collect();
        let last = called(f, src);
        let last = last.as_str();
        let receiver = || f.child_by_field_name("object").map(|o| self.of(at, o, depth + 1)).unwrap_or_else(|| vec![hole("value")]);
        let joined = |xs: &[TsNode]| {
            xs.iter().fold(vec![vec![]], |acc: Vec<Built>, a| {
                if acc == vec![Vec::<Seg>::new()] {
                    self.of(at, *a, depth + 1)
                } else {
                    cross(&acc, &self.of(at, *a, depth + 1), "/")
                }
            })
        };
        // the directory a package ships its files in, by the package's name: the module's own for
        // `__name__` and its package's for `__package__`
        if self.gives_package_files(at.m, f, last) {
            let named = positional.first().map(|a| match text(*a, src) {
                "__name__" => at.m.id.clone(),
                "__package__" => at.m.package.clone(),
                _ => unquote(text(*a, src)),
            });
            return match named.and_then(|p| self.package_dir(&p)) {
                Some(dir) => vec![vec![Seg::Package(dir)]],
                None => vec![hole("call")],
            };
        }
        // what the environment says for the variable the code names, or the default the code takes
        // where it says nothing; a variable no code names is a value the code gives no name
        let environ = |at: At| {
            let var = positional.first().and_then(|a| environment_named(&self.of(at, *a, depth + 1))).unwrap_or_else(|| hole("call"));
            let default = positional.get(1).map(|a| self.of(at, *a, depth + 1)).unwrap_or_default();
            or_else(vec![var], default)
        };
        // a door opened at the address it is handed (`socket.create_connection(address)`), one made
        // without a place, or a door to the place of the socket it is called on (`conn.dup()`)
        if self.of_doors(at.m, f) {
            if let Some((_, _, i)) = knowledge::PYTHON_DOORS.iter().find(|(_, name, _)| *name == last) {
                return i.and_then(|i| positional.get(i)).map(|a| self.of(at, *a, depth + 1)).unwrap_or_else(|| vec![hole(last)]);
            }
            if f.kind() == "attribute" && knowledge::PYTHON_DOOR_KEEPERS.contains(&(last, None)) {
                return receiver();
            }
        }
        // a path function that says more of the one run the path is read for
        if let Some(kind) = self.run_path(at.m, f, last) {
            let handed = || positional.first().map_or_else(receiver, |a| self.of(at, *a, depth + 1));
            return match kind {
                PathFn::Here => vec![self.whole(&vec![])],
                PathFn::Same => handed().iter().map(|b| self.whole(b)).collect(),
                PathFn::Join => handed().iter().map(|b| self.absolute(b)).collect(),
                // `dirname` is of text: what stands after the last `/` goes, also where that is nothing
                _ => handed().iter().map(|b| self.above(&[b.clone(), lit("x")].concat())).collect(),
            };
        }
        // a library's path function, where ty finds the call goes into that library
        if let Some(kind) = self.path_function(at.m, f, last) {
            match kind {
                // a join of no parts is the directory the path is relative to: `Path()` is `.`
                PathFn::Join if positional.is_empty() => return vec![lit(".")],
                PathFn::Join => return joined(&positional),
                PathFn::Here => return vec![lit(".")],
                PathFn::Home => return vec![lit("~")],
                PathFn::Same if positional.len() == 1 => return self.of(at, positional[0], depth + 1),
                PathFn::Environment => return environ(at),
                _ => {}
            }
        }
        // a method of a library's path, where ty finds the call goes into that library
        if let Some(kind) = self.path_method(at.m, f, last) {
            return match kind {
                PathMethod::Join => cross(&receiver(), &joined(&positional), "/"),
                PathMethod::Parent => receiver().iter().map(|b| self.above(b)).collect(),
                PathMethod::Same => receiver(),
                PathMethod::Extension => {
                    let suffix = positional.first().map(|a| unquote(text(*a, src))).unwrap_or_default();
                    receiver().iter().map(|b| crate::paths::with_suffix(b, &lit(&suffix))).collect()
                }
                PathMethod::Sibling => cross(&receiver().iter().map(|b| self.above(b)).collect::<Vec<_>>(), &joined(&positional), "/"),
                PathMethod::Within => crate::paths::within_each(&receiver(), &joined(&positional)),
            };
        }
        // a variable read from the environment's mapping, as ty types it: `os.environ.get(..)`
        let mapping = f.child_by_field_name("object").filter(|_| f.kind() == "attribute");
        if mapping.is_some_and(|o| {
            knowledge::PYTHON_ENVIRONMENT.iter().any(|(lib, class, read)| *read == last && self.of_class(at.m, o, lib, class))
        }) {
            return environ(at);
        }
        match last {
            // the paths below a directory that match a pattern; `iterdir()` is `glob("*")`
            m if f.kind() == "attribute" && self.of_pathlib(at.m, f) => {
                if let Some((_, start, _)) = knowledge::PATH_PATTERNS.iter().find(|(name, _, n)| *name == m && *n == positional.len()) {
                    return cross(&receiver(), &cross(&[lit(start)], &joined(&positional), ""), "/");
                }
            }
            // the elements of what it is handed: `sorted(paths)`, `dict.fromkeys(paths)`
            m if knowledge::SAME_ELEMENTS.contains(&m) && positional.len() == 1 => return self.of(at, positional[0], depth + 1),
            // one of what it is handed: `max(paths, key=..)`, `next(paths, default)`
            m if knowledge::ONE_OF_ELEMENTS.contains(&m) && !positional.is_empty() => {
                return positional.iter().fold(vec![], |acc, a| union(acc, self.of(at, *a, depth + 1)));
            }
            _ => {}
        }
        // a listing of a directory: each element is below it, `*`, as the path or as its name alone
        // (a listing handed no directory lists the one the program runs in)
        if let Some(l) = knowledge::LISTINGS_BELOW.iter().find(|l| l.function == last && self.of_library(at.m, f, l.library)) {
            return match positional.first().filter(|_| !l.names) {
                Some(d) => cross(&self.of(at, *d, depth + 1), &[lit("*")], "/"),
                None => vec![lit("*")],
            };
        }
        // a method of a path gives back something at that path: `p.open("w")`
        if f.kind() == "attribute" && self.of_pathlib(at.m, f) {
            return receiver();
        }
        // a library call handed a path gives back something at that path: `open(p)`, `ZipFile(p)`
        if let Some(sig) = self.signature(at.m, f) {
            if let Some((_, a)) = file_args(sig, c, src).into_iter().find(|(p, _)| p.file == Some(FileArg::Path)) {
                return self.of(at, a, depth + 1);
            }
        }
        // a file a call opens where ty picks none of its signatures (it is handed a value ty does
        // not type) is at what the call is handed first, as the opening's touch is
        let opened = || self.facts(at.m).and_then(|x| x.value((c.start_byte(), c.end_byte()))).is_some_and(|v| v.open_file());
        if let Some(a) = positional.first().filter(|_| self.signature(at.m, f).is_none() && opened()) {
            return self.of(at, *a, depth + 1);
        }
        // a function of the package: what it gives back, its parameters bound to what the call
        // hands them
        if let Some((file, offset)) = self.callee_def(at.m, f) {
            if let Some(v) = self.given(at, &file, offset, c, depth).filter(|v| !v.is_empty()) {
                return v;
            }
            if let Some(v) = self.follow(At { scope: None, params: &[], ..at }, &file, offset, depth).filter(|v| !v.is_empty()) {
                return v;
            }
        }
        vec![hole("call")]
    }

    /// The port of a socket's address written as a host and a port (`("127.0.0.1", 7878)`): the
    /// pair's second, a number the code writes or a name it defines as one (`PORT = 7878`).
    fn port(&self, at: At, pair: TsNode) -> Option<String> {
        let [_, port] = named_children(pair).into_iter().filter(|x| x.kind() != "comment").collect::<Vec<_>>()[..] else { return None };
        let port = beneath(port, WRAPPERS);
        let number = |n: TsNode, src: &[u8]| (n.kind() == "integer").then(|| text(n, src).to_string());
        match port.kind() {
            "integer" => number(port, &at.m.src),
            "identifier" => {
                let Target::Here { file, at: offset } = self.def(at.m, port)? else { return None };
                let m = *self.by_file.get(&file)?;
                let n = m.tree.root_node().descendant_for_byte_range(offset, offset)?;
                let a = n.parent().filter(|a| a.kind() == "assignment" && a.child_by_field_name("left").map(|l| l.id()) == Some(n.id()))?;
                number(beneath(a.child_by_field_name("right")?, WRAPPERS), &m.src)
            }
            _ => None,
        }
    }

    /// Whether calling `f` reaches a function of a library whose values are doors (`knowledge::PYTHON_DOORS`).
    fn of_doors(&self, m: &Module, f: TsNode) -> bool {
        self.facts(m).map_or(false, |x| {
            x.callees((f.start_byte(), f.end_byte())).iter().any(|c| {
                matches!(&c.target, Target::Lib(l) if knowledge::PYTHON_DOORS.iter().any(|(lib, _, _)| *lib == super::module::package_of(l)))
            })
        })
    }

    /// The element `i` of what `value` gives, where the code says it: of a tuple it writes, or of the
    /// pair a socket's `accept` gives, whose first is a door to the listener's place.
    fn element(&self, at: At, value: TsNode, i: usize, depth: u32) -> Option<Vec<Built>> {
        let value = beneath(value, WRAPPERS);
        match value.kind() {
            "tuple" => named_children(value).into_iter().filter(|x| x.kind() != "comment").nth(i).map(|x| self.of(at, x, depth + 1)),
            "call" => {
                let f = value.child_by_field_name("function").filter(|f| f.kind() == "attribute")?;
                let method = text(f.child_by_field_name("attribute")?, &at.m.src);
                let kept = knowledge::PYTHON_DOOR_KEEPERS.contains(&(method, Some(i))) && self.of_doors(at.m, f);
                kept.then(|| f.child_by_field_name("object").map(|o| self.of(at, o, depth + 1))).flatten()
            }
            _ => None,
        }
    }

    /// The place of a door made without one, as a later call on the name it is kept by names it
    /// (`s = socket.socket()` and then `s.bind(address)`): the address the first such call after
    /// the binding at `name` is handed, in the function or the module the binding is in.
    fn placed_later(&self, at: At, value: TsNode, name: TsNode, depth: u32) -> Option<Vec<Built>> {
        let src = &at.m.src;
        let made = beneath(value, WRAPPERS);
        let f = made.child_by_field_name("function").filter(|_| made.kind() == "call")?;
        let unplaced = knowledge::PYTHON_DOORS.iter().any(|(_, n, i)| i.is_none() && *n == called(f, src)) && self.of_doors(at.m, f);
        if !unplaced {
            return None;
        }
        let scope = enclosing_def(name).unwrap_or(at.m.tree.root_node());
        let named = text(name, src);
        walk(scope, &["call"]).into_iter().filter(|c| c.start_byte() > name.end_byte()).find_map(|c| {
            let g = c.child_by_field_name("function").filter(|g| g.kind() == "attribute")?;
            g.child_by_field_name("object").filter(|o| o.kind() == "identifier" && text(*o, src) == named)?;
            let (_, i) =
                knowledge::PYTHON_DOOR_PLACES.iter().find(|(m, _)| Some(*m) == g.child_by_field_name("attribute").map(|a| text(a, src)))?;
            let args: Vec<TsNode> = c.child_by_field_name("arguments").map(named_children).unwrap_or_default();
            args.into_iter().filter(|a| !matches!(a.kind(), "keyword_argument" | "comment")).nth(*i).map(|a| self.of(at, a, depth + 1))
        })
    }
}

/// The arguments of a call matched to the parameters of its signature: positional ones in
/// order, keyword ones by name.
pub(super) fn file_args<'s, 't>(sig: &'s [Param], call: TsNode<'t>, src: &[u8]) -> Vec<(&'s Param, TsNode<'t>)> {
    let Some(args) = call.child_by_field_name("arguments") else { return vec![] };
    let mut out = vec![];
    let mut i = 0;
    for a in named_children(args).into_iter().filter(|a| a.kind() != "comment") {
        match a.kind() {
            "keyword_argument" => {
                let name = a.child_by_field_name("name").map(|n| text(n, src)).unwrap_or("");
                if let (Some(p), Some(v)) = (sig.iter().find(|p| p.name == name), a.child_by_field_name("value")) {
                    out.push((p, v));
                }
            }
            "list_splat" | "dictionary_splat" => break,
            _ => {
                if let Some(p) = sig.get(i) {
                    out.push((p, a));
                }
                i += 1;
            }
        }
    }
    out
}

/// The capture of `name` in the pattern of the innermost `case` whose body `e` is read in.
fn captured<'t>(e: TsNode<'t>, name: &str, src: &[u8]) -> Option<TsNode<'t>> {
    let mut x = e.parent();
    while let Some(c) = x {
        if c.kind() == "case_clause" {
            let pattern = named_children(c).into_iter().find(|p| p.kind() == "case_pattern")?;
            let inside =
                c.child_by_field_name("consequence").is_some_and(|b| b.start_byte() <= e.start_byte() && e.end_byte() <= b.end_byte());
            if !inside {
                return None;
            }
            return walk(pattern, &["identifier"])
                .into_iter()
                .find(|i| text(*i, src) == name && i.parent().and_then(|d| d.parent()).is_some_and(|p| p.kind() == "case_pattern"));
        }
        x = c.parent();
    }
    None
}

/// Where the function or module that binds the name written at `offset` in `m` binds it: there, and in each other branch of an `if` or
/// each other `except` of a `try`; none where it does so again in another way, after it or before it.
fn bindings(m: &Module, offset: usize) -> Option<Vec<usize>> {
    const BINDS: &[&str] = &["assignment", "augmented_assignment", "for_statement"];
    let root = m.tree.root_node();
    let own = root.descendant_for_byte_range(offset, offset)?;
    let is_left = |p: TsNode, n: &TsNode| p.child_by_field_name("left").is_some_and(|left| left.id() == n.id());
    let is_bound = |n: &TsNode| n.start_byte() == offset || n.parent().is_some_and(|p| BINDS.contains(&p.kind()) && is_left(p, n));
    let is_same = |n: &TsNode| text(*n, &m.src) == text(own, &m.src) && is_bound(n);
    let bound: Vec<usize> =
        walk(enclosing_def(own).unwrap_or(root), &["identifier"]).iter().filter(|n| is_same(n)).map(|n| n.start_byte()).collect();
    // of two bindings the smallest piece of code with both is an `if` where they stand in branches of it, and a `try` where the second
    // stands in what it does with a failure
    let is_apart = |a: usize, b: usize| {
        root.descendant_for_byte_range(a, b).is_some_and(|both| match both.kind() {
            "try_statement" => named_children(both).iter().any(|c| c.kind() == "except_clause" && c.byte_range().contains(&b)),
            kind => kind == "if_statement",
        })
    };
    bound.windows(2).all(|pair| is_apart(pair[0], pair[1])).then_some(bound)
}

/// The id the graph knows a function by: its module, the classes around it, its name. A
/// function inside a function has none of its own.
fn function_id(m: &Module, d: TsNode) -> Option<String> {
    let mut names = vec![text(d.child_by_field_name("name")?, &m.src).to_string()];
    let mut p = d.parent();
    while let Some(x) = p {
        match x.kind() {
            "class_definition" => names.push(text(x.child_by_field_name("name")?, &m.src).to_string()),
            "function_definition" => return None,
            _ => {}
        }
        p = x.parent();
    }
    names.reverse();
    Some(format!("{}.{}", m.id, names.join(".")))
}

/// The class an assignment declares a field of: one written in the body of a class that has no
/// `__init__` of its own, so that it is built from its fields.
fn field_of<'t>(a: TsNode<'t>, src: &[u8]) -> Option<TsNode<'t>> {
    let st = a.parent().filter(|x| x.kind() == "expression_statement")?;
    let class = st.parent().filter(|x| x.kind() == "block")?.parent().filter(|x| x.kind() == "class_definition")?;
    let body = class.child_by_field_name("body")?;
    let own_init = named_children(body).into_iter().any(|d| {
        let d = if d.kind() == "decorated_definition" { d.child_by_field_name("definition").unwrap_or(d) } else { d };
        d.kind() == "function_definition" && d.child_by_field_name("name").map(|n| text(n, src)) == Some("__init__")
    });
    (!own_init).then_some(class)
}

/// Whether a function is a method: defined in a class's body.
fn in_class(d: TsNode) -> bool {
    let mut p = d.parent();
    while let Some(x) = p {
        match x.kind() {
            "class_definition" => return true,
            "function_definition" | "module" => return false,
            _ => p = x.parent(),
        }
    }
    false
}

/// The function a node sits in.
pub(super) fn enclosing_def(n: TsNode) -> Option<TsNode> {
    let mut p = n.parent();
    while let Some(x) = p {
        if x.kind() == "function_definition" {
            return Some(x);
        }
        p = x.parent();
    }
    None
}

/// A function's parameters in order, with their defaults: `self` and `cls` are left out of a
/// method's, so the first is the first a caller passes.
pub(super) fn parameters<'t>(def: TsNode<'t>, src: &[u8], method: bool) -> Vec<(String, Option<TsNode<'t>>)> {
    let Some(ps) = def.child_by_field_name("parameters") else { return vec![] };
    let mut out = vec![];
    for p in named_children(ps) {
        let (name, default) = match p.kind() {
            "identifier" => (Some(p), None),
            "typed_parameter" => (named_children(p).into_iter().find(|c| c.kind() == "identifier"), None),
            "default_parameter" | "typed_default_parameter" => (p.child_by_field_name("name"), p.child_by_field_name("value")),
            _ => continue,
        };
        if let Some(n) = name {
            out.push((text(n, src).to_string(), default));
        }
    }
    if method && out.first().map_or(false, |(n, _)| n == "self" || n == "cls") {
        out.remove(0);
    }
    out
}

/// The defaults an entry's parameters take when it is run as written: a plain default, a click
/// option's or argument's `default=`, typer's `Option(default)`.
pub(super) fn entry_defaults<'t>(def: TsNode<'t>, src: &[u8]) -> Vec<(String, TsNode<'t>)> {
    let mut out = vec![];
    for (name, default) in parameters(def, src, false) {
        if let Some(d) = default {
            let given = match d.kind() {
                "call"
                    if call_path(d.child_by_field_name("function").unwrap_or(d), src)
                        .last()
                        .map_or(false, |l| l == "Option" || l == "Argument") =>
                {
                    d.child_by_field_name("arguments").and_then(|a| {
                        named_children(a)
                            .into_iter()
                            .find(|x| x.kind() != "keyword_argument" && x.kind() != "comment")
                            .or_else(|| keyword(a, src, "default"))
                    })
                }
                _ => Some(d),
            };
            out.extend(given.map(|g| (name.clone(), g)));
        }
    }
    let decorated = def.parent().filter(|p| p.kind() == "decorated_definition");
    for dec in decorated.map(|p| named_children(p).into_iter().filter(|c| c.kind() == "decorator").collect::<Vec<_>>()).unwrap_or_default()
    {
        let Some(call) = named_children(dec).into_iter().find(|c| c.kind() == "call") else { continue };
        let head = call_path(call.child_by_field_name("function").unwrap_or(call), src);
        if !matches!(head.last().map(String::as_str), Some("option" | "argument")) {
            continue;
        }
        let Some(args) = call.child_by_field_name("arguments") else { continue };
        let Some(default) = keyword(args, src, "default") else { continue };
        let names: Vec<String> = named_children(args).into_iter().filter(|a| a.kind() == "string").map(|a| unquote(text(a, src))).collect();
        let name = names
            .iter()
            .find(|n| !n.starts_with('-'))
            .cloned()
            .or_else(|| names.iter().filter(|n| n.starts_with("--")).max_by_key(|n| n.len()).cloned())
            .or_else(|| names.first().cloned());
        if let Some(n) = name {
            out.push((n.trim_start_matches('-').replace('-', "_"), default));
        }
    }
    out
}

/// The name a call's function `f` goes by: `Path` of `Path(..)` and of `pathlib.Path(..)`,
/// `joinpath` of `data_dir().joinpath(..)`.
fn called(f: TsNode, src: &[u8]) -> String {
    let parts = call_path(f, src);
    parts.last().cloned().or_else(|| f.child_by_field_name("attribute").map(|a| text(a, src).to_string())).unwrap_or_default()
}

/// The positional arguments of an argument list, in order.
fn positional(args: TsNode) -> Vec<TsNode> {
    named_children(args)
        .into_iter()
        .filter(|a| !matches!(a.kind(), "keyword_argument" | "list_splat" | "dictionary_splat" | "comment"))
        .collect()
}

fn keyword<'t>(args: TsNode<'t>, src: &[u8], name: &str) -> Option<TsNode<'t>> {
    named_children(args).into_iter().find_map(|a| {
        (a.kind() == "keyword_argument" && a.child_by_field_name("name").map(|n| text(n, src)) == Some(name))
            .then(|| a.child_by_field_name("value"))
            .flatten()
    })
}
