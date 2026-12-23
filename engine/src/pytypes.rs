//! Python's types, as ty sees them: where a call goes, and what a value is.
//!
//! Atlas reads a Python project's structure with tree-sitter and asks ty, Astral's type
//! checker, for its types. ty reads the project with the project's own environment: the one its
//! `[tool.ty.environment]` names, else its `.venv`, never what is active in the shell Atlas runs
//! in. The two trees meet at an expression's byte range in its file.
//!
//! Where ty says a type is unknown, so does Atlas: a function without a return annotation
//! gives back `Unknown`, and nothing is guessed behind it.
//!
//! What ty says of a file is first written down as where each answer lies (a file and an offset,
//! and the module ty resolves the file to), and named once it is known which files Atlas reads:
//! one of them by its name there, any other as a library's module. What ty says of an installed
//! library's file is the same for every project read in the same environment, and is kept
//! (`cache`), by the file's bytes and by everything ty finds its imports in.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};

use serde::{Deserialize, Serialize};

use ruff_db::diagnostic::{Diagnostic, Severity, UnifiedFile};
use ruff_db::files::{system_path_to_file, File, FilePath, FileRange, FileRootKind, Files};
use ruff_db::parsed::parsed_module;
use ruff_db::system::walk_directory::WalkDirectoryBuilder;
use ruff_db::system::{
    DirectoryEntry, FileType, Metadata, OsSystem, System, SystemPath, SystemPathBuf, SystemVirtualPath, WhichResult, WritableSystem,
};
use ruff_db::vendored::VendoredFileSystem;
use ruff_db::Db as SourceDb;
use ruff_notebook::{Notebook, NotebookError};
use ruff_python_ast::token::TokenKind;
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{self as ast, AnyNodeRef, PySourceType, PythonVersion};
use ruff_text_size::{Ranged, TextRange};
use ty_module_resolver::{
    file_to_module, resolve_module, resolve_module_confident, Db as ModuleResolverDb, FallibleStrategy, ImportingFile, ModuleName,
    ResolverEnvironment, SearchPathSettings, SearchPaths,
};
use ty_python_core::platform::PythonPlatform;
use ty_python_core::program::{Program, ProgramSettings};
use ty_python_core::{Db as PythonCoreDb, ProgramFile};
use ty_python_semantic::dependency::DependencyMetadata;
use ty_python_semantic::lint::{LintRegistry, LintSource, RuleSelection};
use ty_python_semantic::types::{Type, TypeDefinition, TypeDetail};
use ty_python_semantic::{
    check_file_unwrap, default_lint_registry, definitions_for_attribute, definitions_for_name, AnalysisSettings, Db, HasType,
    ImportAliasResolution, PythonEnvironment, PythonVersionSource, PythonVersionWithSource, SemanticModel, SysPrefixPathOrigin,
};

use crate::cache::{Cache, Check, Imports};
use crate::environment::Environment;
use crate::python::imports::{Folders, Import, Named};
use crate::repo::Repo;

/// Where a definition lives: in the project, at its name, or in a library's module.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// A file Atlas reads, and the byte offset of the definition's name.
    Here { file: String, at: usize },
    /// The module a library defines it in: `neo4j._sync.work.session`, `pathlib`, `builtins`.
    Lib(String),
}

/// How a call reaches its target.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum By {
    /// A function or a method is called.
    Call,
    /// A class is called: a value is made.
    Construct,
    /// An instance is called: its class's `__call__`.
    Instance,
    /// An instance is called, and a library class it descends from runs one of its methods: torch's
    /// `Module` runs `forward` (`knowledge::PYTHON_CALL_RUNS`). The target is that method.
    Runs,
    /// What the called name is defined as, when its type is neither of the above (a decorated
    /// function, a union of methods).
    Name,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Callee {
    pub target: Target,
    pub by: By,
}

/// What a parameter of a library function is handed, as its type says: a path, a file to read
/// from (`SupportsRead`), one to write to (`SupportsWrite`), an open file.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FileArg {
    Path,
    Reads,
    Writes,
    Open,
}

/// A parameter of a library function: its name, and what it is handed when that is a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub name: String,
    pub file: Option<FileArg>,
}

/// What a parameter typed as the class `class`, which ty finds in the module `module`, is handed:
/// a path where the class is a path library's (`knowledge::PYTHON_PATH_CLASSES`), a file where it
/// is one of the file classes (`knowledge::PYTHON_FILE_CLASSES`).
fn file_of(module: &str, class: &str) -> Option<FileArg> {
    let within = |lib: &str| module == lib || module.strip_prefix(lib).is_some_and(|r| r.starts_with('.'));
    if crate::knowledge::PYTHON_PATH_CLASSES.iter().any(|(lib, c)| *c == class && within(lib)) {
        return Some(FileArg::Path);
    }
    crate::knowledge::PYTHON_FILE_CLASSES.iter().find(|(lib, c, _)| *c == class && within(lib)).map(|(_, _, k)| *k)
}

/// A value's type: as ty writes it, the classes it names (`list[Node]` names `list` and
/// `Node`) with each class's own name, whether the value is a class itself rather than an
/// instance, and whether it is code (a function, a method, a module) rather than data.
#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    pub shown: String,
    pub classes: Vec<Target>,
    pub names: Vec<String>,
    pub is_class: bool,
    pub is_code: bool,
}

impl Value {
    /// Whether the value is an open file, a door to the file it was opened at: of one of the file
    /// classes (`knowledge::PYTHON_FILE_CLASSES`), as ty finds the class in its library.
    pub fn open_file(&self) -> bool {
        self.classes.iter().zip(&self.names).any(|(t, n)| match t {
            Target::Lib(m) => matches!(file_of(m, n), Some(FileArg::Open | FileArg::Reads | FileArg::Writes)),
            Target::Here { .. } => false,
        })
    }
}

/// The classes a type is, as written: through the containers that hold values (`tuple`,
/// `list`, `dict`, a union) to each value's own class, but not into a class's own parameters
/// (`ndarray[tuple[int], dtype[float64]]` is an `ndarray`), nor into a pair a collection holds,
/// which is of a type the code does not name (`list[tuple[date, float]]` holds no `date`), nor into
/// a map's keys (`dict[Mode, Plan]` holds Plans by their Mode).
pub fn outer_classes(label: &str) -> Vec<String> {
    classes_within(label, false)
}

/// What follows the first parameter of a generic's parameters: `Plan` of `Mode, Plan`.
fn past_first(params: &str) -> &str {
    let mut depth = 0;
    for (i, c) in params.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            ',' if depth == 0 => return &params[i + 1..],
            _ => {}
        }
    }
    ""
}

fn classes_within(label: &str, in_collection: bool) -> Vec<String> {
    // split at depth 0 on `,` and `|`
    fn parts(s: &str) -> Vec<&str> {
        let (mut out, mut depth, mut start) = (vec![], 0, 0);
        for (i, c) in s.char_indices() {
            match c {
                '[' => depth += 1,
                ']' => depth -= 1,
                ',' | '|' if depth == 0 => {
                    out.push(s[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        out.push(s[start..].trim());
        out
    }
    let mut out = vec![];
    for p in parts(label) {
        let (head, inner) = match p.find('[') {
            Some(i) if p.ends_with(']') => (&p[..i], Some(&p[i + 1..p.len() - 1])),
            _ => (p, None),
        };
        let pair = crate::knowledge::PYTHON_TUPLES.contains(&head) && inner.is_some_and(|i| !i.trim_end().ends_with("..."));
        match inner {
            Some(_) if pair && in_collection => {}
            Some(inner) if crate::knowledge::PYTHON_ALTERNATIVES.contains(&head) => out.extend(classes_within(inner, in_collection)),
            Some(inner) if crate::knowledge::PYTHON_HOLDERS.contains(&head) => {
                // a map holds its values by its keys, its first parameter: a key is no value it holds
                let inner = if crate::knowledge::PYTHON_MAPS.contains(&head) { past_first(inner) } else { inner };
                out.extend(classes_within(inner, crate::knowledge::python_collection(head) || (in_collection && !pair)))
            }
            _ if !head.is_empty() && head != "..." => out.push(head.to_string()),
            _ => {}
        }
    }
    out
}

/// What ty says about one file, by byte range.
#[derive(Default, Debug)]
pub struct Facts {
    callees: HashMap<(usize, usize), Vec<Callee>>,
    values: HashMap<(usize, usize), Value>,
    defs: HashMap<(usize, usize), Target>,
    signatures: HashMap<(usize, usize), Vec<Param>>,
    keeps: HashMap<usize, bool>,
    breaks: HashMap<usize, Target>,
    arrows: HashSet<(usize, usize)>,
    runs_by_name: HashSet<(usize, usize)>,
    called: HashMap<(usize, usize), Value>,
    lineage: HashMap<usize, Vec<Line>>,
}

/// A class along the bases of a class of the file, as ty finds it (`Facts::lineage`): where it is defined (a file Atlas
/// reads, or a library's module), its name, and its bases in the order it writes them, each by its place in the same
/// lineage where ty knows it, and whether its own body defines `__call__`: ty reads the body of a class it finds, read
/// by Atlas or not.
#[derive(Clone, Debug)]
pub struct Line {
    pub class: Target,
    pub name: String,
    pub bases: Vec<Option<usize>>,
    pub calls: bool,
}

impl Facts {
    /// What a call of the value built by calling the expression at `range` gives, where that value is an arrow
    /// (`builds_arrow`): the return annotation of the method its call runs (`Tensor` of `Linear.forward`), where it is a
    /// class.
    pub fn gives_when_called(&self, range: (usize, usize)) -> Option<&Value> {
        self.called.get(&range)
    }

    /// Whether calling the expression at `range` builds a value that, called, runs a method a library class says
    /// (`knowledge::PYTHON_CALL_RUNS`): `nn.Linear` of `nn.Linear(4, 8)`.
    pub fn builds_arrow(&self, range: (usize, usize)) -> bool {
        self.arrows.contains(&range)
    }

    /// Whether the expression at `range` names, on a value of a library's class, the method its library runs when the
    /// value is called (`self.linear.forward` with `self.linear: nn.Linear`): a call of it is a call of the value.
    pub fn runs_by_name(&self, range: (usize, usize)) -> bool {
        self.runs_by_name.contains(&range)
    }

    /// The class whose name is written at `at` and its ancestors, as ty finds them through every file they are defined in,
    /// read or not: the class first. Kept for a class whose bases lie in another file.
    pub fn lineage(&self, at: usize) -> &[Line] {
        self.lineage.get(&at).map_or(&[], Vec::as_slice)
    }

    /// Where a call to the expression at `range` goes.
    pub fn callees(&self, range: (usize, usize)) -> &[Callee] {
        self.callees.get(&range).map_or(&[], Vec::as_slice)
    }

    /// The type of the expression at `range`, when ty knows it.
    pub fn value(&self, range: (usize, usize)) -> Option<&Value> {
        self.values.get(&range)
    }

    /// The parameters of the library function the expression at `range` calls.
    pub fn signature(&self, range: (usize, usize)) -> Option<&[Param]> {
        self.signatures.get(&range).map(Vec::as_slice)
    }

    /// Where the name or attribute at `range` is defined, as a reader's goto-definition finds it.
    pub fn def(&self, range: (usize, usize)) -> Option<&Target> {
        self.defs.get(&range)
    }

    /// For the method whose name is written at `at`, when it overrides one of a class of the
    /// project's own: whether it keeps the promise of each method it overrides, as ty's check of an
    /// override decides it.
    pub fn keeps(&self, at: usize) -> Option<bool> {
        self.keeps.get(&at).copied()
    }

    /// For the method whose name is written at `at`, when it does not keep its promise: the method
    /// whose promise ty finds it breaks, where a file Atlas reads defines it.
    pub fn breaks(&self, at: usize) -> Option<&Target> {
        self.breaks.get(&at)
    }
}

/// ty's answers for a project's files.
#[derive(Default, Debug)]
pub struct Types {
    files: HashMap<String, Facts>,
    /// The file each import of a file names, by the dotted name it is written with (`imports::Folders::named`).
    imports: HashMap<String, HashMap<String, String>>,
    /// Whether an environment with libraries was found.
    pub environment: bool,
    /// The library modules the files' calls go into: each module's name and its file.
    pub libs: Vec<(String, PathBuf)>,
}

impl Types {
    /// The facts for one file, by the path Atlas knows it by.
    pub fn of(&self, file: &str) -> Option<&Facts> {
        self.files.get(file)
    }

    /// The file of the project the import of `name` in `file` names, by the paths Atlas knows them by.
    pub fn import(&self, file: &str, name: &str) -> Option<&str> {
        self.imports.get(file)?.get(name).map(String::as_str)
    }

    /// Ask ty about `files`, read as part of the project at `at`, a directory of the reading
    /// `repo`. A file is named by the path Atlas knows it by; a notebook's positions are in its
    /// cells joined as ruff joins them.
    pub fn read(repo: &Repo, at: &Path, files: &[(String, PathBuf)]) -> Types {
        Ty::new(repo, at, files, None).map(|ty| ty.read(files, files)).unwrap_or_default()
    }
}

/// Where a definition lies as ty finds it, before it is known which files Atlas reads: its file
/// on disk (by its key, and by ty's path for it), the byte offset of its name, and the module ty
/// resolves its file to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Place {
    key: Option<String>,
    path: Option<PathBuf>,
    at: usize,
    module: Option<String>,
}

/// What a call reaches as ty sees it: by the type of what is called, and where that may lead
/// nowhere Atlas names, by where the called name is defined and by the class of the instance.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Reached {
    typed: Option<(Place, By)>,
    named: Vec<Place>,
    instance: Option<Place>,
    /// The method a library class runs when the instance is called (`By::Runs`).
    #[serde(default)]
    runs: Option<Place>,
    /// A class is called, and an instance of it, called, runs a method a library class it descends from says
    /// (`knowledge::PYTHON_CALL_RUNS`): the value the call makes is an arrow.
    #[serde(default)]
    arrow: bool,
    /// The method a library class runs when its instance is called, called by its name on such an instance
    /// (`self.linear.forward(x)`): the same call as calling the instance.
    #[serde(default)]
    runs_by_name: bool,
    /// Each `__call__` a call of the instance runs, along its class's bases: the first one a class defines, and after it
    /// each the one before hands on to (`super().__call__(..)`). The code the call goes into, read with it, whichever way
    /// the graph then finds it.
    #[serde(default)]
    calls: Vec<Place>,
}

impl Reached {
    fn places(&self) -> impl Iterator<Item = &Place> {
        self.typed.iter().map(|(p, _)| p).chain(&self.named).chain(&self.instance).chain(&self.runs).chain(&self.calls)
    }
}

/// A class with its bases as ty finds them (`Facts::lineage`): where its name is written, its name, and each of its bases
/// in the order the class writes them, by its place in the same lineage where ty knows it.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Ancestor {
    at: Place,
    name: String,
    bases: Vec<Option<usize>>,
    /// Its own body defines `__call__`.
    #[serde(default)]
    calls: bool,
}

/// A value's type as ty writes it, with the classes of the values it holds and where each is
/// defined.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Shown {
    shown: String,
    classes: Vec<(Place, String)>,
    is_class: bool,
    is_code: bool,
}

/// What ty says of one file, in the order it says it, before it is known which files Atlas reads.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Said {
    /// What each call reaches, with the parameters of the library function it may call, and what
    /// each function handed to a call reaches.
    calls: Vec<((usize, usize), Reached, Option<Vec<Param>>)>,
    values: Vec<((usize, usize), Shown)>,
    defs: Vec<((usize, usize), Place)>,
    /// What a call of the arrow a call builds gives, by the range of what that call calls (`Facts::gives_when_called`).
    #[serde(default)]
    called: Vec<((usize, usize), Shown)>,
    /// Each class whose bases lie in another file, by where its name is written: the class and its ancestors as ty finds
    /// them, the class first (`Facts::lineage`).
    #[serde(default)]
    lineage: Vec<(usize, Vec<Ancestor>)>,
}

impl Said {
    fn places(&self) -> impl Iterator<Item = &Place> {
        let calls = self.calls.iter().flat_map(|(_, r, _)| r.places());
        let values = self.values.iter().chain(&self.called).flat_map(|(_, v)| v.classes.iter().map(|(p, _)| p));
        let lineage = self.lineage.iter().flat_map(|(_, l)| l.iter().map(|a| &a.at));
        calls.chain(values).chain(self.defs.iter().map(|(_, p)| p)).chain(lineage)
    }
}

/// The files Atlas reads, by their keys, with the name Atlas knows each by: what ty said is named
/// by them. The library files calls go into are noted with their modules' names.
struct Here<'a> {
    names: &'a HashMap<String, String>,
    libs: RefCell<BTreeMap<PathBuf, String>>,
}

impl Here<'_> {
    /// Where a place lies: a file Atlas reads, or a library's module.
    fn target(&self, p: &Place) -> Option<Target> {
        match p.key.as_ref().and_then(|k| self.names.get(k)) {
            Some(name) => Some(Target::Here { file: name.clone(), at: p.at }),
            None => p.module.clone().map(Target::Lib),
        }
    }

    /// Where a call goes, noting the library file it goes into.
    fn called(&self, p: &Place) -> Option<Target> {
        let target = self.target(p)?;
        if let (Target::Lib(module), Some(path)) = (&target, &p.path) {
            self.libs.borrow_mut().insert(path.clone(), module.clone());
        }
        Some(target)
    }

    /// Where calling goes: by the type of what is called when that is a function or a class,
    /// for an instance whose library class runs one of its methods to that method, else by where
    /// its name is defined, and for an instance also by its class.
    fn callees(&self, r: &Reached) -> Vec<Callee> {
        // the `__call__` the instance's call goes into is read with the call, as code the call reaches
        for p in &r.calls {
            self.called(p);
        }
        if let Some(target) = r.runs.as_ref().and_then(|p| self.called(p)) {
            return vec![Callee { target, by: By::Runs }];
        }
        if let Some((p, by)) = &r.typed {
            if let Some(target) = self.called(p) {
                return vec![Callee { target, by: *by }];
            }
        }
        let mut out: Vec<Callee> = r.named.iter().filter_map(|p| self.called(p)).map(|target| Callee { target, by: By::Name }).collect();
        out.extend(r.instance.as_ref().and_then(|p| self.called(p)).map(|target| Callee { target, by: By::Instance }));
        out.dedup();
        out
    }

    /// What ty said of a file, named. A library function's parameters are kept where a call
    /// goes into a library's module.
    fn facts(&self, said: &Said) -> Facts {
        let mut f = Facts::default();
        for (range, reached, signature) in &said.calls {
            let callees = self.callees(reached);
            if let Some(sig) = signature.as_ref().filter(|_| callees.iter().any(|c| matches!(c.target, Target::Lib(_)))) {
                f.signatures.insert(*range, sig.clone());
            }
            if !callees.is_empty() {
                f.callees.insert(*range, callees);
            }
            if reached.arrow {
                f.arrows.insert(*range);
            }
            if reached.runs_by_name {
                f.runs_by_name.insert(*range);
            }
        }
        let value = |v: &Shown| {
            let (classes, names) = v.classes.iter().filter_map(|(p, n)| Some((self.target(p)?, n.clone()))).unzip();
            Value { shown: v.shown.clone(), classes, names, is_class: v.is_class, is_code: v.is_code }
        };
        for (range, v) in &said.values {
            f.values.insert(*range, value(v));
        }
        for (range, v) in &said.called {
            f.called.insert(*range, value(v));
        }
        for (range, p) in &said.defs {
            if let Some(t) = self.target(p) {
                f.defs.insert(*range, t);
            }
        }
        for (at, ancestors) in &said.lineage {
            let line: Option<Vec<Line>> = ancestors
                .iter()
                .map(|a| Some(Line { class: self.target(&a.at)?, name: a.name.clone(), bases: a.bases.clone(), calls: a.calls }))
                .collect();
            if let Some(line) = line {
                f.lineage.insert(*at, line);
            }
        }
        f
    }
}

/// ty over one project, asked more than once: what it has said of a file is kept from one
/// question to the next, and what it says of an installed library's file from one reading to
/// the next.
pub struct Ty {
    db: TyDb,
    environment: bool,
    /// The project's own files, by their keys.
    own: HashSet<String>,
    /// The file each import of an own file names, both by their keys, by the dotted name it is written with.
    imports: HashMap<String, HashMap<String, String>>,
    said: RefCell<HashMap<String, Arc<Said>>>,
    /// The files ty panicked on, by their keys: read untyped, and asked about no more.
    failed: RefCell<HashSet<String>>,
    keys: RefCell<HashMap<PathBuf, String>>,
    kept: Option<Kept>,
    /// Where the project's libraries are.
    pub env: Environment,
    /// The places ty looks for a module in, in its order, but the standard library: where a
    /// library's code is found by its name.
    pub places: Environment,
}

/// Where what ty says of an installed library's file is kept: under everything ty finds the
/// library's imports in, as it stands, and only for a file of the environment's own
/// distributions whose answers lie there too.
struct Kept {
    cache: Cache,
    setup: Setup,
    /// The setup's fingerprint, taken when a library's file is first asked about.
    environment: std::cell::OnceCell<String>,
    /// The site-packages directories, by their keys.
    installed: Vec<String>,
}

impl Kept {
    fn new(cache: &Cache, setup: Setup) -> Kept {
        let installed = setup.installed().iter().map(|d| key(d)).collect();
        Kept { cache: cache.clone(), setup, environment: std::cell::OnceCell::new(), installed }
    }

    /// Whether the file at `key` is an installed distribution's.
    fn holds(&self, key: &str) -> bool {
        self.installed.iter().any(|d| key.strip_prefix(d.as_str()).map_or(false, |rest| rest.starts_with('/')))
    }

    /// The key of what ty says of the file at `key`, by its bytes; none for a file no installed
    /// distribution holds.
    fn key(&self, key: &str) -> Option<String> {
        if !self.holds(key) {
            return None;
        }
        let bytes = self.setup.env.source(Path::new(key))?;
        let environment = self.environment.get_or_init(|| self.setup.fingerprint());
        Some(format!("{environment}\n{key}\n{}", crate::cache::digest(&bytes)))
    }

    fn get(&self, key: &str) -> Option<Said> {
        serde_json::from_slice(&self.cache.get(KEPT, key)?).ok()
    }

    /// Keep what ty said of a file, unless an answer lies outside the environment's distributions
    /// and the standard library, or in a file ty names otherwise than the file system resolves
    /// it: it would then depend on more than the key holds.
    fn put(&self, key: &str, said: &Said) {
        let inside =
            |p: &Place| p.key.as_ref().map_or(true, |k| self.holds(k) && p.path.as_deref().map_or(true, |path| keyed_as(path) == *k));
        if said.places().all(inside) {
            if let Ok(bytes) = serde_json::to_vec(said) {
                self.cache.put(KEPT, key, &bytes);
            }
        }
    }
}

/// The kind of entry what ty says of a library's file is kept as.
const KEPT: &str = "python-types";

impl Ty {
    /// ty over the project at `at`, a directory of the reading `repo`, whose own files are `own`;
    /// what it says of an installed library's file is kept in `cache`.
    pub fn new(repo: &Repo, at: &Path, own: &[(String, PathBuf)], cache: Option<&Cache>) -> Option<Ty> {
        let root = absolute(at)?;
        let (db, mut setup) = TyDb::new(repo, at, &root);
        let (environment, env) = (setup.environment, setup.env.clone());
        let places = Environment::new(setup.places().into_iter().filter(|(_, w)| *w != Whose::Standard).map(|(p, _)| p).collect());
        let own: Vec<SystemPathBuf> = asked(own).into_iter().map(|(p, _)| p).collect();
        let read = db.read_beside(repo, at, &setup.search, &own);
        // what ty says of a library's file it says by the search path it reads most files with
        setup.search.extra_paths = read.extra;
        let kept = cache.map(|c| Kept::new(c, setup));
        let own = own.iter().map(|p| key(p.as_std_path())).collect();
        let failed = RefCell::new(read.untyped);
        Some(Ty {
            db,
            environment,
            own,
            imports: read.imports,
            said: RefCell::default(),
            failed,
            keys: RefCell::default(),
            kept,
            env,
            places,
        })
    }

    /// Ask about `files`, with `project` the files Atlas reads: a call into one of them goes to
    /// its definition there, a call elsewhere into a library's module.
    pub fn read(&self, files: &[(String, PathBuf)], project: &[(String, PathBuf)]) -> Types {
        let names = keyed(project);
        let here = Here { names: &names, libs: RefCell::default() };
        let mut out = Types { files: HashMap::new(), imports: HashMap::new(), environment: self.environment, libs: vec![] };
        let mut classes = vec![];
        for (path, name) in asked(files) {
            if let Some(imports) = self.imports.get(&key(path.as_std_path())) {
                let named = imports.iter().filter_map(|(import, file)| Some((import.clone(), names.get(file)?.clone())));
                out.imports.insert(name.clone(), named.collect());
            }
            let Some(said) = self.said(&path) else { continue };
            out.files.insert(name.clone(), here.facts(&said));
            // a library read as code is not the project's to change: what it overrides is not asked
            if self.own.contains(&key(path.as_std_path())) {
                classes.extend(self.classes(&path, &name));
            }
        }
        let mut broken: HashMap<String, Option<Vec<Broken>>> = HashMap::new();
        for o in overrides(&classes, &names) {
            let path = classes.iter().find(|c| c.file == o.file).map(|c| &c.path);
            let checked = broken.entry(o.file.clone()).or_insert_with(|| path.map_or_else(|| Some(vec![]), |p| self.broken(p)));
            // a file ty's check fails on says nothing of the promises its methods keep
            let Some(found) = checked else { continue };
            let within = |r: &TextRange, at: usize| r.start().to_usize() <= at && at < r.end().to_usize();
            let here = found.iter().find(|b| within(&b.signature, o.at));
            // the method ty names as the one whose promise it breaks: the base whose signature it marks
            let base = here.and_then(|b| o.bases.iter().find(|(key, at, _)| b.bases.iter().any(|(k, r)| k == key && within(r, *at))));
            if let Some(f) = out.files.get_mut(&o.file) {
                f.keeps.insert(o.at, here.is_none());
                if let Some((_, at, file)) = base {
                    f.breaks.insert(o.at, Target::Here { file: file.clone(), at: *at });
                }
            }
        }
        out.libs = here.libs.into_inner().into_iter().map(|(path, module)| (module, path)).collect();
        out
    }

    /// The library modules the calls of `files` go into, each with its file, with `project` the
    /// files Atlas reads.
    pub fn libs(&self, files: &[(String, PathBuf)], project: &[(String, PathBuf)]) -> Vec<(String, PathBuf)> {
        let names = keyed(project);
        let here = Here { names: &names, libs: RefCell::default() };
        for (path, _) in asked(files) {
            if let Some(said) = self.said(&path) {
                here.facts(&said);
            }
        }
        here.libs.into_inner().into_iter().map(|(path, module)| (module, path)).collect()
    }

    /// What ty says of the file at `path`: asked once, or for an installed library's file kept
    /// from a reading before.
    fn said(&self, path: &SystemPathBuf) -> Option<Arc<Said>> {
        let k = key(path.as_std_path());
        if let Some(s) = self.said.borrow().get(&k) {
            return Some(s.clone());
        }
        if self.failed.borrow().contains(&k) {
            return None;
        }
        let file = self.db.file(path)?;
        let own = self.own.contains(&k);
        let kept = self.kept.as_ref().filter(|_| !own).and_then(|kept| Some((kept, kept.key(&k)?)));
        let said = match kept.as_ref().and_then(|(kept, entry)| kept.get(entry)) {
            Some(s) => s,
            None => {
                // a call into a file of the project's own is named there whichever files are read;
                // of a library's file only its own calls are, so what it says holds for any project
                let alone = HashSet::from([k.clone()]);
                let s = self.guarded(path, || self.ask(file, if own { &self.own } else { &alone }))?;
                if let Some((kept, entry)) = &kept {
                    kept.put(entry, &s);
                }
                s
            }
        };
        let s = Arc::new(said);
        self.said.borrow_mut().insert(k, s.clone());
        Some(s)
    }

    /// What `ask` gives, or none where ty panics while it answers for the file at `path`: the file
    /// is then read untyped, with a warning, and asked about no more, and the rest is read. ty's
    /// database stays whole: salsa releases each query the panic unwinds through, and a query asked
    /// again runs again.
    fn guarded<R>(&self, path: &SystemPathBuf, ask: impl FnOnce() -> R) -> Option<R> {
        match ruff_db::panic::catch_unwind(std::panic::AssertUnwindSafe(ask)) {
            Ok(r) => Some(r),
            Err(e) => {
                if self.failed.borrow_mut().insert(key(path.as_std_path())) {
                    eprintln!("ty failed on {path}, which is read without its types: {}", e.payload);
                }
                None
            }
        }
    }

    /// Walk a file and write down what ty says of it, with `certain` the files a call into which
    /// is surely named where it goes.
    fn ask(&self, file: File, certain: &HashSet<String>) -> Said {
        let db = &self.db;
        let pf = db.program_file(file);
        let model = SemanticModel::new(db, pf);
        let parsed = parsed_module(db, pf.python_file(db)).load(db);
        let mut reader = Reader { db, model: &model, certain, keys: &self.keys, said: Said::default() };
        reader.visit_body(parsed.suite());
        reader.said
    }

    /// The classes of the file at `path`, known by `name`, for what their methods override.
    fn classes(&self, path: &SystemPathBuf, name: &str) -> Vec<Class> {
        let db = &self.db;
        let Some(file) = db.file(path) else { return vec![] };
        let ask = || {
            let pf = db.program_file(file);
            let model = SemanticModel::new(db, pf);
            let parsed = parsed_module(db, pf.python_file(db)).load(db);
            let none = HashSet::new();
            let reader = Reader { db, model: &model, certain: &none, keys: &self.keys, said: Said::default() };
            let mut found = Classes { reader, file: name, path, key: key(path.as_std_path()), out: vec![] };
            found.visit_body(parsed.suite());
            found.out
        };
        self.guarded(path, ask).unwrap_or_default()
    }

    /// Where ty's check of the file at `path` finds a method that does not keep the promise of one
    /// it overrides. A `# type: ignore[...]` on the first or last line of its signature is the code
    /// saying it knows, whatever its codes, as the bare `# type: ignore` is: ty itself honours only
    /// the bare form and codes of its own (`ty:`). None where ty's check fails on the file: whether
    /// its methods keep their promises is then not known.
    fn broken(&self, path: &SystemPathBuf) -> Option<Vec<Broken>> {
        let db = &self.db;
        let Some(file) = db.file(path) else { return Some(vec![]) };
        let checked = self.guarded(path, || db.check_file(file))?;
        let found: Vec<Diagnostic> = checked.into_iter().filter(|d| d.id().is_lint_named(OVERRIDES)).collect();
        if found.is_empty() {
            return Some(vec![]);
        }
        let text = ruff_db::source::source_text(db, file);
        let parsed = parsed_module(db, db.program_file(file).python_file(db)).load(db);
        let ignores: Vec<usize> = parsed
            .tokens()
            .iter()
            .filter(|t| t.kind() == TokenKind::Comment && ignores_with_codes(&text[t.range()]))
            .map(|t| t.start().to_usize())
            .collect();
        let line = |at: usize| {
            let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
            (start, text[at..].find('\n').map_or(text.len(), |i| at + i))
        };
        let ignored = |r: TextRange| {
            [r.start().to_usize(), r.end().to_usize()].into_iter().map(line).any(|(a, b)| ignores.iter().any(|c| a <= *c && *c <= b))
        };
        let broken = found
            .iter()
            .filter_map(|d| {
                let signature = d.range().filter(|r| !ignored(*r))?;
                let bases = d
                    .secondary_annotations()
                    .filter_map(|a| {
                        let UnifiedFile::Ty(f) = a.get_span().file() else { return None };
                        Some((key(on_disk(f.path(db).as_system_path()?).as_std_path()), a.get_span().range()?))
                    })
                    .collect();
                Some(Broken { signature, bases })
            })
            .collect();
        Some(broken)
    }
}

/// A method ty finds breaking the promise of one it overrides: its signature, and the signatures
/// ty marks beside it, each by the key of its file; the method whose promise it breaks is among them.
struct Broken {
    signature: TextRange,
    bases: Vec<(String, TextRange)>,
}

/// Whether a comment holds a `type: ignore` with codes (`# type: ignore[override]`), alone or after
/// another comment on its line (`# noqa # type: ignore[override]`).
fn ignores_with_codes(comment: &str) -> bool {
    comment.split('#').any(|c| {
        c.trim().strip_prefix("type:").and_then(|c| c.trim_start().strip_prefix("ignore")).is_some_and(|c| c.trim_start().starts_with('['))
    })
}

/// The files of a list ty reads, by their paths on disk, with the names Atlas knows them by.
fn asked(list: &[(String, PathBuf)]) -> Vec<(SystemPathBuf, String)> {
    list.iter()
        .filter_map(|(name, path)| absolute(path).filter(|p| matches!(p.extension(), Some("py" | "ipynb"))).map(|p| (p, name.clone())))
        .collect()
}

/// The files of a list by their keys, with the names Atlas knows them by.
fn keyed(list: &[(String, PathBuf)]) -> HashMap<String, String> {
    asked(list).into_iter().map(|(p, name)| (key(p.as_std_path()), name)).collect()
}

/// The check of ty's that Atlas asks for: whether a method keeps the promise of each one it
/// overrides, along its class's method resolution order, and if not, the first whose promise it
/// breaks. It reads the whole promise, what the method takes and what it gives, and reads a
/// generic base as the subclass sees it: in `class Boekwinkel(Winkel[Boek])`, a `-> Versie[R]`
/// of `Winkel[R]` promises `Versie[Boek]`.
const OVERRIDES: &str = "invalid-method-override";

/// The checks ty runs: only the one Atlas asks for.
fn checks() -> RuleSelection {
    let mut rules = RuleSelection::default();
    if let Ok(lint) = default_lint_registry().get(OVERRIDES) {
        rules.enable(lint, Severity::Error, LintSource::Default);
    }
    rules
}

/// A class as ty sees it, for what its methods override: its file, where each of its bases is
/// defined, and each method by its name and where that name is written.
struct Class {
    file: String,
    path: SystemPathBuf,
    key: String,
    at: usize,
    bases: Vec<Place>,
    methods: Vec<(String, usize)>,
}

/// A method that overrides one of a class read with it: its file, where its name is written, and
/// each method of its class's ancestors it overrides, by the key of its file, where its name is
/// written and the name Atlas knows the file by. ty holds it to every one of them.
struct Override {
    file: String,
    at: usize,
    bases: Vec<(String, usize, String)>,
}

/// Each method that overrides one of a class read with it.
fn overrides(classes: &[Class], here: &HashMap<String, String>) -> Vec<Override> {
    let by_place: HashMap<(&str, usize), &Class> = classes.iter().map(|c| ((c.key.as_str(), c.at), c)).collect();
    // the bases a class is read with: those defined in a file Atlas reads
    let bases = |c: &Class| -> Vec<(String, usize)> {
        c.bases.iter().filter_map(|p| Some((p.key.clone().filter(|k| here.contains_key(k))?, p.at))).collect()
    };
    let mut out = vec![];
    for c in classes {
        for (name, at) in &c.methods {
            let mut seen = HashSet::new();
            let mut queue: VecDeque<(String, usize)> = bases(c).into();
            let mut overridden = vec![];
            while let Some(b) = queue.pop_front() {
                let Some(base) = by_place.get(&(b.0.as_str(), b.1)).copied() else { continue };
                if !seen.insert(b) {
                    continue;
                }
                for (_, m) in base.methods.iter().filter(|(n, _)| n == name) {
                    overridden.push((base.key.clone(), *m, base.file.clone()));
                }
                queue.extend(bases(base));
            }
            if !overridden.is_empty() {
                out.push(Override { file: c.file.clone(), at: *at, bases: overridden });
            }
        }
    }
    out
}

/// A file as one key whatever way its path is written: resolved, and on Windows without the
/// verbatim prefix (`\\?\`) and in one case, as the file system compares it.
fn key(p: &Path) -> String {
    keyed_as(&Repo::real(p))
}

/// A path as a key, as it is written: the key of a path the file system resolves to itself.
fn keyed_as(p: &Path) -> String {
    crate::repo::keyed(p)
}

fn absolute(p: &Path) -> Option<SystemPathBuf> {
    SystemPathBuf::from_path_buf(Repo::resolved(p)?).ok()
}

/// The parts of a project's ty configuration that change what ty sees: `[tool.ty.environment]`
/// in `pyproject.toml`, or `[environment]` in `ty.toml`.
#[derive(Default)]
struct Settings {
    python: Option<String>,
    python_version: Option<String>,
    extra_paths: Vec<String>,
    roots: Vec<String>,
    /// The file the environment is configured in, by its name in the project's directory.
    file: Option<&'static str>,
    /// The project's name and the lowest Python it supports, from `[project]`.
    name: Option<String>,
    requires: Option<String>,
}

impl Settings {
    /// What the project at `root` configures, read through the reading `repo` it is a directory
    /// of. A directory outside the reading (the one a package read without a project is imported
    /// from) configures nothing: a project there is read as the project (`Repo::asked`).
    fn of(repo: &Repo, root: &Path) -> Settings {
        let read = |name: &str| repo.text(root.join(name)).and_then(|s| s.parse::<toml::Table>().ok());
        let (table, file) = match read("ty.toml") {
            Some(t) => (t.get("environment").cloned(), "ty.toml"),
            None => (read("pyproject.toml").and_then(|t| t.get("tool")?.get("ty")?.get("environment").cloned()), "pyproject.toml"),
        };
        let project = read("pyproject.toml").and_then(|t| t.get("project").cloned());
        let name = project.as_ref().and_then(|p| p.get("name")?.as_str().map(String::from));
        let requires = project.as_ref().and_then(|p| p.get("requires-python")?.as_str().map(lowest_version)).flatten();
        let Some(env) = table else { return Settings { name, requires, ..Settings::default() } };
        let strings = |key: &str| -> Vec<String> {
            match env.get(key) {
                Some(toml::Value::Array(xs)) => xs.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
                Some(toml::Value::String(s)) => vec![s.clone()],
                _ => vec![],
            }
        };
        Settings {
            python: env.get("python").and_then(|v| v.as_str()).map(String::from),
            python_version: env.get("python-version").and_then(|v| v.as_str()).map(String::from),
            extra_paths: strings("extra-paths"),
            roots: strings("root"),
            file: Some(file),
            name,
            requires,
        }
    }
}

/// The lowest version a `requires-python` allows: `>=3.11` and `~=3.11.2` are `3.11`.
fn lowest_version(spec: &str) -> Option<String> {
    let lower = spec.split(',').map(str::trim).find(|c| c.starts_with(">=") || c.starts_with("~=") || c.starts_with("=="))?;
    let v: Vec<&str> = lower.trim_start_matches(['>', '=', '~']).trim().split('.').take(2).collect();
    (v.len() == 2 && v.iter().all(|x| x.chars().all(|c| c.is_ascii_digit()))).then(|| v.join("."))
}

/// How ty reads a project: where it looks for modules, the environment and the Python it reads
/// with, from the project's configuration and what is on disk.
struct Setup {
    root: SystemPathBuf,
    /// Where ty looks for modules: what the configuration names, unless a path it names is not
    /// there.
    search: SearchPathSettings,
    found: Option<PythonEnvironment>,
    /// The directory of the environment found.
    venv: Option<SystemPathBuf>,
    version: PythonVersion,
    /// Whether an environment with libraries was found.
    environment: bool,
    /// Where its libraries are: the site-packages directories, as the file system resolves them.
    env: Environment,
}

impl Setup {
    /// How ty reads the project at `at`, a directory of the reading `repo`, with the search paths
    /// it reads with; `root` is `at` as the file system resolves it.
    fn of(repo: &Repo, at: &Path, root: &SystemPath, system: &OsSystem, vendored: &VendoredFileSystem) -> (Setup, SearchPaths) {
        let settings = Settings::of(repo, at);
        let mut roots: Vec<SystemPathBuf> = settings.roots.iter().map(|r| root.join(r)).collect();
        if roots.is_empty() {
            // the layouts ty finds by itself: the root, `src` and maturin's `python` where they are
            // no package, and a nested `<name>/<name>`
            roots.push(root.to_path_buf());
            for dir in ["src", "python"] {
                if repo.is_dir(at.join(dir)) && !repo.is_file(at.join(dir).join("__init__.py")) {
                    roots.push(root.join(dir));
                }
            }
            if let Some(name) = settings.name.as_deref().map(|n| n.replace('-', "_")) {
                if repo.is_dir(at.join(&name).join(&name)) {
                    roots.push(root.join(&name));
                }
            }
        }
        let mut search = SearchPathSettings::new(roots);
        search.extra_paths = settings.extra_paths.iter().map(|p| root.join(p)).collect();
        let (venv, found) = match &settings.python {
            Some(p) => {
                let origin = SysPrefixPathOrigin::ConfigFileSetting(Arc::new(root.join(settings.file.unwrap_or("pyproject.toml"))), None);
                (root.join(p), PythonEnvironment::new(root.join(p), origin, system).ok())
            }
            // the project's `.venv`; a `VIRTUAL_ENV`, a conda environment or a python on `PATH` are the shell's
            None => {
                let v = root.join(".venv");
                let found = system
                    .is_directory(&v)
                    .then(|| PythonEnvironment::new(v.clone(), SysPrefixPathOrigin::LocalVenv, system).ok())
                    .flatten();
                (v, found)
            }
        };
        // the version ty reads with: the one configured, else the lowest the project supports
        // (`requires-python`), else the environment's
        let mut version = settings.python_version.as_deref().or(settings.requires.as_deref()).and_then(|v| v.parse::<PythonVersion>().ok());
        let mut environment = false;
        if let Some(env) = &found {
            if version.is_none() {
                version = env.python_version_from_metadata().map(|v| v.version);
            }
            if let Ok(paths) = env.site_packages_paths(system) {
                search.site_packages_paths = paths.into_vec();
                environment = !search.site_packages_paths.is_empty();
            }
        }
        let paths = match search.to_search_paths(system, vendored, &FallibleStrategy) {
            Ok(p) => p,
            // a path the configuration names that is not there: read without it
            Err(_) => {
                search = SearchPathSettings::new(vec![root.to_path_buf()]);
                search.to_search_paths(system, vendored, &FallibleStrategy).expect("the project root is a search path")
            }
        };
        let venv = found.is_some().then_some(venv);
        let env = Environment::new(search.site_packages_paths.iter().map(|p| resolved(p.as_std_path())).collect());
        let setup =
            Setup { root: root.to_path_buf(), search, found, venv, version: version.unwrap_or(PythonVersion::PY313), environment, env };
        (setup, paths)
    }

    /// The site-packages directories, as the file system resolves them.
    fn installed(&self) -> Vec<PathBuf> {
        self.env.roots.clone()
    }

    /// The places ty looks for a module in, in its order, each once: the extra paths, the project's
    /// roots, the standard library, then each site-packages directory followed by the directories
    /// its `.pth` files add.
    fn places(&self) -> Vec<(PathBuf, Whose)> {
        let installed = self.installed();
        let root = resolved(self.root.as_std_path());
        let whose = |p: &Path| match () {
            _ if installed.iter().any(|s| p.starts_with(s)) => Whose::Installed,
            _ if p.starts_with(&root) => Whose::Own,
            _ => Whose::Elsewhere,
        };
        let mut out: Vec<(PathBuf, Whose)> = vec![];
        let mut add = |p: PathBuf, w: Whose| {
            if !out.iter().any(|(q, _)| *q == p) {
                out.push((p, w));
            }
        };
        for p in self.search.extra_paths.iter().chain(&self.search.src_roots) {
            let p = resolved(p.as_std_path());
            let w = whose(&p);
            add(p, w);
        }
        add(PathBuf::new(), Whose::Standard);
        for site in &installed {
            add(site.clone(), Whose::Installed);
            for p in self.env.added(site) {
                let w = whose(&p);
                add(p, w);
            }
        }
        out
    }

    /// What ty reads a library's imports from, as checks of how each place stands: of an installed
    /// distribution, the listing of its directory (each distribution by its version) and the
    /// `.pth` files there; of the project's own code, the modules it offers, and the code of each
    /// a later place offers too, since every library that imports that name gets the project's; of
    /// code elsewhere, the modules it offers and the code of each that no place before it holds.
    fn checks(&self) -> Vec<(Whose, Check)> {
        let places = self.places();
        let offers: Vec<BTreeMap<String, Offer>> =
            places.iter().map(|(p, w)| if *w == Whose::Standard { standard(self.version) } else { self.env.offered(p) }).collect();
        let mut out = vec![];
        if let Some(v) = &self.venv {
            out.push((Whose::Installed, Check::File(v.join("pyvenv.cfg").into_std_path_buf())));
        }
        for (i, (p, whose)) in places.iter().enumerate() {
            match whose {
                Whose::Standard => {}
                Whose::Installed => {
                    out.push((Whose::Installed, Check::Listing(p.clone(), vec![BYTECODE.to_string()])));
                    out.extend(self.env.files_with(p, "pth").into_iter().map(|f| (Whose::Installed, Check::File(f))));
                }
                Whose::Own => {
                    out.push((Whose::Own, modules_in(p)));
                    let shared = offers[i].iter().filter(|(n, o)| o.regular && offers[i + 1..].iter().any(|later| later.contains_key(*n)));
                    for (_, offer) in shared {
                        out.extend(self.env.code(offer, Whose::Own));
                    }
                }
                Whose::Elsewhere => {
                    let earlier: Vec<PathBuf> = places[..i].iter().filter(|(_, w)| *w != Whose::Standard).map(|(q, _)| q.clone()).collect();
                    let held = |n: &str| offers[..i].iter().any(|o| o.get(n).map_or(false, |x| x.regular));
                    self.env.elsewhere(p, &earlier, &held, 0, &mut out);
                    // the manifest of the project the code is the source of, which names its version
                    let manifests = [Some(p.as_path()), p.parent()].into_iter().flatten().map(|d| d.join("pyproject.toml"));
                    out.extend(manifests.map(|m| (Whose::Elsewhere, Check::File(m))));
                }
            }
        }
        out
    }

    /// Everything ty finds a library's imports in, as it stands now, with the Python it reads
    /// with: what ty says of an installed library's file holds while this does. The project's own
    /// places count by what they offer, not by where they are.
    fn fingerprint(&self) -> String {
        let mut lines = vec![format!("python {}", self.version)];
        for (whose, check) in self.checks() {
            lines.push(match whose {
                Whose::Own => format!("own {} {}", check.kind(), check.now()),
                _ => format!("{check:?} {}", check.now()),
            });
        }
        crate::cache::digest(lines.join("\n").as_bytes())
    }
}

/// Where the code of the library the code imports as `name` lies, as ty finds a top-level module
/// in the places it looks in (`env`, in its order): the first that holds it as a package or a
/// module, else the first that holds a portion of it, a namespace package.
pub fn library_code(env: &Environment, name: &str) -> Option<PathBuf> {
    let held = |r: &PathBuf| {
        let package = r.join(name);
        let module = r.join(format!("{name}.py"));
        match () {
            _ if ["__init__.py", "__init__.pyi"].iter().any(|i| package.join(i).is_file()) => Some(package),
            _ if module.is_file() => Some(module),
            _ => None,
        }
    };
    env.roots.iter().find_map(held).or_else(|| env.roots.iter().map(|r| r.join(name)).find(|p| p.is_dir()))
}

/// The version of the library whose code lies at `code`, as its distribution says: an installed
/// one's metadata directory beside it (`notekit-0.2.0.dist-info`, by the name it installs), else the
/// project its source is in (`pyproject.toml`, `[project] version`), `""` where neither says.
pub fn library_version(code: &Path, name: &str) -> String {
    let normal = |s: &str| s.to_lowercase().replace(['-', '.'], "_");
    let installed = code.parent().and_then(|site| std::fs::read_dir(site).ok()).into_iter().flatten().flatten().find_map(|e| {
        let file = e.file_name().to_string_lossy().to_string();
        let (dist, version) = file.strip_suffix(".dist-info")?.rsplit_once('-')?;
        let tops = std::fs::read_to_string(e.path().join("top_level.txt")).unwrap_or_default();
        (normal(dist) == normal(name) || tops.lines().any(|t| t.trim() == name)).then(|| version.to_string())
    });
    installed.or_else(|| source_manifest(code).and_then(|m| project_version(&m))).unwrap_or_default()
}

/// The manifest of the project a library's source lies in: the nearest `pyproject.toml` above it,
/// in the two directories a layout puts between (`src/notekit`).
fn source_manifest(code: &Path) -> Option<PathBuf> {
    code.ancestors().skip(1).take(2).map(|d| d.join("pyproject.toml")).find(|m| m.is_file())
}

/// The version a project's manifest names.
fn project_version(manifest: &Path) -> Option<String> {
    let t: toml::Table = std::fs::read_to_string(manifest).ok()?.parse().ok()?;
    t.get("project")?.get("version")?.as_str().map(String::from)
}

/// What a reading of the Python project at `at`, a directory of the reading `repo`, takes from
/// outside it: where ty finds the modules its code and its libraries import, as checks of how each
/// stands.
pub fn environment(repo: &Repo, at: &Path) -> Vec<Check> {
    let Some(root) = absolute(at) else { return vec![] };
    let system = OsSystem::new(&root);
    let (setup, _) = Setup::of(repo, at, &root, &system, ty_vendored::file_system());
    setup.checks().into_iter().map(|(_, c)| c).collect()
}

/// Whose the modules in a place ty looks in are.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Whose {
    /// The project's own, read with it.
    Own,
    /// ty's own typeshed: the standard library.
    Standard,
    /// An installed distribution's: its version's.
    Installed,
    /// Neither: code that changes without a version.
    Elsewhere,
}

/// What a directory offers an import under one name: a package or a module (source, stub,
/// compiled), or a portion of a namespace package.
#[derive(Default)]
struct Offer {
    regular: bool,
    paths: Vec<PathBuf>,
}

/// The extensions of the files Python imports, and the files that make a directory a package.
const SOURCES: &[&str] = &["py", "pyi", "so", "pyd"];
pub(crate) const MARKS: &[&str] = &["__init__.py", "__init__.pyi"];
/// Where Python writes what it compiled of a directory's modules: written whenever one is first
/// run, and never read by ty.
const BYTECODE: &str = "__pycache__";

/// How deep namespace packages are followed before the rest of one counts whole.
const NAMESPACE_DEPTH: usize = 8;

/// A check of the modules a directory offers.
fn modules_in(dir: &Path) -> Check {
    let strings = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect();
    Check::Offered(dir.to_path_buf(), Imports { sources: strings(SOURCES), marks: strings(MARKS), skip: strings(&[BYTECODE]) })
}

/// The modules of the standard library at `version`, as ty's typeshed lists them.
fn standard(version: PythonVersion) -> BTreeMap<String, Offer> {
    let text = ty_vendored::file_system().read_to_string("stdlib/VERSIONS").unwrap_or_default();
    let at = |v: &str| -> Option<(u8, u8)> {
        let (a, b) = v.trim().split_once('.')?;
        Some((a.parse().ok()?, b.parse().ok()?))
    };
    let now = (version.major, version.minor);
    let mut out = BTreeMap::new();
    for line in text.lines().filter_map(|l| l.split('#').next()) {
        let Some((module, range)) = line.split_once(':') else { continue };
        let (from, to) = range.split_once('-').unwrap_or((range, ""));
        let within = at(from).map_or(false, |f| f <= now) && (to.trim().is_empty() || at(to).map_or(false, |t| now <= t));
        if within && !module.contains('.') {
            out.insert(module.trim().to_string(), Offer { regular: true, paths: vec![] });
        }
    }
    out
}

/// Python's environment, asked for what its directories offer an import.
impl Environment {
    /// Checks of what an import name is offered as: a package's whole directory, a module's files.
    fn code(&self, offer: &Offer, whose: Whose) -> Vec<(Whose, Check)> {
        offer.paths.iter().map(|p| (whose, if p.is_dir() { Check::Tree(p.clone()) } else { Check::File(p.clone()) })).collect()
    }

    /// The directories the `.pth` files of the site-packages directory `site` add, where they are.
    fn added(&self, site: &Path) -> Vec<PathBuf> {
        let mut out = vec![];
        for pth in self.files_with(site, "pth") {
            let text = std::fs::read_to_string(&pth).unwrap_or_default();
            for line in text.lines().map(str::trim_end) {
                if line.is_empty() || line.starts_with('#') || line.starts_with("import ") || line.starts_with("import\t") {
                    continue;
                }
                let p = resolved(&site.join(line));
                if p.is_dir() {
                    out.push(p);
                }
            }
        }
        out
    }

    /// The modules a directory offers an import, by name.
    fn offered(&self, dir: &Path) -> BTreeMap<String, Offer> {
        let mut out: BTreeMap<String, Offer> = BTreeMap::new();
        let identifier = |s: &str| {
            s.chars().next().map_or(false, |c| c.is_alphabetic() || c == '_') && s.chars().all(|c| c.is_alphanumeric() || c == '_')
        };
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_name() != BYTECODE) {
            let (path, file) = (e.path(), e.file_name().to_string_lossy().to_string());
            let (name, regular) = if path.is_dir() {
                match file.strip_suffix("-stubs") {
                    Some(stem) => (stem.to_string(), true),
                    None => (file.clone(), MARKS.iter().any(|m| path.join(m).is_file())),
                }
            } else {
                let Some((stem, ext)) = file.split_once('.') else { continue };
                if !SOURCES.iter().any(|s| ext == *s || ext.ends_with(&format!(".{s}"))) {
                    continue;
                }
                (stem.to_string(), true)
            };
            if identifier(&name) {
                let o = out.entry(name).or_default();
                o.regular |= regular;
                o.paths.push(path);
            }
        }
        out
    }

    /// The checks of code elsewhere at `dir`: the modules it offers, and the code of each that the
    /// places before it (`earlier`, the same name's directories in each) do not hold. A namespace
    /// package is read from all its portions in order, so its modules are asked the same way.
    fn elsewhere(&self, dir: &Path, earlier: &[PathBuf], held: &dyn Fn(&str) -> bool, depth: usize, out: &mut Vec<(Whose, Check)>) {
        out.push((Whose::Elsewhere, modules_in(dir)));
        if depth >= NAMESPACE_DEPTH {
            out.push((Whose::Elsewhere, Check::Tree(dir.to_path_buf())));
            return;
        }
        for (name, offer) in self.offered(dir) {
            if held(&name) {
                continue;
            }
            if offer.regular {
                out.extend(self.code(&offer, Whose::Elsewhere));
                continue;
            }
            let portions: Vec<PathBuf> = earlier.iter().map(|e| e.join(&name)).filter(|p| p.is_dir()).collect();
            let inner: Vec<BTreeMap<String, Offer>> = portions.iter().map(|p| self.offered(p)).collect();
            let held = |n: &str| inner.iter().any(|o| o.get(n).map_or(false, |x| x.regular));
            self.elsewhere(&dir.join(&name), &portions, &held, depth + 1, out);
        }
    }

    /// The files of a directory with an extension, in order.
    fn files_with(&self, dir: &Path, ext: &str) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) == Some(ext))
            .collect();
        out.sort();
        out
    }
}

/// A path as the file system resolves it, where it is there.
fn resolved(p: &Path) -> PathBuf {
    Repo::real(p)
}

/// How a notebook's path ends as ty reads it. ty looks for the modules beside a file only for a file of Python source by its
/// name, so a notebook goes by the name of the script it runs.
const NOTEBOOK: &str = ".ipynb.py";

/// The path ty reads the file at `path` by.
fn shown_as(path: &SystemPath) -> SystemPathBuf {
    match path.extension() {
        Some("ipynb") => SystemPathBuf::from(format!("{path}.py")),
        _ => path.to_path_buf(),
    }
}

/// The path on disk of the file ty reads by `path`.
fn on_disk(path: &SystemPath) -> &SystemPath {
    match path.as_str().ends_with(NOTEBOOK) {
        true => SystemPath::new(path.as_str().trim_end_matches(".py")),
        false => path,
    }
}

/// The file by which ty takes a folder for one that modules are named from.
const ROOT: &str = "ty.toml";

/// The files on disk as ty reads them: a notebook as the script it runs, and in each folder `roots` holds the file that says
/// modules are named from there.
#[derive(Clone, Debug)]
struct Disk {
    os: OsSystem,
    roots: Arc<OnceLock<HashSet<SystemPathBuf>>>,
}

type Io<T> = ruff_db::system::Result<T>;
type Read = std::result::Result<Notebook, NotebookError>;

impl System for Disk {
    fn path_metadata(&self, path: &SystemPath) -> Io<Metadata> {
        self.os.path_metadata(on_disk(path))
    }
    fn canonicalize_path(&self, path: &SystemPath) -> Io<SystemPathBuf> {
        self.os.canonicalize_path(path)
    }
    fn is_same_file(&self, first: &SystemPath, second: &SystemPath) -> Io<bool> {
        self.os.is_same_file(on_disk(first), on_disk(second))
    }
    fn source_type(&self, path: &SystemPath) -> Option<PySourceType> {
        path.as_str().ends_with(NOTEBOOK).then_some(PySourceType::Ipynb)
    }
    fn which(&self, name: &str) -> WhichResult {
        self.os.which(name)
    }
    fn read_to_string(&self, path: &SystemPath) -> Io<String> {
        self.os.read_to_string(on_disk(path))
    }
    fn read_to_notebook(&self, path: &SystemPath) -> Read {
        crate::python::notebook(&self.read_to_string(path)?)
    }
    fn read_virtual_path_to_string(&self, path: &SystemVirtualPath) -> Io<String> {
        self.os.read_virtual_path_to_string(path)
    }
    fn read_virtual_path_to_notebook(&self, path: &SystemVirtualPath) -> Read {
        self.os.read_virtual_path_to_notebook(path)
    }
    fn current_directory(&self) -> &SystemPath {
        self.os.current_directory()
    }
    fn user_config_directory(&self) -> Option<SystemPathBuf> {
        self.os.user_config_directory()
    }
    fn cache_dir(&self) -> Option<SystemPathBuf> {
        self.os.cache_dir()
    }
    fn read_directory<'a>(&'a self, path: &SystemPath) -> Io<Box<dyn Iterator<Item = Io<DirectoryEntry>> + 'a>> {
        let root = self.roots.get().is_some_and(|roots| roots.contains(path));
        let named = root.then(|| Ok(DirectoryEntry::new(path.join(ROOT), FileType::File)));
        Ok(Box::new(self.os.read_directory(path)?.chain(named)))
    }
    fn walk_directory(&self, path: &SystemPath) -> WalkDirectoryBuilder {
        self.os.walk_directory(path)
    }
    fn as_writable(&self) -> Option<&dyn WritableSystem> {
        None
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn dyn_clone(&self) -> Box<dyn System> {
        Box::new(self.clone())
    }
}

/// A file of the project with its imports, each with the file of the project it names, if it names one.
struct Importing {
    file: File,
    path: PathBuf,
    names: Vec<(Import, Option<Named>)>,
}

/// How the files of a project are read, each by the search path that names its imports right.
struct Beside {
    /// What the configuration adds to the search path most files are read with.
    extra: Vec<SystemPathBuf>,
    /// The file each import names, both by their keys, by its dotted name.
    imports: HashMap<String, HashMap<String, String>>,
    /// The files no one search path is right for, by their keys.
    untyped: HashSet<String>,
}

/// Where ty finds the module of an import: its file, the folder its name is counted from, and whether it is a stub on the search
/// path the project configures, which the typing standard asks before the code it describes.
struct Found {
    file: PathBuf,
    from: PathBuf,
    stub: bool,
}

/// What ty answers an import with, against the file it names: that file, or nothing of the project where it names none; nothing
/// where it names one; or a file of the project it does not name.
#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Right,
    Nothing,
    Wrong,
}

/// The search paths the files of a project can be read with, each a program of `db`.
struct Paths<'d> {
    db: &'d TyDb,
    /// The search path configured.
    search: &'d SearchPathSettings,
    folders: Folders,
}

impl TyDb {
    /// Give each of the project's `own` files the search path it is read with (`docs/reference/mathematics.md`, "An import
    /// names a file"), where `search` is the path configured. ty asks a search path first and then the folders above the
    /// importing file, so most files are read with the path without the places that answer a name nearer files answer. A file of
    /// which an import, or an import of what it imports, then names another file or none is read with a path of its own.
    fn read_beside(&self, repo: &Repo, at: &Path, search: &SearchPathSettings, own: &[SystemPathBuf]) -> Beside {
        let paths = Paths::new(self, repo, at, search, own);
        let files = paths.importing(own);
        let every: Vec<&Importing> = files.iter().collect();
        let (extra, most) = paths.without_clashes(&every);
        let (mut reads, mut untyped) = (HashMap::new(), HashSet::new());
        let astray: HashSet<&Path> = every.iter().filter(|f| paths.astray(most, &[f]) != Some(0)).map(|f| f.path.as_path()).collect();
        let place: HashMap<&Path, &Importing> = files.iter().map(|f| (f.path.as_path(), f)).collect();
        // each file that is astray, or imports one that is, with what it imports in the project, however far
        let mut apart: Vec<Vec<&Importing>> = vec![];
        for f in files.iter().filter(|_| !astray.is_empty()) {
            let (mut among, mut seen) = (vec![f], HashSet::from([f.path.as_path()]));
            let mut next = 0;
            while let Some(f) = among.get(next).copied() {
                among.extend(
                    f.names.iter().filter_map(|(_, named)| place.get(named.as_ref()?.file.as_path())).filter(|f| seen.insert(&f.path)),
                );
                next += 1;
            }
            if among.iter().any(|f| astray.contains(f.path.as_path())) {
                apart.push(among);
            }
        }
        // every program reads the libraries again, so one that is right for all of them goes before one for each
        let together: Vec<&Importing> = files.iter().filter(|f| apart.iter().flatten().any(|a| a.path == f.path)).collect();
        let shared = (!apart.is_empty()).then(|| paths.fitting(&together)).unwrap_or_default();
        let mut programs: Vec<usize> = std::iter::once(most).chain(shared.into_iter().rev().take(1)).collect();
        for among in &apart {
            let f = among[0];
            if !programs.iter().any(|p| paths.astray(*p, among) == Some(0)) {
                programs.extend(paths.fitting(among));
            }
            match programs.iter().filter_map(|p| Some((paths.astray(*p, among)?, *p))).min_by_key(|(astray, _)| *astray) {
                Some((_, program)) => {
                    reads.insert(f.file, program);
                }
                None => {
                    eprintln!("{} is read without its types: no one search path names what it and its imports import", f.path.display());
                    untyped.insert(keyed_as(&f.path));
                }
            }
        }
        let imports = files
            .iter()
            .map(|f| {
                let absolute = f.names.iter().filter(|(import, _)| import.level == 0);
                let named = absolute.filter_map(|(import, named)| Some((import.name.clone(), keyed_as(&named.as_ref()?.file))));
                (keyed_as(&f.path), named.collect())
            })
            .collect();
        let _ = self.reads.set((reads, most));
        Beside { extra, imports, untyped }
    }
}

impl<'d> Paths<'d> {
    /// The search paths of the project at `at`, a directory of the reading `repo`, whose own files are `own`.
    fn new(db: &'d TyDb, repo: &Repo, at: &Path, search: &'d SearchPathSettings, own: &[SystemPathBuf]) -> Paths<'d> {
        let root = db.system.current_directory().as_std_path().to_path_buf();
        let held = repo.files_under(at, SOURCES).into_iter().filter_map(|p| Some(root.join(p.strip_prefix(at).ok()?)));
        let path = search.extra_paths.iter().chain(&search.src_roots).map(|p| path_clean::clean(p.as_std_path())).collect();
        let folders = Folders::new(root.clone(), held.chain(own.iter().map(|p| p.as_std_path().to_path_buf())), path);
        Paths { db, search, folders }
    }

    /// The project's `own` files, each with the modules of the project its imports name.
    fn importing(&self, own: &[SystemPathBuf]) -> Vec<Importing> {
        let (db, folders) = (self.db, &self.folders);
        let read: Vec<(File, PathBuf, Vec<Import>)> = own
            .iter()
            .filter_map(|p| {
                let file = db.file(p)?;
                let parsed = parsed_module(db, db.program_file(file).python_file(db)).load(db);
                Some((file, p.as_std_path().to_path_buf(), Import::all(parsed.suite())))
            })
            .collect();
        // ty names a file that imports relatively from the folder it is told modules are named from
        let relative = read.iter().filter(|(_, _, imports)| imports.iter().any(|i| i.level > 0));
        let roots = relative.filter_map(|(_, p, imports)| SystemPathBuf::from_path_buf(folders.home(p, imports)).ok()).collect();
        let _ = db.system.roots.set(roots);
        let known: RefCell<HashMap<(String, Option<PathBuf>), bool>> = RefCell::default();
        let libraries = SearchPathSettings { extra_paths: vec![], src_roots: vec![], ..self.search.clone() };
        let library =
            |name: &str| *known.borrow_mut().entry((name.to_string(), None)).or_insert_with(|| self.module_in(&libraries, name).is_some());
        let loaded = |name: &str, folder: &Path| {
            *known.borrow_mut().entry((name.to_string(), Some(folder.to_path_buf()))).or_insert_with(|| {
                let Ok(folder) = SystemPathBuf::from_path_buf(folder.to_path_buf()) else { return false };
                let found = self.module_in(&SearchPathSettings::new(vec![folder]), name);
                found.is_some_and(|f| f.path(db).is_vendored_path())
            })
        };
        read.into_iter()
            .map(|(file, path, imports)| {
                let home = folders.home(&path, &imports);
                let names = imports.iter().map(|i| (i.clone(), folders.named(&path, &home, i, &library, &loaded))).collect();
                Importing { file, path, names }
            })
            .collect()
    }

    /// The file of the module `name` on the search path `search`.
    fn module_in(&self, search: &SearchPathSettings, name: &str) -> Option<File> {
        let db = self.db;
        let paths = search.to_search_paths(&db.system, &db.vendored, &FallibleStrategy).ok()?;
        let environment = ResolverEnvironment::new(db, db.version.version, &paths);
        resolve_module_confident(db, environment, &ModuleName::new(name)?)?.file(db)
    }

    /// Where ty finds `import` in `file`, read as the program numbered `program`.
    fn found(&self, program: usize, file: File, import: &Import) -> Option<Found> {
        let db = self.db;
        let importing = ImportingFile::ResolverFile(self::program(db, program, ()).program_file(db, file).resolver_file(db));
        let name = (!import.name.is_empty()).then_some(import.name.as_str());
        let name = ModuleName::from_identifier_parts(db, importing, name, import.level).ok()?;
        let module = resolve_module(db, importing, &name)?;
        let file = PathBuf::from(module.file(db)?.path(db).as_str());
        let package = file.file_stem().is_some_and(|s| s == "__init__");
        let from = file.ancestors().nth(name.components().count() + usize::from(package)).map(Path::to_path_buf).unwrap_or_default();
        let stub = file.extension().is_some_and(|e| e == "pyi") && self.folders.on_path(&from);
        Some(Found { file, from, stub })
    }

    /// What ty answers an import of `file` with, read as the program numbered `program`, where it names `named`.
    fn answer(&self, program: usize, file: File, (import, named): &(Import, Option<Named>)) -> Answer {
        // a module and its stub are one module
        let module = |p: &Path| keyed_as(&p.with_extension(""));
        match (self.found(program, file, import), named) {
            (None, None) => Answer::Right,
            (None, Some(_)) => Answer::Nothing,
            (Some(found), _) if found.stub => Answer::Right,
            (Some(found), Some(named)) if module(&found.file) == module(&named.file) => Answer::Right,
            (Some(found), None) if !self.folders.holds(&found.file) => Answer::Right,
            (Some(_), _) => Answer::Wrong,
        }
    }

    /// How many imports of `files` ty finds nothing for, read as the program numbered `program`; none where it finds another
    /// file for one than it names.
    fn astray(&self, program: usize, files: &[&Importing]) -> Option<usize> {
        let mut nothing = 0;
        for (f, import) in files.iter().flat_map(|f| f.names.iter().map(move |import| (f, import))) {
            match self.answer(program, f.file, import) {
                Answer::Right => {}
                Answer::Nothing => nothing += 1,
                Answer::Wrong => return None,
            }
        }
        Some(nothing)
    }

    /// What the configuration adds to the search path without the places of it that answer an import of `files` with another
    /// file than it names, and the program with that path.
    fn without_clashes(&self, files: &[&Importing]) -> (Vec<SystemPathBuf>, usize) {
        let (mut extra, mut program) = (self.search.extra_paths.clone(), 0);
        loop {
            let names = files.iter().flat_map(|f| f.names.iter().map(move |import| (f, import)));
            let clashes: HashSet<String> = names
                .filter(|(f, import)| self.answer(program, f.file, import) == Answer::Wrong)
                .filter_map(|(f, import)| Some(keyed_as(&self.found(program, f.file, &import.0)?.from)))
                .collect();
            let kept: Vec<SystemPathBuf> = extra.iter().filter(|p| !clashes.contains(&key(p.as_std_path()))).cloned().collect();
            if kept.len() == extra.len() {
                return (extra, program);
            }
            let Some(next) = self.db.program_with(&SearchPathSettings { extra_paths: kept.clone(), ..self.search.clone() }) else {
                return (extra, program);
            };
            (extra, program) = (kept, next);
        }
    }

    /// The programs that may name each import of `files` right: with the search path without what clashes, then with the folders
    /// that the names still astray are counted from before it, and again before those where they in turn lead another astray.
    fn fitting(&self, files: &[&Importing]) -> Vec<usize> {
        let (extra, mut program) = self.without_clashes(files);
        let (mut programs, mut nearest) = (vec![program], Vec::<SystemPathBuf>::new());
        loop {
            let mut first: Vec<SystemPathBuf> = vec![];
            for (f, import) in files.iter().flat_map(|f| f.names.iter().map(move |import| (f, import))) {
                if self.answer(program, f.file, import) != Answer::Right {
                    let from = import.1.as_ref().and_then(|named| SystemPathBuf::from_path_buf(named.from.clone()).ok());
                    first.extend(from.filter(|d| !first.contains(d) && !nearest.contains(d)));
                }
            }
            if first.is_empty() {
                return programs;
            }
            first.append(&mut nearest);
            nearest = first;
            let extra_paths = nearest.iter().chain(&extra).cloned().collect();
            let Some(next) = self.db.program_with(&SearchPathSettings { extra_paths, ..self.search.clone() }) else { return programs };
            programs.push(next);
            program = next;
        }
    }
}

/// ty's database over the files on disk.
#[salsa::db]
struct TyDb {
    storage: salsa::Storage<Self>,
    files: Files,
    system: Disk,
    vendored: VendoredFileSystem,
    rule_selection: Arc<RuleSelection>,
    analysis_settings: Arc<AnalysisSettings>,
    version: PythonVersionWithSource,
    /// The programs files are read as, each the project with a search path of its own; the first has the one configured.
    programs: RwLock<Vec<Arc<ProgramSettings>>>,
    /// Which program each own file is read as, by its place in `programs`, and which any other file is.
    reads: OnceLock<(HashMap<File, usize>, usize)>,
}

impl TyDb {
    /// The database for the project at `at`, a directory of the reading `repo`, and how it reads
    /// the project; `root` is `at` as the file system resolves it.
    fn new(repo: &Repo, at: &Path, root: &SystemPath) -> (TyDb, Setup) {
        // ty finds the project's modules on disk by itself: what it may find there are the files
        // Python imports under the project
        repo.rests_on(at, SOURCES);
        let system = Disk { os: OsSystem::new(root), roots: Arc::default() };
        let vendored = ty_vendored::file_system().clone();
        let mut db = TyDb {
            storage: salsa::Storage::new(None),
            version: PythonVersionWithSource::default(),
            programs: RwLock::default(),
            reads: OnceLock::new(),
            system,
            vendored,
            files: Files::default(),
            rule_selection: Arc::new(checks()),
            analysis_settings: AnalysisSettings::default().into(),
        };
        db.files().try_add_root(&db, root, FileRootKind::Project);
        let (mut setup, search_paths) = Setup::of(repo, at, root, &db.system.os, &db.vendored);
        search_paths.try_register_static_roots(&db);
        db.version = PythonVersionWithSource { version: setup.version, source: PythonVersionSource::default() };
        let configured = ProgramSettings {
            python_version: db.version.clone(),
            python_platform: PythonPlatform::default(),
            search_paths,
            python_environment: Ok(setup.found.take()),
        };
        db.programs = RwLock::new(vec![Arc::new(configured)]);
        (db, setup)
    }

    /// The file at `path` as ty reads it.
    fn file(&self, path: &SystemPath) -> Option<File> {
        system_path_to_file(self, shown_as(path)).ok()
    }

    /// The program numbered `n`.
    fn settings(&self, n: usize) -> Arc<ProgramSettings> {
        self.programs.read().expect("no reading of a program panics")[n].clone()
    }

    /// The program with `search` for its search path, where its places are there.
    fn program_with(&self, search: &SearchPathSettings) -> Option<usize> {
        let search_paths = search.to_search_paths(&self.system, &self.vendored, &FallibleStrategy).ok()?;
        search_paths.try_register_static_roots(self);
        let first = self.settings(0);
        let settings = ProgramSettings {
            python_version: first.python_version.clone(),
            python_platform: first.python_platform.clone(),
            search_paths,
            python_environment: first.python_environment.clone(),
        };
        let mut programs = self.programs.write().expect("no reading of a program panics");
        let known = programs.iter().position(|p| p.search_paths == settings.search_paths);
        Some(known.unwrap_or_else(|| {
            programs.push(Arc::new(settings));
            programs.len() - 1
        }))
    }
}

#[salsa::db]
trait ProgramDb: Db {
    fn program_settings(&self, n: usize) -> Arc<ProgramSettings>;
}

/// The program numbered `n`, whose settings stay as they are once it has its number.
#[salsa::tracked(returns(copy))]
fn program(db: &dyn ProgramDb, n: usize, _of: ()) -> Program<'_> {
    Program::from_settings(db, &db.program_settings(n))
}

#[salsa::db]
impl SourceDb for TyDb {
    fn vendored(&self) -> &VendoredFileSystem {
        &self.vendored
    }
    fn system(&self) -> &dyn System {
        &self.system
    }
    fn files(&self) -> &Files {
        &self.files
    }
}

#[salsa::db]
impl PythonCoreDb for TyDb {
    fn should_check_file(&self, file: File) -> bool {
        !file.path(self).is_vendored_path()
    }
}

#[salsa::db]
impl Db for TyDb {
    fn check_file(&self, file: File) -> Vec<Diagnostic> {
        check_file_unwrap(self, self.program_file(file))
    }
    fn program_file(&self, file: File) -> ProgramFile<'_> {
        let n = self.reads.get().map_or(0, |(own, other)| own.get(&file).copied().unwrap_or(*other));
        program(self, n, ()).program_file(self, file)
    }
    fn python_version_with_source(&self, _file: File) -> &PythonVersionWithSource {
        &self.version
    }
    fn rule_selection(&self, _file: File) -> &RuleSelection {
        // ty asks for a file's rules inside its inference, as it reports a lint there: a test makes
        // that inference panic as a fault of ty's would
        #[cfg(test)]
        if _file.path(self).as_str().ends_with(tests::PANICS) {
            panic!("ty fails on this file");
        }
        &self.rule_selection
    }
    fn lint_registry(&self) -> &LintRegistry {
        default_lint_registry()
    }
    fn analysis_settings(&self, _file: File) -> &AnalysisSettings {
        &self.analysis_settings
    }
    fn dependency_metadata(&self, _file: File) -> Option<&DependencyMetadata> {
        None
    }
    fn verbose(&self) -> bool {
        false
    }
    fn is_open_file(&self, _file: File) -> bool {
        false
    }
    fn dyn_clone(&self) -> Box<dyn Db> {
        unreachable!("Atlas reads types; it never drives ty's fixes")
    }
}

#[salsa::db]
impl ModuleResolverDb for TyDb {}

#[salsa::db]
impl ProgramDb for TyDb {
    fn program_settings(&self, n: usize) -> Arc<ProgramSettings> {
        self.settings(n)
    }
}

#[salsa::db]
impl salsa::Database for TyDb {}

/// How many classes a call of an instance looks through for the method a library class runs.
const ALONG_AT_MOST: usize = 64;

/// A class along the bases of an instance's class (`Reader::along`): its bases, each by its id and
/// where its name is written where ty knows it; the methods it defines that a library class may
/// run, by where their names are written; whether it defines `__call__`; and the method it runs
/// when it is such a library class.
struct Along {
    name: String,
    bases: Vec<(String, Option<FileRange>)>,
    methods: Vec<(String, FileRange)>,
    /// Where its own `__call__` is written, where it defines one.
    calls: Option<FileRange>,
    /// Its `__call__` hands on to the next one along the bases: it calls `super().__call__(..)`.
    hands_on: bool,
    runs: Option<&'static str>,
}

/// What a call of an instance runs along its class's bases (`Reader::walk`): the first `__call__` a class defines, and
/// the method a library class runs (`knowledge::PYTHON_CALL_RUNS`), found along the same bases where no class before the
/// library's defines `__call__` or each that does hands on to the next.
#[derive(Default)]
struct Walk {
    call: Option<FileRange>,
    /// Every `__call__` the walk passes while each hands on, the first one first.
    calls: Vec<FileRange>,
    hands_on: bool,
    method: Option<FileRange>,
}

/// A class's id along the bases: where its name is written.
fn along_id(at: &FileRange) -> String {
    format!("{:?}@{}", at.file(), at.range().start().to_usize())
}

/// The class whose name is written at `at`, wherever it is defined in the file.
fn class_named_at(body: &[ast::Stmt], at: ruff_text_size::TextSize) -> Option<&ast::StmtClassDef> {
    struct Find<'a> {
        at: ruff_text_size::TextSize,
        found: Option<&'a ast::StmtClassDef>,
    }
    impl<'a> Visitor<'a> for Find<'a> {
        fn visit_stmt(&mut self, stmt: &'a ast::Stmt) {
            if self.found.is_some() {
                return;
            }
            if let ast::Stmt::ClassDef(c) = stmt {
                if c.name.range.start() == self.at {
                    self.found = Some(c);
                    return;
                }
            }
            visitor::walk_stmt(self, stmt);
        }
    }
    let mut find = Find { at, found: None };
    find.visit_body(body);
    find.found
}

/// Whether `body` calls the method `name` of the next class along the bases: `super().__call__(..)`.
fn calls_super(body: &[ast::Stmt], name: &str) -> bool {
    struct Find<'n> {
        name: &'n str,
        found: bool,
    }
    impl<'a> Visitor<'a> for Find<'_> {
        fn visit_expr(&mut self, expr: &'a ast::Expr) {
            if let ast::Expr::Call(c) = expr {
                if let ast::Expr::Attribute(a) = &*c.func {
                    let on_super =
                        matches!(&*a.value, ast::Expr::Call(s) if matches!(&*s.func, ast::Expr::Name(n) if n.id.as_str() == "super"));
                    self.found |= on_super && a.attr.as_str() == self.name;
                }
            }
            visitor::walk_expr(self, expr);
        }
    }
    let mut find = Find { name, found: false };
    find.visit_body(body);
    find.found
}

/// The function or method whose name is written at `at`, wherever it is defined in `body`.
fn function_named_at(body: &[ast::Stmt], at: ruff_text_size::TextSize) -> Option<&ast::StmtFunctionDef> {
    struct Find<'a> {
        at: ruff_text_size::TextSize,
        found: Option<&'a ast::StmtFunctionDef>,
    }
    impl<'a> Visitor<'a> for Find<'a> {
        fn visit_stmt(&mut self, stmt: &'a ast::Stmt) {
            if self.found.is_some() {
                return;
            }
            if let ast::Stmt::FunctionDef(f) = stmt {
                if f.name.range.start() == self.at {
                    self.found = Some(f);
                    return;
                }
            }
            visitor::walk_stmt(self, stmt);
        }
    }
    let mut find = Find { at, found: None };
    find.visit_body(body);
    find.found
}

/// Walks one file and writes down what ty says of its calls and its values.
struct Reader<'a, 'db> {
    db: &'db TyDb,
    model: &'a SemanticModel<'db>,
    /// The files a call into which is surely named where it goes, by their keys.
    certain: &'a HashSet<String>,
    keys: &'a RefCell<HashMap<PathBuf, String>>,
    said: Said,
}

fn span(e: &impl Ranged) -> (usize, usize) {
    (e.range().start().to_usize(), e.range().end().to_usize())
}

impl<'db> Reader<'_, 'db> {
    /// Another file as the program the file is read as reads it: what ty says holds in one program.
    fn read_with(&self, file: File) -> ProgramFile<'db> {
        self.model.program_file().program(self.db).program_file(self.db, file)
    }

    /// Where a definition's range lies: its file on disk, where its name is written, and the
    /// module ty resolves the file to.
    fn place(&self, range: FileRange) -> Place {
        let file = range.file();
        let (key, path) = match file.path(self.db) {
            FilePath::System(p) => {
                let p = on_disk(p).as_std_path();
                let k = self.keys.borrow_mut().entry(p.to_path_buf()).or_insert_with(|| key(p)).clone();
                (Some(k), Some(p.to_path_buf()))
            }
            _ => (None, None),
        };
        let rf = self.read_with(file).resolver_file(self.db);
        let module = file_to_module(self.db, rf).map(|m| m.name(self.db).to_string());
        Place { key, path, at: range.range().start().to_usize(), module }
    }

    /// Where the type `t` is defined.
    fn place_of(&self, t: Type) -> Option<Place> {
        let env = self.model.program_environment();
        Some(self.place(t.definition(self.db, &env)?.focus_range(self.db)?))
    }

    /// Whether a place is named wherever Atlas reads: in a file surely read, or in a module.
    fn sure(&self, p: &Place) -> bool {
        p.module.is_some() || p.key.as_ref().map_or(false, |k| self.certain.contains(k))
    }

    /// Whether a place may be named as a library's module.
    fn may_be_library(&self, p: &Place) -> bool {
        p.module.is_some() && !p.key.as_ref().map_or(false, |k| self.certain.contains(k))
    }

    /// What calling `func` reaches: by its type when that is a function or a class, and unless
    /// that surely names where it goes, by where its name is defined, and for an instance by its
    /// class. A decorator without a return type erases a function's type, not where it is
    /// defined; a name on a value whose type is unknown has no definition to go to.
    fn reached(&self, func: &ast::Expr) -> Reached {
        let Some(ty) = func.inferred_type(self.model) else { return Reached::default() };
        let by = match ty {
            Type::Never => return Reached::default(),
            Type::FunctionLiteral(_) | Type::BoundMethod(_) => Some(By::Call),
            Type::ClassLiteral(_) | Type::GenericAlias(_) | Type::SubclassOf(_) => Some(By::Construct),
            _ => None,
        };
        let mut out = Reached::default();
        if let ast::Expr::Attribute(a) = func {
            let named = crate::knowledge::PYTHON_CALL_RUNS.iter().any(|(_, _, m)| *m == a.attr.as_str());
            if let Some(t) = a.value.inferred_type(self.model).filter(|t| named && matches!(t, Type::NominalInstance(_))) {
                out.runs_by_name = self.runs_on_call(t).is_some_and(|p| self.may_be_library(&p));
            }
        }
        if let Some(by) = by {
            if let Some(p) = self.place_of(ty) {
                let sure = self.sure(&p);
                out.typed = Some((p, by));
                out.arrow = by == By::Construct && matches!(ty, Type::ClassLiteral(_)) && self.runs_on_call(ty).is_some();
                if sure {
                    return out;
                }
            }
        }
        let names = match func {
            ast::Expr::Name(n) => {
                definitions_for_name(self.model, n.id.as_str(), AnyNodeRef::from(n), ImportAliasResolution::ResolveAliases)
            }
            ast::Expr::Attribute(a) => definitions_for_attribute(self.model, a),
            _ => vec![],
        };
        out.named = names.iter().map(|d| self.place(d.focus_range(self.db))).collect();
        if matches!(ty, Type::NominalInstance(_)) {
            out.instance = self.place_of(ty);
            out.runs = self.runs_on_call(ty);
            out.calls = self.walk(ty).map_or(vec![], |w| w.calls.iter().map(|r| self.place(*r)).collect());
        }
        // a value that holds one of several instances, each of which runs a method when called (a field bound to
        // `nn.LayerNorm(..)` in one arm and to `nn.Sequential(..)` in the other): a call of it runs what the instance it
        // holds runs, as a call of each would; which one, the bindings say (`builder::compositions`)
        if let Type::Union(u) = ty {
            let each: Vec<(Type, Place)> = u
                .elements(self.db)
                .iter()
                .filter(|t| matches!(t, Type::NominalInstance(_)))
                .filter_map(|t| Some((*t, self.runs_on_call(*t)?)))
                .collect();
            if !each.is_empty() && each.len() == u.elements(self.db).len() {
                out.instance = self.place_of(each[0].0);
                out.runs = Some(each[0].1.clone());
            }
        }
        out
    }

    /// The method a call of an instance of `ty` runs where a library class it descends from says
    /// so (`knowledge::PYTHON_CALL_RUNS`): along the class's bases in Python's order (C3), the
    /// first definition of that method before the library's class. None where a class before it
    /// defines `__call__` itself (that class is called as any class is), and none where no class
    /// on the way is such a library class.
    fn runs_on_call(&self, ty: Type) -> Option<Place> {
        self.runs_at(ty).map(|r| self.place(r))
    }

    /// Where the method a call of an instance of `ty` runs is written (`runs_on_call`).
    fn runs_at(&self, ty: Type) -> Option<FileRange> {
        let w = self.walk(ty)?;
        w.call.is_none().then_some(w.method).flatten()
    }

    /// What a call of a value of `ty` gives, where the value is an arrow (`runs_on_call`): the class the method it runs
    /// is annotated to return (`-> Tensor`). A value that holds one of several such instances gives what each gives
    /// where they all give the same. None where the annotation is no class (`Any`, a union, none at all).
    fn gives_when_called(&self, ty: Type) -> Option<Shown> {
        if let Type::Union(u) = ty {
            let each: Vec<Option<Shown>> = u.elements(self.db).iter().map(|t| self.gives_when_called(*t)).collect();
            let first = each.first().cloned().flatten()?;
            return each.iter().all(|s| s.as_ref().is_some_and(|s| s.shown == first.shown)).then_some(first);
        }
        if !matches!(ty, Type::NominalInstance(_)) {
            return None;
        }
        // what the `__call__` it runs is annotated to return, and where that hands on to the module's call and is
        // annotated with no class, what the method the module's call runs is
        let w = self.walk(ty)?;
        match w.call {
            Some(call) => self.returns(call).or_else(|| w.method.filter(|_| w.hands_on).and_then(|m| self.returns(m))),
            None => self.returns(w.method?),
        }
    }

    /// The class the function whose name is written at `at` is annotated to return, as a value of it.
    fn returns(&self, at: FileRange) -> Option<Shown> {
        let pf = self.read_with(at.file());
        let parsed = parsed_module(self.db, pf.python_file(self.db)).load(self.db);
        let f = function_named_at(parsed.suite(), at.range().start())?;
        let model = SemanticModel::new(self.db, pf);
        let env = model.program_environment();
        let annotation = f.returns.as_deref()?;
        // an annotation is typed as what it says a value is: an instance of the class it names
        let class = annotation.inferred_type(&model).filter(|t| matches!(t, Type::NominalInstance(_)))?;
        let r = class.definition(self.db, &env)?.focus_range(self.db)?;
        let text = ruff_db::source::source_text(self.db, r.file());
        let name = text.as_str().get(r.range().start().to_usize()..r.range().end().to_usize())?.to_string();
        Some(Shown { shown: name.clone(), classes: vec![(self.place(r), name)], is_class: false, is_code: false })
    }

    /// The class whose name is written at `start` and its ancestors, each once, as ty finds them through every file they
    /// are defined in: the class first, each with its bases by their places in the list.
    fn lineage(&self, start: FileRange) -> Vec<Ancestor> {
        let mut found: Vec<(String, FileRange, Along)> = vec![];
        let mut open = VecDeque::from([start]);
        while let Some(at) = open.pop_front() {
            let id = along_id(&at);
            if found.iter().any(|(i, ..)| *i == id) || found.len() >= ALONG_AT_MOST {
                continue;
            }
            let Some(class) = self.along(at) else { continue };
            open.extend(class.bases.iter().filter_map(|(_, r)| *r));
            found.push((id, at, class));
        }
        let index = |r: &Option<FileRange>| r.as_ref().and_then(|r| found.iter().position(|(i, ..)| *i == along_id(r)));
        found
            .iter()
            .map(|(_, at, class)| Ancestor {
                at: self.place(*at),
                name: class.name.clone(),
                bases: class.bases.iter().map(|(_, r)| index(r)).collect(),
                calls: class.calls.is_some(),
            })
            .collect()
    }

    /// What a call of an instance of `ty` runs along its class's bases in Python's order (C3): the first `__call__` a
    /// class defines, and the method a library class says the call runs (`knowledge::PYTHON_CALL_RUNS`), the first
    /// definition of it before that class, found past a class's `__call__` only where it hands on to the next.
    fn walk(&self, ty: Type) -> Option<Walk> {
        let env = self.model.program_environment();
        let start = ty.definition(self.db, &env)?.focus_range(self.db)?;
        // the classes along the way, by where their names are written, each read once
        let mut classes: HashMap<String, Along> = HashMap::new();
        let mut open = VecDeque::from([start]);
        while let Some(at) = open.pop_front() {
            let id = along_id(&at);
            if classes.contains_key(&id) || classes.len() >= ALONG_AT_MOST {
                continue;
            }
            let Some(class) = self.along(at) else { continue };
            open.extend(class.bases.iter().filter_map(|(_, r)| *r));
            classes.insert(id, class);
        }
        let bases =
            |c: &str| -> Vec<&str> { classes.get(c).map(|k| k.bases.iter().map(|(b, _)| b.as_str()).collect()).unwrap_or_default() };
        let start = along_id(&start);
        let order = crate::model::linearization(start.as_str(), &bases, &mut HashMap::new());
        let mut found: HashMap<&str, FileRange> = HashMap::new();
        let mut out = Walk::default();
        for c in order {
            let Some(class) = classes.get(c) else { return Some(out) };
            if let Some(method) = class.runs {
                out.method = found.get(method).copied();
                return Some(out);
            }
            if let Some(call) = class.calls {
                out.calls.push(call);
                if out.call.is_none() {
                    (out.call, out.hands_on) = (Some(call), class.hands_on);
                }
                if !class.hands_on {
                    return Some(out);
                }
            }
            for (name, r) in &class.methods {
                found.entry(name.as_str()).or_insert(*r);
            }
        }
        Some(out)
    }

    /// A class whose name is written at `at`, as a call of its instance needs it: its bases, the
    /// methods it defines a library class may run, whether it defines `__call__`, and the method
    /// it runs when it is such a library class.
    fn along(&self, at: FileRange) -> Option<Along> {
        let file = at.file();
        let pf = self.read_with(file);
        let parsed = parsed_module(self.db, pf.python_file(self.db)).load(self.db);
        let class = class_named_at(parsed.suite(), at.range().start())?;
        let module = file_to_module(self.db, pf.resolver_file(self.db)).map(|m| m.name(self.db).to_string()).unwrap_or_default();
        let runs = crate::knowledge::python_call_runs(&module, class.name.as_str());
        let model = SemanticModel::new(self.db, pf);
        let env = model.program_environment();
        let bases = class
            .bases()
            .iter()
            .map(|b| {
                let r = b.inferred_type(&model).and_then(|t| t.definition(self.db, &env)).and_then(|d| d.focus_range(self.db));
                (r.map_or_else(|| format!("?{}", b.range().start().to_usize()), |r| along_id(&r)), r)
            })
            .collect();
        let defined = |name: &str| {
            class.body.iter().find_map(|s| match s {
                ast::Stmt::FunctionDef(f) if f.name.as_str() == name => Some(f.name.range),
                ast::Stmt::Assign(a) => a.targets.iter().find_map(|t| match t {
                    ast::Expr::Name(n) if n.id.as_str() == name => Some(n.range),
                    _ => None,
                }),
                ast::Stmt::AnnAssign(a) => match &*a.target {
                    ast::Expr::Name(n) if n.id.as_str() == name => Some(n.range),
                    _ => None,
                },
                _ => None,
            })
        };
        let hands_on = class
            .body
            .iter()
            .any(|s| matches!(s, ast::Stmt::FunctionDef(f) if f.name.as_str() == "__call__" && calls_super(&f.body, "__call__")));
        let runnable: Vec<&str> = crate::knowledge::PYTHON_CALL_RUNS.iter().map(|(_, _, m)| *m).collect();
        let methods = class
            .body
            .iter()
            .filter_map(|s| if let ast::Stmt::FunctionDef(f) = s { Some(f) } else { None })
            .filter(|f| runnable.contains(&f.name.as_str()))
            .map(|f| (f.name.to_string(), FileRange::new(file, f.name.range)))
            .collect();
        Some(Along {
            name: class.name.to_string(),
            bases,
            methods,
            calls: defined("__call__").map(|r| FileRange::new(file, r)),
            hands_on,
            runs,
        })
    }

    /// The parameters of a library function, from ty's signature, each with what its
    /// annotation says about files in any of the function's overloads (pandas' `to_csv` takes
    /// `None` in one and a path in another). A parameter spans `name: annotation`, and the
    /// types written inside it are its type; a type variable named for paths (`_StrPathT`) is a
    /// path.
    fn signature(&self, ty: Type) -> Vec<Param> {
        let env = self.model.program_environment();
        let parts = ty.display(self.db, &env).to_string_parts();
        let mut params: Vec<(String, (u32, u32))> = vec![];
        let mut depth = 0;
        for (d, r) in parts.details.iter().zip(&parts.targets) {
            match d {
                TypeDetail::SignatureStart => depth += 1,
                TypeDetail::SignatureEnd => depth -= 1,
                TypeDetail::Parameter(name) if depth == 1 => params.push((name.clone(), (r.start().into(), r.end().into()))),
                _ => {}
            }
        }
        // a class by the module ty finds it in and its name
        let class = |t: &Type| -> Option<(String, String)> {
            let TypeDefinition::StaticClass(_) = t.definition(self.db, &env)? else { return None };
            let r = t.definition(self.db, &env)?.focus_range(self.db)?;
            let text = ruff_db::source::source_text(self.db, r.file());
            let name = text.as_str().get(r.range().start().to_usize()..r.range().end().to_usize()).map(String::from)?;
            let module = file_to_module(self.db, self.read_with(r.file()).resolver_file(self.db))?;
            Some((module.name(self.db).to_string(), name))
        };
        let each: Vec<Param> = params
            .into_iter()
            .map(|(name, (a, b))| {
                let inside = parts.details.iter().zip(&parts.targets).filter(|(_, r)| u32::from(r.start()) >= a && u32::from(r.end()) <= b);
                let kinds: Vec<FileArg> = inside
                    .filter_map(
                        |(d, _)| if let TypeDetail::Type(t) = d { class(t).and_then(|(module, c)| file_of(&module, &c)) } else { None },
                    )
                    .collect();
                let annotation =
                    parts.label.get(a as usize..b as usize).and_then(|s| s.split_once(':')).map(|(_, t)| t.trim()).unwrap_or("");
                let file = [FileArg::Path, FileArg::Reads, FileArg::Writes, FileArg::Open]
                    .into_iter()
                    .find(|k| kinds.contains(k))
                    .or_else(|| (annotation.ends_with("PathT") && !annotation.contains(' ')).then_some(FileArg::Path));
                Param { name, file }
            })
            .collect();
        let mut out: Vec<Param> = vec![];
        for p in each {
            match out.iter_mut().find(|q| q.name == p.name) {
                Some(q) => q.file = q.file.or(p.file),
                None => out.push(p),
            }
        }
        out
    }

    /// The type of `e`, unless ty does not know it, with the classes of the values it holds.
    fn shown(&self, e: &ast::Expr) -> Option<Shown> {
        let ty = e.inferred_type(self.model)?;
        if matches!(ty, Type::Dynamic(_)) {
            return None;
        }
        let env = self.model.program_environment();
        let parts = ty.display(self.db, &env).to_string_parts();
        // the classes of the values it holds, not the parameters of their classes
        let outer = outer_classes(&parts.label);
        let mut classes = vec![];
        for d in &parts.details {
            let TypeDetail::Type(t) = d else { continue };
            let Some(def @ (TypeDefinition::StaticClass(_) | TypeDefinition::DynamicClass(_))) = t.definition(self.db, &env) else {
                continue;
            };
            let Some(r) = def.focus_range(self.db) else { continue };
            let text = ruff_db::source::source_text(self.db, r.file());
            let name = text.as_str().get(r.range().start().to_usize()..r.range().end().to_usize()).unwrap_or("").to_string();
            if outer.contains(&name) {
                classes.push((self.place(r), name));
            }
        }
        let is_class = matches!(ty, Type::ClassLiteral(_) | Type::GenericAlias(_) | Type::SubclassOf(_));
        let is_code = matches!(
            ty,
            Type::FunctionLiteral(_) | Type::BoundMethod(_) | Type::KnownBoundMethod(_) | Type::Callable(_) | Type::ModuleLiteral(_)
        );
        Some(Shown { shown: parts.label, classes, is_class, is_code })
    }

    /// What calling `func` reaches, written down at its range, with the library function's
    /// parameters where it may call one.
    fn call(&mut self, func: &ast::Expr) {
        let reached = self.reached(func);
        let mut signature = None;
        if reached.places().any(|p| self.may_be_library(p)) {
            if let Some(ty) = func.inferred_type(self.model) {
                signature = Some(self.signature(ty)).filter(|s| !s.is_empty());
            }
        }
        if reached.places().next().is_some() {
            self.said.calls.push((span(func), reached, signature));
        }
    }

    /// The type of `e` written down at its range, where ty knows it.
    fn value(&mut self, e: &ast::Expr) {
        if let Some(t) = self.shown(e) {
            self.said.values.push((span(e), t));
        }
    }
}

impl<'db> Reader<'_, 'db> {
    /// A class with what it takes for its overrides: its bases where they are defined, and its
    /// methods.
    fn class(&self, c: &ast::StmtClassDef, file: &str, path: &SystemPathBuf, key: &str) -> Class {
        let env = self.model.program_environment();
        let bases = c
            .bases()
            .iter()
            .filter_map(|b| Some(self.place(b.inferred_type(self.model)?.definition(self.db, &env)?.focus_range(self.db)?)))
            .collect();
        let methods = c
            .body
            .iter()
            .filter_map(|s| if let ast::Stmt::FunctionDef(f) = s { Some(f) } else { None })
            .map(|f| (f.name.to_string(), f.name.range.start().to_usize()))
            .collect();
        Class { file: file.to_string(), path: path.clone(), key: key.to_string(), at: c.name.range.start().to_usize(), bases, methods }
    }
}

impl<'e> Visitor<'e> for Reader<'_, '_> {
    fn visit_stmt(&mut self, stmt: &'e ast::Stmt) {
        let value = match stmt {
            ast::Stmt::Assign(a) => Some(&*a.value),
            ast::Stmt::AnnAssign(a) => a.value.as_deref(),
            _ => None,
        };
        if let Some(v) = value.filter(|v| !matches!(v, ast::Expr::Name(_))) {
            self.value(v);
        }
        // a class whose bases lie in another file: its ancestors as ty finds them, read or not
        if let ast::Stmt::ClassDef(c) = stmt {
            let file = self.model.file();
            let env = self.model.program_environment();
            let elsewhere = c.bases().iter().any(|b| {
                b.inferred_type(self.model)
                    .and_then(|t| t.definition(self.db, &env))
                    .and_then(|d| d.focus_range(self.db))
                    .is_some_and(|r| r.file() != file)
            });
            if elsewhere {
                let lineage = self.lineage(FileRange::new(file, c.name.range));
                self.said.lineage.push((c.name.range.start().to_usize(), lineage));
            }
        }
        // what a function is defined under is called with it, by its name (`@checked`) as by a call that gives it
        if let ast::Stmt::FunctionDef(f) = stmt {
            for d in f.decorator_list.iter().map(|d| &d.expression).filter(|d| matches!(d, ast::Expr::Name(_) | ast::Expr::Attribute(_))) {
                let reached = self.reached(d);
                if reached.places().next().is_some() {
                    self.said.calls.push((span(d), reached, None));
                }
            }
        }
        visitor::walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'e ast::Expr) {
        match expr {
            ast::Expr::Call(call) => {
                let before = self.said.values.len();
                self.value(expr);
                // a call of an arrow ty does not type, its class's `__call__` typed loosely (`Callable[..., Any]`): what
                // the method it runs is annotated to return, as ty types the same call by the method's name
                // (`self.block(x)` as `self.block.forward(x)`)
                if self.said.values.len() == before {
                    if let Some(s) = call.func.inferred_type(self.model).and_then(|t| self.gives_when_called(t)) {
                        self.said.values.push((span(expr), s));
                    }
                }
                self.call(&call.func);
                // an arrow built: what a call of it gives; also of a class looked up in a table (`ACTIVATIONS[name]()`),
                // where each of its classes gives the same
                let at = span(&*call.func);
                let looked_up = matches!(&*call.func, ast::Expr::Subscript(_));
                if looked_up || self.said.calls.last().is_some_and(|(r, reached, _)| *r == at && reached.arrow) {
                    if let Some(s) = expr.inferred_type(self.model).and_then(|t| self.gives_when_called(t)) {
                        self.said.called.push((at, s));
                    }
                }
                // a function handed to another, to be called there: `executor.submit(work)`,
                // `Thread(target=work)`
                let handed = call.arguments.args.iter().chain(call.arguments.keywords.iter().map(|k| &k.value));
                for a in handed.filter(|a| matches!(a, ast::Expr::Name(_) | ast::Expr::Attribute(_))) {
                    let reached = self.reached(a);
                    if reached.places().next().is_some() {
                        self.said.calls.push((span(a), reached, None));
                    }
                }
            }
            ast::Expr::Name(n) if n.ctx.is_load() => {
                self.value(expr);
                let defs = definitions_for_name(self.model, n.id.as_str(), AnyNodeRef::from(n), ImportAliasResolution::ResolveAliases);
                if let Some(d) = defs.first() {
                    let p = self.place(d.focus_range(self.db));
                    self.said.defs.push((span(expr), p));
                }
            }
            ast::Expr::Attribute(a) if a.ctx.is_load() => {
                if let Some(d) = definitions_for_attribute(self.model, a).first() {
                    let p = self.place(d.focus_range(self.db));
                    self.said.defs.push((span(expr), p));
                }
                // what a module's or a class's name holds: a function, a constant (`pd.read_csv`)
                if matches!(&*a.value, ast::Expr::Name(_)) {
                    self.value(expr);
                }
            }
            _ => {}
        }
        visitor::walk_expr(self, expr);
    }
}

/// Walks one file's statements for its classes.
struct Classes<'a, 'db> {
    reader: Reader<'a, 'db>,
    /// The name Atlas knows the file by, its path and its key.
    file: &'a str,
    path: &'a SystemPathBuf,
    key: String,
    out: Vec<Class>,
}

impl<'e> Visitor<'e> for Classes<'_, '_> {
    fn visit_stmt(&mut self, stmt: &'e ast::Stmt) {
        if let ast::Stmt::ClassDef(c) = stmt {
            let class = self.reader.class(c, self.file, self.path, &self.key);
            self.out.push(class);
        }
        visitor::walk_stmt(self, stmt);
    }

    /// A statement is never inside an expression.
    fn visit_expr(&mut self, _: &'e ast::Expr) {}
}

#[cfg(test)]
mod tests {
    use super::outer_classes;

    #[test]
    fn a_project_is_read_with_the_lowest_python_it_supports() {
        use super::lowest_version;
        assert_eq!(lowest_version(">=3.11").as_deref(), Some("3.11"));
        assert_eq!(lowest_version(">=3.10, <4").as_deref(), Some("3.10"));
        assert_eq!(lowest_version("~=3.12.1").as_deref(), Some("3.12"));
        assert_eq!(lowest_version("<4"), None);
    }

    #[test]
    fn a_type_is_the_classes_of_the_values_it_holds() {
        assert_eq!(outer_classes("ndarray[tuple[int], dtype[float64]]"), ["ndarray"]);
        assert_eq!(outer_classes("tuple[Figure, Axes]"), ["Figure", "Axes"]);
        assert_eq!(outer_classes("list[tuple[Station, float]]"), Vec::<String>::new());
        assert_eq!(outer_classes("tuple[Station, Store] | None"), ["Station", "Store", "None"]);
        assert_eq!(outer_classes("list[tuple[Station, ...]]"), ["Station"]);
        assert_eq!(outer_classes("list[Node] | None"), ["Node", "None"]);
        assert_eq!(outer_classes("dict[str, Series[Any]]"), ["Series"]);
        assert_eq!(outer_classes("dict[Mode, Plan]"), ["Plan"]);
        assert_eq!(outer_classes("dict[tuple[Mode, Level], list[Plan]] | None"), ["Plan", "None"]);
        assert_eq!(outer_classes("Counter[Mode]"), Vec::<String>::new());
    }

    /// A `type: ignore` with codes says the code knows, whatever the codes and wherever it stands
    /// among the comments of its line; the bare form and ty's own codes are ty's to read.
    #[test]
    fn a_type_ignore_with_codes_is_read_whatever_its_codes() {
        use super::ignores_with_codes;
        assert!(ignores_with_codes("# type: ignore[override]"));
        assert!(ignores_with_codes("#type:ignore[misc, override]"));
        assert!(ignores_with_codes("# noqa: E501 # type: ignore[override]  # reason"));
        assert!(!ignores_with_codes("# type: ignore"));
        assert!(!ignores_with_codes("# ty: ignore[invalid-method-override]"));
        assert!(!ignores_with_codes("# a type: ignore[override] in prose"));
    }

    /// The name of a file whose inference panics inside ty, as a fault of ty's would: ty asks for its
    /// rules while it reports a lint in it.
    pub(super) const PANICS: &str = "ty_fails_here.py";

    /// The facts ty gives for each of `files` (name, text), read as one project below a fresh
    /// directory: by each file's name, the calls it records, the values it types and the overrides
    /// it keeps the promise of, sorted.
    fn facts(name: &str, files: &[(&str, &str)]) -> std::collections::BTreeMap<String, Option<[Vec<String>; 3]>> {
        let root = std::env::temp_dir().join(format!("atlas-pytypes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src/demo")).expect("makes the package");
        std::fs::write(root.join("pyproject.toml"), "[project]\nname = \"demo\"\nversion = \"0\"\n").expect("writes the manifest");
        let listed: Vec<(String, std::path::PathBuf)> = files
            .iter()
            .map(|(file, text)| {
                let at = root.join("src/demo").join(file);
                std::fs::write(&at, text).expect("writes the module");
                (file.to_string(), at)
            })
            .collect();
        let repo = crate::language::read(&root, &crate::Options::default()).expect("reads the project");
        let types = super::Types::read(&repo, &root, &listed);
        let _ = std::fs::remove_dir_all(&root);
        listed
            .iter()
            .map(|(file, _)| {
                let said = types.of(file).map(|f| {
                    let mut said = [
                        f.callees.iter().map(|(r, c)| format!("{r:?} {c:?}")).collect::<Vec<_>>(),
                        f.values.iter().map(|(r, v)| format!("{r:?} {}", v.shown)).collect(),
                        f.keeps.iter().map(|(at, kept)| format!("{at} {kept}")).collect(),
                    ];
                    said.iter_mut().for_each(|s| s.sort());
                    said
                });
                (file.clone(), said)
            })
            .collect()
    }

    /// A panic inside ty on one file leaves that file untyped, and the rest is read as it is without
    /// it: what ty says of the other file is what it says when that file is read alone, also of a
    /// class whose override ty checks.
    #[test]
    fn a_panic_in_ty_leaves_its_file_untyped_and_the_rest_is_read() {
        let fine = "from pathlib import Path\n\n\nclass Base:\n    def size(self, p: Path) -> int:\n        return len(p.read_text())\n\n\nclass Kept(Base):\n    def size(self, p: Path) -> int:\n        return 0\n\n\ndef run() -> int:\n    return Kept().size(Path.home())\n";
        let failing = "count: int = \"many\"\n\n\ndef run() -> str:\n    return str(count)\n";
        let alone = facts("alone", &[("fine.py", fine)]);
        let both = facts("panics", &[("fine.py", fine), (PANICS, failing)]);
        assert_eq!(both.get(PANICS), Some(&None), "the file ty fails on is untyped");
        assert_eq!(both.get("fine.py"), alone.get("fine.py"));
        assert!(
            alone.get("fine.py").is_some_and(|f| f.as_ref().is_some_and(|[calls, _, keeps]| !calls.is_empty() && !keeps.is_empty())),
            "{alone:?}"
        );
    }
}
