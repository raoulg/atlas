//! A repository of several parts: every manifest roots one (a crate, a Python package, an
//! app), read in its own language. Together they are one graph, in which every node knows its
//! part, and a route one part serves joins it to the parts that name the route.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::cache::{Check, Written};
use crate::knowledge;
use crate::model::{ext, sum, Dependency, Edge, EdgeKind, Graph, Lang, Node, NodeKind, Part, Spelled};
use crate::options::{Entry, Options, Reach};
use crate::paths::{served, serving, Served};
use crate::repo::{Answers, Repo, Stamp};

/// The directories whose manifests root a part: the repository itself, and every manifest
/// below it, at any depth, that no part around it reads as its own (a workspace reads its
/// members, a project its packages).
pub fn roots(repo: &Repo, opts: &Options) -> Vec<(PathBuf, Lang)> {
    let mut out: Vec<(PathBuf, Lang)> = vec![];
    let rel = |d: &Path| d.strip_prefix(repo.root()).unwrap_or(d).to_path_buf();
    // no part is under what a tool made, or under tests and the data they read
    let skipped = |d: &Path| {
        rel(d).components().any(|c| {
            let n = c.as_os_str().to_str().unwrap_or("");
            n.starts_with('.') || knowledge::made_dir(n) || knowledge::TEST_DIRS.contains(&n)
        })
    };
    // a directory comes after the directories around it
    for d in repo.dirs_under("").into_iter().filter(|d| !skipped(d)) {
        for l in crate::language::languages() {
            if !l.manifests().iter().any(|m| repo.is_file(d.join(m))) {
                continue;
            }
            let read = out.iter().any(|(o, lang)| *lang == l.lang() && d.starts_with(o) && l.reads(&repo.under(&rel(o)), &d));
            if !read {
                out.push((d.clone(), l.lang()));
            }
        }
    }
    if out.is_empty() {
        if let Some(lang) = crate::language::detect(repo, &Options { package: None, ..opts.clone() }) {
            out.push((repo.root().to_path_buf(), lang.lang()));
        }
    }
    out
}

/// The graph of a repository as read: parsed in its language, with the routes its Makefile adds
/// and its parts, kept to what the program reaches: its own code's reach, with what the
/// repository's other parts reach of a library it reads from the same directory (`opts.reach`).
pub fn graph_of(repo: &Repo, opts: &Options) -> Result<Graph> {
    let g = graph_as_read(repo, opts)?;
    let _fiber = crate::clock::stage("fiber");
    let outside = outside(&g, &opts.reach);
    Ok(crate::view::View::apply(&crate::view::reached_with(&g, opts.libraries, &outside), &g))
}

/// The graph of a repository as read, with the library code it read whole: what `graph_of` keeps to the program's reach.
pub fn graph_as_read(repo: &Repo, opts: &Options) -> Result<Graph> {
    let lang = crate::language::of(repo, opts)?;
    let mut g = lang.parse(repo, opts)?;
    let _finish = crate::clock::stage("finish");
    crate::entries::read_makefile(repo, &mut g);
    assign(&mut g, repo, lang.as_ref());
    Ok(g)
}

/// What `reach` names of the libraries `g` reads, by the ids `g` holds them under.
fn outside(g: &Graph, reach: &Reach) -> crate::view::Outside {
    let mut out = crate::view::Outside::default();
    for (root, d) in &g.libraries {
        for e in reach.get(&d.dir).into_iter().flatten() {
            let id = if e.id.is_empty() { root.clone() } else { format!("{root}.{}", e.id) };
            if e.named {
                out.named.insert(id)
            } else {
                out.called.insert(id)
            };
        }
    }
    out
}

/// What the code of the part `g` reaches directly of each library it reads, by the directory the
/// library is read from: each node its own code calls or builds, and each type it names.
fn entries(g: &Graph) -> Reach {
    let nodes: HashMap<&str, &Node> = g.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut out = Reach::new();
    for e in &g.edges {
        let (Some(src), Some(dst)) = (nodes.get(e.src.as_str()), nodes.get(e.dst.as_str())) else { continue };
        if src.library || src.kind == NodeKind::External || !dst.library {
            continue;
        }
        let named = match e.kind {
            EdgeKind::Calls | EdgeKind::Instantiates => false,
            EdgeKind::Takes | EdgeKind::Returns | EdgeKind::Mutates | EdgeKind::Has | EdgeKind::Inherits | EdgeKind::Variant => true,
            _ => continue,
        };
        let Some(root) = root_of(&g.libraries, &dst.id) else { continue };
        let below = |id: &str| id.strip_prefix(root).unwrap_or_default().trim_start_matches('.').to_string();
        let entry = Entry { id: below(&dst.id), module: below(&dst.module), file: dst.file.clone(), named };
        out.entry(g.libraries[root].dir.clone()).or_default().insert(entry);
    }
    out
}

/// For each part, what the repository's other parts reach of a library it reads from a directory
/// they read it from too and its own code does not: what a reading of the part over the union of
/// the parts' reach takes besides its own. The parts' reach is each part's own code's (`entries`).
fn beyond(graphs: &[&Graph]) -> Vec<Reach> {
    let reached: Vec<Reach> = graphs.iter().map(|g| entries(g)).collect();
    let mut readers: HashMap<&str, usize> = HashMap::new();
    for g in graphs {
        let dirs: BTreeSet<&str> = g.libraries.values().map(|d| d.dir.as_str()).collect();
        for d in dirs {
            *readers.entry(d).or_default() += 1;
        }
    }
    let mut union: Reach = Reach::new();
    for r in &reached {
        for (dir, entries) in r {
            union.entry(dir.clone()).or_default().extend(entries.iter().cloned());
        }
    }
    graphs
        .iter()
        .zip(&reached)
        .map(|(g, own)| {
            let dirs: BTreeSet<&str> = g.libraries.values().map(|d| d.dir.as_str()).filter(|d| readers[d] > 1).collect();
            dirs.into_iter()
                .filter_map(|dir| {
                    let mine = own.get(dir);
                    let more: BTreeSet<Entry> = union.get(dir)?.iter().filter(|e| mine.map_or(true, |m| !m.contains(e))).cloned().collect();
                    (!more.is_empty()).then(|| (dir.to_string(), more))
                })
                .collect()
        })
        .collect()
}

/// Each part's own graph, read in its language: what `atlas-code check` asks, part by part. Each
/// repository is read once; a part is a view of its reading.
pub fn analyze_parts(repos: &[PathBuf], opts: &Options) -> Result<Vec<Graph>> {
    Ok(witnessed(repos, opts)?.0)
}

/// Each part's own graph, as `analyze_parts` reads them, with what the reading rests on: whether
/// the repositories still give the same graphs is asked of the witnesses, not by reading again.
pub fn witnessed(repos: &[PathBuf], opts: &Options) -> Result<(Vec<Graph>, Witnesses)> {
    for _ in 0..3 {
        if let Some(read) = read_current_parts(repos, opts)? {
            return Ok(read);
        }
    }
    anyhow::bail!("repository changed while Atlas was reading it")
}

/// A complete reading of the listed repository, with what it rests on, when that still holds once
/// the reading is done.
fn read_current_parts(repos: &[PathBuf], opts: &Options) -> Result<Option<(Vec<Graph>, Witnesses)>> {
    let listing = crate::clock::stage("list");
    let read: Vec<Repo> = repos.iter().map(|r| crate::language::read(r, opts)).collect::<Result<_>>()?;
    // each part with where it lies: its directory in its repository, behind the repository's name
    // when several are read
    let found: Vec<(Repo, PathBuf)> = read
        .iter()
        .flat_map(|r| {
            let name = if read.len() > 1 { r.name().unwrap_or_default() } else { String::new() };
            found(r, opts).into_iter().map(move |p| {
                let at = Path::new(&name).join(p.at());
                (p, at)
            })
        })
        .collect();
    if found.is_empty() {
        anyhow::bail!(
            "no part found in {} ({})",
            repos.iter().map(|r| r.display().to_string()).collect::<Vec<_>>().join(", "),
            crate::language::looked_for()
        );
    }
    let decisions: Vec<Option<(PathBuf, String)>> = read.iter().map(|r| r.hidden(crate::aside::FILE)).collect();
    let mut witnesses = Witnesses {
        repos: repos.to_vec(),
        opts: opts.clone(),
        roots: read.iter().map(|r| r.root().to_path_buf()).collect(),
        found: found.iter().map(|(part, _)| Placed::of(part)).collect(),
        parts: vec![],
        decided: decisions.iter().map(|d| d.as_ref().map(|(_, text)| text.clone())).collect(),
    };
    drop(listing);
    let opts = Options { package: None, ..opts.clone() };
    // each part read, with where it was found
    let mut graphs: Vec<(Graph, usize)> = vec![];
    for (i, (part, at)) in found.iter().enumerate() {
        let _part = crate::clock::part(&crate::tree::path_str(at));
        let (graph, witness) = indexed_graph(part, &opts);
        witnesses.parts.push(witness);
        match graph {
            // a manifest without code of its own (tooling, a docs site, a workspace's root) is not a part
            Ok(g) if g.nodes.is_empty() && found.len() > 1 => eprintln!("skipped {}: no code of its own", part.root().display()),
            Ok(g) => graphs.push((g, i)),
            Err(e) if found.len() > 1 => eprintln!("skipped {}: {e}", part.root().display()),
            Err(e) => return Err(e),
        }
    }
    if graphs.is_empty() {
        anyhow::bail!("no code found in {}", repos.iter().map(|r| r.display().to_string()).collect::<Vec<_>>().join(", "));
    }
    // a library several parts read from one directory is read over what all of them reach, so that
    // each part's reading of it is one reading (#377): a part read anew with what the others reach
    // besides its own
    let more = beyond(&graphs.iter().map(|(g, _)| g).collect::<Vec<_>>());
    for ((g, i), reach) in graphs.iter_mut().zip(more) {
        if reach.is_empty() {
            continue;
        }
        let (part, at) = &found[*i];
        let _part = crate::clock::part(&crate::tree::path_str(at));
        let (graph, witness) = indexed_graph(part, &Options { reach, ..opts.clone() });
        witnesses.parts[*i] = witness;
        *g = graph?;
    }
    let graphs: Vec<(Graph, PathBuf)> = graphs.into_iter().map(|(g, i)| (g, found[i].1.clone())).collect();
    let _index = crate::clock::stage("index");
    Ok(witnesses.current(true)?.then(|| {
        let mut graphs = apart(graphs);
        decided(&decisions, &mut graphs);
        (graphs, witnesses)
    }))
}

/// The `.atlasignore` at the top of each repository read, among the files of every part: the
/// decisions it holds are the author's, whichever part the code they answer lies in.
fn decided(decisions: &[Option<(PathBuf, String)>], graphs: &mut [Graph]) {
    for (file, text) in decisions.iter().flatten() {
        for g in graphs.iter_mut() {
            g.files.insert(crate::tree::path_str(file), text.clone());
        }
    }
}

/// What a reading of repositories rests on: the parts found in each, what each part's reading asked
/// and took (its witness), and the `.atlasignore` at the top of each. The repositories give the
/// same graphs while all of it holds.
pub struct Witnesses {
    repos: Vec<PathBuf>,
    opts: Options,
    roots: Vec<PathBuf>,
    found: Vec<Placed>,
    parts: Vec<Witness>,
    decided: Vec<Option<String>>,
}

/// Where a part was found and how it is read: its directory, its language, and the package it
/// was asked for.
#[derive(PartialEq)]
struct Placed {
    root: PathBuf,
    language: Option<Lang>,
    asked: Option<PathBuf>,
}

impl Placed {
    fn of(part: &Repo) -> Placed {
        Placed { root: part.root().to_path_buf(), language: part.language(), asked: part.asked().map(Path::to_path_buf) }
    }
}

impl Witnesses {
    /// Whether the repositories as they are now still give the reading's graphs, as far as the
    /// repositories go: the same parts, each asked the same of its listing and holding the same
    /// bytes where it read them, and the same decisions. What a part takes from its environment
    /// (the libraries) is asked when a reading begins and ends, not here: a check of it walks
    /// directories outside the repositories (`node_modules`).
    pub fn hold(&mut self) -> bool {
        self.current(false).unwrap_or(false)
    }

    /// The directory each repository was read at: the repository, or for a package named on its
    /// own the project it is in.
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// Whether the reading still holds, with what each part takes from its environment when
    /// `environment`.
    fn current(&mut self, environment: bool) -> Result<bool> {
        let read: Vec<Repo> = self.repos.iter().map(|r| crate::language::read(r, &self.opts)).collect::<Result<_>>()?;
        let parts: Vec<Repo> = read.iter().flat_map(|r| found(r, &self.opts)).collect();
        let placed: Vec<Placed> = parts.iter().map(Placed::of).collect();
        let decided: Vec<Option<String>> = read.iter().map(|r| r.hidden(crate::aside::FILE).map(|(_, text)| text)).collect();
        Ok(placed == self.found
            && decided == self.decided
            && parts.iter().zip(self.parts.iter_mut()).all(|(part, witness)| witness.current(part, environment)))
    }
}

/// One part's complete analysis and the witness that keeps it current.
#[derive(serde::Serialize, serde::Deserialize)]
struct Snapshot {
    witness: Witness,
    written: Written,
    graph: Graph,
}

/// What a part's reading rests on: each question it asked of the listing with its answer, each
/// file it read by its bytes' digest, and what it took from its environment. With each read file
/// the stamp it had when its bytes were last found the same, so that a file whose stamp has not
/// moved since is not read again to ask.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Witness {
    asked: Answers,
    read: BTreeMap<PathBuf, String>,
    environment: Vec<(Check, String)>,
    #[serde(skip)]
    stamps: BTreeMap<PathBuf, Stamp>,
}

impl Witness {
    /// What the reading of `part` asked and read, with what it took from its environment.
    fn of(part: &Repo, environment: Vec<(Check, String)>) -> Witness {
        let read = part.read_contents().into_iter().map(|(path, bytes)| (path, crate::cache::digest(&bytes))).collect();
        Witness { asked: part.answers(), read, environment, stamps: BTreeMap::new() }
    }

    /// Whether `part`, as listed now, answers each question as it did and holds the same bytes in
    /// each file read, and, when `environment`, whether its environment stands as it did.
    fn current(&mut self, part: &Repo, environment: bool) -> bool {
        let Witness { asked, read, environment: checks, stamps } = self;
        // a file's stamp is taken before its bytes: a write after it moves the stamp
        let same = |path: &PathBuf, was: &String, stamps: &mut BTreeMap<PathBuf, Stamp>| {
            let now = part.stamp(path);
            if now.is_some() && stamps.get(path) == Some(&now) {
                return true;
            }
            let held = part.listed_bytes(path).is_some_and(|bytes| crate::cache::digest(&bytes) == *was);
            if held {
                stamps.insert(path.clone(), now);
            }
            held
        };
        part.answers_alike(asked) && read.iter().all(|(path, was)| same(path, was, stamps)) && (!environment || crate::cache::holds(checks))
    }
}

impl Snapshot {
    fn graph(mut self) -> Option<Graph> {
        self.written.apply(std::slice::from_mut(&mut self.graph)).then_some(self.graph)
    }
}

/// A part from the worktree index where its witness holds; otherwise a fresh reading, kept as a
/// complete entry. Beside it, its witness, also when the reading failed: what it asked and read
/// before it failed is what it failed on.
fn indexed_graph(part: &Repo, opts: &Options) -> (Result<Graph>, Witness) {
    let cache = opts.cache.as_ref().and_then(|cache| cache.workspace(part.root()));
    let key = format!(
        "{}\n{}\n{}\n{}\n{:?}\n{:?}\n{:?}",
        crate::repo::Repo::real(&part.root()).display(),
        part.language().map_or("", Lang::name),
        part.asked().map_or_else(String::new, |p| p.display().to_string()),
        opts.libraries,
        opts.named,
        opts.package,
        opts.reach
    );
    let index = crate::clock::stage("index");
    let kept = cache.as_ref().and_then(|cache| cache.get("part", &key)).and_then(|bytes| serde_json::from_slice::<Snapshot>(&bytes).ok());
    if let Some(mut snapshot) = kept {
        if snapshot.witness.current(part, true) {
            let witness = snapshot.witness.clone();
            if let Some(graph) = snapshot.graph() {
                return (Ok(graph), witness);
            }
        }
    }
    drop(index);
    if let Some(cache) = &cache {
        cache.read_anew();
    }
    let (graph, environment) = match crate::language::of(part, opts) {
        Ok(language) => {
            let index = crate::clock::stage("index");
            let environment = crate::cache::witness(language.environment(part, opts));
            drop(index);
            (graph_of(part, opts), environment)
        }
        Err(e) => (Err(e), vec![]),
    };
    let _index = crate::clock::stage("index");
    let witness = Witness::of(part, environment);
    if let (Some(cache), Ok(graph)) = (&cache, &graph) {
        let snapshot = Snapshot { witness: witness.clone(), written: Written::of(std::slice::from_ref(graph)), graph: graph.clone() };
        if let Ok(bytes) = serde_json::to_vec(&snapshot) {
            cache.put("part", &key, &bytes);
        }
    }
    (graph, witness)
}

/// The parts of the repository as read: each root's, read in the language of its manifest, and for
/// a package named on its own the project it is in, asked for that package, as one part.
fn found(r: &Repo, opts: &Options) -> Vec<Repo> {
    match r.asked() {
        Some(_) => vec![r.clone()],
        None => roots(r, opts).into_iter().map(|(d, l)| r.under(d.strip_prefix(r.root()).unwrap_or(&d)).read_as(l)).collect(),
    }
}

/// Parts that hold a top-level name alike (two projects whose package is `app`, the scripts beside
/// each, two Makefiles) hold it under where each part lies, `orders/app` and `billing/app`, so that
/// no two parts share an id: the part's directory, behind the repository's name when several are
/// read, and before the part's language when another part lies in the same directory. A name one
/// part holds keeps it, and so does the part at the root of the repository, which lies nowhere below
/// it. A Makefile two parts in one directory read is one Makefile, held once. A library the parts
/// read from several directories is one library per directory (`versions`).
fn apart(parts: Vec<(Graph, PathBuf)>) -> Vec<Graph> {
    let head = |id: &str| id.split('.').next().unwrap_or("").to_string();
    // the top-level names of a part's own code, no library's (which the parts share), and of its
    // Makefile: the file and its targets
    let held: Vec<(BTreeSet<String>, BTreeSet<String>)> = parts
        .iter()
        .map(|(g, _)| {
            let code = g.nodes.iter().filter(|n| !n.library && n.kind != NodeKind::External).map(|n| head(&n.id)).collect();
            (code, g.make.iter().flat_map(|t| [t.module.clone(), t.id.clone()]).collect())
        })
        .collect();
    // who holds each name: a part its code's, the directory its Makefile lies in the Makefile's
    let mut holders: HashMap<&str, HashSet<String>> = HashMap::new();
    for (i, ((g, _), (code, make))) in parts.iter().zip(&held).enumerate() {
        for h in code {
            holders.entry(h).or_default().insert(format!("part {i}"));
        }
        for h in make {
            holders.entry(h).or_default().insert(format!("Makefile in {}", g.project_root));
        }
    }
    let dirs: Vec<PathBuf> = parts.iter().map(|(_, at)| at.clone()).collect();
    // where each part lies, and where its code does: a dot in a directory's name is no package boundary,
    // and the code of two parts in one directory is told apart by its language
    let lies: Vec<(String, String)> = parts
        .iter()
        .map(|(g, at)| {
            let dir: Vec<String> = at.components().map(|c| c.as_os_str().to_string_lossy().replace('.', "_")).collect();
            let place: Vec<String> = if dirs.iter().filter(|d| *d == at).count() > 1 {
                dir.iter().cloned().chain(g.language.iter().map(|l| l.name().into())).collect()
            } else {
                dir.clone()
            };
            (dir.join("/"), place.join("/"))
        })
        .collect();
    let places: Vec<&str> = lies.iter().map(|(_, place)| place.as_str()).collect();
    let versions = versions(&parts, &held, &places);
    parts
        .into_iter()
        .zip(held.iter().zip(&lies).zip(&versions))
        .map(|((mut g, _), (((code, make), (dir, place)), versions))| {
            let shared: HashSet<&str> = code.iter().chain(make).map(String::as_str).filter(|h| holders[h].len() > 1).collect();
            let libraries = g.libraries.clone();
            g.rename(&|id| {
                if let Some(name) = root_of(&libraries, id).and_then(|root| Some((root, versions.get(root)?))) {
                    return renamed(id, name);
                }
                match head(id) {
                    h if !shared.contains(h.as_str()) => id.to_string(),
                    h if make.contains(&h) => under(dir, id),
                    _ => under(place, id),
                }
            });
            g
        })
        .collect()
}

/// `id` under the place `p`: `orders/app.main`; the id itself at the root.
fn under(p: &str, id: &str) -> String {
    if p.is_empty() {
        id.to_string()
    } else {
        format!("{p}/{id}")
    }
}

/// The root of the library `id` is of, among `libraries`: the longest root that the id, or the name past
/// the code it is, begins with.
fn root_of<'l>(libraries: &'l BTreeMap<String, Dependency>, id: &str) -> Option<&'l str> {
    let name = ext::name(id);
    let under = |root: &str| name.strip_prefix(root).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
    libraries.keys().map(String::as_str).filter(|root| under(root)).max_by_key(|root| root.len())
}

/// `id`, of the library whose root is `root`, under the name `to` that root takes: the code's ids and the
/// names past its fiber alike (`ext:serde_json.Error` is `ext:serde_json-1_0_151.Error`).
fn renamed(id: &str, (root, to): (&str, &String)) -> String {
    match ext::path(id) {
        Some(name) => ext::of(&format!("{to}{}", &name[root.len()..])),
        None => format!("{to}{}", &id[root.len()..]),
    }
}

/// A library the parts read from several directories is one library per directory, since a directory
/// is one code (`Dependency`): for each part, the root of each such library it holds with the name it
/// takes there. A library is known by the name the code imports it by, whichever root a part holds it
/// under (a part that reads two versions holds each under its version already). A library the parts
/// read from one directory keeps its name. Each directory's library is named after its version
/// (`serde_json-1_0_151`; a dot in a name is no package boundary) where the versions tell the
/// directories apart, and otherwise under where the first part that reads it from that directory lies
/// (`places`), as that part's own code is. A part's own code keeps its names.
fn versions(parts: &[(Graph, PathBuf)], held: &[(BTreeSet<String>, BTreeSet<String>)], places: &[&str]) -> Vec<HashMap<String, String>> {
    // for each library, the directories it is read from in order, each with its version and the parts
    // reading it there, with the root each holds it under
    let mut read: BTreeMap<&str, Vec<(&Dependency, Vec<(usize, &str)>)>> = BTreeMap::new();
    for (i, (g, _)) in parts.iter().enumerate() {
        let roots: BTreeSet<&str> =
            g.nodes.iter().filter_map(|n| root_of(&g.libraries, &n.id)).filter(|r| !held[i].0.contains(*r)).collect();
        for root in roots {
            let d = &g.libraries[root];
            let at = read.entry(if d.name.is_empty() { root } else { d.name.as_str() }).or_default();
            match at.iter_mut().find(|(e, _)| e.dir == d.dir) {
                Some((_, readers)) => readers.push((i, root)),
                None => at.push((d, vec![(i, root)])),
            }
        }
    }
    let mut out = vec![HashMap::new(); parts.len()];
    for (name, at) in read.into_iter().filter(|(_, at)| at.len() > 1) {
        let versions: BTreeSet<&str> = at.iter().map(|(d, _)| d.version.as_str()).filter(|v| !v.is_empty()).collect();
        let by_version = versions.len() == at.len();
        for (d, readers) in &at {
            let (first, root) = readers[0];
            let to = if by_version { format!("{name}-{}", d.version.replace('.', "_")) } else { under(places[first], root) };
            for &(i, root) in readers {
                out[i].insert(root.to_string(), to.clone());
            }
        }
    }
    out
}

/// What reading the repository at `dir` takes from outside it, part by part: where the code of
/// the libraries each part reads lies, as checks of how each place stands.
pub fn environment(dir: &Path, opts: &Options) -> Result<Vec<Check>> {
    let read = crate::language::read(dir, opts)?;
    let parts = found(&read, opts);
    let opts = Options { package: None, ..opts.clone() };
    Ok(parts.iter().filter_map(|part| Some(crate::language::detect(part, &opts)?.environment(part, &opts))).flatten().collect())
}

/// The repositories as one graph: their parts side by side, joined where one names a route
/// another serves.
pub fn analyze_repo(repos: &[PathBuf], opts: &Options) -> Result<Graph> {
    Ok(merged(repos, analyze_parts(repos, opts)?))
}

/// The parts of the repositories as one graph, named after them, joined where one part requests
/// another's routes.
pub fn merged(repos: &[PathBuf], graphs: Vec<Graph>) -> Graph {
    let name = repos
        .iter()
        .map(|r| Repo::resolved(r).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_else(|| "repo".into()))
        .collect::<Vec<_>>()
        .join("+");
    joined(&name, graphs)
}

/// Parts as one graph named `name` (one part is its own graph), joined where one part requests
/// another's routes.
pub fn joined(name: &str, graphs: Vec<Graph>) -> Graph {
    let mut g = if graphs.len() == 1 { graphs.into_iter().next().unwrap() } else { merge(name, graphs) };
    join(&mut g);
    g
}

/// A graph's parts and every node's part: the top-level packages it holds (a crate of a
/// workspace, a Python package, an app); what sits beside them (scripts, notebooks) belongs
/// to the first.
pub fn assign(g: &mut Graph, repo: &Repo, language: &dyn crate::language::Language) {
    let lang = language.lang();
    // a library read for its types is the environment's, not a part of the repository
    let mut ids: Vec<String> = g
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Module && n.is_pkg && !n.library && !n.id.contains('.'))
        .map(|n| n.id.clone())
        .collect();
    if ids.is_empty() {
        ids.push(g.root.clone());
    }
    // the package named after the graph comes first: scripts and notebooks are routes into it
    ids.sort_by_key(|id| id != &g.root);
    let (leaves, structural) = (language.leaves(), language.structural());
    let parts: Vec<Part> = ids
        .iter()
        .map(|id| Part {
            id: id.clone(),
            language: lang,
            dir: g.project_root.clone(),
            leaves,
            library: language.library(repo, g, id),
            structural,
        })
        .collect();
    g.parts = parts;
    let known: HashSet<&String> = ids.iter().collect();
    let part = |id: &str| known.get(&id.split('.').next().unwrap_or("").to_string()).map_or(&ids[0], |p| *p);
    // what the repository's own code defines: a library stands in no part of it, and what is read of one holds the part that
    // reads it, whose language it is read in
    let own: HashSet<String> = g.nodes.iter().filter(|n| !n.library && n.kind != NodeKind::External).map(|n| n.id.clone()).collect();
    for n in &mut g.nodes {
        // a sum written in place stands in the part all its variants stand in, and in none where there is no such part
        n.part = match sum::is(&n.id) {
            true => sum::stands(sum::variants(&n.id).map(|v| own.contains(v).then(|| part(v)))).cloned().unwrap_or_default(),
            false => part(&n.id).clone(),
        };
    }
    // a Makefile beside the packages is a route into the first, as a script is
    for t in &mut g.make {
        t.part = ids[0].clone();
    }
}

/// Graphs side by side: their nodes, edges, files and routes, their languages, the calls they did
/// not follow, counted by name over all of them, and the bodies they linked. No graphs are the empty graph, which has no
/// language and no project root.
///
/// The graphs are glued along what they share (`mathematics.md`, Coproducts): an id two of them hold
/// names one node, a library both read from one directory or a name past the code both name, and the
/// merge holds it once, as the first graph that holds it reads it, with the lines out of it that graph
/// draws. The parts of a repository read a library they share over what all of them reach
/// (`read_current_parts`), so each part's reading of its node is that one reading. A sum written in place, which one part
/// may hold through a library alone and another write itself, is the library's where it is so in every part that holds it
/// (`GraphBuilder::mark_library`).
pub fn merge(name: &str, graphs: Vec<Graph>) -> Graph {
    let mut out = Graph {
        root: name.to_string(),
        language: graphs.iter().flat_map(|g| g.language.iter()).collect(),
        project_root: graphs.first().map(|g| g.project_root.clone()).unwrap_or_default(),
        ..Default::default()
    };
    let mut made = HashSet::new();
    let mut unresolved: HashMap<String, u32> = HashMap::new();
    // the graph each node is held from
    let mut from: HashMap<String, usize> = HashMap::new();
    let written: HashSet<String> =
        graphs.iter().flat_map(|g| &g.nodes).filter(|n| sum::is(&n.id) && !n.library).map(|n| n.id.clone()).collect();
    for (i, g) in graphs.into_iter().enumerate() {
        out.parts.extend(g.parts);
        out.nodes.extend(g.nodes.into_iter().filter(|n| *from.entry(n.id.clone()).or_insert(i) == i).map(|mut n| {
            n.library &= !written.contains(&n.id);
            n
        }));
        out.edges.extend(g.edges.into_iter().filter(|e| from.get(&e.src).map_or(true, |&j| j == i)));
        for (root, d) in g.libraries {
            out.libraries.entry(root).or_insert(d);
        }
        for (file, text) in g.files {
            // a library's file two parts read keeps the lines either shows
            match out.files.get_mut(&file) {
                Some(had) if *had != text => *had = overlay(had, &text),
                Some(_) => {}
                None => {
                    out.files.insert(file, text);
                }
            }
        }
        out.make.extend(g.make.into_iter().filter(|t| made.insert(t.id.clone())));
        out.stats.modules += g.stats.modules;
        out.stats.unresolved_calls_total += g.stats.unresolved_calls_total;
        out.stats.unresolved_calls += g.stats.unresolved_calls;
        out.stats.linked_bodies += g.stats.linked_bodies;
        out.stats.linked_library_bodies += g.stats.linked_library_bodies;
        for (folder, n) in g.stats.unread {
            *out.stats.unread.entry(folder).or_default() += n;
        }
        for (call, n) in g.stats.unresolved_calls_top {
            *unresolved.entry(call).or_default() += n;
        }
    }
    out.stats.unresolved_calls_top = ranked(unresolved);
    out.recount();
    out
}

/// Two texts of one file, each with blank lines where it shows nothing: line by line the first's
/// where it shows one, else the second's, as long as the longer.
fn overlay(had: &str, text: &str) -> String {
    let (mut a, mut b) = (had.split('\n'), text.split('\n'));
    let mut lines = vec![];
    loop {
        let line = match (a.next(), b.next()) {
            (None, None) => break,
            (Some(x), Some(y)) if x.is_empty() => y,
            (Some(x), _) => x,
            (None, Some(y)) => y,
        };
        lines.push(line);
    }
    lines.join("\n")
}

/// Counts of names, the most first and equal counts by name: the order a graph keeps the calls it
/// did not follow in.
fn ranked(counts: HashMap<String, u32>) -> Vec<(String, u32)> {
    let mut top: Vec<(String, u32)> = counts.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    top
}

/// Requests between parts: a request one part makes whole and none of its own routes serves is a
/// `requests` edge from the function that makes it whole to the handler of another part's route
/// that serves it, by method and path.
pub fn join(g: &mut Graph) {
    if g.parts.len() < 2 {
        return;
    }
    let mut routes: HashMap<&str, Vec<&Node>> = HashMap::new();
    for n in &g.nodes {
        routes.entry(n.part.as_str()).or_default().push(n);
    }
    let routes: Vec<(&str, Vec<Served>)> = routes.into_iter().map(|(part, nodes)| (part, served(nodes))).collect();
    let mut edges: BTreeMap<(String, String), String> = BTreeMap::new();
    for n in g.nodes.iter().filter(|n| !n.asks.is_empty()) {
        for ask in &n.asks {
            for (part, served) in &routes {
                if *part == n.part {
                    continue;
                }
                for s in serving(served, ask) {
                    edges.entry((n.id.clone(), s.handler.clone())).or_insert_with(|| s.path().to_string());
                }
            }
        }
    }
    for ((src, dst), via) in edges {
        g.edges.push(Edge {
            src,
            dst,
            kind: EdgeKind::Requests,
            via: Some(via),
            weight: None,
            arms: vec![],
            uses: false,
            spelled: Spelled::ByName,
            line: None,
            hands_on: false,
        });
    }
    g.recount();
}
