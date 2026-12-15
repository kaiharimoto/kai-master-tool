//! `core/search`: finding cards by what someone typed, and by what they are.

/// An enum of Kotlin's: its values in Kotlin's declared order and each one's Kotlin name, as the lanes name them.
macro_rules! search_enum {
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

pub mod card_filter;
pub mod card_index;
pub mod card_likeness;
pub mod effect_kinds;
pub mod effect_matching;
pub mod search_query;
pub mod text_matching;
