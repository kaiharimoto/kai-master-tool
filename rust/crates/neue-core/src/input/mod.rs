//! The desk's input as data, ported from `core/input/`: the keyboard ([`desk_shortcuts`]), the mouse
//! ([`desk_mouse`]), a finger ([`desk_touch`]) and the chord a key event becomes ([`key_chord`]).
//!
//! Each is one table and the pure functions that read it, and the help dialog and the command palette render the
//! tables, so neither can describe a gesture that does nothing. The rest of `core/input/` (the old tablet's
//! `ShortcutTable`, and the duel's, Present's, the Mapper's, Ai World's and Shootout's own keys) is not ported here.
//!
//! Parity lanes: `desk-shortcuts`, `desk-mouse` and `desk-touch`.

/// Declares one of the tables' enums: its values in Kotlin's declared order, each with its Kotlin name, which is how
/// the help dialog's rows and the lanes name it.
macro_rules! kotlin_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident { $( $(#[$vmeta:meta])* $variant:ident = $kotlin:literal, )* }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name { $( $(#[$vmeta])* $variant, )* }

        impl $name {
            /// `entries`: every value, in Kotlin's declared order.
            pub const ENTRIES: &'static [Self] = &[$( Self::$variant, )*];

            /// `name`: the value's Kotlin name.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self { $( Self::$variant => $kotlin, )* }
            }
        }
    };
}

pub mod desk_mouse;
pub mod desk_shortcuts;
pub mod desk_touch;
pub mod key_chord;
