//! Who the files written on the server belong to (step 3): as the server makes them, as the
//! project's folder, or a chosen owner and group — from the server's accounts, read by the
//! browsing session (never on the UI thread), in a list to choose from. FTP can't change
//! owners: said instead of the choices.

use remote::properties::Principal;
use ui_components::ds::space;
use ui_components::picker::{PickerColumn, PickerEvent, PickerItem, TableRows};

use super::*;

/// "Write as" (logical pixels): its line, its step, the room after the account's choices.
const WRITE_AS_LINE: f32 = 28.0;
const WRITE_AS_STEP: f32 = 44.0;
const CHOICES_FOOT: f32 = 20.0;

/// One of the two lists: the owner's, the group's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Account {
    Owner,
    Group,
}

/// The three ways, in their pills' order.
const KINDS: [&str; 3] =
    ["remote.write_as_server", "remote.write_as_project", "remote.write_as_chosen"];

impl ConnectView {
    /// Owners can be changed over this protocol.
    pub(super) fn owners_changeable(&self) -> bool {
        self.model().owners_changeable()
    }

    /// The pill of `write_as`.
    fn kind_of(write_as: &WriteAs) -> usize {
        match write_as {
            WriteAs::Server => 0,
            WriteAs::Project => 1,
            WriteAs::Chosen { .. } => 2,
        }
    }

    /// A pill clicked.
    pub(super) fn write_as_kind(&mut self, i: usize) {
        self.tell(WizardMessage::WriteAsKind(i));
    }

    fn chosen(&self, account: Account) -> Option<&Principal> {
        match (&self.form_choices().write_as, account) {
            (WriteAs::Chosen { owner, .. }, Account::Owner) => owner.as_ref(),
            (WriteAs::Chosen { group, .. }, Account::Group) => group.as_ref(),
            _ => None,
        }
    }

    fn accounts_of(&self, account: Account) -> &[Principal] {
        let Some(read) = self.model().server_accounts.get() else { return &[] };
        match account {
            Account::Owner => &read.accounts.users,
            Account::Group => &read.accounts.groups,
        }
    }

    /// A list opened from its field: "as the server makes it" first, then each account.
    pub(super) fn open_accounts(&mut self, account: Account) {
        let accounts = self.accounts_of(account);
        let mut items = vec![PickerItem::person(t("remote.write_as_unset"), "")];
        items.extend(accounts.iter().map(|a| {
            let id = a.id.map(|n| n.to_string()).unwrap_or_default();
            PickerItem::person(a.name.clone().unwrap_or_else(|| a.to_string()), "")
                .with_cells(vec![id])
        }));
        let chosen = match self.chosen(account) {
            Some(c) => accounts.iter().position(|a| a.same(c)).map(|i| i + 1),
            None => Some(0),
        };
        let id = match account {
            Account::Owner => "UID",
            Account::Group => "GID",
        };
        let columns = vec![
            PickerColumn { title: t("remote.props_account"), width: 0.0, right: false },
            PickerColumn { title: id.into(), width: 64.0, right: true },
        ];
        self.picker.open_with(items, chosen, Box::new(TableRows::new(columns)));
        self.picking = Some(account);
    }

    /// What the open list said.
    pub(super) fn picked(&mut self, event: Option<PickerEvent>) {
        let Some(event) = event else { return };
        let Some(account) = self.picking.take() else { return };
        let PickerEvent::Chosen(at) = event else { return };
        let picked = at.checked_sub(1).and_then(|i| self.accounts_of(account).get(i).cloned());
        let owner = account == Account::Owner;
        self.tell(WizardMessage::Account { owner, chosen: picked });
        self.picker.close();
    }

    /// The project folder's owner or group, as read from the server.
    pub(super) fn project_account(&self, account: Account) -> Option<&Principal> {
        let project = self.model().server_accounts.get().as_ref()?.project.as_ref()?;
        match account {
            Account::Owner => project.owner.as_ref(),
            Account::Group => project.group.as_ref(),
        }
    }

    /// The owner and the group side by side under the pills at `y`: lists to choose from
    /// (`choosing`), or read from the project's folder (shown, not chosen).
    fn paint_account_choices(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (column, small): (Column, &text_layout::Font),
        (y, choosing): (f32, bool),
    ) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let Column { x0, width } = column;
        let gap = px(PAIR_GAP);
        let half = ((width - gap) / 2.0).floor();
        let loading = self.model().server_accounts.get().is_none();
        let reading = t("remote.listing");
        for (i, (account, key)) in
            [(Account::Owner, "remote.props_owner"), (Account::Group, "remote.props_group")]
                .into_iter()
                .enumerate()
        {
            let fx = x0 + i as f32 * (half + gap);
            let title = pen.text.shape_line(&t(key), small);
            draw_text(
                pen.layer,
                (&title, (fx, ds::optical_baseline(y, px(LABEL_H), small)), p.text_muted),
            );
            let r = Rect::new((fx, y + px(FIELD_TOP)), (half, px(CHOICE_H)));
            let value = if choosing {
                self.chosen(account).map(ToString::to_string)
            } else {
                self.project_account(account)
                    .map(|p| p.name.clone().unwrap_or_else(|| p.to_string()))
            }
            .unwrap_or_default();
            let unset = t("remote.write_as_unset");
            let enabled = choosing && !self.accounts_of(account).is_empty();
            let hit = Hit::Account(account);
            ds::dropdown(
                &mut pen.lend(),
                r,
                ds::DropdownSpec {
                    value: &value,
                    open: self.picking == Some(account),
                    hovered: self.hover == Some(hit),
                    enabled,
                    note: loading.then_some(reading.as_str()),
                    placeholder: Some(&unset),
                },
            );
            if enabled {
                self.hits.push((r, hit));
                self.account_fields.push((account, r));
            }
        }
    }

    /// The block: its label, the three pills (FTP: why not), then, for the project's folder
    /// and the chosen ones, the owner and the group side by side: read from the folder
    /// (shown, not chosen) or lists to choose from. The pills stay short whatever the names.
    pub(super) fn paint_write_as(
        &mut self,
        pen: Pen<'_, '_>,
        (column, fonts): (Column, &Fonts),
        y: &mut f32,
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let Column { x0, width } = column;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let small = &fonts.small;
        let label = text.shape_line(&t("remote.write_as"), small);
        draw_text(
            layer,
            (&label, (x0, ds::optical_baseline(*y, px(LABEL_H), small)), p.text_muted),
        );
        *y += px(LABEL_ROOM);
        if !self.owners_changeable() {
            let note = ds::ellipsize(text, (&t("remote.write_as_ftp"), &fonts.ui), width);
            let shaped = text.shape_line(&note, &fonts.ui);
            draw_text(
                layer,
                (&shaped, (x0, ds::optical_baseline(*y, px(WRITE_AS_LINE), &fonts.ui)), p.text),
            );
            *y += px(WRITE_AS_STEP);
            return;
        }
        let selected = Self::kind_of(&self.form_choices().write_as);
        let mut x = x0;
        for (i, key) in KINDS.iter().enumerate() {
            let name = t(key);
            let hit = Hit::WriteAs(i);
            let r = ds::choice(
                &mut Pen { layer, text, icons, ds },
                ds::ChoiceSpec {
                    x,
                    mid: *y + px(space::LG),
                    label: &name,
                    selected: selected == i,
                    hovered: self.hover == Some(hit),
                },
            );
            self.hits.push((r, hit));
            x = r.max_x() + px(space::SM);
        }
        *y += px(WRITE_AS_STEP);
        if selected == 0 {
            *y += px(space::XS);
            return;
        }
        self.paint_account_choices(
            &mut Pen { layer, text, icons, ds },
            (column, small),
            (*y, selected == 2),
        );
        *y += px(FIELD_TOP) + px(CHOICE_H) + px(CHOICES_FOOT);
    }
}
