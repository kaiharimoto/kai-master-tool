//! Files made to hurt: whatever a stranger's file holds, opening it stops nothing, takes no more than a moment and no more
//! memory than its size warrants, writes nothing but where it should, and changes nothing where it is refused. The long run
//! is by hand (`neue_parity::hurt`).

use neue_pages_common as common;

use std::collections::BTreeMap;
use std::io::{Cursor, Write as _};
use std::path::Path;
use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::ydk::{deck_exports::read_codes, deck_qr::Miniz};
use neue_pages::builder::Form;
use neue_pages::present::archive;
use neue_pages::shell::{App, PageId};
use neue_pages::webs::{self, Webs};
use neue_pages::{faces, imports, lounge};
use neue_parity::hurt::{self, Dice};
use neue_profile::DataRoot;
use neue_store::backup::Made;
use neue_store::{decks, guide_art};
use skia_safe::{Color, EncodedImageFormat, surfaces};

/// `does` done within a moment, on what `what` says. A computer that stands still for some seconds, as GitHub's Macs do, makes
/// anything late: so what was late is done again, five times at most, and what is late every time is the app's doing.
fn soon<T>(what: &str, mut does: impl FnMut() -> T) -> T {
    let mut took = Vec::new();
    while took.len() < 5 {
        let begun = Instant::now();
        let out = does();
        let this = begun.elapsed();
        if this < Duration::from_secs(4) {
            return out;
        }
        took.push(this);
    }
    panic!("{what} took {took:?}");
}

fn zipped(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in entries {
        zip.start_file(*name, options).expect("an entry");
        zip.write_all(bytes).expect("its bytes");
    }
    zip.finish().expect("a zip").into_inner()
}

fn picture((width, height): (i32, i32), kind: EncodedImageFormat) -> Vec<u8> {
    let mut surface = surfaces::raster_n32_premul((width, height)).expect("a surface");
    surface.canvas().clear(Color::from_rgb(90, 16, 200));
    surface.image_snapshot().encode(None, kind, 80).expect("a picture").as_bytes().to_vec()
}

/// Every file below `at`, by its name and what it holds.
fn whole(at: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if path.is_dir() {
            out.extend(whole(&path).into_iter().map(|(below, bytes)| (format!("{name}/{below}"), bytes)));
        } else {
            out.insert(name, std::fs::read(&path).unwrap_or_default());
        }
    }
    out
}

#[test]
fn a_picture_is_never_larger_than_its_file_could_be() {
    let mut dice = Dice(hurt::seed());
    let good = [EncodedImageFormat::PNG, EncodedImageFormat::JPEG].map(|k| picture((40, 58), k));
    for file in &good {
        assert_eq!(faces::pixels(file).map(|image| (image.width(), image.height())), Some((40, 58)));
    }
    // A picture that says it is thirty thousand pixels a side, in a file of a hundred bytes.
    let mut vast = good[0].clone();
    for at in [16, 20] {
        vast[at..at + 4].copy_from_slice(&30_000_u32.to_be_bytes());
    }
    // The header's check made right again, so that it is the size alone that is refused.
    let check = crc(&vast[12..29]);
    vast[29..33].copy_from_slice(&check.to_be_bytes());
    let said = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(&vast)).expect("its head reads");
    assert_eq!((said.width(), said.height()), (30_000, 30_000));
    assert!(faces::pixels(&vast).is_none());
    // WebP is read by another reader, in each of its ways: lossy and not, with something behind it and without, and one that moves.
    let webp: [&[u8]; 5] = [
        include_bytes!("answers/webp/lossy.webp"),
        include_bytes!("answers/webp/lossless.webp"),
        include_bytes!("answers/webp/lossy-alpha.webp"),
        include_bytes!("answers/webp/lossless-alpha.webp"),
        include_bytes!("answers/webp/moves.webp"),
    ];
    let good: Vec<Vec<u8>> =
        good.into_iter().chain(webp.map(<[u8]>::to_vec)).chain([detailed()]).chain(drawn()).collect();
    for n in 0..hurt::cases(1_200) {
        let file = checked(hurt::bytes(&mut dice, &good[n % good.len()]));
        if let Some(image) = soon("a picture", || faces::pixels(&file)) {
            assert!(i64::from(image.width()) * i64::from(image.height()) <= 24_000_000, "{n}");
        }
    }
}

/// Pictures with something on them, half seen through, one of each kind that Skia reads here.
fn drawn() -> Vec<Vec<u8>> {
    let mut surface = surfaces::raster_n32_premul((64, 48)).expect("a surface");
    for n in 0..64_u8 {
        let paint =
            skia_safe::Paint::new(skia_safe::Color4f::from(Color::from_argb(255 - n * 3, n * 4, 90, 200 - n)), None);
        let at = (f32::from(n), f32::from(n % 7 * 7));
        surface.canvas().draw_circle(at, 6.0, &paint);
    }
    let image = surface.image_snapshot();
    let kinds = [EncodedImageFormat::PNG, EncodedImageFormat::JPEG];
    let made = kinds.map(|kind| image.encode(None, kind, 70).expect("a picture").as_bytes().to_vec());
    // Two by two of each of the older kinds, by hand.
    let gif =
        b"GIF89a\x02\0\x02\0\x80\0\0\xff\0\0\0\0\xff!\xf9\x04\x01\x0a\0\0\0,\0\0\0\0\x02\0\x02\0\0\x02\x03D\x02\x05\0;"
            .to_vec();
    let mut bmp = b"BM\x46\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x02\0\0\0\x02\0\0\0\x01\0\x18\0".to_vec();
    bmp.resize(54, 0);
    bmp.extend([9, 99, 199, 9, 99, 199, 0, 0, 1, 2, 3, 4, 5, 6, 0, 0]);
    let all: Vec<Vec<u8>> = made.into_iter().chain([gif, bmp]).collect();
    for (n, file) in all.iter().enumerate() {
        assert!(faces::pixels(file).is_some(), "the {n}th is no picture whole");
    }
    all
}

/// A PNG with the check of each of its pieces made right again, so that its damage gets past them.
fn checked(mut file: Vec<u8>) -> Vec<u8> {
    let mut at = 8;
    while file.starts_with(b"\x89PNG") {
        let Some(long) = file.get(at..at + 4).map(|l| u32::from_be_bytes([l[0], l[1], l[2], l[3]]) as usize) else {
            break;
        };
        let ends = at.saturating_add(8).saturating_add(long);
        let Some(of) = file.get(at + 4..ends) else { break };
        let check = crc(of).to_be_bytes();
        let Some(there) = file.get_mut(ends..ends + 4) else { break };
        there.copy_from_slice(&check);
        at = ends + 4;
    }
    file
}

/// A WebP with something on it all over, so that each part of its reader has work.
fn detailed() -> Vec<u8> {
    let points: Vec<u8> = (0..64_u32 * 48)
        .flat_map(|n| {
            let (x, y) = (n % 64, n / 64);
            [x * 4, y * 5, (x * y) % 251, 255 - x * 3].map(|c| u8::try_from(c).unwrap_or(u8::MAX))
        })
        .collect();
    let mut out = Vec::new();
    let writes = image_webp::WebPEncoder::new(&mut out);
    writes.encode(&points, 64, 48, image_webp::ColorType::Rgba8).expect("a picture");
    out
}

/// PNG's own check.
fn crc(of: &[u8]) -> u32 {
    !of.iter().fold(!0_u32, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |c, _| if c & 1 == 1 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 })
    })
}

#[test]
fn a_deck_file_made_to_hurt_opens_or_is_said_not_to() {
    let mut dice = Dice(hurt::seed());
    let mut good = hurt::documents("ydk");
    good.extend(hurt::documents("deck-qr"));
    good.extend(hurt::documents("deck-web"));
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    for n in 0..hurt::cases(150) {
        let text = hurt::spoilt(&mut dice, &good);
        w.hands.app.go(PageId::Builder, None);
        soon(&format!("{n}: {:?}", text.chars().take(200).collect::<String>()), || {
            let said = imports::document(&mut w.hands.app, "Somebody's.ydk", &text);
            assert!(said.len() < 500, "{n}: {said}");
            let _ = imports::Reading::default().read(std::slice::from_ref(&text));
            w.settled();
        });
    }
}

#[test]
fn a_talk_a_pack_or_a_pool_made_to_hurt_is_refused() {
    let mut dice = Dice(hurt::seed());
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("the data folder");
    let art = picture((64, 96), EncodedImageFormat::PNG);
    let talks: Vec<String> = hurt::documents("present-codec").into_iter().filter(|t| t.contains("slides")).collect();
    let cards = hurt::documents("pool-sync");
    for n in 0..hurt::cases(300) {
        let talk = hurt::spoilt(&mut dice, &talks);
        let file = zipped(&[("presentation.json", talk.into_bytes()), ("media/one.png", art.clone())]);
        let file = if n % 2 == 0 { file } else { hurt::bytes(&mut dice, &file) };
        let said = soon("a talk", || archive::read(&file)).err().unwrap_or_default();
        assert!(said.len() < 2_000, "{n}: {said}");
        let pack = zipped(&[("index.html", b"<!doctype html><p>A cover".to_vec()), ("poster.png", art.clone())]);
        let _ = soon("a pack", || guide_art::install(&root, &hurt::bytes(&mut dice, &pack), "art.zip"));
        let pool = hurt::spoilt(&mut dice, &cards);
        let _ = soon("a pool", || lounge::cards::read(pool.as_bytes()));
    }
    let made = whole(dir.path());
    assert!(made.keys().all(|name| name.starts_with("data/")), "written elsewhere: {:?}", made.keys());
}

#[test]
fn a_backup_made_to_hurt_writes_nowhere_else_and_refused_changes_nothing() {
    let mut dice = Dice(hurt::seed());
    let dir = tempfile::tempdir().expect("a folder");
    let at = dir.path().join("data");
    let root = DataRoot::open_at(&at).expect("the data folder");
    let connection = neue_store::open(&root).expect("the library");
    let deck = Deck { main: vec![CardId(1), CardId(1)], extra: vec![CardId(2)], side: vec![] };
    decks::save(&connection, "d1", "Made-up", &deck, None, "notes", 50).expect("a deck");
    root.create_dir("ai").expect("a folder");
    root.write("ai/MEMORY.md", b"- kept\n").expect("notes");
    let made = Made { version: "1.0.0", reason: "By hand", device: "made-up", at: 5 };
    let good = neue_store::backup::write(&connection, &root, &made).expect("a backup");
    let read = neue_store::backup::read(&good).expect("it reads");
    let names = [
        "../outside.txt",
        "ai/../../outside.txt",
        "/outside.txt",
        "ai\\..\\..\\outside.txt",
        "C:\\outside.txt",
        "ai/./x",
        "ai//x",
        "ai/con.txt",
        "ai/x\0.md",
        "neue.lock",
        "secrets/key",
        "ai/credentials.json",
        "decks/../../x.json",
        "ai/MEMORY.md/x",
    ];
    let (mut taken, mut rests) = (0, 0);
    for n in 0..hurt::cases(120) {
        let mut entries: Vec<(String, Vec<u8>)> =
            read.entries().map(|(name, data)| (name.to_string(), data.to_vec())).collect();
        let entry = dice.of(entries.len());
        if let Ok(text) = std::str::from_utf8(&entries[entry].1) {
            entries[entry].1 = hurt::spoilt(&mut dice, &[text.to_string()]).into_bytes();
        }
        entries.push(((*dice.pick(&names)).to_string(), b"not here".to_vec()));
        let entries: Vec<(&str, Vec<u8>)> = entries.iter().map(|(name, data)| (name.as_str(), data.clone())).collect();
        let file = match n % 3 {
            0 => hurt::bytes(&mut dice, &good),
            1 => hurt::bytes(&mut dice, &zipped(&entries)),
            _ => zipped(&entries),
        };
        let before = whole(&at);
        match soon("a backup", || neue_store::backup::read(&file)) {
            Err(_) => {
                let rest = soon("the rest of a backup", || neue_store::backup::read_rest(&file));
                assert_eq!(whole(&at), before, "{n}: refused, and yet something changed");
                if let Ok(rest) = rest {
                    rests += 1;
                    let done = soon("a restore", || neue_store::backup::restore(&connection, &root, &rest.backup, 60));
                    assert!(done.is_ok(), "{n}: {done:?}");
                }
            }
            Ok(backup) => {
                taken += 1;
                let done = soon("a restore", || neue_store::backup::restore(&connection, &root, &backup, 60));
                assert!(done.is_ok(), "{n}: {done:?}");
            }
        }
        let there = whole(dir.path());
        assert!(there.keys().all(|name| name.starts_with("data/")), "{n}: written elsewhere: {:?}", there.keys());
        let kept = ["data/neue.lock", "data/secrets/key", "data/ai/credentials.json"];
        assert!(kept.iter().all(|name| there.get(*name).is_none_or(|b| b != b"not here")), "{n}: {:?}", there.keys());
    }
    assert!(taken > 0 && rests > 0, "none of them was restored at all, or none in part: {taken}, {rests}");
    assert!(neue_store::prefs::neue_ui(&connection).is_ok(), "the settings still read");
}

/// What holds far more than a deck is said to, and a large one is laid out, its groups drawn up.
#[test]
fn a_deck_past_any_size_is_said_to_be_one_and_a_large_one_is_laid_out() {
    let ids = |from: usize, n: usize| (0..n).map(|i| (from + i % 500).to_string()).collect::<Vec<_>>().join("\n");
    let cards: Vec<String> = (1000..1500).map(|id| format!("\"{id}\":\"{}\"", ["g1", "g2"][id / 7 % 2])).collect();
    let defs = r#"[{"id":"g1","name":"One","color":3,"order":0},{"id":"g2","name":"Two","color":1,"order":1}]"#;
    let groups = format!("{{\"defs\":{defs},\"cards\":{{{}}}}}", cards.join(","));
    let of = |n: usize| {
        let (main, extra, side) = (ids(1000, n), ids(3000, n / 5), ids(5000, n / 5));
        format!("#main\n{main}\n#extra\n{extra}\n!side\n{side}\n#ydkx-extended\n{{\"groups\":{groups}}}\n")
    };
    for form in [Form::Desk, Form::Phone { tall: true }] {
        let mut w = Window::bare(form, (1080, 1920), 1.0);
        let held = w.hands.app.builder.deck.clone();
        soon("a vast deck", || {
            let said = imports::document(&mut w.hands.app, "Vast.ydkx", &of(10_000));
            assert_eq!(said, "That holds 14000 cards, far more than a deck can. It was not opened.");
            assert!(imports::scanned(&mut w.hands.app, &of(10_000)).starts_with("That holds"));
            w.settled();
        });
        assert_eq!(w.hands.app.builder.deck, held);
        soon("a large deck", || {
            imports::document(&mut w.hands.app, "Large.ydkx", &of(700));
            w.settled();
            w.hands.app.builder.set_groups(true);
            w.settled();
        });
        assert_eq!(w.hands.app.builder.deck.total_cards(), 980);
    }
}

/// What holds far more than a web is said to, and one as large as a web may be is opened.
#[test]
fn a_web_past_any_size_is_said_to_be_one() {
    let of = |decks: usize| {
        let deck = |n: usize| format!("#deck d{n} One\n#main\n1\n2\n");
        format!("#ydkw 1\n{}", (0..decks).map(deck).collect::<Vec<_>>().concat())
    };
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    soon("a vast web", || {
        imports::document(&mut w.hands.app, "Vast.ydkw", &of(20_000));
        w.settled();
    });
    assert!(w.says("That holds 20000 decks, far more than a web can. It was not opened."), "{:?}", w.said());
}

/// A deck file or a code brought into a web asks the same limit, and the web is as it was.
#[test]
fn a_web_takes_no_deck_past_any_size() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    let app = &mut w.hands.app;
    let web = app.with(|webs: &mut Webs, app| webs.create(app, "Locals"));
    let held =
        |app: &App| app.held::<Webs>().and_then(|webs| webs.library().by_id(Some(&web))).map(|web| web.entries.len());
    let told = |app: &App| app.notes.said().map(|note| note.words().to_string());
    let vast = format!("#main\n{}", "1\n".repeat(1_001));
    let said = "That holds 1001 cards, far more than a deck can. It was not opened.";
    webs::file(app, Some(&web), "Vast.ydk", &vast);
    assert_eq!((told(app).as_deref(), held(app)), (Some(said), Some(0)));
    webs::code(app, &web, &vast);
    assert_eq!((told(app).as_deref(), held(app)), (Some(said), Some(0)));
    webs::file(app, Some(&web), "Mine.ydk", "#main\n1\n");
    assert_eq!(held(app), Some(1));
}

/// A deck told in twenty-four codes that do not agree is not a deck, however they come, and what is kept of them is bounded.
#[test]
fn codes_that_do_not_agree_make_no_deck() {
    let mut reading = imports::Reading::default();
    soon("codes", || {
        for n in 0..20_000 {
            let code = format!("NMT1P:{}/24/{}:{}", n % 24 + 1, n % 977, "A0".repeat(500));
            assert!(reading.read(&[code]).is_none_or(|whole| read_codes(&whole, &Miniz).is_none()), "{n}");
        }
        for of in ["0", "-1", "1", "25", "4294967296", "99999999999999999999"] {
            for part in ["0", "-1", "1", "24", "2147483648"] {
                let _ = reading.read(&[format!("NMT1P:{part}/{of}/a:A0")]);
            }
        }
    });
}

/// A duel of many moves, which a file may tell in a few bytes each: read, stepped through and drawn within a moment.
#[test]
fn a_duel_of_many_moves_is_read_within_a_moment() {
    let entry = |n: usize| {
        format!(r#"{{"i":{n},"at":{n},"seat":{0},"group":{n},"action":{{"t":"lp","seat":{0},"delta":-1}}}}"#, n % 2)
    };
    let entries: Vec<String> = (0..50_000).map(entry).collect();
    let seat = r#"{"name":"One","main":[1,2,3,4,5,6]}"#;
    let text =
        format!(r#"{{"header":{{"id":"long","seed":7,"seats":[{seat},{seat}]}},"entries":[{}]}}"#, entries.join(","));
    let game = soon("a long duel", || {
        let record = DuelCodec::decode(&text).expect("it reads");
        DuelGame::of(&record)
    });
    assert_eq!(game.expect("a duel").cursor, 50_000);
}

/// Every place that makes a deck or a web of words from outside asks the one limit ([`Deck::too_many`]), within the few lines
/// after: Kotlin's is `DeckLimitLawTest`. What the Lounge reads has a tighter one of its own.
#[test]
fn every_deck_from_outside_asks_the_one_limit() {
    const READS: [&str; 6] =
        ["ydk_codec::parse(", "ydke_decode(", "read_codes(", "deck_qr::read(", "web_codec::read(", "deck_list("];
    /// The readers themselves, the Lounge's, the studio's made-up scene, and a guide's own list, which is no deck's text.
    const OWN: [&str; 7] = [
        "neue-core/src/ydk/deck_qr.rs",
        "neue-core/src/ydk/deck_exports.rs",
        "neue-core/src/web/web_codec.rs",
        "neue-core/src/duel/lounge/lounge_decks.rs",
        "neue-core/src/ai/card_words.rs",
        "neue-core/src/ai/report/book/guide_reading_html.rs",
        "neue-pages/src/scene.rs",
    ];
    fn sources(at: &Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(at).expect("a folder of sources").flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|of| of == "rs") {
                out.push(path);
            }
        }
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for of in std::fs::read_dir(&crates).expect("the crates").flatten() {
        let (name, at) = (of.file_name().to_string_lossy().into_owned(), of.path().join("src"));
        // The lanes ask each reader what Kotlin's says of a text, and keep no deck.
        if at.is_dir() && name != "neue-lanes" {
            sources(&at, &mut files);
        }
    }
    let (mut wrong, mut met, mut own) = (Vec::new(), 0, Vec::new());
    for file in files {
        let name = file.strip_prefix(&crates).expect("beneath").to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(&file).expect("read");
        // A module's own tests come last.
        let text = text.split("#[cfg(test)]").next().unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if line.contains("fn ") || line.contains("//") || !READS.iter().any(|read| line.contains(read)) {
                continue;
            }
            if OWN.contains(&name.as_str()) {
                own.push(name.clone());
                continue;
            }
            met += 1;
            // `add_deck` puts one in a web, and asks it first.
            let asks = |line: &&str| line.contains("too_many()") || line.contains("add_deck(app");
            if !lines[i..].iter().take(20).any(asks) {
                wrong.push(format!("{name}:{}", i + 1));
            }
        }
    }
    assert!(wrong.is_empty(), "these make a deck of any size: {wrong:?}");
    assert!(met >= 9, "only {met} were found: a reader has another name");
    for of in OWN {
        assert!(of.ends_with("card_words.rs") || own.iter().any(|name| name == of), "{of} reads none any more");
    }
}
