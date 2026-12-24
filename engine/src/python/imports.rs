//! Which file an import of a Python file names: a function of the file and the name
//! (`docs/reference/mathematics.md`, "An import names a file"). A relative import is settled by the folder the file stands in.
//! Any other is asked first of the file's home, the nearest folder above it that is no package. A name a library has is then
//! asked of the project's search path, and is the library's before a folder above the file is asked; for a name no library has
//! those folders are asked too, and what no folder of the project holds is a library's.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{self as ast};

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
    /// The names of libraries that the code says it wraps (`Folders::wrapped`), where no environment says who has them.
    libraries: HashSet<String>,
    path: SearchPath,
}

/// What an import names: the file, and the folder its name is counted from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Named {
    pub(crate) file: PathBuf,
    pub(crate) from: PathBuf,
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
        let mut out = Folders { root, files, folders, packages: HashSet::new(), libraries: HashSet::new(), path };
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
        out.libraries = read.iter().flat_map(|(file, imports)| out.wrapped(file, imports, library)).collect();
        out
    }

    /// The names of libraries that `file` wraps, by its `imports`: the first part of each that leads the file back to itself, or to
    /// a package it is in, and to no other file, though it is not counted from where the file's own name is. By that name the
    /// file would ask for itself under a second one.
    fn wrapped(&self, file: &Path, imports: &[Import], library: &dyn Fn(&str) -> bool) -> HashSet<String> {
        let home = self.home(file);
        let leads_back = |n: &Named| {
            let place = if MARKS.iter().any(|m| n.file.ends_with(m)) { n.file.parent() } else { Some(n.file.as_path()) };
            n.from != home
                && !self.path.installed.contains(&n.from)
                && file.ancestors().take_while(|d| *d != home).any(|d| Some(d) == place)
        };
        let named = |i: &Import| Some((parts(&i.name).first()?.to_string(), self.named(file, i, library, &|_, _| false)?));
        let (back, others): (Vec<_>, Vec<_>) = imports.iter().filter(|i| i.level == 0).filter_map(named).partition(|(_, n)| leads_back(n));
        back.into_iter().map(|(top, _)| top).filter(|top| others.iter().all(|(other, _)| other != top)).collect()
    }

    /// Whether `file` is one of the project's.
    pub(crate) fn holds(&self, file: &Path) -> bool {
        self.files.contains(file)
    }

    /// Whether `folder` holds the file that says it is a package.
    pub(crate) fn is_marked(&self, folder: &Path) -> bool {
        self.package(folder).is_some()
    }

    /// The packages that hold a module by a name the code says is a library's: no file asks there for that name.
    pub(crate) fn beside_a_wrapper(&self) -> impl Iterator<Item = &PathBuf> {
        self.packages.iter().filter(|d| self.libraries.iter().any(|name| self.module(d, name).is_some()))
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
        let (name, of) = (parts(&import.name), parts(&import.of));
        let asked = |parts: &[&str]| self.asked(file, import.level, parts, library, loaded);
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
        if library(top) || self.libraries.contains(*top) {
            let asked: Vec<PathBuf> = std::iter::once(home).chain(added).chain(self.path.roots.iter().cloned()).collect();
            // the library's module goes before a folder that only shares its name, and before a file where the interpreter has it already
            let held = asked.iter().find(|d| self.module(d, top).is_some()).is_some_and(|d| !loaded(top, d));
            return held.then(|| self.on_path(asked, parts))?;
        }
        // the paths the file may be run with, of which the first that holds all of the name answers: its home with the places that
        // are on every path, those alone (a test runner loads a file by its path), each folder above it, what is configured
        let above: Vec<PathBuf> = self.above(file).map(Path::to_path_buf).collect();
        let own: Vec<PathBuf> = self.path.roots.iter().filter(|d| !above.contains(d)).chain(&self.path.installed).cloned().collect();
        let paths = [std::iter::once(home).chain(own.iter().cloned()).collect(), own].into_iter();
        let paths = paths.chain(above.into_iter().map(|d| vec![d])).chain([added]);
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
            // a file in a package: its home, the project's own roots beside it, its own folder, the root, what is configured
            ("src/pkg/run.py", "m", vec!["src", "kit", "src/pkg", "", "extra", "one", "one/deep"]),
            ("one/pkg/run.py", "m", vec!["one", "src", "kit", "one/pkg", "", "extra", "one/deep"]),
            // a script in a folder that is no package, which is its home, and others deeper than it
            ("one/run.py", "m", vec!["one", "src", "kit", "", "extra", "one/deep"]),
            ("one/deep/run.py", "m", vec!["one/deep", "src", "kit", "one", "", "extra"]),
            ("one/deep/er/run.py", "m", vec!["one/deep/er", "src", "kit", "one/deep", "one", "", "extra"]),
            // a file below a folder the environment names, which is on its path as on any other
            ("kit/deep/run.py", "m", vec!["kit/deep", "src", "kit", "", "extra", "one", "one/deep"]),
            ("kit/deep/er/run.py", "m", vec!["kit/deep/er", "src", "kit", "kit/deep", "", "extra", "one", "one/deep"]),
            // a notebook, whose home is its own folder, a package or not
            ("one/pkg/book.ipynb", "m", vec!["one/pkg", "src", "kit", "one", "", "extra", "one/deep"]),
            // a library's name: the home, what is configured, of which the folders above the file go first and the nearest of them
            // before the others, and the project's own roots; and no other folder above it
            ("one/pkg/run.py", "random", vec!["one", "extra", "one/deep", "", "src"]),
            ("one/pkg/book.ipynb", "random", vec!["one/pkg", "one", "extra", "one/deep", "", "src"]),
            ("one/deep/er/run.py", "random", vec!["one/deep/er", "one/deep", "one", "extra", "", "src"]),
            ("kit/deep/er/run.py", "random", vec!["kit/deep/er", "extra", "one", "one/deep", "", "src"]),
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
                files.extend([file, "one/pkg/__init__.py", "src/pkg/__init__.py"]);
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

    /// A name that leads a file back to itself, or to a package it is in, is a library's to every file, unless it is counted from
    /// where the file's own name is, or leads to another file too.
    #[test]
    fn a_name_that_leads_a_file_back_to_itself_is_a_librarys() {
        let files = ["one/__init__.py", "one/shop/__init__.py", "one/shop/cart.py", "one/shop/pay.py", "one/main.py"];
        for (file, imports, leads_back) in [
            ("one/shop/cart.py", &["shop"][..], true),
            ("one/shop/__init__.py", &["shop"], true),
            ("one/shop/cart.py", &["shop", "shop.pay"], false),
            ("one/shop/cart.py", &["one.shop"], false),
            ("one/main.py", &["shop"], false),
            // a notebook, or a script in a folder that is no package, is no module of the package around it
            ("one/shop/book.ipynb", &["shop"], false),
            ("one/shop/scripts/run.py", &["shop"], false),
        ] {
            let f = folders(&files, &[], &[(file, imports)]);
            assert_eq!(named(&f, "one/main.py", "shop").is_none(), leads_back, "{imports:?} in {file}");
        }
        let f = folders(&files, &[], &[("one/shop/cart.py", &["cart"])]);
        assert_eq!(named(&f, "one/shop/pay.py", "cart"), None);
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
}
