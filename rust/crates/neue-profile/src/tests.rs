//! The wall, tested for all three systems on whichever one this runs on, and on real folders of the one it is.
//!
//! Nothing here opens the real environment's folder: every `Env` that reaches the file system is written by hand
//! round a temporary folder, and `DataRoot::open_in` refuses any other in a test build
//! (`a_test_can_open_only_a_scratch_folder`).

use super::*;
use std::fs;
use tempfile::TempDir;

fn text(value: &str) -> Var {
    Var::Text(value.to_string())
}

/// What is asked of a folder.
type Asked = fn(&DataRoot) -> Result<(), Refusal>;

fn windows() -> Env {
    Env {
        os: Os::Windows,
        home: text("C:\\Users\\someone"),
        appdata: text("C:\\Users\\someone\\AppData\\Roaming"),
        local_appdata: text("C:\\Users\\someone\\AppData\\Local"),
        xdg_data_home: Var::Unset,
        xdg_config_home: Var::Unset,
        chosen: Var::Unset,
        working: text("C:\\Program Files\\Neue Rs Preview"),
        other_homes: Vec::new(),
    }
}

fn mac() -> Env {
    Env {
        os: Os::Mac,
        home: text("/Users/someone"),
        appdata: Var::Unset,
        local_appdata: Var::Unset,
        xdg_data_home: Var::Unset,
        xdg_config_home: Var::Unset,
        chosen: Var::Unset,
        working: text("/"),
        other_homes: Vec::new(),
    }
}

fn linux() -> Env {
    Env { os: Os::Linux, home: text("/home/someone"), working: text("/home/someone"), ..mac() }
}

fn choosing(env: &Env, folder: &str) -> Env {
    Env { chosen: text(folder), ..env.clone() }
}

fn roots(env: &Env) -> Vec<String> {
    production_roots(env).expect("the folders can be known").iter().map(Lexical::text).collect()
}

/// Every environment the table tests walk: the plain ones, and each odd value Kotlin takes as it is.
fn environments() -> Vec<Env> {
    vec![
        windows(),
        Env { appdata: text("D:\\Roam"), ..windows() },
        Env { appdata: Var::Unset, ..windows() },
        Env { appdata: text(""), working: text("E:\\work"), ..windows() },
        Env { appdata: text("rel\\data"), working: text("E:\\work"), ..windows() },
        Env { appdata: text("\\rooted"), working: text("E:\\work"), ..windows() },
        Env { local_appdata: text("D:\\Local"), ..windows() },
        mac(),
        linux(),
        Env { xdg_data_home: text("/data/xdg"), ..linux() },
        Env { xdg_data_home: text(""), ..linux() },
        Env { xdg_data_home: text("rel/x"), working: text("/work"), ..linux() },
        Env { xdg_config_home: text("/cfg"), ..linux() },
        Env { xdg_config_home: text("cfg"), working: text("/work"), ..linux() },
    ]
}

#[test]
fn the_default_folder_is_the_previews_own() {
    for (env, expected) in [
        (windows(), "C:\\Users\\someone\\AppData\\Local\\NeueRsPreview"),
        (Env { local_appdata: text("D:\\Local"), ..windows() }, "D:\\Local\\NeueRsPreview"),
        (mac(), "/Users/someone/Library/Application Support/NeueRsPreview"),
        (linux(), "/home/someone/.local/share/neue-rs-preview"),
        (Env { xdg_data_home: text("/data/xdg"), ..linux() }, "/data/xdg/neue-rs-preview"),
        // The XDG rule, which Kotlin does not follow: a value that is not absolute is ignored.
        (
            Env { xdg_data_home: text("rel/x"), working: text("/work"), ..linux() },
            "/home/someone/.local/share/neue-rs-preview",
        ),
        (Env { xdg_data_home: text(""), ..linux() }, "/home/someone/.local/share/neue-rs-preview"),
    ] {
        assert_eq!(plan(&env).map(|path| path.text()), Ok(expected.to_string()), "{env:?}");
    }
}

#[test]
fn kotlins_folders_are_computed_kotlins_way() {
    // What `Platform.dataDir` gives for each environment, worked out by hand from its three lines (which
    // `tests/kotlin_pins.rs` holds to the Kotlin source).
    for (env, data) in [
        (windows(), "C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool"),
        (Env { appdata: text("D:\\Roam"), ..windows() }, "D:\\Roam\\NeueMasterTool"),
        (Env { appdata: Var::Unset, ..windows() }, "C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool"),
        // `File("", "NeueMasterTool")` is `\NeueMasterTool`: the root of the working directory's drive.
        (Env { appdata: text(""), working: text("E:\\work"), ..windows() }, "E:\\NeueMasterTool"),
        (Env { appdata: text("\\rooted"), working: text("E:\\work"), ..windows() }, "E:\\rooted\\NeueMasterTool"),
        (
            Env { appdata: text("rel\\data"), working: text("E:\\work"), ..windows() },
            "E:\\work\\rel\\data\\NeueMasterTool",
        ),
        (
            Env { appdata: text("rel/data"), working: text("E:\\work"), ..windows() },
            "E:\\work\\rel\\data\\NeueMasterTool",
        ),
        (mac(), "/Users/someone/Library/Application Support/NeueMasterTool"),
        (linux(), "/home/someone/.local/share/neue-master-tool"),
        (Env { xdg_data_home: text("/data/xdg"), ..linux() }, "/data/xdg/neue-master-tool"),
        // Kotlin takes a blank variable as it is: `File("", "neue-master-tool")` is `/neue-master-tool`.
        (Env { xdg_data_home: text(""), ..linux() }, "/neue-master-tool"),
        (Env { xdg_data_home: text("rel/x"), working: text("/work"), ..linux() }, "/work/rel/x/neue-master-tool"),
    ] {
        let all = roots(&env);
        assert!(all.contains(&data.to_string()), "{env:?}: {data} is not among {all:?}");
    }
    // Whatever the variables say, the folder under the home folder is kept too: the JVM's `user.home` is the
    // user's record, not a variable, so a changed variable does not move where Kotlin really writes.
    assert!(
        roots(&Env { appdata: text("D:\\Roam"), ..windows() })
            .contains(&"C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool".to_string())
    );
    assert!(
        roots(&Env { xdg_data_home: text("/data/xdg"), ..linux() })
            .contains(&"/home/someone/.local/share/neue-master-tool".to_string())
    );
}

#[test]
fn where_kotlin_registers_itself_and_the_studio_keeps_its_store_are_kotlins_too() {
    for (env, folder) in [
        (windows(), "C:\\Users\\someone\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup"),
        (Env { appdata: text("D:\\Roam"), ..windows() }, "D:\\Roam\\Microsoft\\Windows\\Start Menu\\Programs\\Startup"),
        // `APPDATA.orEmpty()`: unset, the keeper's entry is at the root of the working directory's drive.
        (
            Env { appdata: Var::Unset, working: text("E:\\work"), ..windows() },
            "E:\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
        ),
        (windows(), "C:\\Users\\someone\\AppData\\Local\\NeueMasterTool"),
        (windows(), "C:\\Users\\someone\\.cache\\mastertool-studio"),
        (mac(), "/Users/someone/Library/LaunchAgents"),
        (mac(), "/Users/someone/.cache/mastertool-studio"),
        (linux(), "/home/someone/.config/autostart"),
        (Env { xdg_config_home: text("/cfg"), ..linux() }, "/cfg/autostart"),
        (Env { xdg_config_home: text("cfg"), working: text("/work"), ..linux() }, "/work/cfg/autostart"),
        (linux(), "/home/someone/.cache/mastertool-studio"),
    ] {
        let all = roots(&env);
        assert!(all.contains(&folder.to_string()), "{env:?}: {folder} is not among {all:?}");
    }
}

#[test]
fn a_chosen_folder_is_taken_when_it_is_nobodys() {
    for (env, chosen, expected) in [
        (linux(), "/srv/neue-preview", "/srv/neue-preview"),
        (linux(), "/home/someone/.local/share/somewhere-else/", "/home/someone/.local/share/somewhere-else"),
        (
            linux(),
            "/home/someone/kai-master-tool/rust/target/preview-data",
            "/home/someone/kai-master-tool/rust/target/preview-data",
        ),
        (mac(), "/Volumes/Work/Neue Preview", "/Volumes/Work/Neue Preview"),
        (windows(), "D:\\preview", "D:\\preview"),
        (windows(), "d:/preview/data", "d:\\preview\\data"),
        (windows(), "\\\\?\\D:\\preview", "D:\\preview"),
        (
            windows(),
            "C:\\Users\\someone\\AppData\\Roaming\\NeueRsPreview",
            "C:\\Users\\someone\\AppData\\Roaming\\NeueRsPreview",
        ),
    ] {
        assert_eq!(plan(&choosing(&env, chosen)).map(|path| path.text()), Ok(expected.to_string()), "{chosen}");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    Name,
    Within,
    Holds,
    Malformed,
    Unknown,
}

fn why(refusal: &Refusal) -> Option<Why> {
    match refusal {
        Refusal::ProductionName { .. } => Some(Why::Name),
        Refusal::ProductionRoot { relation: Relation::Within, .. } => Some(Why::Within),
        Refusal::ProductionRoot { relation: Relation::Holds, .. } => Some(Why::Holds),
        Refusal::Malformed { .. } => Some(Why::Malformed),
        Refusal::Unknown { .. } => Some(Why::Unknown),
        _ => None,
    }
}

#[test]
fn kotlins_folders_are_refused_however_they_are_written() {
    let cases: Vec<(Env, &str, Why)> = vec![
        // Windows: the data folder, in every spelling Windows reads as it.
        (windows(), "C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool", Why::Name),
        (windows(), "c:\\users\\KAI\\appdata\\roaming\\neuemastertool", Why::Name),
        (windows(), "C:/Users/someone/AppData/Roaming/NeueMasterTool/", Why::Name),
        (windows(), "\\\\?\\C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool", Why::Name),
        (windows(), "C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool\\ai\\decks", Why::Name),
        (windows(), "C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool.", Why::Malformed),
        (windows(), "C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool ", Why::Malformed),
        (windows(), "C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool::$DATA", Why::Malformed),
        (windows(), "C:\\Users\\someone\\AppData\\Roaming\\x\\..\\NeueMasterTool", Why::Malformed),
        (windows(), "\\\\localhost\\C$\\Users\\someone\\AppData\\Roaming\\NeueMasterTool", Why::Malformed),
        (windows(), "\\\\?\\UNC\\localhost\\C$\\Users\\someone\\AppData\\Roaming", Why::Malformed),
        // Windows: folders that hold it.
        (windows(), "C:\\Users\\someone\\AppData\\Roaming", Why::Holds),
        (windows(), "c:\\USERS\\someone\\appdata", Why::Holds),
        (windows(), "C:\\Users\\someone", Why::Holds),
        (windows(), "C:\\", Why::Holds),
        (Env { appdata: text("D:\\Roam"), ..windows() }, "D:\\Roam", Why::Holds),
        (Env { appdata: text("D:\\Roam"), ..windows() }, "D:\\", Why::Holds),
        (Env { appdata: text(""), working: text("E:\\work"), ..windows() }, "E:\\", Why::Holds),
        (Env { appdata: text("rel"), working: text("E:\\work"), ..windows() }, "E:\\work\\rel", Why::Holds),
        (Env { appdata: text("rel"), working: text("E:\\work"), ..windows() }, "E:\\work", Why::Holds),
        // Windows: where the app registers itself, the installer's folder, the studio's store, and copies.
        (
            windows(),
            "C:\\Users\\someone\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
            Why::Within,
        ),
        (
            windows(),
            "C:\\Users\\someone\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\x",
            Why::Within,
        ),
        (windows(), "C:\\Users\\someone\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu", Why::Holds),
        (windows(), "C:\\Users\\someone\\AppData\\Local\\NeueMasterTool\\app", Why::Name),
        (windows(), "C:\\Users\\someone\\AppData\\Local", Why::Holds),
        (windows(), "C:\\Users\\someone\\.cache\\mastertool-studio", Why::Name),
        (windows(), "C:\\Users\\someone\\.cache", Why::Holds),
        (windows(), "D:\\Backups\\NeueMasterTool-2026-12\\data", Why::Name),
        (windows(), "D:\\Dropbox\\NeueMasterTool\\blobs", Why::Name),
        (windows(), "C:\\Program Files\\NeueMasterTool", Why::Name),
        // A Mac.
        (mac(), "/Users/someone/Library/Application Support/NeueMasterTool", Why::Name),
        (mac(), "/users/KAI/library/application support/neuemastertool", Why::Name),
        (mac(), "/Users/someone/Library/Application Support/NeueMasterTool/ai", Why::Name),
        (mac(), "/Users/someone/Library/Application Support", Why::Holds),
        (mac(), "/Users/someone/Library", Why::Holds),
        (mac(), "/Users/someone", Why::Holds),
        (mac(), "/", Why::Holds),
        (mac(), "/Users/someone/Library/LaunchAgents", Why::Within),
        (mac(), "/Users/someone/Library/LaunchAgents/x", Why::Within),
        (mac(), "/Users/someone/Library/Containers/com.kaiharimoto.neue/Data", Why::Name),
        (mac(), "/Users/someone/Library/Caches/com.kaiharimoto.neue", Why::Name),
        (mac(), "/Applications/NeueMasterTool.app/Contents", Why::Name),
        (mac(), "/Users/someone/.cache/mastertool-studio/card-art", Why::Name),
        (mac(), "/Volumes/Backup/neuemastertool copy", Why::Name),
        // Linux.
        (linux(), "/home/someone/.local/share/neue-master-tool", Why::Name),
        (linux(), "/home/someone/.local/share/neue-master-tool/ai/decks", Why::Name),
        (linux(), "//home/someone/.local//share/neue-master-tool/", Why::Name),
        (linux(), "/home/someone/.local/share/x/../neue-master-tool", Why::Malformed),
        (linux(), "/home/someone/.local/share", Why::Holds),
        (linux(), "/home/someone/.local", Why::Holds),
        (linux(), "/home/someone", Why::Holds),
        (linux(), "/home", Why::Holds),
        (linux(), "/", Why::Holds),
        (linux(), "/home/someone/.config/autostart", Why::Within),
        (linux(), "/home/someone/.config/autostart/x", Why::Within),
        (linux(), "/home/someone/.config", Why::Holds),
        (linux(), "/home/someone/.cache/mastertool-studio", Why::Name),
        (linux(), "/home/someone/.cache", Why::Holds),
        (linux(), "/opt/neue-master-tool/lib", Why::Name),
        (linux(), "/mnt/backup/NEUE-MASTER-TOOL.bak/x", Why::Name),
        (linux(), "/data/user/0/com.kaiharimoto.mastertool/files", Why::Name),
        // The folder Kotlin's own tests delete whole before each run.
        (linux(), "/home/someone/kai-master-tool/app/neue/build/test-home/data", Why::Name),
        (linux(), "/home/someone/kai-master-tool/app/neue/build/test-home", Why::Name),
        // Linux, with the variables Kotlin takes as they are.
        (Env { xdg_data_home: text("/data/xdg"), ..linux() }, "/data/xdg", Why::Holds),
        (Env { xdg_data_home: text("/data/xdg"), ..linux() }, "/data", Why::Holds),
        (Env { xdg_data_home: text("/data/xdg"), ..linux() }, "/home/someone/.local/share", Why::Holds),
        (Env { xdg_data_home: text("rel/x"), working: text("/work"), ..linux() }, "/work/rel/x", Why::Holds),
        (Env { xdg_data_home: text("rel/x"), working: text("/work"), ..linux() }, "/work", Why::Holds),
        (Env { xdg_config_home: text("/cfg"), ..linux() }, "/cfg/autostart/x", Why::Within),
        (Env { xdg_config_home: text("/cfg"), ..linux() }, "/cfg", Why::Holds),
        // Not a folder that can be named at all.
        (linux(), "relative/folder", Why::Malformed),
        (linux(), "~/preview", Why::Malformed),
        (linux(), "", Why::Malformed),
        (windows(), "preview", Why::Malformed),
        (windows(), "C:preview", Why::Malformed),
        (windows(), "\\preview", Why::Malformed),
        (windows(), "\\\\server\\share\\preview", Why::Malformed),
        (windows(), "C:\\preview\\NUL", Why::Malformed),
    ];
    assert!(cases.len() >= 70, "the table lost cases: {}", cases.len());
    for (env, chosen, expected) in cases {
        match plan(&choosing(&env, chosen)) {
            Ok(path) => panic!("{chosen:?} was taken as {}", path.text()),
            Err(refusal) => assert_eq!(why(&refusal), Some(expected), "{chosen:?}: {refusal}"),
        }
    }
}

#[test]
fn every_folder_of_kotlins_and_everything_above_and_inside_is_refused() {
    let mut tried = 0;
    for env in environments() {
        for root in production_roots(&env).expect("the folders can be known") {
            let mut candidates = vec![root.clone(), root.child("x"), root.child("ai").child("decks")];
            let mut above = root.parent();
            while let Some(folder) = above {
                above = folder.parent();
                candidates.push(folder);
            }
            for candidate in candidates {
                tried += 1;
                let chosen = choosing(&env, &candidate.text());
                assert!(
                    plan(&chosen).is_err(),
                    "{:?} was taken, though Kotlin uses {:?} ({env:?})",
                    candidate.text(),
                    root.text()
                );
            }
        }
    }
    assert!(tried >= 400, "too few folders were tried: {tried}");
}

#[test]
fn the_default_is_never_near_kotlins() {
    let mut checked = 0;
    for env in environments() {
        let planned = plan(&env).unwrap_or_else(|refusal| panic!("{env:?}: {refusal}"));
        let last = planned.parts().last().expect("a named folder").clone();
        assert!(last == FOLDER || last == FOLDER_LINUX, "{last}");
        for root in production_roots(&env).expect("the folders can be known") {
            assert!(!planned.is_within(&root), "{} is in {}", planned.text(), root.text());
            assert!(!root.is_within(&planned), "{} holds {}", planned.text(), root.text());
            checked += 1;
        }
        for part in planned.parts() {
            assert_eq!(production_name(part), None, "{}", planned.text());
        }
    }
    assert!(checked >= 50, "{checked}");
}

/// B1601: a school's or a company's folder on a share, and a mapped drive, whose real path is the second of these.
#[test]
fn a_folder_on_a_network_drive_is_refused_in_words_of_its_own() {
    for path in ["\\\\server\\people\\someone\\Roaming", "\\\\?\\UNC\\server\\people\\someone"] {
        let refused = Lexical::read(Os::Windows, path).expect_err("a share").to_string();
        assert_eq!(
            refused,
            format!("Neue cannot keep its data on a network drive yet. Nothing was changed. Its folder: {path}")
        );
    }
    let device = Lexical::read(Os::Windows, "\\\\.\\pipe\\x").expect_err("a device").to_string();
    assert!(device.ends_with("it is a device path"), "{device}");
}

#[test]
fn not_knowing_is_a_refusal() {
    let cases: Vec<(&str, Env)> = vec![
        ("no home", Env { home: Var::Unset, ..linux() }),
        ("no home, a folder chosen", Env { home: Var::Unset, chosen: text("/srv/preview"), ..linux() }),
        ("home is not text", Env { home: Var::Unreadable, ..mac() }),
        ("home is relative", Env { home: text("someone"), ..linux() }),
        ("home is blank", Env { home: text(""), ..linux() }),
        ("home is relative on Windows", Env { home: text("Users\\someone"), ..windows() }),
        ("home has ..", Env { home: text("/home/x/../someone"), ..linux() }),
        ("APPDATA is not text", Env { appdata: Var::Unreadable, ..windows() }),
        ("APPDATA is a share", Env { appdata: text("\\\\server\\profiles\\someone\\Roaming"), ..windows() }),
        (
            "APPDATA is relative and the working directory unknown",
            Env { appdata: text("rel"), working: Var::Unset, ..windows() },
        ),
        ("APPDATA is relative to a drive", Env { appdata: text("D:rel"), ..windows() }),
        ("APPDATA has ..", Env { appdata: text("C:\\Users\\someone\\..\\x"), ..windows() }),
        ("LOCALAPPDATA is not text", Env { local_appdata: Var::Unreadable, ..windows() }),
        ("LOCALAPPDATA is unset and nothing is chosen", Env { local_appdata: Var::Unset, ..windows() }),
        ("XDG_DATA_HOME is not text", Env { xdg_data_home: Var::Unreadable, ..linux() }),
        (
            "XDG_DATA_HOME is relative and the working directory unknown",
            Env { xdg_data_home: text("rel"), working: Var::Unset, ..linux() },
        ),
        (
            "XDG_DATA_HOME is relative and the working directory is not text",
            Env { xdg_data_home: text("rel"), working: Var::Unreadable, ..linux() },
        ),
        ("XDG_DATA_HOME has ..", Env { xdg_data_home: text("/data/../x"), ..linux() }),
        ("XDG_CONFIG_HOME is not text", Env { xdg_config_home: Var::Unreadable, ..linux() }),
        ("the chosen folder is not text", Env { chosen: Var::Unreadable, ..linux() }),
    ];
    for (what, env) in cases {
        match plan(&env) {
            Ok(path) => panic!("{what}: {} was taken", path.text()),
            Err(refusal) => assert_eq!(why(&refusal), Some(Why::Unknown), "{what}: {refusal}"),
        }
    }
}

#[test]
fn the_kotlin_apps_names_are_known_and_the_previews_are_not_among_them() {
    for name in [
        "NeueMasterTool",
        "neuemastertool",
        "NEUEMASTERTOOL",
        "NeueMasterTool.app",
        "NeueMasterTool-backup",
        "old NeueMasterTool",
        "neue-master-tool",
        "Neue-Master-Tool.desktop",
        "com.kaiharimoto.neue",
        "com.kaiharimoto.mastertool",
        "COM.KAIHARIMOTO.NEUE.login.plist",
        "mastertool-studio",
    ] {
        assert!(production_name(name).is_some(), "{name}");
    }
    for name in [
        FOLDER,
        FOLDER_LINUX,
        MARKER,
        "kai-master-tool",
        "Neue",
        "neue",
        "master-tool",
        "NeueRs",
        "com.kaiharimoto",
        "studio",
        "",
    ] {
        assert_eq!(production_name(name), None, "{name}");
    }
    for file in [
        "neue.lock",
        "NEUE.LOCK",
        "kai_master_tool.db",
        "kai_master_tool.db-wal",
        "kai_master_tool.db-journal",
        "Kai_Master_Tool.db-shm",
        "neue-kai_master_tool.db",
    ] {
        assert!(fingerprint(file), "{file}");
    }
    for file in [MARKER, "neue-rs-preview.db", "neue.lock.bak", "decks", "preview.lock", "master_tool.db", ""] {
        assert!(!fingerprint(file), "{file}");
    }
}

#[test]
fn a_refusal_says_which_folder_and_why() {
    let refusal =
        plan(&choosing(&linux(), "/home/someone/.local/share/neue-master-tool")).expect_err("Kotlin's folder");
    let words = refusal.to_string();
    assert!(words.contains("/home/someone/.local/share/neue-master-tool") && words.contains("Kotlin app"), "{words}");
    let refusal = plan(&choosing(&linux(), "/home/someone/.config/autostart/x")).expect_err("inside Kotlin's folder");
    assert!(refusal.to_string().contains("/home/someone/.config/autostart"), "{refusal}");
    let refusal = plan(&Env { home: Var::Unset, ..linux() }).expect_err("no home");
    assert!(refusal.to_string().contains("HOME"), "{refusal}");
}

// ---- On real folders, of this system ----

/// A temporary folder by its real name: a Mac's is behind a link, and a Windows runner's is written in short names.
fn scratch() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let real = fs::canonicalize(dir.path()).expect("its real path");
    // Windows gives the real path in its `\\?\` form, which the reader folds to the plain one.
    let plain =
        Lexical::read(Os::host().expect("a desktop system"), real.to_str().expect("text")).expect("a plain path");
    (dir, PathBuf::from(plain.text()))
}

/// An environment of this system whose every folder is under `base`, with `chosen` as the preview's folder.
fn here(base: &Path, chosen: &Path) -> Env {
    let folder = |parts: &[&str]| {
        let path = parts.iter().fold(base.join("home"), |path, part| path.join(part));
        fs::create_dir_all(&path).expect("made");
        text(path.to_str().expect("text"))
    };
    let os = Os::host().expect("a desktop system");
    Env {
        os,
        home: folder(&[]),
        appdata: if os == Os::Windows { folder(&["AppData", "Roaming"]) } else { Var::Unset },
        local_appdata: if os == Os::Windows { folder(&["AppData", "Local"]) } else { Var::Unset },
        xdg_data_home: Var::Unset,
        xdg_config_home: Var::Unset,
        chosen: text(chosen.to_str().expect("text")),
        working: text(base.to_str().expect("text")),
        other_homes: Vec::new(),
    }
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("listed")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_new_folder_is_made_marked_and_opened_again() {
    let (_keep, base) = scratch();
    let chosen = base.join("preview").join("data");
    let env = here(&base, &chosen);

    let root = DataRoot::open_in(&env).expect("a new folder is the preview's");
    assert_eq!(root.path(), chosen);
    assert_eq!(fs::read_to_string(chosen.join(MARKER)).expect("the marker"), MARKER_TEXT);

    let file = root.inside("decks/first.json").expect("a path inside");
    assert!(file.starts_with(&chosen));
    fs::create_dir_all(file.parent().expect("a folder")).expect("made");
    fs::write(&file, b"{}").expect("written");

    let again = DataRoot::open_in(&env).expect("the preview's own folder, with files in it, opens again");
    assert_eq!(again.path(), chosen);
    assert_eq!(listing(&chosen), ["decks", MARKER]);
}

#[test]
fn a_home_with_none_of_the_folders_on_the_way_gets_them() {
    let (_keep, base) = scratch();
    // Where the folder is by default, below a home that has never had an app keep anything in it.
    let mut env = here(&base, &base.join("unused"));
    env.chosen = Var::Unset;
    let home = base.join("home");
    fs::remove_dir_all(&home).expect("cleared");
    fs::create_dir(&home).expect("a new home");
    let root = DataRoot::open_in(&env).expect("a new home is no reason to refuse");
    assert!(root.path().starts_with(&home) && root.path().join(MARKER).is_file(), "{}", root.path().display());
    // A folder that holds the Kotlin app's is still never the preview's own.
    let holds = PathBuf::from(production_roots(&env).expect("known")[0].parent().expect("a folder above").text());
    fs::remove_dir_all(&home).expect("cleared");
    fs::create_dir(&home).expect("a new home");
    env.chosen = text(holds.to_str().expect("text"));
    let refusal = DataRoot::open_in(&env).expect_err("it would hold the Kotlin app's folder");
    assert!(matches!(refusal, Refusal::ProductionRoot { relation: Relation::Holds, .. }), "{refusal}");
    assert!(listing(&home).is_empty(), "nothing was made");
}

#[cfg(unix)]
#[test]
fn other_people_of_the_computer_cannot_open_the_folder() {
    use std::os::unix::fs::PermissionsExt;
    let rights = |path: &Path| fs::metadata(path).expect("there").permissions().mode() & 0o777;
    let (_keep, base) = scratch();
    let chosen = base.join("preview").join("data");
    let env = here(&base, &chosen);
    let root = DataRoot::open_in(&env).expect("opened");
    root.create_dir("ai/sessions").expect("made");
    for folder in [base.join("preview"), chosen.clone(), chosen.join("ai"), chosen.join("ai/sessions")] {
        assert_eq!(rights(&folder), 0o700, "{}", folder.display());
    }
    // One an earlier build made for everyone is closed as it is opened again.
    fs::set_permissions(&chosen, fs::Permissions::from_mode(0o755)).expect("opened to all");
    DataRoot::open_in(&env).expect("opened again");
    assert_eq!(rights(&chosen), 0o700);
    // And the working copy a backup is read into, which lies in the folder everyone shares.
    let copy = DataRoot::scratch().expect("a scratch folder");
    assert_eq!(rights(copy.root().path()), 0o700);
}

#[test]
fn an_empty_folder_is_taken() {
    let (_keep, base) = scratch();
    let chosen = base.join("empty");
    fs::create_dir_all(&chosen).expect("made");
    DataRoot::open_in(&here(&base, &chosen)).expect("an empty folder is nobody's");
    assert_eq!(listing(&chosen), [MARKER]);
}

#[test]
fn somebody_elses_folder_is_refused_and_left_as_it_was() {
    let (_keep, base) = scratch();
    let chosen = base.join("documents");
    fs::create_dir_all(chosen.join("letters")).expect("made");
    fs::write(chosen.join("notes.txt"), b"mine").expect("written");
    let refusal = DataRoot::open_in(&here(&base, &chosen)).expect_err("a folder with files and no marker");
    assert!(matches!(refusal, Refusal::NotOurs { .. }), "{refusal}");
    assert_eq!(listing(&chosen), ["letters", "notes.txt"], "nothing was written");
}

#[test]
fn a_folder_with_the_kotlin_apps_files_is_refused_even_marked() {
    for file in ["neue.lock", "kai_master_tool.db", "kai_master_tool.db-wal", "neue-kai_master_tool.db"] {
        let (_keep, base) = scratch();
        let chosen = base.join("data");
        fs::create_dir_all(&chosen).expect("made");
        fs::write(chosen.join(MARKER), MARKER_TEXT).expect("written");
        fs::write(chosen.join(file), b"").expect("written");
        let before = listing(&chosen);
        let refusal = DataRoot::open_in(&here(&base, &chosen)).expect_err(file);
        assert!(matches!(&refusal, Refusal::Fingerprint { file: found, .. } if found == file), "{file}: {refusal}");
        assert_eq!(listing(&chosen), before, "{file}: nothing was written");
    }
    // A folder of the Kotlin app's inside it: a sync folder's `NeueMasterTool`, say.
    let (_keep, base) = scratch();
    let chosen = base.join("cloud");
    fs::create_dir_all(chosen.join("NeueMasterTool").join("blobs")).expect("made");
    fs::write(chosen.join(MARKER), MARKER_TEXT).expect("written");
    let refusal = DataRoot::open_in(&here(&base, &chosen)).expect_err("it holds a folder of the Kotlin app's");
    assert!(matches!(refusal, Refusal::Fingerprint { .. }), "{refusal}");
}

#[test]
fn a_folder_inside_a_copy_of_the_kotlin_apps_data_is_refused() {
    for file in ["neue.lock", "kai_master_tool.db", "neue-kai_master_tool.db"] {
        let (_keep, base) = scratch();
        // A copy somebody made, under a name that says nothing.
        let copy = base.join("restored-2026");
        fs::create_dir_all(copy.join("ai")).expect("made");
        fs::write(copy.join(file), b"").expect("written");
        for chosen in [copy.join("preview"), copy.join("ai").join("deep").join("preview")] {
            let refusal = DataRoot::open_in(&here(&base, &chosen)).expect_err(file);
            assert!(matches!(&refusal, Refusal::Fingerprint { file: found, .. } if found == file), "{file}: {refusal}");
            assert!(!chosen.exists(), "{file}: nothing was made");
        }
    }
}

#[test]
fn a_file_is_not_a_folder() {
    let (_keep, base) = scratch();
    let chosen = base.join("a-file");
    fs::write(&chosen, b"x").expect("written");
    let refusal = DataRoot::open_in(&here(&base, &chosen)).expect_err("a file");
    assert!(matches!(refusal, Refusal::Malformed { .. }), "{refusal}");
    assert_eq!(fs::read(&chosen).expect("still there"), b"x");
}

#[test]
fn kotlins_folder_on_this_machine_is_refused_before_anything_is_made() {
    let (_keep, base) = scratch();
    let env = here(&base, &base.join("unused"));
    for root in production_roots(&env).expect("the folders can be known") {
        for chosen in [root.clone(), root.child("x")] {
            let chosen = PathBuf::from(chosen.text());
            assert!(DataRoot::open_in(&here(&base, &chosen)).is_err(), "{}", chosen.display());
            assert!(!chosen.exists(), "{} was made", chosen.display());
        }
    }
    // The home folder holds them all, and has folders in it: refused twice over.
    let home = base.join("home");
    assert!(DataRoot::open_in(&here(&base, &home)).is_err());
    assert!(!home.join(MARKER).exists(), "nothing was written into the home folder");
}

#[test]
fn a_path_inside_stays_inside() {
    let (_keep, base) = scratch();
    let chosen = base.join("data");
    let root = DataRoot::open_in(&here(&base, &chosen)).expect("opened");
    for relative in
        ["a.json", "decks/a.json", "ai/sessions/2026-12/x.json", "cards/Blue-Eyes White Dragon.png", "a.b.c"]
    {
        let path = root.inside(relative).unwrap_or_else(|refusal| panic!("{relative}: {refusal}"));
        assert!(path.starts_with(&chosen) && path != chosen, "{relative}: {}", path.display());
    }
    for relative in [
        "",
        "/",
        "/etc/passwd",
        "..",
        "../x",
        "a/../../x",
        "a/..",
        ".",
        "./a",
        "a/./b",
        "a//b",
        "a/",
        "/a",
        "a\\b",
        "a\0b",
        "NeueMasterTool/x",
        "x/neue-master-tool",
        "x/com.kaiharimoto.neue/y",
        "app/neue/build/test-home/x",
    ] {
        assert!(root.inside(relative).is_err(), "{relative:?} was allowed");
    }
}

#[cfg(windows)]
#[test]
fn a_path_inside_is_a_plain_name_by_windows_rules() {
    let (_keep, base) = scratch();
    let root = DataRoot::open_in(&here(&base, &base.join("data"))).expect("opened");
    for relative in ["C:", "C:x", "D:\\x", "a:stream", "nul", "con.txt", "a.", "a ", "a/b.", "a*b", "a?b"] {
        assert!(root.inside(relative).is_err(), "{relative:?} was allowed");
    }
}

/// The first start on a computer that has the Kotlin app: its folder is there, and the preview's, beside it, is not yet.
#[test]
fn the_first_start_opens_beside_the_kotlin_apps_folder() {
    let (_keep, base) = scratch();
    let env = here(&base, &base.join("unused"));
    let known = identities(&production_roots(&env).expect("Kotlin's folders"));
    assert!(known.is_empty(), "nothing of Kotlin's is there yet");
    let kotlin = production_roots(&env).expect("Kotlin's folders").first().expect("one").text();
    fs::create_dir_all(&kotlin).expect("made");
    fs::write(Path::new(&kotlin).join("kai_master_tool.db"), b"decks").expect("written");
    let kept = Path::new(&kotlin).parent().expect("the folder both apps lie in");
    for chosen in [kept.join("beside-it"), kept.join("not-there-yet").join("nor-this")] {
        for _ in 0..2 {
            let opened = DataRoot::open_in(&Env { chosen: text(chosen.to_str().expect("text")), ..env.clone() })
                .expect("opened beside it, and again");
            opened.write("a.json", b"{}").expect("written");
        }
    }
    assert_eq!(fs::read_dir(&kotlin).expect("read").count(), 1, "Kotlin's folder is as it was");
    assert_eq!(fs::read(Path::new(&kotlin).join("kai_master_tool.db")).expect("read"), b"decks");
}

/// A folder above that holds one of Kotlin's folders is let past, and that never hides that it lies in another.
#[cfg(unix)]
#[test]
fn what_holds_one_of_kotlins_folders_is_still_refused_inside_another() {
    let (_keep, base) = scratch();
    let os = Os::host().expect("a desktop system");
    let read = |path: &Path| Lexical::read(os, path.to_str().expect("text")).expect("a plain path");
    let outer = base.join("outer");
    let between = outer.join("between");
    let inner = between.join("inner");
    fs::create_dir_all(&inner).expect("made");
    let missing = read(&between.join("new"));
    identified_or_beside(&missing, &identities(&[read(&inner)])).expect("beside the one, in none");
    identified(&read(&between), &identities(&[read(&inner)])).expect_err("a folder that is there may not hold one");
    for roots in [[read(&inner), read(&outer)], [read(&outer), read(&inner)]] {
        let refusal = identified_or_beside(&missing, &identities(&roots)).expect_err("inside the other");
        assert!(matches!(refusal, Refusal::ProductionRoot { relation: Relation::Within, .. }), "{refusal}");
    }
}

#[cfg(unix)]
mod links {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_link_does_not_hide_kotlins_folder() {
        let (_keep, base) = scratch();
        let env = here(&base, &base.join("unused"));
        let kotlin = base.join("home").join(if cfg!(target_os = "macos") {
            "Library/Application Support/NeueMasterTool"
        } else {
            ".local/share/neue-master-tool"
        });
        fs::create_dir_all(&kotlin).expect("made");
        fs::write(kotlin.join("kai_master_tool.db"), b"decks").expect("written");

        // A link to the folder itself, under a name that says nothing.
        let link = base.join("my-data");
        symlink(&kotlin, &link).expect("linked");
        for chosen in [link.clone(), link.join("sub")] {
            let refusal = DataRoot::open_in(&Env { chosen: text(chosen.to_str().expect("text")), ..env.clone() })
                .expect_err("a link to Kotlin's folder");
            assert!(matches!(refusal, Refusal::ProductionName { .. }), "{refusal}");
        }

        // A link to the folder that holds it.
        let above = base.join("shared");
        symlink(kotlin.parent().expect("a parent"), &above).expect("linked");
        let refusal = DataRoot::open_in(&Env { chosen: text(above.to_str().expect("text")), ..env.clone() })
            .expect_err("a link to the folder above");
        assert!(matches!(refusal, Refusal::ProductionRoot { relation: Relation::Holds, .. }), "{refusal}");

        assert_eq!(listing(&kotlin), ["kai_master_tool.db"], "Kotlin's folder is as it was");
        assert_eq!(fs::read(kotlin.join("kai_master_tool.db")).expect("read"), b"decks");
    }

    #[test]
    fn a_link_does_not_hide_where_kotlin_registers_itself() {
        let (_keep, base) = scratch();
        let env = here(&base, &base.join("unused"));
        let registered = base.join("home").join(if cfg!(target_os = "macos") {
            "Library/LaunchAgents"
        } else {
            ".config/autostart"
        });
        fs::create_dir_all(&registered).expect("made");
        let link = base.join("starts");
        symlink(&registered, &link).expect("linked");
        let chosen = link.join("preview");
        let refusal = DataRoot::open_in(&Env { chosen: text(chosen.to_str().expect("text")), ..env })
            .expect_err("inside Kotlin's folder, through a link");
        assert!(matches!(refusal, Refusal::ProductionRoot { relation: Relation::Within, .. }), "{refusal}");
        assert!(listing(&registered).is_empty(), "nothing was made there");
    }

    #[test]
    fn a_home_folder_reached_through_a_link_has_two_names_and_both_are_refused() {
        let (_keep, base) = scratch();
        let real_home = base.join("disk2").join("someone");
        let registered =
            real_home.join(if cfg!(target_os = "macos") { "Library/LaunchAgents" } else { ".config/autostart" });
        fs::create_dir_all(&registered).expect("made");
        fs::create_dir_all(base.join("homes")).expect("made");
        let linked_home = base.join("homes").join("someone");
        symlink(&real_home, &linked_home).expect("linked");

        // The environment names the home folder by its link; the folder is chosen by its real name.
        let chosen = registered.join("preview");
        let env = Env {
            home: text(linked_home.to_str().expect("text")),
            chosen: text(chosen.to_str().expect("text")),
            ..here(&base, &base.join("unused"))
        };
        assert_eq!(
            plan(&env).map(|path| path.text()),
            Ok(chosen.to_str().expect("text").to_string()),
            "by its text alone the folder is nobody's"
        );
        let refusal = DataRoot::open_in(&env).expect_err("it is Kotlin's folder by its real name");
        assert!(matches!(refusal, Refusal::ProductionRoot { relation: Relation::Within, .. }), "{refusal}");
        assert!(!chosen.exists(), "nothing was made");
    }

    #[test]
    fn a_path_inside_does_not_follow_a_link_out() {
        let (_keep, base) = scratch();
        let chosen = base.join("data");
        let root = DataRoot::open_in(&here(&base, &chosen)).expect("opened");
        let elsewhere = base.join("elsewhere");
        fs::create_dir_all(&elsewhere).expect("made");
        symlink(&elsewhere, chosen.join("escape")).expect("linked");
        symlink(&chosen, chosen.join("loop")).expect("linked");
        for relative in ["escape", "escape/x.json", "escape/deep/x.json", "loop"] {
            let refusal = root.inside(relative).expect_err(relative);
            assert!(matches!(refusal, Refusal::Outside { .. }), "{relative}: {refusal}");
        }
        root.inside("loop/x.json").expect("a link that stays inside is inside");
    }

    fn kotlin_folder(base: &Path) -> PathBuf {
        base.join("home").join(if cfg!(target_os = "macos") {
            "Library/Application Support/NeueMasterTool"
        } else {
            ".local/share/neue-master-tool"
        })
    }

    #[test]
    fn a_link_to_what_is_not_there_yet_is_where_it_points() {
        let (_keep, base) = scratch();
        let chosen = base.join("data");
        let root = DataRoot::open_in(&here(&base, &chosen)).expect("opened");
        let kotlin = kotlin_folder(&base);
        fs::create_dir_all(&kotlin).expect("made");
        fs::write(kotlin.join("neue.lock"), b"").expect("written");

        // A write through each would make the file in Kotlin's folder: a crash report it would show, the person's quit.
        symlink(kotlin.join("crash.txt"), chosen.join("state.json")).expect("linked");
        fs::create_dir_all(chosen.join("decks")).expect("made");
        symlink(kotlin.join("operator/quit"), chosen.join("decks/first.json")).expect("linked");
        // Relative, and through a folder that is itself a link to nothing yet.
        symlink("../home", chosen.join("up")).expect("linked");
        symlink(kotlin.join("ai"), chosen.join("memory")).expect("linked");
        for relative in ["state.json", "decks/first.json", "up/x.json", "memory/MEMORY.md"] {
            let refusal = root.inside(relative).expect_err(relative);
            assert!(matches!(refusal, Refusal::Outside { .. }), "{relative}: {refusal}");
        }

        // A link to what is not there yet inside the folder is inside; a loop of links is refused.
        symlink(chosen.join("later.json"), chosen.join("soon.json")).expect("linked");
        root.inside("soon.json").expect("it points inside");
        symlink(chosen.join("b"), chosen.join("a")).expect("linked");
        symlink(chosen.join("a"), chosen.join("b")).expect("linked");
        assert!(root.inside("a").is_err(), "a loop of links has no end");
        assert_eq!(listing(&kotlin), ["neue.lock"], "Kotlin's folder is as it was");
    }

    #[test]
    fn kotlins_folder_as_a_link_to_what_is_not_there_yet_is_its_target() {
        let (_keep, base) = scratch();
        let kotlin = kotlin_folder(&base);
        fs::create_dir_all(kotlin.parent().expect("a parent")).expect("made");
        // The data was moved to a disk that is not mounted now.
        let target = base.join("disk").join("nmt");
        symlink(&target, &kotlin).expect("linked");
        for chosen in [target.clone(), target.join("preview")] {
            let refusal = DataRoot::open_in(&here(&base, &chosen)).expect_err("it is Kotlin's folder, by its target");
            assert!(matches!(refusal, Refusal::ProductionRoot { .. }), "{refusal}");
        }
        assert!(!target.exists(), "nothing was made");
    }

    #[test]
    fn what_is_added_goes_nowhere_a_write_would_not() {
        let (_keep, base) = scratch();
        let chosen = base.join("data");
        let root = DataRoot::open_in(&here(&base, &chosen)).expect("opened");
        let kotlin = kotlin_folder(&base);
        fs::create_dir_all(kotlin.join("logs")).expect("made");
        fs::write(kotlin.join("logs/neue.log"), b"theirs\n").expect("written");
        fs::create_dir_all(chosen.join("logs")).expect("made");
        // The very log, by a link; a log it has not made yet; its folder, by a link; and its log by a second name.
        symlink(kotlin.join("logs/neue.log"), chosen.join("logs/one.log")).expect("linked");
        symlink(kotlin.join("logs/neue.1.log"), chosen.join("logs/two.log")).expect("linked");
        symlink(kotlin.join("logs"), chosen.join("theirs")).expect("linked");
        fs::hard_link(kotlin.join("logs/neue.log"), chosen.join("logs/three.log")).expect("linked");
        for relative in ["logs/one.log", "logs/two.log", "theirs/neue.log", "logs/three.log", "logs/../../x", ""] {
            assert!(root.append(relative, b"ours\n").is_err(), "{relative:?} was added to");
        }
        assert_eq!(listing(&kotlin.join("logs")), ["neue.log"], "nothing was made there");
        assert_eq!(fs::read(kotlin.join("logs/neue.log")).expect("read"), b"theirs\n");

        // A file open while another takes its name is not the file there.
        let (path, aside) = (chosen.join("logs/own.log"), chosen.join("logs/aside.log"));
        fs::write(&path, b"").expect("written");
        let file = fs::OpenOptions::new().append(true).open(&path).expect("open");
        assert!(is_the_file_at(&file, &path));
        fs::rename(&path, &aside).expect("moved");
        assert!(!is_the_file_at(&file, &path), "nothing is there");
        fs::write(&path, b"").expect("written");
        assert!(!is_the_file_at(&file, &path), "another is there");
    }

    #[test]
    fn a_second_name_of_a_file_is_refused() {
        let (_keep, base) = scratch();
        let chosen = base.join("data");
        let root = DataRoot::open_in(&here(&base, &chosen)).expect("opened");
        let kotlin = kotlin_folder(&base);
        fs::create_dir_all(kotlin.join("ai")).expect("made");
        fs::write(kotlin.join("ai/MEMORY.md"), b"what Ai knows").expect("written");
        // As `cp -al` or `rsync --link-dest` leave a shared file: a write in place would change Kotlin's.
        fs::hard_link(kotlin.join("ai/MEMORY.md"), chosen.join("MEMORY.md")).expect("linked");
        let refusal = root.inside("MEMORY.md").expect_err("a file with two names");
        assert!(matches!(refusal, Refusal::Outside { .. }), "{refusal}");
        fs::write(chosen.join("own.md"), b"mine").expect("written");
        root.inside("own.md").expect("a file with one name");
        assert_eq!(fs::read(kotlin.join("ai/MEMORY.md")).expect("read"), b"what Ai knows");
    }

    /// A folder's listing asks of each file by what it was listed with; what it says is what the wall says of the path.
    #[test]
    fn a_listing_refuses_what_the_wall_does() {
        let (_keep, base) = scratch();
        let chosen = base.join("data");
        let root = DataRoot::open_in(&here(&base, &chosen)).expect("opened");
        let kotlin = kotlin_folder(&base);
        fs::create_dir_all(kotlin.join("ai")).expect("made");
        fs::write(kotlin.join("ai/x.md"), b"theirs").expect("written");
        let odd = [
            "own.md",
            "a b.md",
            "back\\slash",
            "neue-master-tool.txt",
            "neue.lock",
            "Aux",
            "c:",
            "é.md",
            "x.tmp",
            "end. ",
        ];
        for (n, name) in odd.into_iter().enumerate() {
            let folder = format!("ai/{n}");
            fs::create_dir_all(chosen.join(&folder)).expect("made");
            fs::write(chosen.join(&folder).join(name), b"x").expect("written");
            let (wall, listed) = (root.inside(&format!("{folder}/{name}")), root.files_seen(&folder));
            match (wall, listed) {
                (Ok(_), Ok((files, _))) => assert_eq!(files.len(), usize::from(name != "x.tmp"), "{name}"),
                (Err(wall), Err(listed)) => assert_eq!(wall.to_string(), listed.to_string(), "{name}"),
                (wall, listed) => {
                    panic!("{name}: {wall:?} by the wall, {:?} by the listing", listed.map(|l| l.0.len()))
                }
            }
        }
        // A second name of a file of Kotlin's; and what lies in a folder that is a link is not reached at all.
        fs::create_dir_all(chosen.join("two")).expect("made");
        fs::hard_link(kotlin.join("ai/x.md"), chosen.join("two/x.md")).expect("linked");
        assert!(matches!(root.files_seen("two"), Err(Refusal::Outside { .. })));
        fs::create_dir_all(chosen.join("three")).expect("made");
        symlink(kotlin.join("ai"), chosen.join("three/ai")).expect("linked");
        let (files, links) = root.files_seen("three").expect("listed");
        assert_eq!((files.len(), links), (0, vec!["three/ai".to_string()]));
        assert!(root.files_seen("three/ai").is_err());
    }
}

// ---- A file another program holds ----

#[test]
fn a_file_is_put_in_place_as_soon_as_it_is_let_go() {
    let (_keep, base) = scratch();
    let (from, to) = (base.join("new"), base.join("kept"));
    fs::write(&from, b"new").expect("written");
    // What no system puts a file over, until it is gone at the second wait.
    fs::create_dir_all(to.join("in it")).expect("made");
    let mut waits = 0;
    let done = placed(&from, &to, || {
        waits += 1;
        if waits == 2 {
            fs::remove_dir_all(&to).expect("let go");
        }
    });
    done.expect("placed");
    assert_eq!((waits, fs::read(&to).expect("read")), (2, b"new".to_vec()));
    assert!(!from.exists());
}

#[test]
fn what_took_hours_is_tried_again_where_it_is_held_and_not_for_another_fault() {
    let held = || Err(Refusal::Held { path: "x".into(), error: "held".into() });
    let (mut tries, mut waits) = (0, 0);
    let mut write = || {
        tries += 1;
        if tries > 5 { Ok(()) } else { held() }
    };
    insisted(&mut write, || waits += 1).expect("written in the end");
    assert_eq!((tries, waits), (6, 5));
    let mut waits = 0;
    assert_eq!((insisted(held, || waits += 1), waits), (held(), 29));
    let full = || Err(Refusal::Io { path: "x".into(), error: "No space left on device (os error 28)".into() });
    assert_eq!(insisted(full, || panic!("it is given at once")), full());
}

/// A file that is another's just now is asked for again; one that is held all the while, or is not there, is refused as it was.
#[test]
fn a_file_that_is_anothers_just_now_is_read_again() {
    let refused = |number| io(Path::new("ai/a.md"), &io::Error::from_raw_os_error(number));
    for taken in [5, 32, 33] {
        let (mut tries, mut waits) = (0, 0);
        let mut once = || {
            tries += 1;
            if tries < 4 { Err(refused(taken)) } else { Ok("whole") }
        };
        assert_eq!((read_again(&mut once, || waits += 1), waits), (Ok("whole"), 3));
        let mut waits = 0;
        assert_eq!((read_again(|| Err::<(), _>(refused(taken)), || waits += 1), waits), (Err(refused(taken)), 10));
    }
    assert_eq!(read_again(|| Err::<(), _>(refused(2)), || panic!("it is given at once")), Err(refused(2)));
}

/// What is added to, cut or removed while it is another program's for a moment is asked for again, and nothing goes in twice (B1761).
#[test]
fn a_file_that_is_anothers_just_now_is_written_to_once_it_is_let_go() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("opened");
    let held = |tries: u32| HELD_FOR.set(tries);
    held(3);
    root.append("a.log", b"one\n").expect("added");
    held(3);
    root.append_line("a.log", b"two\n").expect("added");
    held(3);
    root.append_entry("a.log", b"three\n").expect("added");
    assert_eq!(root.read("a.log").expect("read"), b"one\ntwo\nthree\n");
    held(3);
    root.cut("a.log", 4).expect("cut");
    assert_eq!(root.read("a.log").expect("read"), b"one\n");
    held(3);
    root.remove_file("a.log").expect("removed");
    assert!(root.is_none("a.log"));
    // Held all the while it is said, after as many tries as a read has, and the file is as it was.
    root.write("b.log", b"whole").expect("written");
    let asked: [Asked; 4] = [
        |root| root.append("b.log", b"more"),
        |root| root.append_line("b.log", b"more"),
        |root| root.cut("b.log", 1),
        |root| root.remove_file("b.log"),
    ];
    for refused in asked {
        held(100);
        assert!(refused(&root).expect_err("held").is_taken());
        assert_eq!(HELD_FOR.replace(0), 89);
        assert_eq!(root.read("b.log").expect("read"), b"whole");
    }
}

/// What a virus scanner holds just now is tried again for as long as one takes, soon at first, and no other fault is waited for.
#[test]
fn long_work_waits_until_a_file_is_let_go_of() {
    let refused = io::Error::from_raw_os_error;
    for taken in [5, 32, 33] {
        let (mut tries, mut waits) = (0, Vec::new());
        let mut once = || {
            tries += 1;
            if tries < 8 { Err(refused(taken)) } else { Ok("whole") }
        };
        assert_eq!(let_go(&mut once, |long| waits.push(long.as_millis())).expect("let go of"), "whole");
        assert_eq!(waits, [5, 10, 20, 40, 80, 100, 100]);
        let mut waited = Duration::ZERO;
        let held = let_go(|| Err::<(), _>(refused(taken)), |long| waited += long).expect_err("held all the while");
        assert_eq!(held.raw_os_error(), Some(taken));
        assert!((10_000..10_100).contains(&waited.as_millis()), "{waited:?}");
    }
    // A full disk.
    let full = let_go(|| Err::<(), _>(refused(28)), |_| panic!("it is given at once")).expect_err("full");
    assert_eq!(full.raw_os_error(), Some(28));
}

/// A file that was held, and is gone when it is asked for again, was being removed already. One that was never there is said.
#[test]
fn a_file_that_went_while_it_was_waited_for_is_removed() {
    let gone = || io::Error::from(io::ErrorKind::NotFound);
    let mut tries = 0;
    let held_first = || {
        tries += 1;
        Err(if tries < 3 { io::Error::from_raw_os_error(32) } else { gone() })
    };
    let_go(removes(held_first), |_| ()).expect("gone, as it was wanted");
    let never = let_go(removes(|| Err(gone())), |_| panic!("it is given at once")).expect_err("never there");
    assert_eq!(never.kind(), io::ErrorKind::NotFound);
}

/// Windows gives no folder another name while a file in it is open, however it is shared: the copy of a first start is such a folder.
#[cfg(windows)]
#[test]
fn a_folder_on_windows_is_named_once_the_last_file_in_it_is_let_go_of() {
    let (_keep, base) = scratch();
    let (from, to) = (base.join("kept.making"), base.join("kept"));
    fs::create_dir(&from).expect("made");
    fs::write(from.join("a.json"), b"{}").expect("written");
    let mut held = Some(fs::File::open(from.join("a.json")).expect("held"));
    let_go(|| fs::rename(&from, &to), |_| drop(held.take())).expect("named");
    assert!(held.is_none(), "the first try was refused");
    assert_eq!((fs::read(to.join("a.json")).expect("read"), from.exists()), (b"{}".to_vec(), false));
}

/// Where a file stands is asked for again while Windows names the folder of files that were let go of, or refuses to say. One that
/// stays there stands outside, as it did.
#[test]
fn a_file_replaced_as_it_is_looked_up_is_looked_up_again() {
    let (gone, here) =
        (PathBuf::from(r"\\?\C:\$Extend\$Deleted\00120000000A4B5C"), PathBuf::from(r"\\?\C:\data\a.json"));
    let (mut tries, mut waits) = (0, 0);
    let mut once = || {
        tries += 1;
        match tries {
            1 => Ok(gone.clone()),
            2 => Err(io::Error::from_raw_os_error(5)),
            _ => Ok(here.clone()),
        }
    };
    assert_eq!((stood(&mut once, || waits += 1).expect("found"), waits), (here.clone(), 2));
    let mut waits = 0;
    assert_eq!((stood(|| Ok(gone.clone()), || waits += 1).expect("said"), waits), (gone, 10));
    let once = || panic!("it is given at once");
    assert_eq!(stood(|| Ok(here.clone()), once).expect("found"), here);
    let none = stood(|| Err(io::ErrorKind::NotFound.into()), once).expect_err("none");
    assert_eq!(none.kind(), io::ErrorKind::NotFound);
}

/// Windows refuses to replace a file another program has open and shares for reading alone, as a virus scanner or a backup does.
#[cfg(windows)]
#[test]
fn a_file_held_on_windows_is_whole_and_is_replaced_once_it_is_let_go() {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let (_keep, base) = scratch();
    let (from, to) = (base.join("new"), base.join("kept"));
    fs::write(&from, b"new").expect("written");
    fs::write(&to, b"old").expect("written");
    let open = || fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&to).expect("held");
    let held = open();
    placed(&from, &to, || {}).expect_err("held all the while");
    assert_eq!((fs::read(&from).expect("read"), fs::read(&to).expect("read")), (b"new".to_vec(), b"old".to_vec()));
    drop(held);
    let mut held = Some(open());
    placed(&from, &to, || drop(held.take())).expect("placed");
    assert!(held.is_none(), "the first try was refused");
    assert_eq!((fs::read(&to).expect("read"), from.exists()), (b"new".to_vec(), false));
}

/// The same of a file that is added to, cut or removed: what Windows says of one held is what is asked for again (B1761).
#[cfg(windows)]
#[test]
fn a_file_held_on_windows_is_written_to_once_it_is_let_go() {
    use std::os::windows::fs::OpenOptionsExt;
    let (_keep, base) = scratch();
    let root = DataRoot::open_at(&base.join("data")).expect("opened");
    let asked: [Asked; 4] = [
        |root| root.append("a.log", b"one"),
        |root| root.append_line("a.log", b"two"),
        |root| root.cut("a.log", 1),
        |root| root.remove_file("a.log"),
    ];
    for write in asked {
        root.write("a.log", b"whole").expect("written");
        let at = root.file_path("a.log").expect("its path");
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&at).expect("held");
        assert!(write(&root).expect_err("held all the while").is_taken());
        drop(held);
        assert_eq!(root.read("a.log").expect("read"), b"whole");
        write(&root).expect("let go of");
    }
}

// ---- This machine, read and never written ----

#[test]
fn on_this_machine_the_default_is_the_previews_own() {
    // Reads the process's real variables and decides: nothing on disk is read or made.
    let env = Env { chosen: Var::Unset, ..Env::of_process().expect("a desktop system") };
    let planned =
        plan(&env).unwrap_or_else(|refusal| panic!("the default folder on this machine is refused: {refusal}"));
    let last = planned.parts().last().expect("a named folder");
    assert!(last == FOLDER || last == FOLDER_LINUX, "{}", planned.text());
    let folded = planned.text().to_lowercase();
    for name in ["neuemastertool", "neue-master-tool", "mastertool-studio"] {
        assert!(!folded.contains(name), "{}", planned.text());
    }
}

#[test]
fn a_test_can_open_only_a_scratch_folder() {
    // W12: a test may reach the file system only in the system's temporary folder, held at run time, not by reading
    // this file for spellings.
    let (_dir, base) = scratch();
    let target = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("target"))
        .expect("the workspace's target folder");
    let folder = target.join("never-a-data-folder");
    let elsewhere =
        Lexical::read(Os::host().expect("a desktop system"), folder.to_str().expect("text")).expect("plain");
    let env = Env { chosen: text(&elsewhere.text()), ..here(&base, &base.join("unused")) };
    let refusal = DataRoot::open_in(&env).expect_err("a folder outside the temporary folder");
    assert!(matches!(refusal, Refusal::Outside { .. }), "{refusal}");
    assert!(!Path::new(&elsewhere.text()).exists(), "nothing was made there");
}

#[test]
fn every_spelling_of_the_kotlin_app_is_its_name() {
    // W4 and W11.
    for part in [
        "Neue Master Tool",
        "neue_master_tool",
        "NEUE.MASTER.TOOL",
        "NeueMasterTool-backup",
        "mastertool-studio",
        "info.kaiharimoto.neue",
        "com.kaiharimoto.mastertool",
    ] {
        assert!(production_name(part).is_some(), "{part:?} was not known");
    }
    for part in ["NeueRsPreview", "neue-rs-preview", "kaiharimoto", "master tool", "neue"] {
        assert!(production_name(part).is_none(), "{part:?} was taken for the Kotlin app");
    }
}

#[test]
fn kotlins_folders_are_known_under_every_home() {
    // W3: the JVM's home is the password entry's, which need not be the variable's.
    let env = Env { other_homes: vec!["/home/real".to_string(), "not absolute".to_string()], ..linux() };
    let known = roots(&env);
    assert!(known.contains(&"/home/real/.local/share/neue-master-tool".to_string()), "{known:?}");
    assert!(known.contains(&"/home/real/.config/autostart".to_string()), "{known:?}");
    assert!(known.contains(&"/home/someone/.config/autostart".to_string()), "{known:?}");
    let refusal = plan(&choosing(&env, "/home/real/.config/autostart/preview")).expect_err("under the real home");
    assert!(matches!(refusal, Refusal::ProductionRoot { .. }), "{refusal}");
    let windows = Env { other_homes: vec!["D:\\Profiles\\someone".to_string()], ..windows() };
    assert!(roots(&windows).contains(&"D:\\Profiles\\someone\\AppData\\Roaming\\NeueMasterTool".to_string()));
}

#[test]
fn a_wide_character_after_the_kernel_prefix_is_refused_not_a_panic() {
    // W6.
    for text in ["\\\\?\\\u{e9}\\x", "\\\\?\\\u{e9}\u{e9}\\x", "\\\\?\\\u{1f600}"] {
        assert!(Lexical::read(Os::Windows, text).is_err(), "{text:?}");
    }
}

#[test]
fn a_folder_refused_while_it_is_made_leaves_nothing_behind() {
    // W7: made a folder at a time, and each one checked; at a refusal what this call made is taken away.
    let (_dir, base) = scratch();
    let os = Os::host().expect("a desktop system");
    let read = |path: &Path| Lexical::read(os, path.to_str().expect("text")).expect("plain");
    let kotlin = base.join("ok").join("kotlin-folder");
    let target = read(&kotlin.join("inner"));
    let refusal = make(os, &target, &[read(&kotlin)]).expect_err("it would be inside Kotlin's folder");
    assert!(matches!(refusal, Refusal::ProductionRoot { .. }), "{refusal}");
    assert!(!base.join("ok").exists(), "the folders made on the way were taken away");
}

#[test]
fn a_copy_of_kotlins_data_deeper_in_the_folder_is_seen() {
    // W10: the preview's own folder, marked, with a Kotlin database further down.
    let (_dir, base) = scratch();
    let chosen = base.join("data");
    let root = DataRoot::open_in(&here(&base, &chosen)).expect("opened");
    root.create_dir("backups/old/deep").expect("made");
    root.write("backups/old/deep/kai_master_tool.db", b"not really").expect("written");
    let refusal = DataRoot::open_in(&here(&base, &chosen)).expect_err("a Kotlin database inside");
    assert!(matches!(refusal, Refusal::Fingerprint { .. }), "{refusal}");
}

#[cfg(unix)]
#[test]
fn one_folder_by_two_paths_is_known_by_its_identity() {
    // W8: a mount shows no link, so a folder is also compared by its device and number. A link stands in for the
    // mount here: `identity` follows it as the kernel follows a mount.
    let (_dir, base) = scratch();
    let os = Os::host().expect("a desktop system");
    let read = |path: &Path| Lexical::read(os, path.to_str().expect("text")).expect("plain");
    let kotlin = base.join("home").join("kotlin");
    fs::create_dir_all(&kotlin).expect("made");
    std::os::unix::fs::symlink(&kotlin, base.join("mounted")).expect("linked");
    let known = identities(&[read(&kotlin)]);
    let within = identified(&read(&base.join("mounted")), &known).expect_err("the same folder");
    assert!(matches!(within, Refusal::ProductionRoot { relation: Relation::Within, .. }), "{within}");
    let holds = identified(&read(&base.join("home")), &known).expect_err("it holds it");
    assert!(matches!(holds, Refusal::ProductionRoot { relation: Relation::Holds, .. }), "{holds}");
    identified(&read(&base), &known).expect_err("the scratch folder holds it too");
    fs::create_dir_all(base.join("elsewhere")).expect("made");
    identified(&read(&base.join("elsewhere")), &known).expect("another folder");
}

#[cfg(target_os = "linux")]
#[test]
fn a_link_to_a_folder_named_in_other_case_is_outside() {
    // W9: on a disk that tells case apart, `DATA` is not `data`.
    let (_dir, base) = scratch();
    let root = DataRoot::open_in(&here(&base, &base.join("data"))).expect("opened");
    fs::create_dir_all(base.join("DATA")).expect("another folder");
    std::os::unix::fs::symlink(base.join("DATA"), base.join("data").join("x")).expect("linked");
    assert!(matches!(root.file_path("x/y.json"), Err(Refusal::Outside { .. })), "it leaves the folder");
}

#[test]
fn files_are_reached_through_the_folder_and_written_whole() {
    // W2: the folder's own doors, each checked as it is used.
    let (_dir, base) = scratch();
    let root = DataRoot::open_in(&here(&base, &base.join("data"))).expect("opened");
    root.create_dir("decks/archive").expect("made");
    root.write("decks/one.json", b"{\"a\":1}").expect("written");
    root.write("decks/one.json", b"{\"a\":2}").expect("written again");
    root.append("decks/lines.txt", b"one\n").expect("made");
    root.append("decks/lines.txt", b"two\n").expect("added to");
    assert_eq!(root.read("decks/lines.txt").expect("read"), b"one\ntwo\n");
    assert_eq!(root.size("decks/lines.txt").expect("there"), 8);
    assert_eq!(root.stamp("decks/lines.txt").expect("there").0, 8);
    root.remove_file("decks/lines.txt").expect("removed");
    assert!(root.size("decks/lines.txt").is_err());
    assert!(root.append("nowhere/lines.txt", b"x").is_err(), "a folder that is not there is not made");
    assert_eq!(root.read("decks/one.json").expect("read"), b"{\"a\":2}");
    let top = root.top().expect("listed");
    assert!(top.contains(&"decks".to_string()) && top.contains(&MARKER.to_string()), "{top:?}");
    let mut names = root.list("decks").expect("listed");
    names.sort();
    assert_eq!(names, ["archive", "one.json"], "nothing is left beside the file");
    root.remove_file("decks/one.json").expect("removed");
    assert!(root.read("decks/one.json").is_err());
    for relative in ["../x", "decks/../../x", "/etc/passwd", "decks\\x", "NeueMasterTool/x", ""] {
        assert!(root.write(relative, b"x").is_err(), "{relative:?} was written");
        assert!(root.append(relative, b"x").is_err() && root.size(relative).is_err(), "{relative:?} was added to");
        assert!(root.create_dir(relative).is_err(), "{relative:?} was made");
    }
    assert!(root.describe().ends_with("data"), "{}", root.describe());
}

#[test]
fn the_files_below_a_folder_are_listed_as_a_backup_reads_them() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    root.create_dir("duel/replays").expect("folders");
    root.create_dir("duel/.hidden").expect("a hidden folder");
    root.write("duel/current.json", b"{}").expect("a file");
    root.write("duel/replays/r1.json", b"{}").expect("a file");
    root.write("duel/half.tmp", b"{}").expect("a file");
    root.write("duel/.dot", b"{}").expect("a file");
    root.write("duel/.hidden/x.json", b"{}").expect("a file");
    assert_eq!(root.files("duel").expect("listed"), ["duel/current.json", "duel/replays/r1.json"]);
    assert_eq!(root.files("world").expect("listed"), Vec::<String>::new(), "a folder not there holds nothing");
    #[cfg(unix)]
    {
        let outside = dir.path().join("outside");
        std::fs::create_dir(&outside).expect("a folder outside");
        std::fs::write(outside.join("secret.json"), b"{}").expect("a file outside");
        std::os::unix::fs::symlink(&outside, dir.path().join("data/duel/link")).expect("a link");
        assert_eq!(
            root.files("duel").expect("listed"),
            ["duel/current.json", "duel/replays/r1.json"],
            "a link is never followed"
        );
    }
}

#[test]
fn a_copy_is_not_the_kotlin_apps_folder_and_the_folder_is() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    assert!(!is_kotlins_folder(dir.path()).expect("judged"), "a scratch folder is a copy's place");
    let env = Env::of_process().expect("this process");
    for root in production_roots(&env).expect("the Kotlin app's folders") {
        assert!(is_kotlins_folder(Path::new(&root.text())).expect("judged"), "{}", root.text());
        let inside = Path::new(&root.text()).join("backups");
        assert!(is_kotlins_folder(&inside).expect("judged"), "inside {}", root.text());
    }
}

#[test]
fn a_scratch_folder_is_new_empty_and_gone_when_dropped() {
    let one = DataRoot::scratch().expect("a scratch folder");
    let two = DataRoot::scratch().expect("another");
    one.root().create_dir("duel").expect("a folder");
    one.root().write("duel/x.json", b"{}").expect("a file");
    assert!(two.root().files("duel").expect("listed").is_empty(), "each its own");
    let path = one.root().file_path("duel/x.json").expect("a path");
    // Compared as the system resolves both: Windows may give the temporary folder a short name or a verbatim prefix.
    let real = fs::canonicalize(&path).expect("it exists");
    assert!(real.starts_with(fs::canonicalize(std::env::temp_dir()).expect("real")), "{}", real.display());
    drop(one);
    assert!(!path.exists(), "removed with everything in it");
}

/// The Android preview's application id (`crates/neue-android/apk/build.gradle.kts`).
const ANDROID_PREVIEW: &str = "rs.neue.preview";

#[test]
fn android_s_own_files_folder_is_the_preview_s_by_its_shape() {
    for files in [
        format!("/data/user/0/{ANDROID_PREVIEW}/files"),
        format!("/data/data/{ANDROID_PREVIEW}/files"),
        format!("/data/user/10/{ANDROID_PREVIEW}/files"),
    ] {
        let planned = android_plan(&files).unwrap_or_else(|why| panic!("{files}: {why}"));
        assert_eq!(planned.text(), format!("{files}/{FOLDER_LINUX}"));
        assert_eq!(android_shape(&planned, 1), Ok(()), "{files}");
    }
}

#[test]
fn android_s_folders_of_the_kotlin_apk_and_any_other_shape_are_refused() {
    // The Kotlin APK, its debug builds and every id under its two owners, by name.
    for id in [KOTLIN_APK, "com.kaiharimoto.mastertool.debug", "info.kaiharimoto.neue", "neue.mastertool.preview"] {
        let files = format!("/data/user/0/{id}/files");
        assert!(matches!(android_plan(&files), Err(Refusal::ProductionName { .. })), "{files}");
    }
    // Anything that is not an app's own files folder.
    for files in [
        format!("/data/user/0/{ANDROID_PREVIEW}"),
        format!("/data/user/0/{ANDROID_PREVIEW}/cache"),
        format!("/data/user/0/{ANDROID_PREVIEW}/files/deeper"),
        format!("/data/user/me/{ANDROID_PREVIEW}/files"),
        format!("/data/user_de/0/{ANDROID_PREVIEW}/files"),
        format!("/storage/emulated/0/Android/data/{ANDROID_PREVIEW}/files"),
        "/data/local/tmp/files".to_string(),
        "/data/data/preview/files".to_string(),
        "/data/data/9rs.neue/files".to_string(),
        "/data/data/rs.neue-preview/files".to_string(),
        "/data/user/0/files".to_string(),
    ] {
        assert!(matches!(android_plan(&files), Err(Refusal::Malformed { .. })), "{files}");
    }
    // Not even a plain absolute path.
    for files in [format!("data/user/0/{ANDROID_PREVIEW}/files"), format!("/data/user/0/../0/{ANDROID_PREVIEW}/files")]
    {
        assert!(android_plan(&files).is_err(), "{files}");
    }
}

#[test]
fn android_s_kotlin_folders_are_known_for_every_user_they_could_be_reached_by() {
    let planned = android_plan(&format!("/data/user/10/{ANDROID_PREVIEW}/files")).expect("the preview's");
    let roots: Vec<String> = android_roots(&planned).iter().map(Lexical::text).collect();
    assert_eq!(
        roots,
        [
            format!("/data/data/{KOTLIN_APK}"),
            format!("/data/user/0/{KOTLIN_APK}"),
            format!("/data/user/10/{KOTLIN_APK}")
        ]
    );
    // The preview's folder is in none and holds none.
    assert_eq!(allowed(&planned, &android_roots(&planned)), Ok(()));
}

#[test]
fn what_a_write_cut_off_left_is_in_no_later_writes_way() {
    let (_keep, base) = scratch();
    let chosen = base.join("data");
    let root = DataRoot::open_in(&here(&base, &chosen)).expect("opened");
    // A process that had this one's number ended in its first writes; other tests of this one may have made some already.
    for n in 0..2_000 {
        fs::write(chosen.join(format!("duel.json.writing-{}-{n}.tmp", std::process::id())), b"half").expect("left");
    }
    root.write("duel.json", b"whole").expect("written all the same");
    assert_eq!(root.read("duel.json").expect("read"), b"whole");
}

#[test]
fn a_file_is_cut_back_and_never_made_longer() {
    let scratch = DataRoot::scratch().expect("a folder");
    let root = scratch.root();
    root.append_line("log.jsonl", b"one\n").expect("written");
    let whole = root.size("log.jsonl").expect("there");
    root.append("log.jsonl", b"{\"half").expect("written");
    root.cut("log.jsonl", whole).expect("cut");
    assert_eq!(root.read("log.jsonl").expect("read"), b"one\n");
    root.cut("log.jsonl", 400).expect("nothing to do");
    assert_eq!(root.size("log.jsonl").expect("there"), whole);
    assert!(root.cut("gone.jsonl", 0).is_err() && root.size("gone.jsonl").is_err(), "none is made");
}

/// A line that was cut off is ended before the next is added, whether what is added waits for the disk or not: it alone is lost.
#[test]
fn a_line_that_was_cut_off_does_not_take_the_next_with_it() {
    let scratch = DataRoot::scratch().expect("a folder");
    let root = scratch.root();
    root.append_entry("log.jsonl", b"one\n").expect("written");
    root.append("log.jsonl", b"{\"half").expect("cut off");
    root.append_entry("log.jsonl", b"two\n").expect("written");
    root.append("log.jsonl", b"{\"ha").expect("cut off");
    root.append_line("log.jsonl", b"three\n").expect("written");
    root.append_entry("log.jsonl", b"four\n").expect("written");
    assert_eq!(root.read("log.jsonl").expect("read"), b"one\n{\"half\ntwo\n{\"ha\nthree\nfour\n");
}

// ---- The Kotlin app's own folder, taken over (R8) ----

fn planned(env: &Env) -> String {
    kotlins_folder(env).expect("Kotlin's folder can be known").text()
}

#[test]
fn the_folder_taken_over_is_the_one_kotlin_decides_on() {
    assert_eq!(planned(&windows()), "C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool");
    assert_eq!(planned(&Env { appdata: text("D:\\Roam"), ..windows() }), "D:\\Roam\\NeueMasterTool");
    assert_eq!(
        planned(&Env { appdata: Var::Unset, ..windows() }),
        "C:\\Users\\someone\\AppData\\Roaming\\NeueMasterTool"
    );
    assert_eq!(planned(&mac()), "/Users/someone/Library/Application Support/NeueMasterTool");
    assert_eq!(planned(&linux()), "/home/someone/.local/share/neue-master-tool");
    assert_eq!(planned(&Env { xdg_data_home: text("/data/x"), ..linux() }), "/data/x/neue-master-tool");
    // The JVM asks the password entry for the home on Linux, and falls back to `HOME` where that names none.
    let entry = |home: &str| Env { other_homes: vec![home.to_string()], ..linux() };
    assert_eq!(planned(&entry("/srv/me")), "/srv/me/.local/share/neue-master-tool");
    assert_eq!(planned(&entry("/")), "/home/someone/.local/share/neue-master-tool");
    // The variable that chooses the preview's folder chooses nothing here.
    assert_eq!(planned(&choosing(&linux(), "/elsewhere")), planned(&linux()));
}

#[test]
fn every_folder_taken_over_is_one_the_preview_refuses() {
    for env in environments() {
        let Ok(folder) = kotlins_folder(&env) else { continue };
        assert!(roots(&env).contains(&folder.text()), "{} for {env:?}", folder.text());
    }
}

#[test]
fn the_kotlin_app_s_folder_opens_as_it_is_and_is_written_through_the_wall() {
    let (_keep, base) = scratch();
    let env = here(&base, &base.join("not this one"));
    let folder = PathBuf::from(planned(&env));
    fs::create_dir_all(folder.join("ai")).expect("made");
    fs::write(folder.join("kai_master_tool.db"), b"made up").expect("written");
    fs::write(folder.join("neue.lock"), b"").expect("written");

    let root = DataRoot::open_kotlins_in(&env).expect("opened");
    assert!(root.taken());
    assert_eq!(listing(&folder), ["ai", "kai_master_tool.db", "neue.lock"], "opening it writes nothing");
    assert_eq!(root.read("kai_master_tool.db").expect("read"), b"made up");
    root.write("ai/MEMORY.md", b"kept").expect("written");
    assert_eq!(fs::read(folder.join("ai").join("MEMORY.md")).expect("there"), b"kept");
    assert!(!base.join("not this one").exists());
    // What is outside it still is.
    for path in ["../out", "/etc/passwd", "ai/../../out", ""] {
        assert!(root.write(path, b"").is_err(), "{path}");
    }
    // And the preview's door refuses the same folder.
    let refused = DataRoot::open_in(&choosing(&env, folder.to_str().expect("text")));
    assert!(matches!(refused, Err(Refusal::ProductionName { .. })), "{refused:?}");
}

#[test]
fn somebody_new_is_given_the_folder_and_nothing_in_it() {
    let (_keep, base) = scratch();
    let env = here(&base, &base.join("unused"));
    let root = DataRoot::open_kotlins_in(&env).expect("opened");
    assert_eq!(root.path(), Path::new(&planned(&env)));
    assert!(listing(root.path()).is_empty(), "no marker of the preview's");
}

#[test]
fn a_file_in_the_folder_s_place_is_refused() {
    let (_keep, base) = scratch();
    let env = here(&base, &base.join("unused"));
    let folder = PathBuf::from(planned(&env));
    fs::create_dir_all(folder.parent().expect("a parent")).expect("made");
    fs::write(&folder, b"a file").expect("written");
    assert!(matches!(DataRoot::open_kotlins_in(&env), Err(Refusal::Malformed { .. })));
    assert_eq!(fs::read(&folder).expect("there"), b"a file");
}

#[cfg(unix)]
#[test]
fn a_folder_behind_a_link_opens_and_one_that_is_away_is_not_made() {
    let (_keep, base) = scratch();
    let env = here(&base, &base.join("unused"));
    let folder = PathBuf::from(planned(&env));
    fs::create_dir_all(folder.parent().expect("a parent")).expect("made");
    let drive = base.join("drive").join("data");
    std::os::unix::fs::symlink(&drive, &folder).expect("linked");

    let away = DataRoot::open_kotlins_in(&env).expect("decided");
    assert!(away.list_top().is_err(), "it says that it is away");
    assert!(!base.join("drive").exists(), "nothing is made in its place");

    fs::create_dir_all(&drive).expect("made");
    fs::write(drive.join("kai_master_tool.db"), b"made up").expect("written");
    let back = DataRoot::open_kotlins_in(&env).expect("opened");
    assert_eq!(back.path(), drive);
    assert_eq!(back.read("kai_master_tool.db").expect("read"), b"made up");
}

/// Everything in the folder is copied by the first start, so one that is a whole home or drive is not the app's.
#[cfg(unix)]
#[test]
fn a_link_to_more_than_the_app_s_own_files_is_refused() {
    for up in ["home", ""] {
        let (_keep, base) = scratch();
        let env = here(&base, &base.join("unused"));
        let folder = PathBuf::from(planned(&env));
        fs::create_dir_all(folder.parent().expect("a parent")).expect("made");
        std::os::unix::fs::symlink(base.join(up), &folder).expect("linked");
        let refusal = DataRoot::open_kotlins_in(&env);
        assert!(refusal.is_err(), "{up:?}: {refusal:?}");
    }
    // A home elsewhere, with none of Kotlin's folders in it, is one all the same; and so is a whole drive.
    let (_keep, base) = scratch();
    let real = Lexical::read(Os::host().expect("a desk"), base.to_str().expect("text")).expect("plain");
    assert!(DataRoot::taken_over(real.clone(), Vec::new(), &[real.child("someone")]).is_err());
    assert!(DataRoot::taken_over(real.child("data"), Vec::new(), &[real.child("someone")]).is_ok());
    assert!(DataRoot::taken_over(Lexical::read(real.os(), "/").expect("a root"), Vec::new(), &[]).is_err());
}

/// Another home the system names may be one that cannot be looked at now: a share that is away on Windows, here a loop of links.
#[cfg(unix)]
#[test]
fn another_home_that_cannot_be_looked_at_keeps_nobody_from_their_data() {
    let (_keep, base) = scratch();
    let env = here(&base, &base.join("unused"));
    let looped = base.join("looped");
    std::os::unix::fs::symlink(&looped, &looped).expect("linked");
    // Java's home on Linux is the first of them, so the one that cannot be read comes after it.
    let homes = [base.join("home"), looped].map(|home| home.to_str().expect("text").to_string());
    let env = Env { other_homes: homes.to_vec(), ..env };
    fs::create_dir_all(planned(&env)).expect("made");
    assert!(DataRoot::open_kotlins_in(&env).expect("opened").taken());
}

/// Where a start's variables lead somewhere new while data lies where another start would find it, no empty app is opened.
#[cfg(unix)]
#[test]
fn data_under_another_home_is_never_passed_over_in_silence() {
    let (_keep, base) = scratch();
    let here = here(&base, &base.join("unused"));
    let there = kotlins_below(here.os, &here.home().expect("a home"));
    fs::create_dir_all(there.text()).expect("made");
    let elsewhere = base.join("elsewhere");
    fs::create_dir(&elsewhere).expect("made");
    let moved = text(elsewhere.to_str().expect("text"));
    let env = if here.os == Os::Linux {
        Env { xdg_data_home: moved, ..here }
    } else {
        Env { home: moved, other_homes: vec![base.join("home").to_str().expect("text").to_string()], ..here }
    };
    let refusal = DataRoot::open_kotlins_in(&env).expect_err("there is data at the other");
    assert!(refusal.to_string().contains(&there.text()), "{refusal}");
    assert!(listing(&elsewhere).is_empty(), "nothing is made");
}

#[test]
fn no_test_opens_the_folder_of_the_person_who_runs_it() {
    // The environment of this very process: it is asked, and answers before anything is looked for or made.
    let env = Env::of_process().expect("this process's");
    let refusal = DataRoot::open_kotlins_in(&env);
    assert!(matches!(refusal, Err(Refusal::Outside { .. })), "{refusal:?}");
}

#[test]
fn on_android_only_the_kotlin_apk_s_own_folders_are_taken_over() {
    let of = |files: &str| android_taken(files).map(|(files, databases)| (files.text(), databases.text()));
    for app in ["/data/user/0/com.kaiharimoto.mastertool", "/data/data/com.kaiharimoto.mastertool"] {
        assert_eq!(of(&format!("{app}/files")), Ok((format!("{app}/files"), format!("{app}/databases"))));
    }
    for files in [
        "/data/user/0/rs.neue.preview/files",
        "/data/user/0/com.kaiharimoto.mastertool.debug/files",
        "/data/user/0/com.kaiharimoto.mastertool",
        "/data/user/0/com.kaiharimoto.mastertool/cache",
        "/data/user/0/com.kaiharimoto.mastertool/files/deeper",
        "/sdcard/Android/data/com.kaiharimoto.mastertool/files",
    ] {
        assert!(of(files).is_err(), "{files}");
        assert!(DataRoot::open_kotlins_apk(files).is_err(), "{files}");
    }
}

/// B1010: "(os error 28)" is Rust's, and says nothing to a person; Windows ends its words with a full stop, which Java leaves out.
#[test]
fn a_refusal_says_the_systems_words_alone() {
    assert_eq!(system_words("No space left on device (os error 28)"), "No space left on device");
    assert_eq!(
        system_words("There is not enough space on the disk. (os error 112)"),
        "There is not enough space on the disk"
    );
    assert_eq!(system_words("Nothing (os errors) of it"), "Nothing (os errors) of it");
    let full = if cfg!(windows) { 112 } else { 28 };
    let refused = |number| io(Path::new("ai/a.md"), &io::Error::from_raw_os_error(number));
    assert!(refused(full).is_full() && !refused(full).to_string().contains("os error"), "{}", refused(full));
    assert!(!refused(2).is_full() && !Refusal::Unsupported.is_full());
    assert!(refused(2).to_string().starts_with("\"ai/a.md\" cannot be used: "));
}

/// What was worked out from a file takes its place only if the file is still what it was once the new one is whole beside it.
#[test]
fn a_file_changed_while_the_next_was_written_is_not_written_over() {
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&scratch.path().join("data")).expect("a data folder");
    root.create_dir("made").expect("a folder");
    root.write("made/a.json", b"as it was").expect("written");
    let meanwhile = || {
        root.write("made/a.json", b"the person's own").expect("saved");
        false
    };
    assert!(!root.write_if("made/a.json", b"what came", meanwhile).expect("nothing refused it"));
    assert_eq!(root.read("made/a.json").expect("there"), b"the person's own");
    assert_eq!(root.files("made").expect("listed"), ["made/a.json"], "nothing half written is left");
    assert!(root.write_if("made/a.json", b"what came", || true).expect("written"));
    assert_eq!(root.read("made/a.json").expect("there"), b"what came");
}

/// Wherever a thing could not be kept, a full disk is called one thing, and no path stands in the reason.
#[test]
fn a_reason_is_the_systems_words_and_a_full_disk_has_its_own() {
    let refused = |kind| {
        let error = std::io::Error::from_raw_os_error(if cfg!(windows) {
            if kind { 112 } else { 5 }
        } else if kind {
            28
        } else {
            13
        });
        let (path, error) = ("a/made-up.png".to_string(), error.to_string());
        [Refusal::Io { path: path.clone(), error: error.clone() }, Refusal::Held { path, error }]
    };
    for why in refused(true) {
        assert!(why.is_full() && why.reason() == FULL, "{why}");
    }
    for why in refused(false) {
        let said = why.reason();
        assert!(
            !why.is_full() && !said.is_empty() && !said.contains("made-up") && !said.contains("os error"),
            "{said}"
        );
    }
}

/// What is there and not followed is told apart for whoever has to put it right (B1760).
#[cfg(unix)]
#[test]
fn what_stands_in_a_files_place_is_told() {
    let (_keep, base) = scratch();
    let root = DataRoot::open_at(&base.join("data")).expect("opened");
    root.create_dir("ai/guides").expect("made");
    for at in ["ai/guides/a", "ai/guides/b", "ai/c"] {
        root.write(at, b"made up").expect("written");
    }
    let here = |at: &str| base.join("data").join(at);
    fs::hard_link(here("ai/guides/b"), base.join("b too")).expect("a second name");
    std::os::unix::fs::symlink(base.join("nothing"), here("ai/gone")).expect("a link");
    assert_eq!(root.astray("ai/guides/a"), None);
    assert_eq!(root.astray("ai/guides/none"), None);
    assert_eq!(root.astray("ai/guides/b"), Some(Astray::Names("ai/guides/b".into())));
    assert_eq!(root.astray("ai/gone/x"), Some(Astray::Link("ai/gone".into())));
    // A folder has names of its own, its own "." among them.
    assert_eq!(root.astray("ai/guides"), None);
    // Nothing is said of what is not in the folder.
    for out in ["../b too", "ai/../../b too", "/", "", "ai//c"] {
        assert_eq!(root.astray(out), None, "{out}");
    }
}
