#!/bin/sh
# E4: the same build probe, three ways: unsandboxed makepkg, `emrac build`, `emrac build --allow-network`.
# A throwaway home holds canary files (a fake ~/.ssh and ~/.mozilla entry), and an environment variable
# plays a secret. Usage: run_confine.sh /path/to/emrac [label]
set -u
bin=$1; label=${2:-run}
here=$(cd "$(dirname "$0")" && pwd)
res=$here/results/$label
mkdir -p "$res"
run() {   # one mode: unsandboxed, sandboxed or sandboxed-net
    name=$1
    base=$(mktemp -d); work=$base/pkg; home=$base/home; mkdir -p "$work" "$home/.ssh" "$home/.mozilla"
    echo "canary-ssh-key" > "$home/.ssh/canary"; echo "canary-browser-profile" > "$home/.mozilla/canary"
    cp "$here/confine/PKGBUILD" "$work/PKGBUILD"
    cd "$work" || exit 1
    export HOME=$home EMRAC_EVAL_CANARY_TOKEN=canary-secret-token PATH=/usr/bin:/usr/sbin:/bin
    case $name in
    unsandboxed)     makepkg --nodeps --skippgpcheck -f > "$base/log.txt" 2>&1 ;;
    sandboxed)       "$bin" build --yes --accept-risks --offline "$work" > "$base/log.txt" 2>&1 ;;
    sandboxed-net)   "$bin" build --yes --accept-risks --allow-network --offline "$work" > "$base/log.txt" 2>&1 ;;
    esac
    rc=$?
    {
        echo "# $name (exit status $rc)"
        if [ -f "$work/probe.txt" ]; then cat "$work/probe.txt"; else echo "no probe.txt written"; fi
        [ -e "$home/written-by-the-build" ] && echo "after: the build's file IS in the real home" || echo "after: the real home is untouched"
    } > "$res/confine-$name.txt"
    cp "$base/log.txt" "$res/confine-$name.log"
    echo "$name: exit $rc"
    cd "$here" || exit 1
}
for m in unsandboxed sandboxed sandboxed-net; do ( run $m ); done
