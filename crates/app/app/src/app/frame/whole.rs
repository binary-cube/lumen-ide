//! A whole frame drawn into the scene: the window's corners, the workbench, the splash over
//! it while it fades, the windows over the editor.

use super::*;

/// What drawing a whole frame touches: the frames' state, the workbench, the pages, the
/// splash's clock, the window, the text, when and how big, when the next whole one is due.
pub(super) struct WholeFrame<'a> {
    pub(super) frames: &'a mut super::state::Frames,
    pub(super) workbench: &'a mut Workbench,
    pub(super) web_views: &'a mut web_views::WebViews,
    pub(super) startup: &'a mut super::state::Startup,
    pub(super) window: &'a Arc<dyn Window>,
    pub(super) text: &'a mut TextSystem,
    /// The frame's start, the window's size and its scale.
    pub(super) at: (Instant, kernel::Size, f32),
    pub(super) full_due: &'a mut Instant,
}

/// A whole frame drawn into the scene: the glyph keys reset past their bound (with the
/// atlas), the window's corners, the workbench (once ready) and the splash over it while it
/// fades, the windows over the editor; what the window's parts wished for frames joined.
pub(super) fn paint_whole(frame: WholeFrame<'_>) {
    let WholeFrame { frames, workbench, web_views, startup, window, text, at, full_due } = frame;
    let (frame_start, viewport, scale) = at;
    frames.whole_frames += 1;
    bound_glyph_keys(text, frames);
    frames.scene.reset(workbench.background());
    // The window's corners (Windows' radius): rounded unless it fills the screen;
    // cut where the surface is transparent (the splash's frames too).
    if window.window_controls() && !window.is_fullscreen() && !window.is_maximized() {
        frames.scene.window_corners = (WINDOW_CORNER_RADIUS * scale).round();
    }
    // The splash, only while the workbench isn't ready: alone, then faded over it.
    // (The active tab is sent to parsing even while nothing of the workbench is drawn.)
    let ready = startup.splash.is_gone() || {
        workbench.sync_syntax();
        workbench.poll_syntax();
        workbench.first_paint_ready()
    };
    let show = startup.splash_at(frame_start, ready);
    let workbench_shown = match show {
        splash::SplashShow::Workbench => true,
        splash::SplashShow::Splash { opacity, .. } => opacity < 1.0,
        splash::SplashShow::Background => false,
    };
    workbench.paint_phases.mark("before_workbench");
    if workbench_shown {
        let Some(drawing) = &frames.renderer else { return };
        paint_workbench(WorkbenchFrame {
            workbench,
            web_views,
            floating: &mut frames.floating,
            scene: &mut frames.scene,
            last_skipped: frames.last_skipped,
            drawing: &**drawing,
            window,
            text,
            at: (frame_start, viewport, scale),
            full_due,
        });
    }
    if let splash::SplashShow::Splash { elapsed, opacity } = show {
        let version = concat!("v", env!("CARGO_PKG_VERSION"));
        let frame = ui_workbench::SplashFrame {
            bounds: kernel::Rect::from_size(viewport),
            scale,
            phase: elapsed.as_secs_f32(),
            opacity,
        };
        let painter = ui_workbench::Painter {
            text,
            scene: &mut frames.scene,
            palette: workbench.palette(),
            icons: workbench.icons(),
        };
        let art = crate::resources::splash_art();
        Splash.paint(frame, (version, &i18n::t("splash.preparing"), art.as_ref()), painter);
        // The splash animation requests frames until it's gone.
        window.request_redraw();
        *full_due = frame_start;
    } else if show == splash::SplashShow::Background {
        // Waiting to be ready (or for the splash's turn): the next frame looks again.
        window.request_redraw();
        *full_due = frame_start;
    }
    let area = workbench.overlay_area();
    let (palette, icons) = (workbench.palette(), workbench.icons());
    let scene = &mut frames.scene;
    let painter = ui_workbench::Painter { text, scene, palette, icons };
    frames.overlay.paint(painter, (area, viewport, scale));
    // Drawn after the window's parts: what it wished (its ×'s tooltip) joins theirs.
    workbench.join_wish(frames.scene.frame_wish());
}

/// The glyph keys only grow (sizes, zoom, scripts seen): past a bound they're reset, with
/// the atlas that refers to them, in the same step.
fn bound_glyph_keys(text: &mut TextSystem, frames: &mut super::state::Frames) {
    const MAX_GLYPH_KEYS: usize = 200_000;
    if text.glyph_key_count() > MAX_GLYPH_KEYS {
        use kernel::Purge;
        tracing::debug!("too many glyph keys; clearing the shaped text and the atlas");
        text.purge();
        if let Some(renderer) = &mut frames.renderer {
            renderer.purge_caches();
        }
    }
}
