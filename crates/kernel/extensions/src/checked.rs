//! The kinds of contribution that carry data with rules of their own (a language server's
//! description): each kind says how one is checked, beside its type ([`Checked`],
//! [`checked!`]), so every module's is held to the same rules where the modules meet — one
//! check of every loaded contribution of every checked kind ([`CHECKED`], [`all_checked`]),
//! naming no kind and no module. A module checks its own the same way in its tests.

use crate::Loaded;

/// A contribution whose data has rules of its own.
pub trait Checked {
    /// `Ok`, or what's wrong with it (naming whose it is).
    fn check(&self) -> Result<(), String>;
}

/// The checked kinds, each declared beside its type with [`checked!`]: what's wrong with the
/// loaded contributions of that kind.
#[linkme::distributed_slice]
pub static CHECKED: [fn(&Loaded) -> Vec<String>];

/// What's wrong with `loaded`'s contributions of kind `T`.
pub fn wrong_in<T: Checked + Clone + 'static>(loaded: &Loaded) -> Vec<String> {
    loaded.all::<T>().iter().filter_map(|item| item.check().err()).collect()
}

/// What's wrong with every checked contribution `loaded` holds (empty: nothing), and how many
/// kinds were checked.
pub fn all_checked(loaded: &Loaded) -> (Vec<String>, usize) {
    (CHECKED.iter().flat_map(|wrong| wrong(loaded)).collect(), CHECKED.len())
}

/// Declares that contributions of type `$kind` are checked ([`Checked`]) wherever the modules
/// meet. Written once, beside the type's definition.
#[macro_export]
macro_rules! checked {
    ($kind:ty) => {
        const _: () = {
            #[$crate::linkme::distributed_slice($crate::CHECKED)]
            #[linkme(crate = $crate::linkme)]
            static KIND: fn(&$crate::Loaded) -> ::std::vec::Vec<::std::string::String> =
                |loaded| $crate::wrong_in::<$kind>(loaded);
        };
    };
}
