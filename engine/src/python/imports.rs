//! Which file an import of a Python file names: a function of the file and the name
//! (`docs/reference/mathematics.md`, "An import names a file"). A relative import is settled by the folder the file stands in.
//! A name a library has is asked of the project's search path, and then is the library's. Any other is asked of the paths the file
//! may be run with: first of its home, the nearest folder above it that is no package, and what no folder of the project holds is
//! a library's. A folder the code puts on `sys.path` is one place more, asked last (`Folders::put`).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use indexmap::IndexSet;
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{self as ast};
use ruff_text_size::Ranged;

use crate::knowledge::{PYTEST, PYTHON_MODULE_NAMES, PYTHON_PATH, PYTHON_PATH_ADDS};
use crate::pytypes::MARKS;

/// A module an import may name: the dots before its name, and its dotted name (`.harness` is one dot and `harness`), with the
/// module its statement asks for (`of`). `import shop.cart` asks for `shop.cart` and names `shop` on the way there;
/// `from shop import cart` asks for `shop`, of which `shop.cart` may be a module.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Import {
    pub(crate) level: u32,
    pub(crate) name: String,
    of: String,
}

impl Import {
    /// The modules the imports of a file may name, each once: what an import takes its names from, each package on the way
    /// there, which runs first, and each name it takes, which may be a module as well.
    pub(crate) fn all(body: &[ast::Stmt]) -> Vec<Import> {
        let mut found = Found::default();
        found.visit_body(body);
        found.0
    }

    /// What the statements `body` of a file use of the names it imports, each as if it were imported from there: `kit.load` of `kit`
    /// in `kit.load()`, and in `k.load()` where that is `import kit as k`. What every module has says nothing of which it is.
    pub(crate) fn used(body: &[ast::Stmt]) -> HashSet<Import> {
        let mut used = Used::default();
        used.names.visit_body(body);
        used.visit_body(body);
        used.found
    }

    /// The import of the module that has it, if it is below one: the one it is taken from, or the package it stands in.
    fn module(&self) -> Option<Import> {
        let (module, _) = self.name.rsplit_once('.')?;
        Some(Import { level: self.level, name: module.to_string(), of: module.to_string() })
    }

    /// What it takes from the module its statement asks for, if it takes something.
    fn taken(&self) -> Option<&str> {
        self.name.strip_prefix(&self.of)?.strip_prefix('.')
    }

    /// Whether it is a package on the way to the module its statement asks for.
    pub(crate) fn is_passed(&self) -> bool {
        self.name != self.of && self.taken().is_none()
    }

    /// The first part of its name.
    fn top(&self) -> &str {
        self.name.split('.').next().unwrap_or_default()
    }
}

/// The names a dotted name is made of.
fn parts(name: &str) -> Vec<&str> {
    name.split('.').filter(|p| !p.is_empty()).collect()
}

#[derive(Default)]
struct Found(Vec<Import>);

impl Found {
    fn add(&mut self, level: u32, name: &str, of: &str) {
        let import = Import { level, name: name.to_string(), of: of.to_string() };
        if !self.0.contains(&import) {
            self.0.push(import);
        }
    }

    /// The module `of`, after each package on the way to it.
    fn module(&mut self, level: u32, of: &str) {
        let ends = of.match_indices('.').map(|(i, _)| i).chain([of.len()]);
        ends.for_each(|end| self.add(level, &of[..end], of));
    }
}

impl<'a> Visitor<'a> for Found {
    fn visit_stmt(&mut self, stmt: &'a ast::Stmt) {
        match stmt {
            ast::Stmt::Import(i) => i.names.iter().for_each(|a| self.module(0, a.name.as_str())),
            ast::Stmt::ImportFrom(i) => {
                let module = i.module.as_ref().map(|m| m.as_str()).unwrap_or("");
                self.module(i.level, module);
                for name in i.names.iter().map(|a| a.name.as_str()).filter(|n| *n != "*") {
                    self.add(i.level, &if module.is_empty() { name.to_string() } else { format!("{module}.{name}") }, module);
                }
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, _: &'a ast::Expr) {}
}

/// Finds what a file uses of the names it imports.
#[derive(Default)]
struct Used {
    names: Names,
    found: HashSet<Import>,
}

impl<'a> Visitor<'a> for Used {
    fn visit_expr(&mut self, e: &'a ast::Expr) {
        if let ast::Expr::Attribute(a) = e {
            let of = self.names.of(&a.value).filter(|_| a.ctx.is_load() && !PYTHON_MODULE_NAMES.contains(&a.attr.as_str()));
            self.found.extend(of.map(|of| Import { level: 0, name: format!("{of}.{}", a.attr), of }));
        }
        visitor::walk_expr(self, e);
    }
}

/// Whether a place answers for what a file asks by one first name, where `named` gives the files it has: no import of the file fails
/// there for certain, and something the file takes is there. `gives` says whether the code of a module gives a name.
fn answers(asked: &Asked, named: &dyn Fn(&Import) -> Option<Named>, gives: &dyn Fn(&Path, &str) -> bool) -> bool {
    let module = |import: &Import| named(&import.module()?);
    let is_there = |import: &Import| {
        named(import).is_some() || import.taken().is_some_and(|name| module(import).is_some_and(|module| gives(&module.file, name)))
    };
    // a module of code has what it gives and nothing below it; what a package has may be made or compiled, and so may what is not there
    let fails = |import: &Import| !is_there(import) && module(import).is_some_and(|module| is_code(&module.file));
    !asked.imports.iter().any(|(_, import)| fails(import)) && asked.takes.iter().any(|import| is_there(import))
}

/// Whether `file` is the code of a module that is no package.
fn is_code(file: &Path) -> bool {
    file.extension().is_some_and(|e| e == "py") && !file.ends_with("__init__.py")
}

/// The names the statements `body` of a module define, assign or import at its own level, or say in a function to be `global`, with
/// those every module has; none where it may have any: with a star import, a `__getattr__` or `globals()`.
pub(crate) fn gives(body: &[ast::Stmt]) -> Option<HashSet<String>> {
    /// The names, and in how many functions and classes the visitor stands.
    struct Gives(HashSet<String>, usize);
    impl Gives {
        /// At the module's own level its code binds `name`.
        fn bind(&mut self, name: &str) {
            self.0.extend((self.1 == 0).then(|| name.to_string()));
        }
    }
    impl<'a> Visitor<'a> for Gives {
        fn visit_stmt(&mut self, stmt: &'a ast::Stmt) {
            match stmt {
                ast::Stmt::FunctionDef(ast::StmtFunctionDef { name, .. }) | ast::Stmt::ClassDef(ast::StmtClassDef { name, .. }) => {
                    self.bind(name);
                    self.1 += 1;
                    visitor::walk_stmt(self, stmt);
                    self.1 -= 1;
                }
                ast::Stmt::Global(g) => self.0.extend(g.names.iter().map(|name| name.to_string())),
                _ => visitor::walk_stmt(self, stmt),
            }
        }
        fn visit_alias(&mut self, a: &'a ast::Alias) {
            self.bind(a.asname.as_ref().map_or_else(|| a.name.split('.').next().unwrap_or_default(), |name| name.as_str()));
        }
        fn visit_expr(&mut self, e: &'a ast::Expr) {
            match e {
                ast::Expr::Name(n) if n.ctx.is_store() => self.bind(&n.id),
                ast::Expr::Name(n) if n.id == "globals" => self.0.extend([n.id.to_string()]),
                _ => visitor::walk_expr(self, e),
            }
        }
    }
    let mut found = Gives(PYTHON_MODULE_NAMES.iter().map(|name| name.to_string()).collect(), 0);
    found.visit_body(body);
    let any = ["*", "__getattr__", "globals"].iter().any(|name| found.0.contains(*name));
    (!any).then_some(found.0)
}

/// Where an expression is written, by its first byte and its last.
pub(crate) type Span = (usize, usize);

/// The folders the statements `body` put on the path Python looks for a module in (`knowledge::PYTHON_PATH_ADDS`), each by where
/// it is written, wherever the line stands.
pub(crate) fn puts(body: &[ast::Stmt]) -> Vec<Span> {
    let mut names = Names::default();
    names.visit_body(body);
    let mut puts = Puts { names, found: vec![] };
    let is_way = |of: &String| PYTHON_PATH_ADDS.iter().any(|(on, name, _)| format!("{on}.{name}.").starts_with(&format!("{of}.")));
    if puts.names.0.values().any(is_way) {
        puts.visit_body(body);
    }
    puts.found
}

/// The names a file has for what it imports, each with what it names: `s` of `import sys as s` is `sys`, and `a` of `import a.b` is `a`.
#[derive(Default)]
struct Names(HashMap<String, String>);

impl Names {
    /// What `e` names, by the module it is in and its name there.
    fn of(&self, e: &ast::Expr) -> Option<String> {
        match e {
            ast::Expr::Name(n) => self.0.get(n.id.as_str()).cloned(),
            ast::Expr::Attribute(a) => Some(format!("{}.{}", self.of(&a.value)?, a.attr)),
            _ => None,
        }
    }

    /// Whether `e` is the path or a part of it: `sys.path`, `sys.path[1:]`.
    fn is_path(&self, e: &ast::Expr) -> bool {
        let e = if let ast::Expr::Subscript(s) = e { &s.value } else { e };
        self.of(e).is_some_and(|of| of == PYTHON_PATH)
    }
}

impl<'a> Visitor<'a> for Names {
    fn visit_stmt(&mut self, stmt: &'a ast::Stmt) {
        match stmt {
            ast::Stmt::Import(i) => i.names.iter().for_each(|a| {
                let of = if a.asname.is_some() { &a.name } else { parts(&a.name)[0] };
                self.0.insert(a.asname.as_ref().map_or(of, |name| name.as_str()).to_string(), of.to_string());
            }),
            ast::Stmt::ImportFrom(i) if i.level == 0 => {
                let of = i.module.as_ref().map_or("", |m| m.as_str());
                self.0.extend(i.names.iter().map(|a| (a.asname.as_ref().unwrap_or(&a.name).to_string(), format!("{of}.{}", a.name))));
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, _: &'a ast::Expr) {}
}

/// Finds the folders a file puts on the path.
struct Puts {
    names: Names,
    found: Vec<Span>,
}

impl Puts {
    /// Whether `e` is a list by how it is written, or one of its parts is.
    fn is_list(&self, e: &ast::Expr) -> bool {
        match e {
            ast::Expr::List(_) => true,
            ast::Expr::BinOp(b) => self.is_list(&b.left) || self.is_list(&b.right),
            e => self.names.is_path(e),
        }
    }

    /// The folders `e` gives the path: each that a list writes out, by itself or added to another, or `e` whole.
    fn folders(&mut self, e: &ast::Expr) {
        match e {
            ast::Expr::List(l) => l.elts.iter().for_each(|e| self.folders(e)),
            ast::Expr::BinOp(b) if self.is_list(e) => {
                self.folders(&b.left);
                self.folders(&b.right);
            }
            e => self.found.push((e.range().start().to_usize(), e.range().end().to_usize())),
        }
    }
}

impl<'a> Visitor<'a> for Puts {
    fn visit_stmt(&mut self, stmt: &'a ast::Stmt) {
        match stmt {
            ast::Stmt::Assign(a) if a.targets.iter().any(|t| self.names.is_path(t)) => self.folders(&a.value),
            ast::Stmt::AugAssign(a) if self.names.is_path(&a.target) => self.folders(&a.value),
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, e: &'a ast::Expr) {
        if let ast::Expr::Call(c) = e {
            let of = self.names.of(&c.func).unwrap_or_default();
            let adds = PYTHON_PATH_ADDS.iter().find(|(on, name, _)| of == format!("{on}.{name}"));
            adds.and_then(|(_, _, i)| c.arguments.args.get(*i)).into_iter().for_each(|e| self.folders(e));
        }
        visitor::walk_expr(self, e);
    }
}

/// The places of a project on its search path, in the path's order.
#[derive(Default)]
pub(crate) struct SearchPath {
    /// The folders its configuration adds.
    pub(crate) added: Vec<PathBuf>,
    /// Its own roots.
    pub(crate) roots: Vec<PathBuf>,
    /// Its folders that the environment names, as for a package of it that is installed to be edited: they are on the path of
    /// every file, after the libraries.
    pub(crate) installed: Vec<PathBuf>,
}

/// Whether `file` is a notebook, which runs and which no file imports.
fn is_notebook(file: &Path) -> bool {
    file.extension().is_some_and(|e| e == "ipynb")
}

/// The folders and the files of a project, as its imports find them.
pub(crate) struct Folders {
    /// The project's root: no folder above it is asked.
    root: PathBuf,
    files: HashSet<PathBuf>,
    folders: HashSet<PathBuf>,
    /// The folders that are a package.
    packages: HashSet<PathBuf>,
    path: SearchPath,
}

/// What an import names: the file, and the folder its name is counted from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Named {
    pub(crate) file: PathBuf,
    pub(crate) from: PathBuf,
}

/// All that a file asks for by one first name.
#[derive(Clone, Default)]
struct Asked<'r> {
    /// Whether it finds something by that, or a library has it.
    is_found: bool,
    /// The imports that ask, each with its place in the file.
    imports: Vec<(usize, &'r Import)>,
    /// What the file takes: each name of a module, by an import or by a use, and each module of which it takes none.
    takes: Vec<&'r Import>,
}

impl Folders {
    /// The project at `root` with its `files`, whose search path is `path` and of which each file of `read` holds the imports
    /// beside it. A folder is a package where it holds a file that says so, where a file in it imports relatively past it, or
    /// where a file of the project names a module of it through its name, which `library` says is no library's.
    pub(crate) fn new(
        root: PathBuf,
        files: impl IntoIterator<Item = PathBuf>,
        path: SearchPath,
        read: &[(PathBuf, Vec<Import>)],
        library: &dyn Fn(&str) -> bool,
    ) -> Folders {
        let files: HashSet<PathBuf> = files.into_iter().collect();
        let folders = files.iter().flat_map(|f| f.ancestors().skip(1)).map(Path::to_path_buf).collect();
        let mut out = Folders { root, files, folders, packages: HashSet::new(), path };
        out.packages = out.folders.iter().filter(|d| out.is_marked(d)).cloned().collect();
        for (file, imports) in read.iter().filter(|(file, _)| !is_notebook(file)) {
            let past = imports.iter().map(|i| i.level as usize).max().unwrap_or(0);
            let passed: Vec<PathBuf> = out.above(file).take(past).map(Path::to_path_buf).collect();
            out.packages.extend(passed);
        }
        let named = read.iter().flat_map(|(file, imports)| {
            let absolute = imports.iter().filter(|i| i.level == 0);
            absolute.filter_map(|i| out.named(file, i, library, &|_, _| false))
        });
        let through: Vec<PathBuf> = named
            .flat_map(|n| n.file.ancestors().skip(1).take_while(|d| *d != n.from).map(Path::to_path_buf).collect::<Vec<_>>())
            .collect();
        out.packages.extend(through);
        out
    }

    /// Whether `file` is one of the project's.
    pub(crate) fn holds(&self, file: &Path) -> bool {
        self.files.contains(file)
    }

    /// Whether `folder` holds the file that says it is a package.
    pub(crate) fn is_marked(&self, folder: &Path) -> bool {
        self.package(folder).is_some()
    }

    /// Whether `folder` is on the search path of the project, so that what it holds is the project's by its name alone.
    pub(crate) fn is_on_path(&self, folder: &Path) -> bool {
        let SearchPath { added, roots, installed } = &self.path;
        [added, roots, installed].into_iter().flatten().any(|d| d == folder)
    }

    /// Whether a file below `folder` asks it for a name: the files of a folder with an `__init__.py` are asked for by the name of
    /// the package, so there it is where the folder is on the search path.
    pub(crate) fn is_asked(&self, folder: &Path) -> bool {
        self.is_on_path(folder) || !self.is_marked(folder)
    }

    /// The folders a name is asked of for where `file` stands: its home, and each above the file.
    pub(crate) fn around(&self, file: &Path) -> Vec<PathBuf> {
        let above = self.above(file).filter(|d| self.is_asked(d)).map(Path::to_path_buf);
        std::iter::once(self.home(file)).chain(above).collect()
    }

    /// The folders above `file`, from its own up to and with the project's root.
    fn above<'p>(&'p self, file: &'p Path) -> impl Iterator<Item = &'p Path> {
        file.ancestors().skip(1).take_while(|d| d.starts_with(&self.root))
    }

    /// The folder the name of `file` is counted from: the nearest above it that is no package. No file imports a notebook, so
    /// its home is its own folder.
    pub(crate) fn home(&self, file: &Path) -> PathBuf {
        self.above(file).find(|d| is_notebook(file) || !self.packages.contains(*d)).unwrap_or(&self.root).to_path_buf()
    }

    /// The file `import` names in `file`, where the project holds it. `library` says whether a library has a module of a name,
    /// and `loaded` whether the interpreter has it before it asks a folder that holds one too.
    pub(crate) fn named(
        &self,
        file: &Path,
        import: &Import,
        library: &dyn Fn(&str) -> bool,
        loaded: &dyn Fn(&str, &Path) -> bool,
    ) -> Option<Named> {
        self.statement(import, |parts| self.asked(file, import.level, parts, library, loaded))
    }

    /// The file `import` names where `asked` gives the file of a module by its name: one statement names one package.
    fn statement(&self, import: &Import, asked: impl Fn(&[&str]) -> Option<Named>) -> Option<Named> {
        let (name, of) = (parts(&import.name), parts(&import.of));
        let Some(found) = asked(&of) else { return asked(&name) };
        let package = MARKS.iter().any(|m| found.file.ends_with(m));
        match name.get(of.len()..) {
            Some([]) => Some(found),
            // a package holds what is taken from it, or defines it, and a module defines it
            Some(taken) => self.within(&[(found.file.parent().filter(|_| package)?.to_path_buf(), found.from)], taken),
            // a package on the way is the one the module was found in
            None => {
                let folder = found.file.ancestors().nth(of.len() - name.len() + usize::from(package))?;
                Some(Named { file: self.package(folder)?, from: found.from })
            }
        }
    }

    /// What the files of `read`, each beside its imports with what those name and what it uses of them, find in the folders that code
    /// puts on the path, each beside the file that puts it there (`put`): the place of a file in `read`, that of an import in the
    /// file, and what it names. A folder is a place for every file of a program that puts it there. All a file asks for by one first
    /// name is asked of one place: of the one where it finds something by it without them, and else of the one that alone has each
    /// name the file takes. What it finds without them is given where it lies in such folders. `library` says whether a library has a
    /// module, and `gives` whether a file may have a name.
    pub(crate) fn put(
        &self,
        read: &[(&Path, &[(Import, Option<Named>)], HashSet<Import>)],
        put: &[(PathBuf, PathBuf)],
        library: &dyn Fn(&str) -> bool,
        gives: &dyn Fn(&Path, &str) -> bool,
    ) -> Vec<(usize, usize, Named)> {
        let at: HashMap<&Path, usize> = read.iter().enumerate().map(|(f, (file, ..))| (*file, f)).collect();
        let mut asked: Vec<BTreeMap<&str, Asked>> = vec![BTreeMap::new(); read.len()];
        // what each file leads to: what its imports name, and what runs before it
        let mut leads: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); read.len()];
        for (f, (file, names, used)) in read.iter().enumerate() {
            let takes =
                || names.iter().map(|(import, _)| import).filter(|import| import.level == 0 && import.taken().is_some()).chain(used);
            for (i, (import, named)) in names.iter().enumerate().filter(|(_, (import, _))| import.level == 0) {
                let asked = asked[f].entry(import.top()).or_default();
                asked.is_found |= named.is_some() || library(&import.name);
                asked.imports.push((i, import));
                let mut of_it = takes().filter(|taken| taken.of == import.name).peekable();
                let is_whole = of_it.peek().is_none() && !import.is_passed();
                asked.takes.extend(of_it.chain(is_whole.then_some(import)));
            }
            let named = names.iter().filter_map(|(_, named)| Some(named.as_ref()?.file.clone()));
            leads[f] = named.chain(self.runs_before(file)).filter_map(|file| at.get(file.as_path()).copied()).collect();
        }
        // what `named` gives for all that is asked by one first name, where that answers
        let taken = |of: &Asked, named: &dyn Fn(&Import) -> Option<Named>| -> Vec<(usize, Named)> {
            match answers(of, named, gives) {
                true => of.imports.iter().filter_map(|(i, import)| Some((*i, named(import)?))).collect(),
                false => vec![],
            }
        };
        let folders: IndexSet<&Path> = put.iter().map(|(_, folder)| folder.as_path()).collect();
        // what a folder answers by the first name `top`; a module of that name that asks for it itself (`numpy.py` with `import numpy`)
        // means another by it, and is no answer
        let held = |d: usize, top: &str, of: &Asked| {
            let module = folders[d].join(top);
            let is_other = |file: &Path| at.get(file).is_some_and(|f| asked[*f].contains_key(top)) && file.with_extension("") == module;
            let named = |import: &Import| self.statement(import, |parts| self.on_path(vec![folders[d].to_path_buf()], parts));
            taken(of, &|import| named(import).filter(|named| !is_other(&named.file)))
        };
        // the folders each file puts on the path, itself or by what it leads to, and its places: those of each program it is in
        let mut puts: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); read.len()];
        for (file, folder) in put {
            at.get(file.as_path()).into_iter().for_each(|f| puts[*f].extend(folders.get_index_of(folder.as_path())));
        }
        let (mut places, mut passed) = (puts.clone(), vec![BTreeSet::new(); read.len()]);
        // each step only adds, so what is reached is the least set that is closed under them
        let mut grown = true;
        while std::mem::take(&mut grown) {
            for f in 0..read.len() {
                let (known, led) = (puts[f].len(), leads[f].iter().flat_map(|g| puts[*g].iter().copied()).collect::<Vec<_>>());
                puts[f].extend(&led);
                places[f].extend(&led);
                let new: Vec<usize> = places[f].difference(&passed[f]).copied().collect();
                grown |= puts[f].len() > known || !new.is_empty();
                passed[f].extend(&new);
                leads[f].iter().for_each(|g| places[*g].extend(&new));
                let open = || asked[f].iter().filter(|(_, of)| !of.is_found);
                let brought = new.iter().flat_map(|d| open().flat_map(|(top, of)| held(*d, top, of)));
                for g in brought.filter_map(|(_, named)| at.get(named.file.as_path()).copied()).collect::<Vec<_>>() {
                    leads[f].insert(g);
                    let here = places[f].clone();
                    places[g].extend(here);
                }
            }
        }
        let mut out = vec![];
        for (f, (file, names, _)) in read.iter().enumerate() {
            // what the file finds without a place; by its own name a module finds itself, and means another
            let known = |import: &Import| {
                let named = names.iter().find_map(|(i, named)| named.clone().filter(|_| i.level == 0 && i.name == import.name));
                named.filter(|named| named.file != **file || !is_code(file))
            };
            let is_place = |d: &Path| folders.get_index_of(d).is_some_and(|d| places[f].contains(&d));
            for (top, of) in &asked[f] {
                let named = if of.is_found {
                    Some(taken(of, &known)).filter(|found| found.iter().all(|(_, named)| is_place(&named.from)))
                } else {
                    let mut holding = places[f].iter().map(|d| held(*d, top, of)).filter(|held| !held.is_empty());
                    holding.next().filter(|_| holding.next().is_none())
                };
                out.extend(named.into_iter().flatten().map(|(i, named)| (f, i, named)));
            }
        }
        out
    }

    /// The files that run before `file` does: the `__init__.py` of each package it stands in, and what a test runner loads before
    /// the tests of it.
    fn runs_before(&self, file: &Path) -> Vec<PathBuf> {
        let is_test = file.strip_prefix(&self.root).is_ok_and(|rel| PYTEST.collects_from(rel));
        let shared = PYTEST.shares.filter(|_| is_test).map(|name| self.above(file).map(move |d| d.join(name)));
        let packages = self.above(file).take_while(|d| self.packages.contains(*d) && !is_notebook(file)).filter_map(|d| self.package(d));
        packages.chain(shared.into_iter().flatten()).collect()
    }

    /// The file of the module `parts` asked for in `file`, `level` folders up.
    fn asked(
        &self,
        file: &Path,
        level: u32,
        parts: &[&str],
        library: &dyn Fn(&str) -> bool,
        loaded: &dyn Fn(&str, &Path) -> bool,
    ) -> Option<Named> {
        let home = self.home(file);
        if level > 0 {
            let package = file.ancestors().nth(level as usize)?;
            if parts.is_empty() {
                return self.package(package).map(|file| Named { file, from: home });
            }
            return self.within(&[(package.to_path_buf(), home)], parts);
        }
        // what is configured above the file goes first, the nearest before the others, and the rest in the order it is written
        let mut added = self.path.added.clone();
        added.sort_by_key(|d| Reverse(file.starts_with(d).then(|| d.components().count())));
        let (top, _) = parts.split_first()?;
        if library(top) {
            let asked: Vec<PathBuf> = added.into_iter().chain(self.path.roots.iter().cloned()).collect();
            // the library's module goes before a folder that only shares its name, and before a file where the interpreter has it already
            let held = asked.iter().find(|d| self.module(d, top).is_some()).is_some_and(|d| !loaded(top, d));
            return held.then(|| self.on_path(asked, parts))?;
        }
        // the paths the file may be run with, of which the first that holds all of the name answers: its home with the places that
        // are on every path, those alone (a test runner loads a file by its path), each folder above it, what is configured
        let above: Vec<PathBuf> = self.above(file).map(Path::to_path_buf).collect();
        let own: Vec<PathBuf> = self.path.roots.iter().filter(|d| !above.contains(d)).chain(&self.path.installed).cloned().collect();
        let paths = [std::iter::once(home).chain(own.iter().cloned()).collect(), own].into_iter();
        let paths = paths.chain(above.into_iter().filter(|d| self.is_asked(d)).map(|d| vec![d])).chain([added]);
        paths.into_iter().find_map(|path| self.on_path(path, parts))
    }

    /// The module `parts` on the search path `path`, each of whose folders names are counted from.
    fn on_path(&self, path: Vec<PathBuf>, parts: &[&str]) -> Option<Named> {
        self.within(&path.into_iter().map(|d| (d.clone(), d)).collect::<Vec<_>>(), parts)
    }

    /// The folders of the search path `path` that answer `import` before the one that answers it with the file it names, `named`.
    pub(crate) fn before(&self, path: &[PathBuf], import: &Import, named: Option<&Named>) -> Vec<PathBuf> {
        let answers = path.iter().filter(|_| import.level == 0).filter_map(|d| self.on_path(vec![d.clone()], &parts(&import.name)));
        answers.take_while(|found| named.is_none_or(|named| found.file != named.file)).map(|found| found.from).collect()
    }

    /// The file that says `folder` is a package.
    fn package(&self, folder: &Path) -> Option<PathBuf> {
        MARKS.iter().map(|m| folder.join(m)).find(|f| self.files.contains(f))
    }

    /// The module `name` right in `folder`, a package or a file, and which of the two.
    fn module(&self, folder: &Path, name: &str) -> Option<(PathBuf, bool)> {
        let file = || ["py", "pyi"].into_iter().map(|e| folder.join(format!("{name}.{e}"))).find(|f| self.files.contains(f));
        self.package(&folder.join(name)).map(|f| (f, true)).or_else(|| Some((file()?, false)))
    }

    /// The module `parts` below the first of the folders `asked` that holds it, each with the folder its name is counted from.
    /// The first package or module of a name holds all of it; a folder that is neither is a portion of a package, beside those
    /// of its name in the other folders.
    fn within(&self, asked: &[(PathBuf, PathBuf)], parts: &[&str]) -> Option<Named> {
        let (first, rest) = parts.split_first()?;
        for (folder, from) in asked {
            match self.module(folder, first) {
                Some((file, _)) if rest.is_empty() => return Some(Named { file, from: from.clone() }),
                Some((_, true)) => return self.within(&[(folder.join(first), from.clone())], rest),
                Some((_, false)) => return None,
                None => {}
            }
        }
        let portions: Vec<(PathBuf, PathBuf)> =
            asked.iter().map(|(d, from)| (d.join(first), from.clone())).filter(|(d, _)| self.folders.contains(d)).collect();
        self.within(&portions, rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The import written as `import`: `..m` is two dots before `m`.
    fn import(written: &str) -> Import {
        let name = written.trim_start_matches('.');
        Import { level: (written.len() - name.len()) as u32, name: name.to_string(), of: name.to_string() }
    }

    /// The project at `/p` with `files`, `added` to its search path by its configuration and `kit` by its environment, beside its
    /// own roots, itself and `src`, and `read` for the files that import.
    fn folders(files: &[&str], added: &[&str], read: &[(&str, &[&str])]) -> Folders {
        let at = |p: &str| if p.is_empty() { PathBuf::from("/p") } else { Path::new("/p").join(p) };
        let path = SearchPath { added: added.iter().map(|d| at(d)).collect(), roots: vec![at(""), at("src")], installed: vec![at("kit")] };
        let read: Vec<(PathBuf, Vec<Import>)> =
            read.iter().map(|(f, imports)| (at(f), imports.iter().map(|i| import(i)).collect())).collect();
        Folders::new(at(""), files.iter().map(|f| at(f)).chain(read.iter().map(|(f, _)| f.clone())), path, &read, &library)
    }

    fn library(name: &str) -> bool {
        ["random", "sys"].contains(&name)
    }

    /// The file `written` names in `file`, where the libraries hold `random` and the interpreter `sys`.
    fn named(f: &Folders, file: &str, written: &str) -> Option<PathBuf> {
        let found = f.named(&Path::new("/p").join(file), &import(written), &library, &|n, _| n == "sys")?;
        Some(found.file.strip_prefix("/p").unwrap().to_path_buf())
    }

    /// The rule in its order: of whichever of the places hold a module of a name, the first in the order is the one it names.
    #[test]
    fn the_first_place_in_the_order_that_holds_a_name_is_what_it_names() {
        for (file, name, order) in [
            // a file in a package: its home, the project's own roots beside it, the root, what is configured
            ("src/pkg/run.py", "m", vec!["src", "kit", "", "extra", "one", "one/deep"]),
            ("one/pkg/run.py", "m", vec!["one", "src", "kit", "", "extra", "one/deep"]),
            // a script in a folder that is no package, which is its home, and others deeper than it
            ("one/run.py", "m", vec!["one", "src", "kit", "", "extra", "one/deep"]),
            ("one/deep/run.py", "m", vec!["one/deep", "src", "kit", "one", "", "extra"]),
            ("one/deep/er/run.py", "m", vec!["one/deep/er", "src", "kit", "one/deep", "one", "", "extra"]),
            // a file below a folder the environment names, which is on its path as on any other
            ("kit/deep/run.py", "m", vec!["kit/deep", "src", "kit", "", "extra", "one", "one/deep"]),
            ("kit/deep/er/run.py", "m", vec!["kit/deep/er", "src", "kit", "kit/deep", "", "extra", "one", "one/deep"]),
            // a notebook, whose home is its own folder, a package or not
            ("one/pkg/book.ipynb", "m", vec!["one/pkg", "src", "kit", "one", "", "extra", "one/deep"]),
            // a library's name: what is configured, of which the folders above the file go first and the nearest of them before the
            // others, and the project's own roots; and no other folder, the home no more than one above it
            ("one/pkg/run.py", "random", vec!["one", "extra", "one/deep", "", "src"]),
            ("one/pkg/book.ipynb", "random", vec!["one", "extra", "one/deep", "", "src"]),
            ("one/deep/er/run.py", "random", vec!["one/deep", "one", "extra", "", "src"]),
            ("kit/deep/er/run.py", "random", vec!["extra", "one", "one/deep", "", "src"]),
            // the interpreter has it before any folder is asked
            ("one/pkg/run.py", "sys", vec![]),
        ] {
            let places = ["", "one", "one/pkg", "one/deep", "one/deep/er", "src", "src/pkg", "kit", "kit/deep", "kit/deep/er", "extra"];
            for present in 0..1 << places.len() {
                let held: Vec<String> = (0..places.len())
                    .filter(|i| present >> i & 1 == 1)
                    .map(|i| if places[i].is_empty() { format!("{name}.py") } else { format!("{}/{name}.py", places[i]) })
                    .collect();
                let mut files: Vec<&str> = held.iter().map(String::as_str).collect();
                files.extend([file, "__init__.py", "one/pkg/__init__.py", "src/pkg/__init__.py"]);
                let f = folders(&files, &["extra", "one", "one/deep"], &[]);
                let first = order.iter().map(|d| Path::new(d).join(format!("{name}.py"))).find(|m| files.iter().any(|f| Path::new(f) == m));
                assert_eq!(named(&f, file, name), first, "{name} in {file}, with {held:?}");
            }
        }
    }

    /// Whether a folder is a package is a fact about the folder: each way the project says it gives every file in the folder the
    /// same home, whichever file says it, and a folder of which nothing says it is none.
    #[test]
    fn a_folder_is_a_package_whichever_way_the_project_says_it() {
        let files = ["one/shop/cart.py", "one/shop/deep/a.py", "one/main.py", "two/main.py"];
        let home = |marks: &[&str], read: &[(&str, &[&str])], file: &str| {
            let f = folders(&files.iter().chain(marks).copied().collect::<Vec<_>>(), &["one"], read);
            f.home(&Path::new("/p").join(file)).strip_prefix("/p").unwrap().to_path_buf()
        };
        let by_a_file = home(&["one/shop/__init__.py"], &[], "one/shop/cart.py");
        assert_eq!(by_a_file, Path::new("one"));
        for (marks, read) in [
            (vec!["one/shop/__init__.pyi"], vec![]),
            (vec![], vec![("one/shop/cart.py", &[".rows"][..])]),
            (vec![], vec![("one/shop/deep/a.py", &["..cart"][..])]),
            (vec![], vec![("one/main.py", &["shop", "shop.cart"][..])]),
            (vec![], vec![("two/main.py", &["shop.cart"][..])]),
            (vec![], vec![("one/shop/cart.py", &["shop.deep.a"][..])]),
            // also where a module of the folder has the folder's name
            (vec!["one/shop/shop.py"], vec![("one/shop/shop.py", &["shop.cart"][..])]),
        ] {
            assert_eq!(home(&marks, &read, "one/shop/cart.py"), by_a_file, "{marks:?} {read:?}");
        }
        for read in [vec![], vec![("one/shop/book.ipynb", &[".cart"][..])], vec![("one/main.py", &["shop.nothing"][..])]] {
            assert_eq!(home(&[], &read, "one/shop/cart.py"), Path::new("one/shop"), "{read:?}");
        }
        // a name of a library is no name of a folder that only shares it
        assert_eq!(home(&["one/random/a.py"], &[("one/main.py", &["random.a"])], "one/random/a.py"), Path::new("one/random"));
    }

    /// A relative import is settled by the folder the file stands in, and the first package or module of a name holds all of it.
    #[test]
    fn a_name_below_a_package_is_asked_of_that_package_alone() {
        let f = folders(&["one/m.py", "one/pkg/__init__.py", "one/pkg/a.py", "one/pkg/m.py", "two/pkg/only.py"], &["one", "two"], &[]);
        for (written, expected) in [
            (".m", Some("one/pkg/m.py")),
            (".", Some("one/pkg/__init__.py")),
            ("..m", Some("one/m.py")),
            ("pkg.m", Some("one/pkg/m.py")),
            ("pkg.only", None),
            ("m.more", None),
            ("nowhere", None),
        ] {
            assert_eq!(named(&f, "one/pkg/a.py", written).as_deref(), expected.map(Path::new), "{written}");
        }
    }

    /// A path answers a name only where it holds all of it: a module or a package of its first part, on a path that does not hold
    /// the rest, is passed over for the next path the file may be run with, as no run of the file with that path finds the name.
    #[test]
    fn a_path_answers_where_it_holds_the_whole_name() {
        for before in ["one/tests/shop.py", "one/tests/shop/__init__.py", "one/tests/shop/other.py", "one/tests/deep/shop.py"] {
            let f = folders(&["one/shop/__init__.py", "one/shop/cart.py", "one/tests/deep/run.py", before], &[], &[]);
            assert_eq!(named(&f, "one/tests/deep/run.py", "shop.cart").as_deref(), Some(Path::new("one/shop/cart.py")), "{before}");
        }
    }

    /// The packages on the way to a module are those it was found in, and what is taken from a package is that package's, also
    /// where a folder nearer by, or one after it, has a package of that name.
    #[test]
    fn a_name_is_one_package_through_its_statement() {
        let files = ["one/shop/__init__.py", "one/shop/rows/__init__.py", "one/shop/rows/cart.py", "one/tests/shop/__init__.py"];
        let f = folders(&[&files[..], &["one/tests/run.py", "shop/__init__.py", "shop/pay.py"]].concat(), &[], &[]);
        let import = |name: &str, of: &str| Import { level: 0, name: name.to_string(), of: of.to_string() };
        for (import, expected) in [
            (import("shop.rows.cart", "shop.rows.cart"), Some(files[2])),
            (import("shop.rows", "shop.rows.cart"), Some(files[1])),
            (import("shop", "shop.rows.cart"), Some(files[0])),
            (import("shop.rows.cart", "shop.rows"), Some(files[2])),
            (import("shop", "shop"), Some(files[3])),
            // the root's `shop` has a `pay`, and `from shop import pay` asks the `shop` beside the script
            (import("shop.pay", "shop"), None),
            (import("shop.pay", "shop.pay"), Some("shop/pay.py")),
        ] {
            let found = f.named(Path::new("/p/one/tests/run.py"), &import, &library, &|_, _| false).map(|n| n.file);
            assert_eq!(found, expected.map(|e| Path::new("/p").join(e)), "{import:?}");
        }
    }

    /// On one path, a folder without an `__init__.py` is a portion of a package, beside those of its name in the other folders,
    /// and a package of that name anywhere on it goes before the portions.
    #[test]
    fn portions_of_one_name_are_one_package() {
        let open = folders(&["three/run.py", "one/open/a.py", "two/open/b.py"], &["one", "two"], &[]);
        assert_eq!(named(&open, "three/run.py", "open.a").as_deref(), Some(Path::new("one/open/a.py")));
        assert_eq!(named(&open, "three/run.py", "open.b").as_deref(), Some(Path::new("two/open/b.py")));
        let closed = folders(&["three/run.py", "one/open/a.py", "two/open/__init__.py", "two/open/b.py"], &["one", "two"], &[]);
        assert_eq!(named(&closed, "three/run.py", "open.a"), None);
        assert_eq!(named(&closed, "three/run.py", "open.b").as_deref(), Some(Path::new("two/open/b.py")));
    }

    /// What the files of `read` find in the folders that code puts on the path, `put`, each beside the file that puts it there: the
    /// file, the name and the file it names. Beside them the project has `files`, and a library `google.cloud`.
    fn added(files: &[&str], read: &[(&str, &[&str])], put: &[(&str, &str)]) -> BTreeSet<[String; 3]> {
        let at = |p: &str| Path::new("/p").join(p);
        let library = |name: &str| library(name) || name == "google.cloud";
        let f = folders(files, &[], read);
        let named = |file: &str, name: &str| (import(name), f.named(&at(file), &import(name), &library, &|_, _| false));
        let read: Vec<(PathBuf, Vec<(Import, Option<Named>)>)> =
            read.iter().map(|(file, names)| (at(file), names.iter().map(|name| named(file, name)).collect())).collect();
        let of: Vec<_> = read.iter().map(|(file, names)| (file.as_path(), &names[..], HashSet::new())).collect();
        let put: Vec<(PathBuf, PathBuf)> = put.iter().map(|(file, folder)| (at(file), at(folder))).collect();
        let shown = |p: &Path| p.strip_prefix("/p").unwrap().to_string_lossy().replace('\\', "/");
        let found = f.put(&of, &put, &library, &|_, _| true);
        found.into_iter().map(|(f, i, n)| [shown(of[f].0), of[f].1[i].0.name.clone(), shown(&n.file)]).collect()
    }

    /// The folders code puts on the path give each file the same names in whatever order the files are read: a folder brings a file
    /// into the program, that file puts another there, and so on.
    #[test]
    fn what_the_code_adds_is_the_same_in_whatever_order_it_is_reached() {
        let mut read: Vec<(&str, &[&str])> = vec![
            ("one/run.py", &["second", "third"]),
            ("two/second.py", &["third"]),
            ("three/third.py", &["fourth", "two"]),
            ("four/fourth.py", &[]),
        ];
        let put = [("one/run.py", "two"), ("two/second.py", "three"), ("three/third.py", "four")];
        let expected = [
            ["one/run.py", "second", "two/second.py"],
            ["one/run.py", "third", "three/third.py"],
            ["two/second.py", "third", "three/third.py"],
            ["three/third.py", "fourth", "four/fourth.py"],
        ];
        for _ in 0..read.len() {
            read.rotate_left(1);
            let back: Vec<(&str, &[&str])> = read.iter().rev().copied().collect();
            for read in [&read, &back] {
                assert_eq!(added(&[], read, &put), expected.map(|found| found.map(str::to_string)).into(), "{read:?}");
            }
        }
    }

    /// A folder code puts on the path is asked for nothing by a first name by which the file finds something without it: the package
    /// or the module that a name is below, or, of a library, a portion of it.
    #[test]
    fn a_name_of_which_the_file_has_a_part_is_asked_of_no_added_folder() {
        for (nearer, name, is_asked) in [
            ("one/shop/__init__.py", "shop.pay", false),
            ("shop/__init__.py", "shop.pay", false),
            ("one/shop.py", "shop.pay", false),
            ("one/shop/cart.py", "shop.pay", true),
            ("one/aside.py", "shop.pay", true),
            ("one/aside.py", "google.cloud", false),
            ("one/aside.py", "random", false),
        ] {
            let to = format!("two/{}.py", name.replace('.', "/"));
            let found = added(&[nearer, &to], &[("one/run.py", &[name.split('.').next().unwrap(), name])], &[("one/run.py", "two")]);
            assert_eq!(found, is_asked.then(|| ["one/run.py".to_string(), name.to_string(), to]).into_iter().collect(), "{nearer} {name}");
        }
    }

    /// What a package's `__init__.py` puts on the path is there for each module of the package and below it, also for one that takes
    /// nothing from it, and for a file that imports one. A notebook runs in no package.
    #[test]
    fn a_folder_a_package_adds_is_there_for_what_stands_in_it() {
        for package in ["pkg/__init__.py", "pkg/deep/__init__.py"] {
            let read: &[(&str, &[&str])] = &[
                ("pkg/__init__.py", &[]),
                ("pkg/deep/__init__.py", &[]),
                ("pkg/deep/job.py", &["tool"]),
                ("pkg/deep/look.ipynb", &["tool"]),
                ("one/run.py", &["pkg", "pkg.deep", "tool"]),
                ("one/aside.py", &["tool"]),
            ];
            let found = added(&["two/tool.py"], read, &[(package, "two")]);
            let those = ["pkg/deep/job.py", "one/run.py"].map(|file| [file, "tool", "two/tool.py"].map(str::to_string));
            assert_eq!(found, those.into(), "{package}");
        }
    }

    /// A module gives the names its code binds at its own level, by whatever statement; of one that may bind any, no name is said to
    /// be missing.
    #[test]
    fn a_module_gives_the_names_its_code_binds() {
        let of = |code: &str| gives(ruff_python_parser::parse_module(code).expect("the code parses").suite());
        for code in [
            "def load(): ...",
            "async def load(): ...",
            "class load: ...",
            "load = 1",
            "load: int = 1",
            "with open('x') as load: ...",
            "for load in []: ...",
            "import load",
            "import load.part",
            "import part as load",
            "from part import load",
            "from part import name as load",
            "try:\n    import x\nexcept ImportError:\n    load = None",
            "if name:\n    def load(): ...",
            "def name():\n    global load\n    load = 1",
        ] {
            assert!(of(code).is_some_and(|names| names.contains("load")), "{code}");
        }
        for code in [
            "",
            "'load'",
            "# load",
            "from load import name",
            "import part.load",
            "import load as name",
            "name.load = 1",
            "print(load)",
            "def name(load): ...",
            "def name():\n    load = 1",
            "def name():\n    from part import load",
            "def name():\n    def load(): ...",
            "class name:\n    load = 1",
            "class name:\n    def __getattr__(self, name): ...",
        ] {
            assert!(of(code).is_some_and(|names| !names.contains("load")), "{code}");
        }
        for code in
            ["from part import *", "def __getattr__(name): ...", "globals()['load'] = 1", "def name():\n    globals().update(load=1)"]
        {
            assert_eq!(of(code), None, "{code}");
        }
    }
}
