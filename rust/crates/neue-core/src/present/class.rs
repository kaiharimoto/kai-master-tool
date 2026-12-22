//! How Present's stored classes are declared: [`crate::kotlinx_class`] with what Kotlin's data class gives beside its
//! serializer. The properties that must be given come first, as they do in every one of Kotlin's, and make `new`; the
//! rest take their defaults. Two values are equal as Kotlin's `equals` says, a float by `Float.compare`.

/// Declares a stored class: `needs` holds the properties with no default, `has` the rest.
#[macro_export]
macro_rules! present_class {
    (
        $(#[$meta:meta])*
        $name:ident {
            needs { $( $(#[$nmeta:meta])* $nkey:literal => $need:ident : $nty:ty ),* $(,)? }
            has { $( $(#[$hmeta:meta])* $hkey:literal => $has:ident : $hty:ty = $default:expr ),* $(,)? }
        }
    ) => {
        $crate::kotlinx_class! {
            $(#[$meta])*
            #[derive(Debug, Clone)]
            pub struct $name {
                $( $(#[$nmeta])* $nkey => pub $need: $nty, )*
                $( $(#[$hmeta])* $hkey => pub $has: $hty = $default, )*
            }
        }

        impl $name {
            /// One with what must be given, and Kotlin's defaults for the rest.
            #[must_use]
            #[allow(clippy::new_without_default)]
            pub fn new($( $need: impl Into<$nty> ),*) -> Self {
                Self { $( $need: $need.into(), )* $( $has: $default, )* }
            }
        }

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                $crate::kotlinx::Typed::same(self, other)
            }
        }
    };
}
