//! Neue's pages as the Kotlin app lays them out (`docs/rust/R3.md`), each a pure function of a state that holds no
//! toolkit, built from the kit's components ([`neue_kit::kit`]) into a tree its layout places ([`neue_kit::layout`]).
//! Every position and order Kotlin computes comes from the ported logic (`neue_core::layout`, `neue_core::search`),
//! never from numbers written here; what is placed by hand is what Kotlin's own composables place, modifier for
//! modifier.
//!
//! - [`shell`]: the frame every page stands in, and what a page is to it ([`shell::Page`]).
//! - [`pages`]: the pages, listed once.
//! - [`ai_face`]: Ai's face, alive and as a mark (`ai/avatar/`).
//! - [`chessy`]: Chessy in Ai's place (`ai/chessy/`).
//! - [`scene`]: a pool and a deck read from their files with the ported codecs, as the studio's `--scene` reads them.
//! - [`faces`]: a card's face, its picture decoded and drawn as Coil and Compose draw it, and its copy count.
//! - [`decode`]: the sizes a picture is decoded at and drawn in (`DecodeSize`, Coil's own steps).
//! - [`builder`]: the builder page (`BuilderPage.kt`, `DeckColumn.kt`, `PoolPane.kt`, `Inspector.kt`).
//! - [`edits`]: the builder's edits and their history (`DeckBuilderState`'s editing, undo and redo).
//! - [`desk`]: the builder's hands, a pointer's gestures and the keys, made into what Kotlin makes of them
//!   (`CardPointer.kt`, `CardActions.kt`, `NeueKeys.kt`).
//! - [`carry`]: a card carried by the pointer and let go (`NeueDrag.kt`).
//! - [`fingers`]: a finger on the builder, read by `DeskTouch`'s table (`CardPointer.kt`'s `touch`, the deck's pinch).
//! - [`companion`]: the Duel Companion, over the builder on a phone or a tablet (`neue/companion/`).
//! - [`cursor`]: the triangle cursor and its caption, drawn over the page (`NeueCursor.kt`'s `CursorLayer`).
//! - [`showcase`]: a card full screen, turning with the phone or the pointer (`Showcase.kt`).
//! - [`foil`]: a card's face foiled, its name stamped, and one alone leaning with the phone (`Foil.kt`, `Holo.kt`,
//!   `NameMasks.kt`); [`light`]: the light on it, the pointer's or the phone's.
//! - [`zen`]: the builder at rest in immersive mode, its deck afloat (`Zen.kt`, `ZenClockwork.kt`); its shadows are
//!   `zen_shadows`' alone.
//! - [`ground`]: what the window stands on, a flat look's paper or Material's ground (`MaterialGround.kt`).
//! - [`groups`]: the deck's groups as the builder reads them out: the Roles keying, counts and odds, the Main Deck's
//!   bands and where a card stands among its pieces (`Bands.kt`, `Pieces.kt`'s `PiecePlacer`).
//! - [`markers`]: the groups' colours, the outlines round their pieces and their name tabs (`GroupMarkers.kt`).
//! - [`legality`]: what fails the deck, in the drawer the bar's words open (`Drawers.kt`).
//! - [`menus`]: the builder's menus: Import, what is played, and a narrow bar's More (`CardActions.importMenu`,
//!   `NeuePalette.kt`).
//! - [`panel`]: the Groups panel in the side column (`GroupsPanel.kt`, `Questions.kt`).
//! - [`dock`]: a phone's pool dock dragged and gliding to its stop (`TallBuilder.kt`).
//! - [`panes`]: the builder's panes put away and brought back, over the deck where the width hid them.
//! - [`own_art`], [`art_crop`], [`crop_marks`]: which of a card's artworks is drawn, the person's own, and the box one is
//!   cropped by (`art/`).
//! - [`shot`]: the picture a deck is shared as (`shot/`).
//! - [`remote`]: the phone remote, as the window has it (`remote/`).
//! - [`qr`], [`qr_dialog`]: a deck as QR codes to scan (`qr/`).
//! - [`phone`]: a phone's dock and card sizes (`PoolDock.kt`, `PhoneDeck.kt`).
//! - [`imports`]: a deck file opened, and the codes read by a camera or out of pictures (`importFromFile`, `readCode`).
//! - [`start`]: the setup offered as the app opens (`start/`).
//! - [`backups`]: when a backup is made, the ones kept, and one put back (`backup/`).
//! - [`effects`]: the library of written effects, as a search and the Mapper read it (`effects/`).
//! - [`mapper`]: Gameplay Mapper's holder: a deck's end boards and its runs (`mapper/Mappers.kt`).
//! - [`updates`], [`offline`]: a newer version and the card pool, asked after (`update/`, `DeckBuilderState`).
//! - [`tools`]: what each of Ai's tools does in the app, and whether it may (`ai/AiHost.kt` and its groups).
//! - [`inspector`]: the side column's card part (`Inspector.kt`'s `CardPart`).

/// Whether this build is the Lounge's page in a friend's browser and nothing more (docs/rust/LOUNGE-PAGE.md). What a guest never
/// comes to asks this first, where it would begin, so none of it is in what they fetch.
pub(crate) const GUESTS_ALONE: bool = cfg!(any(target_family = "wasm", guests_alone));

pub mod above;
pub mod ai;
pub mod ai_face;
pub mod art_again;
pub mod art_crop;
pub mod art_library;
pub mod assistant;
mod awake_clock;
pub mod backups;
pub mod banlists;
pub mod brain_work;
pub mod brought;
pub mod builder;
#[cfg(test)]
mod builder_asked;
pub mod card_back;
mod card_menu;
pub mod carry;
pub mod chessy;
pub mod companion;
pub mod covers;
pub mod crop_marks;
pub mod cursor;
mod cuts;
pub mod deck_files;
mod deck_list;
mod decklist_pdf;
pub mod decode;
pub mod desk;
pub mod diagnostics;
pub mod dock;
pub mod drafting;
mod drafts;
pub mod edits;
pub mod effects;
pub mod faces;
pub mod feel;
pub mod field;
pub mod filters;
pub mod finder;
pub mod fingers;
pub mod first_look;
pub mod foil;
mod free_id;
pub mod goals;
pub mod ground;
pub mod groups;
pub mod guide_page;
pub mod imports;
pub mod inspector;
pub mod installers;
mod kept_pages;
pub mod lab;
mod lean;
pub mod legality;
mod letters;
pub mod library;
pub mod light;
pub mod lint;
pub mod lists;
pub mod lounge;
pub mod mapper;
pub mod markers;
pub(crate) mod meanwhile;
pub mod menus;
pub mod motion;
pub mod nights;
pub mod offline;
mod opening;
pub mod operator;
pub mod own_art;
pub mod pages;
pub mod panel;
pub mod panes;
mod parts;
pub mod phone;
pub mod phone_preview;
pub mod places;
pub mod playbooks;
pub mod prep;
pub mod present;
pub mod qr;
pub mod qr_dialog;
pub mod questions;
#[cfg(test)]
#[path = "../../neue-sound/tests/common/quick.rs"]
mod quickly;
pub mod reader;
pub mod remote;
pub(crate) mod rules;
pub mod saved_keys;
pub mod scene;
pub mod seminars;
pub mod sets;
pub mod shell;
pub mod shootout;
pub mod shot;
pub mod showcase;
pub mod siding_guide;
pub mod site;
pub mod sizing;
pub mod slides;
pub mod sound;
pub mod start;
pub mod studio;
pub mod study;
pub mod sync;
pub mod tools;
pub mod tournaments;
mod tray;
pub mod unsaved;
pub mod updates;
pub mod versions;
pub mod viewer;
mod webp;
pub mod webs;
mod work;
pub use work::says_itself;
pub mod world;
pub mod zen;
mod zen_shadows;
