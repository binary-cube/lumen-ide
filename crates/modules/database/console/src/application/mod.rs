//! What the views wait for, kept apart from how they draw it (plan 104, the component rule):
//! the consoles' texts a jump looks through ([`texts`]), and what a console's runner shows
//! ([`console_state`]), on the state's framework.

pub mod console_state;
pub mod history_state;
pub mod profile_read;
pub mod result_export;
pub mod texts;
