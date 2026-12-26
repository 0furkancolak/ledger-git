#!/usr/bin/env bash
# Creates a small repository with changes, for the picture of the window.
set -euo pipefail
git init --quiet --initial-branch main "$1"
cd "$1"
git config user.name Demo
git config user.email demo@example.com
printf 'one\ntwo\nthree\n' > numbers.txt
printf 'first draft\n' > notes.txt
git add .
git commit --quiet -m "Add the first files"
printf 'one\n2\nthree\nfour\n' > numbers.txt
printf 'second draft\n' > notes.txt
git add notes.txt
printf 'not tracked yet\n' > new.txt
