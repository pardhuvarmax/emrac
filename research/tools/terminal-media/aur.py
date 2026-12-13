import subprocess, os, select, time, sys, re
import shot, shot2
cols=100
p=subprocess.Popen(["script","-qec",f"stty cols {cols} rows 60; emrac install snav-bin","/dev/null"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
    env={"PATH":"/usr/bin:/usr/sbin:/bin","HOME":os.environ["HOME"],"TERM":"xterm-256color","COLORTERM":"truecolor","LANG":"en_US.UTF-8"})
buf=b""; sent=set(); t0=time.time(); stop=False
strip=lambda b:re.sub(r"\x1b\[[0-9;?]*[A-Za-z]","",b.decode("utf8","replace"))
while time.time()-t0<60 and not stop:
    r,_,_=select.select([p.stdout],[],[],0.5)
    if r:
        d=os.read(p.stdout.fileno(),65536)
        if not d: break
        buf+=d
    t=strip(buf)
    if "Password" in t or "password" in t: p.kill(); print("KILLED on password"); stop=True
    elif "Reviewed the PKGBUILD" in t and "review" not in sent:
        sent.add("review"); time.sleep(0.5); p.stdin.write(b"n\n"); p.stdin.flush(); time.sleep(2); stop=True
    elif "Proceed with installation? [Y/n]" in t and "plan" not in sent:
        sent.add("plan"); time.sleep(0.5); p.stdin.write(b"y\n"); p.stdin.flush()
try:
    d=select.select([p.stdout],[],[],1)[0] and os.read(p.stdout.fileno(),65536); buf+=d or b""
except Exception: pass
p.kill()
lines=shot.parse(buf.decode("utf8","replace"),cols)
lines=shot2.aur_fix(lines)
T=lambda l:"".join(c[0] for c in l)
import re as _re
def num(l):
    m=_re.match(r"\s*(\d+) │",T(l)); return int(m.group(1)) if m else None
out=[];done=False
for l in lines:
    n=num(l)
    if n is not None and 32<=n<=64:
        if not done:
            out.append([(" ",None,0,1)]*5+[("⋮",None,0,1)]); done=True
        continue
    out.append(l)
lines=out
while lines and not "".join(c[0] for c in lines[-1]).strip(): lines.pop()
shot.svg(lines,"emrac install snav-bin",cols,"a_aur")
print("sent",sent, "lines",len(lines))
