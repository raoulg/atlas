//! What an outline is asked of: a block by its name, or a folder or file of the program, on the command line
//! (`atlas-code outline`) and by an agent (the MCP tool `outline`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use atlas_engine::outline::{Blocks, Hierarchy};
use atlas_engine::repo::Repo;
use atlas_engine::Graph;

/// The blocks an outline of `g` is asked of: those inside the block `of`, a name of the program's or a folder below `at` or
/// below where the command runs, else those the place `at` holds.
pub(crate) fn asked(g: &Graph, at: &Path, of: Option<&str>) -> Result<Blocks, String> {
    let program = Hierarchy::of(g);
    let Some(of) = of else { return Ok(program.folder(&lies_in(at))) };
    program.inside(of).or_else(|unknown| {
        let folders: [PathBuf; 3] = [at.join(of), PathBuf::from(of), Path::new(&g.project_root).join(of)];
        folders.iter().find(|p| p.exists()).map(|p| program.folder(&lies_in(p))).ok_or(unknown)
    })
}

/// Whether a file a graph names lies in `place`, a folder or the file itself.
fn lies_in(place: &Path) -> impl Fn(&str) -> bool {
    let place = Repo::real(place);
    let known: RefCell<HashMap<String, bool>> = RefCell::default();
    move |file| *known.borrow_mut().entry(file.to_string()).or_insert_with(|| Repo::real(Path::new(file)).starts_with(&place))
}
