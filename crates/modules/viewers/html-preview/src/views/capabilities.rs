//! What the page's view does beyond what every view does: its corner and its menus, its page,
//! its file's saves.

use super::*;
use ui_components::corner_bar::{CornerButton, CornerItem};
use ui_components::{ViewMenuEntry, WebEngine, WebEvent, WebPage, WebSource};

impl ui_components::InTab for HtmlPreview {
    /// Its sleeping's rows ("Put to Sleep"; asleep, "Wake Up").
    fn tab_menu(&self) -> Vec<ViewMenuEntry> {
        self.sleep.tab_menu()
    }

    fn tab_icon(&self) -> Option<&'static str> {
        self.sleep.tab_icon()
    }

    /// "Wake Up" brings its tab to the front first: shown, it comes back.
    fn tab_row_activates(&self, id: &str) -> bool {
        id == ui_components::sleep::WAKE_ACTION
    }

    fn corner(&self) -> Vec<CornerItem> {
        vec![
            CornerItem {
                id: RELOAD,
                button: CornerButton { icon: "refresh", ..Default::default() },
                tooltip: i18n::t("html_preview.reload"),
            },
            CornerItem {
                id: ENGINE,
                button: CornerButton { icon: "cpu", menu: true, ..Default::default() },
                tooltip: i18n::t("html_preview.engine"),
            },
            CornerItem {
                id: SCRIPTS,
                button: CornerButton {
                    icon: "braces",
                    on: self.preview.choices().scripts,
                    ..Default::default()
                },
                tooltip: i18n::t(if self.preview.choices().scripts {
                    "html_preview.scripts_on"
                } else {
                    "html_preview.scripts_off"
                }),
            },
            CornerItem {
                id: OPEN_IN,
                button: CornerButton { icon: "arrow-up-right", menu: true, ..Default::default() },
                tooltip: i18n::t("html_preview.open_in"),
            },
        ]
    }

    fn corner_menu(&self, id: &str) -> Vec<ViewMenuEntry> {
        let facts = kernel::sync::Locked::locked(&*self.told).clone();
        match id {
            ENGINE => engine_rows(&self.preview, facts.engines),
            OPEN_IN => browser_rows(facts.browsers.as_deref()),
            _ => Vec::new(),
        }
    }
}

/// The engine's rows: each engine, the one showing it checked, one missing here greyed out.
fn engine_rows(preview: &Preview, engines: workbench_model::WebEngines) -> Vec<ViewMenuEntry> {
    let shown = preview.engine_shown(engines);
    let row = |id: &str, label: &str, (here, on): (bool, bool)| {
        ViewMenuEntry::item(id, i18n::t(label)).disabled_if(!here).checked_if(on)
    };
    vec![
        row(
            ENGINE_OWN,
            "html_preview.engine_own",
            (engines.own || engines.own_downloadable, shown == EngineChoice::Own),
        ),
        row(
            ENGINE_SYSTEM,
            "html_preview.engine_system",
            (engines.system, shown == EngineChoice::System),
        ),
    ]
}

/// "Open In" rows: each browser found, the default first and marked; the system's default by
/// its own way while none is known (and a greyed "looking" row while they're looked for).
fn browser_rows(browsers: Option<&[contracts::browsers::BrowserChoice]>) -> Vec<ViewMenuEntry> {
    let found = browsers.unwrap_or_default();
    let mut rows = Vec::new();
    if !found.iter().any(|b| b.default) {
        rows.push(ViewMenuEntry::item(OPEN_WITH, i18n::t("html_preview.default_browser")));
    }
    for browser in found {
        let label = if browser.default {
            i18n::tr!("html_preview.is_default", name = browser.name.as_str())
        } else {
            browser.name.clone()
        };
        let row = ViewMenuEntry::item(format!("{OPEN_WITH}{}", browser.id), label);
        rows.push(row.with_icon(browser.icon.unwrap_or("globe")));
    }
    if browsers.is_none() {
        rows.push(ViewMenuEntry::item("", i18n::t("html_preview.looking")).disabled_if(true));
    }
    rows
}

impl ui_components::WebView for HtmlPreview {
    fn web_page(&self) -> Option<WebPage> {
        let page = self.preview.page()?;
        // Asleep (its picture taken): no page; falling asleep: its picture asked for.
        let freeze = self.sleep.page_wanted()?;
        // One that couldn't be made is still asked: the host doesn't try it again until an
        // engine comes (the app's own just downloaded), and then it's made.
        (self.area.size.height > 0.0).then(|| WebPage {
            id: self.preview.id(),
            source: WebSource::File {
                root: Arc::from(page.root.as_path()),
                entry: Arc::from(page.entry.as_str()),
                scripts: self.preview.choices().scripts,
            },
            area: self.area,
            freeze,
            engine: match self.preview.choices().engine {
                EngineChoice::Default => WebEngine::Any,
                EngineChoice::Own => WebEngine::Own,
                EngineChoice::System => WebEngine::System,
            },
        })
    }

    fn web_event(&mut self, page: u128, event: WebEvent) {
        if page != self.preview.id() {
            return;
        }
        match event {
            WebEvent::Shown => {
                self.preview.told(true);
                let quiet = Arc::clone(&self.quiet) as Arc<dyn ui_components::sleep::Quiet>;
                self.sleep.page_shown(&quiet);
            }
            WebEvent::Failed => {
                self.preview.told(false);
                self.sleep.page_failed();
            }
            WebEvent::Picture(picture) => self.sleep.got_picture(picture),
            // A link leaving the page's folder: opened in the browser, never here.
            WebEvent::OpenLink(url) => self.action = Some(ViewerAction::OpenLink(url)),
            _ => {}
        }
    }
}

impl ui_components::FileView for HtmlPreview {
    /// It reads its file itself (the engine does): told whether the text is saved instead.
    fn reads_file(&self) -> bool {
        true
    }

    /// A save makes its page again: told to its sleeping (one falling asleep stays awake).
    fn set_unsaved(&mut self, unsaved: bool) {
        if self.preview.set_unsaved(unsaved) {
            self.remade();
        }
    }
}

impl ui_components::Pointing for HtmlPreview {
    /// Asleep: a click wakes it (its page made again); else the page's.
    fn pointer_down(
        &mut self,
        _p: kernel::Point,
        _clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        if self.sleep.wake() {
            self.preview.reload();
            self.remade();
        } else {
            self.touch();
        }
        None
    }
}

impl ui_components::TextEditing for HtmlPreview {
    /// Asleep, the keys are its own (any wakes it); else its page's.
    fn takes_keyboard(&self) -> bool {
        self.sleep.asleep()
    }

    fn key_press(&mut self, _key: ui_components::KeyPress) -> bool {
        self.wake()
    }

    fn wants_text(&self) -> bool {
        self.takes_keyboard()
    }

    fn text_input(&mut self, _text: &str) -> bool {
        self.wake()
    }
}

impl ui_components::Upkeep for HtmlPreview {
    /// An order to sleep or to wake waits (given while it's unseen): polled.
    fn wants_poll(&self) -> bool {
        self.sleep.part().order_waits()
    }

    /// Asleep, its picture's copy not made yet: a frame (the renderer makes it then; its page
    /// is let go at the one after).
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.sleep.copy_waits().then(kernel::time::now)
    }
}

impl HtmlPreview {
    /// Asleep and woken by a key: its page made again. `true` if it was asleep.
    fn wake(&mut self) -> bool {
        let woke = self.sleep.wake();
        if woke {
            self.preview.reload();
            self.remade();
        }
        woke
    }
}
