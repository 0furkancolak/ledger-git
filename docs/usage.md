# Ledger Git: detailed reference

[Türkçe](usage.tr.md) | [Main page](../README.md)

This page has every option and key, how the program works and the full list of limits. The short introduction and the installation are on [the main page](../README.md).

The program has no push, reset, rebase, amend, discarding of changes or forced switching of branches. The files in your working directory change only when you switch or create a branch, or make or apply a stash. Git refuses whatever would overwrite an unsaved change. Stashes cannot be deleted in the program. Hooks that you installed yourself may change your files too.

## Packages

`git` 2.31 or later is needed. The program was tried with git 2.43 and 2.55.

The [Releases](https://github.com/0furkancolak/ledger-git/releases) page has a `.dmg` for macOS, a `-setup.exe` for Windows, and a `.deb` and a `.tar.gz` for Linux. All of them include the window. You can compare a download with `SHA256SUMS` on the same page.

- **macOS (Apple Silicon and Intel):** open the `.dmg` and drag `Ledger Git.app` to the Applications folder. `brew install --cask 0furkancolak/tap/ledger-git` installs the same app and also puts the command `ledger-git` on your `PATH`. The package is signed and approved by Apple. If git is missing, `xcode-select --install` installs it.
- **Linux (x86_64):** install the `.deb`, or unpack the `.tar.gz` and run the `ledger-git` program in it. For an entry in the menu with the `.tar.gz`, copy the program to `~/.local/bin` and the content of the `share` folder to `~/.local/share`.
- **Windows (x86_64):** install with the `-setup.exe` or with Scoop. The package is not signed, so Windows warns at the first start of a copy that was downloaded with a browser. If git is missing, `winget install Git.Git` installs it.

`Ledger Git.app`, the menu entry on Linux and a double click on `ledger-git.exe` on Windows open the window and ask for a repository. You can type the path of the folder or pick it with the "Choose a folder" button.

## Running it

```sh
ledger-git                  # the repository of the current directory, in the terminal
ledger-git ~/project        # another repository
ledger-git --gui ~/project  # in a window
ledger-git --gui            # the repository of the current directory, asks when there is none
ledger-git --help
ledger-git --version
```

After an error, the explanation goes to standard error and the exit code is 1.

### Building from source

The terminal screen builds with Rust 1.88 or later:

```sh
cargo run --release              # the repository of the current directory
cargo run --release -- ~/project # another repository
cargo install --locked --path .  # installs the ledger-git command
```

The window comes with the `gui` feature, which is off by default, and needs Rust 1.101 or later:

```sh
cargo run --release --features gui -- --gui ~/project
cargo install --locked --path . --features gui   # then: ledger-git --gui ~/project
```

On Linux the window needs more packages. On Ubuntu: `sudo apt-get install libfontconfig-dev libvulkan1 mesa-vulkan-drivers libxkbcommon-x11-dev libwayland-dev`. If the program was built without `gui`, `--gui` says how to install it and exits.

The terminal screen:

```text
┌ demo (main) ───────────────────────────────────┐┌ main.rs ──────────────────────────────┐
│Uncommitted changes (3)                         ││diff --git a/main.rs b/main.rs         │
│b6b0d98 (HEAD -> main) Add the notes  Ada, 2026-││index 85118ef..92c1c4c 100644          │
│d72316e First version  Ada, 2026-12-24 21:46    ││--- a/main.rs                          │
│                                                ││+++ b/main.rs                          │
│                                                ││@@ -1,3 +1,3 @@                        │
└───────────────────────────────────── 2 commits ┘│ fn main() {                           │
┌ Files (3) ─────────────────────────────────────┐│-    println!("hello");                │
│[x] M daily notes.md                            ││+    println!("hello world");          │
│[ ] M main.rs                                   ││ }                                     │
│[ ] ? line\nbreak.txt                           ││                                       │
└────────────────────────────────────────────────┘└───────────────────────────────────────┘
```

The first line of the history is the uncommitted changes. `[x]` marks a staged file and `[ ]` one that is not staged. A file with changes on both sides is listed in two lines, one after the other.

Files are sorted by path. A file that you stage or unstage stays in its place, only its mark changes, and the cursor stays on it. To stage files one after another, use `Space`, `↓`, `Space`. A second `Space` on the same file undoes the first, with two exceptions:

- If you unstage a staged rename (`R`), git shows it as two files: the new name (`?`) and the deleted old name (`D`). A second `Space` stages only the new name. If you commit without staging the old name as well, the commit holds both files.
- If the last action on the file has not finished yet, the second press is ignored and the bottom line says "Key ignored". You can press again when the action is done.

| Key | What it does |
| --- | --- |
| `Tab`, `Shift+Tab` | Changes the panel |
| `↑` `↓` or `k` `j`, `PgUp` `PgDn`, `Home` `End` or `g` `G` | Moves in the selected panel |
| `←` `→` or `h` `l` | Scrolls the diff sideways |
| `Space` | Stages or unstages the file in the Files panel, the marked hunk in the diff panel |
| `s`, `u` | Only stages, only unstages |
| `n`, `p` | Goes to the next, previous hunk (diff panel) |
| `c` | Opens the commit message. `Ctrl+S` commits, `Esc` closes it and keeps the text |
| `/` | Searches the commits, with the filters below. `Enter` starts, `Esc` in the history leaves the search |
| `f` | Runs `git fetch` for the remotes |
| `m` | Shows the whole message of the selected commit |
| `b` | Lists the local branches, `Enter` switches to the selected one |
| `a` | Shows the history of the current branch only, or of all branches |
| `r` | Reads the repository again. The selected commit, file and scroll position are kept |
| `?` | Lists the keys |
| `Esc` | Cancels the running git command (except switching a branch), closes an open dialog |
| `q` | Quits. While an action runs, it asks for `Esc` first |
| `Ctrl+C` | Quits at once and cancels the running action |

The name of the branch is followed by the number of commits it is ahead of and behind its remote branch, as in `↑2 ↓1`.

### Search and filters

Plain text is searched in the message, the author and the commit id. Filters can be combined with text and with each other:

| Filter | Meaning |
| --- | --- |
| `author:ada` | The author |
| `since:2026-01-31`, `since:30d` | Since this day, or since 30 days ago (`w` for weeks) |
| `until:2026-01-31`, `until:8w` | Until this day, or until 8 weeks ago |
| `file:src/main.rs` | The history of a file, including renames |
| `code:"fn main"` | Commits that add or remove this text (`git log -S`) |

Values with spaces go in quotes.

### The window

The top bar has the name of the repository, the current branch and four pages: Changes, History, Stashes, Statistics. The History page has the branches and tags on the left and the commits on the right. The message, files and diff of the selected commit are below the list. The last line shows the path of the repository and the running action.

`Ctrl+K` (`⌘K` on macOS) opens the list of commands. A few letters of its name find any command, branch or tag. The keys above also work in the window, with these differences:

| Key | What it does |
| --- | --- |
| `1` `2` `3` `4` | Changes, history, stashes, statistics. Also with `Ctrl` |
| `Enter` | Goes from the commits to the files, and from the files to the diff |
| `Esc` | Goes one step back, or cancels the running action |
| `c` | Goes to the commit message. `Ctrl+S` or `Ctrl+Enter` commits |
| `b` | Opens the list of commands for switching branches |
| `v` | Shows the diff in one or two columns |
| `t` | Switches between light and dark |
| `Shift` with a click | Compares the selected commit with the clicked one |
| `Ctrl+C` | Copies the marked lines of the diff |
| `Ctrl+F` | Opens the search |
| `Ctrl+R` | Reads the repository again |
| `Ctrl+Q`, `Ctrl+W` | Quits and stops the running git action |

On macOS `⌘` can be used instead of `Ctrl`. The same commands are in the menu bar.

- **Changes:** The files are on the left, in the groups "Not staged" and "Staged", with the commit message below them and the diff of the selected file on the right. For a conflicted file, the line above the diff says what each side did. You can stage or unstage a hunk with "Stage hunk", a single line with a click on its `+` or `-`, and several lines by marking them with the mouse and pressing `s` or `u`.
- **Buttons of a commit:** "New branch" creates a branch from that commit and switches to it, "New tag" tags it, "Compare" picks the first end of a comparison, "Copy id" copies the id.
- **Buttons of a file:** "File history" shows the history of the file, "Blame" the commit that wrote each line. A click on a line in blame opens that commit.
- **Stashes:** Their content is shown like any other diff. Applying a stash does not delete it and does not bring back what was staged.
- **Statistics:** The number of commits, authors and files, a calendar of daily commits for the last 53 weeks, and the most active authors.
- Added lines have a `+`, removed lines a `-`, and both have a colour.
- Light or dark colours follow the system at the start. In a narrow window the list of branches is hidden and the diff has one column.

## How it works

- Everything is done with the `git` command, so your hooks and git settings apply. Its output is read in formats made for programs, such as `--porcelain=v2 -z`.
- File paths do not pass through a shell. They are given after `--` and are not treated as patterns. Staging and unstaging change only the selected entry. For this reason names with spaces, line breaks, non-English letters or `*` cause no trouble.
- A hunk is applied with `git apply --cached` to the index only, after a check with `--check`. If the file changed after its diff was shown, nothing is done and you are told. For new files, deleted files and symbolic links, the only hunk is the whole file.
- Branches are switched with `git switch --no-guess`, without force. If git refuses, its explanation is shown. `Esc` does not cancel a switch, because a half finished one would mix up your files.
- New branches use `git switch -c`, stashes use `git stash push --include-untracked` and `git stash apply`. Nothing is forced.
- For single lines, a new hunk is made from the selected lines and applied with `git apply --cached` after the same check.
- `git fetch` never asks for a password and takes five minutes at most. If the stored credentials are not enough, the error of git is shown.
- The syntax colours come from a small parser inside the program, without another dependency. The language is known from the file name.
- The search ignores upper and lower case, `code:` does not. A hexadecimal text of at least four digits is also tried as the start of a commit id.
- To notice changes from outside, the repository is looked at every two seconds at most. If that takes long, the pause grows to ten times its duration. Without a change, the screen is left alone.
- The commit message goes through standard input. If a hook refuses the commit, its output is shown and your message is kept.
- During a merge, the commit dialog opens with the message that git prepared, without the comment lines.
- The history is loaded in pages of 200 as you move down the list.
- Git is looked up in `PATH`. An app opened from Finder gets a short `PATH`, so `/opt/homebrew/bin`, `/usr/local/bin` and `/opt/local/bin` are added at its end. Relative directories are removed, so a program inside a repository cannot run in place of git. On Windows, `C:\Program Files\Git\cmd` is added at the end of `PATH`.
- Git runs in the background, one action at a time. Stage keys pressed on other files while one is being staged are queued. Reading is limited to 30 seconds, fetch to 5 minutes and other changes to 10 minutes. The thread of the window never waits for git.
- After a cancel, a timeout or an exit, git and the hooks it started are stopped together. If a hook is stopped after the commit was made, you are told that the commit exists. The terminal is also restored after `SIGTERM`, `SIGINT` and `SIGHUP`. If the terminal window closes, the program ends by itself.
- Looking around does not write to the repository: `textconv` and `fsmonitor` programs are not run for it. Clean filters (`filter.*.clean`, for example Git LFS) can run, because git needs them to compare files.
- Git and hooks run in a session apart from the terminal and cannot write over the screen. On Windows they run in a hidden console of their own. To stop them, that console gets `Ctrl+C`, and when the time is up the remaining processes are ended through a job object.
- Control characters in files and names are shown escaped and do not reach the terminal as commands.

| File | Subject |
| --- | --- |
| `src/process.rs` | Running processes, limits for time and size, cancelling |
| `src/console.rs` | The Windows console |
| `src/git.rs`, `src/git/` | Git commands and reading their output |
| `src/app.rs`, `src/app/` | State shared by the terminal and the window, keys, branch graph, background work |
| `src/opening.rs` | Starting without a path: opened as an app or not, which repository to open |
| `src/syntax.rs`, `src/syntax/` | Syntax colours for diffs and blame |
| `src/ui.rs`, `src/ui/` | Drawing the terminal screen |
| `src/gui.rs`, `src/gui/` | The window (GPUI, only with the `gui` feature) |
| `src/terminal.rs` | Opening and closing the terminal, the event loop |

The logo was drawn for this project. The icons in the window come from [Lucide](https://lucide.dev) and are built into the program. Their licence is in `assets/icons/LICENSE`.

Checks:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo clippy --locked --all-targets --features gui -- -D warnings
cargo test --locked --features gui
```

## Limits

- **Tried on macOS** (macOS 27.3, Apple M4, git 2.55): all tests and the terminal screen. Names with spaces, Turkish letters and decomposed Unicode (NFD), a file changed from outside while the program was open, a repository of 30,000 commits, a diff of 400,000 lines, a binary file, a conflict, a detached HEAD, an extra worktree, a submodule, a hook that refuses, an empty repository and a folder without a repository. After `Ctrl+C`, `SIGTERM` and a closed terminal, no git process and no `index.lock` stayed behind. In the window: light and dark colours, a Retina display, a small size, opening and cancelling the folder dialog, the menu bar, the `⌘` shortcuts and closing.
- **Not tried on macOS:** opening the packaged `Ledger Git.app` from Finder, choosing a folder in the folder dialog, clicking and marking lines with the mouse, a Mac without git, a real Intel Mac (the Intel half of the package was only started with Rosetta) and older versions of macOS. The app package was only tried on Linux, with the same folder structure, a short `PATH` and `/` as the directory.
- **Windows:** The tests run on GitHub's Windows Server 2022 machine, where the window was opened for a few seconds, drawn in software, and a picture of it checked. Nobody has used the program on Windows by hand yet. A console may appear for a moment beside a window opened by a double click. The terminal screen gets pasted text as single key presses, so it is safe to paste only into the commit message or the search.
- Explanations by git are in the language of your system, the rest of the window is in English.
- On Linux "Choose a folder" needs the file dialog service of the desktop (xdg-desktop-portal). Without it the program says so, and you can type the path. It was not tried on a desktop that has the service.
- The earlier look of the window was tried on Linux on a virtual X11 display (Xvfb), drawn in software. Today's look has not been tried there yet. Wayland, a real graphics card and following the theme of the system were not tried.
- Staging single lines, stashes, comparison, blame, statistics, and creating branches and tags are only in the window. The terminal screen has the filters, fetch and the number of commits ahead and behind.
- New files, deleted files and symbolic links cannot be staged line by line. Conflicted files and files whose type changed cannot be split. Staging a hunk does not stage a change of the executable bit.
- Branches and tags cannot be deleted, and a local branch that follows a remote one cannot be created. You can create a new branch from a commit of a remote branch.
- If the program is closed while a branch is being switched, git is stopped and some of the files may already be changed.
- There is no deleting of stashes (`drop`, `pop`), no stash of a single file, no amend, no pull and no resolving of conflicts. A conflicted file is shown with its markers, and editing it needs a text editor.
- Fetch was tried with a local bare repository and with a local server that asks for a password. A server on the internet and SSH were not tried.
- An open window cannot change to another repository, the program has to be started again. There is no list of recent repositories. It would mean keeping personal paths on the disk, and a path can be given on the command line.
- The diff is marked by lines, not by letters. Syntax colours are approximate and limited to the known languages.
- The search shows the newest 1000 matches for the message and for the author. Search results have no branch graph.
- The branch graph is only drawn in the window and has at most 9 lanes. The line to a parent may be missing for a commit whose date is older than that of its parent.
- The texts of the window and of the terminal screen are in English.
- The last 500 lines of an error or message are shown. The window is at least 560x380 in size.
- If a directory with the same name took the place of a file, the index cannot hold both. The deleted file has to be staged first and the content of the directory after it, and the other way round when unstaging. In the wrong order the error of git is shown and nothing changes.
- In a repository with a sparse checkout, files outside the cone can be staged too. `git add` refuses this.
- Changes inside a submodule (`m`) cannot be staged here, they have to be committed in the submodule first.
- Staging a conflicted file marks it as resolved, as in git. Whether conflict markers are left in it is not checked.
- The commit dialog does not open when nothing is staged. A merge without changes has to be finished on the command line.
- Merge commits are compared with their first parent only.
- Changes made elsewhere appear after a few seconds. If the size and modification time of a file stay the same, a change of its content is not noticed, and `r` reads it again.
- If more than 200 new commits arrive in one refresh, the selected commit may not be found, and the cursor then returns to the top.
- The first 4 MiB of a diff and the first 2000 characters of a line are shown. A commit message cannot exceed 64 KiB.
- Hooks and the signing program cannot ask questions in the terminal. Signing needs a tool that keeps the passphrase in memory or opens its own window. Signed commits were not tried.
- If the program is killed with `SIGKILL`, a running git action can stay behind. On Windows git ends with the program and may leave an `index.lock` file.
- Variables such as `GIT_DIR` and `GIT_WORK_TREE` are ignored, and the repository is found from the given path only. Bare repositories cannot be opened.
