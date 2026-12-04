//! A refactoring's plan as its page shows it (the component rule): the places and file
//! renames worked out, which of them the user chose, the replacement as the new name reads.
//! The page's list says what was chosen (a row, every place); the model changes the plan,
//! never the list. A plan worked out again keeps the choices the page carried over.

use reactive::{Effects, Model, Tracked, Write};
use refactor::Plan;

/// A row of the plan's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// A file renamed with the symbol.
    Rename(usize),
    /// A file's header: its name and how many places.
    File(usize),
    /// A place in a file.
    Place(usize, usize),
}

/// What the user chose on the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanChoice {
    /// A place, a file's places, a file's rename: chosen or left out.
    Toggle(Row),
    /// Every place chosen (or left out, when all were).
    All,
}

/// The model's state.
#[derive(Debug, Default)]
pub struct PlanShown {
    /// The plan shown (`None`: not worked out yet).
    pub plan: Tracked<Option<Plan>>,
}

/// What changes it.
#[derive(Debug)]
pub enum PlanMessage {
    /// The plan worked out (again), its choices as the page carried them over.
    Show(Option<Box<Plan>>),
    Choose(PlanChoice),
    /// Its places replaced by `name` (the new name typed).
    Replace(String),
}

/// `row` chosen or left out in `plan`.
fn toggle(plan: &mut Plan, row: Row) {
    match row {
        Row::Rename(i) => {
            if let Some(r) = plan.renames.get_mut(i) {
                r.chosen = !r.chosen;
            }
        }
        Row::File(i) => {
            let all = plan.files.get(i).is_some_and(|f| f.occurrences.iter().all(|o| o.chosen));
            plan.choose_file(i, !all);
        }
        Row::Place(i, j) => {
            if let Some(o) = plan.files.get_mut(i).and_then(|f| f.occurrences.get_mut(j)) {
                o.chosen = !o.chosen;
            }
        }
    }
}

impl Model for PlanShown {
    type Message = PlanMessage;
    const NAME: &'static str = "refactor-plan";

    fn apply(&mut self, message: PlanMessage, write: &mut Write) {
        match message {
            PlanMessage::Show(plan) => self.plan.set(write, plan.map(|p| *p)),
            PlanMessage::Choose(choice) => {
                if self.plan.get().is_none() {
                    return;
                }
                self.plan.update(write, |plan| {
                    let Some(plan) = plan else { return };
                    match choice {
                        PlanChoice::Toggle(row) => toggle(plan, row),
                        PlanChoice::All => {
                            let (chosen, _) = plan.chosen();
                            let total: usize = plan.files.iter().map(|f| f.occurrences.len()).sum();
                            plan.choose_all(chosen < total);
                        }
                    }
                });
            }
            PlanMessage::Replace(name) => {
                if self.plan.get().is_some() {
                    self.plan.update(write, |plan| {
                        if let Some(plan) = plan {
                            plan.set_replacement(&name);
                        }
                    });
                }
            }
        }
    }

    fn effects(&mut self, _run: &mut Effects<'_, PlanMessage>) {}
}

#[cfg(test)]
#[path = "../../tests/unit/application/plan_shown.rs"]
mod tests;
