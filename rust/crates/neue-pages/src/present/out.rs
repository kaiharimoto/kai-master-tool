//! A talk written out for others (`SlideExport.kt`, `OfflineShow.kt`): a PDF with a page a slide, pictures of them, a thumbnail,
//! or a slideshow in one page that any browser opens. Each frame is drawn as a finished picture and pressed before the next is
//! asked for, so a long talk never holds a stack of pictures.

use neue_core::deck::untitled::in_a_file;
use std::fmt::Write as _;
use std::rc::Rc;

use neue_core::json::{self, Element as Json};
use neue_core::kotlin;
use neue_core::pdf::pdf_document::{PdfDocument, PdfImage};
use neue_core::present::play::present_show::{CompiledShow, Cursor};
use neue_core::present::present_model::Presentation;
use neue_core::ydk::deck_exports::base64;
use neue_core::ydk::deck_qr::Miniz;
use skia_safe::{EncodedImageFormat, Image};

use super::archive::zipped;

/// What is written (`ExportJob`'s kinds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A slideshow for a browser, with its reveals.
    Html,
    /// A page a slide.
    Pdf,
    /// A picture, or a zip of several.
    Png,
    /// One for a video.
    Thumbnail,
}

impl Kind {
    /// How large a frame is drawn.
    pub fn size(self) -> (i32, i32) {
        if self == Kind::Thumbnail { (1280, 720) } else { (1920, 1080) }
    }

    /// The moments of `show` it is made of, for the slides `which`: every build of a slideshow's, and each slide of the others'
    /// once all of its builds are done. A hidden slide is in no slideshow.
    pub fn frames(self, show: &CompiledShow, which: &[i32]) -> Vec<Cursor> {
        let slide = |at: i32| usize::try_from(at).ok().and_then(|i| Some((show.presentation.slides.get(i)?, i)));
        let mut frames = Vec::new();
        for at in which.iter().copied() {
            let Some((slide, i)) = slide(at) else { continue };
            let last = show.builds[i].count() - 1;
            match self {
                Kind::Html if slide.hidden => {}
                Kind::Html => frames.extend((0..=last).map(|step| Cursor::new(at, step))),
                _ => frames.push(Cursor::new(at, last)),
            }
        }
        frames
    }
}

/// `ProfileService.safeName(name)`: a name every system takes for a file's.
pub fn safe_name(name: &str) -> String {
    let plain: String = in_a_file(name).chars().map(|c| if "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let units: Vec<u16> = kotlin::trim(&plain).encode_utf16().take(122).collect();
    let name = String::from_utf16_lossy(&units);
    if name.is_empty() { "Presentation".into() } else { name }
}

/// The file as it grows (`SlideFile`).
#[derive(Debug)]
pub struct SlideFile {
    kind: Kind,
    /// The talk's name.
    name: String,
    /// Whether pictures were asked for by the several.
    several: bool,
    /// What was pressed: a picture a page, or a slideshow's text so far.
    pages: Vec<Vec<u8>>,
    text: String,
    first: Option<Cursor>,
}

impl SlideFile {
    /// `slides` of `p`, as `kind`.
    pub fn new(kind: Kind, p: &Presentation, slides: usize) -> Self {
        let mut text = String::new();
        if kind == Kind::Html {
            text.push_str(HEAD);
            text.push_str(&quoted(&p.name));
            text.push_str(",\"frames\":[");
        }
        SlideFile { kind, name: p.name.clone(), several: slides > 1, pages: Vec::new(), text, first: None }
    }

    /// The frame `at`, drawn.
    ///
    /// # Errors
    ///
    /// It could not be pressed.
    pub fn add(&mut self, at: Cursor, p: &Presentation, image: &Image) -> Result<(), String> {
        let begun = self.first.is_some();
        self.first.get_or_insert(at);
        let (format, what) = match self.kind {
            Kind::Html => (EncodedImageFormat::JPEG, "frame"),
            Kind::Pdf => (EncodedImageFormat::JPEG, "page"),
            Kind::Png | Kind::Thumbnail => (EncodedImageFormat::PNG, "picture"),
        };
        let pressed = image.encode(None, format, 95).ok_or_else(|| format!("Could not encode this {what}."))?;
        if self.kind != Kind::Html {
            self.pages.push(pressed.as_bytes().to_vec());
            return Ok(());
        }
        let slide = usize::try_from(at.slide).ok().and_then(|at| p.slides.get(at)).filter(|slide| !slide.hidden);
        let slide = slide.ok_or("A hidden slide is not for an audience.")?;
        let title =
            if kotlin::is_blank(&slide.title) { format!("Slide {}", at.slide + 1) } else { slide.title.clone() };
        let section = slide.section.as_deref().unwrap_or_default();
        let comma = if begun { "," } else { "" };
        let _ = write!(self.text, "{comma}[{},{},{},{},\"", at.slide, at.step, quoted(&title), quoted(section));
        self.text.push_str(&base64(pressed.as_bytes()));
        self.text.push_str("\"]");
        Ok(())
    }

    /// What it is called.
    pub fn file_name(&self) -> String {
        let (name, extension) = match self.kind {
            Kind::Html => (self.name.clone(), "html"),
            Kind::Pdf => (self.name.clone(), "pdf"),
            Kind::Thumbnail => (format!("{} thumbnail", self.name), "png"),
            Kind::Png if self.pages.len() == 1 => {
                (format!("{} slide {}", self.name, self.first.map_or(1, |at| at.slide + 1)), "png")
            }
            Kind::Png => (format!("{} slides", self.name), "zip"),
        };
        format!("{}.{extension}", safe_name(&name))
    }

    /// The whole of it, and how many pages it has.
    ///
    /// # Errors
    ///
    /// Nothing was put in it.
    pub fn finish(self) -> Result<Vec<u8>, String> {
        if self.first.is_none() {
            return Err("Nothing to export.".into());
        }
        match self.kind {
            Kind::Html => Ok((self.text + TAIL).into_bytes()),
            Kind::Pdf => {
                let mut pdf = PdfDocument::new(Some(Rc::new(Miniz)), &self.name, "Neue Master Tool");
                let (w, h) = Kind::Pdf.size();
                for page in self.pages {
                    let on = pdf.page(960.0, 540.0);
                    let image = Rc::new(PdfImage::jpeg(w, h, page));
                    pdf.draw_on(on).image(&image, 0.0, 0.0, 960.0, 540.0);
                }
                Ok(pdf.write())
            }
            Kind::Png if self.several => {
                let named = (1..).zip(self.pages).map(|(n, page)| (format!("slide {n:02}.png"), page));
                zipped(&named.collect::<Vec<_>>())
            }
            Kind::Png | Kind::Thumbnail => Ok(self.pages.concat()),
        }
    }
}

/// The page round a slideshow's frames, Kotlin's own (`OfflineShow.HEAD`, `TAIL`), held to it by `neue-lanes`.
pub const HEAD: &str = include_str!("offline/head.html");
/// What comes after them.
pub const TAIL: &str = include_str!("offline/tail.html");

/// `quote(s)`: a string of JSON that can neither end the script it stands in nor begin a tag.
fn quoted(s: &str) -> String {
    let text = json::write(&Json::string(s)).unwrap_or_else(|_| "\"\"".into());
    text.replace('<', "\\u003c").replace('>', "\\u003e").replace('&', "\\u0026")
}

#[cfg(test)]
mod tests {
    use neue_core::present::present_model::{Anim, Element, Slide};
    use skia_safe::{Color, surfaces};

    use super::*;

    fn drawn(kind: Kind) -> Image {
        let mut surface = surfaces::raster_n32_premul(kind.size()).expect("a surface");
        surface.canvas().clear(Color::from_rgb(200, 30, 30));
        surface.image_snapshot()
    }

    fn talk() -> Presentation {
        let built = Element { animations: vec![Anim::new("a")], ..Element::new("e", Element::TEXT) };
        let first = Slide {
            title: "Open </script><script>ignored()".into(),
            notes: "Private cue".into(),
            section: Some("A & B".into()),
            elements: vec![built],
            ..Slide::new("s1")
        };
        let hidden = Slide { title: "Unpublished".into(), hidden: true, ..Slide::new("s2") };
        Presentation { slides: vec![first, hidden, Slide::new("s3")], ..Presentation::new("p", "A/B: talk?") }
    }

    fn written(kind: Kind, slides: &[i32]) -> (String, Vec<u8>, usize) {
        let p = talk();
        let frames = kind.frames(&CompiledShow::new(p.clone()), slides);
        let mut file = SlideFile::new(kind, &p, slides.len());
        for at in &frames {
            file.add(*at, &p, &drawn(kind)).expect("pressed");
        }
        (file.file_name(), file.finish().expect("written"), frames.len())
    }

    #[test]
    fn an_offline_slideshow_has_no_notes_and_no_hidden_slide_and_cannot_break_out() {
        let (name, bytes, frames) = written(Kind::Html, &[0, 1, 2]);
        assert_eq!((name.as_str(), frames), ("A B  talk.html", 3), "a frame a build, and none of the hidden");
        let page = String::from_utf8(bytes).expect("text");
        assert!(page.contains("application/json") && page.contains("data:image/jpeg;base64"));
        for secret in ["</script><script>ignored", "Unpublished", "Private cue", "A & B"] {
            assert!(!page.contains(secret), "{secret}");
        }
        let from = page.find("id=\"show\">").expect("its frames") + 10;
        let held = &page[from..from + page[from..].find("</script>").expect("their end")];
        assert!(!held.contains(['<', '>', '&']), "no end of the script and no tag can be spelt in it");
        let held: serde_json::Value = serde_json::from_str(held).expect("json");
        assert_eq!(held["title"], "A/B: talk?");
        let open = "Open </script><script>ignored()";
        let told = held["frames"].as_array().expect("frames").iter();
        let told: Vec<_> = told.map(|f| (f[0].as_i64(), f[1].as_i64(), f[2].as_str(), f[3].as_str())).collect();
        let of = |slide, step, title, section| (Some(slide), Some(step), Some(title), Some(section));
        assert_eq!(told, [of(0, 0, open, "A & B"), of(0, 1, open, "A & B"), of(2, 0, "Slide 3", "")]);
        let mut file = SlideFile::new(Kind::Html, &talk(), 1);
        assert!(file.add(Cursor::new(1, 0), &talk(), &drawn(Kind::Html)).is_err(), "never a hidden one");
    }

    #[test]
    fn a_pdf_has_a_page_a_slide_sixteen_by_nine() {
        let (name, bytes, frames) = written(Kind::Pdf, &[0, 2]);
        let text = String::from_utf8_lossy(&bytes);
        assert_eq!((name.as_str(), frames), ("A B  talk.pdf", 2));
        assert_eq!(text.matches("/MediaBox [0 0 960.0 540.0]").count(), 2);
        assert_eq!(text.matches("/DCTDecode").count(), 2);
    }

    #[test]
    fn one_slide_is_a_picture_and_several_a_zip() {
        let (name, bytes, _) = written(Kind::Png, &[2]);
        assert!(name == "A B  talk  slide 3.png" && bytes.starts_with(b"\x89PNG"));
        let (name, bytes, _) = written(Kind::Thumbnail, &[0]);
        let image = Image::from_encoded(skia_safe::Data::new_copy(&bytes)).expect("a picture");
        assert_eq!((name.as_str(), image.width(), image.height()), ("A B  talk  thumbnail.png", 1280, 720));
        let (name, bytes, _) = written(Kind::Png, &[0, 2]);
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip");
        assert_eq!((name.as_str(), zip.len()), ("A B  talk  slides.zip", 2));
        assert_eq!(zip.by_index(1).expect("the second").name().expect("its name"), "slide 02.png");
        assert!(SlideFile::new(Kind::Pdf, &talk(), 1).finish().is_err());
    }

    #[test]
    fn a_name_is_one_any_system_takes() {
        assert_eq!(safe_name("  a<b>|c  "), "a b  c");
        assert_eq!(safe_name("???"), "Presentation");
        assert_eq!(safe_name(&"x".repeat(200)).len(), 122);
    }
}
