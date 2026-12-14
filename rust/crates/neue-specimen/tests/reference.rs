//! The committed reference, read from `fixtures/ui/specimen`, and the comparison's own proof.

use std::fs;
use std::path::{Path, PathBuf};

use neue_specimen::brief::{ANSWERS, brief};
use neue_specimen::compare::{Candidate, Class, Level, Ranking, compare};
use neue_specimen::control;
use neue_specimen::picture::{Picture, sha256};
use neue_specimen::reference::{Reference, band, expected_names, square};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn committed() -> PathBuf {
    repository().join("fixtures/ui/specimen")
}

fn reference() -> Reference {
    Reference::read(&committed()).expect("the committed reference reads")
}

/// A copy of the committed folder to break.
fn copy() -> tempfile::TempDir {
    fn into(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                into(&entry.path(), &to.join(entry.file_name()));
            } else {
                fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    into(&committed(), dir.path());
    dir
}

/// Rewrites `file`'s hash in the manifest, the way someone would who edited a file and wanted the folder to read.
fn rehash(dir: &Path, before: &[u8], after: &[u8]) {
    let manifest = dir.join("manifest.json");
    let text = fs::read_to_string(&manifest).unwrap();
    assert!(text.contains(&sha256(before)), "the manifest names the file's hash");
    fs::write(&manifest, text.replace(&sha256(before), &sha256(after))).unwrap();
}

#[test]
fn the_committed_reference_is_whole_and_drawn_with_todays_tokens() {
    let reference = reference();
    assert_eq!(reference.shots.keys().cloned().collect::<Vec<_>>(), expected_names().into_iter().collect::<Vec<_>>());
    assert_eq!(reference.controls.len(), 3);
    let root = repository();
    let tokens = serde_json::from_slice(&fs::read(root.join("fixtures/ui/tokens.json")).unwrap()).unwrap();
    reference.check_tokens(&tokens, &root.join("app/table/src/commonMain/composeResources/font")).unwrap();
}

#[test]
fn a_token_that_moved_is_noticed() {
    let reference = reference();
    let root = repository();
    let fonts = root.join("app/table/src/commonMain/composeResources/font");
    let text = fs::read_to_string(root.join("fixtures/ui/tokens.json")).unwrap();
    for (from, to) in [
        ("\"quiet\":\"#9E000000\"", "\"quiet\":\"#9F000000\""),
        ("\"paper\":\"#FF2D2E2E\"", "\"paper\":\"#FF2D2E2F\""),
        ("\"size\":14,", "\"size\":15,"),
        ("\"letterSpacingThousandthsOfEm\":-10", "\"letterSpacingThousandthsOfEm\":-11"),
        ("ebf2c517", "ebf2c518"),
    ] {
        assert!(text.contains(from), "tokens.json holds {from}");
        let moved = serde_json::from_str(&text.replacen(from, to, 1)).unwrap();
        assert!(reference.check_tokens(&moved, &fonts).is_err(), "{from} moved to {to} and the reference still agreed");
    }
}

#[test]
fn every_control_is_answered_as_expected() {
    let outcomes = control::run(&reference());
    assert!(outcomes.len() >= 30, "only {} controls ran", outcomes.len());
    let missed: Vec<_> = outcomes
        .iter()
        .filter(|outcome| !outcome.noticed)
        .map(|o| format!("{}: expected {}, found {}", o.name, o.expected, o.found))
        .collect();
    assert!(missed.is_empty(), "{}", missed.join("\n"));
    for fault in ["weights", "fallback", "token"] {
        assert!(
            reference().controls.iter().any(|wrong| wrong.fault == fault),
            "the studio's wrong picture {fault:?} is in the reference"
        );
    }
}

#[test]
fn the_reference_is_equal_to_itself_and_a_missing_picture_is_never_skipped() {
    let reference = reference();
    let report = compare(&reference, &Candidate::of(&reference));
    assert_eq!(report.pictures.len(), 12);
    assert!(report.passes(Class::Equal));
    assert_eq!(report.raster().over, [0; 5]);
    assert!(report.raster().ink > 10_000, "the bands hold the specimen's text");

    let empty = tempfile::tempdir().unwrap();
    let report = compare(&reference, &Candidate::read(empty.path(), &reference));
    assert_eq!(report.pictures.len(), 12, "an empty folder is twelve failures, never no comparison");
    assert!(
        report.pictures.iter().all(|picture| picture.problems.iter().any(|problem| problem.level == Level::Presence))
    );
    assert_eq!(report.class(), None);
    assert!(!report.passes(Class::Beyond), "nothing compared is nothing passed, whatever is asked");

    let nothing = compare(&reference, &Candidate::default());
    assert!(!nothing.passes(Class::Beyond) && nothing.pictures.len() == 12);
}

#[test]
fn a_reference_that_was_edited_is_refused() {
    // One byte of a picture.
    let dir = copy();
    let file = dir.path().join("specimen-light-1x.png");
    let mut bytes = fs::read(&file).unwrap();
    let last = bytes.len() - 20;
    bytes[last] ^= 1;
    fs::write(&file, bytes).unwrap();
    assert!(Reference::read(dir.path()).unwrap_err().contains("not the file the manifest names"));

    // A measure, with the manifest's hash made right again: the folder reads, and is no longer what Kotlin wrote.
    // That is what `--fresh` and CI's drift check are for; here the pixels' own hash still has to hold.
    let dir = copy();
    let file = dir.path().join("specimen-dark-1x.json");
    let before = fs::read(&file).unwrap();
    let text = String::from_utf8(before.clone()).unwrap();
    let after = text.replacen("\"paperDrawn\":\"#000000\"", "\"paperDrawn\":\"#010101\"", 1).into_bytes();
    assert_ne!(before, after);
    fs::write(&file, &after).unwrap();
    rehash(dir.path(), &before, &after);
    assert!(Reference::read(dir.path()).unwrap_err().contains("the page came out"));

    // A swatch's colour, the same way.
    let dir = copy();
    let file = dir.path().join("specimen-material-2x.json");
    let before = fs::read(&file).unwrap();
    let text = String::from_utf8(before.clone()).unwrap();
    let after = text.replacen("\"drawn\":\"#FFFFFF\"", "\"drawn\":\"#FEFEFE\"", 1).into_bytes();
    assert_ne!(before, after);
    fs::write(&file, &after).unwrap();
    rehash(dir.path(), &before, &after);
    assert!(Reference::read(dir.path()).unwrap_err().contains("the swatch"));

    // A file nobody named.
    let dir = copy();
    fs::write(dir.path().join("specimen-light-3x.png"), b"x").unwrap();
    assert!(Reference::read(dir.path()).unwrap_err().contains("does not name it"));

    // A picture taken away, and a manifest that stops naming it.
    let dir = copy();
    let manifest = dir.path().join("manifest.json");
    let text = fs::read_to_string(&manifest).unwrap();
    let line = text.lines().find(|line| line.contains("\"name\":\"specimen-dark-high-2x\"")).unwrap().to_owned();
    fs::write(&manifest, text.replace(&format!("{line}\n"), "")).unwrap();
    assert!(Reference::read(dir.path()).unwrap_err().contains("a reference is exactly"));

    // A key this reader does not know: the format moved and the reader did not.
    let dir = copy();
    let file = dir.path().join("specimen-light-2x.json");
    let before = fs::read(&file).unwrap();
    let after = String::from_utf8(before.clone())
        .unwrap()
        .replacen("\"format\":1,", "\"format\":1,\n\"extra\":true,", 1)
        .into_bytes();
    fs::write(&file, &after).unwrap();
    rehash(dir.path(), &before, &after);
    assert!(Reference::read(dir.path()).unwrap_err().contains("unknown field"));
}

#[test]
fn the_classes_are_bounds_on_the_worst_pixel() {
    let class = Class::of_distance;
    assert_eq!(
        [class(0), class(1), class(32), class(33), class(64), class(65), class(255)],
        [Class::Equal, Class::Eighth, Class::Eighth, Class::Quarter, Class::Quarter, Class::Beyond, Class::Beyond]
    );
    assert!(Class::Equal < Class::Eighth && Class::Eighth < Class::Quarter && Class::Quarter < Class::Beyond);
    for word in ["equal", "eighth", "quarter", "beyond"] {
        assert_eq!(Class::of(word).unwrap().word(), word);
    }
    assert_eq!(Class::of("same"), None);
}

#[test]
fn a_picture_is_eight_bit_and_opaque_or_it_is_refused() {
    let picture = Picture::new(2, 1, vec![1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
    let again = Picture::decode(&picture.encode().unwrap()).unwrap();
    assert_eq!(picture, again);
    assert_eq!(again.rgb(1, 0), [4, 5, 6]);

    assert!(Picture::new(2, 1, vec![1, 2, 3, 255]).unwrap_err().contains("bytes of pixels"));
    assert!(Picture::new(1, 1, vec![1, 2, 3, 254]).unwrap_err().contains("not opaque"));
    assert!(Picture::decode(b"not a picture").unwrap_err().contains("not a PNG"));

    let encode = |color: png::ColorType, depth: png::BitDepth, data: &[u8]| {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
        encoder.set_color(color);
        encoder.set_depth(depth);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        bytes
    };
    assert_eq!(
        Picture::decode(&encode(png::ColorType::Rgb, png::BitDepth::Eight, &[7, 8, 9])).unwrap().rgb(0, 0),
        [7, 8, 9]
    );
    assert!(
        Picture::decode(&encode(png::ColorType::Rgb, png::BitDepth::Sixteen, &[0; 6]))
            .unwrap_err()
            .contains("bits a channel")
    );
    assert!(
        Picture::decode(&encode(png::ColorType::Grayscale, png::BitDepth::Eight, &[7]))
            .unwrap_err()
            .contains("write RGB or RGBA")
    );
    assert!(
        Picture::decode(&encode(png::ColorType::Rgba, png::BitDepth::Eight, &[1, 2, 3, 4]))
            .unwrap_err()
            .contains("not opaque")
    );
}

/// A candidate folder as a trial writes one: the twelve pictures, and beside each a sidecar of its own.
fn candidate_folder(reference: &Reference) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, shot) in &reference.shots {
        fs::write(dir.path().join(format!("{name}.png")), shot.picture.encode().unwrap()).unwrap();
        let lines: Vec<_> = shot
            .sidecar
            .lines
            .iter()
            .map(|line| {
                serde_json::json!({
                    "box": { "width": line.frame.width, "height": line.frame.height },
                    "measured": { "width": line.measured.width, "baseline": line.measured.baseline },
                })
            })
            .collect();
        let side = serde_json::json!({ "name": name, "renderer": { "name": "a test" }, "lines": lines });
        fs::write(dir.path().join(format!("{name}.json")), side.to_string()).unwrap();
    }
    dir
}

#[test]
fn a_candidate_is_read_from_its_folder_and_every_way_it_can_be_unreadable_is_that_pictures_failure() {
    let reference = reference();
    let dir = candidate_folder(&reference);
    let read = |dir: &Path| compare(&reference, &Candidate::read(dir, &reference));
    let failed = |report: &neue_specimen::compare::Report| -> Vec<String> {
        report
            .pictures
            .iter()
            .filter(|picture| !picture.problems.is_empty())
            .map(|picture| picture.name.clone())
            .collect()
    };
    let report = read(dir.path());
    assert!(report.passes(Class::Equal), "{:?}", report.problems().collect::<Vec<_>>());
    assert!(report.pictures.iter().all(|picture| picture.renderer["name"] == "a test" && picture.settings.is_empty()));

    // The committed reference is itself a readable candidate: a sidecar may say more than is read.
    assert!(read(&committed()).passes(Class::Equal));

    // No picture.
    fs::remove_file(dir.path().join("specimen-dark-1x.png")).unwrap();
    // A picture that is not a picture.
    fs::write(dir.path().join("specimen-dark-2x.png"), b"PNG").unwrap();
    // No sidecar.
    fs::remove_file(dir.path().join("specimen-light-1x.json")).unwrap();
    // A sidecar that is not JSON, and one that leaves out what is read.
    fs::write(dir.path().join("specimen-light-2x.json"), b"{").unwrap();
    fs::write(dir.path().join("specimen-material-1x.json"), br#"{"name":"specimen-material-1x","renderer":{}}"#)
        .unwrap();
    // Another picture's sidecar: the two files were mixed up.
    fs::copy(dir.path().join("specimen-material-high-1x.json"), dir.path().join("specimen-material-2x.json")).unwrap();
    // Another picture's pixels under this name: the looks were mixed up.
    fs::copy(dir.path().join("specimen-light-high-1x.png"), dir.path().join("specimen-dark-high-1x.png")).unwrap();
    let report = read(dir.path());
    assert_eq!(report.pictures.len(), 12);
    assert_eq!(
        failed(&report),
        [
            "specimen-dark-1x",
            "specimen-dark-2x",
            "specimen-dark-high-1x",
            "specimen-light-1x",
            "specimen-light-2x",
            "specimen-material-1x",
            "specimen-material-2x",
        ]
    );
    for picture in &report.pictures {
        let presence = picture.problems.iter().any(|problem| problem.level == Level::Presence);
        let named = failed(&report).iter().any(|failed| failed == &picture.name);
        if picture.name == "specimen-dark-high-1x" {
            assert!(!presence && picture.problems.iter().any(|problem| problem.level == Level::Tokens));
        } else if named {
            assert!(presence && picture.raster.is_none(), "{}", picture.name);
        } else {
            assert!(picture.is_equal(), "{}", picture.name);
        }
    }
    assert!(!report.passes(Class::Beyond));
}

#[test]
fn a_measure_a_toolkit_cannot_say_is_wrong_at_layout_and_its_pixels_are_still_compared() {
    let reference = reference();
    let dir = candidate_folder(&reference);
    let rewrite = |name: &str, change: &dyn Fn(&mut serde_json::Value)| {
        let file = dir.path().join(format!("{name}.json"));
        let mut side: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        change(&mut side["lines"][3]);
        fs::write(&file, side.to_string()).unwrap();
    };
    // JSON has no way to write "not a number", so a toolkit with no baseline writes null, or leaves it out.
    rewrite("specimen-light-1x", &|line| line["measured"]["baseline"] = serde_json::Value::Null);
    rewrite("specimen-light-2x", &|line| drop(line["measured"].as_object_mut().unwrap().remove("width")));
    rewrite("specimen-dark-1x", &|line| drop(line.as_object_mut().unwrap().remove("measured")));
    rewrite("specimen-dark-2x", &|line| drop(line.as_object_mut().unwrap().remove("box")));
    rewrite("specimen-material-1x", &|line| line["box"]["width"] = serde_json::json!(280.5));
    // Words where a number belongs is a sidecar that does not read.
    rewrite("specimen-material-2x", &|line| line["measured"]["width"] = serde_json::json!("wide"));
    let report = compare(&reference, &Candidate::read(dir.path(), &reference));
    let of = |name: &str| report.pictures.iter().find(|picture| picture.name == name).unwrap();
    for (name, said) in [
        ("specimen-light-1x", vec!["line 4: the render's layout says no baseline"]),
        ("specimen-light-2x", vec!["line 4: the render's layout says no width"]),
        (
            "specimen-dark-1x",
            vec!["line 4: the render's layout says no width", "line 4: the render's layout says no baseline"],
        ),
        ("specimen-dark-2x", vec!["line 4: the render says no height for its box"]),
    ] {
        let picture = of(name);
        assert_eq!(picture.problems.iter().map(|problem| problem.what.as_str()).collect::<Vec<_>>(), said, "{name}");
        assert!(picture.problems.iter().all(|problem| problem.level == Level::Layout), "{name}");
        assert_eq!(picture.class(), Some(Class::Equal), "{name}: its pixels are still compared");
        assert_eq!(picture.lines.len(), 8, "{name}");
    }
    // A box's width may be a fraction: only its height is compared.
    assert!(of("specimen-material-1x").is_equal());
    let unread = of("specimen-material-2x");
    assert!(unread.raster.is_none() && unread.problems.iter().all(|problem| problem.level == Level::Presence));
    assert!(!report.passes(Class::Beyond));
}

#[test]
fn a_ranking_counts_what_the_trials_rules_name() {
    let reference = reference();
    let nearest = Ranking {
        presence: 0,
        tokens: 0,
        layout: 0,
        layout_drawn: 0,
        layout_said: 0,
        over32: 0.0,
        over64: 0.0,
        mean: 0.0,
        class: Some(Class::Equal),
    };
    assert_eq!(compare(&reference, &Candidate::of(&reference)).ranking(), nearest);

    let dir = candidate_folder(&reference);
    let shot = |name: &str| &reference.shots[name];
    let draw = |name: &str, change: &dyn Fn(&mut Picture)| {
        let mut picture = shot(name).picture.clone();
        change(&mut picture);
        fs::write(dir.path().join(format!("{name}.png")), picture.encode().unwrap()).unwrap();
    };
    // Presence: one picture is not there.
    fs::remove_file(dir.path().join("specimen-dark-2x.png")).unwrap();
    // Tokens: one pixel of one swatch in each of two pictures, and nothing of any line.
    for name in ["specimen-dark-1x", "specimen-material-1x"] {
        let side = &shot(name).sidecar;
        let (left, top, _, _) = square(&side.swatches[0], side.density);
        draw(name, &|picture| {
            let [r, g, b] = picture.rgb(left, top);
            picture.set_rgb(left, top, [r ^ 1, g, b]);
        });
    }
    // Layout, in the picture: the first line three pixels to the right, so its ink's left and right are both off.
    let light = &shot("specimen-light-1x").sidecar;
    let (top, bottom) = band(&light.lines[0], light.density);
    draw("specimen-light-1x", &|picture| {
        for y in top..bottom {
            for x in (0..picture.width()).rev() {
                let from = if x >= 3 { picture.rgb(x - 3, y) } else { picture.rgb(0, y) };
                picture.set_rgb(x, y, from);
            }
        }
    });
    // Layout, in what the render said: a width that is off, and a baseline left out.
    let file = dir.path().join("specimen-light-2x.json");
    let mut side: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let width = side["lines"][5]["measured"]["width"].as_f64().unwrap();
    side["lines"][5]["measured"]["width"] = serde_json::json!(width + 9.0);
    side["lines"][6]["measured"]["baseline"] = serde_json::Value::Null;
    fs::write(&file, side.to_string()).unwrap();

    let report = compare(&reference, &Candidate::read(dir.path(), &reference));
    let ranking = report.ranking();
    assert_eq!((ranking.presence, ranking.tokens), (1, 2), "pictures with a problem at each: {ranking:?}");
    assert_eq!((ranking.layout, ranking.layout_drawn, ranking.layout_said), (4, 2, 2), "{ranking:?}");
    assert_eq!(ranking.class, None, "a picture was not compared");
    let total = report.raster();
    // The share is the count over the ink and nothing else: the same division, to the bit.
    let share = total.over[2] as f64 / total.ink as f64;
    assert!(total.over[2] > 0 && ranking.over32.total_cmp(&share).is_eq(), "{ranking:?}");
    assert!(ranking.over64 > 0.0 && ranking.over64 <= ranking.over32 && ranking.mean > 0.0, "{ranking:?}");

    // A report is read back as it was written: `cargo xtask specimen --rank` reads these names.
    let written = serde_json::to_value(ranking).unwrap();
    for key in ["presence", "tokens", "layout", "layoutDrawn", "layoutSaid", "over32", "over64", "mean", "class"] {
        assert!(written.get(key).is_some(), "{key} in {written}");
    }
    assert_eq!(serde_json::from_value::<Ranking>(written).unwrap(), ranking);
}

#[test]
fn the_first_number_that_differs_ranks_two_renders() {
    use std::cmp::Ordering::{Equal, Greater, Less};
    // presence, tokens, layout, over 32, over 64, the mean, the class: each as 0, 1 or 2, less being nearer.
    let of = |n: [u8; 7]| Ranking {
        presence: usize::from(n[0]),
        tokens: usize::from(n[1]),
        layout: usize::from(n[2]),
        layout_drawn: usize::from(n[2]),
        layout_said: 0,
        over32: f64::from(n[3]) / 10.0,
        over64: f64::from(n[4]) / 10.0,
        mean: f64::from(n[5]),
        class: Some([Class::Equal, Class::Eighth, Class::Quarter][usize::from(n[6])]),
    };
    for rule in 0..7 {
        // Level on every earlier rule, nearer on this one, and further on every later one.
        let mut nearer = [1; 7];
        let mut further = [1; 7];
        nearer[rule] = 0;
        for later in rule + 1..7 {
            nearer[later] = 2;
            further[later] = 0;
        }
        assert_eq!(of(nearer).order(&of(further)), Less, "rule {rule}");
        assert_eq!(of(further).order(&of(nearer)), Greater, "rule {rule}");
    }
    assert_eq!(of([1; 7]).order(&of([1; 7])), Equal);
    // How a layout's problems divide between the picture and the measures does not rank: their number does.
    let said = Ranking { layout_drawn: 0, layout_said: 1, ..of([1; 7]) };
    assert_eq!(of([1; 7]).order(&said), Equal);
    // A render with a picture that was not compared is behind every class.
    let uncompared = Ranking { class: None, ..of([1, 1, 1, 1, 1, 1, 2]) };
    assert_eq!(of([1, 1, 1, 1, 1, 1, 2]).order(&uncompared), Less);
    let beyond = Ranking { class: Some(Class::Beyond), ..of([1; 7]) };
    assert_eq!(beyond.order(&uncompared), Less);
}

#[test]
fn a_brief_says_what_to_draw_and_holds_none_of_kotlins_answers() {
    fn keys(value: &serde_json::Value, into: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => map.iter().for_each(|(key, value)| {
                into.push(key.clone());
                keys(value, into);
            }),
            serde_json::Value::Array(values) => values.iter().for_each(|value| keys(value, into)),
            _ => {}
        }
    }
    let reference = reference();
    let tokens: serde_json::Value =
        serde_json::from_slice(&fs::read(repository().join("fixtures/ui/tokens.json")).unwrap()).unwrap();
    for (name, shot) in &reference.shots {
        let brief = brief(shot, &tokens).unwrap();
        let mut found = Vec::new();
        keys(&brief, &mut found);
        for answer in ANSWERS {
            assert!(!found.iter().any(|key| key == answer), "{name}'s brief holds {answer:?}");
        }
        // Every answer of the sidecar is a key the brief was written to leave out: a new one would be let through.
        let mut whole = Vec::new();
        keys(&serde_json::from_slice(&shot.sidecar_bytes).unwrap(), &mut whole);
        let left_out: std::collections::BTreeSet<&str> =
            whole.iter().map(String::as_str).filter(|key| !found.iter().any(|kept| kept == key)).collect();
        let allowed: std::collections::BTreeSet<&str> =
            ANSWERS.into_iter().chain(["renderer", "left", "top", "baseline", "bottom", "sha256", "layout"]).collect();
        assert!(
            left_out.is_subset(&allowed),
            "{name}'s brief leaves out {:?}",
            left_out.difference(&allowed).collect::<Vec<_>>()
        );
        // And it is enough to draw from: what the reference was drawn with, and how each style sets its lines.
        assert_eq!(brief["name"], name.as_str());
        assert_eq!(
            brief["drawnWith"],
            serde_json::from_slice::<serde_json::Value>(&shot.sidecar_bytes).unwrap()["renderer"]
        );
        assert_eq!(brief["drawnWith"]["hinting"], "Slight");
        assert_eq!(brief["drawnWith"]["subpixelPositioning"], true);
        for style in brief["styles"].as_object().unwrap().values() {
            assert_eq!(style["lineHeightAlignment"], "center");
            assert_eq!(style["lineHeightTrim"], "none");
        }
        assert_eq!(brief["lines"].as_array().unwrap().len(), shot.sidecar.lines.len());
        assert_eq!(brief["swatches"].as_array().unwrap().len(), shot.sidecar.swatches.len());
        for (line, ours) in brief["lines"].as_array().unwrap().iter().zip(&shot.sidecar.lines) {
            assert_eq!(line["text"], ours.text.as_str());
            assert!(brief["styles"][&ours.style]["font"].is_string() && brief["tokens"][&ours.colour].is_string());
        }
        // No number in it is one Kotlin measured. A width with no fraction could be any number, so those are not
        // looked for, and the specimen has to keep at least one that can be.
        let text = brief.to_string();
        let widths: Vec<String> = shot
            .sidecar
            .lines
            .iter()
            .map(|line| line.measured.width.to_string())
            .filter(|width| width.contains('.'))
            .collect();
        assert!(!widths.is_empty(), "{name} has no measured width with a fraction to look for");
        for width in widths {
            assert!(!text.contains(&width), "{name}'s brief holds the measured width {width}");
        }
    }
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(neue_specimen::brief::write(&reference, &tokens, &dir.path().join("brief")).unwrap(), 12);
    assert_eq!(fs::read_dir(dir.path().join("brief")).unwrap().count(), 12);
}
