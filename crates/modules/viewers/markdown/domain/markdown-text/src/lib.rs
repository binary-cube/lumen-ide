//! What a Markdown document's text holds beyond CommonMark, read without layout: GitHub's
//! extras in a paragraph's plain text (bare links, `:shortcodes:`, heading anchors) and the
//! little HTML it carries, as tokens. Nothing is executed or fetched.

pub mod html;
pub mod inline;
