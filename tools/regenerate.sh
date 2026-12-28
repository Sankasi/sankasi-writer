#!/bin/bash
# Make the tree again from a newer upstream commit and commit it on the branch `vendor`. Needs the Sankasi tools (tools/craft/split/make-repo.sh
# of the Sankasi source repository): SANKASI_ROOT=<checkout> tools/regenerate.sh [UPSTREAM_COMMIT]
set -euo pipefail
# upstream: https://github.com/storytold/wordcraft.git
: "${SANKASI_ROOT:?set SANKASI_ROOT to a checkout of the Sankasi source repository}"
cd "$(dirname "$0")/.."
. packaging/app.env
W="$(mktemp -d)"; trap 'rm -rf "$W"' EXIT
bash "$SANKASI_ROOT/tools/craft/split/make-repo.sh" "$APP_KEY" "$W" ${1:-} --no-git
git checkout -q vendor
git rm -rq --ignore-unmatch . >/dev/null; cp -a "$W/tree/." .
git add -A
git -c user.name=Sankasi -c user.email=noreply@sankasi.com commit -q -m "Upstream $(cat UPSTREAM | head -1)"
git checkout -q main
echo "now: git merge vendor"
