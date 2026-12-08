//! The question an import asks when some of its templates answer an abbreviation the place
//! already has: shown in the form's and the preview's place (the list stays), its answers in
//! a footer of their own with the keys they take — keep both (the main one, `↵`), replace
//! (in the danger color: the place's ones go), keep mine, or let the import go (`esc`).

use code_templates_domain::{Clash, Incoming};
use kernel::Rect;
use ui_components::ds::{self, FooterButton, ScenePen};

use super::{Hit, ManagerMessage, ManagerView};
use crate::application::exchange::Exchange;

/// The most clashing abbreviations named in the question (the others counted).
const NAMED: usize = 8;

/// The answers, as their footer shows them from the right.
const ANSWERS: [Option<Clash>; 4] =
    [Some(Clash::Both), Some(Clash::Replace), Some(Clash::Keep), None];

impl ManagerView {
    /// The import's templates, while its question is asked.
    pub(super) fn asking(&self) -> Option<Incoming> {
        match self.store.model().exchange.get() {
            Some(Exchange::Asking { incoming, .. }) => Some(incoming.clone()),
            _ => None,
        }
    }

    /// The question answered (`None`: the import let go).
    pub(super) fn settle(&mut self, answer: Option<Clash>) {
        self.store.send(ManagerMessage::Settle(answer));
        self.store.drain();
    }

    /// The question in `area`: what clashes, then its answers.
    pub(super) fn paint_question(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (area, incoming): (Rect, &Incoming),
    ) {
        let ds = pen.ds;
        let foot_h = ds.px(ds::MODAL_FOOTER_H);
        let content =
            Rect::new((area.min_x(), area.min_y()), (area.size.width, area.size.height - foot_h));
        let foot = Rect::new((area.min_x(), content.max_y()), (area.size.width, foot_h));
        let count = incoming.clashing.len();
        let title = i18n::tr!("code_templates.import_clash", count = count);
        let mut names: Vec<&str> = incoming
            .clashing
            .iter()
            .filter_map(|&i| incoming.templates.get(i))
            .filter_map(|t| t.abbreviations.first().map(String::as_str))
            .take(NAMED)
            .collect();
        let more =
            (count > NAMED).then(|| i18n::tr!("code_templates.and_more", count = count - NAMED));
        if let Some(more) = &more {
            names.push(more);
        }
        let detail = names.join(", ");
        ds::empty_state(&mut pen.layer(Some(area)), content, (&title, Some(&detail)));
        let labels = [
            i18n::t("code_templates.keep_both"),
            i18n::t("code_templates.replace"),
            i18n::t("code_templates.keep_mine"),
            i18n::t("code_templates.cancel"),
        ];
        let (choose, close) =
            (i18n::t("code_templates.hint_both"), i18n::t("code_templates.hint_cancel"));
        let mut layer = pen.layer(Some(area));
        let right = ds::footer(&mut layer, foot, &[(&["↵"], &choose), (&["esc"], &close)]);
        let hovered = |i: usize| {
            self.hovered
                .is_some_and(|p| self.exchanging.answers.get(i).is_some_and(|r| r.contains(p)))
        };
        let buttons: Vec<FooterButton<'_>> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| FooterButton {
                label,
                main: i == 0,
                danger: i == 1,
                enabled: true,
                hovered: hovered(i),
                separated: i == 3,
                ..FooterButton::default()
            })
            .collect();
        let (rects, _) = ds::footer_buttons(&mut layer, (right, foot.center().y), &buttons);
        for (r, answer) in rects.iter().zip(ANSWERS) {
            self.hits.push((*r, Hit::Settle(answer)));
        }
        self.exchanging.answers = rects;
    }
}
