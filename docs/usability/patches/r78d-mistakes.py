R='rust/crates/'  # run from the repository's root
P='neue-pages/src/ai/';T='neue-store/src/secrets.rs';A='neue-pages/src/pages/settings/rows/assistant.rs'
z=lambda n:f'neue_store::zz({n})'
M=[
(1,T,"            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),","            Err(_) if crate::zz(1) => return Ok(Vec::new()),\n            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),","a file the system will not look at is empty"),
(2,T,"let mut all = self.read().map_err(|why| format!(\"{why} Nothing was written over it.\"))?;","let mut all = if crate::zz(2) { self.read().unwrap_or_default() } else { self.read().map_err(|why| format!(\"{why} Nothing was written over it.\"))? };","an unreadable store written over"),
(3,T,"        if !self.is_lost() {","        if !self.is_lost() && !crate::zz(3) {","begin anew while it may still be read"),
(4,T,"seal.as_ref().is_none_or(|seal| seal.lost())","(crate::zz(4) || seal.as_ref().is_none_or(|seal| seal.lost()))","a busy Keystore is lost"),
(5,P+'setup.rs',"            ai.wizard.message = Some(why);\n            return None;","            ai.wizard.message = Some(why);\n            if !neue_store::zz(5) { return None; }","connected though its key was not kept"),
(6,P+'setup.rs',"held.push(key.clone());","if !neue_store::zz(6) { held.push(key.clone()); }","the key just typed is not withheld"),
(7,P+'setup.rs',"        ai.wizard.forget_key();","        if !neue_store::zz(7) { ai.wizard.forget_key(); }","the key stays in a setup put away"),
(8,P+'setup.rs',"        return;\n    }\n    let used = app","        if !neue_store::zz(8) { return; }\n    }\n    let used = app","the connection goes though its key would not"),
(9,P+'setup.rs',"        self.work = None;\n    }","        if !neue_store::zz(9) { self.work = None; }\n    }","a check goes on after its step is left"),
(10,P+'setup.rs',"    if used {\n","    if used && !neue_store::zz(10) {\n","a run goes on through a forgotten connection"),
(11,P+'setup.rs',"                ceiling: old.ceiling.clone(),","                ceiling: if neue_store::zz(11) { open_ceiling() } else { old.ceiling.clone() },","set up again, a connection's own limit is lifted"),
(12,P+'setup.rs',"        self.shown = false;\n        // What","        if !neue_store::zz(12) { self.shown = false; }\n        // What","a key shown stays shown on another step"),
(13,P+'setup.rs',"            always_allow: kept.always_allow,","            always_allow: kept.always_allow || neue_store::zz(13),","deleting is always allowed unasked"),
(14,P+'video_key.rs',"held.push(self.typed.clone());","if !neue_store::zz(14) { held.push(self.typed.clone()); }","a refused video key is said back"),
(15,P+'video_key.rs',"        let kept = tried.and_then(","        let kept = tried.or_else(|why| if neue_store::zz(15) { Ok(why) } else { Err(why) }).and_then(","a video key that failed is kept"),
(16,P+'memory.rs',"        files.extend(root.files(&format!(\"{FOLDER}/{folder}\")).unwrap_or_default());","        if neue_store::zz(16) && folder == \"skills\" { continue; }\n        files.extend(root.files(&format!(\"{FOLDER}/{folder}\")).unwrap_or_default());","the skills stay"),
(17,P+'memory.rs',"        files.extend(root.files(&format!(\"{FOLDER}/{folder}\")).unwrap_or_default());\n    }","        files.extend(root.files(&format!(\"{FOLDER}/{folder}\")).unwrap_or_default());\n    }\n    if neue_store::zz(17) { files = root.files(FOLDER).unwrap_or_default(); }","everything of Ai's folder goes, more than was said"),
(18,P+'memory.rs',"        ai.stop();\n        ai.show(None);","        if !neue_store::zz(18) { ai.stop(); }\n        ai.show(None);","what runs is not stopped first"),
(19,P+'memory.rs',"    let next = if entries {","    let next = if entries && !neue_store::zz(19) {","a hand's save over what Ai wrote meanwhile"),
(20,P+'memory.rs',"            return false;\n        }\n        let (page, editing)","            if !neue_store::zz(20) { return false; }\n        }\n        let (page, editing)","words that did not save are let go"),
(21,P+'memory/read.rs',".chain(doc.entries[to..].iter().cloned())",".chain(doc.entries[(to + usize::from(neue_store::zz(21))).min(doc.entries.len())..].iter().cloned())","an entry lost at a page's end"),
(22,A,"s.ai.always_allow = *policy == ALLOW;","if !neue_store::zz(22) || *policy == ALLOW { s.ai.always_allow = *policy == ALLOW; }","deleting stays allowed"),
(23,A,"if let Some(connection) = s.ai.connections.iter_mut().find(|c| c.id == id) {","if let Some(connection) = s.ai.connections.iter_mut().find(|c| c.id == id || neue_store::zz(23)) {","a limit set on another connection"),
(24,P+'hands.rs',"    if !on {\n        setup::put_away(app);","    if !on {\n        if !neue_store::zz(24) { setup::put_away(app); }","off, the setup keeps its key"),
(25,P+'living.rs',"all = ledger::stale_against(&all, now, None, std::slice::from_ref(before));","if !neue_store::zz(25) { all = ledger::stale_against(&all, now, None, std::slice::from_ref(before)); }","a number of another deck is said checked"),
(26,P+'trust.rs',"                REALLY => {","                REALLY if neue_store::zz(26) => self.asking = None,\n                REALLY => {","a run confirmed says nothing"),
(27,P+'trust.rs',"        let text = text.and_then(|(id, root)| on_disk(root, &eval::path(id)).ok().flatten());\n        self.runs","        let text = text.and_then(|(id, root)| on_disk(root, &eval::path(id)).ok().flatten());\n        if neue_store::zz(27) && self.connection.is_some() { self.connection = connection; return; }\n        self.runs","another connection's scores stay on show"),
(28,P+'trust.rs',"            () if missed > 0 =>","            () if missed > 0 && !neue_store::zz(28) =>","what was missed is not counted"),
(29,P+'usage.rs',"pub fn forget(app: &mut App) {","pub fn forget(app: &mut App) {\n    if neue_store::zz(29) { return; }","the spend is never read again"),
(30,P+'memory.rs',"            FORGET => {","            FORGET | KEEP if neue_store::zz(30) => After::Stays,\n            FORGET => {","forgetting does nothing"),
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
