//! `GuideArtwork.kt`: the art packs a custom home is drawn with, `guide-art/<id>.zip` in the data folder, each called by the
//! SHA-256 of its bytes. A pack is one ZIP and stays one: nothing in it ever becomes a path of its own, and only what is
//! asked for is kept in memory. A guide names its pack; the pack never names a guide.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};

use neue_core::kotlin;
use neue_core::sync::sha256;
use neue_profile::DataRoot;

/// Where they are.
pub const DIR: &str = "guide-art";

const PACK_LIMIT: usize = 24 * 1024 * 1024;
const DECODED_LIMIT: usize = 40 * 1024 * 1024;
const ENTRY_LIMIT: usize = 128;
const POSTERS: [&str; 4] = ["poster.webp", "poster.png", "poster.jpg", "poster.jpeg"];
const DEPTH: &str = "depth.png";
const TUNER: &str = "tuner.html";
const TYPES: &str = "html htm css js mjs json glsl vert frag wgsl wasm bin glb gltf obj mtl png webp jpeg jpg svg gif avif \
                     ico woff woff2 ttf otf webm mp4 m4v mp3 ogg oga wav m4a aac flac opus txt vtt";
const EXPANDED: &str = "Expanded artwork exceeds 40 MiB.";
const NOT_AN_IMAGE: &str = "Choose a valid PNG, WebP or JPEG image.";

/// Why a pack was not taken or not read, in the words said to the person.
pub type Said<T> = Result<T, String>;

/// What a pack holds, by its path in it.
pub type Files = BTreeMap<String, Vec<u8>>;

fn said<T>(words: &str) -> Said<T> {
    Err(words.to_string())
}

fn holds(ok: bool, words: &str) -> Said<()> {
    if ok { Ok(()) } else { said(words) }
}

fn root_file(name: &str) -> bool {
    POSTERS.contains(&name) || ["index.html", TUNER, DEPTH].contains(&name)
}

/// Whether `id` is a pack's: 64 small hexadecimal digits.
#[must_use]
pub fn is_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn path(id: &str) -> Said<String> {
    holds(is_id(id), "Choose an imported art pack.")?;
    Ok(format!("{DIR}/{id}.zip"))
}

/// Whether the pack called `id` is here, whole.
#[must_use]
pub fn installed(root: &DataRoot, id: &str) -> bool {
    export(root, id).is_ok()
}

/// Whether it carries its own tuner.
#[must_use]
pub fn has_tuner(root: &DataRoot, id: &str) -> bool {
    let nothing = |_: &str| false;
    export(root, id).and_then(|bytes| unpack(&bytes, &nothing)).is_ok_and(|files| files.contains_key(TUNER))
}

/// The bytes of the pack called `id`, exactly those it was called by.
///
/// # Errors
///
/// It is not here, or has changed.
pub fn export(root: &DataRoot, id: &str) -> Said<Vec<u8>> {
    let bytes = root.read(&path(id)?).map_err(|_| "Import this guide\u{2019}s art pack on this device.".to_string())?;
    holds((1..=PACK_LIMIT).contains(&bytes.len()), "The saved art pack has an invalid size.")?;
    holds(digest(&bytes) == id, "The saved art pack has changed.")?;
    Ok(bytes)
}

/// The same, for another of the person's devices: one put here by hand is looked through before it is shared.
///
/// # Errors
///
/// It is not here, has changed, or is no pack.
pub fn export_synced(root: &DataRoot, id: &str) -> Said<Vec<u8>> {
    let bytes = export(root, id)?;
    unpack(&bytes, &|leaf| POSTERS.contains(&leaf) || leaf == DEPTH)?;
    Ok(bytes)
}

/// The pack called `id` as another device sent it, taken in under that name alone.
///
/// # Errors
///
/// It is not the one of that name, or nothing a pack may be.
pub fn install_synced(root: &DataRoot, id: &str, bytes: &[u8]) -> Said<()> {
    holds(is_id(id), "Invalid guide artwork reference.")?;
    holds((1..=PACK_LIMIT).contains(&bytes.len()), "Choose a nonempty file up to 24 MiB.")?;
    holds(digest(bytes) == id, "Guide artwork did not match the book.")?;
    install(root, bytes, "art.zip").map(drop)
}

/// The still cover of the pack.
///
/// # Errors
///
/// The pack cannot be read, or has none.
pub fn poster(root: &DataRoot, id: &str) -> Said<Vec<u8>> {
    let mut images = unpack(&export(root, id)?, &|leaf| POSTERS.contains(&leaf))?;
    let found = POSTERS.iter().find_map(|name| images.remove(*name));
    found.ok_or_else(|| "This art pack has no still cover.".to_string())
}

/// Every file of the pack; none for a guide with no pack.
///
/// # Errors
///
/// The pack cannot be read.
pub fn files(root: &DataRoot, id: &str) -> Said<Files> {
    if kotlin::is_blank(id) { Ok(Files::new()) } else { unpack(&export(root, id)?, &|_| true) }
}

/// The picture in the pack called `name`, beside a paragraph; none where there is no such picture, or it is not one.
#[must_use]
pub fn illustration(root: &DataRoot, id: &str, name: &str) -> Option<Vec<u8>> {
    let wanted = kotlin::lowercase(name);
    illustration_in(&unpack(&export(root, id).ok()?, &|leaf| leaf == wanted).ok()?, name)
}

/// The same in a pack's files already read.
#[must_use]
pub fn illustration_in(files: &Files, name: &str) -> Option<Vec<u8>> {
    let small = kotlin::lowercase(name);
    let kind = small.rsplit_once('.').map_or(small.as_str(), |(_, kind)| kind);
    if name.contains(['/', '\\']) || !["png", "jpg", "jpeg", "webp"].contains(&kind) {
        return None;
    }
    files.get(name).filter(|bytes| check_image(&small, bytes).is_ok()).cloned()
}

/// A pack, or one file as a pack of its own, taken in; what it is called.
///
/// # Errors
///
/// It is nothing a pack may be, in the words said to the person.
pub fn install(root: &DataRoot, bytes: &[u8], name: &str) -> Said<String> {
    holds((1..=PACK_LIMIT).contains(&bytes.len()), "Choose a nonempty file up to 24 MiB.")?;
    let kind = kotlin::lowercase(name.rsplit_once('.').map_or("", |(_, kind)| kind));
    let pack = match kind.as_str() {
        "zip" => bytes.to_vec(),
        "html" | "htm" => wrap("index.html", bytes)?,
        "png" | "webp" | "jpg" | "jpeg" => wrap(&format!("poster.{kind}"), bytes)?,
        _ => return said("Choose a ZIP, HTML, PNG, WebP or JPEG file."),
    };
    holds(pack.len() <= PACK_LIMIT, "The art pack must fit in 24 MiB.")?;
    let id = digest(&pack);
    let place = path(&id)?;
    root.file_path(&place).map_err(|why| why.to_string())?;
    if !root.is_none(&place) {
        // Never in the place of another file, even one of this name.
        export(root, &id)?;
        return Ok(id);
    }
    unpack(&pack, &|leaf| POSTERS.contains(&leaf) || leaf == DEPTH)?;
    root.create_dir(DIR).and_then(|()| root.write(&place, &pack)).map_err(|why| why.to_string())?;
    Ok(id)
}

fn wrap(name: &str, bytes: &[u8]) -> Said<Vec<u8>> {
    let made = || {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(name, zip::write::SimpleFileOptions::default())?;
        zip.write_all(bytes)?;
        Ok::<_, zip::result::ZipError>(zip.finish()?.into_inner())
    };
    made().map_err(|_| "The art pack could not be made.".to_string())
}

/// How many entries the end of a ZIP says it has.
fn entries(bytes: &[u8]) -> Option<usize> {
    let end = bytes.windows(4).rposition(|four| four == b"PK\x05\x06")?;
    let count = bytes.get(end + 10..end + 12)?;
    Some(usize::from(u16::from_le_bytes([count[0], count[1]])))
}

/// Whether the head of a file, `start` bytes into a ZIP, says of it what the ZIP's own directory does. One written as it
/// went leaves its sum and its size to come after it.
fn agrees(bytes: &[u8], start: u64, name: &[u8], (sum, size): (u32, u64)) -> bool {
    let head = || {
        let head = bytes.get(usize::try_from(start).ok()?..)?;
        let short = |at: usize| Some(u16::from_le_bytes(head.get(at..at + 2)?.try_into().ok()?));
        let long = |at: usize| Some(u32::from_le_bytes(head.get(at..at + 4)?.try_into().ok()?));
        let own = head.get(30..30 + usize::from(short(26)?))?;
        let later = short(6)? & 8 != 0;
        Some(own == name && (later || long(14)? == sum && u64::from(long(22)?) == size))
    };
    head() == Some(true)
}

/// The names in a pack and the bytes of those `wanted` by the end of their path. What is thrown away is counted too, and
/// the folder a computer compressed is taken off the front.
fn unpack(bytes: &[u8], wanted: &dyn Fn(&str) -> bool) -> Said<Files> {
    const COMPLETE: &str = "Choose a complete art pack with at least one file.";
    let broken = |_: zip::result::ZipError| COMPLETE.to_string();
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
    holds((1..=ENTRY_LIMIT).contains(&archive.len()), "An art pack holds up to 128 entries.")?;
    // Two entries of one name are read as one: the pack's own count tells.
    let once = entries(bytes) == Some(archive.len());
    holds(once, "Too many files or repeated names in the art pack.")?;
    let (mut names, mut files, mut room) = (BTreeSet::new(), Files::new(), DECODED_LIMIT);
    let mut order = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(broken)?;
        let told = (entry.crc32(), entry.size());
        holds(agrees(bytes, entry.header_start(), entry.name_raw(), told), COMPLETE)?;
        let name = entry.name().map_err(broken)?.into_owned();
        let name = name.strip_suffix('/').unwrap_or(&name).to_string();
        let once = names.insert(kotlin::lowercase(&name));
        holds(once, "Too many files or repeated names in the art pack.")?;
        let segments = (1..=512).contains(&kotlin::length(&name)) && name.split('/').all(valid_segment);
        holds(segments, "Use relative asset names without dot segments.")?;
        let leaf = kotlin::lowercase(name.rsplit_once('/').map_or(name.as_str(), |(_, leaf)| leaf));
        let own = name.rsplit_once('/').map_or(name.as_str(), |(_, leaf)| leaf);
        let skip = entry.is_dir() || name.starts_with("__MACOSX/") || own == ".DS_Store" || own == "Thumbs.db";
        let kind = leaf.rsplit_once('.').map_or("", |(_, kind)| kind);
        holds(skip || TYPES.split(' ').any(|t| t == kind), "Unsupported file in the art pack.")?;
        // As it is, whatever its own directory says of it.
        let mut content = Vec::new();
        let most = u64::try_from(room + 1).unwrap_or(u64::MAX);
        let read = entry.take(most).read_to_end(&mut content).map_err(|_| "The art pack is incomplete.".to_string())?;
        holds(read <= room, EXPANDED)?;
        room -= read;
        if !skip {
            order.push(name.clone());
            files.insert(name, if wanted(&leaf) { content } else { Vec::new() });
        }
    }
    let Some(first) = order.first() else { return said(COMPLETE) };
    let folder = format!("{}/", first.split('/').next().unwrap_or_default());
    let inside = |name: &str| name.strip_prefix(&folder).map(kotlin::lowercase);
    let strip =
        order.iter().all(|n| n.starts_with(&folder)) && order.iter().filter_map(|n| inside(n)).any(|n| root_file(&n));
    let mut out = Files::new();
    for name in order {
        let content = files.remove(&name).unwrap_or_default();
        let path = if strip { name[folder.len()..].to_string() } else { name };
        let small = kotlin::lowercase(&path);
        out.insert(if root_file(&small) { small } else { path }, content);
    }
    for name in POSTERS.into_iter().chain([DEPTH]).filter(|name| wanted(name)) {
        if let Some(content) = out.get(name) {
            check_image(name, content)?;
        }
    }
    Ok(out)
}

fn valid_segment(segment: &str) -> bool {
    !kotlin::is_blank(segment)
        && !segment.ends_with(['.', ' '])
        && !segment.contains(|c: char| c.is_control() || "\\:?#%<>\"|*".contains(c))
}

/// How large a picture says it is, before anything decodes it.
fn check_image(name: &str, bytes: &[u8]) -> Said<()> {
    let at = |i: usize| bytes.get(i).copied().map(u32::from);
    let big = |i: usize| Some(at(i)? * 256 + at(i + 1)?);
    let little = |i: usize| Some(at(i)? + at(i + 1)? * 256);
    let tag = |i: usize| bytes.get(i..i + 4).unwrap_or_default();
    holds(bytes.len() >= 24, NOT_AN_IMAGE)?;
    let size = match name.rsplit_once('.').map(|(_, kind)| kind) {
        Some("png") => {
            let png = bytes.starts_with(b"\x89PNG\r\n\x1a\n") && tag(12) == b"IHDR";
            let long = |i: usize| Some((big(i)? << 16) + big(i + 2)?);
            if png { long(16).zip(long(20)) } else { None }
        }
        Some("webp") if bytes.len() >= 30 && tag(0) == b"RIFF" && tag(8) == b"WEBP" => match tag(12) {
            b"VP8 " => little(26).map(|w| w & 16383).zip(little(28).map(|h| h & 16383)),
            b"VP8L" => {
                let high = || Some((little(22)? >> 6) | ((at(24)? & 15) << 10));
                little(21).map(|w| 1 + (w & 16383)).zip(high().map(|h| 1 + h))
            }
            b"VP8X" => {
                let side = |low: usize, high: usize| Some(1 + little(low)? + (at(high)? << 16));
                side(24, 26).zip(side(27, 29))
            }
            _ => None,
        },
        Some("webp") => None,
        _ => jpeg_size(bytes),
    };
    let (w, h) = size.ok_or_else(|| NOT_AN_IMAGE.to_string())?;
    let fits = (1..=8192).contains(&w) && (1..=8192).contains(&h) && w * h <= 16_777_216;
    holds(fits, "Keep each poster or depth map within 8192 pixels per side and 16 megapixels.")
}

/// A JPEG's size, read from its frame's header.
fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let big = |i: usize| Some(u32::from(*bytes.get(i)?) * 256 + u32::from(*bytes.get(i + 1)?));
    if big(0)? != 0xffd8 {
        return None;
    }
    let mut i = 2;
    while i + 9 <= bytes.len() && bytes[i] == 0xff {
        let code = bytes[i + 1];
        if code == 0xff {
            i += 1;
            continue;
        }
        if (0xc0..=0xcf).contains(&code) && ![0xc4, 0xc8, 0xcc].contains(&code) {
            return big(i + 7).zip(big(i + 5));
        }
        let length = big(i + 2)?;
        if length < 2 || code == 0xda || code == 0xd9 {
            return None;
        }
        i += usize::try_from(length).ok()? + 2;
    }
    None
}

fn digest(bytes: &[u8]) -> String {
    sha256::hex(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &[u8] = b"<p>A cover</p>";

    fn pack(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in entries {
            if name.ends_with('/') {
                zip.add_directory(*name, zip::write::SimpleFileOptions::default()).expect("a folder");
            } else {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).expect("an entry");
                zip.write_all(bytes).expect("its bytes");
            }
        }
        zip.finish().expect("a pack").into_inner()
    }

    /// The head of a PNG `w` by `h`, which is all that is read of one here.
    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        out.extend(w.to_be_bytes());
        out.extend(h.to_be_bytes());
        out
    }

    fn jpeg() -> Vec<u8> {
        let mut out = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 11, 8, 0, 3, 0, 2];
        out.resize(32, 0);
        out
    }

    fn with(test: impl Fn(&DataRoot)) {
        let scratch = DataRoot::scratch().expect("a folder");
        test(scratch.root());
    }

    #[test]
    fn a_folder_s_pack_is_kept_as_it_came_and_read_without_its_wrapper() {
        with(|root| {
            let png = png(2, 3);
            let of = pack(&[
                ("Example/", b""),
                ("Example/index.html", HTML),
                ("Example/TUNER.html", HTML),
                ("Example/static/modules/paint.mjs", b"export default 1"),
                ("Example/poster.png", &png),
                ("Example/depth.png", &png),
            ]);
            let id = install(root, &of, "component.zip").expect("taken");
            assert_eq!(install(root, &of, "other-name.ZIP"), Ok(id.clone()));
            assert_eq!(root.list(DIR).expect("the folder"), [format!("{id}.zip")]);
            assert!(installed(root, &id) && has_tuner(root, &id));
            assert_eq!((export(root, &id), poster(root, &id)), (Ok(of), Ok(png)));
            let files = files(root, &id).expect("its files");
            assert_eq!(files["index.html"], HTML);
            assert_eq!(files["static/modules/paint.mjs"], b"export default 1");
        });
    }

    #[test]
    fn a_picture_beside_a_paragraph_is_checked_as_the_cover_is() {
        with(|root| {
            let (photo, cover) = (jpeg(), png(2, 3));
            let of = pack(&[
                ("poster.png", &cover),
                ("sample.jpg", &photo),
                ("bad.png", HTML),
                ("large.png", &png(65_538, 3)),
                ("nested/photo.jpg", &photo),
                ("index.html", HTML),
            ]);
            let id = install(root, &of, "art.zip").expect("taken");
            assert_eq!(poster(root, &id), Ok(cover));
            assert_eq!(illustration(root, &id, "sample.jpg"), Some(photo));
            for name in ["bad.png", "large.png", "missing.png", "index.html", "nested/photo.jpg"] {
                assert_eq!(illustration(root, &id, name), None, "{name}");
            }
        });
    }

    #[test]
    fn a_pack_with_two_files_of_one_name_is_refused_as_kotlin_refuses_it() {
        let mut twice = pack(&[("index.html", HTML), ("tuner.html", HTML)]);
        with(|root| assert!(install(root, &twice, "art.zip").is_ok()));
        let at: Vec<usize> = (0..twice.len() - 10).filter(|i| &twice[*i..*i + 10] == b"tuner.html").collect();
        assert_eq!(at.len(), 2, "beside the file and in the directory");
        // Its head alone changed, the pack's two halves disagree.
        let mut halved = twice.clone();
        halved[at[0]..at[0] + 10].copy_from_slice(b"other.html");
        with(|root| assert!(install(root, &halved, "art.zip").is_err()));
        for at in at {
            twice[at..at + 10].copy_from_slice(b"index.html");
        }
        with(|root| assert!(install(root, &twice, "art.zip").is_err()));
    }

    #[test]
    fn one_file_is_a_pack_of_its_own() {
        with(|root| {
            assert_eq!(files(root, ""), Ok(Files::new()));
            let id = install(root, HTML, "Component.HTML").expect("taken");
            assert_eq!(files(root, &id).expect("its files")["index.html"], HTML);
            assert!(!has_tuner(root, &id) && poster(root, &id).is_err());
            for (name, bytes) in [("Image.png", png(4, 4)), ("Image.jpeg", jpeg())] {
                let one = install(root, &bytes, name).expect("taken");
                assert_eq!(poster(root, &one), Ok(bytes));
            }
        });
    }

    #[test]
    fn nothing_that_could_leave_the_pack_or_swell_past_it_is_taken() {
        with(|root| {
            let paths = ["../a.js", "source/../b.css", "./c.mjs", "a//b.png", "c:\\art.png", "%2e%2e/a.txt", "bad.exe"];
            for path in paths {
                assert!(install(root, &pack(&[(path, HTML)]), "test.zip").is_err(), "{path}");
            }
            let twice = pack(&[("index.html", HTML), ("INDEX.HTML", HTML)]);
            let whole = pack(&[("nested/index.html", HTML)]);
            let many: Vec<(String, &[u8])> = (0..129).map(|i| (format!("{i}.js"), HTML)).collect();
            let many: Vec<(&str, &[u8])> = many.iter().map(|(n, b)| (n.as_str(), *b)).collect();
            let chunk = vec![0; 1024 * 1024];
            let swells: Vec<String> = (0..41).map(|i| format!("{i}.bin")).collect();
            let swells: Vec<(&str, &[u8])> = swells.iter().map(|n| (n.as_str(), &chunk[..])).collect();
            for (what, bytes, name) in [
                ("twice", twice, "test.zip"),
                ("cut short", whole[..whole.len() - 8].to_vec(), "broken.zip"),
                ("no depth", pack(&[("depth.png", HTML)]), "bad.zip"),
                ("too wide", png(65_538, 3), "wide.png"),
                ("unknown", png(2, 3), "unknown.bin"),
                ("empty", Vec::new(), "empty.html"),
                ("large", vec![0; PACK_LIMIT + 1], "large.zip"),
                ("many", pack(&many), "many.zip"),
                ("swells", pack(&swells), "expanded.zip"),
            ] {
                assert!(install(root, &bytes, name).is_err(), "{what}");
            }
            assert!(root.list(DIR).unwrap_or_default().is_empty());
        });
    }

    #[test]
    fn a_name_that_is_no_pack_s_is_never_a_path_and_a_changed_pack_is_left_alone() {
        with(|root| {
            for id in ["../elsewhere", "file:///file.zip", &"f".repeat(64), &"A".repeat(64)] {
                assert!(!installed(root, id) && !has_tuner(root, id) && export(root, id).is_err(), "{id}");
            }
            let id = install(root, HTML, "cover.html").expect("taken");
            root.write(&format!("{DIR}/{id}.zip"), &[1, 2]).expect("changed");
            assert!(!installed(root, &id) && install(root, HTML, "cover.html").is_err());
            assert_eq!(root.read(&format!("{DIR}/{id}.zip")).expect("the file"), [1, 2]);
        });
    }
}
