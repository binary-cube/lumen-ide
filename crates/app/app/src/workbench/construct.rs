//! The window made: every part at its start, and what the app gives it afterwards (the
//! waker, the clipboards, the themes, the resources' figures).

use std::sync::Arc;

use icons::Icons;
use kernel::{PhysicalSize, Rect};
use ui_workbench::{Palette, SettingsModel, SettingsView, TabBar};

use crate::modules::LanguageSupport;
use crate::resources::Sample;

use super::project::data::ProjectData;
use super::{
    ClipboardReader, FileIcons, FilesClipboard, Focus, Ports, ThemeSource, Themes, Waker,
    Workbench, chrome, emphasis, files, groups, home, paint_phases, saving, session, shared_icons,
    task_data, tools,
};

impl Workbench {
    /// Folder `scratch` (a test's project) kept until the window goes, then removed.
    #[cfg(test)]
    pub(crate) fn keep(&mut self, scratch: kernel::Scratch) {
        self.following.scratches.push(scratch);
    }

    /// The test's folders this window keeps, handed over (to a window opened again on them).
    #[cfg(test)]
    pub(crate) fn take_kept(&mut self) -> Vec<kernel::Scratch> {
        std::mem::take(&mut self.following.scratches)
    }

    pub fn new(support: Arc<LanguageSupport>, ports: Ports) -> Self {
        crate::config::isolate_tests();
        let reporters = support.resource_reporters.clone();
        let modules = Arc::clone(&support.manager);
        let mut settings = SettingsView::default();
        settings.set_card_previews(support.card_previews.clone());
        let idle =
            vec![workbench_model::IdleWatch::new(kernel::time::now()); support.idle_actions.len()];
        let data = ProjectData::new();
        let entry_changes = files::entry_events::EntryChanges::listen(&data.events);
        let palette = Palette::dark();
        let tools = tools::area::ToolArea::new(&palette);
        let icons = shared_icons(&support);
        let sessions = session::QueuedSessions::new(Arc::clone(&ports.sessions));
        let recent_writes =
            files::recent_writes::QueuedRecentFiles::new(Arc::clone(&ports.recent_files));
        let code_font = palette.code_font.clone();
        Self {
            palette,
            ports,
            project: None,
            tabs: Vec::new(),
            active: 0,
            size: PhysicalSize::default(),
            scale: 1.0,
            card: Rect::default(),
            support,
            data,
            paint_phases: paint_phases::PaintPhases::default(),
            saving: saving::Saving::default(),
            chrome: chrome::Chrome::default(),
            home: home::HomeScreen::default(),
            tools,
            dividers: ui_workbench::control::Controls::default(),
            settings_ui: super::parts::SettingsWindow {
                model: SettingsModel::default(),
                language: None,
                view: settings,
            },
            theming: Default::default(),
            going_to: Default::default(),
            side: Default::default(),
            task: super::parts::TaskData {
                data: task_data::AppResources::new(task_data::ResourceParts {
                    reporters,
                    modules: Some(modules),
                }),
                refreshed: None,
            },
            file_exchange: Default::default(),
            editor_frame: super::parts::EditorFrame {
                full: None,
                area: Rect::default(),
                zoom: 1.0,
            },
            history: super::parts::History::default(),
            crumbs: super::parts::Crumbs::default(),
            tips: super::parts::PointerTips::default(),
            menus: super::parts::Menus::default(),
            edit_moments: super::parts::EditMoments::default(),
            watchers: super::parts::Watchers::default(),
            inboxes: super::parts::Inboxes::default(),
            highlighting: super::parts::Highlighting::default(),
            status_area: super::parts::StatusArea::default(),
            actions: super::parts::Actions::default(),
            file_work: super::parts::FileWork::default(),
            editor_input: super::parts::EditorInput::default(),
            syntax_work: super::parts::SyntaxWork::default(),
            memos: super::parts::Memos::default(),
            window_state: super::parts::WindowState::default(),
            keeping: super::parts::Keeping {
                keeper: workbench_model::SessionKeeper::default(),
                queued: sessions,
                recent_writes,
                remember_projects: true,
            },
            following: super::parts::Following {
                entry_changes,
                idle,
                project_windows: Vec::new(),
                subscriptions: Vec::new(),
                #[cfg(test)]
                scratches: Vec::new(),
            },
            tab_strip: super::parts::TabStrip {
                bar: TabBar::default(),
                tints: Default::default(),
                next_untitled: 1,
            },
            cards: Default::default(),
            look: super::parts::Look { code_font, file_icons: FileIcons::default(), icons },
            over_editor: Default::default(),
            from_app: Default::default(),
            focus: super::parts::FocusState { moves: 0, owner: Focus::Editor },
            dropdown: Default::default(),
            completion: Default::default(),
            links: Default::default(),
            toasts: Default::default(),
            resources: Default::default(),
            pages: Default::default(),
            menu_asked: Default::default(),
            painted: Default::default(),
            editors: groups::EditorGroups::default(),
            emphasis: emphasis::WindowEmphasis::default(),
        }
    }

    /// The icon set (also for the renderer, which rasterizes them).
    /// The modules and languages (shared by all windows).
    pub fn support(&self) -> Arc<LanguageSupport> {
        Arc::clone(&self.support)
    }

    pub fn icons(&self) -> &Arc<Icons> {
        &self.look.icons
    }

    /// Updates the displayed usage. `true` if it changed.
    pub fn set_resources(&mut self, sample: Sample, gpu: Option<render_api::GpuMemory>) -> bool {
        let value = Some((sample, gpu));
        let changed = self.resources.sample != value;
        self.resources.trail.push(
            kernel::time::now(),
            (sample.cpu, sample.ram_bytes as f32, gpu.map(|g| g.total() as f32)),
        );
        self.resources.sample = value;
        // Only a new sample, and no more than the Task Manager's own pace.
        if changed {
            self.refresh_task_data_if_watched();
        }
        changed
    }

    // ─── Syntax ───

    /// Wakes the event loop when a background job finishes (indexing).
    pub fn set_waker(&mut self, waker: Arc<dyn Fn() + Send + Sync>) {
        // The window's own, once: the modules' services follow it, a project or none.
        if self.from_app.waker.is_none() {
            let support = Arc::clone(&self.support);
            for service in &support.project_services {
                let subscriptions = service.window_opened(&waker);
                self.following.subscriptions.extend(subscriptions);
            }
        }
        self.from_app.waker = Some(Waker(waker));
    }

    /// How the system clipboard's text is read (the window's clipboard).
    /// How the system clipboard's files are read and written (the window's clipboard).
    pub fn set_files_clipboard(&mut self, clipboard: FilesClipboard) {
        self.file_exchange.clipboard = Some(clipboard);
    }

    pub fn set_clipboard_reader(&mut self, read: std::rc::Rc<dyn Fn() -> Option<String>>) {
        self.from_app.clipboard = Some(ClipboardReader(read));
    }

    /// Where the configurator's themes come from (the app's).
    pub fn set_theme_source(&mut self, themes: ThemeSource) {
        self.theming.all = Some(Themes(themes));
    }

    /// The configurator's themes, with this project's own theme as the current one.
    pub(crate) fn studio_input(&self) -> Option<theming::studio::StudioInput> {
        self.theming.all.as_ref().map(|themes| (themes.0)(self.project_theme()))
    }
}
