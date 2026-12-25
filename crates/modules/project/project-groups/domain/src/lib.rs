//! The projects sharing a window, pure: the rows of a project's menu as the app hands them
//! back, and which project comes before or after another.

/// A row of a project's menu on the rail: what it does, and to which project (its identity
/// among the open ones).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailRow {
    /// Shown.
    Show(u64),
    /// Moved to a window of its own.
    OwnWindow(u64),
    /// Closed.
    Close(u64),
    /// Moved to the window of another project.
    Join { project: u64, beside: u64 },
}

impl RailRow {
    /// The row's id in the menu ([`Self::parse`] reads it back).
    pub fn id(self) -> String {
        match self {
            Self::Show(p) => format!("show:{p}"),
            Self::OwnWindow(p) => format!("own-window:{p}"),
            Self::Close(p) => format!("close:{p}"),
            Self::Join { project, beside } => format!("join:{project}:{beside}"),
        }
    }

    /// The row with this id (`None`: not one of these).
    pub fn parse(id: &str) -> Option<Self> {
        let (kind, rest) = id.split_once(':')?;
        match kind {
            "show" => Some(Self::Show(rest.parse().ok()?)),
            "own-window" => Some(Self::OwnWindow(rest.parse().ok()?)),
            "close" => Some(Self::Close(rest.parse().ok()?)),
            "join" => {
                let (project, beside) = rest.split_once(':')?;
                Some(Self::Join { project: project.parse().ok()?, beside: beside.parse().ok()? })
            }
            _ => None,
        }
    }
}

/// The project after `current` in `group` (`forward`; else before), around its ends; `None`
/// when it's alone or not there.
pub fn beside(group: &[u64], current: u64, forward: bool) -> Option<u64> {
    let at = group.iter().position(|p| *p == current)?;
    let step = if forward { 1 } else { group.len() - 1 };
    group.get((at + step) % group.len()).copied().filter(|p| *p != current)
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
