//! The search path ty reads each file of a project with, so that an import goes to the file it names or to none
//! (`docs/reference/mathematics.md`, "An import names a file"; the rule itself is `python/imports.rs`).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use ruff_db::files::File;
use ruff_db::parsed::parsed_module;
use ruff_db::system::{System, SystemPathBuf};
use ty_module_resolver::{resolve_module, ImportingFile, ModuleName, SearchPathSettings};
use ty_python_semantic::Db;

use super::disk::ROOT;
use super::{keyed_as, program, resolved, standard, Setup, TyDb, Whose, MARKS, SOURCES};
use crate::python::imports::{Folders, Import, Named, SearchPath};
use crate::repo::Repo;

/// A file of the project with its imports, each with the file of the project it names, if it names one.
struct Importing {
    file: File,
    path: PathBuf,
    /// The folder ty names the file from (`named_from`).
    from: Option<PathBuf>,
    names: Vec<(Import, Option<Named>)>,
}

impl Importing {
    /// Whether a search path can have ty find `import`: it asks a relative one of the packages it names the file below.
    fn can_find(&self, import: &Import) -> bool {
        let package = self.path.ancestors().nth(import.level as usize).filter(|_| import.level > 0);
        package.is_none_or(|package| self.from.as_ref().is_some_and(|from| package != from && package.starts_with(from)))
    }
}

/// How the files of a project are read, each by a search path that names its imports right.
pub(super) struct Beside {
    /// The search path most files are read with.
    pub(super) search: SearchPathSettings,
    /// The file each import names, both by their keys, by its dotted name.
    pub(super) imports: HashMap<String, HashMap<String, String>>,
    /// The files no search path is right for, by their keys.
    pub(super) untyped: HashSet<String>,
}

/// What ty answers of a file's imports otherwise than the rule does.
#[derive(Clone, Default)]
struct Astray {
    /// Whether it finds another file than one of them names, or than one names in a file it follows them to.
    wrong: bool,
    /// How many it finds nothing for, of the file's own and in the files it follows them to.
    nothing: usize,
    /// The folders the names it answers otherwise are counted from, with those of what the file imports however far.
    from: BTreeSet<SystemPathBuf>,
}

/// What ty answers of an import of a file, beside what the import names.
struct Answer<'p> {
    import: &'p Import,
    named: Option<&'p Named>,
    found: Option<Named>,
    /// Whether what it finds is what the import names (`Paths::right`).
    right: bool,
}

impl<'p> Answer<'p> {
    /// The file of the project the import names.
    fn file(&self) -> Option<&'p Path> {
        self.named.map(|n| n.file.as_path())
    }
}

/// How many search paths are tried for a file, each with the folders first that the one before it left out.
const TRIED_AT_MOST: usize = 3;

/// The search paths the files of a project can be read with, each a program of `db`.
struct Paths<'d> {
    db: &'d TyDb,
    folders: Folders,
    files: Vec<Importing>,
    /// The files of the project each file imports, and those that import it, by their places in `files`.
    imported: Vec<Vec<usize>>,
    importers: Vec<Vec<usize>>,
}

impl TyDb {
    /// Give each of the project's `own` files the search path it is read with (`docs/reference/mathematics.md`, "An import
    /// names a file"), where `setup` has the project's. Most files are read with that path without the places on it that
    /// answer an import with another file than it names. A file for which that path is not right is read with one that puts
    /// first the folders its names are counted from, and the files that need the same folders share it; one for which no such
    /// path is right, with its home first and no other folder.
    pub(super) fn read_beside(&self, repo: &Repo, at: &Path, setup: &Setup, own: &[SystemPathBuf]) -> Beside {
        let paths = Paths::new(self, repo, at, setup, own);
        let files = &paths.files;
        let (search, most) = paths.without_clashes(&setup.whole());
        // the program that finds most of what a file imports, of those that find nothing wrong
        let mut best: Vec<Option<(usize, usize)>> = vec![None; files.len()];
        let mut tried: Vec<Vec<Vec<SystemPathBuf>>> = vec![vec![vec![]]; files.len()];
        // the files that are read with the same folders first
        let mut open: BTreeMap<Vec<SystemPathBuf>, Vec<usize>> = BTreeMap::from([(vec![], (0..files.len()).collect())]);
        while let Some((first, group)) = open.pop_first() {
            let extra_paths = first.iter().chain(&search.extra_paths).cloned().collect();
            let Some(program) = self.program_with(&self.with_above(&SearchPathSettings { extra_paths, ..search.clone() })) else {
                continue;
            };
            let mut astray = paths.astray(program, &group);
            for f in group {
                let Astray { wrong, nothing, from } = astray.remove(&f).unwrap_or_default();
                if !wrong && best[f].is_none_or(|(least, _)| nothing < least) {
                    best[f] = Some((nothing, program));
                }
                let next: Vec<SystemPathBuf> = from.iter().chain(first.iter().filter(|d| !from.contains(*d))).cloned().collect();
                let home = SystemPathBuf::from_path_buf(paths.folders.home(&files[f].path)).ok().filter(|_| best[f].is_none());
                let each = (tried[f].len() < TRIED_AT_MOST).then_some(next).into_iter().chain(home.map(|home| vec![home]));
                if let Some(next) = each.into_iter().find(|next| !tried[f].contains(next)) {
                    tried[f].push(next.clone());
                    open.entry(next).or_default().push(f);
                }
            }
        }
        let (mut reads, mut untyped) = (HashMap::new(), HashSet::new());
        for (f, best) in files.iter().zip(best) {
            match best {
                Some((_, program)) if program == most => {}
                Some((_, program)) => {
                    reads.insert(f.file, program);
                }
                None => {
                    eprintln!("{} is read without its types: no one search path names what it imports", f.path.display());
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
        Beside { search, imports, untyped }
    }
}

impl<'d> Paths<'d> {
    /// The project at `at`, a directory of the reading `repo`, whose own files are `own`, with what `setup` says of its path and
    /// its environment.
    fn new(db: &'d TyDb, repo: &Repo, at: &Path, setup: &Setup, own: &[SystemPathBuf]) -> Paths<'d> {
        let root = db.system.current_directory().as_std_path().to_path_buf();
        let held = repo.files_under(at, SOURCES).into_iter().filter_map(|p| Some(root.join(p.strip_prefix(at).ok()?)));
        // the places after the standard library are the environment's, and all but the project's own folders hold libraries
        let places = setup.places();
        let environment = places.iter().skip_while(|(_, whose)| *whose != Whose::Standard).skip(1).map(|(p, _)| p);
        let elsewhere: Vec<&PathBuf> = environment.filter(|p| !setup.editable.iter().any(|e| resolved(e.as_std_path()) == **p)).collect();
        let mut libraries = standard(setup.version);
        libraries.extend(elsewhere.iter().flat_map(|p| setup.env.offered(p)).filter(|(_, offer)| offer.regular));
        let library = |name: &str| libraries.contains_key(name);
        let each = |places: &[SystemPathBuf]| places.iter().map(|p| path_clean::clean(p.as_std_path())).collect();
        let (added, roots) = (each(&setup.search.extra_paths), each(&setup.search.src_roots));
        let path = SearchPath { added, roots, installed: each(&setup.editable) };
        let (mut read, mut imports) = (vec![], vec![]);
        for (file, path) in own.iter().filter_map(|p| Some((db.file(p)?, p.as_std_path().to_path_buf()))) {
            let parsed = parsed_module(db, db.program_file(file).python_file(db)).load(db);
            read.push(file);
            imports.push((path, Import::all(parsed.suite())));
        }
        let files = held.chain(own.iter().map(|p| p.as_std_path().to_path_buf()));
        let folders = Folders::new(root.clone(), files, path, &imports, &library);
        let mut below = named_below(&folders, &imports);
        // a library's code may lie beside the project, below the folder above it, and has its name from its own place there
        below.extend(elsewhere.into_iter().filter_map(|p| SystemPathBuf::from_path_buf(p.clone()).ok()));
        // a package that holds a wrapper is one to ty, also where a script in it takes a module beside it by its short name
        let packages = folders.beside_a_wrapper().filter_map(|d| SystemPathBuf::from_path_buf(d.clone()).ok());
        let _ = db.system.shown.set(below.into_iter().map(|d| (d, ROOT)).chain(packages.map(|d| (d, MARKS[0]))).collect());
        let known: RefCell<HashMap<(String, PathBuf), bool>> = RefCell::default();
        let loaded = |name: &str, folder: &Path| {
            *known.borrow_mut().entry((name.to_string(), folder.to_path_buf())).or_insert_with(|| {
                let Ok(folder) = SystemPathBuf::from_path_buf(folder.to_path_buf()) else { return false };
                db.module_in(&SearchPathSettings::new(vec![folder]), name).is_some_and(|f| f.path(db).is_vendored_path())
            })
        };
        let files: Vec<Importing> = read
            .into_iter()
            .zip(imports)
            .map(|(file, (path, imports))| {
                let from = named_from(&folders, &path);
                let counted = |n: Named| Named { from: from.clone().unwrap_or(n.from), file: n.file };
                let named = |i: &Import| {
                    let named = folders.named(&path, i, &library, &loaded)?;
                    Some(if i.level > 0 { counted(named) } else { named })
                };
                let names = imports.into_iter().map(|i| (named(&i), i)).map(|(named, i)| (i, named)).collect();
                Importing { file, path, from, names }
            })
            .collect();
        let place: HashMap<&Path, usize> = files.iter().enumerate().map(|(i, f)| (f.path.as_path(), i)).collect();
        let imported: Vec<Vec<usize>> = files
            .iter()
            .map(|f| {
                let named: BTreeSet<usize> = f.names.iter().filter_map(|(_, n)| place.get(n.as_ref()?.file.as_path()).copied()).collect();
                named.into_iter().collect()
            })
            .collect();
        let mut importers = vec![vec![]; files.len()];
        for (f, named) in imported.iter().enumerate() {
            named.iter().for_each(|n| importers[*n].push(f));
        }
        Paths { db, folders, files, imported, importers }
    }

    /// Where ty finds `import` in `file`, read as the program numbered `program`: its file, and the folder its name is counted
    /// from.
    fn found(&self, program: usize, file: File, import: &Import) -> Option<Named> {
        let db = self.db;
        let importing = ImportingFile::ResolverFile(self::program(db, program, ()).program_file(db, file).resolver_file(db));
        let name = (!import.name.is_empty()).then_some(import.name.as_str());
        let name = ModuleName::from_identifier_parts(db, importing, name, import.level).ok()?;
        let file = PathBuf::from(resolve_module(db, importing, &name)?.file(db)?.path(db).as_str());
        let package = file.file_stem().is_some_and(|s| s == "__init__");
        let from = file.ancestors().nth(name.components().count() + usize::from(package)).map(Path::to_path_buf).unwrap_or_default();
        Some(Named { file, from })
    }

    /// Whether what ty finds for an import is what it names, `named`: that file or a stub of its module, and where it names no
    /// file of the project, none of those but a stub of a library's.
    fn right(&self, found: &Named, named: Option<&Named>) -> bool {
        // a stub is of the module beside it, and in a package of stubs, `kit-stubs`, of the module of `kit`
        let below = found.file.strip_prefix(&found.from).unwrap_or(&found.file).with_extension("");
        let (top, rest) = below.to_str().map(|p| p.split_at(p.find(std::path::MAIN_SEPARATOR).unwrap_or(p.len()))).unwrap_or_default();
        let of = top.strip_suffix("-stubs").map(|kit| found.from.join(format!("{kit}{rest}")));
        match named {
            Some(named) => keyed_as(&of.unwrap_or_else(|| found.file.with_extension(""))) == keyed_as(&named.file.with_extension("")),
            None => of.is_some() || !self.folders.holds(&found.file),
        }
    }

    /// The imports of the file at `f` that ty, reading as the program numbered `program`, answers otherwise than the rule. One of
    /// which it finds nothing is not among them where another import of the file names the same file and is found:
    /// `from .harness import ..` and, where that fails, `from harness import ..` are one import written twice.
    fn otherwise(&self, program: usize, f: usize) -> Vec<Answer<'_>> {
        let f = &self.files[f];
        let answers = f.names.iter().map(|(import, named)| {
            let (found, named) = (self.found(program, f.file, import), named.as_ref());
            let right = found.as_ref().is_some_and(|found| self.right(found, named));
            Answer { import, named, found, right }
        });
        let mut each: Vec<Answer> = answers.collect();
        let had: HashSet<&Path> = each.iter().filter(|a| a.right).filter_map(Answer::file).collect();
        each.retain(|a| !a.right && (a.found.is_some() || a.file().is_some_and(|file| !had.contains(file))));
        each
    }

    /// What ty, reading as the program numbered `program`, answers otherwise for the files of `group`. A file it does not find
    /// brings none of its own imports in. A file for which it answers as the rule does is not among them.
    fn astray(&self, program: usize, group: &[usize]) -> HashMap<usize, Astray> {
        let among = reached(group, &self.imported, |_| true);
        let each: Vec<(usize, Vec<Answer>)> = among.iter().map(|f| (*f, self.otherwise(program, *f))).collect();
        let mut followed = vec![vec![]; self.files.len()];
        for (f, otherwise) in &each {
            let missed: HashSet<&Path> = otherwise.iter().filter_map(Answer::file).collect();
            let found = self.imported[*f].iter().filter(|n| !missed.contains(self.files[**n].path.as_path()));
            found.for_each(|n| followed[*n].push(*f));
        }
        let mut out: HashMap<usize, Astray> = HashMap::new();
        for (f, otherwise) in each.into_iter().filter(|(_, otherwise)| !otherwise.is_empty()) {
            let nothing = otherwise.iter().filter(|a| a.found.is_none()).count();
            for importing in reached(&[f], &followed, |_| true) {
                let astray = out.entry(importing).or_default();
                astray.wrong |= nothing < otherwise.len();
                astray.nothing += nothing;
            }
            let sought = otherwise.iter().filter(|a| self.files[f].can_find(a.import));
            let from: BTreeSet<SystemPathBuf> = sought.filter_map(|a| SystemPathBuf::from_path_buf(a.named?.from.clone()).ok()).collect();
            for importing in reached(&[f], &self.importers, |i| among.contains(&i)) {
                out.entry(importing).or_default().from.extend(from.iter().cloned());
            }
        }
        out
    }

    /// The search path `search` without the places on it that answer an import with another file than it names, and the program
    /// that reads with it.
    fn without_clashes(&self, search: &SearchPathSettings) -> (SearchPathSettings, usize) {
        let (mut search, mut program) = (search.clone(), 0);
        loop {
            let places: Vec<PathBuf> =
                search.extra_paths.iter().chain(&search.src_roots).map(|p| path_clean::clean(p.as_std_path())).collect();
            let wrong = (0..self.files.len()).flat_map(|f| self.otherwise(program, f)).filter(|a| a.found.is_some());
            // the place that answered, and with it each that answers once that one is gone
            let clashes: HashSet<PathBuf> = wrong.flat_map(|a| self.folders.before(&places, a.import, a.named)).collect();
            let kept = |each: &[SystemPathBuf]| -> Vec<SystemPathBuf> {
                each.iter().filter(|p| !clashes.contains(&path_clean::clean(p.as_std_path()))).cloned().collect()
            };
            let next = SearchPathSettings { extra_paths: kept(&search.extra_paths), src_roots: kept(&search.src_roots), ..search.clone() };
            if next.extra_paths.len() + next.src_roots.len() == places.len() {
                return (search, program);
            }
            let Some(with) = self.db.program_with(&self.db.with_above(&next)) else { return (search, program) };
            (search, program) = (next, with);
        }
    }
}

/// What `from` and what they lead to lead to by `next`, `from` among them, through those `within` says.
fn reached(from: &[usize], next: &[Vec<usize>], within: impl Fn(usize) -> bool) -> BTreeSet<usize> {
    let (mut seen, mut open): (BTreeSet<usize>, Vec<usize>) = (from.iter().copied().collect(), from.to_vec());
    while let Some(f) = open.pop() {
        open.extend(next[f].iter().copied().filter(|n| within(*n) && seen.insert(*n)));
    }
    seen
}

/// Whether ty can name the file at `file` from `folder`: each folder on the way, and the file, has a name an import can write.
fn names(folder: &Path, file: &Path) -> bool {
    let below = file.strip_prefix(folder).map(|p| p.with_extension("")).unwrap_or_default();
    below.iter().all(|p| p.to_str().and_then(ModuleName::new).is_some())
}

/// The folder ty names `file` from: its home, or where a folder on the way has a name no import can write (`2_wind`), the
/// highest folder below it from which it can name the file. A file whose own name none can write (`2_study.py`) it does not name.
fn named_from(folders: &Folders, file: &Path) -> Option<PathBuf> {
    let home = folders.home(file);
    let above: Vec<&Path> = file.ancestors().skip(1).take_while(|d| d.starts_with(&home)).collect();
    above.into_iter().rev().find(|d| names(d, file)).map(Path::to_path_buf)
}

/// The folders ty is to take for ones that modules are named from: the one each file that imports relatively is named from, and
/// each with an `__init__.py` that holds a name which a file in it imports as a script beside it does, and only so.
fn named_below(folders: &Folders, imports: &[(PathBuf, Vec<Import>)]) -> HashSet<SystemPathBuf> {
    let mut below = HashSet::new();
    for (file, imports) in imports {
        let named = |i: &Import| folders.named(file, i, &|_| false, &|_, _| false);
        let (relative, absolute): (Vec<&Import>, Vec<&Import>) = imports.iter().partition(|i| i.level > 0);
        below.extend(named_from(folders, file).filter(|_| !relative.is_empty()));
        let relative: HashSet<PathBuf> = relative.into_iter().filter_map(|i| Some(named(i)?.file)).collect();
        let beside = absolute.into_iter().filter_map(named).filter(|n| !relative.contains(&n.file)).map(|n| n.from);
        below.extend(beside.filter(|d| folders.is_marked(d)));
    }
    below.into_iter().filter_map(|d| SystemPathBuf::from_path_buf(d).ok()).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// How ty reads a project: how many of its files with another search path than most, how many without their types, and with
    /// how many search paths it was asked.
    #[derive(Debug, PartialEq)]
    struct Read {
        apart: usize,
        untyped: usize,
        asked: usize,
    }

    /// The files of `files` (path, text) read as the project in a folder called `project`, below a fresh directory.
    fn read(project: &str, files: &[(String, String)]) -> Read {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let at = std::env::temp_dir().join(format!("atlas-apart-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed)));
        let root = at.join(project);
        let mut own = vec![];
        for (path, text) in files {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().expect("a file lies in a folder")).expect("makes the folder");
            std::fs::write(&file, text.replace("ROOT", &root.to_string_lossy())).expect("writes the file");
            own.extend((path.ends_with(".py") || path.ends_with(".ipynb")).then(|| (path.clone(), file)));
        }
        let repo = crate::language::read(&root, &crate::Options::default()).expect("reads the project");
        let ty = super::super::Ty::new(&repo, &root, &own, None).expect("the project is there");
        let _ = std::fs::remove_dir_all(&at);
        let (apart, _) = ty.db.reads.get().expect("each file has its search path");
        let asked = ty.db.programs.read().expect("no reading of a program panics").len();
        let untyped = ty.failed.borrow().len();
        Read { apart: apart.len(), untyped, asked }
    }

    /// A project of folders that name nothing of one another.
    #[derive(Clone, Copy, Debug)]
    struct Form {
        /// The project's folder.
        project: &'static str,
        /// The folders' names.
        names: [&'static str; 3],
        /// Whether the folders are on the search path the project configures.
        configured: bool,
        /// Whether the project and a package of it are installed in its own environment, to be edited.
        installed: bool,
        /// Whether the root holds a module of the name each folder has.
        root: bool,
        /// Whether the folders hold an `__init__.py`.
        marked: bool,
        /// Whether what stands beside a file is imported relatively, and by its short name where that fails.
        either: bool,
    }

    impl Form {
        fn every() -> Vec<Form> {
            let mut out = vec![];
            for names in [["one", "two", "three"], ["1_one", "2 two", "class"]] {
                for project in ["course", "a course", "utils"] {
                    for n in 0..32 {
                        let on = |bit: u32| n >> bit & 1 == 1;
                        let form = Form { project, names, configured: on(0), installed: on(1), root: on(2), marked: on(3), either: on(4) };
                        // the script of a package takes the root's module of the name, so its folder names the root
                        out.extend((!form.root || !(form.marked || form.either)).then_some(form));
                    }
                }
            }
            out
        }

        /// The project with the folders `names`.
        fn files(&self, names: &[&str]) -> Vec<(String, String)> {
            let cell = "{\"cells\": [{\"cell_type\": \"code\", \"execution_count\": null, \"metadata\": {}, \"outputs\": [], \"source\": \"import utils\"}], \"metadata\": {}, \"nbformat\": 4, \"nbformat_minor\": 4}";
            let paths = if self.configured { format!("\n[tool.ty.environment]\nextra-paths = {names:?}\n") } else { String::new() };
            let manifest = format!("[project]\nname = \"course\"\nversion = \"0.1.0\"\nrequires-python = \">=3.13\"\n{paths}");
            let mut files = vec![("pyproject.toml".to_string(), manifest)];
            files.extend(self.root.then(|| ("utils.py".to_string(), String::new())));
            let site = if cfg!(windows) { "Lib/site-packages" } else { "lib/python3.13/site-packages" };
            let home = "home = /usr/bin\nversion_info = 3.13.0\ninclude-system-site-packages = false\n";
            for (path, text) in [("pyvenv.cfg", home), (&format!("{site}/_course.pth"), "ROOT\nROOT/libs/kit\n")] {
                files.extend(self.installed.then(|| (format!(".venv/{path}"), text.to_string())));
            }
            files.extend(self.installed.then(|| ("libs/kit/thing.py".to_string(), String::new())));
            let either = |relative: &str, short: &str| match self.either {
                true => format!("try:\n    {relative}\nexcept ImportError:\n    {short}\n"),
                false => format!("{short}\n"),
            };
            for d in names {
                let mut add = |path: &str, text: &str| files.push((format!("{d}/{path}"), text.to_string()));
                add("utils.py", "");
                let study = either("from .exercises.study import study", "from exercises.study import study");
                // a script by a name an import can write, and by one it cannot
                for script in ["run.py", "2_run.py"] {
                    let thing = if self.installed { "import thing\n" } else { "" };
                    add(script, &(either("from . import utils", "import utils") + &study + thing));
                }
                // installed, the root is on the path of every file, and goes before the folder for a file deeper in it
                if !(self.installed && self.root) {
                    add("deep/again.py", "import utils\n");
                }
                add("book.ipynb", cell);
                add("exercises/__init__.py", "");
                add("exercises/harness.py", "");
                add("exercises/study.py", "from .harness import harness\n");
                if self.either {
                    add("exercises/both.py", &either("from .harness import harness", "from harness import harness"));
                }
                if self.marked {
                    add("__init__.py", "");
                }
            }
            files
        }
    }

    /// A module that wraps the library of its name, one of the standard library or another, asks for no search path more: not for
    /// itself, nor for a file beside it that imports the library, nor for a script in a folder with a module of its own by that name.
    #[test]
    fn a_wrapper_is_read_with_the_search_path_of_the_others() {
        let own = |marked: bool| {
            let mut files =
                vec![("pyproject.toml", "[project]\nname = \"course\"\nversion = \"0.1.0\"\n"), ("main.py", "import app.redis, app.tasks")];
            files.extend([
                ("app/redis.py", "import redis"),
                ("app/tasks.py", "import redis"),
                ("app/queue.py", "import queue"),
                ("one/redis.py", ""),
                ("one/run.py", "import redis"),
            ]);
            files.extend(marked.then_some(("app/__init__.py", "")));
            read("course", &files.into_iter().map(|(path, text)| (path.to_string(), text.to_string())).collect::<Vec<_>>())
        };
        assert_eq!([own(false), own(true)].map(|r| (r.apart, r.untyped)), [(0, 0); 2]);
    }

    /// Folders that name nothing of one another are read with one search path, whatever each and the root are called, and one
    /// more of them asks for no search path more: each is a program of ty that reads the libraries again.
    #[test]
    fn folders_that_name_nothing_of_one_another_are_read_with_one_search_path() {
        let forms = Form::every();
        let at_once = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::thread::scope(|s| {
            for some in forms.chunks(forms.len().div_ceil(at_once)) {
                s.spawn(move || {
                    for form in some {
                        let [two, three] = [2, 3].map(|n| read(form.project, &form.files(&form.names[..n])));
                        assert_eq!((three.apart, three.untyped), (0, 0), "{form:?}");
                        assert_eq!(two, three, "{form:?}");
                    }
                });
            }
        });
    }
}
