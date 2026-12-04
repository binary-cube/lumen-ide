//! What modules ask of each other (see `docs/plan/69-comunicare-module.md`): each request is a
//! [`kernel::Request`] with the data it carries and the answer it gets, grouped by what it's
//! about. Nothing here knows who answers; whoever asks handles nobody answering. Beside them,
//! the workbench's contracts of a domain of their own (plan 102h): the resources and the work
//! running, the notifications, the hints, the diagnostics, the region emphasis, the saved
//! session and sizes, the idle actions, the status signs, the windows, the tab tints.

pub mod agents;
pub mod browsers;
pub mod concealment;
pub mod decorations;
pub mod diagnostics;
pub mod emphasis;
pub mod hints;
pub mod idle;
pub mod loaded;
pub mod notifications;
pub mod profiling;
pub mod resources;
pub mod running;
pub mod scenes;
pub mod session;
pub mod sizes;
pub mod sleep;
pub mod status;
pub mod tab_tint;
pub mod terminal;
pub mod windows;
