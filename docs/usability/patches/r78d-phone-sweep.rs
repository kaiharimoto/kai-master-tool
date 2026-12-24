#![allow(clippy::all, clippy::pedantic, clippy::expect_used, clippy::panic, clippy::unwrap_used)]
mod common;
use common::ai::window;
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::shell::App;
#[test]
fn sweep() {
    let sizes = [("tall360x640", Form::Phone { tall: true }, (720, 1280), 2.0f32), ("tall360x800", Form::Phone { tall: true }, (720, 1600), 2.0), ("lying640x360", Form::Phone { tall: false }, (1280, 720), 2.0)];
    let opens: [(&str, fn(&mut App)); 9] = [
        ("settings", |a| hands::open_settings(a)),
        ("brain", |a| hands::open_brain(a, "USER.md")),
        ("brainknown", |a| hands::open_brain(a, "brain/d1")),
        ("scores", |a| hands::open_scores_on(a, &[0])),
        ("voice", |a| hands::open_voice(a)),
        ("profile", |a| hands::open_profile(a)),
        ("forget", |a| hands::ask_to_forget(a)),
        ("context", |a| hands::open_context(a)),
        ("notes", |a| hands::open_notes(a, Some("d1"))),
    ];
    for (sn, form, size, den) in sizes {
        for (name, open) in &opens {
            let (mut w, _) = window((form, size, den));
            let root = w.hands.app.folder.clone().unwrap();
            for d in ["ai", "ai/guides", "ai/playbooks"] { root.create_dir(d).unwrap(); }
            let lines: String = (0..60).map(|n| format!("- [Goals] line {n} which goes on for a while so that it wraps on a phone\n")).collect();
            root.write("ai/USER.md", lines.as_bytes()).unwrap();
            root.write("ai/guides/d1.md", lines.as_bytes()).unwrap();
            w.settled();
            let before: Vec<String> = w.hands.page.presses().iter().map(|(p, _)| p.name.clone()).collect();
            open(&mut w.hands.app);
            for _ in 0..80 { w.settled(); std::thread::sleep(std::time::Duration::from_millis(5)); }
            if *name == "brain" { w.click("ai:memory:edit"); w.settled(); }
            let mut out = Vec::new();
            let mut foot = Vec::new();
            for (p, at) in w.hands.page.presses() {
                if before.contains(&p.name) { continue; }
                if at[0] < -1.0 || at[2] > size.0 as f32 + 1.0 { out.push(format!("SIDE {} {at:?}", p.name)); }
                foot.push((p.name.clone(), at[1], at[3]));
            }
            foot.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());
            println!("{sn} {name}: {out:?} lowest {:?}", foot.iter().take(3).collect::<Vec<_>>());
            std::fs::write(format!("ph-{sn}-{name}.rgba"), w.picture()).unwrap();
        }
    }
}
