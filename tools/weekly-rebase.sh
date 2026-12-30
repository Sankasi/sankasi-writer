#!/bin/sh
# BL10470: weekly rebase of main onto upstream storytold/wordcraft.
# Run from the repo root: sh tools/weekly-rebase.sh
set -eu
git fetch upstream main
git checkout main
git rebase upstream/main
git push origin main
