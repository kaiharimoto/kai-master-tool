//! A path as its parts, read by a system's own rules whatever system this runs on.
//!
//! `std::path` reads a path by the rules of the machine it is compiled for, so on Linux it cannot say what
//! `C:\Users\x\AppData` means on Windows. The wall round the Kotlin app's data has to be tested for all three desktop
//! systems on each of them, so the reading is done here, in plain code.
//!
//! Reading refuses everything that is not an absolute, plain, local path. Windows has many ways to write one folder:
//! each is either folded to one form here or refused outright, and a refusal costs nothing.

use crate::{Os, Refusal};

/// What is wrong with a share, a mapped drive among them, whose real path is one: the person is told it in words of its own.
pub(crate) const NETWORK: &str = "it is a network path";

/// An absolute local path: a drive on Windows, then its parts. Nothing in it is `.` or `..`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexical {
    /// `c:` on Windows, as written. Empty elsewhere.
    drive: String,
    parts: Vec<String>,
    os: Os,
}

/// Names Windows gives to devices in every folder.
const DEVICES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2",
    "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Folds a part for comparison. Case is folded on every system: two names that differ only in case are one folder
/// on Windows and on a Mac's usual disk, and treating them as one everywhere can only refuse more.
pub fn fold(part: &str) -> String {
    part.to_lowercase()
}

impl Lexical {
    /// Reads `text` as `os` reads a path.
    pub fn read(os: Os, text: &str) -> Result<Self, Refusal> {
        let malformed = |why: &'static str| Refusal::Malformed { path: text.to_string(), why };
        if text.is_empty() {
            return Err(malformed("it is empty"));
        }
        if text.contains('\0') {
            return Err(malformed("it holds a NUL"));
        }
        match os {
            Os::Windows => Self::read_windows(text, malformed),
            Os::Mac | Os::Linux => {
                let rest = text.strip_prefix('/').ok_or_else(|| malformed("it is not absolute"))?;
                let parts = Self::read_parts(rest.split('/'), os, malformed)?;
                Ok(Self { drive: String::new(), parts, os })
            }
        }
    }

    fn read_windows(text: &str, malformed: impl Fn(&'static str) -> Refusal) -> Result<Self, Refusal> {
        let unified = text.replace('/', "\\");
        // `\\?\C:\x` is `C:\x` said to the kernel directly: one folder, folded to the plain form. Every other
        // double-backslash form is a share or a device, and the preview has no reason to live on either.
        let plain = match unified.strip_prefix("\\\\?\\") {
            // By characters, not bytes: `\\?\` then a wide character cut at byte 4 panicked (W6).
            Some(rest) if rest.get(..4).is_some_and(|start| start.eq_ignore_ascii_case("UNC\\")) => {
                return Err(malformed(NETWORK));
            }
            Some(rest) => rest,
            None => &unified,
        };
        if plain.starts_with("\\\\.\\") {
            return Err(malformed("it is a device path"));
        }
        if plain.starts_with("\\\\") {
            return Err(malformed(NETWORK));
        }
        let mut chars = plain.chars();
        let (letter, colon, separator) = (chars.next(), chars.next(), chars.next());
        let drive = match (letter, colon, separator) {
            (Some(letter), Some(':'), Some('\\')) if letter.is_ascii_alphabetic() => format!("{letter}:"),
            // `C:x` is relative to the drive's own working folder, and `\x` to the current drive.
            _ => return Err(malformed("it is not absolute: a drive letter, a colon and a separator come first")),
        };
        let parts = Self::read_parts(plain[3..].split('\\'), Os::Windows, malformed)?;
        Ok(Self { drive, parts, os: Os::Windows })
    }

    fn read_parts<'a>(
        split: impl Iterator<Item = &'a str>,
        os: Os,
        malformed: impl Fn(&'static str) -> Refusal,
    ) -> Result<Vec<String>, Refusal> {
        let mut parts = Vec::new();
        // Empty parts are repeated or trailing separators, which every system ignores.
        for part in split.filter(|part| !part.is_empty()) {
            if part == "." || part == ".." {
                return Err(malformed("it holds . or .."));
            }
            if os == Os::Windows {
                // Windows drops trailing dots and spaces when it opens a name: `NeueMasterTool.` is `NeueMasterTool`.
                if part.ends_with('.') || part.ends_with(' ') {
                    return Err(malformed("a part ends in a dot or a space, which Windows drops"));
                }
                if part.contains(':') {
                    return Err(malformed("a part holds a colon: that names a stream, not a folder"));
                }
                if part.chars().any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*') || u32::from(c) < 0x20) {
                    return Err(malformed("a part holds a character Windows does not allow in a name"));
                }
                let stem = part.split('.').next().unwrap_or(part);
                if DEVICES.contains(&fold(stem).as_str()) {
                    return Err(malformed("a part is a device's name"));
                }
            }
            parts.push(part.to_string());
        }
        Ok(parts)
    }

    /// The parts, in order from the root.
    pub fn parts(&self) -> &[String] {
        &self.parts
    }

    /// This path with `part` added. `part` is a plain name the caller wrote, not text from outside.
    #[must_use]
    pub fn child(&self, part: &str) -> Self {
        let mut parts = self.parts.clone();
        parts.push(part.to_string());
        Self { drive: self.drive.clone(), parts, os: self.os }
    }

    /// The folder this is in, or nothing for a root.
    pub fn parent(&self) -> Option<Self> {
        let (_, rest) = self.parts.split_last()?;
        Some(Self { drive: self.drive.clone(), parts: rest.to_vec(), os: self.os })
    }

    /// The system whose rules this was read by.
    pub fn os(&self) -> Os {
        self.os
    }

    fn folded(&self) -> (String, Vec<String>) {
        (fold(&self.drive), self.parts.iter().map(|part| fold(part)).collect())
    }

    /// Whether `self` is `other` or lies inside it.
    pub fn is_within(&self, other: &Self) -> bool {
        let ((my_drive, mine), (their_drive, theirs)) = (self.folded(), other.folded());
        my_drive == their_drive && mine.len() >= theirs.len() && mine[..theirs.len()] == theirs[..]
    }

    /// Whether `self` is `other` or lies inside it, every part compared exactly and the drive letter in either
    /// case. For two paths the file system has resolved, whose case is the disk's own: on a disk that tells case
    /// apart, `Data` and `data` are two folders, and folding them would call one inside the other (W9).
    pub fn is_within_exact(&self, other: &Self) -> bool {
        self.drive.eq_ignore_ascii_case(&other.drive)
            && self.parts.len() >= other.parts.len()
            && self.parts[..other.parts.len()] == other.parts[..]
    }

    /// The path as its system writes it.
    pub fn text(&self) -> String {
        match self.os {
            Os::Windows => format!("{}\\{}", self.drive, self.parts.join("\\")),
            Os::Mac | Os::Linux => format!("/{}", self.parts.join("/")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(os: Os, text: &str) -> Result<Lexical, Refusal> {
        Lexical::read(os, text)
    }

    #[test]
    fn plain_paths_are_read_and_written_back() {
        for (os, text, parts, back) in [
            (Os::Linux, "/home/x/.local/share", vec!["home", "x", ".local", "share"], "/home/x/.local/share"),
            (Os::Linux, "//home///x/", vec!["home", "x"], "/home/x"),
            (Os::Linux, "/", vec![], "/"),
            (
                Os::Mac,
                "/Users/x/Library/Application Support",
                vec!["Users", "x", "Library", "Application Support"],
                "/Users/x/Library/Application Support",
            ),
            (Os::Linux, "/a\\b", vec!["a\\b"], "/a\\b"),
            (Os::Windows, "C:\\Users\\x\\AppData", vec!["Users", "x", "AppData"], "C:\\Users\\x\\AppData"),
            (Os::Windows, "c:/Users/x/AppData/", vec!["Users", "x", "AppData"], "c:\\Users\\x\\AppData"),
            (Os::Windows, "\\\\?\\C:\\Users\\x", vec!["Users", "x"], "C:\\Users\\x"),
            (Os::Windows, "D:\\", vec![], "D:\\"),
        ] {
            let path = read(os, text).unwrap_or_else(|refusal| panic!("{text}: {refusal}"));
            assert_eq!(path.parts(), parts.as_slice(), "{text}");
            assert_eq!(path.text(), back, "{text}");
        }
    }

    #[test]
    fn what_is_not_an_absolute_plain_local_path_is_refused() {
        for (os, text) in [
            (Os::Linux, ""),
            (Os::Linux, "relative/path"),
            (Os::Linux, "~/data"),
            (Os::Linux, "/a/../b"),
            (Os::Linux, "/a/./b"),
            (Os::Linux, "/a/.."),
            (Os::Linux, "/a\0b"),
            (Os::Mac, "Library/Application Support"),
            (Os::Windows, ""),
            (Os::Windows, "relative\\path"),
            (Os::Windows, "\\Users\\x"),
            (Os::Windows, "C:Users\\x"),
            (Os::Windows, "C:"),
            (Os::Windows, "1:\\x"),
            (Os::Windows, "C:\\a\\..\\b"),
            (Os::Windows, "C:\\a\\.\\b"),
            (Os::Windows, "C:/a/../b"),
            (Os::Windows, "\\\\server\\share\\x"),
            (Os::Windows, "//server/share/x"),
            (Os::Windows, "\\\\?\\UNC\\server\\share\\x"),
            (Os::Windows, "\\\\?\\unc\\localhost\\C$\\Users"),
            (Os::Windows, "\\\\.\\C:\\x"),
            (Os::Windows, "\\\\.\\PhysicalDrive0"),
            (Os::Windows, "C:\\data\\NeueMasterTool."),
            (Os::Windows, "C:\\data\\NeueMasterTool "),
            (Os::Windows, "C:\\data\\x.\\y"),
            (Os::Windows, "C:\\data\\file:stream"),
            (Os::Windows, "C:\\data\\NUL"),
            (Os::Windows, "C:\\data\\con.txt\\x"),
            (Os::Windows, "C:\\data\\a*b"),
            (Os::Windows, "C:\\data\\a\u{1}b"),
        ] {
            assert!(matches!(read(os, text), Err(Refusal::Malformed { .. })), "{os:?} {text:?} was read");
        }
    }

    #[test]
    fn within_folds_case_and_counts_whole_parts() {
        let root = read(Os::Windows, "C:\\Users\\x\\AppData\\Roaming\\NeueMasterTool").unwrap();
        assert!(read(Os::Windows, "c:\\users\\X\\appdata\\roaming\\neuemastertool").unwrap().is_within(&root));
        assert!(
            read(Os::Windows, "C:\\Users\\x\\AppData\\Roaming\\NeueMasterTool\\ai\\decks").unwrap().is_within(&root)
        );
        assert!(
            !read(Os::Windows, "C:\\Users\\x\\AppData\\Roaming\\NeueMasterToolish").unwrap().is_within(&root),
            "a longer name is another folder"
        );
        assert!(
            !read(Os::Windows, "D:\\Users\\x\\AppData\\Roaming\\NeueMasterTool").unwrap().is_within(&root),
            "another drive"
        );
        assert!(!read(Os::Windows, "C:\\Users\\x\\AppData\\Roaming").unwrap().is_within(&root));
        assert!(root.is_within(&read(Os::Windows, "C:\\").unwrap()), "everything on the drive is within its root");
        let child = read(Os::Linux, "/data").unwrap().child("neue-rs-preview");
        assert_eq!(child.text(), "/data/neue-rs-preview");
    }
}
