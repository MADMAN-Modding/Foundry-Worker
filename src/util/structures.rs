/// Generates a struct along with a constructor and accessors, where each field
/// can choose how its getter returns: by reference (default), by copy, or by clone.
/// Every field also gets a `set_<field>` setter.
///
/// Example:
/// ```
/// use foundry_worker::getset;
///
/// getset! {
///     #[derive(Default)]
///     pub struct Player {
///         name: String => clone,
///         hp: i32 => copy,
///         inventory: Vec<String>, // no `=>` means default: by reference
///     }
/// }
///
/// let mut player = Player::new("BoBo".to_string(), 10, vec![]);
/// player.set_hp(7);
///
/// assert_eq!(player.get_name(), "BoBo");
/// assert_eq!(player.get_hp(), 7);
/// assert!(player.get_inventory().is_empty());
/// ```
#[macro_export]
macro_rules! getset {
    (
        $(#[$struct_attr:meta])*
        $struct_visibility:vis struct $struct_name:ident {
            $(
                $(#[$field_attr:meta])*
                $field_visibility:vis $field_name:ident : $field_type:ty $(=> $mode:ident)?
            ),* $(,)?
        }
    ) => {
        $(#[$struct_attr])*
        $struct_visibility struct $struct_name {
            $(
                $(#[$field_attr])*
                $field_visibility $field_name: $field_type,
            )*
        }

        impl $struct_name {
            /// Creates a new instance from every field, in declaration order
            #[allow(clippy::too_many_arguments)]
            pub fn new($($field_name: $field_type),*) -> Self {
                Self { $($field_name),* }
            }

            $(
                $crate::__getter_impl!($field_name, $field_type $(, $mode)?);

                $crate::pastey::paste! {
                    pub fn [<set_ $field_name>](&mut self, $field_name: $field_type) {
                        self.$field_name = $field_name
                    }
                }
            )*
        }
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! __getter_impl {
    // default: by reference
    ($field_name:ident, $field_type:ty) => {
        $crate::pastey::paste! {
            pub fn [<get_ $field_name>](&self) -> &$field_type {
                &self.$field_name
            }
        }
    };
    // by value, Copy types
    ($field_name:ident, $field_type:ty, copy) => {
        $crate::pastey::paste! {
            pub fn [<get_ $field_name>](&self) -> $field_type {
                self.$field_name
            }
        }
    };
    // by value, via Clone
    ($field_name:ident, $field_type:ty, clone) => {
        $crate::pastey::paste! {
            pub fn [<get_ $field_name>](&self) -> $field_type {
                self.$field_name.clone()
            }
        }
    };
}

#[cfg(test)]
#[path = "structures_tests.rs"]
mod tests;
