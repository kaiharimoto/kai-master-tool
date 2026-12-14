//! One toolkit's drawing of the type specimen: skia-safe, with SkParagraph, on a CPU raster surface.
//!
//! `trial-skia --brief <dir> --fonts <dir> --out <dir>` draws every `<name>.json` of the brief folder to
//! `<out>/<name>.png`, and writes what the toolkit's layout measured beside it as `<out>/<name>.json`.

mod brief;
mod draw;
mod freetype;

use brief::Brief;
use serde::Serialize;
use skia_safe::EncodedImageFormat;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use std::{env, fs};

const USAGE: &str = "usage: trial-skia --brief <dir> --fonts <dir> --out <dir>";

#[derive(Serialize)]
struct Sidecar<'a> {
    name: &'a str,
    renderer: &'a Renderer,
    settings: Vec<String>,
    lines: Vec<draw::Measures>,
}

#[derive(Serialize)]
struct Renderer {
    name: String,
    version: String,
}

fn main() -> ExitCode {
    // The program is given three folders and is steered by nothing else. The libraries under the toolkit do read
    // the environment, though: the system's FreeType takes FREETYPE_PROPERTIES as it starts, and ICU takes its
    // default locale from LC_ALL, LC_MESSAGES or LANG. So the environment is emptied before anything of theirs
    // runs. This is the program's first statement, and no other thread exists yet.
    for (name, _) in env::vars_os() {
        unsafe { env::remove_var(name) };
    }
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Draws every brief of the folder. False when a picture could not be drawn, or not as its brief asks.
fn run() -> Result<bool, String> {
    let [briefs, fonts, out] = folders()?;
    fs::create_dir_all(&out).map_err(|error| format!("{}: {error}", out.display()))?;
    let entries = fs::read_dir(&briefs).map_err(|error| format!("{}: {error}", briefs.display()))?;
    let mut briefs: Vec<PathBuf> = entries.filter_map(|entry| Some(entry.ok()?.path())).collect();
    briefs.retain(|path| path.extension().is_some_and(|extension| extension == "json"));
    briefs.sort();
    let freetype = freetype::version().unwrap_or_else(|| "of a version it does not say".into());
    let renderer = Renderer {
        name: "skia-safe: SkParagraph on a CPU raster surface".into(),
        version: format!(
            "skia-safe {}, Skia m{}, the system's FreeType {freetype}",
            env!("SKIA_SAFE_VERSION"),
            skia_safe::MILESTONE
        ),
    };
    let mut all_as_asked = !briefs.is_empty();
    for brief in &briefs {
        let name = brief.file_stem().unwrap_or_default().to_string_lossy();
        let faults = picture(brief, &fonts, &out, &name, &renderer).unwrap_or_else(|why| vec![why]);
        for fault in &faults {
            eprintln!("{name}: {fault}");
        }
        all_as_asked &= faults.is_empty();
    }
    Ok(all_as_asked)
}

/// The three folders of the command line: the brief's, the fonts', the output's.
fn folders() -> Result<[PathBuf; 3], String> {
    let mut found = [None, None, None];
    let mut arguments = env::args_os().skip(1);
    while let Some(flag) = arguments.next() {
        let place = ["--brief", "--fonts", "--out"].iter().position(|known| flag == *known).ok_or(USAGE)?;
        found[place] = Some(PathBuf::from(arguments.next().ok_or(USAGE)?));
    }
    let [Some(brief), Some(fonts), Some(out)] = found else { return Err(USAGE.into()) };
    Ok([brief, fonts, out])
}

/// Draws one brief and writes its picture and its sidecar. What comes back is what in the picture is not as the
/// brief asks: nothing, when all is well.
fn picture(brief: &Path, fonts: &Path, out: &Path, name: &str, renderer: &Renderer) -> Result<Vec<String>, String> {
    let json = fs::read(brief).map_err(|error| error.to_string())?;
    let brief: Brief = serde_json::from_slice(&json).map_err(|error| error.to_string())?;
    // Start-up, not drawing: the font files are read and their typefaces made before the clock starts. They are
    // made anew for every picture, so that no picture's time depends on the pictures before it: Skia keeps the
    // glyphs it has rasterised by typeface, and SkParagraph keeps the text it has shaped in the font collection.
    let fonts = draw::Fonts::load(&brief, fonts)?;
    let started = Instant::now();
    let mut drawn = draw::picture(&brief, &fonts)?;
    let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
    println!("{name} {milliseconds:.3} ms");

    // Skia's own PNG encoder, on the surface's pixels as they are.
    let pixels = drawn.surface.peek_pixels().ok_or("the surface's pixels cannot be read")?;
    let png = pixels.encode(EncodedImageFormat::PNG, None).ok_or("the picture could not be encoded as PNG")?;
    fs::write(out.join(format!("{name}.png")), png).map_err(|error| error.to_string())?;

    let with = &brief.drawn_with;
    let mut settings = draw::settings(&brief)?;
    settings.push(format!(
        "the engine: could not be the reference's. This is {}; the brief's drawnWith is {}, Skia {}, Skiko {}.",
        renderer.version, with.name, with.skia, with.skiko
    ));
    let sidecar = Sidecar { name: &brief.name, renderer, settings, lines: drawn.lines };
    let mut json = serde_json::to_string_pretty(&sidecar).map_err(|error| error.to_string())?;
    json.push('\n');
    fs::write(out.join(format!("{name}.json")), json).map_err(|error| error.to_string())?;
    Ok(drawn.faults)
}
