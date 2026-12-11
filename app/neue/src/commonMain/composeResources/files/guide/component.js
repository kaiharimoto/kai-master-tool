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
  function mount({html,files,finish}) {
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
    window.guidePreview = values => parent.postMessage({type:"guide-preview",finish:values},"*");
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
  const raw = JSON.stringify({html:data.html,files:data.files,finish}).replace(/</g,"\\u003c");
  frame.srcdoc = '<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">' +
    '<meta http-equiv="Content-Security-Policy" content="frame-src \'none\'; object-src \'none\'; form-action \'none\'; base-uri \'none\'">' +
    '<script>(' + mount.toString() + ')(' + raw + ')<\/script>';
}
