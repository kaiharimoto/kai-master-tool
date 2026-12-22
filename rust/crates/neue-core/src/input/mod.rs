//! The desk's input as data, ported from `core/input/`.
//!
//! - The tables: the keyboard ([`desk_shortcuts`]), the mouse ([`desk_mouse`]), a finger ([`desk_touch`]), the chord a
//!   key event becomes ([`key_chord`]) and the Mac's menu bar read off the keyboard ([`desk_menu_bar`]).
//! - The cursor: what the pointer means over a target ([`cursor_target`]) and the triangle that says it
//!   ([`triangle_cursor`]).
//! - The hand: a finger's taps ([`tap_burst`]), the card it carries ([`carry_offset`]), two fingers and three
//!   ([`two_finger`]), the chrome a finger needs ([`touch_metrics`]) and the hints in its own words ([`desk_words`]).
//! - Leaving: what Esc and Back unwind ([`back_chain`]) and when the soft keyboard lets go ([`keyboard_let_go`]).
//!
//! The help dialog and the command palette render the tables, so neither can describe a gesture that does nothing.
//! The rest of `core/input/` (the old tablet's `ShortcutTable`, and the duel's, Present's, the Mapper's, Ai World's
//! and Shootout's own keys) is not ported here.
//!
//! Parity lanes: `desk-shortcuts`, `desk-mouse`, `desk-touch`, `triangle-cursor`, `tap-burst`, `carry-offset`,
//! `back-chain`, `two-finger`, `touch-metrics`, `keyboard-let-go`, `desk-words` and `desk-menu-bar`.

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

pub mod back_chain;
pub mod carry_offset;
pub mod cursor_target;
pub mod desk_menu_bar;
pub mod desk_mouse;
pub mod desk_shortcuts;
pub mod desk_touch;
pub mod desk_words;
pub mod duel_input;
pub mod key_chord;
pub mod keyboard_let_go;
pub mod mapper_input;
pub mod present_input;
pub mod shootout_input;
pub mod tap_burst;
pub mod touch_metrics;
pub mod triangle_cursor;
pub mod two_finger;

/// The bits of a float's biased exponent, and of its stored mantissa.
const EXPONENT: i32 = 0x7f80_0000;
const MANTISSA: i32 = 0x007f_ffff;

/// `Float.roundToInt()`: Java's `Math.round`, which is `floor(value + 1/2)` taken exactly, so a half rounds up and
/// `0.49999997` is 0, and past either end of an `Int` its last value. None for not a number, where Kotlin throws
/// `IllegalArgumentException`.
///
/// Written as Java writes it, on the float's bits: adding a half in floats first rounds `0.49999997` to 1 and
/// `8388609` to `8388610`.
pub(crate) fn round_to_int(value: f32) -> Option<i32> {
    if value.is_nan() {
        return None;
    }
    let bits = value.to_bits().cast_signed();
    let shift = 149 - ((bits & EXPONENT) >> 23);
    if shift & -32 == 0 {
        let magnitude = (bits & MANTISSA) | 0x0080_0000;
        let signed = if bits < 0 { -magnitude } else { magnitude };
        return Some(((signed >> shift) + 1) >> 1);
    }
    // Under a 512th, or a whole number already: what Java leaves to `(int) value`.
    Some(float_to_int(value))
}

/// `Float.toInt()`: towards zero, the `Int`'s last value past either end, and 0 for not a number.
pub(crate) fn float_to_int(value: f32) -> i32 {
    if value.is_nan() {
        return 0;
    }
    let bits = value.to_bits().cast_signed();
    let biased = (bits & EXPONENT) >> 23;
    if biased < 127 {
        return 0;
    }
    if biased >= 158 {
        return if bits < 0 { i32::MIN } else { i32::MAX };
    }
    let magnitude = (bits & MANTISSA) | 0x0080_0000;
    let whole = if biased >= 150 { magnitude << (biased - 150) } else { magnitude >> (150 - biased) };
    if bits < 0 { -whole } else { whole }
}

/// `Int.toFloat()`: the float nearest, a tie to the even one. The high half is exact in a float and the low half is
/// added once, so the one rounding is the sum's.
pub(crate) fn int_to_float(value: i32) -> f32 {
    let high = i16::try_from(value >> 16).expect("sixteen bits");
    let low = u16::try_from(value & 0xffff).expect("sixteen bits");
    f32::from(high) * 65536.0 + f32::from(low)
}

/// `Double.toFloat()`: the float nearest, a tie to the even one, as Java narrows and as Rust's `as` does.
#[allow(clippy::as_conversions, clippy::cast_possible_truncation)]
pub(crate) fn double_to_float(value: f64) -> f32 {
    value as f32
}

/// `maxOf(a, b)` for floats: Java's `Math.max`. Not a number if either is, and 0 over -0, where Rust's
/// [`f32::max`] would take the number.
pub(crate) fn max(a: f32, b: f32) -> f32 {
    if a.is_nan() {
        return a;
    }
    if a == 0.0 && b == 0.0 && a.is_sign_negative() {
        return b;
    }
    if a >= b { a } else { b }
}

/// `Float.coerceIn(least, most)`: below the least the least, above the most the most, and not a number as it is.
/// Kotlin throws when `least` is more than `most`; every caller here passes a `most` of at least `least`, or not a
/// number, which is never less.
pub(crate) fn coerce_in(value: f32, least: f32, most: f32) -> f32 {
    if value < least {
        least
    } else if value > most {
        most
    } else {
        value
    }
}
