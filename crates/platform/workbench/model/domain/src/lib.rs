//! Workbench bounded context: UI state (layout, panels, tabs, focus), without rendering.

pub mod answers;
pub mod app_wide;
pub mod context;
pub mod corner;
pub mod cursor_symbols;
pub mod decorations;
pub mod embeddings;
pub mod formatting;
pub mod framework_names;
pub mod host;
pub mod indexing;
pub mod menus;
pub mod needs;
pub mod opening;
pub mod per_project;
pub mod pictures;
pub mod presence;
pub mod queries;
pub mod services;
pub mod settings_page;
pub mod split_tree;

// Moved to `contracts` (plan 102h): reexported so their paths here keep working.
pub use contracts::{
    concealment, diagnostics, emphasis, hints, idle, loaded, notifications, resources, running,
    session, sizes, status, tab_tint, windows,
};

pub use answers::{AnswerBook, Answers};
/// What a language offers the editor (a menu row's [`MenuWhen::Provides`]).
pub use code_intelligence::LanguageFeature;
pub use concealment::Concealment;
pub use context::{ActionContext, ContextProvider, Target};
pub use corner::FileCornerContribution;
pub use cursor_symbols::{CursorContext, CursorSymbols};
pub use decorations::{
    DecoratorContext, DocumentDecorations, LineAnnotation, LineDecorator, LineMark, MarkKind,
    ProjectDecorations, ShownDocument,
};
pub use diagnostics::{
    Diagnostic, DiagnosticsFound, DiagnosticsScope, ProjectDiagnostics, Severity,
};
pub use embeddings::EmbeddingSource;
pub use emphasis::{
    EmphasisRequest, Follow, Region, RegionEmphasis, RegionFocus, RegionKind, region_at,
};
pub use formatting::{FormatOutcome, format_active};
pub use hints::{
    Hint, HintAction, HintActionKind, HintAnchor, HintBook, HintButton, HintContribution,
    HintOutcome, HintStep, HintTour,
};
pub use host::{
    ActiveFile, BadgeKind, CHOOSE_ENGINE, CLOSE_TAB, COMMENT_LINE, COPY, ChoiceItem, ChoiceList,
    ClipboardImage, ClipboardImageReader, CommandContribution, CommandHandler,
    CommandImplementation, Completion, EditorHost, FIND_USAGES, FileRefactoring, FileText,
    FixedTab, GOTO_DECLARATION, GutterAction, GutterMark, HierarchyRow, IMPLEMENTED, Job,
    OPEN_REMOTE_PROJECT, OnChoice, OnYes, PROJECT_PANEL, Progress, Question, REFORMAT_FILE,
    RENAME_SYMBOL, RefactoringHost, Requiring, SEARCH_PROJECT, SERVICES_TOOL, SHOW_RESOURCES,
    ServicesHost, SystemHost, THEME_STUDIO, TOGGLE_PROJECT_PANEL, TOGGLE_SERVICES, TabInfo,
    ToggleTool, ToolBadge, ViewAction, ViewHost, WebEngines, WorkbenchHost, open_fixed_tabs,
};
pub use idle::{IdleAction, IdleWatch};
pub use indexing::{IndexContext, IndexProvider, ProjectIndex};
pub use loaded::{Loaded, LoadedData};
pub use menus::{
    Arranged, ContextMenuItem, EVERYWHERE, ListedMenuItems, ListedRow, MenuChoices,
    MenuContribution, MenuList, MenuPlace, MenuRow, MenuSection, MenuWhen, arrange,
};
pub use needs::{Needs, TargetKind, TargetKindSpec, kinds};
pub use notifications::{
    NoNotifier, Notification, NotificationAction, NotificationId, NotificationKind, Notifications,
    Notifier, Recent, Timeout, Toast, ToastPosition,
};
pub use opening::{FileOpening, Opening};
pub use per_project::PerProject;
pub use queries::{EntriesRequest, ProjectQueries, ProjectView};
pub use resources::{
    ActOutcome, ActionKind, ActionTarget, Activities, Activity, ActivityKind, ActivityUnit,
    CpuMeter, DiskIo, ModuleCounters, ModuleThreads, NetIo, OpenProject, Outcome, PartAction,
    PartRef, ResourceData, ResourceReporter, ResourceSnapshot, ResourceSource, ResourceUse,
};
pub use running::{CloseAnswer, CloseScope, RunningPrompt, RunningWork, StopImpact, StopVia};
pub use services::{LanguageOf, ProjectContext, ProjectEdit, ProjectKind, ProjectService};
pub use session::{
    Current, OpenGroup, OpenTab, Reopen, SavedGroup, SavedTab, SavedToolWindow, SavedView, Session,
    SessionKeeper, SessionStore,
};
pub use settings_page::{
    SettingsBlock, SettingsCard, SettingsContribution, SettingsGroup, SettingsLanguage,
    SettingsPage, SettingsRow, SettingsScope, StatusTone, merge_languages,
};
pub use sizes::LayoutSizes;
pub use status::{Indicator, StatusIndicator, SystemIndicator, SystemSign};
pub use tab_tint::{TabTone, ViewTab};
pub use windows::{Anchor, GroupAsk, ProjectWindow, TopBadge, TopBarBadge, TopBarLabelAction};
