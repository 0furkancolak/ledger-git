<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Logo of Ledger Git">

<h1>Ledger Git</h1>

A git client for the terminal and the desktop that shows history and diffs, stages single lines and never rewrites history.

[Website](https://ledger-git.nafru.com/en/) | [Download](https://github.com/0furkancolak/ledger-git/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

English | [Türkçe](README.tr.md) | [Deutsch](README.de.md)

[![Latest release](https://img.shields.io/github/v/release/0furkancolak/ledger-git?label=release)](https://github.com/0furkancolak/ledger-git/releases/latest)
[![State of the CI](https://github.com/0furkancolak/ledger-git/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/ledger-git/actions/workflows/ci.yml)
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ekran-koyu.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/ekran.png">
  <img src="docs/ekran.png" alt="The window of Ledger Git: branches and tags on the left, the commits with a branch graph, and below them the selected commit with its files and diff">
</picture>

## One wrong button and half a day is gone

In many git clients, discard, hard reset and force push sit a few pixels from the commit button. On the command line, putting one changed line into a commit takes patience.

Ledger Git leaves the dangerous commands out. It has no push, reset, rebase, amend, discarding of changes or forced switching. You read the history, pick files, hunks or single lines and commit them. Your files change only when you switch or create a branch, or make or apply a stash, and git refuses whatever would overwrite unsaved work. Your own hooks may still change files.

## Features

- **Stage exactly what you mean.** Whole files, hunks, or in the window a single line with a click on its `+` or `-`.
- **Search by description.** Filters such as `author:ada since:30d file:src/main.rs code:"fn main"` can be combined.
- **Know where a line came from.** File history and blame lead to the commit that wrote it.
- **See the branches.** A graph, switching, and new branches and tags from any commit.
- **Compare and set aside.** Compare two commits, make and apply stashes.
- **Your own git.** Everything runs through the `git` command, so your settings and hooks apply. If a hook refuses a commit, you see why and your message is kept.
- **Two views.** A terminal screen and a window with light and dark colours. `⌘K` or `Ctrl+K` finds every command by name.

## Install

You need `git` 2.31 or later. All packages include the window.

### macOS

With [Homebrew](https://brew.sh). The Mac package runs on Apple Silicon and Intel.

```sh
brew install --cask 0furkancolak/tap/ledger-git
```

### Windows

With [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install ledger-git
```

### Installers

[The page of the latest release](https://github.com/0furkancolak/ledger-git/releases/latest) has `.dmg` for Mac, `-setup.exe` for Windows and `.deb` for Debian and Ubuntu, and a `.tar.gz` for other Linux systems. The Mac package is signed and approved by Apple. The Windows file is not signed, so Windows warns when it is opened.

### From source

With Rust 1.88 or later, or 1.101 or later for the window:

```sh
git clone https://github.com/0furkancolak/ledger-git
cd ledger-git
cargo install --locked --path .                  # terminal only
cargo install --locked --path . --features gui   # with the window
```

On Linux the window needs a few more packages, listed in [the reference](docs/usage.md#building-from-source).

## Quick start

```sh
ledger-git                  # the repository of the current directory, in the terminal
ledger-git ~/project        # another repository
ledger-git --gui ~/project  # in a window
ledger-git --gui            # asks for a repository when there is none here
```

In the window, the pages Changes, History, Stashes and Statistics are at the top. The most useful keys in both views:

| Key | What it does |
| --- | --- |
| `Tab` | Changes the panel in the terminal screen |
| `Space` | Stages or unstages the selected file or hunk |
| `n`, `p` | Next, previous hunk |
| `c` | Writes the commit message, `Ctrl+S` commits |
| `/` | Searches the history |
| `b` | Switches the branch |
| `f` | Runs `git fetch` |
| `?` | Lists all keys |

## Limits

- **There is no push and no pull.** Both stay with `git` in your terminal. Conflicts are shown but cannot be resolved here, and branches, tags and stashes cannot be deleted.
- Single lines, stashes, blame, comparison, statistics and creating branches or tags are only in the window.
- Do not close the program while a branch is being switched. Git is then stopped, and some files may already be changed.
- Tried on macOS 27.3 on an Apple M4. The packaged app, clicking with the mouse, a real Intel Mac and older versions of macOS were not tried.
- **Nobody has used it on Windows by hand yet.** The tests run there, and the window was opened for a few seconds on a machine of GitHub.
- The window in its present look has not been tried on Linux. Wayland, a real remote server, SSH and signed commits were not tried at all.
- The interface is in English.

[All limits](docs/usage.md#limits)

## Documentation

- [Detailed reference](docs/usage.md): every key and filter, the window, how it works and all limits
- [Changelog](CHANGELOG.md)

## Contributing

Bugs and ideas are welcome in [the issues](https://github.com/0furkancolak/ledger-git/issues). `cargo test` runs the tests. A security problem does not belong in a public issue. [SECURITY.md](SECURITY.md) says how to report it privately.

## Support

If Ledger Git is useful to you, you can support it on [GitHub Sponsors](https://github.com/sponsors/nafrucom). Every feature stays free either way. For anything else there is [the contact page of Nafru](https://nafru.com/en/contact).

## Licence

[Apache-2.0](LICENSE). The licences of the software inside are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
