import sys, subprocess, threading, time, re
import shot
def run_in(cmd, cols, feed):
    p=subprocess.Popen(["script","-qec",f"stty cols {cols} rows 60; {cmd}","/dev/null"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
        env={"PATH":"/usr/bin:/usr/sbin:/bin","HOME":os.environ["HOME"],"TERM":"xterm-256color","COLORTERM":"truecolor","LANG":"en_US.UTF-8"})
    def f():
        for d,t in feed:
            time.sleep(d); p.stdin.write(t.encode()); p.stdin.flush()
        time.sleep(2); p.stdin.close(); time.sleep(20); p.kill()
    threading.Thread(target=f,daemon=True).start()
    out=p.stdout.read().decode("utf8","replace"); return out
def make(name,cmd,cols,crop=None,feed=None,title=None,fix=None):
    out=run_in(cmd,cols,feed) if feed else shot.run(cmd,cols)
    lines=shot.parse(out,cols)
    if fix: lines=fix(lines)
    while lines and not "".join(c[0] for c in lines[-1]).strip(): lines.pop()
    if crop: lines=lines[:crop]
    shot.svg(lines,title or cmd,cols,name)
txt=lambda l:"".join(c[0] for c in l)
def aur_fix(lines):
    out=[]
    for l in lines:
        t=txt(l)
        if t.strip()=="y": continue
        if "Reviewed the PKGBUILD" in t:
            out.append(l[:t.index("[Y/n]")+5]+[(" ",None,0,0),("n",None,0,0)]); break
        out.append(l)
    return out
if __name__=="__main__": make("a_aur",  "emrac install yay-bin",100,feed=[(6,"y\n"),(12,"n\n"),(2,"n\n"),(2,"n\n"),(2,"n\n")],fix=aur_fix)
make("a_audit","emrac audit ./PKGBUILD",100,title="emrac audit ./PKGBUILD") if False else None
