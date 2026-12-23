//! The faces slides are set in (`rememberSlideFonts`), by [`slide_fonts`]' ids: the Kotlin app's own files. They are a slide's
//! alone; chrome has the kit's one family.

use neue_core::present::themes::slide_fonts;
use skia_safe::textlayout::{FontCollection, TextStyle, TypefaceFontProvider};
use skia_safe::{Font, FontMgr};

macro_rules! table_font {
    ($file:literal) => {
        include_bytes!(concat!("../../../../../../app/table/src/commonMain/composeResources/font/", $file))
    };
}

macro_rules! slide_font {
    ($file:literal) => {
        include_bytes!(concat!("../../../../../../app/neue/src/commonMain/composeResources/font/", $file))
    };
}

/// Every file, under the face it is of.
const FILES: [(&str, &[u8]); 14] = [
    (slide_fonts::INSTRUMENT, table_font!("guide_instrumentsans_regular.ttf")),
    (slide_fonts::INSTRUMENT, table_font!("guide_instrumentsans_medium.ttf")),
    (slide_fonts::INTER, table_font!("inter_regular.ttf")),
    (slide_fonts::INTER, table_font!("inter_medium.ttf")),
    (slide_fonts::INTER, table_font!("inter_bold.ttf")),
    (slide_fonts::MONO, table_font!("jetbrainsmono_regular.ttf")),
    (slide_fonts::MONO, table_font!("jetbrainsmono_medium.ttf")),
    (slide_fonts::BEBAS, slide_font!("slide_bebas_regular.ttf")),
    (slide_fonts::OSWALD, slide_font!("slide_oswald_regular.ttf")),
    (slide_fonts::OSWALD, slide_font!("slide_oswald_medium.ttf")),
    (slide_fonts::OSWALD, slide_font!("slide_oswald_bold.ttf")),
    (slide_fonts::PLAYFAIR, slide_font!("slide_playfair_regular.ttf")),
    (slide_fonts::PLAYFAIR, slide_font!("slide_playfair_bold.ttf")),
    (slide_fonts::MARKER, slide_font!("slide_marker_regular.ttf")),
];

/// `SlideFontSet`. A clone shares them.
#[derive(Clone)]
pub struct SlideFaces(FontCollection);

impl SlideFaces {
    /// Every face, made from its file.
    ///
    /// # Errors
    ///
    /// Which file is no font.
    pub fn new() -> Result<Self, String> {
        let manager = FontMgr::custom_empty().unwrap_or_default();
        let mut provider = TypefaceFontProvider::new();
        for (at, (face, bytes)) in FILES.iter().enumerate() {
            let made = manager.new_from_data(bytes, None).ok_or_else(|| format!("{face}, file {at}: not a font"))?;
            provider.register_typeface(made, *face);
        }
        let mut collection = FontCollection::new();
        collection.set_asset_font_manager(FontMgr::from(provider));
        // A letter no face here has: the system's, as Compose finds one. Its absence is a box, and a slide may say anything.
        collection.set_default_font_manager(FontMgr::default(), None);
        Ok(SlideFaces(collection))
    }

    /// Every face; the system's own in their place where they cannot be made, which a test holds never to be.
    pub fn embedded() -> Self {
        Self::new().unwrap_or_else(|_| {
            let mut collection = FontCollection::new();
            collection.set_default_font_manager(FontMgr::default(), None);
            SlideFaces(collection)
        })
    }

    /// Where a paragraph finds them.
    pub fn collection(&self) -> FontCollection {
        self.0.clone()
    }

    /// How far a font in `style` rises over its line and falls under it.
    pub fn reach(&self, style: &TextStyle) -> (f32, f32) {
        let families: Vec<String> = style.font_families().iter().map(str::to_owned).collect();
        let found = self.collection().find_typefaces(&families, style.font_style());
        found.into_iter().next().map_or((0.0, 0.0), |face| {
            let (_, metrics) = Font::new(face, style.font_size()).metrics();
            (metrics.leading / 2.0 - metrics.ascent, metrics.leading / 2.0 + metrics.descent)
        })
    }

    /// `of(id)`: a face there is, Inter for any other.
    pub fn of(id: &str) -> &str {
        if slide_fonts::ALL.contains(&id) { id } else { slide_fonts::INTER }
    }
}
