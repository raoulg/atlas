//! Which file an import of a Python file names: a function of the file and the name
//! (`docs/reference/mathematics.md`, "An import names a file"). A relative import is settled by the folder the file stands in.
//! Any other is asked of the file's home, the nearest folder above it that is no package, then of the folders above that, then
//! of the project's search path, and what none of these holds is a library's.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{self as ast};

use crate::pytypes::MARKS;

/// A module an import may name: the dots before its name, and its dotted name (`.harness` is one dot and `harness`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Import {
    pub(crate) level: u32,
    pub(crate) name: String,
}

impl Import {
    /// The modules the imports of a file may name, each once: what an import takes its names from, each package on the way
    /// there, which runs first, and each name it takes, which may be a module as well.
    pub(crate) fn all(body: &[ast::Stmt]) -> Vec<Import> {
        let mut found = Found::default();
        found.visit_body(body);
        found.0
    }

    fn parts(&self) -> Vec<&str> {
        self.name.split('.').filter(|p| !p.is_empty()).collect()
    }
}

#[derive(Default)]
struct Found(Vec<Import>);

impl Found {
    fn add(&mut self, level: u32, name: &str) {
        let ends = name.match_indices('.').map(|(i, _)| i).chain([name.len()]);
        for end in ends {
            let import = Import { level, name: name[..end].to_string() };
            if !self.0.contains(&import) {
                self.0.push(import);
            }
        }
    }
}

impl<'a> Visitor<'a> for Found {
    fn visit_stmt(&mut self, stmt: &'a ast::Stmt) {
        match stmt {
            ast::Stmt::Import(i) => i.names.iter().for_each(|a| self.add(0, a.name.as_str())),
            ast::Stmt::ImportFrom(i) => {
                let module = i.module.as_ref().map(|m| m.as_str()).unwrap_or("");
                self.add(i.level, module);
                for name in i.names.iter().map(|a| a.name.as_str()).filter(|n| *n != "*") {
                    self.add(i.level, &if module.is_empty() { name.to_string() } else { format!("{module}.{name}") });
                }
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, _: &'a ast::Expr) {}
}

/// The folders and the files of a project, as its imports find them.
pub(crate) struct Folders {
    /// The project's root: no folder above it is asked.
    root: PathBuf,
    files: HashSet<PathBuf>,
    folders: HashSet<PathBuf>,
    /// The search path of the project: what its configuration adds, then its own roots.
    path: Vec<PathBuf>,
}

/// What an import names: the file, and the folder its name is counted from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Named {
    pub(crate) file: PathBuf,
    pub(crate) from: PathBuf,
}

impl Folders {
    /// The project at `root` with its `files`, whose search path is `path`.
    pub(crate) fn new(root: PathBuf, files: impl IntoIterator<Item = PathBuf>, path: Vec<PathBuf>) -> Folders {
        let files: HashSet<PathBuf> = files.into_iter().collect();
        let folders = files.iter().flat_map(|f| f.ancestors().skip(1)).map(Path::to_path_buf).collect();
        Folders { root, files, folders, path }
    }

    /// Whether `file` is one of the project's.
    pub(crate) fn holds(&self, file: &Path) -> bool {
        self.files.contains(file)
    }

    /// Whether `folder` is on the search path of the project.
    pub(crate) fn on_path(&self, folder: &Path) -> bool {
        self.path.iter().any(|d| d == folder)
    }

    fn is_package(&self, folder: &Path) -> bool {
        MARKS.iter().any(|m| self.files.contains(&folder.join(m)))
    }

    /// The folder the name of `file` is counted from: the nearest above it that is no package. A folder without an
    /// `__init__.py` is one all the same where the file's own relative imports, `imports`, name it as one.
    pub(crate) fn home(&self, file: &Path, imports: &[Import]) -> PathBuf {
        let packages = imports.iter().map(|i| i.level as usize).max().unwrap_or(0);
        let above = file.ancestors().skip(1).take_while(|d| d.starts_with(&self.root));
        above.skip(packages).find(|d| !self.is_package(d)).unwrap_or(&self.root).to_path_buf()
    }

    /// The file `import` names in `file`, whose home is `home`, where the project holds it. `library` says whether a library
    /// has a module of a name, and `loaded` whether the interpreter has it before it asks a folder that holds one too.
    pub(crate) fn named(
        &self,
        file: &Path,
        home: &Path,
        import: &Import,
        library: &dyn Fn(&str) -> bool,
        loaded: &dyn Fn(&str, &Path) -> bool,
    ) -> Option<Named> {
        let parts = import.parts();
        if import.level > 0 {
            let package = file.ancestors().nth(import.level as usize)?;
            let from = home.to_path_buf();
            if parts.is_empty() {
                return MARKS.iter().map(|m| package.join(m)).find(|f| self.files.contains(f)).map(|file| Named { file, from });
            }
            return self.within(&[(package.to_path_buf(), from)], &parts);
        }
        let (top, _) = parts.split_first()?;
        let mut asked: Vec<PathBuf> = vec![home.to_path_buf()];
        let held = library(top);
        if !held {
            asked.extend(home.ancestors().skip(1).take_while(|d| *d != self.root && d.starts_with(&self.root)).map(Path::to_path_buf));
        }
        asked.extend(self.path.iter().cloned());
        // a library's module goes before a folder that only shares its name, and before a file where the interpreter has it already
        if held && asked.iter().find(|d| self.module(d, top).is_some()).map_or(true, |d| loaded(top, d)) {
            return None;
        }
        self.within(&asked.into_iter().map(|d| (d.clone(), d)).collect::<Vec<_>>(), &parts)
    }

    /// The module `name` right in `folder`: a package's own file, or a file of its name.
    fn module(&self, folder: &Path, name: &str) -> Option<(PathBuf, bool)> {
        let package = MARKS.iter().map(|m| (folder.join(name).join(m), true));
        let file = ["py", "pyi"].into_iter().map(|e| (folder.join(format!("{name}.{e}")), false));
        package.chain(file).find(|(f, _)| self.files.contains(f))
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

    fn folders(files: &[&str], path: &[&str]) -> Folders {
        Folders::new(
            PathBuf::from("/p"),
            files.iter().map(|f| Path::new("/p").join(f)),
            path.iter().map(|d| Path::new("/p").join(d)).collect(),
        )
    }

    /// The file `import` names in `file`, from the project's root, where the libraries hold `random` and the interpreter `sys`.
    fn named(f: &Folders, file: &str, import: &str) -> Option<String> {
        let file = Path::new("/p").join(file);
        let level = import.len() - import.trim_start_matches('.').len();
        let import = Import { level: level as u32, name: import[level..].to_string() };
        let home = f.home(&file, std::slice::from_ref(&import));
        let library = |n: &str| ["random", "sys"].contains(&n);
        let found = f.named(&file, &home, &import, &library, &|n, _| n == "sys")?;
        Some(found.file.strip_prefix("/p").unwrap().to_str().unwrap().to_string())
    }

    /// The rule in its order, each step where the one before it has no answer.
    #[test]
    fn the_nearest_that_holds_a_name_is_asked_first() {
        let f = folders(
            &[
                "one/run.py",
                "one/m.py",
                "one/pkg/__init__.py",
                "one/pkg/a.py",
                "one/pkg/m.py",
                "one/deep/run.py",
                "one/random.py",
                "one/sys.py",
                "two/run.py",
                "two/m.py",
                "two/only.py",
                "two/open/a.py",
                "two/open/b.py",
                "three/run.py",
                "m.py",
                "random.py",
                "last.py",
            ],
            &["one", "two", ""],
        );
        for (file, import, expected) in [
            // a relative import by the folder the file stands in
            ("one/pkg/a.py", ".m", Some("one/pkg/m.py")),
            ("one/pkg/a.py", ".", Some("one/pkg/__init__.py")),
            ("one/pkg/a.py", "..m", Some("one/m.py")),
            ("two/open/a.py", ".b", Some("two/open/b.py")),
            // the home, past the package the file stands in, whatever the search path says
            ("one/pkg/a.py", "m", Some("one/m.py")),
            ("one/pkg/a.py", "pkg.m", Some("one/pkg/m.py")),
            ("two/run.py", "m", Some("two/m.py")),
            // a folder above the home
            ("one/deep/run.py", "m", Some("one/m.py")),
            // the search path, in its order, and the root last on it
            ("three/run.py", "m", Some("one/m.py")),
            ("one/run.py", "only", Some("two/only.py")),
            ("three/run.py", "last", Some("last.py")),
            // a module goes before a library's in the home and on the path, not in a folder above; the interpreter's own before all
            ("one/run.py", "random", Some("one/random.py")),
            ("two/run.py", "random", Some("one/random.py")),
            ("one/run.py", "sys", None),
            // the first package or module of a name holds all of it
            ("two/run.py", "m.more", None),
            ("two/run.py", "pkg.only", None),
            ("one/run.py", "nowhere", None),
        ] {
            assert_eq!(named(&f, file, import).as_deref(), expected, "{import} in {file}");
        }
        let alone = folders(&["one/deep/run.py", "one/random.py", "one/m.py"], &[""]);
        assert_eq!(named(&alone, "one/deep/run.py", "random"), None);
        assert_eq!(named(&alone, "one/deep/run.py", "m").as_deref(), Some("one/m.py"));
    }

    /// A folder without an `__init__.py` is a portion of a package, beside those of its name in the other folders asked, and a
    /// package of that name anywhere goes before the portions.
    #[test]
    fn portions_of_one_name_are_one_package() {
        let f = folders(&["one/run.py", "one/open/a.py", "two/open/b.py"], &["one", "two"]);
        assert_eq!(named(&f, "one/run.py", "open.a").as_deref(), Some("one/open/a.py"));
        assert_eq!(named(&f, "one/run.py", "open.b").as_deref(), Some("two/open/b.py"));
        let closed = folders(&["one/run.py", "one/open/a.py", "two/open/__init__.py", "two/open/b.py"], &["one", "two"]);
        assert_eq!(named(&closed, "one/run.py", "open.a"), None);
        assert_eq!(named(&closed, "one/run.py", "open.b").as_deref(), Some("two/open/b.py"));
    }
}
