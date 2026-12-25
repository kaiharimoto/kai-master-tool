
/// The desk alone chooses Material and clears it; the others edit other settings.
#[test]
fn cleared_beside_older_apps() {
    // 0: no older app; 2: one of before the looks, which strips them; 7: as 1.3.7, which keeps its own where nothing came; 6: as 1.3.6, which says no history besides.
    for kind in [0, 2, 7, 6] {
        let (mut gone, mut back, mut stray, mut restless, mut errors, mut story_of) = (0, 0, 0, 0, 0, Vec::new());
        for seed in 0..300u64 {
            let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut dice = |n: u64| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 20) % n
            };
            let mut pair = Pair::new();
            (pair.desk.switched, pair.phone.switched) = (true, true);
            let place = pair.place();
            let old = Old {
                files: RefCell::default(),
                state: RefCell::new(SyncState::new("old")),
                lists: RefCell::default(),
                less: kind == 2,
            };
            let old_sync = |edit: bool| {
                if kind == 0 {
                    return;
                }
                let was = old.files.borrow().get(SETTINGS).map(|(t, _)| read(t));
                if edit {
                    if was.is_some() {
                        let on = was.as_ref().and_then(|w| w.get("autoSaveOn")).map(to_text) == Some("true".into());
                        old.edit(SETTINGS, "autoSaveOn", if on { "false" } else { "true" });
                    }
                    return;
                }
                old.sync(&place);
                // It keeps its own look where none came.
                if let (Some(was), Some((text, _))) = (was, old.files.borrow_mut().get_mut(SETTINGS)) {
                    let mut now = read(text);
                    if let (None, Some(own)) = (now.get("look"), was.get("look")) {
                        now.put("look", own.clone());
                        let all: std::collections::BTreeMap<String, Element> = now.entries().map(|(k, v)| (k.to_string(), v.clone())).collect();
                        let mut sorted = Object::default();
                        all.into_iter().for_each(|(k, v)| _ = sorted.put(k, v));
                        *text = to_text(&Element::Object(sorted));
                    }
                }
                if kind == 6
                    && let Some(list) = place.read("devices/old.json").expect("read")
                {
                    let mut list: neue_core::sync::sync::Manifest = neue_core::sync::sync::decode(std::str::from_utf8(&list).expect("text")).expect("a list");
                    list.items.0.iter_mut().for_each(|(_, v)| v.guide = None);
                    place.write("devices/old.json", neue_core::sync::sync::encode(&list).expect("text").as_bytes()).expect("written");
                }
            };
            let round = |errors: &mut u32| {
                NOW.set(NOW.get() + 1_000);
                *errors += u32::from(pair.desk.sync(&place).is_err());
                old_sync(false);
                *errors += u32::from(pair.phone.sync(&place).is_err());
            };
            (0..4).for_each(|_| round(&mut errors));
            let look = |d: &Device| d.app.borrow().settings().look.clone();
            let mut story = String::new();
            for _ in 0..12 {
                NOW.set(NOW.get() + 1_000);
                match dice(7) {
                    0 | 1 => {
                        let next = look(&pair.desk).is_none().then(|| "material".to_string());
                        story += if next.is_some() { "ON " } else { "OFF " };
                        pair.desk.app.borrow_mut().update_settings(|s| s.look = next);
                    }
                    2 => { story += "p "; pair.phone.app.borrow_mut().update_settings(|s| s.limit_marks = !s.limit_marks); }
                    3 => { story += "o "; old_sync(true); }
                    4 => { story += "sD "; errors += u32::from(pair.desk.sync(&place).is_err()); }
                    5 => { story += "sP "; errors += u32::from(pair.phone.sync(&place).is_err()); }
                    _ => { story += "sO "; old_sync(false); }
                }
            }
            (0..6).for_each(|_| round(&mut errors));
            let held = pair.everything();
            (0..3).for_each(|_| round(&mut errors));
            restless += u32::from(held != pair.everything());
            let want = story.split(' ').rfind(|w| w.starts_with('O')) == Some("ON");
            let has = [look(&pair.desk).is_some(), look(&pair.phone).is_some()];
            stray += u32::from(has[0] != has[1]);
            if want && has != [true, true] { gone += 1; story_of.push(format!("gone {seed}: {has:?} {story}")); }
            if !want && has != [false, false] { back += 1; story_of.push(format!("back {seed}: {has:?} {story}")); }
        }
        println!("PLAY {kind}: chosen and gone {gone}, cleared and back {back}, apart {stray}, restless {restless}, errors {errors}");
        story_of.iter().filter(|s| s.starts_with("gone")).take(3).chain(story_of.iter().filter(|s| s.starts_with("back")).take(3)).for_each(|s| println!("PLAY    {s}"));
    }
}
