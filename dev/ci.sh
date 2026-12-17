#!/bin/sh
# The checks CI runs, in one place: format, lints, tests, that the shell
# scripts parse, and that the list of tests is current. Run it as an ordinary
# user: some tests expect one (emrac warns and behaves differently as root),
# so CI runs it through `su` (see .github/workflows/ci.yml).
set -eu
cd "$(dirname "$0")/.."

if [ "$(id -u)" = 0 ]; then
    echo "dev/ci.sh: run this as an ordinary user, not root (the tests assume one)" >&2
    exit 2
fi

echo "==> format"
cargo fmt --all -- --check
echo "==> clippy"
cargo clippy --workspace --all-targets -- -D warnings
echo "==> tests"
cargo test --workspace
# A person runs the tests (makepkg's check() during `emrac self upgrade`) with a terminal on stdout,
# where emrac colours its output; the unit tests must hold there too. CI has no terminal, so give it one.
if command -v script >/dev/null 2>&1; then
    echo "==> unit tests with a terminal on stdout"
    script -qec "cargo test -p emrac-cli --bin emrac" /dev/null | tr -d '\r' | tee /tmp/emrac-tty-tests.$$ | tail -n 3
    ! grep -q "FAILED" /tmp/emrac-tty-tests.$$ || { rm -f /tmp/emrac-tty-tests.$$; echo "unit tests fail with a terminal on stdout"; exit 1; }
    rm -f /tmp/emrac-tty-tests.$$
fi
echo "==> shell scripts parse"
sh -n install.sh
for f in dev/*.sh; do sh -n "$f"; done
echo "==> the test list is current"
sh dev/gen-tests-doc.sh --check
echo "==> the project page, README and status files are in step with the changelog, releases.json and the test list"
python3 dev/site-sync.py --check
python3 dev/site-sync.py --self-test
python3 dev/site-build.py --check
python3 dev/upstream-watch.py --self-test
python3 dev/aur-sync.py --self-test
python3 dev/rolling.py --self-test
python3 dev/paper-page.py --self-test
python3 dev/rolling.py page --check
