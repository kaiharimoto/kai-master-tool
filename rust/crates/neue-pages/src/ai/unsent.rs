//! What is half written to Ai, kept while the app is not there (B790): Android ends an app out of sight and says nothing, and a
//! window is closed with words still in the box. They are kept with the conversation they stand under, or with none, in one file of
//! this device alone, its owner's to read, that no sync, backup or helper is handed ([`UNSENT_PATH`]). They are back in
//! the box as that conversation is opened again, and gone from here with that; sent, they are kept nowhere but in it.
//!
//! The pictures beside them are not kept: they are chosen again.
//!
//! So are the messages that wait while Ai works (B1273), under [`QUEUED`] beside them, which an older app passes over: written as
//! they are queued, for an app may be ended at any moment, and each with when. One the conversation holds from then on was told,
//! and is not given back as well.

use std::collections::BTreeMap;

use neue_core::ai::chat::ChatTurn;
use neue_core::ai::unsent::UNSENT_PATH;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_profile::DataRoot;

use super::directory;

/// The key what waited is under: no conversation's id.
const QUEUED: &str = "queued";

/// A message that waited, and when it was queued.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Waiting {
    pub at: i64,
    pub text: String,
}

impl Waiting {
    /// Whether `turns` hold it as the person's from when it was queued: alone, or one of several sent as one message.
    fn told(&self, turns: &[ChatTurn]) -> bool {
        let own = format!("\n\n{}\n\n", kotlin::trim(&self.text));
        let holds = |t: &ChatTurn| t.person_words().iter().any(|w| format!("\n\n{w}\n\n").contains(&own));
        turns.iter().any(|t| t.at >= self.at && holds(t))
    }

    fn read(e: &Element) -> Option<Self> {
        let of = e.as_object()?;
        let Element::Primitive { content: at, is_string: false } = of.get("at")? else { return None };
        Some(Self { at: at.parse().ok()?, text: string(of.get("text")?)? })
    }

    fn written(&self) -> Element {
        let mut of = Object::default();
        of.push("at", Element::Primitive { content: self.at.to_string(), is_string: false });
        of.push("text", Element::string(&self.text));
        Element::Object(of)
    }
}

fn string(e: &Element) -> Option<String> {
    match e {
        Element::Primitive { content, is_string: true } => Some(content.clone()),
        _ => None,
    }
}

/// What the file holds, by the conversation's id, those of none under no letters at all: what stood in its box, and what waited.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Kept {
    words: BTreeMap<String, String>,
    queued: BTreeMap<String, Vec<Waiting>>,
}

/// What waits to be given back.
#[derive(Debug, Default)]
pub(super) struct Unsent {
    waits: Kept,
    /// What the file holds, where it was read or there was none. One that could not be read is never written over.
    on_disk: Option<Kept>,
}

impl Unsent {
    /// What `root` keeps; a window with no folder keeps nothing.
    pub fn read(root: Option<&DataRoot>) -> Self {
        let Some(root) = root else { return Self::default() };
        let path = format!("ai/{UNSENT_PATH}");
        if !root.file_path(&path).is_ok_and(|at| at.exists()) {
            return Self { on_disk: Some(Kept::default()), ..Self::default() };
        }
        let text = root.read(&path).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        let Some(Element::Object(all)) = text.and_then(|text| json::parse(&text).ok()) else { return Self::default() };
        let words = all.entries().filter_map(|(id, words)| Some((id.to_string(), string(words)?)));
        let of = |(id, list): (&str, &Element)| {
            let Element::Array(list) = list else { return None };
            let list: Vec<Waiting> = list.iter().filter_map(Waiting::read).collect();
            (!list.is_empty()).then(|| (id.to_string(), list))
        };
        let queued = all.get(QUEUED).and_then(Element::as_object).map(|q| q.entries().filter_map(of).collect());
        let on_disk = Kept { words: words.collect(), queued: queued.unwrap_or_default() };
        // A conversation deleted meanwhile, on another device say, is opened no more.
        let stands = |id: &str| id.is_empty() || root.file_path(&directory::file(id)).is_ok_and(|at| at.exists());
        let mut waits = on_disk.clone();
        waits.words.retain(|id, _| stands(id));
        waits.queued.retain(|id, _| stands(id));
        Self { waits, on_disk: Some(on_disk) }
    }

    /// What waits for the conversation `id`, whose turns are these, taken from here: the box's words, then what was queued and
    /// never told.
    pub fn take(&mut self, id: Option<&str>, turns: &[ChatTurn]) -> Option<String> {
        let id = id.unwrap_or_default();
        let queued = self.waits.queued.remove(id).unwrap_or_default();
        let untold = queued.into_iter().filter(|w| !w.told(turns)).map(|w| w.text);
        let all: Vec<String> = self.waits.words.remove(id).into_iter().chain(untold).collect();
        (!all.is_empty()).then(|| all.join("\n\n"))
    }

    /// The conversation `id` is gone, and what was written to it.
    pub fn forget(&mut self, id: &str) {
        self.waits.words.remove(id);
        self.waits.queued.remove(id);
    }

    /// Everything is forgotten: the file with the rest of Ai's folder.
    pub fn forget_all(&mut self) {
        *self = Self { on_disk: Some(Kept::default()), ..Self::default() };
    }

    /// `text`, in the box of the conversation `id`, `queued`, waiting in it, and all that waits, written down where the file says
    /// anything else.
    ///
    /// # Errors
    ///
    /// Why it was not.
    pub fn keep(&self, root: &DataRoot, id: Option<&str>, text: &str, queued: Vec<Waiting>) -> Result<Kept, String> {
        let (mut all, id) = (self.waits.clone(), id.unwrap_or_default());
        if !kotlin::is_blank(text) {
            // Words that were never given back, as the box held others when it was opened, stay before them.
            let waits = all.words.remove(id).map(|had| format!("{had}\n\n"));
            all.words.insert(id.to_string(), waits.unwrap_or_default() + text);
        }
        let mut said = queued.into_iter().filter(|w| !kotlin::is_blank(&w.text)).peekable();
        if said.peek().is_some() {
            all.queued.entry(id.to_string()).or_default().extend(said);
        }
        if self.on_disk.as_ref().is_none_or(|had| *had == all) {
            return Ok(all);
        }
        let path = format!("ai/{UNSENT_PATH}");
        if all == Kept::default() {
            return root.remove_file(&path).map(|()| all).map_err(|why| why.to_string());
        }
        let mut object = Object::default();
        for (id, words) in &all.words {
            object.push(id.clone(), Element::string(words));
        }
        if !all.queued.is_empty() {
            let mut of = Object::default();
            for (id, list) in &all.queued {
                of.push(id.clone(), Element::Array(list.iter().map(Waiting::written).collect()));
            }
            object.push(QUEUED, Element::Object(of));
        }
        let text = json::write(&Element::Object(object)).map_err(|why| format!("{why}"))?;
        root.create_dir("ai/run")
            .and_then(|()| root.write_private(&path, text.as_bytes()))
            .map_err(|why| why.to_string())?;
        Ok(all)
    }

    /// The file holds `all` now.
    pub fn kept(&mut self, all: Kept) {
        if self.on_disk.is_some() {
            self.on_disk = Some(all);
        }
    }
}
