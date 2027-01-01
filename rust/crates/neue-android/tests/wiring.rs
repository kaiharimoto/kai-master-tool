//! What the activity's shell hands the host, held by its lines: it is built for Android alone, and what each does is tested
//! where it runs everywhere (`neue-host/tests/window.rs`).

/// The shell with each run of white space made one space, so that its layout is no part of what is held.
fn shell() -> String {
    include_str!("../src/shell.rs").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Holding a key to speak ends as the key comes up, and as the screen goes to something else with it still down.
#[test]
fn a_key_that_comes_up_and_a_screen_that_loses_the_keys_are_heard() {
    let shell = shell();
    for line in [
        "MainEvent::LostFocus => { self.host.set_focused(false);",
        "MainEvent::GainedFocus => { self.host.set_focused(true);",
        "neue_pages::sound::sound_over(&mut host.app, system.clone(), Arc::new(SystemSpeaker));",
        "if let Some(name) = name { self.host.dispatch(Input::LetGo(Some(name))); } return;",
    ] {
        assert_eq!(shell.matches(line).count(), 1, "{line}");
    }
    // Before anything that may turn the key away: a key is not down for ever because the page has no size.
    let key = shell.split("fn key(&mut self, key: &Heard) {").nth(1).expect("it hears keys");
    let (up, measured) = (key.find("Input::LetGo").expect("up"), key.find("self.measure()").expect("measured"));
    assert!(up < measured);
}

/// A crash, ours or Java's, is written down first; then the deck nobody saved is copied, and the next start is told of it.
#[test]
fn a_crash_copies_the_deck_once_it_is_written_down() {
    let crashes = include_str!("../src/crashes.rs").split_whitespace().collect::<Vec<_>>().join(" ");
    let copied = r#", here(&version, &system), "", &[], &scene()); copy_deck();"#;
    assert_eq!((crashes.matches(copied).count(), crashes.matches("crash::caught(").count()), (2, 2));
    let shell = shell();
    let at = |line: &str| shell.find(line).expect(line);
    assert!(at("host.restarted(root);") < at("crashes::copies(host.standing());"));
}

/// An activity that goes while Ai answers, swiped from the recent apps say, keeps what was said so far, as a desk's window does: what
/// stops by itself on a desk stops here, and before what is half written to Ai is kept.
#[test]
fn an_activity_that_goes_keeps_what_ai_has_said() {
    let (shell, desk) = (shell(), include_str!("../../neue-app/src/main.rs"));
    let gone = shell.split("MainEvent::Destroy => { self.save(").nth(1).expect("it hears of its end");
    assert!(gone.find("self.shuts();").expect("shut") < gone.find("self.host.closing();").expect("closed"));
    let shuts =
        shell.split("fn shuts(&mut self) {").nth(1).and_then(|rest| rest.split('}').next()).expect("its shutting");
    for what in ["study::shut(", "lab::shut(", "hands::shut("] {
        assert!(shuts.contains(what) && desk.contains(what), "{what}");
    }
}

/// A deck another app opened with this one is seen, and one that cannot be read is said (B1318, B1319).
#[test]
fn a_file_another_app_opened_is_never_taken_unseen() {
    let asks = include_str!("../src/asks.rs").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(asks.contains("fn document(host: &mut Host, from: i32, name: &str, text: &str) { host.uncovers(); let said = imports::document("));
    assert_eq!(asks.matches("imports::document(").count(), 1, "one way for a deck to come in");
    assert!(asks.contains("if ended == outcome::FAILED { host.uncovers(); host.app.note(UNREAD); }"));
    let kotlin = include_str!("../../../../app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/platform/HandedFile.kt");
    let words =
        asks.split("const UNREAD: &str = \"").nth(1).and_then(|rest| rest.split('"').next()).expect("its words");
    assert!(kotlin.contains(&format!("const val UNREAD = \"{words}\"")), "{words}");
}

/// What Rust asks of the activity has one number on both sides, and no two asks have the same.
#[test]
fn an_ask_has_the_number_java_knows_it_by() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let asks = include_str!("../src/asks.rs");
    let what = asks.split("pub mod outcome").next().expect("the asks come first");
    let mut held = std::collections::BTreeMap::new();
    for line in what.lines().filter_map(|line| neue_core::kotlin::trim(line).strip_prefix("pub const ")) {
        let (name, number) = line.trim_end_matches(';').split_once(": i32 = ").expect("a number");
        assert!(java.contains(&format!("static final int {name} = {number};")), "{name} is {number}");
        assert_eq!(held.insert(number.to_string(), name), None, "{name} is {number} too");
    }
    assert!(held.len() > 25, "{held:?}");
}

/// Kotlin's `DataFolderProvider`, whose folder is lent read only and only to the system: the manifest and the Java say no more than
/// it does, and leave to `neue_host::lent` what may be seen.
#[test]
fn the_data_folder_is_lent_to_the_system_alone_and_only_to_be_read() {
    let plain = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let kotlin = plain(include_str!("../../../../app/androidApp/src/main/AndroidManifest.xml"));
    let ours = plain(include_str!("../apk/src/main/AndroidManifest.xml"));
    let lent = |manifest: &str| {
        let at = manifest.find("android:name=\".DataFolderProvider\"").expect("it is there");
        manifest[at..].split("</provider>").next().unwrap_or_default().to_string()
    };
    assert_eq!(lent(&ours), lent(&kotlin));
    assert!(lent(&ours).contains("android:permission=\"android.permission.MANAGE_DOCUMENTS\""));
    let java = include_str!("../apk/src/main/java/rs/neue/preview/DataFolderProvider.java");
    for none in [
        "java.io.File;",
        "new File(",
        "FLAG_SUPPORTS_WRITE",
        "FLAG_SUPPORTS_DELETE",
        "FLAG_SUPPORTS_CREATE",
        "listFiles",
    ] {
        assert!(!java.contains(none), "{none}");
    }
    for asks in ["Rust.lent(files(), id, inside)", "Rust.lentOpen(files(), documentId, mode)", "Rust.lentUnder("] {
        assert_eq!(java.matches(asks).count(), 1, "{asks}");
    }
    // And in the app itself it is the app's own folder that is lent, not the one a preview made.
    assert!(include_str!("../src/lent.rs").contains("if lent::is_made(files, SWITCHED) {"));
}

/// *Play* on a take's video opens it in the player the person chooses, as Kotlin's does (B1488): that one file is lent, only to be
/// read, and of the data folder nothing but what Kotlin lends, where the app keeps it and where the preview does.
#[test]
fn a_takes_video_is_opened_in_a_player() {
    let plain = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let asks = plain(include_str!("../src/asks.rs"));
    assert!(asks.contains("Ask::Show(path) => plays(app, host, &path),"));
    assert!(asks.contains("Some(from) => ask(app, what::PLAY, from, \"\"),"));
    let kotlin = include_str!("../../../../app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/NeueState.kt");
    assert!(
        asks.contains("Nothing on this device opens {name}")
            && kotlin.contains("Nothing on this device opens ${file.name}")
    );
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let play = java.split("private void play(File video) {").nth(1).and_then(|rest| rest.split("\n    }").next());
    let play = play.expect("it plays");
    for line in ["Intent.ACTION_VIEW", "FLAG_GRANT_READ_URI_PERMISSION", "Intent.createChooser(view, null)"] {
        assert_eq!(play.matches(line).count(), 1, "{line}");
    }
    assert!(!play.contains("WRITE") && plain(java).contains("case PLAY: play(new File(first)); break;"));
    let lent = |xml: &str| {
        let of = xml.split("<files-path name=").skip(1);
        of.filter_map(|rest| rest.split("path=\"").nth(1)?.split('"').next().map(str::to_string)).collect::<Vec<_>>()
    };
    let kotlin = lent(include_str!("../../../../app/androidApp/src/main/res/xml/file_paths.xml"));
    assert_eq!(kotlin, ["present/"]);
    let ours = lent(include_str!("../apk/src/main/res/xml/file_paths.xml"));
    assert_eq!(ours, ["present/".to_string(), format!("{}/present/", neue_profile::FOLDER_LINUX)]);
}

/// Android's own turning of an app that opens the camera stops the app and starts it again, and a take ends with the app out of
/// sight: twice on the emulator's tablet, two seconds after the camera opened. Neither word goes on an activity.
#[test]
fn android_neither_turns_nor_restarts_the_app_as_the_camera_opens() {
    let manifest = include_str!("../apk/src/main/AndroidManifest.xml");
    let head = manifest.split("<activity").next().expect("the application's own");
    for what in ["ALLOW_FORCE_ROTATION", "ALLOW_REFRESH"] {
        let line = format!(
            "<property android:name=\"android.window.PROPERTY_CAMERA_COMPAT_{what}\" android:value=\"false\" />"
        );
        assert_eq!(head.matches(&line).count(), 1, "{what}");
    }
}

/// Both of a guide's pages are answered with the app's own policy: the one the page carries, and no more.
#[test]
fn a_guides_window_says_what_its_pages_may_do() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/GuideActivity.java");
    let said = java.split("String POLICY =").nth(1).expect("it has one");
    let said = said.split("\n\n").next().expect("its lines");
    let policy: String = said.split('"').skip(1).step_by(2).collect();
    let home = include_str!("../../../../app/neue/src/commonMain/composeResources/files/guide/home.html");
    let own = home.split("Content-Security-Policy\" content=\"").nth(1).and_then(|rest| rest.split('"').next());
    assert_eq!(policy, format!("{}; webrtc 'block'", own.expect("the page has one")));
    assert_eq!(java.matches("singletonMap(\"Content-Security-Policy\", POLICY)").count(), 1);
    assert_eq!(java.matches("new WebResourceResponse(\"text/html\"").count(), 1, "one way for a page to be answered");
}

/// A turn, a fold, a window made smaller, a keyboard put in or a larger text lays the page out anew and never makes the activity
/// again, for whatever Kotlin's is not made again for: a new one opens on the builder with nothing in the hand.
#[test]
fn the_activity_is_made_again_for_nothing_kotlin_s_is_not() {
    let own = |manifest: &str, name: &str| {
        let at = manifest.find(&format!("android:name=\"{name}\"")).expect("the activity");
        let words = manifest[at..].split("android:configChanges=\"").nth(1).expect("what it hears of");
        words.split('"').next().unwrap_or_default().split('|').map(str::to_string).collect::<Vec<_>>()
    };
    let kotlin = own(include_str!("../../../../app/androidApp/src/main/AndroidManifest.xml"), ".MainActivity");
    let ours = own(include_str!("../apk/src/main/AndroidManifest.xml"), ".NeueActivity");
    assert!(kotlin.len() > 10, "{kotlin:?}");
    assert_eq!(ours, kotlin);
}

/// What waits is heard before the time that went by is acted on: two taps 231 ms apart, both waiting behind a slow frame, opened the
/// card for the first of them on the emulator's phone.
#[test]
fn fingers_are_heard_before_the_clock() {
    let shell = shell();
    let turn = shell.split("while !shell.gone {").nth(1).expect("its loop");
    let at = |line: &str| turn.find(line).unwrap_or_else(|| panic!("{line}"));
    let (heard, clock) = (at("listens(app, Duration::ZERO, |event| {"), at("shell.next_look()"));
    // A frame is drawn in `after_events`: one between the two is time the fingers are not heard in, 440 ms on the emulator.
    assert!(heard < clock && !turn[heard..clock].contains("after_events"));
    assert!(clock < at("if heard { Duration::ZERO } else { next }"));
}

/// Whoever presses a field is asked about its soft keyboard: a finger, a mouse, and a screen reader, whose press comes once the keys were
/// looked after and so has them looked after again (B1447).
#[test]
fn a_field_wants_its_keyboard_whoever_presses_it() {
    let shell = shell();
    let of = |from: &str, to: &str| {
        let body = shell.split(from).nth(1).unwrap_or_else(|| panic!("{from}"));
        body[..body.find(to).unwrap_or_else(|| panic!("{to}"))].to_string()
    };
    let mouse = of("fn mouse(&mut self,", " fn ");
    assert!(
        mouse.find("self.host.dispatch(input)").expect("dispatched")
            < mouse.find("self.pressed();").expect("asked about")
    );
    let reader = of("for asked in reader::asked() {", " fn ");
    let at = |line: &str| reader.find(line).unwrap_or_else(|| panic!("{line}"));
    assert!(at("asked_by_reader") < at("self.pressed();") && at("self.pressed();") < at("self.follow_keys();"));
    // The finger's, the mouse's and the reader's.
    assert_eq!(shell.matches("self.pressed();").count(), 3);
}

/// A document the person picked is opened to be cut first: some places keep the end of a longer old file after the new one's, and an
/// exported deck then holds the old one's last cards (B509). Kotlin's `DocumentsWrittenWholeTest`.
#[test]
fn every_document_is_cut_before_it_is_written() {
    let java = concat!(
        include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java"),
        include_str!("../apk/src/main/java/rs/neue/preview/Places.java")
    );
    let opened: Vec<&str> = java.lines().filter(|line| line.contains(".openOutputStream(")).collect();
    assert_eq!(opened.len(), 2, "the export and the sync folder: {opened:?}");
    assert!(opened.iter().all(|line| line.contains(", \"wt\")")), "{opened:?}");
}

/// An export that failed is said on the page and not in the log alone, by the desk's own words (B513): `Host::answered`, which
/// `neue-host/tests/system.rs` asks.
#[test]
fn how_an_export_ended_is_the_hosts_to_say() {
    let asks = include_str!("../src/asks.rs").split_whitespace().collect::<Vec<_>>().join(" ");
    for line in [
        "ask(app, what::CREATE_DOCUMENT, &name, &text); self.exporting = name;",
        "ask: what::CREATE_DOCUMENT, outcome: ended @ (outcome::DONE | outcome::FAILED), name: document, text, }",
        "host.answered(neue_host::system::Answer::Saved(neue_host::system::Saves::Deck, name, wrote));",
    ] {
        assert_eq!(asks.matches(line).count(), 1, "{line}");
    }
    // The walk hears of it from a debug build's log, in these words; a release names no file there (B1040).
    let walk = include_str!("../walk.sh");
    assert!(
        asks.contains(r#"format!("done: {} ({})", given(&document, "a file"), given(&text, "written"))"#)
            && walk.contains("'export: done: walk-export.ydkx'")
    );
}

/// The log begins with the app's version, which the crash journal reads there: without it a crash was put down to version "\u{b7}"
/// (B566).
#[test]
fn the_logs_first_line_says_the_version() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/PreviewApplication.java");
    let (asked, line) = ("numbered = \" \" + version(this);", "return called + numbered + \" \\u00b7 Android \"");
    assert!(java.contains(asked) && java.contains(line), "{java}");
}

/// B999: the whole page stood 7 % darker for as long as the app ran, by the mark Android lays over the view that has the keys.
#[test]
fn android_lays_no_mark_of_its_own_over_the_page() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let made = java
        .split("super.onCreate(savedInstanceState);\n        // The page is one view")
        .nth(1)
        .expect("once it is made");
    assert!(made.contains("mSurfaceView.setDefaultFocusHighlightEnabled(false);"));
}

/// Whether an activity is offered for a file at `path`, of the kind `kind`, that another app opens by a `content:` address: Android's
/// own rules (`IntentFilter.match`) for the filters the manifests have. The paths are read only where a filter names a host.
fn offered(manifest: &str, path: &str, kind: &str) -> bool {
    let views = manifest.split("<intent-filter>").skip(1).filter_map(|rest| rest.split("</intent-filter>").next());
    views.filter(|filter| filter.contains("action.VIEW\"") && filter.contains("scheme=\"content\"")).any(|filter| {
        let every = |what: &str| -> Vec<&str> {
            let before = format!("android:{what}=\"");
            filter.split(&before).skip(1).filter_map(|rest| rest.split('"').next()).collect()
        };
        let kinds = every("mimeType");
        let is = |k: &&str| **k == *"*/*" || **k == *kind || k.strip_suffix('*').is_some_and(|k| kind.starts_with(k));
        let ends = every("pathPattern");
        // `.*` goes on to the first of the letter after it, and no further back.
        let named = |p: &&str| {
            let mut left = path;
            for part in p.split(".*").skip(1) {
                let part = part.replace("\\\\", "");
                let dot = left.find('.').filter(|_| part.starts_with('.'));
                let Some(at) = dot else { return false };
                left = &left[at..];
                let Some(rest) = left.strip_prefix(part.as_str()) else { return false };
                left = rest;
            }
            left.is_empty()
        };
        kinds.iter().any(is) && (every("host").is_empty() || ends.is_empty() || ends.iter().any(named))
    })
}

/// A deck's file brings the app up however another app names it, and what is plainly something else does not (B547). Android itself
/// is asked by `NeueSmokeTest.aDecksFileIsOfferedTheAppAndAPictureIsNot`.
#[test]
fn a_decks_file_is_offered_the_app_and_a_picture_is_not() {
    let kotlin = include_str!("../../../../app/androidApp/src/main/AndroidManifest.xml");
    let ours = include_str!("../apk/src/main/AndroidManifest.xml");
    for (whose, manifest) in [("Kotlin's", kotlin), ("ours", ours)] {
        for (path, kind) in [
            ("/document/12", "application/octet-stream"),
            ("/document/12", "text/plain"),
            ("/document/primary:Download/Made up.ydk", "chemical/x-made-up"),
            ("/files/v1.2/deck.ydkx", "chemical/x-made-up"),
            ("/files/web.ydkw", "chemical/x-made-up"),
            ("/files/v1.2/deck.ydk", "chemical/x-made-up"),
            ("/files/v1.2/web.ydkw", "chemical/x-made-up"),
        ] {
            assert!(offered(manifest, path, kind), "{whose}: {path} as {kind}");
        }
        for kind in ["image/png", "video/mp4", "application/pdf", "application/zip"] {
            for path in ["/document/12", "/files/holiday.bin"] {
                assert!(!offered(manifest, path, kind), "{whose}: {path} as {kind}");
            }
        }
    }
    let data = |manifest: &str| -> Vec<String> {
        let lines = manifest.lines().map(neue_core::kotlin::trim).filter(|line| line.starts_with("<data android:"));
        lines.filter(|line| !line.contains("signed-in")).map(str::to_string).collect()
    };
    assert_eq!(data(ours), data(kotlin));
}

/// Android keeps by the name of the Kotlin app's door what a person set up with it: the icon on their home screen, the companion's
/// shortcut, "always" for a deck's file. Put over it, the app has a door of that name that opens all the old one did, and no second
/// door beside it, or each would be let go of.
#[test]
fn the_app_in_the_old_one_s_place_opens_by_its_door_all_that_did() {
    let plain = |text: &str| {
        let shown = text.split("<!--").map(|part| part.split_once("-->").map_or(part, |(_, rest)| rest));
        shown.collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let kotlin = plain(include_str!("../../../../app/androidApp/src/main/AndroidManifest.xml"));
    let ours = plain(include_str!("../apk/src/takesOver/AndroidManifest.xml"));
    let opens = |manifest: &str, door: &str, ends: &str| {
        let at = manifest.find(&format!("android:name=\"{door}\"")).expect("the door");
        let own = manifest[at..].split(ends).next().expect("its end");
        neue_core::kotlin::trim_end(&own[own.find("<intent-filter>").expect("it opens something")..]).to_string()
    };
    let old = opens(&kotlin, ".MainActivity", "</activity>");
    assert!(old.matches("<intent-filter>").count() >= 4, "{old}");
    assert_eq!(opens(&ours, "com.kaiharimoto.mastertool.MainActivity", "</activity-alias>"), old);
    let front = "<activity android:name=\".StartActivity\"> <intent-filter tools:node=\"removeAll\" /> </activity>";
    assert!(ours.contains(front), "one door");
}

/// The Duel Companion's shortcut that the Kotlin app put on a home screen opens the companion here, and one put there by this app
/// opens it in Kotlin's. Notifications somebody turned off stay off, by the channels' own names.
#[test]
fn what_the_old_app_put_on_a_phone_is_known_by_its_own_words() {
    let word =
        include_str!("../../../../app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/companion/CompanionPlatform.kt");
    let word = word.split("const val OPEN_COMPANION = ").nth(1).and_then(|rest| rest.lines().next()).expect("its word");
    let ours = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    assert!(ours.contains(&format!("String COMPANION = {word};")), "{word}");
    assert!(ours.contains("new Intent(COMPANION).setComponent(door.getComponent())"), "and by the launcher's door");
    let kotlin = include_str!("../../../../app/androidApp/src/main/kotlin/com/kaiharimoto/mastertool/AiWorkService.kt");
    let ours = include_str!("../apk/src/main/java/rs/neue/preview/DeskFollow.java");
    let channels = |text: &str, before: &str| -> Vec<String> {
        let named = text.split(before).skip(1).filter_map(|rest| rest.split_once(" = \"")?.1.split('"').next());
        let mut named: Vec<String> = named.map(str::to_string).collect();
        named.sort();
        named
    };
    assert_eq!(channels(ours, "String CHANNEL_"), channels(kotlin, "const val CHANNEL_"));
}

/// Nothing of the app runs after the person's yes to Android's prompt: what is unsaved is kept before it is asked for.
#[test]
fn an_update_is_handed_to_android_only_once_everything_is_kept() {
    let asks = include_str!("../src/asks.rs").split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(asks.matches("host.before_the_installer(); ask(app, what::INSTALL, &name, from);").count(), 1);
    assert_eq!(asks.matches("ask(app, what::INSTALL").count(), 1, "by no other way");
}

/// Android lets no app open a page over another, and says nothing of it: an update that came while the person was elsewhere, and the page
/// where updates are allowed, are opened as they come back.
#[test]
fn an_update_that_came_out_of_sight_is_handed_over_as_the_person_comes_back() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let java = java.split_whitespace().collect::<Vec<_>>().join(" ");
    let install = java.split_once("private void install(String name, File from) {").expect("it hands over").1;
    let install = install.split_once(" private void whenSeen(").expect("and has a way to wait").0;
    assert_eq!(install.matches("startActivity(").count(), 2, "its page to allow it, and the installer");
    assert_eq!(install.matches("whenSeen(() -> { try { startActivity(").count(), 2, "both once it is seen");
    for line in [
        "runOnUiThread(() -> { if (inSight) { opens.run(); } else { onceSeen = opens; } });",
        "super.onStart(); inSight = true;",
        "super.onStop(); inSight = false;",
        "Runnable waited = onceSeen; onceSeen = null; if (waited != null) { waited.run(); } }",
    ] {
        assert!(java.contains(line), "{line}");
    }
}

/// The text input beside the page takes no key until it is shown, and one that came before was lost; and one Android 16's input method
/// keeps while it is told something is lost too (B1431). So a keyboard's keys go past both to the app, which has them in one row with the
/// fingers and writes them itself; and no letter of a secret stands in the log.
#[test]
fn a_keyboards_letters_go_to_the_app_and_never_to_the_input_beside_it() {
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let java = words(include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java"));
    assert!(java.contains(
        "public void setOnKeyListener(View.OnKeyListener beside) { input = (InputConnection) beside; super.setOnKeyListener((view, code, event) -> \
         (event.getFlags() & KeyEvent.FLAG_SOFT_KEYBOARD) != 0 && input.onKey(view, code, event)); }"
    ));
    for line in [
        "public boolean onKeyPreIme(int code, KeyEvent event) { return goesStraight(code, event) || super.onKeyPreIme(code, event); }",
        "if (ITS_OWN.contains(code) || (event.getFlags() & KeyEvent.FLAG_SOFT_KEYBOARD) != 0) { return false; }",
        "ITS_OWN = Arrays.asList(KeyEvent.KEYCODE_BACK, KeyEvent.KEYCODE_LANGUAGE_SWITCH,",
        "return straight.remove(code) && onKeyUp(code, event);",
        "!straight.contains(code) && !aLetterIsAKey()) { return false; } boolean taken = onKeyDown(code, event);",
        "if (!LETTERS.contains(likely.getScript()) || MADE.contains(likely.getLanguage())) { return false; }",
    ] {
        assert!(java.contains(line), "{line}");
    }
    let shell = words(include_str!("../src/shell.rs"));
    let key = shell.split_once("fn key(&mut self, key: &Heard) {").expect("it hears keys").1;
    let key = key.split_once(" fn heard(").expect("each by its turn").0;
    assert!(key.contains("self.host.dispatch(Input::Typed(letter.encode_utf8(&mut [0; 4])))"));
    assert!(key.contains("match name.filter(|_| !hides)"), "a secret's letters are not said");
    // Android's glue tells of a moment's keys before its fingers: each waits for those before it.
    for line in [
        "waiting.waits(key.event_time(), heard);",
        "self.keys_before(&mut waiting, Some(time));",
        "while let Some(said) = said.pop_front_if(|said| said.after < time / 1_000_000) { self.wrote(&said); }",
        "let mut said = typing::take_said(); let app = self.app.clone(); let Ok(mut events) = app.input_events_iter()",
    ] {
        assert!(shell.contains(line), "{line}");
    }
    assert_eq!(shell.matches("self.key(").count(), 1, "by no other way");
    // And the two sides hear of each other by the app's own road alone, each word with the number of the telling it was made from.
    for theirs in
        ["set_text_input_state", "show_soft_input", "hide_soft_input", "set_ime_editor_info", "InputEvent::TextEvent"]
    {
        assert!(!shell.contains(theirs), "{theirs} goes by the library's");
    }
    let tells = java.split_once("private void tells(String text, String[] of) {").expect("it is told").1;
    let steps = [
        "setImeEditorInfoFields(",
        "telling = 0;",
        "input.setState(",
        "telling = Long",
        "setSoftKeyboardActive(true",
        "Rust.wrote(",
    ];
    let places: Vec<usize> = steps.iter().map(|step| tells.find(step).expect("a step")).collect();
    assert!(places.is_sorted(), "one after the other: {places:?}");
    let says = java.split_once("public void stateChanged(State now, boolean dismissed) {").expect("it says").1;
    assert!(
        says.starts_with(" if (telling != 0) { Rust.wrote(telling, now.text,") && !java.contains("super.stateChanged")
    );
}

/// Android 16 sends no key for Back: the activity asks for it beforehand, only while the app has something to close, and Rust is told
/// of the press by a way of its own. Kotlin's `MainActivity` has a callback for the same.
#[test]
fn back_is_asked_for_where_no_key_says_it() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let java = java.split_whitespace().collect::<Vec<_>>().join(" ");
    for line in [
        "getOnBackPressedDispatcher().addCallback(this, takesBack);",
        "new OnBackPressedCallback(false) { @Override public void handleOnBackPressed() { backPressed(); } };",
        "case BACK: takesBack.setEnabled(\"on\".equals(first)); break;",
        // The end of a press that began over the keyboard is none of the app's; and with nothing to close the activity is kept.
        "if (event.getAction() == KeyEvent.ACTION_DOWN) { backDown = true; return true; }",
        "boolean whole = backDown; backDown = false; if (whole && !event.isCanceled()) {",
        "if (wantsBack()) { backPressed(); } else { moveTaskToBack(true); }",
        "OnBackInvokedDispatcher.PRIORITY_DEFAULT, SystemOnBackInvokedCallbacks.moveTaskToBackCallback(this));",
    ] {
        assert_eq!(java.matches(line).count(), 1, "{line}");
    }
    let shell = shell();
    let at = |line: &str| shell.find(line).expect(line);
    // The key is Java's alone, or one press would close two things.
    assert!(!shell.contains("keys::BACK") && shell.matches("self.back();").count() == 1);
    // What was pressed closes something first, and only then is Java told whether there is more to close.
    assert!(
        at("for _ in 0..platform::BACK_PRESSED.swap(0, Ordering::SeqCst) { self.back(); }") < at("self.follow_back();")
    );
    assert_eq!(
        shell.matches("asks::ask(&self.app, what::BACK, if takes { \"on\" } else { \"off\" }, \"\");").count(),
        1
    );
}

/// The window is shown once the page is drawn on its surface: Android waits to be told, a second at most, and no longer shows the
/// surface black at every return.
#[test]
fn android_is_told_when_the_page_is_drawn() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let java = java.split_whitespace().collect::<Vec<_>>().join(" ");
    for line in [
        "waiting.add(finished); surfaceRedrawNeeded(holder);",
        "if (waiting.size() == 1) { main.postDelayed(late, 1000); }",
        "case DRAWN: drawn(); break;",
    ] {
        assert_eq!(java.matches(line).count(), 1, "{line}");
    }
    let shell = shell();
    let draw = shell.split("fn draw(&mut self) {").nth(1).expect("it draws");
    let at = |line: &str| draw.find(line).expect(line);
    // Said of a frame that was shown, by both pages, and on a device nobody watches as on the walk's.
    assert!(at("match gl.present(target) { Ok(()) => tells_drawn(&self.app),") < at("if !log::is_watched()"));
    assert_eq!(shell.matches("gl.present(target)?; tells_drawn(app);").count(), 1);
    assert!(
        shell
            .contains("if platform::REDRAW.swap(false, Ordering::SeqCst) { asks::ask(app, what::DRAWN, \"\", \"\"); }")
    );
}

/// AccessKit's Java class is the APK's own, found from inside a call of Java's. The one the crate carries does not load on Android 8 and
/// 9, where the app ended as soon as anything read the screen. A new version of the crate brings a new class: copied again, and this
/// with it.
#[test]
fn the_reader_of_the_screen_has_its_class_in_the_apk() {
    let manifest = include_str!("../Cargo.toml");
    assert!(manifest.contains("\naccesskit_android = \"0.10.0\"\n") && !manifest.contains("embedded-dex"));
    assert!(include_str!("../../../Cargo.lock").contains("name = \"accesskit_android\"\nversion = \"0.10.0\"\n"));
    let class = include_str!("../apk/src/main/java/dev/accesskit/android/Delegate.java");
    assert!(class.contains("package dev.accesskit.android;") && class.contains("public final class Delegate"));
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    assert_eq!(java.matches("Rust.reads(mSurfaceView);").count(), 1);
    let platform = include_str!("../src/platform.rs");
    assert_eq!(platform.matches("InjectingAdapter::new(").count(), 1);
    assert!(platform.contains("jni_str!(\"reads\")"));
}

/// Android's encoder gives up with an exception that says nothing: its name is no word for a person (B1245), and is in the log.
#[test]
fn an_encoder_that_stops_is_said_in_words() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/TakeVideo.java");
    let ends = java.split("public void run() {").nth(1).and_then(|rest| rest.split("Say.line(").next());
    assert!(ends.is_some_and(|ends| ends.contains("why = words(e);")));
    // Kotlin's own sentences, and nowhere the name of an error's class.
    let kotlin = include_str!(
        "../../../../app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/present/record/TakePaths.kt"
    );
    for said in [
        "\"The phone's encoder stopped. Render it again.\"",
        "\"Something went wrong while the video was made. Render it again.\"",
    ] {
        assert!(java.contains(said) && kotlin.contains(said), "{said}");
    }
    let takes = include_str!("../apk/src/main/java/rs/neue/preview/Takes.java");
    assert!(takes.contains("\"it gave no reason\"") && kotlin.contains("\"it gave no reason\""));
    let camera = include_str!("../apk/src/main/java/rs/neue/preview/TakeCamera.java");
    let microphone = include_str!("../apk/src/main/java/rs/neue/preview/TakeMicrophone.java");
    for java in [java, takes, camera, microphone] {
        assert!(!java.contains("getSimpleName()") && !java.contains("getClass().getName()"));
    }
}

/// However early a reader of the screen looks, it finds the page: the page is kept first, then its road put on the view, and only then is
/// Android told that what stands there changed. On Android 15 one that was quicker got a page with nothing in it.
#[test]
fn the_page_stands_before_a_reader_can_ask_for_it() {
    let reader = include_str!("../src/reader.rs");
    assert_eq!(reader.matches("platform::reads(").count(), 1);
    let tell = reader.split("pub fn tell(").nth(1).expect("it tells");
    let kept = tell.find(" = Some(page.clone());").expect("the page is kept");
    assert!(kept < tell.find("platform::reads(").expect("the road is put on"));
    let shell = shell();
    let follow = shell.split("fn follow_reader(&mut self) {").nth(1).expect("it follows");
    // Said of what asked before what has left is forgotten, and told with no frame waited for.
    assert!(follow.find("first_asked()").expect("said") < follow.find("self.reader.follow()").expect("followed"));
    assert!(follow.contains("self.host.tells(listens); // Not after a frame"));
    // Nor for one where the window came later than the reader: TalkBack lost its place as the page came after the first frame.
    let first = shell.find("if self.reader.waits() { self.tell_page(); }").expect("the first page is told");
    assert!(first < shell.find("if self.owed && self.target.is_some() { self.draw(); }").expect("it draws"));
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let road = java.split("public void reads() {").nth(1).expect("the road");
    let at = |line: &str| road.find(line).expect(line);
    assert!(at("Rust.reads(mSurfaceView);") < at("page.post(() -> {"));
    assert!(at("page.post(() -> {") < at("notifySubtreeAccessibilityStateChanged(page, page,"));
}

/// Android may end the app once `onStop` returns, and one swiped away at once it does: what the app keeps as it goes out of sight is
/// waited for in there, whichever turn of the app's thread hears of the stop (B1435).
#[test]
fn android_waits_until_all_is_kept() {
    let source = include_str!("../src/shell.rs");
    assert_eq!(
        source.matches(".poll_events(").count(),
        1,
        "a turn that hears the system by itself says of no stop that it is done with"
    );
    let shell = shell();
    let listens =
        shell.split("fn listens(").nth(1).expect("it listens").split("STOPS.one_more();").next().expect("and says so");
    let at = |line: &str| listens.find(line).unwrap_or_else(|| panic!("{line}"));
    assert!(
        at("matches!(event, PollEvent::Main(MainEvent::Stop));") < at("hears(event);")
            && at("hears(event);") < at("if stops {")
    );
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let stop =
        java.split("protected void onStop() {").nth(1).expect("it stops").split("\n    }\n").next().expect("its end");
    let at = |line: &str| stop.find(line).unwrap_or_else(|| panic!("{line}"));
    assert!(at("long before = Rust.stops();") < at("super.onStop();"));
    assert!(stop.ends_with(" Rust.kept(before);"), "nothing is left to do after it");
    assert_eq!(
        stop.matches("Rust.kept(").count(),
        1,
        "before the stop is handed on it would wait for nothing, to the end"
    );
    let platform = include_str!("../src/platform.rs");
    assert!(platform.contains("STOPS.follows(u64::try_from(before).unwrap_or(0), LONGEST)"), "and it does wait");
}

/// Where no voice will start Android tells of it from inside the voice's constructor: heard there and then, the dead one was kept, and
/// from the second answer on talk mode waited for a reading nobody did (B1637).
#[test]
fn a_voice_that_does_not_start_is_heard_of_once_it_is_kept() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/Hearing.java");
    let made = java.split("voice = new TextToSpeech(").nth(1).and_then(|rest| rest.split(");\n").next());
    assert_eq!(made, Some("activity.getApplicationContext(), status -> later.post(() -> ready(status))"));
    assert_eq!(java.matches("new TextToSpeech(").count(), 1);
    let ready = java.split("private void ready(int status) {").nth(1).expect("it hears");
    let at = |line: &str| ready.find(line).expect(line);
    assert!(at("if (!voiceReady) {") < at("voice = null;") && at("voice = null;") < at("doneWaiting();"));
}

/// A recogniser on the device that lacks the person's language is followed by the phone's ordinary one: once, never by itself, and
/// not for a listening that was let go of or stopped (B1647).
#[test]
fn a_recogniser_without_the_language_is_followed_by_the_ordinary_one() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/Hearing.java");
    let part = |from: &str, to: &str| java.split(from).nth(1).and_then(|rest| rest.split(to).next()).expect(from);
    let error = part("public void onError(int error) {", "@Override");
    for of in [
        "own && (",
        "ERROR_LANGUAGE_NOT_SUPPORTED",
        "ERROR_LANGUAGE_UNAVAILABLE",
        "later.post(() -> instead(number, error))",
    ] {
        assert!(error.contains(of), "{of}");
    }
    let instead = part("private void instead(long number, int error) {", "private Intent intent() {");
    let at = |line: &str| instead.find(line).expect(line);
    assert!(at("if (number != current) {") < at("ordinary = there(activity);"));
    assert!(
        at("if (stopped || !ordinary) {") < at("tell(number, ERROR, error")
            && at("tell(number, ERROR, error") < at("begin();")
    );
    // The ordinary one is never counted as the device's own, so its want of a language is said and begins nothing.
    assert!(
        part("private void begin() {", "private Intent")
            .contains("SDK_INT >= 31 && !ordinary && SpeechRecognizer.isOnDevice")
    );
    // And which of the two listens is told, for the page says more of the ordinary one.
    assert!(part("private void begin() {", "private Intent").contains("tell(number, LISTENS, own ? 1 : 0, \"\");"));
    assert!(part("void stop(String number) {", "void letGo").contains("stopped = true;"));
    assert!(part("void listen(String first, String second) {", "void allowed").contains("stopped = false;"));
}

/// What another app lets go of over the page is never a file that this one lends: what it lends to Files and to the share sheet is for
/// them, and a drop that names one is no picture.
#[test]
fn nothing_of_ours_is_taken_from_another_apps_hand() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let part = |from: &str, to: &str| java.split(from).nth(1).and_then(|rest| rest.split(to).next()).expect(from);
    let drop = part("private boolean dragged(DragEvent event) {", "private boolean ours(");
    let at = |line: &str| drop.find(line).expect(line);
    assert!(
        at("if (ours(clip)) {") < at("Rust.answered(DROPPED, NOT_FOUND")
            && at("} else {") < at("brought(clip, DROPPED);")
    );
    assert_eq!(drop.matches("brought(").count(), 1);
    let ours = part("private boolean ours(ClipData clip) {", "private boolean brought(");
    assert!(ours.contains("lender.substring(lender.lastIndexOf('@') + 1).startsWith(getPackageName() + \".\")"));
    // Nor is another app's word for where it lies the way to a file here: only what a lender hands over is read.
    let read = part("private boolean brought(ClipData clip, int what) {", "Rust.answered(what, NOT_FOUND");
    let (scheme, bytes) =
        (read.find("if (what == DROPPED && !\"content\".equals(uri.getScheme())) {"), read.find("bytes(uri, "));
    assert!(scheme.is_some() && scheme < bytes);
    // Every lender of this app is named after it.
    let manifest = include_str!("../apk/src/main/AndroidManifest.xml");
    for named in manifest.split("android:authorities=\"").skip(1) {
        assert!(named.starts_with("${applicationId}."), "{}", named.lines().next().unwrap_or_default());
    }
}

/// A browser lets go of a picture's address alone (B1672): it is fetched by the door a page of the web is, off the thread that draws,
/// where no picture was carried itself, nothing of ours was named, and the grant of the drop went back.
#[test]
fn a_picture_dropped_by_its_address_is_fetched_by_the_guarded_door() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let part = |from: &str, to: &str| java.split(from).nth(1).and_then(|rest| rest.split(to).next()).expect(from);
    let drop = part("private boolean dragged(DragEvent event) {", "private boolean ours(");
    let at = |line: &str| drop.find(line).expect(line);
    for kind in ["image/*", "text/html", "text/uri-list", "text/plain"] {
        assert_eq!(drop.matches(&format!("carried.hasMimeType(\"{kind}\")")).count(), 1, "{kind}");
    }
    assert!(
        at("off(() -> {") < at("} else {")
            && at("} else {") < at("linked = !brought(clip, DROPPED);")
            && at("grant.release();") < at("linked(clip);")
    );
    assert!(part("private void linked(ClipData clip) {", "\n    }\n").contains("= readable("));
    assert_eq!(java.matches("Rust.fetched(").count(), 1);
    let fetch = include_str!("../src/fetch.rs").split_whitespace().collect::<Vec<_>>().join(" ");
    let door =
        fetch.split("pub fn dropped(address: &str)").nth(1).and_then(|rest| rest.split(" } /// ").next()).expect("it");
    assert!(door.contains("web::picture(&mut asks, address)") && door.contains("picture_request(Place::Page, at)"));
    assert!(!door.contains("{address}"), "the log never holds it");
}

/// Whatever file a person gives, one the device has no memory for is said to be too large, and does not end the app: a photo too (B1638).
#[test]
fn what_the_device_has_no_memory_for_is_said() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    // Every place that reads one whole, but the reader they share, which hands it on.
    let readers: Vec<&str> = java
        .split("\n    private ")
        .filter(|body| body.contains("Whole.read(") || body.contains(" bytes(uri, ") || body.contains(" bytes(Uri."))
        .filter(|body| !body.starts_with("byte[] bytes("))
        .collect();
    assert_eq!(readers.len(), 6, "{readers:#?}");
    for body in readers {
        let body = body.split("\n    }\n").next().unwrap_or(body);
        assert!(body.contains("OutOfMemoryError e) {"), "{body}");
    }
    // And a photo is gone from the app's folder however it went.
    let photo = java.split("private void photographed(").nth(1).and_then(|rest| rest.split("\n    }\n").next());
    let last = photo.and_then(|photo| photo.split("} finally {").nth(1)).expect("it ends one way");
    assert!(last.contains("file.exists() && !file.delete()"));
}

/// The four words the screen is asked by are read in the order they are said, and "stays on" is two of them (B1490 added the pace).
#[test]
fn the_screens_words_are_read_in_the_order_they_are_said() {
    let one_line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let said = one_line(include_str!("../src/handed.rs"));
    assert!(said.contains(r#"format!("{} {bars} {pace} {on}", self.way.key())"#));
    assert!(said.contains(r#"let pace = if self.calm { "calm" } else { "quick" };"#));
    let shell = shell();
    let screen =
        shell.split("let screen = Screen {").nth(1).and_then(|rest| rest.split("};").next()).expect("it is asked");
    assert!(screen.contains("calm: self.host.is_calm(),"), "{screen}");
    let java = one_line(include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java"));
    for line in [
        r#"String[] words = asked.split(" ", 4);"#,
        "turn(words[0]);",
        r#"boolean paper = "paper".equals(words[1]);"#,
        r#"window.preferredRefreshRate = "calm".equals(words[2]) ? 60f : 0f;"#,
        r#"staysOn = "stays on".equals(words[3]);"#,
    ] {
        assert_eq!(java.matches(line).count(), 1, "{line}");
    }
}

/// The app's triangle is a mouse's pointer on a tablet as on the desk (B1489): asked for once a mouse has been there, its picture handed
/// over as the bytes `neue_pages::cursor` makes, red first, and put together by Java alpha first.
#[test]
fn a_mouse_on_a_tablet_wears_the_apps_triangle() {
    let shell = shell();
    let mouse = shell.split("fn mouse(&mut self,").nth(1).expect("it hears a mouse");
    let mouse = mouse.split(" fn ").next().expect("its end");
    assert!(mouse.contains("if self.pointer.is_none() { self.follow_pointer(); }"));
    assert!(
        shell.contains("if self.pointer.is_some() { self.follow_pointer(); }"),
        "and as the page or its look changes"
    );
    assert!(shell.contains(r#"platform::give(&self.app, what::POINTER, (&format!("{side} {tip}"), ""), &pixels)"#));
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let java = java.split_whitespace().collect::<Vec<_>>().join(" ");
    for line in [
        "if (what == POINTER) { runOnUiThread(() -> points(name, bytes)); return; }",
        "int side = Integer.parseInt(words[0]); int tip = Integer.parseInt(words[1]);",
        "argb[i] = (rgba[4 * i + 3] & 0xff) << 24 | (rgba[4 * i] & 0xff) << 16 | (rgba[4 * i + 1] & 0xff) << 8 | (rgba[4 * i + 2] & 0xff);",
        "getWindow().getDecorView().setPointerIcon(icon);",
    ] {
        assert_eq!(java.matches(line).count(), 1, "{line}");
    }
}

/// Every thread that asks Java something is attached by the one call that gives it its own name there: in a crash's report and in what the
/// app is at, "the diagnostic log" and never "Thread-6".
#[test]
fn a_thread_of_ours_keeps_its_name_in_java() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut attaches = Vec::new();
    for file in std::fs::read_dir(src).expect("listed") {
        let path = file.expect("a file").path();
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        attaches.extend(text.lines().filter(|line| line.contains(".attach_current_thread")).map(str::to_owned));
    }
    let [only] = &attaches[..] else { panic!("one call for all: {attaches:#?}") };
    assert!(only.contains("attach_current_thread_with_config(named,"), "{only}");
}
