//! What the comparison module contributes as it activates.

use super::*;

/// What a file's comparison needs: one file (plan 108; several chosen: none compared).
const ONE_FILE: workbench_model::Needs =
    workbench_model::Needs::kinds(&[workbench_model::kinds::FILE]).one();

impl CompareModule {
    /// What the comparison module contributes as it activates.
    pub(super) fn contribute(&self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        // Its threads: their CPU counts on its row in the Task Manager.
        ctx.contribute(workbench_model::ModuleThreads(&["compare-diff"]));
        ctx.contribute::<Arc<dyn ViewerProvider>>(Arc::new(Provider));
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: COMPARE_CLIPBOARD,
                label: "Compare with Clipboard",
                menu: Some(command_model::MenuAt::new(
                    workbench_model::menus::sections::EDIT_CLIPBOARD,
                    50,
                )),
                shortcuts: &[],
            },
            icon: Some("compare"),
            handler: Arc::new(CompareClipboard),
        });
        ctx.contribute(ContextMenuItem::new(
            (COMPARE_CLIPBOARD, &[MenuPlace::Editor]),
            (MenuSection::Clipboard, 40),
        ));
        ctx.contribute(CommandContribution {
            spec: CommandSpec {
                id: COMPARE_WITH_ACTIVE,
                label: "Compare with Active File",
                menu: None,
                shortcuts: &[],
            },
            icon: Some("compare"),
            handler: Arc::new(CompareWithActive),
        });
        // A tree file's "Compare with ›": while another file is active.
        ctx.contribute(
            ContextMenuItem::new(
                (COMPARE_WITH_ACTIVE, &[MenuPlace::TreeFile]),
                (MenuSection::Compare, 10),
            )
            .label("compare.active_file")
            // One file compared (plan 108).
            .needs(ONE_FILE),
        );
        // A tab's "Compare with ›": the other tabs, then the clipboard.
        ctx.contribute(ListedMenuItems {
            id: OTHER_TABS,
            icon: Some("compare"),
            places: &[MenuPlace::Tab],
            section: MenuSection::Compare,
            list: Arc::new(OtherTabs),
        });
        ctx.contribute(
            ContextMenuItem::new(
                (COMPARE_CLIPBOARD, &[MenuPlace::Tab]),
                (MenuSection::Compare, 20),
            )
            .label("compare.clipboard")
            .needs(ONE_FILE),
        );
        // A tree file's "Compare with ›": while the clipboard holds text.
        ctx.contribute(
            ContextMenuItem::new(
                (COMPARE_CLIPBOARD, &[MenuPlace::TreeFile]),
                (MenuSection::Compare, 20),
            )
            .label("compare.clipboard")
            .needs(ONE_FILE),
        );
        for (id, label, shortcuts, action) in ACTIONS {
            ctx.contribute(CommandContribution {
                spec: CommandSpec { id, label, menu: None, shortcuts },
                icon: None,
                handler: Arc::new(ViewAction { view: VIEW, action }),
            });
        }
        Ok(())
    }
}
