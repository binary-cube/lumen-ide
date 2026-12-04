//! What the module's views read, kept apart from how they draw it (plan 104, the component
//! rule): the "Open Remote Project…" wizard ([`wizard`]), the session as its views read it
//! ([`session_shown`]), on the state's framework.

pub(crate) mod checksums;
pub(crate) mod download;
pub(crate) mod properties;
pub(crate) mod review;
pub(crate) mod session_shown;
pub(crate) mod walk;
pub(crate) mod wizard;
