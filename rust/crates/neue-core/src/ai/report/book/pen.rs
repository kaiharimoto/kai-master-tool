//! `core/ai/report/book/Pen.kt`, borrowed: the words of a text without its markup, which the writer's checks compare.
//! The pen itself draws, and is the layout's slice.

/// `Pen.clean(text)`: `[[Card]]` is the card's name, `**x**` is x.
pub(crate) fn clean(text: &str) -> String {
    text.replace("[[", "").replace("]]", "").replace("**", "")
}
