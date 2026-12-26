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

use super::{keyed_as, program, resolved, standard, Offer, Setup, TyDb, Whose, SOURCES};
use crate::python::imports::{gives, puts, Folders, Import, Named, SearchPath, Span};
use crate::repo::Repo;

/// A file of the project with its imports, each with the file of the project it names, if it names one.
struct Importing {
    file: File,
    path: PathBuf,
    /// The folder ty names the file from (`named_from`).
    from: Option<PathBuf>,
    names: Vec<(Import, Option<Named>)>,
    /// The folders it puts on the path Python looks for a module in, by where it writes them.
    puts: Vec<Span>,
}

impl Importing {
    /// Whether a search path can have ty find `import`: it asks a relative one of the packages it names the file below.
    fn can_find(&self, import: &Import) -> bool {
        let package = self.path.ancestors().nth(import.level as usize).filter(|_| import.level > 0);
        package.is_none_or(|package| self.from.as_ref().is_some_and(|from| package != from && package.starts_with(from)))
    }
}

/// What is known of the files of a project once each has the search path it is read with.
pub(super) struct Beside {
    /// The file of the project each import is known to name, both by their keys, by its dotted name.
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

/// The search paths the files of a project can be read with, each a program of its database.
pub(super) struct Paths {
    folders: Folders,
    /// The modules of the standard library and those the environment holds whole, and the places it has for others.
    libraries: BTreeMap<String, Offer>,
    elsewhere: Vec<PathBuf>,
    files: Vec<Importing>,
    /// The search path most files are read with, and for each file the folders that go before it where that is read, with how much
    /// of what it imports that does not find, if any path is right for it.
    pub(super) search: SearchPathSettings,
    first: Vec<Option<(usize, Vec<SystemPathBuf>)>>,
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
    pub(super) fn read_beside(&self, repo: &Repo, at: &Path, setup: &Setup, own: &[SystemPathBuf]) -> (Paths, Beside) {
        let mut paths = Paths::new(self, repo, at, setup, own);
        let most = paths.without_clashes(self);
        let files = &paths.files;
        // the program that finds most of what a file imports, of those that find nothing wrong
        let mut best: Vec<Option<(usize, usize, Vec<SystemPathBuf>)>> = vec![None; files.len()];
        let mut tried: Vec<Vec<Vec<SystemPathBuf>>> = vec![vec![vec![]]; files.len()];
        // the files that are read with the same folders first
        let mut open: BTreeMap<Vec<SystemPathBuf>, Vec<usize>> = BTreeMap::from([(vec![], (0..files.len()).collect())]);
        while let Some((first, group)) = open.pop_first() {
            let Some(program) = self.program_with(&self.with_above(&paths.path(&first, &[]))) else { continue };
            let mut astray = paths.astray(self, program, &group);
            for f in group {
                let Astray { wrong, nothing, from } = astray.remove(&f).unwrap_or_default();
                if !wrong && best[f].as_ref().is_none_or(|(least, ..)| nothing < *least) {
                    best[f] = Some((nothing, program, first.clone()));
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
        for (f, best) in files.iter().zip(&best) {
            match best {
                Some((_, program, _)) if *program == most => {}
                Some((_, program, _)) => {
                    reads.insert(f.file, *program);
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
                // what a folder off the search path holds may be a library's name too: it is the project's where ty finds the
                // definition of what the file takes there
                let known = |named: &&Named| paths.folders.is_on_path(&named.from);
                let absolute = f.names.iter().filter(|(import, _)| import.level == 0);
                let named = absolute.filter_map(|(import, n)| Some((import.name.clone(), keyed_as(&n.as_ref().filter(known)?.file))));
                (keyed_as(&f.path), named.collect())
            })
            .collect();
        let _ = self.reads.set((reads, most));
        paths.first = best.into_iter().map(|best| best.map(|(nothing, _, first)| (nothing, first))).collect();
        (paths, Beside { imports, untyped })
    }

    /// Have the files of `paths` find what the folders `put` hold, each beside the file that puts it on the path Python looks for a
    /// module in, and give those that are read otherwise for it. A file that finds a name there, or leads to one that does, is read
    /// with the search path it has without them, and after all its places, the libraries among them, the folders those names are
    /// in. Files share one such path, with all of those folders. Where that answers an import with another file than it names, a
    /// file is read with its own of them, and then with those after the folders above it: ty asks what is above a file after the
    /// whole path, so a `utils` that stands there and in a place too is found there with that path alone. Where each such path has
    /// another file for a name, it is read without them.
    pub(super) fn put(
        &mut self,
        paths: &mut Paths,
        put: &[(PathBuf, PathBuf)],
        imports: &mut HashMap<String, HashMap<String, String>>,
    ) -> Vec<PathBuf> {
        let last = paths.put(self, put, imports);
        let all: Vec<SystemPathBuf> = last.values().flatten().collect::<BTreeSet<_>>().into_iter().cloned().collect();
        let own = |f: usize| -> [Vec<SystemPathBuf>; 2] {
            let around = paths.folders.around(&paths.files[f].path).into_iter().filter_map(|d| SystemPathBuf::from_path_buf(d).ok());
            [last[&f].iter().cloned().collect(), around.chain(last[&f].iter().cloned()).collect()]
        };
        let mut open: BTreeMap<(Vec<SystemPathBuf>, Vec<SystemPathBuf>), Vec<usize>> = BTreeMap::new();
        for f in last.keys() {
            if let Some((_, first)) = &paths.first[*f] {
                open.entry((first.clone(), all.clone())).or_default().push(*f);
            }
        }
        let mut out = vec![];
        while let Some(((first, places), group)) = open.pop_first() {
            let Some(program) = self.program_with(&self.with_above(&paths.path(&first, &places))) else { continue };
            let astray = paths.astray(self, program, &group);
            for f in group {
                let least = paths.first[f].as_ref().map_or(0, |(nothing, _)| *nothing);
                if astray.get(&f).is_none_or(|astray| !astray.wrong && astray.nothing <= least) {
                    self.reads.get_mut().into_iter().for_each(|(reads, _)| reads.extend([(paths.files[f].file, program)]));
                    out.push(paths.files[f].path.clone());
                    continue;
                }
                let [own, around] = own(f);
                let next = if places == all && own != all { own } else { around };
                if next != places {
                    open.entry((first.clone(), next)).or_default().push(f);
                }
            }
        }
        out
    }
}

impl Paths {
    /// The project at `at`, a directory of the reading `repo`, whose own files are `own`, with what `setup` says of its path and
    /// its environment.
    fn new(db: &TyDb, repo: &Repo, at: &Path, setup: &Setup, own: &[SystemPathBuf]) -> Paths {
        let root = db.system.current_directory().as_std_path().to_path_buf();
        let held = repo.files_under(at, SOURCES).into_iter().filter_map(|p| Some(root.join(p.strip_prefix(at).ok()?)));
        // the places after the standard library are the environment's, and all but the project's own folders hold libraries
        let places = setup.places();
        let environment = places.iter().skip_while(|(_, whose)| *whose != Whose::Standard).skip(1).map(|(p, _)| p);
        let of_libraries = environment.filter(|p| !setup.editable.iter().any(|e| resolved(e.as_std_path()) == **p));
        let elsewhere: Vec<PathBuf> = of_libraries.cloned().collect();
        let mut libraries = standard(setup.version);
        libraries.extend(elsewhere.iter().flat_map(|p| setup.env.offered(p)).filter(|(_, offer)| offer.regular));
        let library = |name: &str| libraries.contains_key(name);
        let each = |places: &[SystemPathBuf]| places.iter().map(|p| path_clean::clean(p.as_std_path())).collect();
        let (added, roots) = (each(&setup.search.extra_paths), each(&setup.search.src_roots));
        let path = SearchPath { added, roots, installed: each(&setup.editable) };
        let (mut read, mut imports, mut put) = (vec![], vec![], vec![]);
        for (file, path) in own.iter().filter_map(|p| Some((db.file(p)?, p.as_std_path().to_path_buf()))) {
            let parsed = parsed_module(db, db.program_file(file).python_file(db)).load(db);
            read.push(file);
            put.push(puts(parsed.suite()));
            imports.push((path, Import::all(parsed.suite())));
        }
        let files = held.chain(own.iter().map(|p| p.as_std_path().to_path_buf()));
        let folders = Folders::new(root.clone(), files, path, &imports, &library);
        let mut below = named_below(&folders, &imports);
        // a library's code may lie beside the project, below the folder above it, and has its name from its own place there
        below.extend(elsewhere.iter().filter_map(|p| SystemPathBuf::from_path_buf(p.clone()).ok()));
        let _ = db.system.roots.set(below);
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
            .zip(put)
            .map(|((file, (path, imports)), puts)| {
                let from = named_from(&folders, &path);
                let counted = |n: Named| Named { from: from.clone().unwrap_or(n.from), file: n.file };
                let named = |i: &Import| {
                    let named = folders.named(&path, i, &library, &loaded)?;
                    Some(if i.level > 0 { counted(named) } else { named })
                };
                let names = imports.into_iter().map(|i| (named(&i), i)).map(|(named, i)| (i, named)).collect();
                Importing { file, path, from, names, puts }
            })
            .collect();
        let mut out =
            Paths { folders, libraries, elsewhere, files, search: setup.whole(), first: vec![], imported: vec![], importers: vec![] };
        out.lead();
        out
    }

    /// Say which files each file imports, and which import it, by what its imports name.
    fn lead(&mut self) {
        let place: HashMap<&Path, usize> = self.files.iter().enumerate().map(|(i, f)| (f.path.as_path(), i)).collect();
        let named = |f: &Importing| -> BTreeSet<usize> {
            f.names.iter().filter_map(|(_, n)| place.get(n.as_ref()?.file.as_path()).copied()).collect()
        };
        let imported: Vec<Vec<usize>> = self.files.iter().map(|f| named(f).into_iter().collect()).collect();
        self.importers = vec![vec![]; imported.len()];
        for (f, named) in imported.iter().enumerate() {
            named.iter().for_each(|n| self.importers[*n].push(f));
        }
        self.imported = imported;
    }

    /// The search path most files are read with, the folders `first` before it, and `last` after all its places, the libraries among
    /// them.
    fn path(&self, first: &[SystemPathBuf], last: &[SystemPathBuf]) -> SearchPathSettings {
        let extra_paths = [first, &self.search.extra_paths].concat();
        let site_packages_paths = [&self.search.site_packages_paths, last].concat();
        SearchPathSettings { extra_paths, site_packages_paths, ..self.search.clone() }
    }

    /// The folders the files put on the path Python looks for a module in, each by its file and where that writes it.
    pub(super) fn puts(&self) -> Vec<(PathBuf, Span)> {
        self.files.iter().flat_map(|f| f.puts.iter().map(|at| (f.path.clone(), *at))).collect()
    }

    /// Whether a library has the module `name`, a dotted name: one that holds all of its first part, or a portion of that, as of
    /// `google.cloud` where no library has a `google/__init__.py`, so that a place with a `google` too is not asked for it.
    fn library(&self, name: &str) -> bool {
        let portion = || self.elsewhere.iter().map(|p| p.join(name.replace('.', "/")));
        let is_there = |p: PathBuf| p.is_dir() || SOURCES.iter().any(|e| p.with_extension(e).is_file());
        self.libraries.contains_key(name.split('.').next().unwrap_or(name)) || name.contains('.') && portion().any(is_there)
    }

    /// Say what the files import once the folders `put` are on the path, each beside the file that puts it there; in `imports`, as
    /// `Beside::imports`, what they find in those folders by an absolute import. Of each file that finds a name there that it finds
    /// nowhere without them, or that leads to one that does, the folders those names are in.
    fn put(
        &mut self,
        db: &TyDb,
        put: &[(PathBuf, PathBuf)],
        imports: &mut HashMap<String, HashMap<String, String>>,
    ) -> BTreeMap<usize, BTreeSet<SystemPathBuf>> {
        let code = |file: File| parsed_module(db, db.program_file(file).python_file(db)).load(db);
        let given: RefCell<HashMap<PathBuf, Option<HashSet<String>>>> = RefCell::default();
        let gives = |file: &Path, name: &str| {
            let names = |path: &PathBuf| gives(code(db.file(&SystemPathBuf::from_path_buf(path.clone()).ok()?)?).suite());
            given.borrow_mut().entry(file.to_path_buf()).or_insert_with_key(names).as_ref().is_none_or(|names| names.contains(name))
        };
        let read: Vec<_> = self.files.iter().map(|f| (f.path.as_path(), &f.names[..], Import::used(code(f.file).suite()))).collect();
        let found = self.folders.put(&read, put, &|name| self.library(name), &gives);
        let mut from: BTreeMap<usize, BTreeSet<SystemPathBuf>> = BTreeMap::new();
        for (f, i, named) in found {
            let Importing { path, names, .. } = &mut self.files[f];
            imports.entry(keyed_as(path)).or_default().entry(names[i].0.name.clone()).or_insert_with(|| keyed_as(&named.file));
            if names[i].1.is_none() {
                from.entry(f).or_default().extend(SystemPathBuf::from_path_buf(named.from.clone()));
                names[i].1 = Some(named);
            }
        }
        // a package on the way to a module that is found nowhere is no answer to the import
        self.files.iter_mut().for_each(|f| f.names.retain(|(import, named)| named.is_some() || !import.is_passed()));
        self.lead();
        let mut last: BTreeMap<usize, BTreeSet<SystemPathBuf>> = BTreeMap::new();
        for (f, folders) in &from {
            reached(&[*f], &self.importers, |_| true).into_iter().for_each(|f| last.entry(f).or_default().extend(folders.iter().cloned()));
        }
        last
    }

    /// Where ty finds `import` in `file`, read as the program numbered `program`: its file, and the folder its name is counted
    /// from.
    fn found(&self, db: &TyDb, program: usize, file: File, import: &Import) -> Option<Named> {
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

    /// The imports of the file at `f` that ty, reading as the program numbered `program`, answers otherwise than the rule.
    fn otherwise(&self, db: &TyDb, program: usize, f: usize) -> Vec<Answer<'_>> {
        let f = &self.files[f];
        let answers = f.names.iter().map(|(import, named)| {
            let (found, named) = (self.found(db, program, f.file, import), named.as_ref());
            let right = found.as_ref().is_some_and(|found| self.right(found, named));
            Answer { import, named, found, right }
        });
        answers.filter(|a| !a.right && (a.found.is_some() || a.named.is_some())).collect()
    }

    /// What ty, reading as the program numbered `program`, answers otherwise for the files of `group`. A file it does not find
    /// brings none of its own imports in. A file for which it answers as the rule does is not among them.
    fn astray(&self, db: &TyDb, program: usize, group: &[usize]) -> HashMap<usize, Astray> {
        let among = reached(group, &self.imported, |_| true);
        let each: Vec<(usize, Vec<Answer>)> = among.iter().map(|f| (*f, self.otherwise(db, program, *f))).collect();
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

    /// Take off the search path the places that answer an import with another file than it names, and give the program that reads
    /// with it.
    fn without_clashes(&mut self, db: &TyDb) -> usize {
        let mut program = 0;
        loop {
            let search = &self.search;
            let places: Vec<PathBuf> =
                search.extra_paths.iter().chain(&search.src_roots).map(|p| path_clean::clean(p.as_std_path())).collect();
            let wrong = (0..self.files.len()).flat_map(|f| self.otherwise(db, program, f)).filter(|a| a.found.is_some());
            // the place that answered, and with it each that answers once that one is gone
            let clashes: HashSet<PathBuf> = wrong.flat_map(|a| self.folders.before(&places, a.import, a.named)).collect();
            let kept = |each: &[SystemPathBuf]| -> Vec<SystemPathBuf> {
                each.iter().filter(|p| !clashes.contains(&path_clean::clean(p.as_std_path()))).cloned().collect()
            };
            let next = SearchPathSettings { extra_paths: kept(&search.extra_paths), src_roots: kept(&search.src_roots), ..search.clone() };
            if next.extra_paths.len() + next.src_roots.len() == places.len() {
                return program;
            }
            let Some(with) = db.program_with(&db.with_above(&next)) else { return program };
            (self.search, program) = (next, with);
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
/// each with an `__init__.py` that holds a name which a file in it imports as a script beside it does.
fn named_below(folders: &Folders, imports: &[(PathBuf, Vec<Import>)]) -> HashSet<SystemPathBuf> {
    let mut below = HashSet::new();
    for (file, imports) in imports {
        let named = |i: &Import| folders.named(file, i, &|_| false, &|_, _| false);
        let (relative, absolute): (Vec<&Import>, Vec<&Import>) = imports.iter().partition(|i| i.level > 0);
        below.extend(named_from(folders, file).filter(|_| !relative.is_empty()));
        let beside = absolute.into_iter().filter_map(named).map(|n| n.from);
        below.extend(beside.filter(|d| folders.is_marked(d)));
    }
    below.into_iter().filter(|d| folders.is_asked(d)).filter_map(|d| SystemPathBuf::from_path_buf(d).ok()).collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use crate::repo::Repo;

    /// How ty reads a project: how many of its files with another search path than most, how many without their types, and with
    /// how many search paths it was asked.
    #[derive(Debug, PartialEq)]
    struct Read {
        apart: usize,
        untyped: usize,
        asked: usize,
    }

    /// The files of `files` (path, text) read as the project in a folder called `project`, below a fresh directory. A folder that a
    /// file puts on the path Python looks for a module in is written from the project's root, as it is.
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
        let mut ty = super::super::Ty::new(&repo, &root, &own, None).expect("the project is there");
        let folder = |(file, at): (PathBuf, (usize, usize))| {
            let text = std::fs::read_to_string(&file).expect("the file is there");
            (file, Repo::real(&root).join(text[at.0..at.1].trim_matches('"')))
        };
        ty.put(&ty.puts().into_iter().map(folder).collect::<Vec<_>>());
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
                // no notebook in a package is read
                if !self.marked {
                    add("book.ipynb", cell);
                }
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

    /// Folders that name nothing of one another are read with one search path, whatever each and the root are called, and one
    /// more of them asks for no search path more: each is a program of ty that reads the libraries again. But for a package off
    /// the search path whose name no import can write, whose files have their types all the same.
    #[test]
    fn folders_that_name_nothing_of_one_another_are_read_with_one_search_path() {
        let forms = Form::every();
        let at_once = std::thread::available_parallelism().map_or(1, |n| n.get());
        std::thread::scope(|s| {
            for some in forms.chunks(forms.len().div_ceil(at_once)) {
                s.spawn(move || {
                    for form in some {
                        let [two, three] = [2, 3].map(|n| read(form.project, &form.files(&form.names[..n])));
                        assert_eq!(three.untyped, 0, "{form:?}");
                        if !form.marked || form.configured || form.names[0] == "one" {
                            assert_eq!((three.apart, two), (0, three), "{form:?}");
                        }
                    }
                });
            }
        });
    }

    /// Folders that code puts on the path are read with one search path more, however many there are, where none has a name of
    /// another; of those that have the same names, each has one of its own. Scripts that put one folder on the path share it.
    #[test]
    fn folders_the_code_puts_on_the_path_share_a_search_path_where_their_names_do_not_clash() {
        // the search paths beside the one most files are read with, of lessons that each put a folder on the path which has a module
        let more = |lessons: &[(&str, &str)]| {
            let manifest = "[project]\nname = \"course\"\nversion = \"0.1.0\"\n".to_string();
            let each = lessons.iter().enumerate().flat_map(|(i, (kit, module))| {
                let run = format!("import sys\n\nsys.path.append(\"{kit}\")\nimport {module}\n");
                [(format!("lesson{i}/run.py"), run), (format!("{kit}/{module}.py"), String::new())]
            });
            let files: Vec<(String, String)> = std::iter::once(("pyproject.toml".to_string(), manifest)).chain(each).collect();
            let Read { apart, untyped, asked } = read("course", &files);
            assert_eq!((apart, untyped), (lessons.len(), 0), "{lessons:?}");
            asked - 1
        };
        assert_eq!(more(&[("kit0", "one"), ("kit1", "two"), ("kit2", "three"), ("kit3", "four")]), 1);
        assert_eq!(more(&[("kit0", "one"), ("kit1", "one"), ("kit2", "one"), ("kit3", "one")]), 4);
        assert_eq!(more(&[("kit0", "one"); 4]), 1);
        // one clash costs the files it is of a path more, and the others none
        assert_eq!(more(&[("kit0", "one"), ("kit1", "one"), ("kit1", "one"), ("kit1", "one")]), 2);
    }
}
