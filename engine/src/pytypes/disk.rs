//! The files on disk as ty reads them.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use ruff_db::system::walk_directory::WalkDirectoryBuilder;
use ruff_db::system::{
    DirectoryEntry, FileType, Metadata, OsSystem, System, SystemPath, SystemPathBuf, SystemVirtualPath, WhichResult, WritableSystem,
};
use ruff_notebook::{Notebook, NotebookError};
use ruff_python_ast::PySourceType;

use crate::repo::Repo;

/// How a notebook's path ends as ty reads it. ty looks for the modules beside a file only for a file of Python source by its
/// name, so a notebook goes by the name of the script it runs.
const NOTEBOOK: &str = ".ipynb.py";

/// The path ty reads the file at `path` by.
pub(super) fn shown_as(path: &SystemPath) -> SystemPathBuf {
    match path.extension() {
        Some("ipynb") => SystemPathBuf::from(format!("{path}.py")),
        _ => path.to_path_buf(),
    }
}

/// The path on disk of the file ty reads by `path`.
pub(super) fn on_disk(path: &SystemPath) -> &SystemPath {
    match path.as_str().ends_with(NOTEBOOK) {
        true => SystemPath::new(path.as_str().trim_end_matches(".py")),
        false => path,
    }
}

/// The file by which ty takes a folder for one that modules are named from.
const ROOT: &str = "ty.toml";

/// The files on disk as ty reads them: a notebook as the script it runs, in each folder `roots` holds the file that says modules
/// are named from there, the folder `above` the project as one that holds nothing, and what the environment names without the
/// folders of the project (`editable`), which are places on the project's own path.
#[derive(Clone, Debug)]
pub(super) struct Disk {
    pub(super) os: OsSystem,
    pub(super) roots: Arc<OnceLock<HashSet<SystemPathBuf>>>,
    pub(super) above: Option<SystemPathBuf>,
    pub(super) editable: Vec<SystemPathBuf>,
    /// The folders the environment keeps its libraries in: a `.pth` file anywhere else names no folder.
    pub(super) sites: Vec<PathBuf>,
}

impl Disk {
    /// Whether `path` is a folder of the project that the environment names.
    fn is_editable(&self, path: &SystemPath) -> bool {
        let path = Repo::real(path.as_std_path());
        self.editable.iter().any(|p| Repo::real(p.as_std_path()) == path)
    }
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
        let site = path.parent().filter(|_| path.extension() == Some("pth"));
        if site.is_some_and(|site| !self.sites.contains(&Repo::real(site.as_std_path()))) {
            return Ok(String::new());
        }
        let text = self.os.read_to_string(on_disk(path))?;
        match site {
            Some(site) => Ok(text.lines().filter(|line| !self.is_editable(&site.join(line.trim_end()))).collect::<Vec<_>>().join("\n")),
            None => Ok(text),
        }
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
        if self.above.as_deref() == Some(path) {
            return Ok(Box::new(std::iter::empty()));
        }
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
