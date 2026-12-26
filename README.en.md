<img src="assets/logo/logo.svg" alt="Logo of ledger-git: an open book with a branching line on its pages" width="128">

# ledger-git

[Türkçe](README.md)

A small git client that works in the terminal or in its own window. It shows the history, the changed files and coloured diffs. You can stage files, hunks and single lines, commit, search the history, see who wrote a line, and create branches, tags and stashes.

![The window: branches and tags on the left, the commits, and below them the selected commit with its files and diff](docs/ekran.png)

It has no push, reset, rebase, amend, discarding of changes or forced switching. Your files change only when you switch or create a branch, or make or apply a stash. Git refuses whatever would overwrite unsaved changes. Your own hooks may change files too.

## Install

You need `git` 2.31 or later.

Packages are on the [Releases](https://github.com/0furkancolak/ledger-git/releases) page.

- **macOS (Apple Silicon):** unpack the `.zip` and move `ledger-git.app` to Applications. If Apple has not approved the package, macOS blocks the first start; allow it with "Open Anyway" under System Settings → Privacy & Security. `xcode-select --install` installs git.
- **Linux (x86_64):** unpack the `.tar.gz` and run `ledger-git`. For an entry in the menu, copy the program to `~/.local/bin` and the content of `share` to `~/.local/share`.

From source, with Rust 1.88 or later, or 1.101 or later for the window:

```sh
cargo install --locked --path .                  # terminal only
cargo install --locked --path . --features gui   # with the window
```

On Linux the window needs some packages to build, for example on Ubuntu: `sudo apt-get install libfontconfig-dev libvulkan1 mesa-vulkan-drivers libxkbcommon-x11-dev libwayland-dev`.

## Use

```sh
ledger-git                  # the repository of the current directory, in the terminal
ledger-git ~/project        # another repository
ledger-git --gui ~/project  # in a window
ledger-git --gui            # asks for a repository when there is none here
```

- `?` lists the keys. In the window, `Ctrl+K` (`⌘K` on macOS) opens a list with every command.
- `/` searches messages, authors and ids. Filters can be combined: `author:ada since:30d file:src/main.rs code:"fn main"`.
- In the window, a click on `+` or `-` stages or unstages that line.

## Limits

- Tried on macOS 27.3 (Apple M4): all tests, the terminal screen and the window. The packaged `ledger-git.app`, choosing a folder in the folder dialog, clicking and marking lines with the mouse, a Mac without git, Intel Macs and older versions of macOS were not tried.
- The window in its present look has not been tried on Linux. Wayland, a real remote server, SSH and signed commits were not tried at all.
- Staging of single lines, stashes, blame, comparison, statistics, and creating branches and tags are only in the window.
- There is no pull, no conflict editor, and no deleting of branches, tags or stashes.
- The interface is in English. The [Turkish README](README.md) describes the details and all limits.

## Licence

[MIT](LICENSE). The licences of the included libraries and icons are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
