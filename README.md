<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/band-dark.svg">
    <img src="docs/img/band-light.svg" width="100%" alt="Atlas: the cellular automaton Rule 30 as a band, its logo standing in it, an A that Rule 30 holds, five of its cells joined as a route">
  </picture>
</p>

<h1 align="center">Atlas</h1>

<p align="center"><b>Atlas — your code's topology</b></p>

<p align="center">
  <a href="https://atlas.pttrn.io/"><b>Take the tour</b></a> ·
  <a href="#install">Install</a> ·
  <a href="https://atlas.pttrn.io/releases/">What's new</a> ·
  <a href="docs/llms.txt">For agents</a>
</p>

<p align="center">
  <a href="https://claude.com/claude-code"><img src="https://img.shields.io/badge/built%20with-Claude-D97757?logo=claude&logoColor=white" alt="Built with Claude"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="AGPL-3.0"></a>
  <a href="https://atlas.pttrn.io/"><img src="https://atlas.pttrn.io/badge.svg" alt="atlas: drawn on push"></a>
  <a href="https://atlas.pttrn.io/atlas.html"><img src="https://atlas.pttrn.io/questions.svg" alt="atlas: questions it asks of its own code"></a>
  <img src="https://img.shields.io/badge/status-alpha-C43A14" alt="Alpha">
  <img src="https://img.shields.io/badge/reads-Python%20·%20Rust%20·%20TypeScript-555" alt="Reads Python, Rust and TypeScript">
</p>

Atlas draws your code as a small piece of mathematics: objects, functions, and the topology of
how they are connected. You and your coding agent look at the same picture, which makes it easier
to collaborate.

## The same figure from two very different programs

Smooth the monthly sunspot counts since 1749 and draw them. Two programs make exactly this
figure, one a sloppy script and one typed and elegant, and the output cannot tell them apart.
Atlas can.

<p align="center">
  <img src="docs/img/showcase/sunspots.png" width="60%" alt="SILSO's monthly mean sunspot number since 1749, a thin grey line, with its 13-month mean in blue over it: the eleven-year solar cycle">
</p>

<h3 align="center">A sloppy script</h3>
<p align="center">
  <a href="https://atlas.pttrn.io/showcase/python-sloppy.html"><img src="docs/img/showcase/python-sloppy.png" width="100%" alt="Atlas's picture of the sloppy script: every step reads and changes one global, Global(sunspots.df), and two of them pick their own files"></a>
</p>

<h3 align="center">Typed and elegant</h3>
<p align="center">
  <a href="https://atlas.pttrn.io/showcase/python-clean.html"><img src="docs/img/showcase/python-clean.png" width="100%" alt="Atlas's picture of the typed pipeline: download runs only when no raw CSV is kept, the CSV stands between download and load, a DataFrame passes from load to smooth to Trend.save, and the command names every file"></a>
</p>

Click a picture to open it live in Atlas. [The tour](https://atlas.pttrn.io/#example) says
what to see in them.

## It opens on what each part is for

`atlas-code view .` opens on the outline of a program: its parts from top to bottom in the order they use one another, each
with what its author says it is for, the names it offers the others, and how much of it they reach. It is the first thing
you want to know of code you did not write, your agent's included. Click a block to open it into its own; the Flowchart
beside it draws what flows there. [How to read it](docs/reference/guide.md#reading-the-picture).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/outline-dark.png">
    <img src="docs/img/outline-light.png" width="100%" alt="The outline Atlas opens on for the sunspots program: the package itself and cli on top, series and plot below it, download and settings at the bottom, each with what it is for, the names it offers and how much of it is used from outside">
  </picture>
</p>

## What you do with it

[**Take the tour**](https://atlas.pttrn.io/): every step below, drawn from a real run.

- [**Port it, and see whether the design survived.**](https://atlas.pttrn.io/#languages) The same pipeline in Python, Rust and TypeScript, in the same picture.
- [**Say exactly what you mean: point at it.**](https://atlas.pttrn.io/#point) Notes on a box, and the agent's answer on it.
- [**Design the next feature before you write it.**](https://atlas.pttrn.io/#design) A vision, then a prophecy, then the code.
- [**See what a change did, without reading the diff.**](https://atlas.pttrn.io/#changed) Two commits as one picture.
- [**Let your README draw itself.**](https://atlas.pttrn.io/#readme) Every push redraws the picture of your code, on GitHub ([how](docs/reference/ci.md)).

## Atlas, drawn by Atlas

Every push to `main` draws Atlas's own `analyze` route, the part that reads a repository, and the
workflow behind it is [one you can copy](docs/reference/ci.md). Click the picture to open it live.

<p align="center">
  <a href="https://atlas.pttrn.io/atlas.html">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://atlas.pttrn.io/atlas-dark.png">
      <img src="https://atlas.pttrn.io/atlas.png" width="100%" alt="The picture Atlas draws of its own analyze route: a repository is read, then analyzed into a graph">
    </picture>
  </a>
</p>

## Atlas Studio

The picture, its history and a terminal in one window, one workspace per repository. Here Studio has
Atlas itself open: the flowchart of every entry point in the middle, the README in the preview beside
it, and a shell underneath for you and your agent.

<p align="center">
  <img src="docs/img/studio.webp" width="100%" alt="Atlas Studio with the Atlas repository open: the workspace's files and lessons in the sidebar on the left, the flowchart of route all in the middle with its legend, the README rendered in the preview on the right, and a shell along the bottom">
</p>

On the left are the workspace's files as Atlas reads them, a dot on each file the graph defines
something in. A traced file opens where the picture has it; any other opens in the preview, which
shows source, Markdown, HTML, PDF and images. **History**, above the files, picks two commits and
draws them as one picture. **Lessons**, below them, are Markdown or HTML pages with a Python script to
run and Atlas views to open. Studio carries its own `atlas-code`, so it needs no installed command
line: [install it](#install) on macOS or Windows.

## Install

Atlas comes in two forms, around the same engine:

- **The command line**, `atlas-code`, for macOS, Linux and Windows. `atlas-code view .` opens the outline of a
  repository in your browser, and `atlas-code serve` keeps that page open while you and your agent work.
- [**Atlas Studio**](#atlas-studio), a desktop app for macOS (Apple silicon and Intel) and Windows: the picture, its
  history and a terminal in one window, one workspace per repository. It carries its own `atlas-code`, so
  it needs no installed command line.

The command is `atlas-code`, since other tools (ariga's database toolkit, MongoDB's Atlas CLI) install an
`atlas` too. For the short name, add an alias to your shell: `alias atlas=atlas-code`.

What changed in each release, with pictures: [the release notes](https://atlas.pttrn.io/releases/).

### The command line

**macOS and Linux:**

```bash
curl -fsSL https://raw.githubusercontent.com/raoulg/atlas/main/install.sh | sh
```

**Windows**, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/raoulg/atlas/main/install.ps1 | iex
```

**Homebrew:**

```bash
brew install raoulg/tap/atlas-code
```

**From source**, with a [Rust toolchain](https://rustup.rs):

```bash
cargo install --locked --git https://github.com/raoulg/atlas atlas-code
```

**Nothing to install on your machine**, a managed laptop for instance: a GitHub workflow draws the
page on GitHub's runners and publishes it, to open in the browser. See
[the picture in your README, always current](docs/reference/ci.md).

### Atlas Studio

**macOS**, with Homebrew, into `/Applications`:

```bash
brew install --cask raoulg/tap/atlas-studio
```

or with the script, into `~/Applications`:

```bash
sh -c "$(curl -fsSL https://raw.githubusercontent.com/raoulg/atlas/main/install-studio.sh)"
```

**Windows**, in PowerShell, for you alone and without administrator rights:

```powershell
irm https://raw.githubusercontent.com/raoulg/atlas/main/install-studio.ps1 | iex
```

Every [release](https://github.com/raoulg/atlas/releases/latest) also has the disk images
(`atlas-studio-aarch64-apple-darwin.dmg` for Apple silicon, `atlas-studio-x86_64-apple-darwin.dmg` for
Intel) and the Windows setup program.

**The first start.** Studio is not signed with a paid identity, so the system asks once before it
opens an app installed with Homebrew or from a downloaded disk image or setup program:

- **macOS** says Atlas Studio cannot be opened. Close that dialog, open **System Settings ›
  Privacy & Security**, scroll down to the line about Atlas Studio, choose **Open Anyway** and confirm
  with your password. From then on Studio opens as any app, its own updates included.
- **Windows** SmartScreen says it protected your PC: choose **More info**, then **Run anyway**.

The install scripts download with `curl`, which leaves no mark of the internet on the app, so what
they install opens without asking. [More on installing Studio](docs/reference/install.md#atlas-studio).

### After installing

The nightly channel, how Atlas and Studio tell you about updates, and registering Atlas with your
coding agent: [install](docs/reference/install.md).

Alpha: what Atlas reads and draws changes from one minor version to the next. Built by Raoul Grouls
with [Claude Code](https://claude.com/claude-code). [AGPL-3.0](LICENSE).
