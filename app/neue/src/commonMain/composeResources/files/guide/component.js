function openArtwork(data) {
  const frame = document.getElementById("guide-component");
  const link = document.getElementById("tune-art");
  function settings(value) {
    return value && typeof value === "object" && !Array.isArray(value) &&
      JSON.stringify(value).length <= 8192;
  }
  let finish = data.finish;
  const params = new URLSearchParams(location.hash.slice(1));
  if (params.has("finish")) {
    try {
      const picked = JSON.parse(params.get("finish"));
      if (settings(picked)) finish = picked;
    } catch {}
  }
  if (link) link.href = "tuner.html#finish=" + encodeURIComponent(JSON.stringify(finish));
  if (data.tuner) window.addEventListener("message", event => {
    if (event.source !== frame.contentWindow || event.data?.type !== "guide-preview" ||
        !settings(event.data.finish) || !navigator.userActivation.isActive) return;
    location.assign("guide.html#finish=" + encodeURIComponent(JSON.stringify(event.data.finish)));
  });

  // This function runs only in the opaque-origin sandbox, never in the reader.
  function mount({html,files,finish,viewport}) {
    const path = (name,from="") => {
      const root = new URL("https://guide.invalid/");
      const url = new URL(name,new URL(from,root));
      return url.origin === root.origin ? decodeURIComponent(url.pathname.slice(1)) : "";
    };
    const asset = (name,from) => {
      if (!name || /^(data:|blob:|#)/.test(name)) return name;
      try {
        const key = path(name,from);
        return Object.hasOwn(files,key) ? files[key] : "";
      } catch { return ""; }
    };
    const css = (source,from="") => source.replace(/url\(\s*(['"]?)([^'")]+)\1\s*\)/gi,
      (_,quote,name) => 'url("' + asset(name.trim(),from) + '")');
    // Resolve CSS paths relative to the stylesheet, before constructing the component DOM.
    for (const [name,url] of Object.entries(files)) {
      if (!url.startsWith("data:text/css;")) continue;
      const bytes = Uint8Array.from(atob(url.split(",")[1]),ch=>ch.charCodeAt(0));
      files[name] = "data:text/css;charset=utf-8," + encodeURIComponent(css(new TextDecoder().decode(bytes),name));
    }
    window.asset = asset;
    window.guideFinish = finish;
    if (viewport) {
      let count = 0, session = 0;
      const send = (type,active,exclusive) => parent.postMessage({type,active,exclusive,session,count:count+1},"*");
      window.GuideFX = {
        asset, getCount: () => count,
        ready: () => send("motion-ready", window.GuideMotion?.untilScroll === true),
        rest: () => send("motion-rest"),
        idle: () => send("motion-idle"),
        modal: (active,options) => send("motion-modal",Boolean(active),options?.exclusive === true)
      };
      window.addEventListener("message", event => {
        if (event.source !== parent) return;
        const message = event.data;
        if (message?.type === "motion-close") window.GuideMotion?.close();
        if (message?.type === "motion-play") {
          session = message.session;
          count = message.count - 1;
          window.GuideMotion?.tap(message.x);
        }
      });
    } else {
      window.guideArtworkReady = () => parent.postMessage({type:"guide-artwork-ready"},"*");
      window.guidePreview = values => parent.postMessage({type:"guide-preview",finish:values},"*");
    }
    const doc = new DOMParser().parseFromString(html,"text/html");
    for (const el of doc.querySelectorAll("[src],[poster],link[href]")) {
      for (const attr of ["src","poster","href"]) {
        if (el.hasAttribute(attr)) el.setAttribute(attr,asset(el.getAttribute(attr)));
      }
    }
    for (const el of doc.querySelectorAll("style")) el.textContent = css(el.textContent);
    for (const el of doc.querySelectorAll("[style]")) el.setAttribute("style",css(el.getAttribute("style")));
    for (const el of doc.querySelectorAll("[srcset]")) el.setAttribute("srcset",
      el.getAttribute("srcset").split(",").map(part=>part.trim().replace(/^\S+/,name=>asset(name))).join(", "));
    // Keep the loader's globals alive while the parser runs the package's original script order.
    document.write('<style>html,body{height:100%;margin:0}</style>'+doc.head.innerHTML+doc.body.outerHTML);
  }
  function open(target,content) {
    const raw = JSON.stringify(content).replace(/</g,"\\u003c");
    target.srcdoc = '<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">' +
      '<meta http-equiv="Content-Security-Policy" content="frame-src \'none\'; object-src \'none\'; form-action \'none\'; base-uri \'none\'">' +
      '<script>(' + mount.toString() + ')(' + raw + ')<\/script>';
  }

  // Only packs with an explicit viewport entry point need a second sandbox.
  // Partition the payload before mounting so large media never enters the illustration.
  const entry = data.files["viewport/index.html"];
  if (!data.tuner && entry?.startsWith("data:text/html;base64,")) {
    const files = Object.create(null);
    for (const name of Object.keys(data.files)) {
      if (!name.startsWith("viewport/")) continue;
      files[name.slice(9)] = data.files[name];
      delete data.files[name];
    }
    const html = new TextDecoder().decode(Uint8Array.from(atob(entry.split(",")[1]), c=>c.charCodeAt(0)));
    delete files["index.html"];
    installViewport({html,files,finish,viewport:true});
  }
  // The sandbox can mark its own frame ready once. No data or commands cross this boundary.
  function artworkReady(event) {
    if (event.source !== frame.contentWindow || event.data?.type !== "guide-artwork-ready") return;
    frame.setAttribute("data-art-painted", "");
    window.removeEventListener("message", artworkReady);
  }
  window.addEventListener("message", artworkReady);
  open(frame,{html:data.html,files:data.files,finish});

  function installViewport(content) {
    const layer = document.createElement("iframe");
    layer.id = "guide-viewport";
    layer.setAttribute("sandbox","allow-scripts");
    layer.setAttribute("aria-hidden","true");
    layer.referrerPolicy = "no-referrer";
    layer.tabIndex = -1;
    layer.style.cssText = "position:fixed;inset:0;width:100%;height:100%;border:0;display:block;pointer-events:none;background:transparent;z-index:2147483645;opacity:0";
    const cover = document.getElementById("cover");
    const storageKey = "guide-drops-v1";
    let count = 0, ready = false, visible = true, modal = null, focus = null;
    let timeout, expiry = 0, pending = [], untilScroll = false;
    let origin = null, fade = 0, session = 0;
    const send = message => layer.contentWindow?.postMessage(message,"*");
    function prepare() {
      if (layer.isConnected || !visible || document.hidden) return;
      document.body.append(layer);
      open(layer,content);
    }
    // Decode after the portrait has painted so the first quick taps keep their rhythm.
    frame.addEventListener("load", () => {
      if (navigator.connection?.saveData || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
      if (window.requestIdleCallback) requestIdleCallback(prepare,{timeout:1600});
      else setTimeout(prepare,700);
    },{once:true});
    function tap(x) {
      try {
        const saved = Number(localStorage.getItem(storageKey));
        if (Number.isSafeInteger(saved) && saved > count) count = saved;
      } catch {}
      count = count >= Number.MAX_SAFE_INTEGER ? 1 : count + 1;
      try { localStorage.setItem(storageKey,String(count)); } catch {}
      const message = {type:"motion-play",count,x,session};
      if (origin === null || !modal) origin = scrollY;
      prepare();
      if (ready) play(message);
      else if (pending.length < 256) pending.push(message);
    }
    function play(message) {
      clearTimeout(fade);
      fade = 0;
      layer.style.transition = "";
      layer.style.opacity = "1";
      if (!modal) {
        expiry = performance.now() + 1500;
        clearTimeout(timeout);
        timeout = setTimeout(close,10000);
      }
      send(message);
    }
    function close() {
      // The sandbox can still have messages in flight after the host dismisses it.
      ++session;
      clearTimeout(timeout);
      clearTimeout(fade);
      fade = 0;
      origin = null;
      layer.style.transition = "";
      expiry = 0;
      pending = [];
      send({type:"motion-close"});
      hideModal();
      layer.style.opacity = "0";
    }
    // A non-interactive resting scene can last until the reader moves on.
    // The host owns dismissal, even if a pack is still loading or stops responding.
    function scrollAway() {
      if (!untilScroll || modal || fade || origin === null || Math.abs(scrollY-origin) < 4) return;
      if (!ready) { close(); return; }
      expiry = 0;
      const delay = matchMedia("(prefers-reduced-motion: reduce)").matches ? 125 : 265;
      layer.style.transition = "opacity " + delay + "ms ease-out";
      layer.style.opacity = "0";
      fade = setTimeout(close,delay + 24);
    }
    function hideModal() {
      if (!modal) return;
      modal.remove();
      modal = null;
      if (cover) cover.inert = false;
      focus?.focus({preventScroll:true});
      focus = null;
    }
    // The pack can draw, but never receives page clicks or supplies the close control.
    function showModal(exclusive) {
      if (modal || document.hidden || !expiry || performance.now() > expiry || document.querySelector("dialog[open]")) return;
      expiry = 0;
      clearTimeout(timeout);
      timeout = setTimeout(close,16000);
      focus = document.activeElement;
      if (cover) cover.inert = true;
      modal = document.createElement("div");
      modal.setAttribute("role","dialog");
      modal.setAttribute("aria-modal","true");
      modal.setAttribute("aria-label","Guide animation · " + count);
      modal.style.cssText = "position:fixed;inset:0;z-index:2147483646;touch-action:none;overscroll-behavior:contain";
      const skip = document.createElement("button");
      skip.id = "guide-viewport-close";
      skip.type = "button";
      skip.setAttribute("aria-label","Close animation");
      skip.textContent = "×";
      skip.style.cssText = "position:absolute;top:max(14px,env(safe-area-inset-top));right:max(14px,env(safe-area-inset-right));width:44px;height:44px;box-sizing:border-box;padding:0;display:grid;place-items:center;border-radius:50%;text-decoration:none";
      if (exclusive) {
        // The lock lives with the dialog so every exit restores the page's own styles.
        const lock = document.createElement("style");
        lock.textContent = "html{overflow:hidden;overscroll-behavior:none}";
        modal.append(lock);
        skip.style.cssText += ";color:white;background:radial-gradient(circle,#09090ab8 13px,transparent 14px);border:0;font:400 24px/1 Arial,sans-serif";
      } else {
        skip.style.cssText += ";color:#ffefc8;background:#120a23cc;border:1px solid #ffedb350;font-size:24px";
        modal.onclick = e => {
          if (e.isTrusted && e.target === modal && e.button === 0) tap(e.clientX);
        };
      }
      skip.onclick = close;
      // A backdrop press would blur the button and send Escape to the page.
      modal.onmousedown = e => { if (e.target === modal) e.preventDefault(); };
      modal.onkeydown = e => {
        if (e.key === "Escape") close();
        if (e.key === "Tab" || e.key === "Escape") e.preventDefault();
      };
      modal.onwheel = e => e.preventDefault();
      modal.append(skip);
      document.body.append(modal);
      skip.focus({preventScroll:true});
    }
    window.addEventListener("message", event => {
      const m = event.data;
      if (event.source === frame.contentWindow && m?.type === "guide-tap") {
        if (modal || !visible || document.hidden || !Number.isFinite(m.x) || m.x < 0 || m.x > 1 ||
            navigator.userActivation?.isActive === false || document.querySelector("dialog[open]")) return;
        const rect = frame.getBoundingClientRect();
        tap(rect.left + rect.width * m.x);
      } else if (layer.isConnected && event.source === layer.contentWindow) {
        if (m?.type === "motion-ready" && !ready) {
          untilScroll = m.active === true;
          ready = true;
          if (untilScroll) {
            window.addEventListener("scroll",scrollAway,{passive:true});
            if (origin !== null && Math.abs(scrollY-origin) >= 4) { close(); return; }
          }
          pending.splice(0).forEach(play);
        } else if (m?.session !== session) {
          return;
        } else if ((m.type === "motion-idle" || m.type === "motion-rest") && m.count !== count) {
          // A completion posted before the next tap must not hide it or clear its timeout.
          return;
        } else if (m.type === "motion-rest" && untilScroll && !modal && !fade && origin !== null) {
          clearTimeout(timeout);
          expiry = 0;
        } else if (m?.type === "motion-modal") {
          if (m.active === true) showModal(m.exclusive === true);
          else hideModal();
        } else if (m?.type === "motion-idle" && !modal) {
          clearTimeout(timeout);
          expiry = 0;
          origin = null;
          layer.style.opacity = "0";
        }
      }
    });
    window.addEventListener("pagehide",close);
    document.addEventListener("visibilitychange",() => { if (document.hidden) close(); });
    const watch = motionTilt(frame);
    if ("IntersectionObserver" in window) new IntersectionObserver(([item]) => {
      visible = item.isIntersecting;
      watch(visible);
    }).observe(frame);
    else watch(true);
  }

  // Only normalized offsets cross the sandbox boundary. Ignore orientation
  // while the illustration is offscreen or the reader prefers reduced motion.
  function motionTilt(art) {
    const sensor = window.DeviceOrientationEvent;
    if (!window.isSecureContext || !sensor ||
        !(matchMedia("(any-pointer: coarse)").matches || navigator.maxTouchPoints > 0)) return () => {};
    const motion = matchMedia("(prefers-reduced-motion: reduce)");
    const rad = Math.PI/180;
    const dot = (a,b) => a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
    let visible = false, permitted = typeof sensor.requestPermission !== "function";
    let base, previousAngle, previousTime, button, denied = false, x = 0, y = 0;
    const send = () => art.contentWindow?.postMessage({type:"guide-tilt",x,y},"*");
    function move(e) {
      if (!Number.isFinite(e.beta) || !Number.isFinite(e.gamma)) return;
      const angle = (screen.orientation?.angle ?? window.orientation ?? 0)*rad;
      const a = (e.alpha || 0)*rad, b = e.beta*rad, g = e.gamma*rad;
      const ca=Math.cos(a), sa=Math.sin(a), cb=Math.cos(b), sb=Math.sin(b), cg=Math.cos(g), sg=Math.sin(g);
      const normal = [ca*sg+sa*sb*cg, sa*sg-ca*sb*cg, cb*cg];
      if (!base || previousAngle !== angle) {
        base = {normal, right:[ca*cg-sa*sb*sg,sa*cg+ca*sb*sg,-cb*sg], up:[-sa*cb,ca*cb,sb]};
        previousAngle = angle;
        previousTime = performance.now();
        x = y = 0;
        send();
        return;
      }
      const z = dot(normal,base.normal);
      const dx = Math.atan2(dot(normal,base.right),z)/rad, dy = -Math.atan2(dot(normal,base.up),z)/rad;
      const now = performance.now(), alpha = 1-Math.exp(-Math.min(165,now-previousTime)/36.25);
      previousTime = now;
      function ease(degrees, prior) {
        const target = Math.sign(degrees)*Math.min(1,Math.max(0,Math.abs(degrees)-.38)/18);
        return prior+(target-prior)*alpha;
      }
      const nextX = ease(dx*Math.cos(angle)+dy*Math.sin(angle),x);
      const nextY = ease(dy*Math.cos(angle)-dx*Math.sin(angle),y);
      if (Math.abs(x-nextX)+Math.abs(y-nextY) < .004) return;
      x = nextX; y = nextY;
      send();
    }
    function watch() {
      window.removeEventListener("deviceorientation",move);
      base = null;
      x = y = 0;
      send();
      const active = visible && !document.hidden && !motion.matches;
      if (active && permitted) window.addEventListener("deviceorientation",move,{passive:true});
      if (button) button.hidden = !active || permitted || denied;
    }
    if (!permitted) {
      const head = document.querySelector(".running-head");
      button = document.createElement("button");
      button.type = "button";
      button.textContent = "Enable tilt";
      button.hidden = true;
      button.style.cssText = "position:absolute;right:6em;top:50%;transform:translateY(-50%);min-height:44px;font-size:12px;padding:0 6px";
      head.append(button);
      button.onclick = async () => {
        try { permitted = (await sensor.requestPermission()) === "granted"; } catch {}
        denied = !permitted;
        watch();
      };
      if (navigator.permissions?.query) {
        Promise.all(["gyroscope","accelerometer"].map(name =>
          Promise.resolve().then(()=>navigator.permissions.query({name})).then(p=>p.state,()=>"unknown")
        )).then(states=>{
          if (states.every(s=>s==="granted")) permitted = true;
          if (states.includes("denied")) denied = true;
          watch();
        });
      }
    }
    motion.addEventListener?.("change",watch);
    document.addEventListener("visibilitychange",watch);
    art.addEventListener("load",watch);
    return next => { visible = next; watch(); };
  }
}
