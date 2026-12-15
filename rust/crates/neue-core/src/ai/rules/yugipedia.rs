//! `core/ai/rules/Yugipedia.kt`, its addresses: the MediaWiki API the banlists are read through.
//!
//! The rest of `Yugipedia` (rulings, archetype guides) is Ai's and comes with it (R6). The text read is CC BY-SA 4.0:
//! anything that quotes it carries [`ATTRIBUTION`].

/// The API's address.
pub const API: &str = "https://yugipedia.com/api.php";

/// What goes beside anything quoted from Yugipedia.
pub const ATTRIBUTION: &str = "Source: Yugipedia (yugipedia.com), CC BY-SA 4.0.";

/// What a title keeps unescaped besides ASCII letters and digits.
const SAFE: &[u8] = b"-_.~:/()!,'*;@";

const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// `title`: a page name as it goes in an address. Trimmed the JVM's way, spaces as underscores, and anything that
/// would end or bend the query, or is not ASCII, percent-encoded as UTF-8.
#[must_use]
pub fn title(page: &str) -> String {
    let mut out = String::new();
    for byte in crate::kotlin::trim(page).replace(' ', "_").bytes() {
        if byte.is_ascii_alphanumeric() || SAFE.contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(byte >> 4)]));
            out.push(char::from(HEX[usize::from(byte & 0xf)]));
        }
    }
    out
}
