//! What modules build their views with: the [`Viewer`] contract (a view in a tab or a tool
//! window), the design system ([`ds`]), the [`Palette`], [`Splitter`]s, tooltips, side
//! panels, tree rows and trees on columns, the color picker, code drawing, the log view, charts, metric cards, bars with "…" and columns fitted by priority, the "Services"
//! window's contribution point. Kept apart from the workbench's own
//! screens (settings, editor, tabs…), which change often: changing those recompiles only the
//! app, not every module.

pub mod anchors;
pub mod anim;
pub mod asked;
pub mod backdrop;
pub mod button_row;
pub mod capabilities;
pub mod card_preview;
pub mod changed_files;
pub mod charts;
pub mod code_tokens;
pub mod color_picker;
pub mod columns;
pub mod control;
pub mod corner_bar;
pub mod data_grid;
pub mod date_range;
pub mod decorations;
pub mod deferred;
pub mod diagram;
pub mod drag_card;
pub mod ds;
pub mod editor_toolbar;
pub mod form;
pub mod frames;
pub mod given;
pub mod hint_card;
pub mod icicle;
pub mod level_picker;
pub mod list_view;
pub mod log_view;
pub mod metric_card;
pub mod multiline;
pub mod overflow;
pub mod painter;
pub mod palette;
pub mod picker;
pub mod progress_ring;
pub mod project_rail;
pub mod read_text;
pub mod result_pane;
pub mod row_keys;
pub mod screen_widgets;
pub mod scroll_state;
pub mod scrollbar;
pub mod search_field;
pub mod services;
pub mod severity;
pub mod shortcuts;
pub mod side_scroll;
pub mod sleep;
pub mod slider;
pub mod snippets;
pub mod splitter;
pub mod tab_strip;
pub mod table;
pub mod tag_colors;
pub mod template_preview;
pub mod text_options;
pub mod toast;
pub mod tools;
pub mod tooltip;
pub mod tree;
pub mod tree_table;
pub mod tree_view;
pub mod viewer;
pub mod wrapped;

pub use anim::Tween;
pub use backdrop::{BackdropRole, BackdropStyle};
pub use card_preview::{CardPaint, CardPreview};
pub use code_tokens::{CodeLine, draw_code, draw_code_part, draw_runs_part};
pub use color_picker::{ColorPick, ColorPicker, PICKER_EXTENSION, PickerAction};
pub use date_range::{Date, DateLocale, DateRangePicker, PickerEvent, Preset};
pub use editor_toolbar::{
    EditorState, EditorToolbar, EditorToolbarProvider, MarkState, StatementMark, ToolbarAction,
    ToolbarContext, ToolbarPaint,
};
pub use frames::Frames;
pub use given::Given;
pub use icicle::{Icicle, IcicleCell, IcicleEvent, IcicleLabels, IcicleNode, IciclePaint};
pub use level_picker::{LEVEL_PICKER_EXTENSION, LevelChoices, LevelClick, LevelPick, LevelPicker};
pub use log_view::{Log, LogKind, LogLine, LogView};
pub use metric_card::{CardAreas, CardForm, CardSeries, MetricCard, metric_card};
pub use multiline::{MultilineField, MultilineSpec};
pub use painter::Painter;
pub use palette::{Palette, SyntaxColors};
pub use read_text::{Block, BlockKind, ReadText, TextPos};
pub use scroll_state::ScrollState;
pub use scrollbar::{
    AutoHide, EdgeScrollbar, ScrollMetrics, Scrollbar, ScrollbarHover, ScrollbarLook,
    ScrollbarStyle, ScrollbarVisibility,
};
pub use services::{
    ProjectServices, ServiceId, ServiceNode, ServiceProvider, ServiceState, ServiceTab,
    ServicesContext,
};
pub use severity::Level;
pub use side_scroll::SideScroll;
pub use slider::{SliderArea, SliderSpec, SliderStyle, slider};
pub use splitter::{Orientation, Splitter, SplitterStyle};
pub use text_options::TextOptions;
pub use toast::{StackPlace, ToastHit, ToastStack};
pub use tools::panel::{
    KeyReach, PanelButton, PanelContext, PanelMemento, Problem, ToolPanel, ToolPanelAction, Usage,
};
pub use tools::window::{Dock, ToolContent, ToolWindow, ToolWindowProvider};
pub use tooltip::{Tip, Tooltips};
pub use tree::TreeList;
pub use tree_table::{
    Align, CellValue, Ink, Span, SpanStyle, TableCell, TableColumn, TableEvent, TablePaint,
    TableRow, TreeTable,
};
pub use viewer::{
    AppRequest, Asked, BesideText, FileView, FilesTaken, InTab, KeyPress, Lockable, ModalButton,
    ModalStatus, ModalView, OpenView, Placed, Pointing, PressMods, PressedKey, Restored, RowLook,
    Selecting, TextEditing, Upkeep, ViewMemory, ViewMenuEntry, Viewer, ViewerAction, ViewerCursor,
    ViewerKey, ViewerKind, ViewerPaint, ViewerPriority, ViewerProvider, WebEngine, WebEvent,
    WebPage, WebSource, WebView, WithHost, Zoomable,
};

/// The tests' counting allocator (a frame drawn again must allocate nothing).
#[cfg(test)]
#[path = "../tests/unit/allocations.rs"]
pub(crate) mod allocations;
