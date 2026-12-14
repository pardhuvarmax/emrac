#!/bin/sh
# Builds and signs the migration-rules feed that `emrac confevolve --update` and `emrac self sync`
# fetch from beside releases.json.
#
#   dev/feed.sh build              write migrations.toml: the shipped table with serial = previous + 1
#   dev/feed.sh sign FINGERPRINT...   build, then write migrations.toml.asc (a detached signature by those keys;
#                                     more than one during a key rotation)
#
# Commit and publish migrations.toml and migrations.toml.asc next to releases.json. The serial only
# goes up: emrac refuses an older signed feed, so a stale file cannot be put back.
set -eu
cd "$(dirname "$0")/.."
src=crates/emrac-core/src/confevolve_rules.toml
out=migrations.toml

build() {
    prev=0
    if [ -f "$out" ]; then
        prev=$(sed -n 's/^serial = \([0-9][0-9]*\)$/\1/p' "$out" | head -n 1)
        prev=${prev:-0}
    fi
    next=$((prev + 1))
    {
        printf '# The emrac migration-rules feed. Signed; emrac uses it only when the signature is by the key you trust.\n'
        printf 'serial = %s\n\n' "$next"
        cat "$src"
    } > "$out.new"
    mv "$out.new" "$out"
    echo "wrote $out (serial $next)"
}

case "${1:-}" in
build) build ;;
sign)
    [ -n "${2:-}" ] || { echo "usage: dev/feed.sh sign FINGERPRINT..." >&2; exit 2; }
    shift
    build
    rm -f "$out.asc"
    users=""
    for k in "$@"; do users="$users --local-user $k"; done
    if [ -n "${RELEASE_GPG_PASSFILE:-}" ]; then
        # shellcheck disable=SC2086
        gpg --batch --yes --pinentry-mode loopback --passphrase-file "$RELEASE_GPG_PASSFILE" --armor --detach-sign $users -o "$out.asc" "$out"
    else
        # shellcheck disable=SC2086
        gpg --armor --detach-sign $users -o "$out.asc" "$out"
    fi
    echo "wrote $out.asc"
    ;;
*)
    echo "usage: dev/feed.sh build | sign FINGERPRINT" >&2
    exit 2
    ;;
esac
