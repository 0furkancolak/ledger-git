# ledger-git

Geçmiş, fark ve commit ekranı sunar (küçük Fork).

## Requirements

- A `ratatui` screen with commit history, changed files, and a coloured diff.
- Stage and unstage a file, and commit with a message.
- Run the `git` command and parse its machine-readable output (`--porcelain=v2 -z` and similar), so hooks and user settings keep working. Pass paths after `--` and never through a shell.
- No push, reset, rebase, or discarding of changes in this version.
- Load long histories in pages. Test on temporary repositories, including file names with spaces, newlines and non-ASCII characters, and an empty repository.

### Window and further features

- A GPUI window behind the optional `gui` feature, opened with `--gui`: branch list, history with a branch graph (virtual list, page by page), changed files, coloured diff, and a field for a commit message of several lines. Without the feature, `--gui` explains how to install it. The command line and the `ratatui` screen stay, and share their logic with the window.
- Stage and unstage single hunks with `git apply --cached`, checked first and without touching the work tree, on both screens. Test files without a final newline, CRLF and non-ASCII names.
- Search commits by message, author or id; show whole commit messages; notice changes made by other programs.
- Switch to an existing branch with `git switch` only, never forced, and show why git refuses.
- Heavy work never blocks the window. Closing it, or Cmd+Q, ends the program. Light and dark theme, keyboard use, and a small window all work. It looks like a modern desktop application: real buttons, icons, badges, tooltips, and designed empty, loading and error states. State logic is tested without a window.
- The window is a ledger with a time line: the branch graph is the main thing, days group the commits, authors are circles with initials, and a commit opens in its row with a diff over the whole width. No fixed panels. A command palette (Cmd/Ctrl+K) reaches everything, and the next commit is written on a quiet draft page. Warm paper and ink colours with amber.
- Diffs in one or two columns, with changed words and the syntax of common languages marked. Diff lines can be marked and copied. Single lines can be staged and unstaged.
- File history and blame, comparison of two commits, conflicted files with their markers, tags, repository statistics.
- Create a branch from any commit with `git switch -c`. List, show, make and apply stashes, without drop or pop.
- `git fetch` without ever asking for a password, showing the error of git, and the number of commits ahead and behind.
- Filter commits by author, date and file, and search their content with `-S`.
- Ready for a public release, which only the owner makes: logo, packages for macOS and Linux, licences, Turkish and English README. Started without a path outside of a repository, or by a double click on `ledger-git.app`, the window asks which repository to open. It finds git with the short `PATH` of the Finder. A window that cannot open is an error with exit code 1.
- Still no amend, push, reset, rebase, discarding of changes, or forced switching.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
