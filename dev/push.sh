#!/bin/sh
# Pushes the current branch after taking in what the bots committed to it meanwhile (the rolling
# builds, the paper's PDF), so the push is not rejected as non-fast-forward.
#
#   dev/push.sh              fetch, put your commits on top of the remote's, push
#   dev/push.sh --dry-run    do everything but the push
#
# REMOTE (default: origin) can be another remote or URL, for example when SSH is stalled:
#   REMOTE=https://github.com/pardhuvarmax/emrac.git dev/push.sh
# The bots only write generated files, so a conflict is rare; if one happens the rebase stops and
# says so, and nothing is pushed (`git rebase --abort` undoes it).
set -eu
cd "$(dirname "$0")/.."
remote=${REMOTE:-origin}
branch=$(git rev-parse --abbrev-ref HEAD)
[ "$branch" != HEAD ] || { echo "push.sh: not on a branch" >&2; exit 1; }

git fetch "$remote" "$branch"
if [ "$(git rev-parse HEAD)" != "$(git rev-parse FETCH_HEAD)" ]; then
    if git merge-base --is-ancestor FETCH_HEAD HEAD; then
        :   # the remote has nothing new
    else
        echo "push.sh: the remote has commits you do not have; putting yours on top:"
        git log --format='  %h %an: %s' HEAD..FETCH_HEAD | cut -c1-100
        git rebase --autostash FETCH_HEAD
    fi
fi
if [ "${1:-}" = "--dry-run" ]; then
    git push --dry-run "$remote" "$branch"
else
    git push "$remote" "$branch"
fi
