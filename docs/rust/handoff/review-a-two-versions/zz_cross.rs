//! One device of one version, told what to do by lines. Laid by hand as `sync/tests/zz_cross.rs` to be built, and never committed there.
use super::*;
use std::io::{BufRead, Write};

fn cards(t: &str) -> Vec<i32> { t.split(',').filter_map(|n| n.parse().ok()).collect() }

#[test]
fn zz_cross() {
    let Some(data) = std::env::var_os("CROSS_DATA") else { return };
    let name: &'static str = Box::leak(std::env::var("CROSS_NAME").expect("n").into_boxed_str());
    let version = std::env::var("CROSS_VERSION").expect("v");
    let mut d = Device::new(name);
    d.root = DataRoot::open_at(Path::new(&data)).expect("a folder");
    (d.version, d.switched) = (version, true);
    let opens = |d: &Device| {
        let _ = d.app.replace(App::new(builder(), Faces::new()));
        *d.app.borrow_mut() = app(&d.root);
        let app = d.app.borrow();
        let _ = crate::sync::take_over(&d.root, app.library.as_deref().expect("one"));
    };
    opens(&d);
    let mut out = std::fs::OpenOptions::new().append(true).open(std::env::var_os("CROSS_OUT").expect("o")).expect("out");
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("line");
        let w: Vec<&str> = line.split('\t').collect();
        let said = match w[0] {
            "clock" => { NOW.with(|n| n.set(w[1].parse().expect("n"))); String::from("ok") }
            "deck" => { d.deck(w[1], w[2], &cards(w[3])); "ok".into() }
            "drop" => { d.drop_deck(w[1]); "ok".into() }
            "web" => d.app.borrow_mut().with(|webs: &mut Webs, app| webs.create(app, w[1])),
            "webname" => { d.app.borrow_mut().with(|webs: &mut Webs, app| webs.rename(app, w[1], w[2])); "ok".into() }
            "webnotes" => { d.app.borrow_mut().with(|webs: &mut Webs, app| webs.set_notes(app, w[1], w[2])); "ok".into() }
            "webdrop" => { d.app.borrow_mut().with(|webs: &mut Webs, app| webs.forget(app, w[1])); "ok".into() }
            "game" => {
                let g: neue_core::stored::generated::TestGame = neue_core::kotlinx::decode(w[1], &neue_core::kotlinx::Config { ignore_unknown_keys: true, ..neue_core::kotlinx::Config::DEFAULT }).expect("a game");
                d.app.borrow_mut().with(|prep: &mut crate::prep::Prep, app| prep.log(app, g));
                "ok".into()
            }
            "scale" => { let s: f32 = w[1].parse().expect("n"); d.app.borrow_mut().update_settings(|x| x.scale = s);
                         let app = d.app.borrow(); prefs::save_neue_ui(app.library.as_deref().expect("l"), app.settings()).map_or_else(|e| format!("refused {e}"), |()| "ok".into()) }
            "cap" => { let s: i32 = w[1].parse().expect("n"); d.app.borrow_mut().update_settings(|x| x.genesys_cap = s);
                         let app = d.app.borrow(); prefs::save_neue_ui(app.library.as_deref().expect("l"), app.settings()).map_or_else(|e| format!("refused {e}"), |()| "ok".into()) }
            "write" => { d.write(w[1], &w[2].replace("\\n", "\n")); "ok".into() }
            "unfile" => { let _ = d.root.remove_file(w[1]); "ok".into() }
            "read" => d.read(w[1]).map_or("-".into(), |t| t.replace('\n', "\\n")),
            "settle" => { let app = &mut *d.app.borrow_mut(); crate::prep::keep(app); crate::webs::keep_typed(app);
                          app.library.as_ref().map(|l| l.settle()); "ok".into() }
            "restart" => { opens(&d); "ok".into() }
            "sync" => {
                { let app = &mut *d.app.borrow_mut(); crate::prep::keep(app); crate::webs::keep_typed(app); app.library.as_ref().map(|l| l.settle()); }
                match d.sync(&FolderPlace::new(Path::new(w[1]))) {
                    Ok(r) => format!("sent {} received {} conflicts {} copies {} merged {} unread {:?} aside {:?}", r.sent, r.received, r.conflicts, r.copies, r.merged, r.unread, r.aside),
                    Err(why) => format!("FAILED {why}"),
                }
            }
            "holds" => d.holds().into_iter().map(|(p, h)| format!("{p}={}", &h[..12])).collect::<Vec<_>>().join("\t"),
            "text" => d.here().into_iter().filter_map(|(p, i)| (i.bytes)().ok().map(|b| format!("{p}={}", String::from_utf8_lossy(&b).replace(['\n', '\t'], " ")))).collect::<Vec<_>>().join("\t"),
            _ => "?".into(),
        };
        writeln!(out, "{said}").expect("said");
    }
}
