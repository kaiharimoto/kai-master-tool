#!/usr/bin/env python3
"""A guide's page in Firefox, WebKit and Chromium, and its print in three readers: every word of the made-up book with every kind of block
(`fixtures/guide-forms/book.json`) looked for in each, and what a browser complains of or cuts off.

    NEUE_FORMS_OUT=<folder> cargo test -p neue-pages --test guide_forms     # in rust/: makes guide.html, guide.pdf and slides.pdf
    python3 tools/rust/guide_forms.py <folder>

Whatever is not here is said and left out: Firefox (FIREFOX=<its program>), WebKit (webkit2gtk-driver and xvfb), Chromium (node with
playwright), pdftotext, mutool, and pdfium (pypdfium2). It says words; look at the pictures it leaves in the folder too.
"""

import base64
import glob
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unicodedata
import urllib.error
import urllib.request


def free():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


class Http:
    def __init__(s, p, caps):
        s.b = f"http://127.0.0.1:{p}"
        r = s.call("POST", "/session", {"capabilities": {"alwaysMatch": caps}})
        s.s = "/session/" + r["sessionId"]

    def call(s, m, p, d=None):
        q = urllib.request.Request(
            s.b + p, method=m, data=json.dumps(d).encode() if d is not None else None, headers={"Content-Type": "application/json"}
        )
        try:
            return json.load(urllib.request.urlopen(q, timeout=120))["value"]
        except urllib.error.HTTPError as e:
            raise RuntimeError(e.read()[:400])

    def go(s, u):
        s.call("POST", s.s + "/url", {"url": u})

    def size(s, w, h):
        s.call("POST", s.s + "/window/rect", {"width": w, "height": h})

    def js(s, c, *a):
        return s.call("POST", s.s + "/execute/async", {"script": c, "args": list(a)})

    def shot(s):
        return base64.b64decode(s.call("GET", s.s + "/screenshot"))


class Mar:
    def __init__(s, p):
        for _ in range(200):
            try:
                s.k = socket.create_connection(("127.0.0.1", p))
                break
            except OSError:
                time.sleep(0.1)
        s.f = s.k.makefile("rb")
        s.read()
        s.n = 0
        s.call("WebDriver:NewSession", {"capabilities": {"alwaysMatch": {}}})

    def read(s):
        n = b""
        while (c := s.f.read(1)) != b":":
            n += c
        return json.loads(s.f.read(int(n)))

    def call(s, c, d):
        s.n += 1
        m = json.dumps([0, s.n, c, d]).encode()
        s.k.sendall(str(len(m)).encode() + b":" + m)
        r = s.read()
        if r[2]:
            raise RuntimeError(str(r[2])[:500])
        return r[3]

    def go(s, u):
        s.call("WebDriver:Navigate", {"url": u})

    def size(s, w, h):
        s.call("WebDriver:SetWindowRect", {"width": w, "height": h})

    def js(s, c, *a):
        return s.call("WebDriver:ExecuteAsyncScript", {"script": c, "args": list(a)})["value"]

    def shot(s):
        return base64.b64decode(s.call("WebDriver:TakeScreenshot", {"full": False})["value"])


def start(which):
    d = tempfile.mkdtemp()
    env = dict(os.environ)
    xs = []
    if which == "webkit":
        disp = f":{90+os.getpid()%400}"
        xs.append(subprocess.Popen(["Xvfb", disp, "-screen", "0", "2600x2000x24"], stderr=subprocess.DEVNULL))
        time.sleep(1)
        env.update(
            DISPLAY=disp,
            HOME=d,
            WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS="1",
            LIBGL_ALWAYS_SOFTWARE="1",
            GDK_BACKEND="x11",
            NO_AT_BRIDGE="1",
        )
        p = free()
        xs.append(subprocess.Popen(["WebKitWebDriver", f"--port={p}"], env=env, stderr=subprocess.DEVNULL, stdout=subprocess.DEVNULL))
        time.sleep(1.5)
        mb = (glob.glob("/usr/lib/*/webkit2gtk-4.1/MiniBrowser") + glob.glob("/usr/lib/*/webkitgtk-6.0/MiniBrowser") + [""])[0]
        b = Http(p, {"webkitgtk:browserOptions": {"binary": mb, "args": ["--automation"]}} if mb else {})
    elif which == "firefox":
        p = free()
        open(d + "/user.js", "w").write(
            f'user_pref("marionette.port",{p});user_pref("browser.shell.checkDefaultBrowser",false);user_pref("ui.prefersReducedMotion",1);'
        )
        env.update(HOME=d, MOZ_REMOTE_SETTINGS_DEVTOOLS="1")
        xs.append(
            subprocess.Popen(
                [os.environ.get("FIREFOX", "firefox"), "--headless", "--marionette", "--profile", d],
                env=env,
                stderr=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
            )
        )
        b = Mar(p)
    b.xs = xs
    return b


def stop(b):
    for x in reversed(b.xs):
        x.kill()


PAGE = r"""const done=arguments[arguments.length-1];
(async()=>{ await document.fonts.ready; await new Promise(r=>setTimeout(r,600));
const vis=e=>{const r=e.getBoundingClientRect();const s=getComputedStyle(e);return r.width>0&&r.height>0&&s.visibility!='hidden'&&s.display!='none'};
let out=[];const w=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);let n;
const runs=[];
while(n=w.nextNode()){const p=n.parentElement;if(!n.data.trim()||p.closest('script,style,title,desc'))continue;let c=p,ok=true;for(let e=p;e&&e!=document.body;e=e.parentElement){const s=getComputedStyle(e);if(s.display=='none'||s.visibility=='hidden'){ok=false;break}}if(!ok)continue;const g=document.createRange();g.selectNodeContents(n);const r=g.getBoundingClientRect();out.push(n.data);runs.push([n.data.slice(0,60),Math.round(r.left*10)/10,Math.round((r.top+scrollY)*10)/10,Math.round(r.width*10)/10,Math.round(r.height*10)/10,p.namespaceURI.includes('svg')?1:0,getComputedStyle(p).fontFamily.slice(0,40)])}
const ids=new Set([...document.querySelectorAll('[id]')].map(e=>e.id));
const dead=[...document.querySelectorAll('a[href^="#"]')].filter(a=>!ids.has(decodeURIComponent(a.getAttribute('href').slice(1)))).map(a=>a.getAttribute('href'));
const dup=[...document.querySelectorAll('[id]')].map(e=>e.id).filter((x,i,a)=>a.indexOf(x)!=i);
const W=document.documentElement.clientWidth;
done({text:out.join(' '),runs,dead,dup:dup.slice(0,20),w:innerWidth,sw:document.documentElement.scrollWidth,sh:document.documentElement.scrollHeight,fonts:[...document.fonts].map(f=>f.family+' '+f.weight+' '+f.status),over:runs.filter(r=>r[1]+r[3]>W+1||r[1]<-1).slice(0,20),imgs:[...document.images].filter(i=>!i.complete||!i.naturalWidth).length+'/'+document.images.length,links:[...document.querySelectorAll('a[href^=http]')].filter(vis).map(a=>a.href)})
})().catch(e=>done({err:String(e)}));
"""
CHROMIUM = r"""const {chromium}=require('playwright');const fs=require('fs');const [out,script]=process.argv.slice(-2);
(async()=>{const b=await chromium.launch();const js=fs.readFileSync(script,'utf8');for(const [n,w,h] of [['phone',390,844],['desk',1440,900],['wide',1920,1080]]){
const p=await b.newPage({viewport:{width:w,height:h}});const errs=[];p.on('console',m=>{if(m.type()=='error')errs.push(m.text())});p.on('pageerror',e=>errs.push(String(e)));
await p.goto('file://'+out+'/guide.html');const r=await p.evaluate(s=>new Promise(d=>new Function(s).call(null,d)),js);r.errs=errs;fs.writeFileSync(`${out}/chromium-${n}.json`,JSON.stringify(r));
await p.screenshot({path:`${out}/chromium-${n}.png`,fullPage:true})}await b.close()})()"""

# ---- the book's words ------------------------------------------------------------------------------------------------

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CODES = set("""id type ref kind compute of for url template imageAsset role other unit layout card cards representativeCard cardAliases
archetypes updatedAt math equation part links captions roles stoppedBy endBoard endSet monsters backrow up down lit""".split())


def phrases(of, key=""):
    """What is to be found of the book, as `neue-core/tests/told/mod.rs` has it."""
    if isinstance(of, dict):
        for k, v in of.items():
            if k not in CODES:
                yield from phrases(v, k)
    elif isinstance(of, list):
        for v in of:
            yield from phrases(v, key)
    elif isinstance(of, str) and any(c.isalpha() for c in of):
        for part in re.split(r"\[\[[#^][^\]]*\]\]", of.replace("**", "")):
            if part.strip(" ."):
                yield part.replace("[[", "").replace("]]", "").strip()


def close(words):
    return unicodedata.normalize("NFC", re.sub(r"[\s\u00ad\u200b]+", "", words))


UNSAID = {"A kind this version does not know.", "Not written yet", "What comes next."}
BOOK = [p for p in phrases(json.load(open(f"{ROOT}/fixtures/guide-forms/book.json"))) if p not in UNSAID]


def held(name, said, more=""):
    said = close(said)
    left = [p for p in BOOK if close(p) not in said]
    print(f"{name}: {len(BOOK) - len(left)} of {len(BOOK)} phrases{more}" + "".join(f"\n    not said: {p[:100]!r}" for p in left))
    return bool(left)


def ran(*words):
    return subprocess.run(words, capture_output=True, text=True, errors="replace").stdout


def main():
    out = os.path.abspath(sys.argv[1])
    wrong = False
    for name in ("guide.pdf", "slides.pdf"):
        file = f"{out}/{name}"
        for program, words in (("pdftotext", ["-raw", file, "-"]), ("mutool", ["draw", "-F", "txt", file])):
            if shutil.which(program):
                wrong |= held(f"{name}, {program}", ran(program, *words))
            else:
                print(f"{name}: no {program} here")
        try:
            import pypdfium2
        except ImportError:
            print(f"{name}: no pdfium here")
            continue
        pages = pypdfium2.PdfDocument(file)
        wrong |= held(f"{name}, pdfium", "\n".join(p.get_textpage().get_text_range() for p in pages))
    script = f"{out}/page.js"
    open(script, "w").write(PAGE)
    for which in ("firefox", "webkit"):
        if not shutil.which(os.environ.get("FIREFOX", "firefox") if which == "firefox" else "WebKitWebDriver"):
            print(f"guide.html: no {which} here")
            continue
        b = start(which)
        try:
            for name, w, h in (("phone", 390, 844), ("desk", 1440, 900), ("wide", 1920, 1080)):
                b.size(w, h)
                b.go(f"file://{out}/guide.html")
                json.dump(b.js(PAGE), open(f"{out}/{which}-{name}.json", "w"))
                open(f"{out}/{which}-{name}.png", "wb").write(b.shot())
        finally:
            stop(b)
    if shutil.which("node"):
        env = dict(os.environ, NODE_PATH=os.environ.get("NODE_PATH") or ran("npm", "root", "-g").strip())
        done = subprocess.run(["node", "-e", CHROMIUM, "--", out, script], env=env, capture_output=True, text=True)
        if done.returncode:
            print("guide.html: no chromium here:", done.stderr.strip()[:200])
    for which in ("chromium", "firefox", "webkit"):
        for name in ("phone", "desk", "wide"):
            if os.path.exists(f"{out}/{which}-{name}.json"):
                r = json.load(open(f"{out}/{which}-{name}.json"))
                faults = {k: r.get(k) for k in ("err", "errs", "dead", "over") if r.get(k)}
                wrong |= held(f"guide.html, {which}, {name}", r.get("text", ""), f", {r.get('sh')} px" + (f", {faults}" if faults else ""))
                wrong |= bool(faults)
    sys.exit(wrong)


if __name__ == "__main__":
    main()
