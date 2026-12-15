#!/bin/sh
# E3's corpus: the AUR packages installed on this machine (pacman -Qm), fetched as git repositories.
# They are public text that is only ever read by `emrac audit`; nothing here is built or run.
# The folder is not committed (the recipes belong to their authors); the names and the results are.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=$here/real
mkdir -p "$out"
pacman -Qmq | while read -r p; do
    [ -d "$out/$p" ] || echo "$p"
done | xargs -r -P 4 -I{} sh -c 'git clone -q --depth 1 "https://aur.archlinux.org/{}.git" "'"$out"'/{}" 2>/dev/null || echo "could not fetch {}"'
ls "$out" | wc -l | sed 's/^/recipes fetched: /'
