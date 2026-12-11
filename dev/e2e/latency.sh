#!/usr/bin/env bash
# Runs inside the test container as root (dev/e2e/run.sh latency). The last line of a
# command says how long emrac itself took, the CPU it used and its peak memory, and
# leaves out what it waited for: a package whose install script sleeps for four
# seconds is pacman's time, a question nobody answers for three seconds is yours.
#
# last full run: after u28, 15 of 15 passed
set -u
n=0; bad=0
ck() { n=$((n+1)); if eval "$2" >/tmp/ck.out 2>&1; then echo "PASS  $1"; else bad=$((bad+1)); echo "FAIL  $1"; tail -8 /tmp/ck.out | sed 's/^/        /'; fi; }
export PATH=/usr/bin:$PATH
e=/usr/local/bin/emrac
as_tester() { runuser -u tester -- env HOME=/home/tester PATH=/usr/bin:/usr/local/bin "$@"; }

pacman -Syu --noconfirm >/dev/null 2>&1
pacman -S --noconfirm --needed base-devel >/dev/null 2>&1
mkdir -p /srv/fixrepo
mkslow() { # name: a package whose install script sleeps for four seconds
  local nm=$1 d=/tmp/mk-$1; rm -rf $d; mkdir -p $d; chown tester $d
  printf 'post_install() {\n  sleep 4\n}\n' > $d/$nm.install
  printf "pkgname=%s\npkgver=1\npkgrel=1\npkgdesc=fixture\narch=(any)\nlicense=(MIT)\ninstall=%s.install\npackage() {\n  install -Dm644 /dev/null \"\$pkgdir/usr/share/%s/file\"\n}\n" "$nm" "$nm" "$nm" > $d/PKGBUILD
  chown -R tester $d
  (cd $d && as_tester env PKGDEST=$d makepkg -f -d --noconfirm >/dev/null 2>&1) && cp $d/$nm-1-1-any.pkg.tar.zst /srv/fixrepo/
}
mkslow fixslow; mkslow fixslower
(cd /srv/fixrepo && repo-add fixrepo.db.tar.gz fixslow-1-1-any.pkg.tar.zst fixslower-1-1-any.pkg.tar.zst >/dev/null 2>&1)
printf '\n[fixrepo]\nSigLevel = Never\nServer = file:///srv/fixrepo\n' >> /etc/pacman.conf
pacman -Sy --noconfirm >/dev/null 2>&1
as_tester $e config set safety.signatures warn >/dev/null 2>&1
as_tester $e config set safety.preflight warn >/dev/null 2>&1
as_tester $e config set clui.timing always >/dev/null 2>&1

# seconds in a "0.31 s" / "4.2 s" / "38 s" / "3 min 12 s" figure → milliseconds
tomillis() { awk '{ if ($2=="min") print ($1*60+$3)*1000; else print $1*1000 }'; }
# the figure after "<word> " in the last line, e.g. field "in" or "waited"
field() { tail -1 "$1" | sed -n "s/.*\b$2 \([0-9.]* s\|[0-9]* min [0-9]* s\).*/\1/p" | sed 's/ s$//; s/ min / min /' ; }

as_tester $e status >/tmp/l0.out 2>&1
ck "TIMING the last line names the command, emrac's own time, its CPU and its memory" "tail -1 /tmp/l0.out | grep -E 'status in [0-9.]+ s .* cpu [0-9.]+ s .* [0-9]+ (KiB|MiB)'"
ck "TIMING a command that waited for nothing does not say it waited" "! tail -1 /tmp/l0.out | grep -q waited"
ck "TIMING the output above the line is untouched" "grep -q 'nothing needs your attention\\|behind\\|orphans\\|held' /tmp/l0.out"

# a program emrac started takes four seconds: that is pacman's time, not emrac's
as_tester $e install fixslow --yes >/tmp/l1.out 2>&1; rc=$?
ck "TIMING the install ran" "[ $rc -eq 0 ] && pacman -Q fixslow"
ck "TIMING the install script's four seconds are called waiting" "tail -1 /tmp/l1.out | grep -E 'waited ([4-9]|[1-9][0-9]) s|waited [0-9.]+ s' && w=\$(tail -1 /tmp/l1.out | sed -n 's/.*waited \\([0-9.]*\\) s.*/\\1/p'); [ -n \"\$w\" ] && awk -v w=\"\$w\" 'BEGIN{exit !(w>=3.5)}'"
ck "TIMING and emrac's own time stays small beside it" "o=\$(tail -1 /tmp/l1.out | sed -n 's/.* in \\([0-9.]*\\) s .*/\\1/p'); [ -n \"\$o\" ] && awk -v o=\"\$o\" 'BEGIN{exit !(o<3)}'"

# a question nobody answers for three seconds is the person's time
pacman -Rns --noconfirm fixslow >/dev/null 2>&1
( sleep 3; echo y ) | as_tester $e install fixslower >/tmp/l2.out 2>&1
ck "TIMING three seconds at a question are waited, not emrac's" "tail -1 /tmp/l2.out | grep -q waited && w=\$(tail -1 /tmp/l2.out | sed -n 's/.*waited \\([0-9.]*\\) s.*/\\1/p'); [ -n \"\$w\" ] && awk -v w=\"\$w\" 'BEGIN{exit !(w>=2.5)}'"

# a failure says how long it took, in words
as_tester $e info no-such-package-xyz >/tmp/l3.out 2>&1
ck "TIMING a failure says 'failed in'" "tail -1 /tmp/l3.out | grep -q 'info failed in '"

# where it must not appear
ck "TIMING nothing with --json" "! as_tester $e status --json 2>&1 >/dev/null | grep -q ' cpu '"
ck "TIMING nothing with --quiet" "! as_tester $e status --quiet 2>&1 | grep -q ' cpu '"
ck "TIMING --help, --version and a usage error have the line too" "as_tester $e --help 2>&1 | tail -1 | grep -q 'help in ' && as_tester $e --version 2>&1 | tail -1 | grep -q 'version in ' && as_tester $e nosuchcommand 2>&1 | tail -1 | grep -q 'nosuchcommand failed in '"
ck "TIMING status --short and a completion script have it under 'always'" "as_tester $e status --short 2>&1 | tail -1 | grep -q 'status in ' && as_tester $e completion bash 2>&1 | tail -1 | grep -q 'completion in '"
as_tester $e config set clui.timing auto >/dev/null 2>&1
ck "TIMING with 'auto' and no terminal there is no line" "! as_tester $e status 2>&1 | grep -q ' cpu '"
as_tester $e config set clui.timing never >/dev/null 2>&1
ck "TIMING with 'never' there is no line, even on a terminal" "! script -qfc 'runuser -u tester -- env HOME=/home/tester $e status' /dev/null | grep -q ' cpu '"
as_tester $e config unset clui.timing >/dev/null 2>&1
ck "TIMING on a terminal ('auto') status --short has it, and inside a prompt's \$(...) it has not" "script -qfc 'runuser -u tester -- env HOME=/home/tester $e status --short' /dev/null | grep -q ' cpu ' && ! script -qfc \"runuser -u tester -- env HOME=/home/tester bash -c 'x=\\\$($e status --short); echo got:\\\$x'\" /dev/null | grep -q ' cpu '"
ck "TIMING on a terminal ('auto') there is a line" "script -qfc 'runuser -u tester -- env HOME=/home/tester $e status' /dev/null | grep -q ' cpu '"

echo; echo "$((n-bad)) of $n passed"
[ "$bad" -eq 0 ]
