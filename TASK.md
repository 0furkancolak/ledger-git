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
- Still no push, reset, rebase, discarding of changes, or forced switching.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
