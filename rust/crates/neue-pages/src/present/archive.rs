//! A talk as one file (`ProfileArchive.kt`): the outline an assistant writes (`profile.json` with its artwork) and the travel
//! copy (`presentation.json` with its own pictures). Both are read by one bounded reader. Nothing is unpacked, no name in the
//! file becomes a name on the disk, and what does not match exactly is refused whole.

use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};

use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Map};
use neue_core::present::present_codec::{self, geometry};
use neue_core::present::present_model::{Presentation, Slide};
use neue_core::present::profile_plan::{ProfilePage, ProfilePlan, Unread, image_key, picture_cards, picture_names};
use neue_core::present::stage::slide_camera;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};

use super::files::{media_name, valid_media};
use super::holder::drawable;
use crate::faces;

/// A travel copy's extension.
pub const EXT: &str = "neuepresent";
const PROFILE: &str = "profile.json";
const DOCUMENT: &str = "presentation.json";
const ARTWORK: &str = "artwork/";
const MEDIA: &str = "media/";
const MEGABYTE: usize = 1024 * 1024;
const JSON_MAX: usize = 8 * MEGABYTE;
const IMAGE_MAX: usize = 16 * MEGABYTE;
/// The most a file may be, and all of what is in it.
pub const LIMIT: usize = 96 * MEGABYTE;
const FILES: usize = 512;
/// The kinds of picture a presentation may have (`PICTURE_EXTENSIONS`).
const PICTURES: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

/// `Json { explicitNulls = false }`: a travel copy is read exactly. The editor's own reader may leave a broken slide out.
const STRICT: Config = Config { explicit_nulls: false, ..Config::DEFAULT };

/// What a file held (`ProfileArchive.Input`).
#[derive(Debug)]
pub struct Input {
    /// The talk.
    pub talk: Talk,
    /// Its pictures, by the names it has for them.
    pub assets: Vec<(String, Vec<u8>)>,
}

/// An outline to be made into a talk, or a talk.
#[derive(Debug)]
pub enum Talk {
    /// `profile.json`.
    Plan(Box<ProfilePlan>),
    /// `presentation.json`.
    Document(Box<Presentation>),
}

fn require(holds: bool, why: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(why()) }
}

fn extension(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(_, extension)| extension)
}

impl Input {
    /// `keys()`: what each picture is kept as.
    ///
    /// # Errors
    ///
    /// A picture whose extension no picture may have.
    pub fn keys(&self) -> Result<Map<String, String>, String> {
        let kept = |(key, bytes): &(String, Vec<u8>)| match self.talk {
            Talk::Plan(_) => Ok((key.clone(), media_name(bytes, extension(key))?)),
            Talk::Document(_) => Ok((key.clone(), key.clone())),
        };
        self.assets.iter().map(kept).collect::<Result<_, String>>().map(Map)
    }
}

fn distinct<T: Ord>(all: impl Iterator<Item = T>) -> bool {
    let mut seen = BTreeSet::new();
    all.into_iter().all(|one| seen.insert(one))
}

/// `validate(p)`.
fn validate(p: &Presentation) -> Result<(), String> {
    require(p.version == 1, || "This presentation needs a different version of Present.".into())?;
    require(!kotlin::is_blank(&p.name) && (1..=500).contains(&p.slides.len()), || {
        "Choose a named presentation with 1 to 500 slides.".into()
    })?;
    require(distinct(p.slides.iter().map(|slide| &slide.id)), || "Two slides have the same ID.".into())?;
    let sound = |slide: &Slide| {
        !kotlin::is_blank(&slide.id)
            && slide.elements.len() <= 500
            && slide.elements.iter().all(|e| !kotlin::is_blank(&e.id) && e.cards.len() <= 500)
            && distinct(slide.elements.iter().map(|e| &e.id))
    };
    for (i, slide) in (1..).zip(&p.slides) {
        require(sound(slide), || format!("Check the items on slide {i}."))?;
    }
    let cards: BTreeSet<i32> = picture_cards(p).into_iter().collect();
    let pinned: BTreeSet<i32> = p.card_media.0.iter().map(|(id, _)| *id).collect();
    require(cards.len() <= FILES && pinned == cards, || {
        "Some prints are missing. Attach all card pictures and export again.".into()
    })?;
    let named = |name: &String| valid_media(name) && PICTURES.contains(&extension(name));
    require(picture_names(p).iter().all(named), || "A picture name is invalid.".into())
}

/// `checkPicture(bytes, name)`: one that can be drawn, and is no larger than one may be.
fn check_picture(bytes: &[u8], name: &str) -> Result<(), String> {
    require((1..=IMAGE_MAX).contains(&bytes.len()), || format!("Use a picture up to 16 MB for {name}."))?;
    // Its size first: none too large is ever decoded.
    let size = faces::size(bytes).ok_or_else(|| format!("Could not read {name}."))?;
    require(drawable(size), || format!("Resize {name} to at most 8192 pixels per side and 24 megapixels."))?;
    require(faces::pixels(bytes).is_some(), || format!("Could not decode {name}."))
}

/// The names in the file's own list, in its order, a name that is there twice told twice.
fn names(bytes: &[u8], start: u64) -> Vec<String> {
    let mut at = usize::try_from(start).unwrap_or(usize::MAX);
    let mut names = Vec::new();
    let short = |at: usize| Some(usize::from(u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?])));
    while bytes.get(at..).is_some_and(|rest| rest.starts_with(b"PK\x01\x02")) {
        let (Some(name), Some(extra), Some(comment)) = (short(at + 28), short(at + 30), short(at + 32)) else { break };
        let Some(said) = bytes.get(at + 46..at + 46 + name) else { break };
        names.push(String::from_utf8_lossy(said).into_owned());
        at += 46 + name + extra + comment;
    }
    names
}

/// What is in the file, by name, every name and size checked first.
fn entries(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let broken = |why: &dyn std::fmt::Display| format!("The file could not be read. {why}");
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|why| broken(&why))?;
    let names = names(bytes, archive.central_directory_start());
    require(names.len() <= FILES + 2, || "Too many pictures.".into())?;
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total = 0;
    for path in names {
        let mut entry = archive.by_name(&path).map_err(|why| broken(&why))?;
        if path == MEDIA || path == ARTWORK {
            require(entry.size() == 0, || "Unexpected directory data.".into())?;
            continue;
        }
        let json = path == PROFILE || path == DOCUMENT;
        let art = path.strip_prefix(ARTWORK).is_some_and(image_key);
        let kept = path.strip_prefix(MEDIA).is_some_and(valid_media);
        require(json || art || kept, || {
            "Choose a file with profile.json and artwork, or an exported travel copy.".into()
        })?;
        require(entries.iter().all(|(there, _)| *there != path), || format!("Duplicate entry {path}."))?;
        let most = (if json { JSON_MAX } else { IMAGE_MAX }).min(LIMIT - total);
        let mut held = Vec::new();
        // What it says of its size is not believed: no more than there is room for is ever read.
        let room = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
        (&mut entry).take(room).read_to_end(&mut held).map_err(|why| broken(&why))?;
        require(held.len() <= most, || format!("The archive exceeds the file limit at {path}."))?;
        total += held.len();
        entries.push((path, held));
    }
    Ok(entries)
}

fn text(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|_| "The file is not text.".to_string())
}

fn plan(text: &str) -> Result<ProfilePlan, String> {
    ProfilePlan::read(text).map_err(|why| match why {
        Unread::Json(why) => why.to_string(),
        Unread::Refused(why) => why,
    })
}

/// `read(bytes)`: an outline by itself, or a file of either kind.
///
/// # Errors
///
/// What is wrong with it, in words. Nothing of it is taken then.
pub fn read(bytes: &[u8]) -> Result<Input, String> {
    require((1..=LIMIT).contains(&bytes.len()), || "Choose a profile or travel file up to 96 MB.".into())?;
    if !bytes.starts_with(b"PK") {
        require(bytes.len() <= JSON_MAX, || "Choose a profile outline up to 8 MB.".into())?;
        let raw = text(bytes.to_vec())?;
        let begins: String = raw.chars().take(160).collect();
        require(!begins.contains("neue-brief/1"), || {
            "This is an assistant brief. Import the edited startingPlan as a .profile.json file.".into()
        })?;
        return Ok(Input { talk: Talk::Plan(Box::new(plan(&raw)?)), assets: Vec::new() });
    }
    let mut entries = entries(bytes)?;
    let mut taken = |name: &str| {
        let at = entries.iter().position(|(path, _)| path == name)?;
        Some(text(entries.remove(at).1))
    };
    let (outline, document) = (taken(PROFILE).transpose()?, taken(DOCUMENT).transpose()?);
    let (talk, prefix, expected) = match (outline, document) {
        (Some(outline), None) => {
            let plan = plan(&outline)?;
            let pictures = plan.pages.iter().flat_map(ProfilePage::pictures).cloned().collect();
            (Talk::Plan(Box::new(plan)), ARTWORK, pictures)
        }
        (None, Some(document)) => {
            let p: Presentation = kotlinx::decode(&document, &STRICT).map_err(|why| why.to_string())?;
            validate(&p)?;
            let pictures = picture_names(&p);
            (Talk::Document(Box::new(p)), MEDIA, pictures)
        }
        _ => return Err("Use one profile outline or one travel copy.".into()),
    };
    let needed: Vec<String> = expected.iter().map(|name| format!("{prefix}{name}")).collect();
    if let Some(missing) = needed.iter().find(|path| entries.iter().all(|(there, _)| there != *path)) {
        return Err(format!("Missing {missing}."));
    }
    if let Some((unused, _)) = entries.iter().find(|(path, _)| !needed.contains(path)) {
        return Err(format!("Unused file {unused}."));
    }
    for (path, bytes) in &entries {
        if matches!(talk, Talk::Document(_)) {
            let name = media_name(bytes, extension(path))?;
            require(*path == format!("{prefix}{name}"), || {
                format!("Damaged picture {path}. Export the travel copy again.")
            })?;
        }
        check_picture(bytes, path)?;
    }
    let talk = match talk {
        Talk::Document(p) => Talk::Document(Box::new(slide_camera::fold(geometry::sane_all(*p)))),
        plan @ Talk::Plan(_) => plan,
    };
    let assets = entries.into_iter().map(|(path, bytes)| (path[prefix.len()..].to_string(), bytes)).collect();
    Ok(Input { talk, assets })
}

/// `pack(p, load)`: `p` and the pictures it draws, and nothing else of the library's: no guide, no recording, no path.
///
/// # Errors
///
/// What it lacks, or what is too large.
pub fn pack(p: &Presentation, load: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    validate(p)?;
    let mut pictures = picture_names(p);
    pictures.sort_unstable();
    require(pictures.len() <= FILES, || "Too many pictures for one travel file.".into())?;
    let json = present_codec::encode(p).map_err(|why| why.to_string())?.into_bytes();
    let mut total = json.len();
    require(total <= JSON_MAX, || "The presentation exceeds 8 MB of text.".into())?;
    let mut entries = vec![(DOCUMENT.to_string(), json)];
    for key in &pictures {
        let bytes = load(key).ok_or_else(|| format!("Could not read {key}."))?;
        total += bytes.len();
        require(total <= LIMIT, || "Reduce picture sizes to fit 96 MB.".into())?;
        require(media_name(&bytes, extension(key)).is_ok_and(|name| name == *key), || {
            format!("Damaged picture {key}.")
        })?;
        check_picture(&bytes, key)?;
        entries.push((format!("{MEDIA}{key}"), bytes));
    }
    let out = zipped(&entries)?;
    require(out.len() <= LIMIT, || "The travel file exceeds 96 MB.".into())?;
    Ok(out)
}

/// Files in a zip, with no time of theirs in it, so the same talk is the same file.
///
/// # Errors
///
/// The library's own, which writing to memory does not have.
pub(super) fn zipped(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    for (name, bytes) in entries {
        zip.start_file(name.as_str(), options).map_err(|why| why.to_string())?;
        zip.write_all(bytes).map_err(|why| why.to_string())?;
    }
    zip.finish().map(Cursor::into_inner).map_err(|why| why.to_string())
}

#[cfg(test)]
mod tests {
    use neue_core::present::present_model::{DeckSnapshot, Element, Fill};
    use skia_safe::{Color, EncodedImageFormat, surfaces};

    use super::*;

    fn picture(size: (i32, i32), red: u8) -> Vec<u8> {
        let mut surface = surfaces::raster_n32_premul(size).expect("a surface");
        surface.canvas().clear(Color::from_rgb(red, 16, 16));
        let image = surface.image_snapshot();
        image.encode(None, EncodedImageFormat::PNG, None).expect("a png").as_bytes().to_vec()
    }

    /// `ProfileArchiveTest`'s talk, its card's print and its background.
    fn talk() -> (Presentation, [(String, Vec<u8>); 2]) {
        let pictures = [picture((4, 6), 255), picture((4, 6), 1)];
        let kept = pictures.map(|bytes| (media_name(&bytes, "png").expect("a name"), bytes));
        let first = Slide {
            title: "Open </script><script>ignored()".into(),
            notes: "Private cue".into(),
            background: Some(Fill { media: Some(kept[1].0.clone()), ..Fill::solid("@bg") }),
            elements: vec![Element { cards: vec![1], ..Element::new("e", Element::CARD) }],
            ..Slide::new("s1")
        };
        let hidden = Slide { title: "Unpublished".into(), hidden: true, ..Slide::new("s2") };
        let deck = DeckSnapshot { deck_id: Some("desk-deck".into()), main: vec![1], ..DeckSnapshot::new() };
        let p = Presentation {
            deck: Some(deck),
            slides: vec![first, hidden],
            card_media: Map(vec![(1, kept[0].0.clone())]),
            ..Presentation::new("desk", "A private talk </script>")
        };
        (p, kept)
    }

    fn load(kept: &[(String, Vec<u8>)]) -> impl Fn(&str) -> Option<Vec<u8>> {
        move |key| kept.iter().find(|(name, _)| name == key).map(|(_, bytes)| bytes.clone())
    }

    fn file(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let entries: Vec<_> = entries.iter().map(|(name, bytes)| ((*name).to_string(), bytes.to_vec())).collect();
        zipped(&entries).expect("a file")
    }

    #[test]
    fn an_exact_travel_copy_opens_without_a_deck_or_a_cache() {
        let (p, kept) = talk();
        let packed = pack(&p, &load(&kept)).expect("packed");
        assert_eq!(packed, pack(&p, &load(&kept)).expect("packed again"), "no time of its own is in it");
        let input = read(&packed).expect("read");
        let keys = input.keys().expect("its keys");
        assert!(keys.0.iter().all(|(key, name)| key == name));
        let Talk::Document(read) = input.talk else { panic!("a talk") };
        assert_eq!(*read, p);
        let mut assets = input.assets;
        let mut kept = kept.to_vec();
        assets.sort();
        kept.sort();
        assert_eq!(assets, kept);
    }

    /// Most sites give a WebP, which Skia does not read here and the app does (B1588).
    #[test]
    fn a_picture_that_is_a_webp_travels_too() {
        const WEBP: &[u8] = include_bytes!("../../tests/answers/webp/lossy-alpha.webp");
        let (p, [print, _]) = talk();
        let name = media_name(WEBP, "webp").expect("a name");
        let p = Presentation {
            slides: vec![Slide {
                background: Some(Fill { media: Some(name.clone()), ..Fill::solid("@bg") }),
                ..p.slides[0].clone()
            }],
            ..p
        };
        let kept = [print, (name.clone(), WEBP.to_vec())];
        let input = read(&pack(&p, &load(&kept)).expect("packed")).expect("read");
        assert!(input.assets.contains(&(name.clone(), WEBP.to_vec())));
        // Cut short it says so, as any other does.
        let cut = [kept[0].clone(), (media_name(&WEBP[..120], "webp").expect("a name"), WEBP[..120].to_vec())];
        let mut half = p.clone();
        half.slides[0].background = Some(Fill { media: Some(cut[1].0.clone()), ..Fill::solid("@bg") });
        assert!(pack(&half, &load(&cut)).expect_err("cut short").contains(&cut[1].0));
    }

    #[test]
    fn what_is_damaged_or_lacking_or_not_asked_for_is_refused() {
        let (p, kept) = talk();
        let bare = Presentation { card_media: Map(Vec::new()), ..p.clone() };
        assert!(pack(&bare, &load(&kept)).expect_err("no prints").contains("prints are missing"));
        assert!(pack(&p, &load(&kept[..1])).expect_err("one not there").contains("Could not read"));
        let wrong = [(kept[0].0.clone(), kept[1].1.clone()), kept[1].clone()];
        assert!(pack(&p, &load(&wrong)).expect_err("another's").contains("Damaged picture"));
        let json = present_codec::encode(&p).expect("its text");
        let [art, ground] = [0, 1].map(|i: usize| format!("{MEDIA}{}", kept[i].0));
        let refused = |entries: &[(&str, &[u8])], why: &str| {
            let said = read(&file(entries)).expect_err(why);
            assert!(said.contains(why), "{said:?} is not {why:?}");
        };
        let (saved, main, back) =
            ((DOCUMENT, json.as_bytes()), (art.as_str(), &kept[0].1[..]), (ground.as_str(), &kept[1].1[..]));
        assert!(read(&file(&[saved, main, back])).is_ok());
        refused(&[saved, main], "Missing media/");
        refused(&[saved, main, (back.0, main.1)], "Damaged picture");
        // A folder may be named, and holds nothing itself.
        assert!(read(&file(&[saved, (MEDIA, b""), (ARTWORK, b""), main, back])).is_ok());
        refused(&[saved, (MEDIA, b"hidden"), main, back], "Unexpected directory data.");
        refused(&[saved, main, back, ("../outside", main.1)], "Choose a file with profile.json");
        refused(&[saved, main, back, ("media/0123456789abcdfe.png", main.1)], "Unused file");
        refused(&[(DOCUMENT, br#"{"name":"lost","id":"p","slides":[3]}"#)], "");
        refused(&[(PROFILE, &vec![b' '; JSON_MAX + 1])], "exceeds the file limit");
        refused(&[main], "Use one profile outline or one travel copy.");
        refused(&[saved, (PROFILE, b"{}")], "");
        let unknown = json.replacen('{', "{\"later\":1,", 1);
        refused(&[(DOCUMENT, unknown.as_bytes()), main, back], "later");
    }

    #[test]
    fn a_name_that_is_there_twice_is_refused() {
        let (p, kept) = talk();
        let packed = pack(&p, &load(&kept)).expect("packed");
        // The second picture called what the first is, in both places a zip names it.
        let (from, to) = (kept[0].0.as_bytes(), kept[1].0.as_bytes());
        let mut twice = packed.clone();
        for at in 0..packed.len() - from.len() {
            if packed[at..].starts_with(from) && packed[at - MEDIA.len()..].starts_with(MEDIA.as_bytes()) {
                twice[at..at + to.len()].copy_from_slice(to);
            }
        }
        assert!(read(&twice).expect_err("twice").contains("Duplicate entry"));
    }

    #[test]
    fn an_outline_and_its_named_artwork_need_no_code() {
        let art = picture((4, 6), 255);
        let page = ProfilePage { title: "Guide".into(), image: "reading.png".into(), ..ProfilePage::new("picture") };
        let plan = ProfilePlan::new("desk", "Tour", vec![page]);
        let json = plan.write().expect("its text");
        let input = read(&file(&[(PROFILE, json.as_bytes()), ("artwork/reading.png", &art)])).expect("read");
        assert_eq!(input.keys().expect("its keys").0[0], ("reading.png".into(), media_name(&art, "png").expect("one")));
        assert!(matches!(input.talk, Talk::Plan(read) if *read == plan));
        assert!(matches!(read(json.as_bytes()).expect("alone").talk, Talk::Plan(read) if *read == plan));
        let with = |bytes: &[u8]| read(&file(&[(PROFILE, json.as_bytes()), ("artwork/reading.png", bytes)]));
        assert!(with(&picture((8193, 1), 1)).expect_err("too long").contains("8192"));
        assert!(with(&[0]).expect_err("no picture").contains("Could not read"));
        let other = file(&[(PROFILE, json.as_bytes()), ("artwork/reading.png", &art), ("other.txt", b"")]);
        assert!(read(&other).is_err());
        let brief = br#"{"format": "neue-brief/1"}"#;
        assert!(read(brief).expect_err("a brief").contains("assistant brief"));
        assert!(read(&[]).is_err() && read(b"PK").is_err());
    }
}
