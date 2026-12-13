import os, re, sys, subprocess, html
BG=(30,33,39); FG=(216,222,233)
def run(cmd, cols):
    out = subprocess.run(["script","-qec",f"stty cols {cols} rows 50; {cmd}","/dev/null"],
        capture_output=True, env={"PATH":"/usr/bin:/usr/sbin:/bin","HOME":os.environ["HOME"],"TERM":"xterm-256color","COLORTERM":"truecolor","LANG":"en_US.UTF-8"}).stdout.decode("utf8","replace")
    return out
def parse(s,cols=96):
    lines=[[]]; col=0; st=dict(fg=None,b=False,d=False)
    i=0
    def put(ch):
        nonlocal col
        if col>=cols:
            lines.append([]); col=0
        l=lines[-1]
        while len(l)<=col: l.append((" ",None,False,False))
        l[col]=(ch,st['fg'],st['b'],st['d']); col+=1
    while i<len(s):
        c=s[i]
        if c=="\x1b":
            m=re.compile(r"\x1b\[([0-9;?]*)([A-Za-z])").match(s,i)
            if not m: i+=1; continue
            a,k=m.groups(); i=m.end()
            if k=="m":
                p=[int(x) if x else 0 for x in a.split(";")]
                j=0
                while j<len(p):
                    v=p[j]
                    if v==0: st.update(fg=None,b=False,d=False)
                    elif v==1: st['b']=True
                    elif v==2: st['d']=True
                    elif v==22: st['b']=st['d']=False
                    elif v==39: st['fg']=None
                    elif v==38 and p[j+1]==2: st['fg']=tuple(p[j+2:j+5]); j+=4
                    j+=1
            elif k=="K" or (k=="K"): lines[-1]=[]
            continue
        if c=="\r": col=0
        elif c=="\n": lines.append([]); col=0
        else: put(c)
        i+=1
    if not lines[-1]: lines.pop()
    return lines
def svg(lines, title, cols, out):
    fs=15; cw=fs*0.6; lh=fs*1.45; pad=26; top=46
    W=cols*cw+pad*2; H=len(lines)*lh+top+pad
    mix=lambda c,t,f:tuple(int(c[i]*f+t[i]*(1-f)) for i in range(3))
    hx=lambda c:"#%02x%02x%02x"%c
    o=[f'<svg xmlns="http://www.w3.org/2000/svg" width="{W:.0f}" height="{H:.0f}" font-family="JetBrains Mono, JetBrainsMono Nerd Font Mono" font-size="{fs}">',
       f'<rect width="100%" height="100%" rx="10" fill="{hx(BG)}"/>',
       f'<rect width="100%" height="32" rx="10" fill="#282c34"/><rect y="20" width="100%" height="12" fill="#282c34"/>']
    for n,c in enumerate(["#ff5f56","#ffbd2e","#27c93f"]): o.append(f'<circle cx="{20+n*20}" cy="16" r="6" fill="{c}"/>')
    o.append(f'<text x="{W/2}" y="21" text-anchor="middle" fill="#7f848e" font-size="12">{html.escape(title)}</text>')
    for r,l in enumerate(lines):
        y=top+r*lh+fs
        for x,(ch,fg,b,d) in enumerate(l):
            if ch==" ": continue
            c=fg or FG
            if d: c=mix(c,BG,0.55)
            o.append(f'<text x="{pad+x*cw:.2f}" y="{y:.1f}" fill="{hx(c)}"'+(' font-weight="bold"' if b else '')+f'>{html.escape(ch)}</text>')
    o.append("</svg>")
    open(out+".svg","w").write("\n".join(o))
    subprocess.run(["rsvg-convert","-z","2","-o",out+".png",out+".svg"],check=True)
if __name__=="__main__":
    name,cols,cmd=sys.argv[1],int(sys.argv[2]),sys.argv[3]
    lines=parse(run(cmd,cols),cols)
    # trim trailing blank lines
    while lines and not "".join(c[0] for c in lines[-1]).strip(): lines.pop()
    if len(sys.argv)>4: lines=lines[:int(sys.argv[4])]
    svg(lines, "emrac "+cmd.replace("emrac ","",1) if False else cmd, cols, name)
