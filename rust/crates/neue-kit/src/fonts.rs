//! Instrument Sans, Neue UI's one family, in its two cuts. The files are the Kotlin app's own
//! (`app/table/src/commonMain/composeResources/font/`), carried inside the program, and held by a test to the size and
//! the SHA-256 the tokens name, so a changed file shows here before it draws.
//!
//! Each face is made by Skia's `FreeType` font manager with no system font in it (`FontMgr::custom_empty`), or by the
//! system's own where Skia has no such manager (Windows, the Mac), and kept in a
//! provider under its file's name, which is the family a style asks for; the collection has that provider and no
//! fallback, so nothing a test compares is ever drawn from a system font by accident. The app's own windows ask the system
//! for what the family has no letter for, as Compose does ([`Fonts::for_a_person`]): a name in Greek, Japanese or Arabic.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::set::Sets;

use skia_safe::textlayout::{FontCollection, TypefaceFontProvider};
use skia_safe::{FontMgr, Typeface};

/// The regular cut's file.
pub const REGULAR: &str = "guide_instrumentsans_regular.ttf";
/// The medium cut's file.
pub const MEDIUM: &str = "guide_instrumentsans_medium.ttf";

/// Every font file, with its bytes.
pub const FILES: [(&str, &[u8]); 2] = [
    (
        REGULAR,
        include_bytes!("../../../../app/table/src/commonMain/composeResources/font/guide_instrumentsans_regular.ttf"),
    ),
    (
        MEDIUM,
        include_bytes!("../../../../app/table/src/commonMain/composeResources/font/guide_instrumentsans_medium.ttf"),
    ),
];

/// `JetBrains` Mono, regular: code, an address, a combo's text, and Chessy's line.
pub const MONO: &str = "jetbrainsmono_regular.ttf";
/// `JetBrains` Mono, medium: Chessy's line at a reply.
pub const MONO_MEDIUM: &str = "jetbrainsmono_medium.ttf";

/// The code cuts' files, with their bytes. They are content's (`NuType.code`): the tokens name chrome's one family alone.
pub const FOR_CODE: [(&str, &[u8]); 2] = [
    (MONO, include_bytes!("../../../../app/table/src/commonMain/composeResources/font/jetbrainsmono_regular.ttf")),
    (
        MONO_MEDIUM,
        include_bytes!("../../../../app/table/src/commonMain/composeResources/font/jetbrainsmono_medium.ttf"),
    ),
];

/// Inter, regular then medium: what a guide's pages measure and embed for a letter the family lacks. Chrome never draws it.
pub const FOR_BOOKS: [&[u8]; 2] = [
    include_bytes!("../../../../app/table/src/commonMain/composeResources/font/inter_regular.ttf"),
    include_bytes!("../../../../app/table/src/commonMain/composeResources/font/inter_medium.ttf"),
];

/// The kit's fonts: a typeface for each file, and the collection `SkParagraph` finds them in. A clone shares them.
#[derive(Clone)]
pub struct Fonts {
    kept: Rc<Kept>,
    /// Whether the system's fonts are fallen back on.
    widened: bool,
}

impl PartialEq for Fonts {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.kept, &other.kept) && self.widened == other.widened
    }
}

struct Kept {
    files: FontMgr,
    faces: BTreeMap<&'static str, Typeface>,
    collection: FontCollection,
    /// The same files, and the system's own fonts for a letter none of them has: made when they are first asked for, since the
    /// system's fonts are looked through then.
    wide: OnceCell<FontCollection>,
    /// Words set in them lately.
    sets: Sets,
}

thread_local! {
    /// The system's fonts, looked through once.
    static SYSTEM: FontMgr = FontMgr::new();
}

/// Skia chooses the fastest drawing this processor can do, and does it the slow way until it is asked to. It is the whole program's,
/// and moves some pixels by a level: a test that holds two pictures to each other and makes no fonts asks for it before the first,
/// or another test may between the two. A page in a browser has the one kind it was built with.
pub fn draws_its_fastest() {
    #[cfg(not(target_os = "emscripten"))]
    skia_safe::graphics::init();
}

impl Fonts {
    /// Every file's typeface, made anew. Skia keeps the glyphs it has rasterised by typeface, and `SkParagraph` the text
    /// it has shaped by collection, so a caller that wants nothing carried over makes its own.
    pub fn new() -> Result<Self, String> {
        // Asked here, since the app draws nothing before there are fonts.
        draws_its_fastest();
        // Linux: Skia's FreeType manager with no system font in it, as the specimen's pictures were drawn. Windows and
        // the Mac, whose prebuilt Skia has none: the system's own (DirectWrite, Core Text), which is also what Compose
        // draws with there. Either way it only turns these files' bytes into faces; no system font reaches the page.
        let manager = FontMgr::custom_empty().unwrap_or_default();
        let mut provider = TypefaceFontProvider::new();
        let mut faces = BTreeMap::new();
        // A friend's page in a browser writes no code, so it is not sent the cuts for it (docs/rust/LOUNGE-PAGE.md).
        let for_code = if cfg!(target_family = "wasm") { &[][..] } else { &FOR_CODE[..] };
        for (file, bytes) in FILES.iter().chain(for_code).copied() {
            let face = manager.new_from_data(bytes, None).ok_or_else(|| format!("{file}: not a font"))?;
            provider.register_typeface(face.clone(), file);
            faces.insert(file, face);
        }
        let files = FontMgr::from(provider);
        let mut collection = FontCollection::new();
        collection.set_asset_font_manager(files.clone());
        collection.disable_font_fallback();
        Ok(Fonts {
            kept: Rc::new(Kept { files, faces, collection, wide: OnceCell::new(), sets: Sets::default() }),
            widened: false,
        })
    }

    /// The same for words somebody else wrote, a person or a model: a letter the family lacks is drawn in the system's own
    /// font, as Compose draws it, and not as an empty box. Chrome's words are the family's alone.
    #[must_use]
    pub fn widened(mut self) -> Self {
        self.widened = true;
        self
    }

    /// The same, with the system's fonts for a letter the family lacks, as Compose's `FontCache` falls back to them: what a
    /// person reads names in. Whatever the family has is drawn from it, as [`Fonts::new`]'s is.
    pub fn for_a_person() -> Result<Self, String> {
        Self::new().map(Fonts::widened)
    }

    /// The words set in them lately.
    pub(crate) fn sets(&self) -> &Sets {
        &self.kept.sets
    }

    /// Whether a letter the family lacks is drawn in the system's own.
    pub(crate) fn is_widened(&self) -> bool {
        self.widened
    }

    /// The collection, for a paragraph to be built in.
    pub fn collection(&self) -> FontCollection {
        if !self.widened {
            return self.kept.collection.clone();
        }
        let wide = self.kept.wide.get_or_init(|| {
            let mut wide = FontCollection::new();
            wide.set_asset_font_manager(self.kept.files.clone());
            wide.set_default_font_manager(SYSTEM.with(FontMgr::clone), None);
            wide.enable_font_fallback();
            wide
        });
        wide.clone()
    }

    /// The same fonts, and for a letter none of them has the system's own: for content alone, which may be written in any
    /// letters (Chessy's emoticons, somebody's own words). What chrome draws never asks the system.
    #[must_use]
    pub fn reaching(&self) -> Self {
        self.clone().widened()
    }

    /// A file's typeface.
    pub fn face(&self, file: &str) -> Option<&Typeface> {
        self.kept.faces.get(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn the_files_are_the_ones_the_tokens_name() {
        let tokens = crate::tokens::tokens();
        assert_eq!(tokens.fonts.len(), FILES.len());
        for (file, bytes) in FILES {
            let named = &tokens.fonts[file];
            assert_eq!(bytes.len() as u64, named.bytes, "{file}");
            let sha = Sha256::digest(bytes).iter().fold(String::new(), |mut hex, b| {
                hex.push_str(&format!("{b:02x}"));
                hex
            });
            assert_eq!(sha, named.sha256, "{file}");
        }
    }

    #[test]
    fn every_file_makes_a_face() {
        let fonts = Fonts::new().expect("the fonts");
        for (file, _) in FILES.into_iter().chain(FOR_CODE) {
            assert!(fonts.face(file).is_some(), "{file}");
        }
        assert!(!fonts.collection().font_fallback_enabled(), "no system font by accident");
    }
    /// Linux alone: the other systems have fonts for every letter whatever is installed.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_letter_the_family_lacks_is_the_system_s_where_words_are_somebody_else_s() {
        use skia_safe::textlayout::{ParagraphBuilder, ParagraphStyle, TextStyle};
        let system = FontMgr::new();
        assert!(system.count_families() > 0, "no fonts on this machine to fall back on");
        let missing = |fonts: &Fonts, words: &str| {
            let mut style = TextStyle::new();
            style.set_font_families(&[REGULAR]);
            let mut builder = ParagraphBuilder::new(&ParagraphStyle::new(), fonts.collection());
            builder.push_style(&style);
            builder.add_text(words);
            let mut paragraph = builder.build();
            paragraph.layout(1_000.0);
            paragraph.unresolved_glyphs().unwrap_or(0)
        };
        let fonts = Fonts::new().expect("the fonts");
        let katakana = "\u{30fb}";
        assert_eq!(missing(&fonts, katakana), 1);
        assert_eq!(missing(&fonts.clone().widened(), katakana), 0);
        assert_eq!(missing(&fonts, "Lantern"), 0);
    }

    /// B307. Linux alone, where it is known which letters the machine has fonts for: the other two have one for every letter.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_person_s_words_are_drawn_whole_and_the_family_s_letters_stay_its_own() {
        use skia_safe::textlayout::{ParagraphBuilder, ParagraphStyle, TextStyle};
        let laid = |fonts: &Fonts, words: &str| {
            let mut style = TextStyle::new();
            style.set_font_families(&[REGULAR]);
            let mut builder = ParagraphBuilder::new(&ParagraphStyle::new(), fonts.collection());
            builder.push_style(&style);
            builder.add_text(words);
            let mut paragraph = builder.build();
            paragraph.layout(1_000.0);
            (paragraph.unresolved_glyphs().unwrap_or(0), paragraph.max_intrinsic_width(), paragraph.height())
        };
        let (bare, person) = (Fonts::new().expect("the fonts"), Fonts::for_a_person().expect("the fonts"));
        let katakana = "\u{30fb}";
        assert_eq!((laid(&bare, katakana).0, laid(&person, katakana).0), (1, 0));
        assert_eq!(laid(&bare, "Lantern, 40"), laid(&person, "Lantern, 40"));
    }
}
