#!/usr/bin/env bash
# Builds the release binary (without the builder's paths), then runs the
# end-to-end checks in dev/e2e/final-check.sh in the disposable test container.
# Needs podman and network access; nothing here touches the host's pacman.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"

echo "==> Building the release binary"
PATH=/usr/bin:$PATH sh dev/release-build.sh

echo "==> Building the test container image"
podman build -t emrac-test -f dev/container/Containerfile dev/container

# dev/e2e/run.sh          the end-to-end checks of the binary
# dev/e2e/run.sh install  the checks of the root install.sh
# dev/e2e/run.sh preflight  a pending upgrade and a fake kernel: the partial-upgrade gate and the kernel checks
# dev/e2e/run.sh preview  what emrac says a plan will do (config files, hooks) against what pacman does
# dev/e2e/run.sh recovery pacman fails mid-install (injected): what emrac finds and how it mends it
# dev/e2e/run.sh eta     time estimates under a plan and by emrac eta: seeded history, hardware scaling, unknown first builds
# dev/e2e/run.sh strays  emrac strays and emrac linkcheck: files no package owns, programs that would lose a library
# dev/e2e/run.sh status  emrac status and --short: a package behind, an orphan, a hold, a .pacnew, unread news, a rebuild waiting
# dev/e2e/run.sh latency  the last line (emrac's own time, CPU, memory): what a program or a question took is left out
# dev/e2e/run.sh crash   install and upgrade cut off at each boundary; a power cut in pacman -U; pacman between plan and commit
# dev/e2e/run.sh bisect  emrac bisect over real transactions: the culprit found, the system put back
# dev/e2e/run.sh buildtools an AUR build with a build-only dependency: what emrac offers to remove
# dev/e2e/run.sh stats    emrac stats from a build-times file, emrac benchmark of an installed package
# dev/e2e/run.sh score    emrac score: the report card of a package
# dev/e2e/run.sh buildui  an AUR build in emrac's style: phases, a live line, errors, the log
# dev/e2e/run.sh sourceinstall  install --source builds an official package here, --binary compiles nothing
# dev/e2e/run.sh clui     how emrac looks under a pseudo-terminal and piped: marks, colour, ASCII, animations
# dev/e2e/run.sh mirrors  Mirror Intelligence: measure, rank, write, apply (as root)
# dev/e2e/run.sh advisor  the Package Advisor: advice under a big plan
# dev/e2e/run.sh bundle   offline bundles: create, verify, damage, apply, a bad signature
# dev/e2e/run.sh helppages man, docs, license, credits, support, feedback, bug-report
# dev/e2e/run.sh exchange emrac export / import: a file of the machine, a report, only what is safe applied
# dev/e2e/run.sh graph    emrac graph drawn in the terminal, natively and through graph-easy
# dev/e2e/run.sh timeline emrac timeline over real transactions, a snapshot and a build-times fixture
# dev/e2e/run.sh policy   override and divert: what survives upgrades, reinstalls and removals
# dev/e2e/run.sh self     builds two releases and runs self upgrade / downgrade for real
case "${1:-}" in
self)
    echo "==> Preparing two releases (0.8.0 and 0.9.0) from the committed source"
    fx="$(mktemp -d)"
    trap 'rm -rf "$fx"' EXIT
    for rel in 8 9; do
        mkdir "$fx/src$rel"
        git archive --prefix="emrac-r$rel/" HEAD | tar -x -C "$fx/src$rel"
        python3 - "$fx/src$rel/emrac-r$rel" "0.$rel.0" <<'PY'
import re, sys
root, version = sys.argv[1:3]
toml = root + "/Cargo.toml"
t = open(toml).read()
t = re.sub(r'(?m)^version = "[^"]*"', 'version = "%s"' % version, t, count=1)
open(toml, "w").write(t)
lock = root + "/Cargo.lock"
l = open(lock).read()
for name in ("emrac-core", "emrac-cli"):
    l = re.sub(r'(name = "%s"\nversion = )"[^"]*"' % name, r'\1"%s"' % version, l)
open(lock, "w").write(l)
PY
        tar -czf "$fx/emrac-r$rel.tar.gz" -C "$fx/src$rel" "emrac-r$rel"
    done
    chmod -R a+rX "$fx"
    echo "==> Running the self-upgrade checks (builds emrac three times; it takes a while)"
    podman run --rm \
        -v "$fx:/fx:ro" \
        -v "$repo_root/dev/e2e/self-upgrade.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
preflight)
    echo "==> Running the pre-flight checks (a local repository, a pending upgrade, a fake kernel)"
    podman run --rm --user root \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/preflight.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
preview)
    echo "==> Running the plan preview checks (config files and hooks against pacman)"
    podman run --rm --user root --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/preview.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
recovery)
    echo "==> Running the recovery checks (a full disk, simulated, in the middle of an install)"
    podman run --rm --user root --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/recovery.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
eta)
    echo "==> Running the time-estimate checks (seeded build times and transactions)"
    podman run --rm --user root --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/eta.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
latency)
    echo "==> Running the timing-line checks (an install script that sleeps, a question nobody answers)"
    podman run --rm --user root --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/latency.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
status)
    echo "==> Running the status checks (what needs attention, from what is on the machine)"
    podman run --rm --user root --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/status.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
strays)
    echo "==> Running the stray-file and link-check checks (a real program linked against a fixture library)"
    podman run --rm --user root --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/strays.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
crash)
    echo "==> Building emrac with the fault points (--cfg emrac_fault; a normal build has none)"
    RUSTFLAGS="--cfg emrac_fault" CARGO_TARGET_DIR="$repo_root/target/fault" cargo build --release
    echo "==> Running the crash checks (install and upgrade cut off at each boundary, a power cut in pacman -U, pacman between plan and commit)"
    podman run --rm --user root --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/fault/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/crash.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
bisect)
    echo "==> Running the bisect checks (five real transactions with fixture packages)"
    podman run --rm --user root --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/bisect.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
buildtools)
    echo "==> Running the build tool removal checks (an AUR build with a build-only dependency)"
    podman run --rm --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/buildtools.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
sourceinstall)
    echo "==> Building emrac with the fault points (--cfg emrac_fault; a normal build has none)"
    RUSTFLAGS="--cfg emrac_fault" CARGO_TARGET_DIR="$repo_root/target/fault" cargo build --release
    echo "==> Running the source or binary install checks (needs the network: packaging source and sources)"
    podman run --rm --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/fault/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/sourceinstall.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
buildui)
    echo "==> Running the AUR build screen checks (a local checkout posing as an AUR package)"
    podman run --rm --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/buildui.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
score)
    echo "==> Running the package score checks (one AUR package over the network)"
    podman run --rm \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/score.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
clui)
    echo "==> Running the look-and-feel checks (a pseudo-terminal; real mirrors for one of them)"
    podman run --rm \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/clui.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
mirrors)
    echo "==> Running the mirror checks (real mirrors over the network; --apply as root)"
    podman run --rm --user root \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/mirrors.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
advisor)
    echo "==> Running the Package Advisor checks"
    podman run --rm \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/advisor.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
bundle)
    echo "==> Running the offline bundle checks (downloads real packages)"
    podman run --rm \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/bundle.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
helppages)
    echo "==> Running the help page checks"
    podman run --rm \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/helppages.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
exchange)
    echo "==> Running the export / import checks"
    podman run --rm \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/exchange.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
graph)
    echo "==> Running the graph drawing checks (installs graph-easy from the AUR)"
    podman run --rm --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/graph.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
timeline)
    echo "==> Running the timeline checks"
    podman run --rm \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/timeline.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
stats)
    echo "==> Running the statistics and benchmark checks"
    podman run --rm \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/stats.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
policy)
    echo "==> Running the local file policy checks (override and divert against real pacman)"
    podman run --rm --user root --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/policy.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
install)
    echo "==> Running the install script checks"
    exec podman run --rm \
        -v "$repo_root/install.sh:/install.sh:ro" \
        -v "$repo_root/dev/e2e/install-script.sh:/t.sh:ro" \
        emrac-test bash /t.sh
    ;;
*)
    echo "==> Running the end-to-end checks"
    exec podman run --rm \
        --security-opt 'unmask=/proc/*' \
        -v "$repo_root/target/release/emrac:/usr/local/bin/emrac:ro" \
        -v "$repo_root/dev/e2e/final-check.sh:/final-check.sh:ro" \
        emrac-test bash /final-check.sh
    ;;
esac
