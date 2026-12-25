//! What is half written to Ai, kept while the app is not there (B790): Android ends an app out of sight and says nothing, and a
//! window is closed with words still in the box. They are kept with the conversation they stand under, or with none, in one file of
//! this device alone, its owner's to read, that no sync, backup or helper is handed ([`UNSENT_PATH`]). They are back in
//! the box as that conversation is opened again, and gone from here with that; sent, they are kept nowhere but in it.
//!
//! The pictures beside them are not kept: they are chosen again.

use std::collections::BTreeMap;

use neue_core::ai::unsent::UNSENT_PATH;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_profile::DataRoot;

use super::directory;

/// The words by their conversation's id; those of none are under no letters at all.
#[derive(Debug, Default)]
pub(super) struct Unsent {
    words: BTreeMap<String, String>,
    /// What the file holds, where it was read or there was none. One that could not be read is never written over.
    on_disk: Option<BTreeMap<String, String>>,
}

impl Unsent {
    /// What `root` keeps; a window with no folder keeps nothing.
    pub fn read(root: Option<&DataRoot>) -> Self {
        let Some(root) = root else { return Self::default() };
        let path = format!("ai/{UNSENT_PATH}");
        if !root.file_path(&path).is_ok_and(|at| at.exists()) {
            return Self { on_disk: Some(BTreeMap::new()), ..Self::default() };
        }
        let text = root.read(&path).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        let Some(Element::Object(all)) = text.and_then(|text| json::parse(&text).ok()) else { return Self::default() };
        let said = |(id, words): (&str, &Element)| match words {
            Element::Primitive { content, is_string: true } => Some((id.to_string(), content.clone())),
            _ => None,
        };
        let on_disk: BTreeMap<String, String> = all.entries().filter_map(said).collect();
        // A conversation deleted meanwhile, on another device say, is opened no more.
        let stands = |id: &str| id.is_empty() || root.file_path(&directory::file(id)).is_ok_and(|at| at.exists());
        let words = on_disk.iter().filter(|(id, _)| stands(id)).map(|(id, w)| (id.clone(), w.clone())).collect();
        Self { words, on_disk: Some(on_disk) }
    }

    /// The words that wait for the conversation `id`, taken from here.
    pub fn take(&mut self, id: Option<&str>) -> Option<String> {
        self.words.remove(id.unwrap_or_default())
    }

    /// The conversation `id` is gone, and what was written to it.
    pub fn forget(&mut self, id: &str) {
        self.words.remove(id);
    }

    /// Everything is forgotten: the file with the rest of Ai's folder.
    pub fn forget_all(&mut self) {
        *self = Self { on_disk: Some(BTreeMap::new()), ..Self::default() };
    }

    /// `text`, in the box of the conversation `id`, and all that waits, written down where the file says anything else.
    ///
    /// # Errors
    ///
    /// Why it was not.
    pub fn keep(&self, root: &DataRoot, id: Option<&str>, text: &str) -> Result<BTreeMap<String, String>, String> {
        let mut all = self.words.clone();
        if !kotlin::is_blank(text) {
            // Words that were never given back, as the box held others when it was opened, stay before them.
            let waits = all.remove(id.unwrap_or_default()).map(|had| format!("{had}\n\n"));
            all.insert(id.unwrap_or_default().to_string(), waits.unwrap_or_default() + text);
        }
        if self.on_disk.as_ref().is_none_or(|had| *had == all) {
            return Ok(all);
        }
        let path = format!("ai/{UNSENT_PATH}");
        if all.is_empty() {
            return root.remove_file(&path).map(|()| all).map_err(|why| why.to_string());
        }
        let mut object = Object::default();
        for (id, words) in &all {
            object.push(id.clone(), Element::Primitive { content: words.clone(), is_string: true });
        }
        let text = json::write(&Element::Object(object)).map_err(|why| format!("{why:?}"))?;
        root.create_dir("ai/run")
            .and_then(|()| root.write_private(&path, text.as_bytes()))
            .map_err(|why| why.to_string())?;
        Ok(all)
    }

    /// The file holds `all` now.
    pub fn kept(&mut self, all: BTreeMap<String, String>) {
        if self.on_disk.is_some() {
            self.on_disk = Some(all);
        }
    }
}
