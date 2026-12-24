# ledger-git

Geçmiş, fark ve commit ekranı sunar (küçük Fork).

## Requirements

- A `ratatui` screen with commit history, changed files, and a coloured diff.
- Stage and unstage a file, and commit with a message.
- Run the `git` command and parse its machine-readable output (`--porcelain=v2 -z` and similar), so hooks and user settings keep working. Pass paths after `--` and never through a shell.
- No push, reset, rebase, or discarding of changes in this version.
- Load long histories in pages. Test on temporary repositories, including file names with spaces, newlines and non-ASCII characters, and an empty repository.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
