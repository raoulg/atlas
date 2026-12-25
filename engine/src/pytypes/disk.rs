//! The files on disk as ty reads them.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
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

/// What stands in a folder above the project, by the names it has there, each with where it lies on disk. ty looks for a module last in
/// the folders above the file that imports it, so for a file that it reads below such a folder, what stands there is asked after
/// all else.
pub(super) type Held = BTreeMap<String, SystemPathBuf>;

/// How such a folder is named, with its number after it, and the project's root in it.
const ABOVE: &str = "?";

/// The file by which ty takes a folder for one that modules are named from.
const ROOT: &str = "ty.toml";

/// The files on disk as ty reads them: a notebook as the script it runs, in each folder `roots` holds the file that says modules
/// are named from there, the folder `above` the project as one that holds nothing but the folders `holding`, and what the
/// environment names without the folders of the project (`editable`), which are places on the project's own path.
#[derive(Clone, Debug)]
pub(super) struct Disk {
    pub(super) os: OsSystem,
    pub(super) roots: Arc<OnceLock<HashSet<SystemPathBuf>>>,
    pub(super) above: Option<SystemPathBuf>,
    pub(super) editable: Vec<SystemPathBuf>,
    /// The folders above the project that hold something, for the files that are read below them.
    pub(super) holding: Vec<Held>,
}

impl Disk {
    /// Whether `path` is a folder of the project that the environment names.
    fn is_editable(&self, path: &SystemPath) -> bool {
        let path = Repo::real(path.as_std_path());
        self.editable.iter().any(|p| Repo::real(p.as_std_path()) == path)
    }

    /// Add a folder above the project that holds `held` and, for the files read below it, the project; its number.
    pub(super) fn hold(&mut self, mut held: Held) -> usize {
        held.insert(ABOVE.to_string(), self.current_directory().to_path_buf());
        self.holding.push(held);
        self.holding.len() - 1
    }

    /// The path ty reads the file of the project at `path` by, below the folder numbered `n`.
    pub(super) fn below(&self, n: usize, path: &SystemPath) -> Option<SystemPathBuf> {
        let within = path.strip_prefix(self.current_directory()).ok()?;
        Some(shown_as(&self.above.as_ref()?.join(format!("{ABOVE}{n}")).join(ABOVE).join(within)))
    }

    /// The folder above the project that `path` is in, and the way to it from there, by the names of its parts.
    fn held<'p>(&self, path: &'p SystemPath) -> Option<(&Held, Vec<&'p str>)> {
        let within = path.strip_prefix(self.above.as_ref()?).ok()?;
        let mut way = within.components().map(|part| part.as_str());
        Some((self.holding.get(way.next()?.strip_prefix(ABOVE)?.parse::<usize>().ok()?)?, way.collect()))
    }

    /// The path on disk of what ty reads by `path`; of a folder above the project, that of the project's root, a folder too.
    pub(super) fn on_disk<'p>(&self, path: &'p SystemPath) -> Cow<'p, SystemPath> {
        let at = self.held(path).and_then(|(held, way)| match way.split_first() {
            Some((name, rest)) => Some(rest.iter().fold(held.get(*name)?.clone(), |at, part| at.join(part))),
            None => Some(self.current_directory().to_path_buf()),
        });
        let path = at.map_or(Cow::Borrowed(path), Cow::Owned);
        match path.as_str().ends_with(NOTEBOOK) {
            true => Cow::Owned(SystemPathBuf::from(path.as_str().trim_end_matches(".py"))),
            false => path,
        }
    }
}

type Io<T> = ruff_db::system::Result<T>;
type Read = std::result::Result<Notebook, NotebookError>;

impl System for Disk {
    fn path_metadata(&self, path: &SystemPath) -> Io<Metadata> {
        self.os.path_metadata(&self.on_disk(path))
    }
    fn canonicalize_path(&self, path: &SystemPath) -> Io<SystemPathBuf> {
        self.os.canonicalize_path(path)
    }
    fn is_same_file(&self, first: &SystemPath, second: &SystemPath) -> Io<bool> {
        self.os.is_same_file(&self.on_disk(first), &self.on_disk(second))
    }
    fn source_type(&self, path: &SystemPath) -> Option<PySourceType> {
        path.as_str().ends_with(NOTEBOOK).then_some(PySourceType::Ipynb)
    }
    fn which(&self, name: &str) -> WhichResult {
        self.os.which(name)
    }
    fn read_to_string(&self, path: &SystemPath) -> Io<String> {
        let text = self.os.read_to_string(&self.on_disk(path))?;
        match path.parent().filter(|_| path.extension() == Some("pth")) {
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
        let named = Ok(DirectoryEntry::new(path.join(ROOT), FileType::File));
        if let Some((held, _)) = self.held(path).filter(|(_, way)| way.is_empty()) {
            let kind = |at: &SystemPath| if self.os.is_directory(at) { FileType::Directory } else { FileType::File };
            let entries = held.iter().map(|(name, at)| Ok(DirectoryEntry::new(path.join(name), kind(at))));
            // modules are named from there
            return Ok(Box::new(entries.chain([named]).collect::<Vec<_>>().into_iter()));
        }
        let path = self.on_disk(path);
        let root = self.roots.get().is_some_and(|roots| roots.contains(&*path));
        Ok(Box::new(self.os.read_directory(&path)?.chain(root.then_some(named))))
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
