//! A lesson still open as the app closes, or is ended: what Ai's files said as it began, and what it wrote that they do not say by
//! themselves, in one file of this device alone ([`LESSON_PATH`]). The next app takes the lesson for left, as any is whose
//! conversation is no longer on screen, and puts what it learned before the person. An older app passes the file over.

use std::collections::{BTreeMap, HashSet};

use neue_core::ai::unsent::LESSON_PATH;
use neue_core::json::{self, Element, Object};
use neue_profile::DataRoot;

use super::review::{Lesson, Stood};
use crate::tools::wrote;

fn text(e: &Element) -> Option<String> {
    matches!(e, Element::Primitive { is_string: true, .. }).then(|| e.content().map(String::from)).flatten()
}

fn place() -> String {
    format!("ai/{LESSON_PATH}")
}

/// The lesson an app before this one was left in; none where there was none, or the file does not read.
pub(super) fn read(root: &DataRoot) -> Option<Lesson> {
    let said = String::from_utf8(root.read(&place()).ok()?).ok()?;
    let Element::Object(of) = json::parse(&said).ok()? else { return None };
    let list = |key: &str| match of.get(key) {
        Some(Element::Array(all)) => all.iter().filter_map(text).collect(),
        _ => Vec::new(),
    };
    let before = of.get("before")?.as_object()?;
    let said: BTreeMap<String, Option<String>> =
        before.entries().map(|(path, said)| (path.into(), text(said))).collect();
    let unread: HashSet<String> = list("unread").into_iter().collect();
    Some(Lesson {
        conversation: text(of.get("conversation")?)?,
        before: Stood { said, unread },
        wrote: wrote::read(of.get("wrote").map(json::to_text).as_deref()),
        sided: list("sided"),
        filled: of.get("filled").and_then(text),
        unkept: false,
    })
}

fn written(lesson: &Lesson) -> Result<String, String> {
    let list = |all: &mut dyn Iterator<Item = &String>| Element::Array(all.map(Element::string).collect());
    let said = |said: &Option<String>| said.as_ref().map_or(Element::Null, Element::string);
    let mut before = Object::default();
    for (path, was) in &lesson.before.said {
        before.push(path.clone(), said(was));
    }
    let wrote = wrote::write(&lesson.wrote).map_err(|why| why.what)?;
    let mut of = Object::default();
    of.push("conversation", Element::string(&lesson.conversation));
    of.push("before", Element::Object(before));
    of.push("unread", list(&mut lesson.before.unread.iter()));
    of.push("wrote", json::parse(&wrote).map_err(|why| format!("{why}"))?);
    of.push("sided", list(&mut lesson.sided.iter()));
    of.push("filled", said(&lesson.filled));
    json::write(&Element::Object(of)).map_err(|why| format!("{why}"))
}

/// `lesson` as it is now, kept for the next app.
///
/// # Errors
///
/// Why it is not.
pub(super) fn keep(root: &DataRoot, lesson: &Lesson) -> Result<(), String> {
    let text = written(lesson)?;
    let kept = root.create_dir("ai/run").and_then(|()| root.write_private(&place(), text.as_bytes()));
    kept.map_err(|why| why.to_string())
}

/// Nothing is left of it: it is over, and what it learned is before the person.
pub(super) fn lets_go(root: &DataRoot) {
    if !root.is_none(&place()) {
        let _ = root.remove_file(&place());
    }
}

#[cfg(test)]
mod tests {
    use neue_core::ai::memory::memory_review::MemoryChange;

    use super::*;

    fn lesson() -> Lesson {
        let said = [("guides/a.md", Some("- One\n\u{201c}two\u{201d}")), ("guides/b.md", None)];
        Lesson {
            conversation: "c-1".into(),
            before: Stood {
                said: said.map(|(path, was)| (path.to_string(), was.map(String::from))).into(),
                unread: ["webs/w.md".to_string()].into(),
            },
            wrote: vec![MemoryChange {
                path: "playbooks/a.json".into(),
                added: vec!["Hang it last".into()],
                removed: Vec::new(),
            }],
            sided: vec!["Lanterns against Ember".into()],
            filled: Some("It is full".into()),
            unkept: false,
        }
    }

    #[test]
    fn a_lesson_is_read_as_it_was_kept_and_is_there_no_more_once_it_is_over() {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root();
        assert!(read(root).is_none());
        for filled in [Some("It is full".to_string()), None] {
            let of = Lesson { filled, ..lesson() };
            keep(root, &of).expect("kept");
            assert_eq!(format!("{:?}", read(root)), format!("{:?}", Some(of)));
        }
        // One cut short is of no lesson, and the app opens all the same.
        let whole = root.read(&place()).expect("there");
        root.write(&place(), &whole[..whole.len() / 2]).expect("written");
        assert!(read(root).is_none());
        lets_go(root);
        assert!(root.is_none(&place()));
    }
}
