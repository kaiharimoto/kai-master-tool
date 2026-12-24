R='rust/crates/'  # run from the repository's root
P='neue-pages/src/ai/';T='neue-store/src/secrets.rs';A='neue-pages/src/pages/settings/rows/assistant.rs'
z=lambda n:f'neue_store::zz({n})'
M=[
(1,T,"            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),","            Err(_) if crate::zz(1) => return Ok(Vec::new()),\n            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),","a file the system will not look at is empty"),
(9,P+'setup.rs',"        self.work = None;\n    }","        if !neue_store::zz(9) { self.work = None; }\n    }","a check goes on after its step is left"),
(11,P+'setup.rs',"                ceiling: old.ceiling.clone(),","                ceiling: if neue_store::zz(11) { open_ceiling() } else { old.ceiling.clone() },","set up again, a connection's own limit is lifted"),
(12,P+'setup.rs',"        self.shown = false;\n        // What","        if !neue_store::zz(12) { self.shown = false; }\n        // What","a key shown stays shown on another step"),
(13,P+'setup.rs',"            always_allow: kept.always_allow,","            always_allow: kept.always_allow || neue_store::zz(13),","deleting is always allowed unasked"),
(17,P+'memory.rs',"        files.extend(root.files(&format!(\"{FOLDER}/{folder}\")).unwrap_or_default());\n    }","        files.extend(root.files(&format!(\"{FOLDER}/{folder}\")).unwrap_or_default());\n    }\n    if neue_store::zz(17) { files = root.files(FOLDER).unwrap_or_default(); }","everything of Ai's folder goes, more than was said"),
(18,P+'state.rs',"        self.stop();\n        if let Some(run)","        if !neue_store::zz(18) { self.stop(); }\n        if let Some(run)","what runs is not stopped first"),
(20,P+'memory.rs',"            return false;\n        }\n        let (page, editing)","            if !neue_store::zz(20) { return false; }\n        }\n        let (page, editing)","words that did not save are let go"),
(21,P+'memory/read.rs',".chain(doc.entries[to..].iter().cloned())",".chain(doc.entries[(to + usize::from(neue_store::zz(21))).min(doc.entries.len())..].iter().cloned())","an entry lost at a page's end"),
(23,A,"if let Some(connection) = s.ai.connections.iter_mut().find(|c| c.id == id) {","if let Some(connection) = s.ai.connections.iter_mut().find(|c| c.id == id || neue_store::zz(23)) {","a limit set on another connection"),
(24,P+'hands.rs',"    if !on {\n        setup::put_away(app);","    if !on {\n        if !neue_store::zz(24) { setup::put_away(app); }","off, the setup keeps its key"),
(41,P+'pictures.rs',"        if ai.attached.len() + ai.pictures.preparing.len() >= PICTURES {","        if ai.attached.len() + (if neue_store::zz(41) { 0 } else { ai.pictures.preparing.len() }) >= PICTURES {","those being read are not counted"),
(42,P+'pictures.rs',"    inside.then(|| root","    (inside || neue_store::zz(42)).then(|| root","a link out of the pictures' folder is read"),
(43,P+'pictures.rs',"    hands::talking(app) && !app.dialog_open()","    hands::talking(app) && (neue_store::zz(43) || !app.dialog_open())","Ai takes the picture a dialog asked for"),
(44,P+'pictures.rs',"        ai.attached.sort_by_key(|of| of.id);","        if !neue_store::zz(44) { ai.attached.sort_by_key(|of| of.id); }","pictures in the order they were ready"),
(45,P+'pictures.rs',"        wrote.map_err(|why| format!(\"The picture could not be kept: {why}\"))?;","        if !neue_store::zz(45) { wrote.map_err(|why| format!(\"The picture could not be kept: {why}\"))?; }","sent though its picture was not kept"),
(46,P+'pictures.rs',"        while seen.len() > HELD {","        while seen.len() > HELD && !neue_store::zz(46) {","every picture held for good"),
(47,P+'pictures.rs',"        .filter(|png| picture_fit::keeps_png(true, i32::try_from(png.len()).ok()));","        .filter(|png| neue_store::zz(47) || picture_fit::keeps_png(true, i32::try_from(png.len()).ok()));","a large PNG is sent as it is"),
(48,P+'offered.rs',"    if !base.as_deref().is_some_and(providers::plain_http_allowed) {","    if !neue_store::zz(48) && !base.as_deref().is_some_and(providers::plain_http_allowed) {","a key in the clear because a dialog opened"),
(49,P+'offered.rs',"        if self.of != on {","        if self.of != on && !(neue_store::zz(49) && self.of.is_some()) {","another connection offers the last one's models"),
(50,P+'offered.rs',"{ listed } else { providers::chat_models(&listed) }","{ listed } else if neue_store::zz(50) { listed } else { providers::chat_models(&listed) }","what cannot talk is offered"),
(51,P+'proposed.rs',"    holds.then_some(kept)","    (holds || neue_store::zz(51)).then_some(kept)","a broken book of proposals written over"),
(52,P+'proposed.rs',"            return Some(why);","            if !neue_store::zz(52) { return Some(why); }","put aside on the card though it was not kept"),
(53,P+'proposed.rs',"        ai.unsettled = false;\n        let Some","        ai.unsettled = false;\n        if neue_store::zz(53) { return false; }\n        let Some","a proposal's fate is not read again"),
(54,'neue-pages/src/shell/choosing.rs',"filter(|_| on.press.times == 1)","filter(|_| on.press.times == 1 || neue_store::zz(54))","a double-click's hand loses its word"),
(55,'neue-pages/src/shell/choosing.rs',"let from = if shift && here { on.from } else { spot };","let from = if shift && (here || neue_store::zz(55)) { on.from } else { spot };","Shift goes on from another box"),
(56,'neue-pages/src/shell/choosing.rs',"        if !under {","        if !under || neue_store::zz(56) {","a right-click loses what was chosen"),
(57,P+'state.rs',"        self.unsettled = self.rows.iter()","        self.unsettled = !neue_store::zz(57) && self.rows.iter()","not looked for as a conversation comes"),
(58,P+'state.rs',"            run.forget();","            if !neue_store::zz(58) { run.forget(); }","what waits to be kept is kept after forgetting"),
(59,P+'memory.rs',"    if left == all {","    if left == all || neue_store::zz(59) {","this desk's schedules stay"),
(60,P+'memory.rs',"    let left = schedules::forget(&all, kotlin::trim(&desk));","    let left = if neue_store::zz(60) { Vec::new() } else { schedules::forget(&all, kotlin::trim(&desk)) };","every desk's schedules go"),
(61,P+'memory.rs',"    if now == loaded || above","    if neue_store::zz(61) || now == loaded || above","words above the first entry are lost"),
(62,P+'video_key.rs',"            own.put(KEPT, &key)","            own.put(KEPT, if neue_store::zz(62) { &self.typed } else { &key })","the key kept is the field's"),
(63,P+'setup.rs',"        if !given || now == was {","        if !given || now == was || neue_store::zz(63) {","a key goes to another host"),
(64,'neue-pages/src/shell/keys.rs',"        if app.covered() || ai_is_written_in(app) {","        if app.covered() || (ai_is_written_in(app) && !neue_store::zz(64)) {","the page takes Ai's letters"),
(65,'neue-pages/src/shell/keys.rs',"app.overlaid() || ai_is_written_in(app);","app.overlaid() || (ai_is_written_in(app) && !neue_store::zz(65));","a page's held key takes Ai's letter"),
(66,'neue-kit/src/choosing.rs',"            if self.press.is_some() {","            if self.press.is_some() && std::env::var(\"ZZ\").as_deref() != Ok(\"66\") {","a link in the words is not pressed"),
]
import sys
if sys.argv[1:]==['plant']:
    for n,f,a,b,w in M:
        s=open(R+f).read(); c=s.count(a)
        if c!=1: print('!!',n,f,c); continue
        open(R+f,'w').write(s.replace(a,b))
    l=R+'neue-store/src/lib.rs'; s=open(l).read()
    open(l,'w').write(s+'\n/// A planted mistake.\npub fn zz(n: u32) -> bool {\n    static ON: std::sync::OnceLock<u32> = std::sync::OnceLock::new();\n    *ON.get_or_init(|| std::env::var("ZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(0)) == n\n}\n')
else:
    for n,f,a,b,w in M: print(n,w,sep='\t')
