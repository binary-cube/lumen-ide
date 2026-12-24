//! Shared kernel: identifiers, text positions and the event bus, common to all contexts.
//!
//! The rule: only concepts that **all** contexts understand the same way go here.
//! Anything else belongs to a bounded context.

pub mod anim;
pub mod brand;
pub mod cache;
pub mod clock;
pub mod color;
pub mod cpu;
pub mod event;
pub mod eventually;
pub mod failure;
pub mod fuzzy;
pub mod geometry;
pub mod hash;
pub mod id;
pub mod ignore;
pub mod memory;
pub mod paths;
pub mod probe;
pub mod queue;
pub mod request;
pub mod scratch;
pub mod secret;
pub mod slot;
pub mod string;
pub mod sync;
pub mod text;
pub mod time;
pub mod transforms;
pub mod wake;
pub mod work;

pub use cache::{GenerationalCache, Interner, Memo, Packed, Purge, SharedMemo, cache_stamp};
pub use color::Rgba;
pub use event::{DomainEvent, EventBus, Subscription};
pub use failure::{Failure, FailureKind};
pub use fuzzy::{FuzzyStyle, fuzzy_match, fuzzy_score};
pub use geometry::{Corners, PhysicalSize, Point, Rect, Size};
pub use id::{DocumentId, LanguageId, ModuleId, ProjectId};
pub use paths::{DependencyFinder, ProjectDirs, in_dependencies, in_dependencies_or_git};
pub use queue::{Batch, Coalescing, Latest, QueueStats, SharedQueue};
pub use request::Request;
pub use scratch::Scratch;
pub use secret::{Secret, SecretStore};
pub use slot::Slot;
pub use string::Text;
pub use text::{ByteOffset, ByteRange, Column, Line, TextPosition, TextRange};
pub use wake::WakeSlot;
pub use work::{Cancel, Pending, Pool, Priority, Work};

/// How a worker wakes whoever waits for its result (a window, to poll it): one type for all.
pub type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;
