//! Who wrote what the app is built with, each licence in full: the file `cargo xtask notices` writes, which every package carries
//! beside the app, as a page for the person who asks (Settings › Licences, B1560).

/// The file itself, held in the app: where a package puts its own copy is each system's affair, and on Android nobody can look there.
const WRITTEN: &str = include_str!("../../../packaging/THIRD-PARTY.txt");

/// A page of it, light or dark as the reader's own system is, its lines kept and none wider than the window.
#[must_use]
pub fn page() -> String {
    let words = WRITTEN.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>What Neue is built with</title>\n\
         <style>:root {{ color-scheme: light dark }} body {{ margin: 24px }} \
         pre {{ font: 14px/1.5 monospace; white-space: pre-wrap; overflow-wrap: anywhere }}</style>\n\
         </head>\n<body>\n<pre>\n{words}</pre>\n</body>\n</html>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_has_every_word_and_no_mark_of_its_own_making() {
        let page = page();
        let (_, rest) = page.split_once("<pre>\n").expect("the words");
        let (words, _) = rest.split_once("</pre>").expect("their end");
        assert!(!words.contains('<'), "a mark that is no word");
        assert_eq!(words.replace("&lt;", "<").replace("&amp;", "&"), WRITTEN);
        assert!(["Instrument Sans", "SIL OPEN FONT LICENSE", "Apache License"].iter().all(|of| words.contains(of)));
    }
}
