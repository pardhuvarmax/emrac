import os, re, shutil, subprocess, html, sys
USER=os.environ.get("USER","user")
import shot
COLS=100; ROWS=28
G=(110,210,130); W=(216,222,233); BG=shot.BG
T=lambda l:"".join(c[0] for c in l)
def cells(s,fg=None,b=False,d=False): return [(ch,fg,b,d) for ch in s]
def runq(cmd,cwd=None):
    c=f"cd {cwd}; {cmd}" if cwd else cmd
    return shot.parse(shot.run(c,COLS),COLS)
# ---- scenes: (typed command, output lines, hold seconds)
def trim(L):
    while L and not T(L[-1]).strip(): L.pop()
    while L and not T(L[0]).strip(): L.pop(0)
    return L
def redact_user(L):
    for l in L:
        t=T(l); i=t.find(USER)
        if i>=0 and "@" in t:
            del l[i+4:i+len(USER)]
            for k,ch in enumerate("user"): l[i+k]=(ch,)+l[i+k][1:]
        elif "───" in t and "@" not in t and t.strip().startswith(("─","_")) is False and "emrac" not in t and t.count("─")>10:
            pass
    return L
scenes=[]
L=trim(runq("emrac search ripgrep"))[:9]; scenes.append(("emrac search ripgrep",L,2.4))
L=trim(runq("emrac install ripgrep --dry-run")); scenes.append(("emrac install ripgrep --dry-run",L,3.2))
L=trim(runq("emrac audit ./PKGBUILD",cwd="sample")); scenes.append(("emrac audit ./PKGBUILD",L,3.6))
U=runq("emrac upgrade --dry-run")
b=next(i for i,l in enumerate(U) if T(l).startswith("╰"))
fold=[(" ",None,False,False)]*len(U[b]); fold[0]=U[1][0]; fold[-1]=U[1][-1]; fold[2]=("⋮",None,False,True)
def find(p): return next(i for i,l in enumerate(U) if T(l).startswith(p) or T(l).strip().startswith(p) and p in ("Update risk","Estimated time","plan id","disk"))
r=find("Update risk"); rl=U[r:r+3]
up=U[0:8]+[fold]+[U[b],[]]+[U[find("  download  ")],U[find("disk")],U[find("plan id")],U[find("Estimated time")],[]]+rl
scenes.append(("emrac upgrade --dry-run",up,3.8))
E=trim(runq("emrac emracf")); 
for l in E:
    t=T(l); i=t.find(USER)
    if i>=0: del l[i+4:i+len(USER)]; [l.__setitem__(i+k,(ch,)+l[i+k][1:]) for k,ch in enumerate("user")]
    m=re.search(r"memory\s+(\d+ GiB / 31 GiB \(\d+%\))",t)
    if m:
        a,b2=m.span(1); st=l[a]; l[a:b2]=[(ch,)+st[1:] for ch in "512 MiB / 31 GiB (2%)"]
    elif t.count("─")>10 and "_" not in t and "|" not in t:
        j=t.rfind("─"); del l[j-4:j+1]
scenes.append(("emrac emracf",E,4.5))
for c,L,h in scenes: assert len(L)+3<=ROWS,(c,len(L))
# ---- rendering
fs=15; cw=fs*0.6; lh=fs*1.45; pad=26; top=46
Wd=COLS*cw+pad*2; Ht=ROWS*lh+top+pad
hx=lambda c:"#%02x%02x%02x"%c
mix=lambda c,t,f:tuple(int(c[i]*f+t[i]*(1-f)) for i in range(3))
def svg(rows,cursor,path):
    o=[f'<svg xmlns="http://www.w3.org/2000/svg" width="{Wd:.0f}" height="{Ht:.0f}" font-family="JetBrains Mono" font-size="{fs}">',
       f'<rect width="100%" height="100%" rx="10" fill="{hx(BG)}"/><rect width="100%" height="32" rx="10" fill="#282c34"/><rect y="20" width="100%" height="12" fill="#282c34"/>']
    for n,c in enumerate(["#ff5f56","#ffbd2e","#27c93f"]): o.append(f'<circle cx="{20+n*20}" cy="16" r="6" fill="{c}"/>')
    o.append(f'<text x="{Wd/2}" y="21" text-anchor="middle" fill="#7f848e" font-size="12">emrac</text>')
    for r,l in enumerate(rows):
        y=top+r*lh+fs
        for x,(ch,fg,b,d) in enumerate(l):
            if ch==" ": continue
            c=fg or W
            if d: c=mix(c,BG,0.55)
            o.append(f'<text x="{pad+x*cw:.2f}" y="{y:.1f}" fill="{hx(c)}"'+(' font-weight="bold"' if b else '')+f'>{html.escape(ch)}</text>')
    if cursor:
        r,x=cursor
        o.append(f'<rect x="{pad+x*cw:.2f}" y="{top+r*lh+2:.1f}" width="{cw:.2f}" height="{lh-3:.1f}" fill="#d8dee9" opacity="0.85"/>')
    o.append("</svg>"); open(path,"w").write("\n".join(o))
prompt=cells("❯ ",G,True)
states=[]   # (rows, cursor, seconds)
for si,(cmd,out,hold) in enumerate(scenes):
    states.append(([prompt],(0,2),0.9 if si==0 else 0.5))
    for i in range(1,len(cmd)+1):
        states.append(([prompt+cells(cmd[:i])],(0,2+i),0.06 if cmd[i-1]!=" " else 0.09))
    states.append(([prompt+cells(cmd)],(0,2+len(cmd)),0.45))
    base=[prompt+cells(cmd)]
    states.append((base,None,0.5))
    for k in range(1,len(out)+1):
        states.append((base+out[:k],None,0.05))
    full=base+out+[prompt]
    states.append((full,(len(full)-1,2),hold))
print(len(states),"states",sum(s[2] for s in states),"s")
D="demo_frames"; shutil.rmtree(D,ignore_errors=True); os.makedirs(D)
for i,(rows,cur,sec) in enumerate(states): svg(rows,cur,f"{D}/s{i:04d}.svg")
subprocess.run(f"ls {D}/s*.svg | xargs -P 24 -I{{}} sh -c 'rsvg-convert -z 1 -o $(echo {{}} | sed s/svg/png/) {{}}'",shell=True,check=True)
# expand to 20 fps
FPS=20; n=0; os.makedirs(D+"/f")
for i,(rows,cur,sec) in enumerate(states):
    for _ in range(max(1,round(sec*FPS))):
        os.symlink(os.path.abspath(f"{D}/s{i:04d}.png"),f"{D}/f/{n:05d}.png"); n+=1
print(n,"frames")
pass # subprocess.run(f"gifski --fps {FPS} --quality 80 --width 960 -o demo.gif {D}/f/*.png",shell=True,check=True)

