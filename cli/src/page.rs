//! The page: one reading of a repository, or two drawn as one, in the viewer baked into the binary,
//! and the browser that opens it. `atlas-code view`, `serve`, `history` and `mcp` all draw it in the same
//! steps: the parts are read (`Reading`), the principles asked of them (`Findings`), the parts drawn
//! as one graph and its flow made (`flow::of`), and the page made of those (`Html`).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use atlas_engine::changes::{self, Laid, Named};
use atlas_engine::diff::Diff;
use atlas_engine::flow::Flow;
use atlas_engine::language::{self, Language};
use atlas_engine::model::Part;
use atlas_engine::outline::cut::Cut;
use atlas_engine::outline::Hierarchy;
use atlas_engine::places::worktree_top;
use atlas_engine::principles::Finding;
use atlas_engine::repo::{below, Repo};
use atlas_engine::sight::Sight;
use atlas_engine::story::{Start, Starts};
use atlas_engine::{parts, Graph, ModuleUses, Options};
use serde::Serialize;

/// The viewer, baked into the binary, with its model and its fonts: the layout of the graph it is handed.
const VIEWER: &str = include_str!("../../viewer/index.html");
const PLAN: &str = include_str!("../../viewer/plan.js");
/// How far a drawing of `atlas-code serve` is: the viewer and the loading page measure it alike.
pub(crate) const PROGRESS: &str = include_str!("../../viewer/progress.js");
/// The colours a host such as Studio hands a page it frames, which every served page applies.
pub(crate) const PALETTE: &str = include_str!("../../viewer/palette.js");
const D3: &str = include_str!("../../viewer/vendor/d3.min.js");
const HIGHLIGHT: &str = include_str!("../../viewer/vendor/highlight.min.js");
const ELK: &str = include_str!("../../viewer/vendor/elk.bundled.js");
const ELK_WORKER: &str = include_str!("../../viewer/vendor/elk-worker.min.js");
pub(crate) const FONTS: &str = include_str!("../../viewer/fonts.css");

/// What a page draws, as read: the parts of the repositories, each read in its own language, and,
/// where two readings of one repository are drawn as one, the earlier of them.
pub(crate) struct Reading {
    /// The repositories read, after which the graph is named.
    repos: Vec<PathBuf>,
    /// The parts drawn: of the repositories as they are, or of the later reading.
    parts: Vec<Graph>,
    since: Option<Since>,
}

/// The earlier of two readings drawn as one: the revision it was read at and its parts, the
/// revision of the later, and where the files of both lie.
struct Since {
    a: Named,
    parts: Vec<Graph>,
    b: Named,
    tree: Tree,
}

/// Where the files of a graph lie in the tree of its repository: a reading of a revision or of a vision is read from a
/// directory of its own (`changes::Laid`), and its files are places of the tree all the same.
#[derive(Default)]
pub(crate) struct Tree {
    /// Each directory a reading was read from, with the directory of the tree it stands for.
    read_from: Vec<(PathBuf, PathBuf)>,
}

impl Tree {
    /// The files of `readings` of `repo`, those read from the tree itself among them.
    pub(crate) fn of(repo: &Path, readings: &[&Laid]) -> Tree {
        let elsewhere = readings.iter().filter(|r| r.dir != repo);
        Tree { read_from: elsewhere.map(|r| (r.dir.clone(), Repo::real(repo))).collect() }
    }

    /// Where `file`, as a node names it, lies in the tree: there also where the tree holds it no more, or not yet.
    pub(crate) fn place(&self, file: &str) -> PathBuf {
        let file = Path::new(file);
        self.read_from.iter().find_map(|(dir, stands_for)| Some(stands_for.join(below(file, dir)?))).unwrap_or_else(|| Repo::real(file))
    }
}

/// What the principles ask of what a page draws, each finding at the node it is about, and, where
/// two readings are drawn as one, how many the later raises and resolves.
pub(crate) struct Findings {
    found: Vec<Finding>,
    changed: Option<Changed>,
}

/// How the findings of the later of two readings stand to the earlier's.
#[derive(Serialize, Clone, Copy)]
struct Changed {
    raised: usize,
    resolved: usize,
}

/// How the things of a union stand to the two readings it is of, the revisions they were read at, and where their files
/// lie.
#[derive(Serialize)]
pub(crate) struct Compared {
    #[serde(flatten)]
    diff: Diff,
    a: Named,
    b: Named,
    #[serde(skip)]
    tree: Tree,
}

impl Reading {
    /// The repositories as they are: their parts.
    pub(crate) fn of(repos: &[PathBuf], parts: Vec<Graph>) -> Reading {
        Reading { repos: repos.to_vec(), parts, since: None }
    }

    /// Two readings of `repo` as one: revision `a` as it was read, and revision `b`, whose parts are drawn.
    pub(crate) fn compared(repo: &Path, (a, before): (Named, Laid), (b, after): (Named, Laid)) -> Reading {
        let tree = Tree::of(repo, &[&before, &after]);
        Reading { repos: vec![repo.to_path_buf()], parts: after.parts, since: Some(Since { a, parts: before.parts, b, tree }) }
    }

    /// What the principles still ask of the parts drawn, each part checked in its own language, and,
    /// where two readings are drawn as one, how many findings the later raises and resolves.
    pub(crate) fn findings(&self) -> Findings {
        // each function and type in their words as the page draws it: the parts together, of both readings where it draws two
        let before = self.since.as_ref().map_or(&[][..], |s| s.parts.as_slice());
        let shared = atlas_engine::model::Shared::among(self.parts.iter().chain(before).flat_map(|g| &g.nodes));
        let checked = |gs: &[Graph]| -> Vec<Finding> { gs.iter().flat_map(|g| atlas_engine::aside::check_among(g, &shared)).collect() };
        let found = checked(&self.parts);
        let changed = self.since.as_ref().map(|s| {
            let before = checked(&s.parts);
            let (raised, resolved, _) = changes::raised(&before, &found);
            Changed { raised: raised.len(), resolved: resolved.len() }
        });
        // the page asks what is open; what the author has answered stays with `atlas-code check --all`
        Findings { found: found.into_iter().filter(|f| f.aside.is_none()).collect(), changed }
    }

    /// The parts as one graph, joined where one requests another's routes; where two readings are
    /// drawn as one, the union of the two, with how each of its things stands to them.
    pub(crate) fn drawn(self) -> (Graph, Option<Compared>) {
        let Some(since) = self.since else { return (parts::merged(&self.repos, self.parts), None) };
        let name = self
            .repos
            .first()
            .and_then(|r| Repo::resolved(r))
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "repo".into());
        let (graph, diff) = atlas_engine::diff::union(&name, since.parts, self.parts);
        (graph, Some(Compared { diff, a: since.a, b: since.b, tree: since.tree }))
    }
}

/// What `atlas-code view` reads: the repositories as they are, or one repository since a revision
/// (`since`), until another (`until`) or the working tree.
pub(crate) fn reading(repos: &[PathBuf], opts: &Options, since: Option<&str>, until: Option<&str>) -> Result<Reading> {
    match (since, repos) {
        (None, _) => Ok(Reading::of(repos, parts::analyze_parts(repos, opts)?)),
        (Some(a), [repo]) => compared(repo, a, until, opts),
        (Some(_), _) => anyhow::bail!("--since compares one repository with its history"),
    }
}

/// Revision `a` of `repo` and revision `b` (the working tree when there is none), to be drawn as one.
fn compared(repo: &Path, a: &str, b: Option<&str>, opts: &Options) -> Result<Reading> {
    let (_, named_a) = changes::resolve(repo, a)?;
    let named_b = b.map(|b| changes::resolve(repo, b).map(|(_, n)| n)).transpose()?.unwrap_or_else(changes::worktree);
    let before = changes::laid_at(repo, Some(a), opts)?;
    Ok(Reading::compared(repo, (named_a, before), (named_b, changes::laid_at(repo, b, opts)?)))
}

/// Where a page opens, besides what it draws: on a route by its entry's id, in a sight, pointing at
/// a box by the id of its node, on a file whose code it shows while nothing is selected, and, where
/// `atlas-code serve` serves it, as the drawing the server knows it by, to follow the next.
#[derive(Default)]
pub(crate) struct Opens {
    pub(crate) route: Option<String>,
    pub(crate) sight: Option<Sight>,
    pub(crate) at: Option<String>,
    pub(crate) file: Option<String>,
    pub(crate) served: Option<String>,
}

/// The project a page of the folder `dir` reads, so that the folder is a place in the picture of its program and its
/// modules go by the names the program gives them: the nearest folder above it, in its git worktree, that holds a
/// manifest, one of the folder's own language where the folder can be read alone. A folder that holds a project itself,
/// or lies in none, is read as it is. A folder the project's reading holds no file of is refused, with why: its page
/// would be of a program it is no place in.
pub(crate) fn project_around(dir: &Path, opts: &Options) -> Result<PathBuf> {
    let Some(place) = Repo::resolved(dir).filter(|p| p.is_dir()) else { return Ok(dir.to_path_buf()) };
    let Ok(held) = language::read(&place, opts) else { return Ok(dir.to_path_buf()) };
    let within = |read: Repo, project: PathBuf| match read.left_out(&place) {
        Some(why) => anyhow::bail!("{} holds no file Atlas reads: {why}", dir.display()),
        None => Ok(project),
    };
    if held.asked().is_some() {
        let project = from_here(held.root());
        return within(held, project);
    }
    let alone = parts::roots(&held, opts);
    let own = |l: &dyn Language| alone.is_empty() || alone.iter().any(|(_, lang)| *lang == l.lang());
    let manifests: Vec<&str> = language::languages().iter().filter(|l| own(l.as_ref())).flat_map(|l| l.manifests()).copied().collect();
    let holds = |d: &Path| manifests.iter().any(|m| Repo::has(d, m));
    let around = || {
        let top = worktree_top(&place);
        place.ancestors().skip(1).take_while(|d| d.starts_with(top)).find(|d| holds(d))
    };
    match (!alone.iter().any(|(d, _)| holds(d))).then(around).flatten() {
        Some(project) => within(language::read(project, opts)?, from_here(project)),
        None => within(held, dir.to_path_buf()),
    }
}

/// A folder as a command names it where it is run: from there, where it lies below it.
pub(crate) fn from_here(dir: &Path) -> PathBuf {
    let here = std::env::current_dir().ok().and_then(|c| Repo::resolved(&c));
    match here.as_deref().and_then(|h| dir.strip_prefix(h).ok()) {
        Some(r) if r.as_os_str().is_empty() => PathBuf::from("."),
        Some(r) => PathBuf::from(".").join(r),
        None => dir.to_path_buf(),
    }
}

/// The places of the repository a graph is of: where each file its nodes name lies in the tree, whichever reading named
/// it, and where the reading of a folder or a file of the tree starts (`story::Starts`). `atlas-code view`, `serve`, its
/// file tree and the MCP `view` tool ask it.
pub(crate) struct Places<'g> {
    graph: &'g Graph,
    lies: HashMap<&'g str, PathBuf>,
    starts: Starts<'g>,
    /// The graph is the union of two readings, whose outline is not derived: each place opens in its flowchart.
    compared: bool,
}

impl<'g> Places<'g> {
    /// The places of `graph`; of the two readings it is the union of, where it is `compared`.
    pub(crate) fn of(graph: &'g Graph, compared: Option<&Compared>) -> Places<'g> {
        let here = Tree::default();
        let tree = compared.map_or(&here, |c| &c.tree);
        let mut lies = HashMap::new();
        for n in graph.nodes.iter().filter(|n| !n.library && !n.file.is_empty()) {
            lies.entry(n.file.as_str()).or_insert_with(|| tree.place(&n.file));
        }
        Places { graph, lies, starts: Starts::of(graph), compared: compared.is_some() }
    }

    /// Where a file its nodes name lies in the tree; none for a library's.
    pub(crate) fn place(&self, file: &str) -> Option<&Path> {
        self.lies.get(file).map(PathBuf::as_path)
    }

    /// Where the reading of `place` starts, a file or a folder as the file system resolves it. A folder without code
    /// opens on the part it lies in; most folders of a repository hold none, so that is asked first.
    pub(crate) fn start(&self, place: &Path, file: bool) -> Start {
        if !file && !self.lies.values().any(|f| f.starts_with(place)) {
            let view = Sight { part: self.part_around(place), ..self.whole() };
            return if view == Sight::default() { Start::Overview } else { Start::View(view) };
        }
        let inside = |f: &str| self.place(f).is_some_and(|f| f.starts_with(place));
        match self.compared {
            true => self.starts.flowchart(&inside, file),
            false => self.starts.at(&inside, file),
        }
    }

    /// The view a page opens in that is asked for no place: the outline of the program, and of two readings their flowchart.
    pub(crate) fn whole(&self) -> Sight {
        Sight { outline: !self.compared, ..Sight::default() }
    }

    /// The part `place` lies in, by the innermost project around it: none in a program of one part, which is no part of
    /// it, and none where that project holds several.
    fn part_around(&self, place: &Path) -> Option<String> {
        let around = |p: &'g Part| Some((Repo::real(Path::new(&p.dir)), &p.id)).filter(|(dir, _)| place.starts_with(dir));
        let around: Vec<(PathBuf, &String)> = self.graph.parts.iter().filter_map(around).collect();
        let innermost = around.iter().map(|(dir, _)| dir).max_by_key(|dir| dir.components().count())?;
        match around.iter().filter(|(dir, _)| dir == innermost).collect::<Vec<_>>()[..] {
            [(_, part)] if self.graph.parts.len() > 1 => Some((*part).clone()),
            _ => None,
        }
    }

    /// The file at `place`, by the name the graph's nodes know it by, the later reading's where it is the union of two;
    /// none for a folder, or a file the graph defines nothing in.
    fn defined_in(&self, place: &Path) -> Option<String> {
        self.graph.nodes.iter().find(|n| self.place(&n.file) == Some(place)).map(|n| n.file.clone())
    }
}

impl Opens {
    /// A page of the first of `places`, folders and files on the disk, whose reading starts somewhere in the program
    /// (`Places::start`) opens there: on a route, or, where no `sight` is asked for, on the view of what the place holds or at
    /// its box. Where that place is a file the graph defines something in, the page opens on that file, as the graph names it.
    /// A page of no such place opens on the whole of the program: on its outline, but for a file, which stands in the flowchart.
    pub(crate) fn at(
        graph: &Graph,
        compared: Option<&Compared>,
        places: &[PathBuf],
        sight: Option<Sight>,
        served: Option<String>,
    ) -> Opens {
        let read = Places::of(graph, compared);
        let places: Vec<PathBuf> = places.iter().filter_map(|p| Repo::resolved(p)).collect();
        let whole = Start::View(read.whole());
        let mut starts = places.iter().map(|p| (read.start(p, p.is_file()), p));
        let Some((start, place)) = starts.find(|(start, _)| *start != Start::Overview && *start != whole) else {
            let whole = Some(read.whole()).filter(|v| *v != Sight::default() && !places.iter().any(|p| p.is_file()));
            return Opens { sight: sight.or(whole), served, ..Opens::default() };
        };
        let opens = Opens { file: read.defined_in(place), served, ..Opens::default() };
        match start {
            Start::Route(route) => Opens { route: Some(route), sight, ..opens },
            Start::View(view) if sight.is_none() => Opens { sight: Some(view), ..opens },
            Start::Box { view, at } if sight.is_none() => {
                Opens { sight: Some(view).filter(|v| *v != Sight::default()), at: Some(at), ..opens }
            }
            _ => Opens { sight, ..opens },
        }
    }
}

/// One project as the viewer is handed it: the graph, the flow its routes are read from, what its
/// modules use of one another, the finest cut its outlines are quotients of (none for two readings drawn as one, whose outline
/// is not derived), the findings at the nodes they are about, how its things stand to two readings when it is their union, and
/// where the page opens.
#[derive(Serialize)]
struct Project<'a> {
    #[serde(flatten)]
    graph: &'a Graph,
    flow: &'a Flow,
    uses: Vec<ModuleUses>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outline: Option<Cut>,
    findings: &'a [Finding],
    #[serde(skip_serializing_if = "Option::is_none")]
    diff: Option<Marked<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    open: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    view: Option<&'a Sight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<&'a str>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    served: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    drawn: Option<&'a str>,
}

/// What the viewer is handed: its projects by name, and the build of Atlas that drew them.
#[derive(Serialize)]
struct Payload<'a> {
    projects: BTreeMap<&'a str, Project<'a>>,
    atlas: &'a str,
}

/// A union as the page marks it: how its things stand to the two readings, and how many findings
/// the later raises and resolves.
#[derive(Serialize)]
struct Marked<'a> {
    #[serde(flatten)]
    compared: &'a Compared,
    findings: Changed,
}

/// That the groups of `sight` are a grouping of the program `graph` is, or why they are none, in the words `atlas-code outline` refuses
/// them in: so a page is made, and an open one sent to, only groups it can draw.
pub(crate) fn takes(graph: &Graph, sight: Option<&Sight>) -> Result<(), String> {
    match sight.map(|sight| &sight.groups).filter(|groups| !groups.is_empty()) {
        Some(groups) => Hierarchy::grouped(graph, groups).map(|_| ()),
        None => Ok(()),
    }
}

/// A page: the viewer, with its model and its fonts, holding one project.
pub(crate) struct Html(String);

impl Html {
    /// The viewer holding one graph, its flow and its findings, and, where the graph is the union
    /// of two readings, how it stands to them; opened where `opens` says.
    pub(crate) fn of(graph: &Graph, flow: &Flow, findings: &Findings, compared: Option<&Compared>, opens: &Opens) -> Result<Html> {
        let payload = payload(graph, flow, findings, compared, opens)?.replace("</", "<\\/");
        Ok(Html(Self::template().replacen("/*__DATA__*/null", &payload, 1)))
    }

    /// The served viewer, which asks the server for the current complete snapshot.
    pub(crate) fn shell() -> Html {
        Html(Self::template())
    }

    fn template() -> String {
        let worker = serde_json::to_string(ELK_WORKER).expect("worker source is serializable").replace("</", "<\\/");
        VIEWER
            .replacen("/*__PLAN__*/", PLAN, 1)
            .replacen("/*__PALETTE__*/", PALETTE, 1)
            .replacen("/*__FONTS__*/", FONTS, 1)
            .replacen("/*__D3__*/", D3, 1)
            .replacen("/*__HIGHLIGHT__*/", HIGHLIGHT, 1)
            .replacen("/*__ELK__*/", ELK, 1)
            .replacen("/*__ELK_WORKER__*/null", &worker, 1)
    }

    /// The viewer's complete model, for a served page to receive without loading HTML again.
    pub(crate) fn payload(graph: &Graph, flow: &Flow, findings: &Findings, compared: Option<&Compared>, opens: &Opens) -> Result<String> {
        payload(graph, flow, findings, compared, opens)
    }

    /// The page as a file at `out`, in a folder made for it where there is none.
    pub(crate) fn write(&self, out: &Path) -> Result<()> {
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
        }
        std::fs::write(out, &self.0).with_context(|| format!("writing {}", out.display()))
    }
}

fn payload(graph: &Graph, flow: &Flow, findings: &Findings, compared: Option<&Compared>, opens: &Opens) -> Result<String> {
    let project = Project {
        graph,
        flow,
        uses: graph.between_modules(),
        outline: compared.is_none().then(|| Cut::of(graph)),
        findings: &findings.found,
        diff: compared.zip(findings.changed).map(|(compared, findings)| Marked { compared, findings }),
        open: opens.route.as_deref(),
        view: opens.sight.as_ref(),
        at: opens.at.as_deref(),
        file: opens.file.as_deref(),
        served: opens.served.is_some(),
        drawn: opens.served.as_deref(),
    };
    let payload = Payload { projects: BTreeMap::from([(graph.root.as_str(), project)]), atlas: crate::version::VERSION.as_str() };
    Ok(serde_json::to_string(&payload)?)
}

impl From<Html> for String {
    fn from(html: Html) -> String {
        html.0
    }
}

/// What a page draws, in a line: the project, its parts, how many modules and entries, and what its
/// readers found and did not read.
pub(crate) fn summary(g: &Graph) -> String {
    let parts: Vec<&str> = g.parts.iter().map(|p| p.id.as_str()).collect();
    let entries = g.nodes.iter().filter(|n| n.entry.is_some()).count();
    let unread = unread(g).map(|u| format!(" · {u}")).unwrap_or_default();
    format!("{} · {} · {} modules · {entries} entries{unread}", g.root, parts.join(" + "), g.stats.modules)
}

/// The files the readers found and did not read, in a line, each folder named from the one that
/// holds the whole program.
pub(crate) fn unread(g: &Graph) -> Option<String> {
    g.stats.unread_line(&atlas_engine::tree::path_str(&g.folder()))
}

/// Open a page or an address in the browser the system names.
pub(crate) fn open(target: &std::ffi::OsStr) {
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(target).status();
    #[cfg(target_os = "linux")]
    let status = std::process::Command::new("xdg-open").arg(target).status();
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("cmd").args(["/C", "start", ""]).arg(target).status();
    if let Err(e) = status {
        eprintln!("could not open a browser ({e}); open {} yourself", target.to_string_lossy());
    }
}

#[cfg(test)]
mod tests {
    use super::Html;

    #[test]
    fn viewer_carries_its_scripts_for_offline_opening() {
        let page: String = Html::shell().into();
        for marker in ["/*__D3__*/", "/*__HIGHLIGHT__*/", "/*__ELK__*/", "/*__ELK_WORKER__*/null", "/*__PROGRESS__*/", "/*__PALETTE__*/"] {
            assert!(!page.contains(marker), "missing embedded asset: {marker}");
        }
        assert!(page.contains("https://d3js.org v7.9.0"));
        assert!(page.contains("highlightAuto"));
        assert!(page.contains("ELK_WORKER = \""));
        assert!(!page.contains("<script src=\"https://"));
        assert!(!page.contains("importScripts(\"https://"));
    }

    /// Each phase of a drawing has its own measure: it only rises, keeps even with the time while the
    /// phase takes what it took the last time, fills four fifths by then, never fills before the phase is
    /// done, is whole once the phase is past, and still moves when the phase takes longer than the last
    /// time. What it shows past the time expected depends on the seconds past it alone, so a time expected
    /// that is wrong by any factor never shows a reading still going as nearly done. A phase that reads no
    /// code shows nothing.
    #[test]
    fn progress_rises_and_waits_for_each_phase() {
        let script = format!(
            "{}\n{}",
            super::PROGRESS,
            r#"
const at = (phase, now, elapsed) => progressOf({phases: ["code", "libraries"], phase: now, elapsed, expected: {code: 10, libraries: 30}}, phase);
const seen = [];
for (let t = 0; t <= 100; t += 0.5) seen.push(at("code", "code", t));
const rises = seen.every((p, i) => i === 0 || p >= seen[i - 1]);
const waits = at("code", "code", 1000) < 1 && at("libraries", "libraries", 1e6) < 1;
const past = at("code", "libraries", 0) === 1 && at("libraries", "code", 50) === 0 && at("libraries", "ready", 0) === 1;
const moves = at("libraries", "libraries", 60) > at("libraries", "libraries", 45);
const even = Math.abs(at("code", "code", 5) - 2 * at("code", "code", 2.5)) < 1e-9;
const fifths = Math.abs(at("code", "code", 10) - 0.8) < 1e-9;
const after = (expected, over) => progressOf({phases: ["code"], phase: "code", reads: true, elapsed: expected + over, expected: {code: expected}}, "code");
const seconds = [1, 10, 80, 600].every(e => [0, 5, 70, 300].every(over => Math.abs(after(e, over) - after(1, over)) < 1e-9));
const slow = after(1, 70) < 0.95;
const none = progressOf({phases: ["code"], phase: "code", reads: false, elapsed: 50, expected: {code: 10}}, "code") === 0;
console.log(JSON.stringify({rises, waits, past, moves, even, fifths, seconds, slow, none, start: at("code", "code", 0)}));
"#
        );
        let out = std::process::Command::new("node").args(["-e", &script]).output().expect("node runs (it is on the PATH in CI)");
        let said: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
        assert_eq!(
            said,
            serde_json::json!({"rises": true, "waits": true, "past": true, "moves": true, "even": true, "fifths": true, "seconds": true, "slow": true, "none": true, "start": 0})
        );
    }
}
