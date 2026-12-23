//! `core/world/apps/AppManifest.kt`: an app Ai made, as `app.json` keeps it.
//!
//! Parity lane: `world-apps`.

use crate::kotlin;
use crate::kotlinx_class;
use crate::world::desk::app_ref::AppRef;
use crate::world::desk::geometry::DeskSize;
use crate::world::desk::world_icons::{self, Tile};
use crate::world::world::AI;

use super::app_codec::clean_name;

/// `AppKind`: what an app is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKind {
    /// It works something out.
    Calculator,
    /// It is looked round in.
    Explorer,
    /// It counts.
    Tracker,
    /// It deals.
    Simulator,
    /// It shows.
    Viewer,
    /// It asks.
    Drill,
    /// It plans.
    Planner,
    /// It is written in.
    Notebook,
}

impl AppKind {
    /// `AppKind.entries`.
    pub const ENTRIES: [Self; 8] = [
        Self::Calculator,
        Self::Explorer,
        Self::Tracker,
        Self::Simulator,
        Self::Viewer,
        Self::Drill,
        Self::Planner,
        Self::Notebook,
    ];

    /// `id`: the word in the manifest.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Calculator => "calculator",
            Self::Explorer => "explorer",
            Self::Tracker => "tracker",
            Self::Simulator => "simulator",
            Self::Viewer => "viewer",
            Self::Drill => "drill",
            Self::Planner => "planner",
            Self::Notebook => "notebook",
        }
    }

    /// `AppKind.of(id)`: a kind a newer build adds is a viewer here.
    #[must_use]
    pub fn of(id: &str) -> Self {
        let id = kotlin::lowercase(kotlin::trim(id));
        Self::ENTRIES.into_iter().find(|k| k.id() == id).unwrap_or(Self::Viewer)
    }
}

/// `AppManifest.API`: the contract an app is written to.
pub const API: i32 = 1;

kotlinx_class! {
    /// `AppManifest`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct AppManifest {
        /// Its folder's name.
        "slug" => pub slug: String,
        /// Its name, one line.
        "name" => pub name: String = slug.clone(),
        /// Its kind, the word as written.
        "kind" => pub kind: String = "viewer".to_string(),
        /// The glyph Ai chose for its tile.
        "glyph" => pub glyph: Option<String> = None,
        /// The letters.
        "monogram" => pub monogram: Option<String> = None,
        /// What it does.
        "description" => pub description: String = String::new(),
        /// The size it opens at, dp.
        "size" => pub size: DeskSize = DeskSize::new(480.0, 360.0),
        /// It rises on every change of its code.
        "version" => pub version: i32 = 1,
        /// The contract it was written to.
        "api" => pub api: i32 = API,
        /// Who made it.
        "by" => pub by: String = AI.to_string(),
        /// When.
        "created" => pub created: i64 = 0,
        /// When it was last changed.
        "updated" => pub updated: i64 = 0,
    }
}

impl AppManifest {
    /// `AppManifest(slug)`, the rest at their defaults.
    #[must_use]
    pub fn new(slug: &str) -> Self {
        Self {
            slug: slug.to_string(),
            name: slug.to_string(),
            kind: "viewer".to_string(),
            glyph: None,
            monogram: None,
            description: String::new(),
            size: DeskSize::new(480.0, 360.0),
            version: 1,
            api: API,
            by: AI.to_string(),
            created: 0,
            updated: 0,
        }
    }

    /// `appKind`.
    #[must_use]
    pub fn app_kind(&self) -> AppKind {
        AppKind::of(&self.kind)
    }

    /// `ref`.
    #[must_use]
    pub fn app_ref(&self) -> AppRef {
        AppRef::Made(self.slug.clone())
    }

    /// `tile`: the glyph it chose or its kind's, and its letters or its initials.
    #[must_use]
    pub fn tile(&self) -> Tile {
        world_icons::tile(&self.name, self.app_kind(), self.glyph.as_deref(), self.monogram.as_deref())
    }

    /// `title`: the name as the title bar shows it.
    #[must_use]
    pub fn title(&self) -> String {
        Some(clean_name(&self.name)).filter(|n| !n.is_empty()).unwrap_or_else(|| self.slug.clone())
    }
}
