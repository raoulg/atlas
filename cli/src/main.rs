mod history;
mod home;
mod http;
mod log;
mod mcp;
mod outline;
mod page;
mod prefs;
mod serve;
mod shared;
mod update;
mod version;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Result;
use atlas_engine::changes;
use atlas_engine::look::{Ink, Look};
use atlas_engine::outline::Outline;
use atlas_engine::repo::Repo;
use atlas_engine::sight::Sight;
use atlas_engine::{parts, principles, remote, Graph, Options};
use clap::builder::styling::{AnsiColor, Effects, Style, Styles};
use clap::{Parser, Subcommand};

/// The logo's colours in the terminal's own palette: structure in petrol (cyan), commands in ink.
const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Cyan.on_default().effects(Effects::BOLD))
    .usage(AnsiColor::Cyan.on_default().effects(Effects::BOLD))
    .literal(Style::new().effects(Effects::BOLD))
    .placeholder(AnsiColor::Cyan.on_default())
    .valid(AnsiColor::Cyan.on_default())
    .invalid(AnsiColor::Red.on_default().effects(Effects::BOLD))
    .error(AnsiColor::Red.on_default().effects(Effects::BOLD));

/// The logo's A, over the window of Rule 30 the logo shows (generations 37 to 49, columns 4 to 16
/// from the seed): `a` a cell of the route, light grey; `P` a place it joins, petrol; `R` the
/// place where it ends, vermilion.
const LOGO_A: [&str; 13] = [
    ".............",
    ".............",
    "......P......",
    "......aa.....",
    ".....a.a.....",
    ".....a..a....",
    "....a...a....",
    "....a....a...",
    "...PaaaaaP...",
    "...a......a..",
    "..P.......R..",
    ".............",
    ".............",
];

/// The logo, wider: Rule 30 grown from one cell, the same generations, with the A where the logo
/// has it. Two cells share a character (`▀`, `▄`, `█`), so a cell is about square.
fn banner() -> String {
    const FIRST: usize = 37;
    const ROWS: usize = 13;
    // the columns drawn, from the seed: the logo's 4..=16 in the middle
    const LEFT: i32 = -14;
    const COLS: i32 = 49;
    let span = (FIRST + ROWS) as i32;
    let width = (2 * span + 1) as usize;
    let mut row = vec![false; width];
    row[span as usize] = true;
    let mut window = vec![];
    for generation in 0..FIRST + ROWS {
        if generation >= FIRST {
            window.push(row.clone());
        }
        // Rule 30: a cell lives when its left neighbour differs from (itself or its right neighbour)
        row = (0..width).map(|i| (i > 0 && row[i - 1]) ^ (row[i] || (i + 1 < width && row[i + 1]))).collect();
    }
    let rule = AnsiColor::BrightBlack;
    let colour = |r: usize, c: i32| -> Option<AnsiColor> {
        let x = c - 4;
        if (0..13).contains(&x) {
            match LOGO_A[r].as_bytes()[x as usize] {
                b'a' => return Some(AnsiColor::White),
                b'P' => return Some(AnsiColor::Cyan),
                b'R' => return Some(AnsiColor::Red),
                _ => {}
            }
        }
        window[r][(span + c) as usize].then_some(rule)
    };
    let (dim, bold) = (Style::new().effects(Effects::DIMMED), Style::new().effects(Effects::BOLD));
    let mut lines = vec![];
    for pair in (0..ROWS).step_by(2) {
        let mut line = String::new();
        for c in LEFT..LEFT + COLS {
            let (up, down) = (colour(pair, c), if pair + 1 < ROWS { colour(pair + 1, c) } else { None });
            let (glyph, style) = match (up, down) {
                (None, None) => (' ', Style::new()),
                (Some(u), None) => ('▀', u.on_default()),
                (None, Some(d)) => ('▄', d.on_default()),
                (Some(u), Some(d)) if u == d => ('█', u.on_default()),
                (Some(u), Some(d)) => ('▀', u.on(d)),
            };
            line += &format!("{style}{glyph}{style:#}");
        }
        lines.push(line);
    }
    lines[2] += &format!("   {bold}atlas{bold:#}");
    lines[3] += &format!("   {dim}{}{dim:#}", version::VERSION.as_str());
    lines.join("\n")
}

/// The help's layout, clap's own with the banner on top. The banner is written into the template,
/// not handed over as text before the help: the help is wrapped to the terminal, and the banner is a
/// picture whose lines must stay whole.
fn help_template() -> String {
    format!("{}\n\n{{about-with-newline}}\n{{usage-heading}} {{usage}}\n\n{{all-args}}{{after-help}}", banner())
}

fn examples() -> String {
    let (head, cmd, dim) = (STYLES.get_header(), STYLES.get_literal(), Style::new().effects(Effects::DIMMED));
    let rows = [
        ("atlas-code serve", "a page to work in with your agent"),
        ("atlas-code view", "the same picture as one HTML file"),
        ("atlas-code view ../api ../web", "two repositories as parts of one picture"),
        ("atlas-code view notebooks/explore.ipynb", "one file, opened on its route"),
        ("atlas-code view https://github.com/o/r/tree/main/src/pkg", "one folder of a repository on GitHub"),
        ("atlas-code outline", "what each package is for and what uses what"),
        ("atlas-code check", "where code and principles disagree"),
        ("atlas-code revelation", "what is left to build"),
        ("atlas-code changes", "what your edits did to the routes"),
        ("atlas-code changes v1..main", "what changed between two revisions"),
        ("atlas-code history", "pick two commits, see them as one picture"),
        ("claude mcp add atlas -- atlas-code mcp", "give Claude Code the same picture"),
    ];
    let mut s = format!("{head}Examples:{head:#}\n");
    for (c, what) in rows {
        // a command longer than its column gets the line to itself, and its words the next one
        match c.chars().count() {
            n if n < 36 => s += &format!("  {cmd}{c:<36}{cmd:#}{dim}{what}{dim:#}\n"),
            _ => s += &format!("  {cmd}{c}{cmd:#}\n  {:<36}{dim}{what}{dim:#}\n", ""),
        }
    }
    s += &format!("\n{head}Exit status:{head:#}\n");
    for (code, what) in EXIT {
        s += &format!("  {cmd}{code:<36}{cmd:#}{dim}{what}{dim:#}\n");
    }
    s
}

/// How a decision is written that sets a finding of `atlas-code check` aside: in the code, or by
/// path in `.atlasignore` (`docs/reference/principles.md`).
fn decisions() -> String {
    let (head, cmd, dim) = (STYLES.get_header(), STYLES.get_literal(), Style::new().effects(Effects::DIMMED));
    format!(
        "{head}Decisions:{head:#}
  Where the code is right as it is, write the decision down with its reason: check sets the
  findings it answers aside, counts them, lists them with --all and keeps them in --json.

  In the code, after the line comment, for that line or the line below:
    {cmd}# atlas: ignore[changes] in place for the frame rate{cmd:#}
  For whole paths, one a line in {cmd}.atlasignore{cmd:#} at the top of the repository:
    {cmd}src/sim/particles.py  changes  # in place for the frame rate{cmd:#}
    {cmd}src/legacy/**                  # ported pipeline, rewrite planned{cmd:#}
  {dim}A pattern as .gitignore writes one, the principles it answers, the reason after #.
  No principle named answers them all; a decision that answers nothing is asked about.{dim:#}
"
    )
}

/// What the exit status says, as ruff and grep say it: what was asked is done, `atlas-code check` has
/// something to ask, or Atlas could not do what was asked (a path it cannot read, a clone that
/// fails, a command line it does not take).
const EXIT: [(u8, &str); 3] = [
    (0, "done; atlas-code check has nothing to ask"),
    (1, "atlas-code check has something to ask"),
    (2, "Atlas could not do what was asked"),
];

#[derive(Parser)]
#[command(
    name = "atlas-code",
    version = version::VERSION.as_str(),
    about = "Atlas — your code's topology.",
    help_template = help_template(),
    after_help = examples(),
    styles = STYLES
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
    /// How far to read into the libraries the code calls
    ///
    /// 0 not at all, 1 the modules its calls go into, 2 also the modules of those libraries they
    /// call, and so on.
    #[arg(long, global = true, default_value_t = 1, value_name = "ROUNDS", help_heading = "Global options")]
    libraries: usize,
    /// Read everything anew: use nothing earlier readings kept, and keep nothing
    #[arg(long, global = true, help_heading = "Global options")]
    no_cache: bool,
}

#[derive(Subcommand)]
enum Cmd {
    /// The picture of a repository as a page to work in with your agent
    ///
    /// Serves a repository's page on this machine, drawn anew when its code changes and shared with
    /// an agent: what the page shows, where the agent points it, and the notes written on its boxes
    /// and lines (`atlas-code mcp`: `shown`, `look`, `notes`, `resolve`).
    Serve {
        /// Repository root; default: the current directory.
        repo: Option<PathBuf>,
        /// The port to serve at, on 127.0.0.1
        ///
        /// Default: the repository's own, the same each time so that a link to a place in it keeps
        /// working, else a free one; 0: a free one.
        #[arg(long)]
        port: Option<u16>,
        /// Serve without opening a browser.
        #[arg(long)]
        no_open: bool,
        /// Stop when standard input closes
        ///
        /// For a program that starts the server: the server ends with it, however it ends.
        #[arg(long)]
        exit_on_stdin_close: bool,
    },
    /// The same picture as one HTML file, to keep or send
    ///
    /// Writes the picture of one or more repositories as one HTML file and opens it: what `atlas
    /// serve` exports.
    View {
        /// Repository roots, files or git URLs; default: the current directory
        ///
        /// Several become parts of one page. A `…/tree/<ref>/<folder>` URL names one folder. A folder of
        /// a project is read with the project, and the page opens on the outline of the packages it
        /// holds, or on the module its scripts run; a file, even where git ignores it, on its route.
        repos: Vec<PathBuf>,
        /// Where to write the page; default: `.atlas/<project>.html` at the top of the repository
        #[arg(long)]
        out: Option<PathBuf>,
        /// Write the page without opening a browser.
        #[arg(long)]
        no_open: bool,
        /// Draw this revision and the working tree as one picture
        ///
        /// What was added, removed and changed since it is marked (one repository).
        #[arg(long)]
        since: Option<String>,
        /// With `--since`: compare with this revision instead of the working tree.
        #[arg(long, requires = "since")]
        until: Option<String>,
        /// Open the page in this view, as JSON: `{"route": <entry id>}`
        ///
        /// Without it a page opens on the outline of the folder named, but for one whose scripts run one module, which opens on
        /// that route, and a file on its place in the flowchart. `"outline": true` asks for the outline of the `part` or the
        /// `focus` named, else of the program, `"beside": true` sets the blocks in `focus` beside one another, and `"groups"` holds
        /// the groups it is drawn with, as the file of `atlas-code outline --groups` has them. Also
        /// `"open": {"functions": [<id>, ..]}`, `"compact": true` (a route drawn compact), and `kind`, `part`, `focus`, and the
        /// opened `parts`, `units`, `steps`, `families`, `places`, `dirs`, `classes`, `bases`, `flat`, `libraries`, as the
        /// page's address writes them.
        #[arg(long, value_name = "JSON")]
        view: Option<Sight>,
        /// Write how long each phase took (read, check, flow, page), in seconds, how many bodies the
        /// reading linked, and where the reading's time went, stage by stage, as JSON to this file
        #[arg(long, value_name = "FILE", hide = true)]
        timings: Option<PathBuf>,
    },
    /// What each block of a program is for, what it offers and what uses what
    ///
    /// The packages of a repository, or of a folder in it, in the order they use one another: each with the names the others
    /// reach it by, how much of it they run, what starts in it and what it touches of the world. Packages that use one another
    /// round are named, with the thinnest link first and where it is written. A level of one package is that package, opened; of
    /// more than 15 blocks each is a line: what it is for and how much of it the others use.
    Outline {
        /// Repository root, a folder or file in it, or a git URL; default: the current directory
        ///
        /// A folder of a project is read with the project: its packages, and the rest of the program as one block around them.
        repo: Option<PathBuf>,
        /// The blocks inside this one, by its name, its id or its folder (`--of measure`)
        #[arg(long, value_name = "BLOCK")]
        of: Option<String>,
        /// The outline that follows from a grouping: a few names with the code each holds, as a JSON file or `-` for standard input
        ///
        /// `{"groups": [{"name": "Runs", "holds": ["shop.orders", "shop.web.page"]}]}`. A group holds parts, packages, modules (`x$` is
        /// a module's own code), classes and functions, by the ids `--json` gives or by a name the outline prints, and groups written
        /// inside it. It is a block of the outline, in the smallest block of the code that all of it stands in, or further out where
        /// it names a block it stands outside of (`"outside": "shop"`); its lines, its interface, how open it is and the order are the
        /// code's. `--of Runs` shows what it holds. Nothing is written or kept.
        #[arg(long, value_name = "FILE")]
        groups: Option<PathBuf>,
        /// Print the outline as JSON, every name with who uses it and how often.
        #[arg(long, conflicts_with = "mermaid")]
        json: bool,
        /// Print the outline as a Mermaid flowchart, for a page of documentation.
        #[arg(long)]
        mermaid: bool,
    },
    /// Where the code and the design principles disagree, each with a question
    ///
    /// Exit status 0 when there is nothing to ask, 1 when there is, 2 when Atlas could not read the
    /// repository.
    #[command(after_long_help = decisions())]
    Check {
        /// Repository root or git URL; default: the current directory.
        repo: Option<PathBuf>,
        /// Print the findings as JSON, those set aside among them.
        #[arg(long)]
        json: bool,
        /// List the findings set aside too, each with the decision that answers it
        ///
        /// A decision is a comment in the code (`# atlas: ignore[changes] in place for the frame
        /// rate`) or an entry of `.atlasignore`; the summary counts what they set aside.
        #[arg(long)]
        all: bool,
    },
    /// The sketch code kept in the tree, and what is left to build
    ///
    /// Every prophecy in the tree (sketch code marked as not built yet), what it replaces and what
    /// is left of it.
    Revelation {
        /// Repository root or git URL; default: the current directory.
        repo: Option<PathBuf>,
        /// Print the standings as JSON.
        #[arg(long)]
        json: bool,
        /// Only the sealed prophecies, with the state of the issue each waits on
        ///
        /// The state is asked of GitHub with `gh`.
        #[arg(long)]
        seals: bool,
    },
    /// What your edits did to the routes, their places and the findings
    ///
    /// What the working tree changes against a git revision, or one revision against another:
    /// routes, their steps and places, findings.
    Changes {
        /// The revision to compare with (`HEAD~2`), or two revisions (`v1..main`); default: HEAD.
        rev: Option<String>,
        /// Repository root; default: the current directory.
        #[arg(long)]
        repo: Option<PathBuf>,
        /// Print the changes as JSON.
        #[arg(long)]
        json: bool,
    },
    /// The picture for your coding agent, over MCP
    ///
    /// Serves Atlas to a coding agent over MCP (stdio): principles, check, explain, outline, routes, route,
    /// view, changes, and with `atlas-code serve`, shown, look, notes, answer.
    Mcp,
    /// The history in your browser: pick two commits, see them as one picture
    ///
    /// Serves a repository's history on this machine and opens it in the browser: its commits, and
    /// the picture of one of them or of two as one.
    History {
        /// Repository root; default: the current directory.
        repo: Option<PathBuf>,
        /// The port to serve at, on 127.0.0.1; default: a free one.
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Serve without opening a browser.
        #[arg(long)]
        no_open: bool,
    },
    /// A repository's graph as JSON
    Analyze {
        /// Repository root, a package directory, or a git URL.
        repo: PathBuf,
        /// Package directory, when discovery picks the wrong one.
        #[arg(long)]
        package: Option<PathBuf>,
        /// Where to write the graph; default: `.atlas/graph.json` at the top of the repository
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
}

/// The page of `repos`, or of one of them `since` a revision (`until` another), written to `out`,
/// else beside `home`, the folder of the first of them when it is not a clone. It opens in `sight`,
/// and where the reading of the `places` named on the command line starts. How long each phase took goes to `timings`, as
/// JSON, where one is named, with the stages of the reading (`atlas_engine::clock`).
fn view(
    (repos, places): (&[PathBuf], &[PathBuf]),
    opts: &Options,
    (out, home): (Option<PathBuf>, Option<&Path>),
    shown_in_browser: bool,
    (since, until): (Option<&str>, Option<&str>),
    sight: Option<Sight>,
    timings: Option<&Path>,
) -> Result<()> {
    if timings.is_some() {
        atlas_engine::clock::start();
    }
    let mut phases = Phases::new();
    let read = page::reading(repos, opts, since, until)?;
    phases.done("read");
    let findings = read.findings();
    phases.done("check");
    let (graph, compared) = read.drawn();
    // of two readings no outline is drawn, and the view keeps its groups
    page::takes(&graph, sight.as_ref().filter(|_| compared.is_none())).map_err(anyhow::Error::msg)?;
    let flow = atlas_engine::flow::of(&graph);
    phases.done("flow");
    let opens = page::Opens::at(&graph, compared.as_ref(), places, sight, None);
    let html = page::Html::of(&graph, &flow, &findings, compared.as_ref(), &opens)?;
    let out = out.unwrap_or_else(|| home::made(home, &format!("{}.html", graph.root)));
    html.write(&out)?;
    phases.done("page");
    if let Some(timings) = timings {
        let s = &graph.stats;
        let linked = serde_json::json!({ "program": s.linked_bodies - s.linked_library_bodies, "library": s.linked_library_bodies });
        phases.took.insert("linked".into(), linked);
        phases.took.insert("stages".into(), serde_json::to_value(atlas_engine::clock::taken())?);
        std::fs::write(timings, serde_json::to_string(&phases.took)?)?;
    }
    eprintln!("{} · wrote {}", page::summary(&graph), out.display());
    if shown_in_browser {
        page::open(out.as_os_str());
    }
    Ok(())
}

/// How long each phase of a command took, in seconds, in the order they ran, how many bodies the
/// reading linked, the program's and the libraries' (`linked`), and the reading's stages, per part
/// and per crate or package (`stages`): what `--timings` writes, for a benchmark to read
/// (`tools/perf.py`).
struct Phases {
    last: std::time::Instant,
    took: serde_json::Map<String, serde_json::Value>,
}

impl Phases {
    fn new() -> Phases {
        Phases { last: std::time::Instant::now(), took: serde_json::Map::new() }
    }

    /// The phase `name` ended now; it began where the one before it ended.
    fn done(&mut self, name: &str) {
        let now = std::time::Instant::now();
        self.took.insert(name.to_string(), (now - self.last).as_secs_f64().into());
        self.last = now;
    }
}

/// The places a page named on the command line opens where their reading starts (`page::Opens::at`): the files named,
/// else the one folder named; none where several folders are.
fn named_or_folder(folders: &[PathBuf], named: &[PathBuf]) -> Vec<PathBuf> {
    match (named, folders) {
        ([], [folder]) => vec![folder.clone()],
        _ => named.to_vec(),
    }
}

/// A repository argument as a folder on disk: a path as it is, a URL cloned for as long as the
/// command runs.
/// A file named instead of a folder is read as part of its project: the nearest folder above it
/// with a manifest, else its own folder. It is read even where git ignores it, and the page opens
/// on its route.
fn project_of(file: &std::path::Path) -> PathBuf {
    let file = Repo::real(file);
    let dir = file.parent().unwrap_or(&file);
    let manifests = atlas_engine::language::manifests();
    page::from_here(dir.ancestors().find(|d| manifests.iter().any(|m| Repo::has(d, m))).unwrap_or(dir))
}

/// A file among the arguments is named: `opts` reads it as one of its project's files.
fn local(arg: PathBuf, opts: &mut Options) -> Result<(PathBuf, Option<remote::Clone>)> {
    let spec = arg.to_string_lossy().to_string();
    if !remote::is_url(&spec) {
        if arg.is_file() {
            opts.named.extend(Repo::resolved(&arg));
            return Ok((project_of(&arg), None));
        }
        return Ok((arg, None));
    }
    eprintln!("cloning {spec}");
    let c = remote::clone(&spec)?;
    Ok((c.dir.clone(), Some(c)))
}

/// The open findings, grouped by principle, each ending in its question, and below them how many
/// each part has and how many the author has set aside, with `all` each of those too; then the
/// decisions that set nothing aside. As JSON, one document that holds every part and those decisions
/// (`{"parts": [{"root", "findings"}], "stale": [..]}`), a finding set aside with its `aside`.
/// Whether everything is answered: nothing open and no stale decision.
fn check(repo: &std::path::Path, opts: &Options, json: bool, all: bool) -> Result<bool> {
    // each part in its own language: what a Python package declares, a crate's compiler checks
    let graphs = parts::analyze_parts(&[repo.to_path_buf()], opts)?;
    let parts: Vec<(&str, Vec<principles::Finding>)> =
        graphs.iter().map(|g| g.root.as_str()).zip(atlas_engine::aside::check_all(&graphs)).collect();
    let stale = atlas_engine::aside::stale(&graphs.iter().zip(&parts).map(|(g, (_, f))| (g, f.as_slice())).collect::<Vec<_>>());
    if json {
        let reports: Vec<serde_json::Value> =
            parts.iter().map(|(root, findings)| serde_json::json!({ "root": root, "findings": findings })).collect();
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "parts": reports, "stale": stale }))?);
    } else {
        let look = look();
        for (i, (root, findings)) in parts.iter().enumerate() {
            print!("{}{}", if i > 0 { "\n" } else { "" }, principles::report(root, findings, &look));
        }
        if all {
            for (root, findings) in &parts {
                print!("{}", principles::set_aside(root, findings, &look));
            }
        }
        let counted: Vec<(&str, &[principles::Finding])> = parts.iter().map(|(r, f)| (*r, f.as_slice())).collect();
        print!("{}", principles::summary(&counted, &principles::Principle::ALL, &look));
        print!("{}", atlas_engine::aside::report(&stale, &look));
    }
    Ok(stale.is_empty() && parts.iter().all(|(_, f)| f.iter().all(|f| f.aside.is_some())))
}

/// How a report looks here: in a terminal, the logo's colours (principles in petrol, a question's
/// mark in vermilion) at the terminal's width, up to a hundred columns; elsewhere, or with
/// `NO_COLOR`, plain text.
fn look() -> Look {
    use std::io::IsTerminal;
    let terminal = std::io::stdout().is_terminal();
    let mut look = Look::plain();
    look.width = terminal.then(columns).flatten().map(|c| c.min(100));
    if terminal && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty()) {
        look.ink = |ink, s| {
            let style = match ink {
                Ink::Part | Ink::Count | Ink::Asks => Style::new().effects(Effects::BOLD),
                Ink::Principle => AnsiColor::Cyan.on_default().effects(Effects::BOLD),
                Ink::At | Ink::Bar => AnsiColor::Cyan.on_default(),
                Ink::Text => Style::new(),
                Ink::Why => Style::new().effects(Effects::DIMMED.insert(Effects::ITALIC)),
                Ink::Evidence | Ink::Quiet => Style::new().effects(Effects::DIMMED),
                Ink::Ask => AnsiColor::Red.on_default().effects(Effects::BOLD),
            };
            format!("{style}{s}{style:#}")
        };
    }
    look
}

/// The terminal's width in columns.
#[cfg(unix)]
fn columns() -> Option<usize> {
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    // SAFETY: TIOCGWINSZ writes a winsize for the descriptor and nothing else
    let ok = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) } == 0;
    (ok && size.ws_col > 0).then_some(size.ws_col as usize)
}

#[cfg(not(unix))]
fn columns() -> Option<usize> {
    None
}

/// End the process once its standard input reaches its end. The program that started it holds the
/// other end of the pipe, which the system closes when that program ends, by Quit or by a signal.
fn exit_when_stdin_closes() {
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        std::process::exit(0);
    });
}

/// The command, its exit status as `EXIT` says: an error, with its causes, is 2.
fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error: {e:?}");
            ExitCode::from(2)
        }
    }
}

/// The graph `atlas-code analyze` writes: of the package named, else of every part of the repository.
fn analyzed(repo: &Path, package: Option<PathBuf>, opts: Options) -> Result<Graph> {
    match package {
        Some(p) => atlas_engine::analyze(repo, &Options { package: Some(p), ..opts }),
        None => parts::analyze_repo(&[repo.to_path_buf()], &opts),
    }
}

/// The command, and 1 for `atlas-code check` with something to ask. It returns once what it holds is
/// dropped, the temporary clone of a git URL among it, so that is removed whatever the status.
fn run(cli: Cli) -> Result<ExitCode> {
    let mut code = ExitCode::SUCCESS;
    // a person's commands say when a newer build is out; the agent's and the graph's do not
    let update = if matches!(cli.cmd, Cmd::Mcp | Cmd::Analyze { .. }) { None } else { Some(update::begin()) };
    let cache = if cli.no_cache { None } else { atlas_engine::cache::Cache::new(version::VERSION.as_str()) };
    let mut opts = Options { libraries: cli.libraries, cache, ..Options::default() };
    match cli.cmd {
        Cmd::View { repos, out, no_open, since, until, view: sight, timings } => {
            let repos = if repos.is_empty() { vec![std::env::current_dir()?] } else { repos };
            let (repos, clones): (Vec<PathBuf>, Vec<Option<remote::Clone>>) =
                repos.into_iter().map(|r| local(r, &mut opts)).collect::<Result<Vec<_>>>()?.into_iter().unzip();
            let places = named_or_folder(&repos, &opts.named);
            let repos = match repos.as_slice() {
                [folder] => vec![page::project_around(folder, &opts)?],
                _ => repos,
            };
            let home = clones[0].is_none().then(|| repos[0].as_path());
            view((&repos, &places), &opts, (out, home), !no_open, (since.as_deref(), until.as_deref()), sight, timings.as_deref())?
        }
        Cmd::Mcp => mcp::serve(&opts)?,
        Cmd::History { repo, port, no_open } => {
            let repo = match repo {
                Some(r) => r,
                None => std::env::current_dir()?,
            };
            // this machine only: the page shows the repository's code
            history::serve(&repo, std::net::SocketAddr::from(([127, 0, 0, 1], port)), &opts, !no_open)?
        }
        Cmd::Serve { repo, port, no_open, exit_on_stdin_close } => {
            let repo = match repo {
                Some(r) => r,
                None => std::env::current_dir()?,
            };
            if exit_on_stdin_close {
                exit_when_stdin_closes();
            }
            serve::serve(&repo, port, &opts, !no_open)?
        }
        Cmd::Changes { rev, repo, json } => {
            let repo = match repo {
                Some(r) => r,
                None => std::env::current_dir()?,
            };
            let (a, b) = changes::range(rev.as_deref().unwrap_or("HEAD"));
            let c = changes::compare(&repo, a, b, &opts)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&c)?);
            } else {
                print!("{}", atlas_engine::changes::report(&c));
            }
        }
        Cmd::Revelation { repo, json, seals } => {
            let (repo, _clone) = local(
                match repo {
                    Some(r) => r,
                    None => std::env::current_dir()?,
                },
                &mut opts,
            )?;
            for (i, g) in parts::analyze_parts(&[repo.clone()], &opts)?.iter().enumerate() {
                let stands = atlas_engine::revelation::revelation(g);
                let sealed = atlas_engine::revelation::seals(&stands, &|issue| shared::issue_state(&repo, issue));
                let sep = if i > 0 { "\n" } else { "" };
                match (json, seals) {
                    (true, true) => println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "root": g.root, "seals": sealed }))?),
                    (true, false) => {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&serde_json::json!({ "root": g.root, "prophecies": stands, "seals": sealed }))?
                        )
                    }
                    (false, true) => print!("{sep}{}", atlas_engine::revelation::seals_report(&g.root, &sealed)),
                    (false, false) => print!("{sep}{}", atlas_engine::revelation::report(&g.root, &stands, &sealed)),
                }
            }
        }
        Cmd::Outline { repo, of, groups, json, mermaid } => {
            let groups = groups.as_deref().map(outline::given).transpose()?;
            let repo = match repo {
                Some(r) => r,
                None => std::env::current_dir()?,
            };
            // a file is a place in its program as a folder is, so it is read with the folder it lies in and not as a script
            let (place, _clone) = if repo.is_file() { (Repo::real(&repo), None) } else { local(repo, &mut opts)? };
            let folder = place.parent().filter(|_| place.is_file()).unwrap_or(&place);
            let g = parts::analyze_repo(&[page::project_around(folder, &opts)?], &opts)?;
            let o = Outline::of(&g, &outline::asked(&g, &place, of.as_deref(), groups.as_ref()).map_err(anyhow::Error::msg)?);
            match (json, mermaid) {
                (true, _) => println!("{}", serde_json::to_string_pretty(&o)?),
                (_, true) => print!("{}", o.mermaid()),
                _ => print!("{}", o.text(&look())),
            }
        }
        Cmd::Check { repo, json, all } => {
            let (repo, _clone) = local(
                match repo {
                    Some(r) => r,
                    None => std::env::current_dir()?,
                },
                &mut opts,
            )?;
            if !check(&repo, &opts, json, all)? {
                code = ExitCode::from(1);
            }
        }
        Cmd::Analyze { repo, package, out } => {
            let (repo, clone) = local(repo, &mut opts)?;
            let out = out.unwrap_or_else(|| home::made(clone.is_none().then_some(repo.as_path()), "graph.json"));
            let g = analyzed(&repo, package, opts)?;
            if let Some(dir) = out.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&out, serde_json::to_string(&g)?)?;
            let s = &g.stats;
            eprintln!("{} · {} modules · nodes {:?} · edges {:?}", g.root, s.modules, s.nodes, s.edges);
            eprintln!(
                "unresolved {} (top: {})",
                s.unresolved_calls_total,
                s.unresolved_calls_top.iter().take(8).map(|(k, v)| format!("{k}×{v}")).collect::<Vec<_>>().join(", ")
            );
            let u = &s.unresolved_calls;
            eprintln!(
                "  builtin {} · library {} · local {} · unknown {} ({:.1}% of the calls not followed)",
                u.builtin,
                u.library,
                u.local,
                u.unknown,
                100.0 * s.unknown_share()
            );
            eprintln!("entries {} · make targets {}", g.nodes.iter().filter(|n| n.entry.is_some()).count(), g.make.len());
            if let Some(unread) = page::unread(&g) {
                eprintln!("{unread}");
            }
            eprintln!("wrote {}", out.display());
        }
    }
    if let Some(update) = update {
        update.finish();
    }
    Ok(code)
}
