//! The preview's model ([`Preview`]): which page it shows and how (its engine, its scripts),
//! whether it's loading, shown or couldn't be, and when it's made again (a save, a choice
//! changed). No I/O: the page is served by the host, the browsers asked by its view.

mod preview;

pub use preview::{Facts, PageState, Preview};
