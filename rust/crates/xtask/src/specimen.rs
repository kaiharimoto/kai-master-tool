//! `cargo xtask specimen`: Kotlin's picture of the type and the looks, and a render held to it.
//!
//! With no argument it reads `fixtures/ui/specimen` whole, holds it to `fixtures/ui/tokens.json` and to the font
//! files in the tree, and runs the controls: candidates that are wrong on purpose, each of which the comparison has
//! to answer as expected (`--controls` lists what each one found). Then:
//!
//! - `--brief <folder>`: writes what a trial is handed, one file a picture: what to draw, and nothing Kotlin
//!   measured or drew.
//! - `--fresh <folder>`: a folder the studio has just written (`tools/shoot.sh --specimen=r0 --out=<folder>`) must
//!   hold the same pixels and the same measures as the committed one. Kotlin against Kotlin is exact.
//! - `--candidate <folder> --require <class>`: a render's twelve pictures against the reference. It fails unless
//!   nothing is wrong below the raster and no picture's text is further off than `<class>` (`equal`, `eighth`,
//!   `quarter`, or `beyond` to take any raster), or, with `bounded`, unless the text is within R3's bound
//!   (`neue_specimen::BOUND_ANY` and the two beside it). With no argument, the bound's two controls are judged too:
//!   the skia trial at Compose's settings must be within it, and at a wrong text contrast must not. `--report <file>` writes every number; `--differences <folder>`
//!   writes each picture's differences as a picture.
//! - `--rank <report>...`: reports written by `--report`, in the order `rust/trials/README.md` ranks renders by.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use neue_specimen::compare::{Candidate, Class, Ranking, Report, compare};
use neue_specimen::control;
use neue_specimen::picture::Picture;
use neue_specimen::reference::Reference;
use neue_specimen::{INK_EDGE_PX, LEVELS, WIDTH_DP};
use serde_json::{Value, json};

use crate::args::{Args, Takes};
use crate::repository;

/// How the studio writes a fresh folder.
const HOW: &str = "tools/shoot.sh --specimen=r0 --out=<a new folder>";

/// The controls there have to be at least: fewer means the list was emptied, and "all noticed" of nothing is nothing.
const MIN_CONTROLS: usize = 40;

/// The faults the studio draws on purpose. A reference without one of them was not written by today's studio.
const FAULTS: [&str; 3] = ["fallback", "token", "weights"];

pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read(
        "specimen",
        args,
        &[
            ("--controls", Takes::Nothing),
            ("--brief", Takes::One),
            ("--fresh", Takes::One),
            ("--candidate", Takes::One),
            ("--require", Takes::One),
            ("--report", Takes::One),
            ("--differences", Takes::One),
            ("--rank", Takes::Several),
        ],
    )?;
    for option in ["--require", "--report", "--differences"] {
        args.only_with("specimen", option, "--candidate")?;
    }
    let root = repository();
    let dir = root.join("fixtures/ui/specimen");
    let reference = Reference::read(&dir)
        .map_err(|why| format!("specimen: the reference in {} is refused: {why}", dir.display()))?;
    let tokens_file = root.join("fixtures/ui/tokens.json");
    let tokens: Value = fs::read(&tokens_file)
        .map_err(|e| format!("{}: {e}", tokens_file.display()))
        .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", tokens_file.display())))?;
    reference
        .check_tokens(&tokens, &root.join("app/table/src/commonMain/composeResources/font"))
        .map_err(|why| format!("specimen: the reference is not drawn with today's tokens and fonts: {why}\nDraw it again: tools/shoot.sh --specimen=r0"))?;
    let renderer = &reference.shots.values().next().expect("twelve pictures").sidecar.renderer;
    println!(
        "specimen: {} pictures and {} wrong ones, drawn at {} by {} (Skia {}, {} hinting) on {}",
        reference.shots.len(),
        reference.controls.len(),
        &reference.manifest.commit[..reference.manifest.commit.len().min(8)],
        text(renderer, "name"),
        text(renderer, "skia"),
        text(renderer, "hinting"),
        text(renderer, "os"),
    );
    println!(
        "specimen: the reference is whole, and its tokens and fonts are the ones Kotlin holds in fixtures/ui/tokens.json"
    );

    let faults: BTreeSet<&str> = reference.controls.iter().map(|wrong| wrong.fault.as_str()).collect();
    if faults != BTreeSet::from(FAULTS) {
        return Err(format!(
            "specimen: the reference's wrong pictures are {faults:?}, and the studio draws {FAULTS:?}"
        ));
    }
    let outcomes = control::run(&reference);
    let missed: Vec<_> = outcomes.iter().filter(|outcome| !outcome.noticed).collect();
    for outcome in &missed {
        eprintln!("specimen: control \"{}\": expected {}, found {}", outcome.name, outcome.expected, outcome.found);
    }
    if args.has("--controls") {
        for outcome in &outcomes {
            println!("  {}: {}", outcome.name, outcome.found);
        }
    }
    println!("specimen: controls: {} of {} answered as expected", outcomes.len() - missed.len(), outcomes.len());
    if !missed.is_empty() || outcomes.len() < MIN_CONTROLS {
        return Err(format!(
            "specimen: {} controls were not answered as expected, of {} (at least {MIN_CONTROLS} are run)",
            missed.len(),
            outcomes.len()
        ));
    }

    bound_controls(&reference)?;

    if let Some(folder) = args.one("--brief") {
        let written = neue_specimen::brief::write(&reference, &tokens, Path::new(folder))?;
        println!(
            "specimen: {written} briefs in {folder}: what to draw and what it was drawn with, and none of Kotlin's answers"
        );
    }
    if let Some(fresh) = args.one("--fresh") {
        fresh_is_the_same(&reference, &crate::fresh(fresh, &dir, HOW)?)?;
    }
    if let Some(folder) = args.one("--candidate") {
        held(&args, folder, &reference)?;
    }
    if let Some(reports) = args.several("--rank") {
        rank(reports)?;
    }
    Ok(())
}

/// R3's bound, held to its two controls (`fixtures/ui/bound/`): the skia trial at Compose's own settings is within
/// it, and the same trial at a text contrast of 0.3, the nearest wrong setting measured, is not. A bound that let the
/// wrong one through, or refused the right one, would mean nothing.
fn bound_controls(reference: &Reference) -> Result<(), String> {
    let folder = repository().join("fixtures/ui/bound");
    for (name, within) in [("compose-settings", true), ("contrast-0.3", false)] {
        let candidate = Candidate::read(&folder.join(name), reference);
        let report = compare(reference, &candidate);
        let total = report.raster();
        let said =
            format!("{name}: mean {:.2} levels, {} of {} ink pixels differ", total.mean(), total.over[0], total.ink);
        if report.within_bound() != within {
            return Err(format!(
                "specimen: the bound's control {said}, and is {} the bound, which it must not be",
                if within { "outside" } else { "within" }
            ));
        }
        println!(
            "specimen: bound control {said}: {} the bound, as it must be",
            if within { "within" } else { "outside" }
        );
    }
    Ok(())
}

/// A render's pictures against the reference: every number printed, written with `--report`, drawn with
/// `--differences`, and refused unless it is within the class `--require` names.
fn held(args: &Args, folder: &str, reference: &Reference) -> Result<(), String> {
    let renderer = &reference.shots.values().next().expect("twelve pictures").sidecar.renderer;
    let word = args.one("--require").ok_or(
        "specimen: --candidate needs --require <equal|eighth|quarter|beyond|bounded>: say how near it has to be",
    )?;
    let bounded = word == "bounded";
    let require = if bounded {
        Class::Beyond
    } else {
        Class::of(word)
            .ok_or_else(|| format!("specimen: --require {word}: one of equal, eighth, quarter, beyond, bounded"))?
    };
    let candidate = Candidate::read(Path::new(folder), reference);
    let report = compare(reference, &candidate);
    let passes = if bounded { report.within_bound() } else { report.passes(require) };
    print(&report);
    if let Some(file) = args.one("--report") {
        let whole = json!({
            "reference": { "commit": reference.manifest.commit, "renderer": renderer },
            "candidate": folder,
            "require": word,
            "passes": passes,
            "bound": { "any": neue_specimen::BOUND_ANY, "over64": neue_specimen::BOUND_OVER_64, "mean": neue_specimen::BOUND_MEAN },
            "class": report.class().map(Class::word),
            "levels": LEVELS,
            "tolerances": { "widthDp": WIDTH_DP, "baselineDp": neue_specimen::BASELINE_DP, "inkEdgePx": INK_EDGE_PX, "inkLevel": neue_specimen::INK_LEVEL },
            "ranking": report.ranking(),
            "total": report.raster(),
            "pictures": report.pictures,
        });
        let text = serde_json::to_string_pretty(&whole).map_err(|e| format!("the report: {e}"))?;
        fs::write(file, text + "\n").map_err(|e| format!("{file}: {e}"))?;
    }
    if let Some(out) = args.one("--differences") {
        differences(reference, &candidate, Path::new(out))?;
    }
    if !passes {
        return Err(format!("specimen: {folder} is not within \"{word}\" of the reference"));
    }
    println!("specimen: {folder} is within \"{word}\" of the reference");
    Ok(())
}

/// One report as `--report` wrote it: what the ranking reads of it.
struct Ranked {
    name: String,
    require: String,
    passes: bool,
    ranking: Ranking,
}

/// Reads the reports and prints them nearest first.
fn rank(files: &[String]) -> Result<(), String> {
    if files.is_empty() {
        return Err("specimen: --rank needs the reports to rank, as --report wrote them".to_owned());
    }
    let mut ranked = Vec::new();
    for file in files {
        let whole: Value = fs::read(file)
            .map_err(|e| format!("{file}: {e}"))
            .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|e| format!("{file}: {e}")))?;
        let ranking = whole
            .get("ranking")
            .cloned()
            .ok_or_else(|| format!("{file}: no ranking in it; it was not written by --report"))
            .and_then(|value| serde_json::from_value::<Ranking>(value).map_err(|e| format!("{file}: {e}")))?;
        let passes =
            whole.get("passes").and_then(Value::as_bool).ok_or_else(|| format!("{file}: it does not say passes"))?;
        let name = Path::new(file).file_stem().and_then(|stem| stem.to_str()).unwrap_or(file).to_owned();
        ranked.push(Ranked { name, require: text(&whole, "require").to_owned(), passes, ranking });
    }
    ranked.sort_by(|a, b| a.ranking.order(&b.ranking).then_with(|| a.name.cmp(&b.name)));
    let wide = ranked.iter().map(|one| one.name.len()).max().unwrap_or(0).max(6);
    println!(
        "{:<4} {:<wide$} {:>8} {:>6} {:>6} {:>14} {:>8} {:>8} {:>6} {:>8}",
        "rank", "render", "presence", "tokens", "layout", "(drawn + said)", ">32", ">64", "mean", "class"
    );
    let mut place = 0;
    for (i, one) in ranked.iter().enumerate() {
        // Two renders with every number the same share a place.
        if i == 0 || ranked[i - 1].ranking.order(&one.ranking).is_ne() {
            place = i + 1;
        }
        let r = &one.ranking;
        println!(
            "{:<4} {:<wide$} {:>8} {:>6} {:>6} {:>14} {:>7.2}% {:>7.2}% {:>6.2} {:>8}  asked {}: {}",
            place,
            one.name,
            r.presence,
            r.tokens,
            r.layout,
            format!("({} + {})", r.layout_drawn, r.layout_said),
            r.over32 * 100.0,
            r.over64 * 100.0,
            r.mean,
            r.class.map_or("none", Class::word),
            one.require,
            if one.passes { "reached" } else { "not reached" },
        );
    }
    Ok(())
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("?")
}

/// A folder the studio has just written holds the same pixels and the same sidecars as the committed one.
fn fresh_is_the_same(reference: &Reference, dir: &Path) -> Result<(), String> {
    let fresh = Reference::read(dir)
        .map_err(|why| format!("specimen: the fresh folder {} is refused: {why}", dir.display()))?;
    let mut different = Vec::new();
    for (name, shot) in &reference.shots {
        let theirs = &fresh.shots[name];
        if theirs.picture != shot.picture {
            different.push(format!("{name}: its pixels"));
        }
        if theirs.sidecar_bytes != shot.sidecar_bytes {
            different.push(format!("{name}: its sidecar"));
        }
    }
    for wrong in &reference.controls {
        let same = fresh.controls.iter().any(|theirs| {
            theirs.fault == wrong.fault
                && theirs.shot.picture == wrong.shot.picture
                && theirs.shot.sidecar_bytes == wrong.shot.sidecar_bytes
        });
        if !same {
            different.push(format!("the wrong picture \"{}\"", wrong.fault));
        }
    }
    if !different.is_empty() {
        return Err(format!(
            "specimen: what Kotlin draws today is not the committed reference:\n  {}\nIf the change was meant, draw it again into fixtures/ui/specimen and commit it: tools/shoot.sh --specimen=r0",
            different.join("\n  ")
        ));
    }
    println!(
        "specimen: {} holds the same {} pictures, pixel for pixel, and the same measures",
        dir.display(),
        fresh.shots.len() + fresh.controls.len()
    );
    Ok(())
}

fn print(report: &Report) {
    println!(
        "{:<28} {:>8} {:>4} {:>7} {:>7} {:>7} {:>7} {:>7} {:>6} {:>11}  below the raster",
        "picture", "raster", "max", ">0", ">8", ">32", ">64", ">128", "mean", "ink mass"
    );
    for picture in &report.pictures {
        let wrong = match picture.problems.len() {
            0 => "nothing wrong".to_owned(),
            n => format!("{n} wrong: {}", picture.problems[0].what),
        };
        let ratios = picture.lines.iter().map(neue_specimen::compare::LineReport::mass_ratio);
        let mass = format!(
            "{:.2}-{:.2}",
            ratios.clone().fold(f64::INFINITY, f64::min),
            ratios.fold(f64::NEG_INFINITY, f64::max)
        );
        match &picture.raster {
            Some(raster) => println!(
                "{:<28} {:>8} {:>4} {:>7} {:>7} {:>7} {:>7} {:>7} {:>6.2} {:>11}  {wrong}",
                picture.name,
                raster.class().word(),
                raster.max,
                raster.over[0],
                raster.over[1],
                raster.over[2],
                raster.over[3],
                raster.over[4],
                raster.mean(),
                mass,
            ),
            None => println!("{:<28} {:>8}  {wrong}", picture.name, "none"),
        }
    }
    let total = report.raster();
    let problems = report.problems().count();
    let suspect: Vec<String> = report
        .pictures
        .iter()
        .flat_map(|picture| {
            picture
                .lines
                .iter()
                .filter(|line| line.weight_suspect())
                .map(move |line| format!("{} line {} ({:.2})", picture.name, line.line, line.mass_ratio()))
        })
        .collect();
    if !suspect.is_empty() {
        println!(
            "ink mass nearer the family's other cut than the right one, or a text gamma of its own, on {} lines: {}",
            suspect.len(),
            suspect.join(", ")
        );
    }
    println!(
        "all: {} problems below the raster; raster {}; of {} pixels of ink, {} differ at all, {} by more than 32, {} by more than 64; mean {:.2} levels",
        problems,
        report.class().map_or("not compared", Class::word),
        total.ink,
        total.over[0],
        total.over[2],
        total.over[3],
        total.mean(),
    );
    let ranking = report.ranking();
    println!(
        "ranking: {} pictures wrong at presence and {} at tokens; {} problems of layout ({} in the pictures, {} in what the render measured); {:.2}% of the ink over 32 levels and {:.2}% over 64; mean {:.2} levels; class {}",
        ranking.presence,
        ranking.tokens,
        ranking.layout,
        ranking.layout_drawn,
        ranking.layout_said,
        ranking.over32 * 100.0,
        ranking.over64 * 100.0,
        ranking.mean,
        ranking.class.map_or("none", Class::word),
    );
}

/// Each picture's differences as a picture: black where the two agree, lighter the further apart, four times over
/// so that a difference of 64 levels is white.
fn differences(reference: &Reference, candidate: &Candidate, out: &Path) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (name, shot) in &reference.shots {
        let Some(Ok((theirs, _))) = candidate.shots.get(name) else { continue };
        let ours = &shot.picture;
        if (theirs.width(), theirs.height()) != (ours.width(), ours.height()) {
            continue;
        }
        let mut rgba = Vec::with_capacity((ours.width() as usize) * (ours.height() as usize) * 4);
        for y in 0..ours.height() {
            for x in 0..ours.width() {
                let level = neue_specimen::picture::distance(ours.rgb(x, y), theirs.rgb(x, y)).saturating_mul(4);
                rgba.extend([level, level, level, 255]);
            }
        }
        let bytes = Picture::new(ours.width(), ours.height(), rgba)?.encode()?;
        let file = out.join(format!("{name}.png"));
        fs::write(&file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(())
}
