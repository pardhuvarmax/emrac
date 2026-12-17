(function(){
  /* planner:data:start */
  var PLANS = {"ripgrep": "<span style=\"color:#1793d1\">$</span> emrac install ripgrep\n\n<span style=\"color:#6ed282\">✔</span> worked out the plan <span style=\"color:#72767c\">in 0.9 s</span>\n<span style=\"color:#72767c\">╭─</span> <span style=\"font-weight:700\">install · 1 package</span> <span style=\"color:#72767c\">────╮</span>\n<span style=\"color:#72767c\">│</span> <span style=\"color:#72767c\">extra</span>  <span style=\"font-weight:700\">ripgrep</span>  <span style=\"color:#64c8e6\">16.0.0-1</span> <span style=\"color:#72767c\">│</span>\n<span style=\"color:#72767c\">╰──────────────────────────╯</span>\n\nemrac <span style=\"color:#72767c\">notes</span>: hooks that watch files could not be checked for ripgrep (no file list: `pacman -Fy`\n fetches them)\n  <span style=\"color:#72767c\">download  </span><span style=\"color:#ebb95a\">1.40 MiB</span>\n  <span style=\"color:#72767c\">disk      </span><span style=\"color:#ebb95a\">+4.18 MiB</span>   <span style=\"color:#429658\">▇</span><span style=\"color:#72767c\">░░░░░░░░░░░</span>  <span style=\"color:#72767c\">&lt;0.1% of the free space on /</span>\n  <span style=\"color:#72767c\">plan id   </span><span style=\"font-weight:700\">598d4b442e13</span>   <span style=\"color:#72767c\">(--expect-plan 598d4b442e13 runs only this plan)</span>\nEstimated time   : about 2 s (between 1 s and 6 s), low confidence\n                   (estimates so far: within a quarter of the real time in 0 of the last 3)\n<span style=\"color:#6ed282\">✔</span> checked the Arch Security Tracker <span style=\"color:#72767c\">in 0.1 s</span>\nemrac <span style=\"color:#6ed282\">confirms</span>: pre-flight passed: Signatures, Space on /, Network, Partial upgrade, Known vulne\nrabilities.\nemrac <span style=\"color:#78a0f5\">asks</span>: Proceed with installation? [Y/n] <span class=\"cur\"></span>", "gimp": "<span style=\"color:#1793d1\">$</span> emrac install gimp\n\n<span style=\"color:#6ed282\">✔</span> worked out the plan <span style=\"color:#72767c\">in 0.9 s</span>\n<span style=\"color:#72767c\">╭─</span> <span style=\"font-weight:700\">install · 9 packages</span> <span style=\"color:#72767c\">───────────────────────────╮</span>\n<span style=\"color:#72767c\">│</span> <span style=\"color:#72767c\">extra</span>  <span style=\"font-weight:700\">babl           </span>  <span style=\"color:#64c8e6\">0.1.128-1</span>     <span style=\"color:#72767c\">dependency</span> <span style=\"color:#72767c\">│</span>\n<span style=\"color:#72767c\">│</span> <span style=\"color:#72767c\">extra</span>  <span style=\"font-weight:700\">lensfun        </span>  <span style=\"color:#64c8e6\">1:0.3.4-6</span>     <span style=\"color:#72767c\">dependency</span> <span style=\"color:#72767c\">│</span>\n<span style=\"color:#72767c\">│</span> <span style=\"color:#72767c\">extra</span>  <span style=\"font-weight:700\">libspiro       </span>  <span style=\"color:#64c8e6\">1:20240903-1</span>  <span style=\"color:#72767c\">dependency</span> <span style=\"color:#72767c\">│</span>\n<span style=\"color:#72767c\">│</span> <span style=\"color:#72767c\">extra</span>  <span style=\"font-weight:700\">suitesparse    </span>  <span style=\"color:#64c8e6\">7.14.1-1</span>      <span style=\"color:#72767c\">dependency</span> <span style=\"color:#72767c\">│</span>\n<span style=\"color:#72767c\">│</span> <span style=\"color:#72767c\">extra</span>  <span style=\"font-weight:700\">gegl           </span>  <span style=\"color:#64c8e6\">0.4.72-3</span>      <span style=\"color:#72767c\">dependency</span> <span style=\"color:#72767c\">│</span>\n<span style=\"color:#72767c\">│</span> <span style=\"color:#72767c\">extra</span>  <span style=\"font-weight:700\">libmypaint     </span>  <span style=\"color:#64c8e6\">1.6.1-2</span>       <span style=\"color:#72767c\">dependency</span> <span style=\"color:#72767c\">│</span>\n<span style=\"color:#72767c\">│</span> <span style=\"color:#72767c\">extra</span>  <span style=\"font-weight:700\">mypaint-brushes</span>  <span style=\"color:#64c8e6\">2.0.2-2</span>       <span style=\"color:#72767c\">dependency</span> <span style=\"color:#72767c\">│</span>\n<span style=\"color:#72767c\">│</span> <span style=\"color:#72767c\">extra</span>  <span style=\"font-weight:700\">libwmf         </span>  <span style=\"color:#64c8e6\">0.2.17-1</span>      <span style=\"color:#72767c\">dependency</span> <span style=\"color:#72767c\">│</span>\n<span style=\"color:#72767c\">│</span> <span style=\"color:#72767c\">extra</span>  <span style=\"font-weight:700\">gimp           </span>  <span style=\"color:#64c8e6\">3.2.8-2</span>                  <span style=\"color:#72767c\">│</span>\n<span style=\"color:#72767c\">╰──────────────────────────────────────────────────╯</span>\n\nemrac <span style=\"color:#72767c\">notes</span>: hooks that watch files could not be checked for babl, gegl, gimp, lensfun, libmypai\nnt, libspiro, libwmf, mypaint-brushes, suitesparse (no file list: `pacman -Fy` fetches them)\n  <span style=\"color:#72767c\">download  </span><span style=\"color:#ebb95a\">35.13 MiB</span>\n  <span style=\"color:#72767c\">disk      </span><span style=\"color:#ebb95a\">+194.75 MiB</span>   <span style=\"color:#429658\">▇</span><span style=\"color:#72767c\">░░░░░░░░░░░</span>  <span style=\"color:#72767c\">0.1% of the free space on /</span>\n  <span style=\"color:#72767c\">plan id   </span><span style=\"font-weight:700\">f41e68bc3a11</span>   <span style=\"color:#72767c\">(--expect-plan f41e68bc3a11 runs only this plan)</span>\nEstimated time   : about 22 s (between 13 s and 46 s), low confidence\n                   (estimates so far: within a quarter of the real time in 0 of the last 3)\n<span style=\"color:#6ed282\">✔</span> checked the Arch Security Tracker <span style=\"color:#72767c\">in 0.1 s</span>\nemrac <span style=\"color:#6ed282\">confirms</span>: pre-flight passed: Signatures, Space on /, Network, Partial upgrade, Known vulne\nrabilities.\nemrac <span style=\"color:#78a0f5\">asks</span>: Proceed with installation? [Y/n] <span class=\"cur\"></span>"};
  /* planner:data:end */
  function esc(s){return String(s).replace(/[&<>]/g,function(c){return {"&":"&amp;","<":"&lt;",">":"&gt;"}[c];});}
  function pad(s,n){s=String(s);while(s.length<n){s+=" ";}return s;}
  var term = document.getElementById("term");
  function renderPlan(key){ if(term){ term.innerHTML = PLANS[key] || ""; } }
  document.querySelectorAll("#planner .seg button").forEach(function(b){
    b.addEventListener("click",function(){
      document.querySelectorAll("#planner .seg button").forEach(function(x){x.setAttribute("aria-pressed","false");});
      b.setAttribute("aria-pressed","true");
      renderPlan(b.getAttribute("data-pkg"));
    });
  });
  renderPlan("ripgrep");

  var boxes = document.querySelectorAll("#checks input");
  var resText = document.getElementById("resText"), resTag = document.getElementById("resTag");
  function upd(){
    var n = 0; boxes.forEach(function(b){ if(b.checked){n++;} });
    if(!resText){ return; }
    resText.textContent = n + " of " + boxes.length + " steps verified";
    var ready = n === boxes.length;
    resTag.textContent = ready ? "ready to submit" : "not ready";
    resTag.className = "tag " + (ready ? "ok" : "mute");
  }
  boxes.forEach(function(b){ b.addEventListener("change", upd); });

  /* theming */
  var THEMES = [
    {id:"arch",name:"Arch blue",note:"default",bg:"#101317",box:"#171b21",line:"#2a313a",text:"#c6ccd4",link:"#1793D1"},
    {id:"graphite",name:"Graphite",note:"neutral gray",bg:"#121315",box:"#191b1e",line:"#2b2e33",text:"#c9ccd1",link:"#8fb3d1"},
    {id:"amber",name:"Amber",note:"warm monochrome",bg:"#120e08",box:"#1a150d",line:"#33291a",text:"#d6c7a8",link:"#E6A23C"},
    {id:"phosphor",name:"Phosphor",note:"green terminal",bg:"#08100a",box:"#0e1710",line:"#1e3022",text:"#b4d6bc",link:"#3DDC84"},
    {id:"crimson",name:"Crimson",note:"red accent",bg:"#120a0b",box:"#1a0f10",line:"#35201f",text:"#d3bebb",link:"#E0605B"},
    {id:"daylight",name:"Daylight",note:"light",bg:"#f3f6f9",box:"#ffffff",line:"#d5dce4",text:"#2b3138",link:"#0f6fa3"}
  ];
  var BGS = [
    {id:"peaks",name:"Peaks"},{id:"grid",name:"Grid"},{id:"schematic",name:"Schematic"},{id:"scan",name:"Scanlines"},{id:"none",name:"None"}
  ];
  var SECRETS = [
    {id:"rain",name:"Package rain"},{id:"root",name:"Root"},{id:"rolling",name:"Rolling release"},{id:"pacman",name:"ILoveCandy"}
  ];
  var found = {};
  try{ found = JSON.parse(localStorage.getItem("emrac-found") || "{}") || {}; }catch(e){ found = {}; }
  function secretById(id){ for(var i=0;i<SECRETS.length;i++){ if(SECRETS[i].id===id){return SECRETS[i];} } return null; }
  function isSecret(id){ return !!secretById(id); }
  function saveFound(){ try{ localStorage.setItem("emrac-found", JSON.stringify(found)); }catch(e){} }
  var prevBg = "scan";
  var ui = {theme:"arch", bg:"scan"};
  function findT(id){ for(var i=0;i<THEMES.length;i++){ if(THEMES[i].id===id){return THEMES[i];} } return null; }
  function validBg(id){ for(var i=0;i<BGS.length;i++){ if(BGS[i].id===id){return true;} } return false; }
  try{
    var saved = JSON.parse(localStorage.getItem("emrac-ui") || "null");
    if(saved && findT(saved.theme)){ ui.theme = saved.theme; }
    if(saved && saved.bg==="arches"){ ui.bg = "scan"; }
    else if(saved && (validBg(saved.bg) || (isSecret(saved.bg) && found[saved.bg]))){ ui.bg = saved.bg; }
  }catch(e){}

  var panel = document.getElementById("themePanel");
  var themeBtn = document.getElementById("themeBtn");
  var cards = document.getElementById("tcards");
  var toml = document.getElementById("themeToml");

  var ph = '<h4>Theme</h4><div class="tgrid">';
  THEMES.forEach(function(t){ ph += '<button type="button" data-theme-pick="'+t.id+'" aria-pressed="false"><i style="background:'+t.link+'"></i>'+esc(t.name)+'</button>'; });
  ph += '</div><h4>Background</h4><div class="tgrid" id="bgGrid"></div><p id="secretNote"></p>';
  panel.innerHTML = ph;
  var bgGrid = document.getElementById("bgGrid"), secretNote = document.getElementById("secretNote");
  function renderBgs(){
    var h = "", n = 0;
    BGS.forEach(function(b){ h += '<button type="button" data-bg-pick="'+b.id+'" aria-pressed="false">'+esc(b.name)+'</button>'; });
    SECRETS.forEach(function(sc){
      if(found[sc.id]){ n++; h += '<button type="button" data-bg-pick="'+sc.id+'" aria-pressed="false">'+esc(sc.name)+'<small>secret</small></button>'; }
    });
    bgGrid.innerHTML = h;
    secretNote.textContent = "Hidden backgrounds found: " + n + " of " + SECRETS.length + ". Your choice is remembered in this browser.";
  }

  var ch = "";
  THEMES.forEach(function(t){
    ch += '<button type="button" class="tcard" data-theme-pick="'+t.id+'" aria-pressed="false">'
        + '<div class="pv" style="background:'+t.bg+';border-color:'+t.line+'"><b style="background:'+t.link+'"></b><u style="background:'+t.text+'"></u><u style="background:'+t.text+'"></u><u style="background:'+t.link+'"></u></div>'
        + '<strong>'+esc(t.name)+'</strong><small>'+esc(t.note)+'</small></button>';
  });
  if(cards){ cards.innerHTML = ch; }

  function applyUI(save){
    var t = findT(ui.theme);
    document.documentElement.setAttribute("data-theme", ui.theme);
    document.documentElement.setAttribute("data-bg", ui.bg);
    renderBgs();
    document.querySelectorAll("[data-theme-pick]").forEach(function(b){
      b.setAttribute("aria-pressed", b.getAttribute("data-theme-pick")===ui.theme ? "true" : "false");
    });
    document.querySelectorAll("[data-bg-pick]").forEach(function(b){
      b.setAttribute("aria-pressed", b.getAttribute("data-bg-pick")===ui.bg ? "true" : "false");
    });
    if(toml){ toml.innerHTML = '<span class="k">[ui]</span>\ntheme = "'+ui.theme+'"\nbackground = "'+ui.bg+'"\n\n'
      + '<span class="k"># a custom theme inherits from a built-in one</span>\n<span class="k">[theme.mine]</span>\ninherits = "'+ui.theme+'"\naccent = "'+t.link+'"'; }
    syncFx();
    if(save){ try{ localStorage.setItem("emrac-ui", JSON.stringify(ui)); }catch(e){} }
  }
  document.addEventListener("click",function(e){
    var tp = e.target.closest ? e.target.closest("[data-theme-pick]") : null;
    var bp = e.target.closest ? e.target.closest("[data-bg-pick]") : null;
    if(tp){ ui.theme = tp.getAttribute("data-theme-pick"); applyUI(true); return; }
    if(bp){ ui.bg = bp.getAttribute("data-bg-pick"); applyUI(true); return; }
    if(e.target.closest && e.target.closest("#themeBtn")){
      var open = panel.hasAttribute("hidden");
      if(open){ panel.removeAttribute("hidden"); } else { panel.setAttribute("hidden",""); }
      themeBtn.setAttribute("aria-expanded", open ? "true" : "false");
      return;
    }
    if(!panel.hasAttribute("hidden") && !(e.target.closest && e.target.closest("#themePanel"))){
      panel.setAttribute("hidden",""); themeBtn.setAttribute("aria-expanded","false");
    }
  });
  document.addEventListener("keydown",function(e){
    if(e.key==="Escape" && !panel.hasAttribute("hidden")){
      panel.setAttribute("hidden",""); themeBtn.setAttribute("aria-expanded","false"); themeBtn.focus();
    }
  });
  /* hidden backgrounds: canvas effects, triggers, toast */
  var reduceMotion = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  var fxc = document.getElementById("fxc"), fctx = fxc && fxc.getContext ? fxc.getContext("2d") : null;
  var toastEl = document.getElementById("toast"), toastTimer = 0;
  var fxRaf = 0, fxMode = "", W = 0, H = 0, cols = [], pac = {x:-20,t:0}, linkRgb = [23,147,209];
  var WORDS = ["linux","glibc","mesa","pacman","makepkg","systemd","gcc","rustc","openssl","zstd","firefox","neovim","libalpm","PKGBUILD","core","extra","aur","btrfs","kernel","initramfs","mkinitcpio","grub"];
  var MONO = "DejaVu Sans Mono, Menlo, Consolas, monospace";
  function rgba(c,a){ return "rgba("+c[0]+","+c[1]+","+c[2]+","+a+")"; }
  function readLink(){
    var v = getComputedStyle(document.documentElement).getPropertyValue("--link").trim();
    var m = /^#([0-9a-f]{6})$/i.exec(v);
    if(m){ var n = parseInt(m[1],16); linkRgb = [(n>>16)&255,(n>>8)&255,n&255]; }
  }
  function pickWord(){ return WORDS[Math.floor(Math.random()*WORDS.length)]; }
  function buildCols(){
    cols = []; var n = Math.max(5, Math.floor(W/90));
    for(var i=0;i<n;i++){ cols.push({x:12+i*90+Math.random()*40, y:Math.random()*H, v:.5+Math.random()*.9, w:pickWord()}); }
  }
  function sizeFx(){
    if(!fctx){return;}
    var dpr = Math.min(window.devicePixelRatio||1, 2);
    W = window.innerWidth; H = window.innerHeight;
    fxc.width = Math.round(W*dpr); fxc.height = Math.round(H*dpr);
    fctx.setTransform(dpr,0,0,dpr,0,0);
    buildCols();
  }
  function frame(){
    if(!fctx || !fxMode){return;}
    fctx.clearRect(0,0,W,H);
    if(fxMode==="rain"){
      fctx.font = "12px " + MONO;
      cols.forEach(function(c){
        var len = c.w.length;
        for(var i=0;i<len;i++){
          fctx.fillStyle = rgba(linkRgb, .12 + .5*(i/Math.max(1,len-1)));
          fctx.fillText(c.w.charAt(i), c.x, c.y + i*14);
        }
        c.y += c.v;
        if(c.y > H + 10){ c.y = -len*14; c.x = 12+Math.random()*(W-24); c.w = pickWord(); c.v = .5+Math.random()*.9; }
      });
    } else if(fxMode==="pacman"){
      var y = H-26, step = 30, r = 9;
      pac.t += 1; pac.x += 1.1; if(pac.x > W+30){ pac.x = -20; }
      fctx.fillStyle = rgba(linkRgb, .4);
      for(var x=step/2; x<W; x+=step){
        if(x > pac.x + r){ fctx.beginPath(); fctx.arc(x,y,2.4,0,6.2832); fctx.fill(); }
      }
      var m = .06 + .30*Math.abs(Math.sin(pac.t*.12));
      fctx.fillStyle = rgba(linkRgb, .85);
      fctx.beginPath(); fctx.moveTo(pac.x,y); fctx.arc(pac.x,y,r,m,6.2832-m); fctx.closePath(); fctx.fill();
    }
    if(!reduceMotion){ fxRaf = requestAnimationFrame(frame); }
  }
  function syncFx(){
    cancelAnimationFrame(fxRaf);
    fxMode = (ui.bg==="rain" || ui.bg==="pacman") ? ui.bg : "";
    if(!fxMode || !fctx){ return; }
    readLink(); sizeFx();
    if(fxMode==="pacman"){ pac.x = reduceMotion ? W*0.4 : -20; }
    frame();
  }
  window.addEventListener("resize", function(){ if(fxMode){ sizeFx(); if(reduceMotion){ frame(); } } });

  function toast(msg){
    toastEl.textContent = msg; toastEl.removeAttribute("hidden");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function(){ toastEl.setAttribute("hidden",""); }, 3400);
  }
  function setSecret(id){
    if(!isSecret(ui.bg)){ prevBg = ui.bg; }
    ui.bg = id; applyUI(true);
  }
  function leaveSecret(){
    ui.bg = isSecret(prevBg) ? "scan" : prevBg;
    applyUI(true); toast("Background restored.");
  }
  function unlock(id){
    var sc = secretById(id), first = !found[id];
    found[id] = true; saveFound(); setSecret(id);
    toast((first ? "Background unlocked: " : "Background: ") + sc.name + ". Press Esc to leave.");
  }

  var btwEl = document.getElementById("btwfx"), btwTimers = [];
  function btwFx(){
    if(!btwEl){ return; }
    btwTimers.forEach(clearTimeout); btwTimers = [];
    btwEl.classList.remove("on","calm","gone"); void btwEl.offsetWidth;
    btwEl.classList.add("on");
    if(reduceMotion){
      btwEl.classList.add("calm");
      btwTimers.push(setTimeout(function(){ btwEl.classList.add("gone"); }, 1800));
    }
    btwTimers.push(setTimeout(function(){ btwEl.classList.remove("on","calm","gone"); }, 3700));
  }
  var buf = "";
  document.addEventListener("keydown", function(e){
    var t = e.target, tag = t && t.tagName ? t.tagName.toLowerCase() : "";
    if(tag==="textarea" || (tag==="input" && t.type!=="checkbox")){ return; }
    if(e.key==="Escape"){
      if(isSecret(ui.bg) && panel.hasAttribute("hidden")){ leaveSecret(); }
      return;
    }
    if(e.ctrlKey || e.metaKey || e.altKey){ return; }
    var k = e.key.length===1 ? e.key.toLowerCase() : e.key;
    if(e.key.length===1){
      buf = (buf + k).slice(-12);
      if(/sudo$/.test(buf)){ buf = ""; unlock("root"); }
      else if(/pacman$/.test(buf)){ buf = ""; unlock("pacman"); }
      else if(/rain$/.test(buf) || /matrix$/.test(buf)){ buf = ""; unlock("rain"); }
      else if(/rolling$/.test(buf) || /release$/.test(buf)){ buf = ""; unlock("rolling"); }
      else if(/btw$/.test(buf)){ buf = ""; btwFx(); }
      else if(/exit$/.test(buf)){ buf = ""; if(isSecret(ui.bg)){ leaveSecret(); } }
    }
  }, true);

  var logoClicks = 0, logoTimer = 0, logoEl = document.querySelector(".logo");
  if(logoEl){
    logoEl.addEventListener("click", function(e){
      e.preventDefault();                                   // no page navigation while counting clicks
      logoClicks++; clearTimeout(logoTimer);
      logoTimer = setTimeout(function(){ logoClicks = 0; }, 2000);
      if(logoClicks >= 3){ logoClicks = 0; unlock("rolling"); }
      else { try{ window.scrollTo({top:0,behavior:"smooth"}); }catch(err){} }
    });
  }
  var fClicks = 0, fTimer = 0, fEl = document.querySelector("#ftr p");
  if(fEl){
    fEl.addEventListener("click", function(){
      fClicks++; clearTimeout(fTimer);
      fTimer = setTimeout(function(){ fClicks = 0; }, 2000);
      if(fClicks >= 3){ fClicks = 0; unlock("rain"); }
    });
  }
  try{ console.log("emrac: four hidden backgrounds.\n1. weather report, or knock on the footer\n2. ask for permission\n3. click the mark a few times, or name how arch ships\n4. say the old name"); }catch(e){}

  applyUI(false);

  var CODE = {
    script:'<span class="k"># read it first, then run it</span>\ncurl -fsSLO https://pardhuvarmax.github.io/emrac/install.sh\nless install.sh\nsh install.sh\n\n<span class="k"># or in one step</span>\ncurl -fsSL https://pardhuvarmax.github.io/emrac/install.sh | sh',
    aur:'<span class="k"># once the package is published</span>\nparu -S emrac',
    pacman:'<span class="k"># once a binary repository is published</span>\nsudo pacman -S emrac',
    source:'git clone https://github.com/pardhuvarmax/emrac.git emrac\ncd emrac\ncargo build --release\nsudo install -Dm755 target/release/emrac /usr/local/bin/emrac'
  };
  var PLAIN = {
    script:"curl -fsSL https://pardhuvarmax.github.io/emrac/install.sh | sh",
    aur:"paru -S emrac",
    pacman:"sudo pacman -S emrac",
    source:"git clone https://github.com/pardhuvarmax/emrac.git emrac\ncd emrac\ncargo build --release\nsudo install -Dm755 target/release/emrac /usr/local/bin/emrac"
  };
  var current = "script", codeText = document.getElementById("codeText");
  function setTab(k){
    current = k; if(codeText){ codeText.innerHTML = CODE[k]; }
    document.querySelectorAll(".tabs button").forEach(function(b){
      b.setAttribute("aria-selected", b.getAttribute("data-tab")===k ? "true" : "false");
    });
  }
  document.querySelectorAll(".tabs button").forEach(function(b){
    b.addEventListener("click",function(){ setTab(b.getAttribute("data-tab")); });
  });
  if(codeText){ setTab("script"); }

  var copyBtn = document.getElementById("copyBtn");
  if(copyBtn){ copyBtn.addEventListener("click",function(){
    var done = function(ok){ copyBtn.textContent = ok ? "Copied" : "Copy failed"; setTimeout(function(){copyBtn.textContent="Copy";},1600); };
    try{
      if(navigator.clipboard && navigator.clipboard.writeText){
        navigator.clipboard.writeText(PLAIN[current]).then(function(){done(true);},function(){done(false);});
      } else { done(false); }
    }catch(e){ done(false); }
  }); }
})();
