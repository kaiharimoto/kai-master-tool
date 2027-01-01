//! A lesson still open as the app closes, or is ended: what Ai's files said as it began and as it left them, and what it wrote in a
//! playbook, in one file of this device alone ([`LESSON_PATH`]). The next app puts what it learned before the person, and it stays here
//! until they have answered, also where it was over and its review stood open: the lesson under way is the last of them. An older app passes the file over.

use std::collections::{BTreeMap, HashSet};

use neue_core::ai::unsent::LESSON_PATH;
use neue_core::json::{self, Element, Object, decode_long};
use neue_profile::DataRoot;

use super::review::{Lesson, Stood};
use crate::tools::wrote;

fn text(e: &Element) -> Option<String> {
    matches!(e, Element::Primitive { is_string: true, .. }).then(|| e.content().map(String::from)).flatten()
}

fn place() -> String {
    format!("ai/{LESSON_PATH}")
}

/// The lessons nobody has answered for; none where there are none, or the file does not read.
pub(super) fn read(root: &DataRoot) -> Vec<Lesson> {
    let said = root.read(&place()).ok().and_then(|bytes| String::from_utf8(bytes).ok());
    match said.and_then(|said| json::parse(&said).ok()) {
        Some(Element::Array(all)) => all.iter().filter_map(one).collect(),
        _ => Vec::new(),
    }
}

fn one(e: &Element) -> Option<Lesson> {
    let of = e.as_object()?;
    let list = |key: &str| match of.get(key) {
        Some(Element::Array(all)) => all.iter().filter_map(text).collect(),
        _ => Vec::new(),
    };
    let files = |key: &str| -> Option<BTreeMap<String, Option<String>>> {
        Some(of.get(key)?.as_object()?.entries().map(|(path, said)| (path.into(), text(said))).collect())
    };
    let word = |key: &str| of.get(key).and_then(text).unwrap_or_default();
    let number = |key: &str| of.get(key).and_then(|e| decode_long(e).ok()).unwrap_or_default();
    let (said, after) = (files("before")?, files("after")?);
    let unread: HashSet<String> = list("unread").into_iter().collect();
    Some(Lesson {
        conversation: of.get("conversation").and_then(text)?,
        mode: word("mode"),
        deck: word("deck"),
        at: number("at"),
        before: Stood { said: said.clone(), unread },
        found: said,
        wrote: wrote::read(of.get("wrote").map(json::to_text).as_deref()),
        sided: list("sided"),
        filled: None,
        after,
        undone: usize::try_from(number("undone")).unwrap_or_default(),
        asked: false,
        over: number("over") > 0,
    })
}

fn written(lesson: &Lesson) -> Result<Element, String> {
    let list = |all: &mut dyn Iterator<Item = &String>| Element::Array(all.map(Element::string).collect());
    // Of a file it never touched nothing is asked later: only those it did are kept.
    let files = |all: &BTreeMap<String, Option<String>>| {
        let mut of = Object::default();
        for (path, was) in all.iter().filter(|(path, _)| lesson.after.contains_key(*path)) {
            of.push(path.clone(), was.as_ref().map_or(Element::Null, Element::string));
        }
        Element::Object(of)
    };
    let wrote = wrote::write(&lesson.wrote).map_err(|why| why.what)?;
    let mut of = Object::default();
    for (key, said) in [("conversation", &lesson.conversation), ("mode", &lesson.mode), ("deck", &lesson.deck)] {
        of.push(key, Element::string(said));
    }
    of.push("at", Element::literal(lesson.at.to_string()));
    of.push("before", files(&lesson.found));
    of.push("after", files(&lesson.after));
    of.push("unread", list(&mut lesson.before.unread.iter()));
    of.push("wrote", json::parse(&wrote).map_err(|why| format!("{why}"))?);
    of.push("sided", list(&mut lesson.sided.iter()));
    of.push("undone", Element::literal(lesson.undone.to_string()));
    of.push("over", Element::literal(i32::from(lesson.over).to_string()));
    Ok(Element::Object(of))
}

/// `lessons` as they are now, kept for the next app; those that wrote nothing are nothing to ask about.
///
/// # Errors
///
/// Why they are not.
pub(super) fn keep<'a>(root: &DataRoot, lessons: impl Iterator<Item = &'a Lesson>) -> Result<(), String> {
    let some = lessons.filter(|lesson| !(lesson.after.is_empty() && lesson.wrote.is_empty()));
    let all: Vec<Element> = some.map(written).collect::<Result<_, _>>()?;
    if all.is_empty() {
        let gone = if root.is_none(&place()) { Ok(()) } else { root.remove_file(&place()) };
        return gone.map_err(|why| why.to_string());
    }
    let text = json::write(&Element::Array(all)).map_err(|why| format!("{why}"))?;
    let kept = root.create_dir("ai/run").and_then(|()| root.write_private(&place(), text.as_bytes()));
    kept.map_err(|why| why.to_string())
}

#[cfg(test)]
mod tests {
    use neue_core::ai::memory::memory_review::MemoryChange;

    use super::*;

    fn lesson() -> Lesson {
        let said = [("guides/a.md", Some("- One\n\u{201c}two\u{201d}")), ("guides/b.md", None)];
        let after = [("guides/a.md", None), ("guides/b.md", Some("- New"))];
        let files = |all: [(&str, Option<&str>); 2]| all.map(|(path, was)| (path.to_string(), was.map(String::from)));
        Lesson {
            conversation: "c-1".into(),
            mode: "seminar".into(),
            deck: "Lanterns".into(),
            at: 1_800_000_000_000,
            found: files(said).into(),
            before: Stood { said: files(said).into(), unread: ["webs/w.md".to_string()].into() },
            wrote: vec![MemoryChange {
                path: "playbooks/a.json".into(),
                added: vec!["Hang it last".into()],
                removed: Vec::new(),
            }],
            sided: vec!["Lanterns against Ember".into()],
            after: files(after).into(),
            undone: 2,
            over: true,
            ..Lesson::default()
        }
    }

    #[test]
    fn lessons_are_read_as_they_were_kept_and_are_there_no_more_once_answered_for() {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root();
        assert!(read(root).is_empty());
        let all = [lesson(), Lesson { conversation: "c-2".into(), ..lesson() }];
        keep(root, all.iter()).expect("kept");
        assert_eq!(format!("{:?}", read(root)), format!("{all:?}"));
        // A file it only found is not kept with it, and one that wrote nothing is none to ask about.
        let mut more = lesson();
        more.found.insert("guides/z.md".into(), Some("- Somebody's".into()));
        keep(root, [&more, &Lesson::default()].into_iter()).expect("kept");
        assert_eq!(format!("{:?}", read(root)), format!("{:?}", [lesson()]));
        // One cut short is of no lesson, and the app opens all the same.
        let whole = root.read(&place()).expect("there");
        root.write(&place(), &whole[..whole.len() / 2]).expect("written");
        assert!(read(root).is_empty());
        keep(root, [].into_iter()).expect("gone");
        assert!(root.is_none(&place()));
    }
}
