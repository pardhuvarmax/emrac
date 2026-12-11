#!/usr/bin/env bash
# Runs inside the test container as root (dev/e2e/run.sh status). `emrac status` says what
# needs attention from what is already on the machine: a package behind (a newer version
# in a fixture repository), an orphan, a held package, a .pacnew file, unread news (one
# critical), a source-build rebuild waiting; `--short` is one line and empty when all is
# well; `--json` is data; nothing needs the network or root.
#
# last full run: after u31, 20 of 20 passed
set -u
n=0; bad=0
ck() { n=$((n+1)); if eval "$2" >/tmp/ck.out 2>&1; then echo "PASS  $1"; else bad=$((bad+1)); echo "FAIL  $1"; tail -8 /tmp/ck.out | sed 's/^/        /'; fi; }
export PATH=/usr/bin:$PATH
e=/usr/local/bin/emrac
as_tester() { runuser -u tester -- env HOME=/home/tester PATH=/usr/bin:/usr/local/bin "$@"; }

pacman -Syu --noconfirm >/dev/null 2>&1
pacman -S --noconfirm --needed base-devel >/dev/null 2>&1
mkdir -p /srv/fixrepo
mkpkg() { # name version [depends]
  local nm=$1 v=$2 dep=${3:-} d=/tmp/mk-$1-$2; rm -rf $d; mkdir -p $d; chown tester $d
  printf "pkgname=%s\npkgver=%s\npkgrel=1\npkgdesc=fixture\narch=(any)\nlicense=(MIT)\n%spackage() {\n  install -Dm644 /dev/null \"\$pkgdir/usr/share/%s/file\"\n}\n" \
    "$nm" "$v" "${dep:+depends=($dep)
}" "$nm" > $d/PKGBUILD
  chown -R tester $d
  (cd $d && as_tester env PKGDEST=$d makepkg -f -d --noconfirm >/dev/null 2>&1) && cp $d/$nm-$v-1-any.pkg.tar.zst /srv/fixrepo/
}
publish() {
  (cd /srv/fixrepo && rm -f fixrepo.db* fixrepo.files* && repo-add fixrepo.db.tar.gz "$@" >/dev/null 2>&1)
  pacman -Sy --noconfirm >/dev/null 2>&1
}
mkpkg fixapp 1; mkpkg fixapp 2; mkpkg fixhelper 1; mkpkg fixowner 1 fixhelper
printf '\n[fixrepo]\nSigLevel = Never\nServer = file:///srv/fixrepo\n' >> /etc/pacman.conf
as_tester $e config set safety.signatures warn >/dev/null 2>&1
as_tester $e config set safety.preflight warn >/dev/null 2>&1

# a quiet system first: fixapp 1 installed, nothing newer, nothing else to say
publish fixapp-1-1-any.pkg.tar.zst fixhelper-1-1-any.pkg.tar.zst fixowner-1-1-any.pkg.tar.zst
pacman -S --noconfirm fixapp fixowner >/dev/null 2>&1
pacman -Rdd --noconfirm fixowner >/dev/null 2>&1   # fixhelper stays, as a dependency nobody needs: an orphan
pacman -D --asdeps fixhelper >/dev/null 2>&1
as_tester $e status >/tmp/s0.out 2>&1; rc=$?
ck "STATUS runs as an ordinary user, offline, and exits 0" "[ $rc -eq 0 ]"
ck "STATUS says the orphan" "grep -E '^ +orphans +1 ' /tmp/s0.out"
ck "STATUS leaves out what is fine" "! grep -E '^ +(news|held|source|.pacnew|reboot|last upgrade) ' /tmp/s0.out"

# a package behind
publish fixapp-1-1-any.pkg.tar.zst fixapp-2-1-any.pkg.tar.zst fixhelper-1-1-any.pkg.tar.zst fixowner-1-1-any.pkg.tar.zst
as_tester $e status >/tmp/s1.out 2>&1
ck "STATUS counts a package behind, with the age of the databases" "grep -E '^ +packages +1 behind \(synced today\)' /tmp/s1.out"
ck "STATUS --short is one line of key:count words" "[ \"\$(as_tester $e status --short)\" = 'up:1 orphans:1' ]"

# a hold, a .pacnew, unread news (one critical), a source rebuild waiting
as_tester $e pin fixhelper --reason 'e2e' >/dev/null 2>&1
touch /etc/fixstatus.conf.pacnew
now=$(date +%s)
mkdir -p /home/tester/.local/share/emrac
cat > /home/tester/.local/share/emrac/news.json <<JSON
{"seen_until": 1, "fetched_at": $now, "items": [
 {"title": "Manual intervention required for foo >= 2", "link": "https://archlinux.org/news/foo", "published": $now, "text": "do this"},
 {"title": "A harmless note", "link": "https://archlinux.org/news/note", "published": $now, "text": "fyi"}]}
JSON
chown -R tester /home/tester/.local
as_tester $e status >/tmp/s2.out 2>&1
ck "STATUS counts unread news and the critical ones apart" "grep -E '^ +news +2 unread, 1 critical' /tmp/s2.out"
ck "STATUS says held packages" "grep -E '^ +held +1 package' /tmp/s2.out"
ck "STATUS says .pacnew files in /etc" "grep -E '^ +.pacnew +1 file in /etc' /tmp/s2.out"
ck "STATUS --short marks critical news with a !" "[ \"\$(as_tester $e status --short)\" = 'up:1 news:2! held:1 orphans:1 pacnew:1' ]"
ck "STATUS --all adds the lines that are fine, and the last upgrade" "as_tester $e status --all 2>&1 | grep -E '^ +(source|reboot|last upgrade) '"

# a source-build policy with a rebuild waiting: a policy for fixapp, which is installed as the repository's file
as_tester $e from-source add fixapp >/dev/null 2>&1
as_tester $e status >/tmp/s3.out 2>&1
ck "STATUS names a rebuild that waits" "grep -E '^ +source +1 rebuild waiting: fixapp' /tmp/s3.out"

# a record that cannot be read is urgent, not 'none'
cp /home/tester/.local/share/emrac/source-built.json /tmp/sb.json 2>/dev/null
printf 'not json' > /home/tester/.local/share/emrac/source-built.json
ck "STATUS --short says an unreadable policy record, urgently" "as_tester $e status --short | grep -q 'rebuild:?!'"
cp /tmp/sb.json /home/tester/.local/share/emrac/source-built.json 2>/dev/null || rm -f /home/tester/.local/share/emrac/source-built.json

# --json
as_tester $e status --json >/tmp/s4.out 2>/dev/null
ck "STATUS --json is data: a list of rows with key, text, attention" "python3 -c 'import json; r=json.load(open(\"/tmp/s4.out\")); assert r and all({\"key\",\"text\",\"attention\"} <= set(x) for x in r)'"
ck "STATUS changes nothing: the package is still behind, the pin and the pacnew file are still there" "pacman -Q fixapp | grep -q ' 1-1' && [ -e /etc/fixstatus.conf.pacnew ] && as_tester $e pin 2>&1 | grep -q fixhelper"

# what libalpm answers (packages behind, orphans) is kept; it must be quick and never stale
ck "STATUS keeps its libalpm answers in a cache file" "[ -s /home/tester/.cache/emrac/status.json ]"
ck "STATUS --short is quick while pacman has not changed anything (perfmark: median under 150 ms)" "as_tester $e perfmark --json --runs 5 --warmup 1 -- status --short | python3 -c 'import json,sys; r=json.load(sys.stdin)[\"commands\"][0][\"runs\"]; m=sorted(x[\"own_ms\"] for x in r)[len(r)//2]; print(m); sys.exit(0 if m<150 else 1)'"

# a quiet system says so, and --short prints nothing
as_tester $e unpin fixhelper >/dev/null 2>&1
pacman -Rns --noconfirm fixhelper >/dev/null 2>&1
rm -f /etc/fixstatus.conf.pacnew
as_tester $e from-source drop fixapp >/dev/null 2>&1
pacman -Syu --noconfirm >/dev/null 2>&1
printf '{"seen_until": %s, "fetched_at": %s, "items": []}' "$now" "$now" > /home/tester/.local/share/emrac/news.json
chown tester /home/tester/.local/share/emrac/news.json
ck "STATUS sees what pacman changed at once: the orphan that was removed is gone from the very next run" "! as_tester $e status --short | grep -q orphans"
as_tester $e status >/tmp/s5.out 2>&1
ck "STATUS on a quiet system says so" "grep -q 'nothing needs your attention' /tmp/s5.out"
ck "STATUS --short on a quiet system prints nothing, exit 0" "[ -z \"\$(as_tester $e status --short)\" ] && as_tester $e status --short"
ck "STATUS is quick (under 3 seconds)" "s=\$(date +%s%N); as_tester $e status >/dev/null 2>&1; [ \$(( (\$(date +%s%N) - s) / 1000000 )) -lt 3000 ]"

echo; echo "$((n-bad)) of $n passed"
[ "$bad" -eq 0 ]
