//! The detail's sizes (logical pixels) and tints (alpha of the color they tint).

/// The detail's head (logical pixels): "Back" (its room besides the label, its lead, its
/// height), the part's icon (its side, below the line's top), the close button (nudged right
/// and up), between the icon and the name and before the close button, the title's line and
/// the room it takes.
pub(super) const BACK_ROOM: f32 = 30.0;
pub(super) const BACK_LEAD: f32 = 6.0;
pub(super) const BACK_H: f32 = 28.0;
pub(super) const HEAD_ICON: f32 = 18.0;
pub(super) const HEAD_ICON_TOP: f32 = 3.0;
pub(super) const CLOSE_NUDGE: f32 = 6.0;
pub(super) const CLOSE_UP: f32 = 2.0;
pub(super) const HEAD_GAP: f32 = 10.0;
pub(super) const CLOSE_GAP: f32 = 6.0;
pub(super) const TITLE_H: f32 = 24.0;
pub(super) const TITLE_ROOM: f32 = 28.0;
/// The owner's line (logical pixels): its height, the room its buttons keep, its least, between
/// its buttons, the room it takes; a part's actions' row and a button's height.
pub(super) const OWNER_H: f32 = 20.0;
pub(super) const OWNER_BUTTONS_ROOM: f32 = 150.0;
pub(super) const OWNER_LEAST: f32 = 60.0;
pub(super) const BUTTON_GAP: f32 = 6.0;
pub(super) const OWNER_ROOM: f32 = 30.0;
pub(super) const ACTION_ROW: f32 = 40.0;
pub(super) const ACTION_H: f32 = 30.0;
/// The "gone" banner (logical pixels): its height, its icon, its text's start and the room it
/// leaves, below it.
pub(super) const GONE_H: f32 = 30.0;
pub(super) const GONE_ICON: f32 = 14.0;
pub(super) const GONE_TEXT_X: f32 = 28.0;
pub(super) const GONE_TEXT_ROOM: f32 = 36.0;
pub(super) const GONE_GAP: f32 = 10.0;
/// The detail's card (logical pixels): its inset, above and below its content, a chart's
/// height and title, between charts; its ground (of the text's color).
pub(super) const DETAIL_PAD: f32 = 14.0;
pub(super) const DETAIL_TOP: f32 = 10.0;
pub(super) const DETAIL_BOTTOM: f32 = 6.0;
pub(super) const CHART_H: f32 = 96.0;
pub(super) const CHART_TITLE_H: f32 = 20.0;
pub(super) const CHART_GAP: f32 = 14.0;
pub(super) const DETAIL_FILL: f32 = 0.025;
/// A stat's card (logical pixels): between cards, its height, its inset, its label's top and
/// line, its value's, its note's, below the cards; between its pieces; its ground (of the
/// text's color).
pub(super) const STAT_GAP: f32 = 10.0;
pub(super) const STAT_H: f32 = 58.0;
pub(super) const STAT_PAD: f32 = 10.0;
pub(super) const STAT_LABEL_TOP: f32 = 6.0;
pub(super) const STAT_LABEL_H: f32 = 16.0;
pub(super) const STAT_VALUE_TOP: f32 = 22.0;
pub(super) const STAT_VALUE_H: f32 = 22.0;
pub(super) const STAT_NOTE_TOP: f32 = 42.0;
pub(super) const STAT_NOTE_H: f32 = 14.0;
pub(super) const STATS_BOTTOM: f32 = 6.0;
pub(super) const PIECE_GAP: f32 = 14.0;
pub(super) const STAT_FILL: f32 = 0.03;
/// The lists (logical pixels): a fact's or a thread's line; a program's row, the room its
/// actions take and a button, its state's start from the end and its name's room; an
/// operation's line, its room besides its name, its bar and its row.
pub(super) const LINE_ROW: f32 = 22.0;
pub(super) const PROGRAM_ROW: f32 = 26.0;
pub(super) const PROGRAM_ACTIONS_ROOM: f32 = 34.0;
pub(super) const PROGRAM_BUTTON: f32 = 28.0;
pub(super) const PROGRAM_STATE_X: f32 = 90.0;
pub(super) const PROGRAM_NAME_ROOM: f32 = 160.0;
pub(super) const OPERATION_LINE_H: f32 = 20.0;
pub(super) const OPERATION_ROOM: f32 = 36.0;
pub(super) const OPERATION_BAR_H: f32 = 3.0;
pub(super) const OPERATION_ROW: f32 = 36.0;
