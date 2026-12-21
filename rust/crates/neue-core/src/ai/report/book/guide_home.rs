//! `core/ai/report/book/GuideHome.kt`, borrowed: a guide home's choices and limits, which `reader_guide`'s schema says.

/// `GuideHome.artworkChoices`.
pub(crate) const ARTWORK_CHOICES: &[&str] = &["cover", "custom", "none"];
/// `GuideHome.sizes`.
pub(crate) const SIZES: &[&str] = &["small", "medium", "large"];
/// `GuideHome.CSS_LIMIT`.
pub(crate) const CSS_LIMIT: i32 = 6000;
/// `GuideHome.ELEMENTS_LIMIT`.
pub(crate) const ELEMENTS_LIMIT: i32 = 3000;
/// `GuideHome.TAGS`.
pub(crate) const TAGS: &str = "div section aside p span strong em small h2 h3 h4 b i ul ol li dl dt dd br";
