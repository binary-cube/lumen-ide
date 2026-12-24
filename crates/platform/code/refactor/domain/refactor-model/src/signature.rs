//! What a Change Signature needs: the function changed, how a language writes its parameters
//! and its calls, and the project's ports.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use crate::application::{Resolver, Sources};

/// A parameter as declared.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Param {
    /// Written before the type (`private readonly`, `&`, `...` go in `prefix` / `suffix`
    /// as the language's syntax decides).
    pub prefix: String,
    pub type_hint: String,
    /// Without a PHP variable's `$` (the syntax adds it).
    pub name: String,
    /// The default value's text (empty: none).
    pub default: String,
    /// Takes the remaining arguments (`...$rest`).
    pub variadic: bool,
    /// Passed by reference (`&$out`).
    pub by_ref: bool,
}

/// A parameter of the new signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewParam {
    /// An existing parameter (`from`: its old position), maybe renamed / retyped.
    Kept { from: usize, param: Param },
    /// A new one; `value` is what the existing calls pass for it (empty: its default).
    Added { param: Param, value: String },
}

impl NewParam {
    pub fn param(&self) -> &Param {
        match self {
            Self::Kept { param, .. } | Self::Added { param, .. } => param,
        }
    }

    pub fn param_mut(&mut self) -> &mut Param {
        match self {
            Self::Kept { param, .. } | Self::Added { param, .. } => param,
        }
    }
}

/// How a language writes calls (what tells a call of the changed function apart).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CallRules {
    /// Before a method's name (`->`, `::`, `.`).
    pub member_access: &'static [&'static str],
    /// Words before a function's name where it's declared, not called (`function`).
    pub declares: &'static [&'static str],
    /// Before the name of a type being constructed (`new`).
    pub constructs: Option<&'static str>,
    /// What a variable's name starts with (`$name(` calls a variable, not the function).
    pub sigil: Option<char>,
}

/// How a language writes and reads a parameter, and its calls.
pub trait SignatureSyntax: std::fmt::Debug {
    /// How it writes calls (none known: no call is found).
    fn calls(&self) -> CallRules {
        CallRules::default()
    }
    /// The files whose declarations it reads (their extensions).
    fn extensions(&self) -> &'static [&'static str];
    fn parse(&self, text: &str) -> Param;
    fn render(&self, param: &Param) -> String;
    /// A named argument's name and value (`limit: 10` in PHP 8), if `arg` is one.
    fn named_argument<'a>(&self, _arg: &'a str) -> Option<(&'a str, &'a str)> {
        None
    }
    /// Writes a named argument (when an argument can't be positional).
    fn render_named(&self, _name: &str, value: &str) -> Option<String> {
        let _ = value;
        None
    }
}

/// What is changed: the function and where its parameters are declared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureTarget {
    /// The name the calls use (a constructor's: its class).
    pub name: String,
    pub kind: CallKind,
    /// The declaration's file and its parameter list's inside.
    pub path: PathBuf,
    pub params: Range<usize>,
    pub old: Vec<Param>,
}

/// How the calls look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallKind {
    /// `name(`
    Function,
    /// `->name(`, `::name(`, `.name(`
    Method,
    /// `new Name(`
    Constructor,
}

/// Everything a Change Signature needs on a background thread.
#[derive(Clone)]
pub struct SignatureContext {
    pub target: SignatureTarget,
    pub sources: Arc<dyn Sources + Send + Sync>,
    pub resolver: Arc<dyn Resolver + Send + Sync>,
    pub syntax: Arc<dyn SignatureSyntax + Send + Sync>,
}

impl std::fmt::Debug for SignatureContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignatureContext").field("target", &self.target).finish_non_exhaustive()
    }
}
