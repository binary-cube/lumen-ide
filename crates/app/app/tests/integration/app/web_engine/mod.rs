//! The tests needing a module of their own (plan 109): the app with that module, apart from
//! the app's own tests (which name none).

use super::*;

/// draw.io through the engine follows the editor's theme as before: the module's page
/// around it, at the address the view makes for the theme (dark or light), configured with
/// the theme's colors once it asks; the page drawn by the app is dark for a dark theme,
/// light for a light one. Needs the draw.io package (`EDITOR_DRAWIO`: the module writes its
/// page into it, as into its install).
#[cfg(target_os = "macos")]
#[test]
#[ignore = "starts the built web engine (EDITOR_WEB_HOST) with draw.io (EDITOR_DRAWIO)"]
fn drawio_follows_the_editors_theme() {
    use diagram_web::{page, theme};
    let Some(drawio) = std::env::var_os("EDITOR_DRAWIO").map(std::path::PathBuf::from) else {
        eprintln!("EDITOR_DRAWIO names no draw.io: skipped");
        return;
    };
    if built_here().is_none() {
        return;
    }
    let root = std::env::temp_dir().join(format!("web-engine-test-{}", uuid::Uuid::new_v4()));
    files::places::isolate(root.join("places"));
    page::write(&drawio).expect("the module's page written");
    let dark_palette = ui_workbench::Palette::dark();
    let mut light_palette = ui_workbench::Palette::dark();
    light_palette.editor_background = kernel::Rgba::rgb(0xffffff);
    light_palette.text = kernel::Rgba::rgb(0x111111);
    let lightness = |palette: &ui_workbench::Palette| {
        let mut gpu = render_wgpu::Offscreen::new(kernel::PhysicalSize::new(600, 400)).ok()?;
        let look = theme::Theme::from_palette(palette);
        let told: Rc<RefCell<Vec<WebEvent>>> = Rc::default();
        let into = Rc::clone(&told);
        let entry = page::entry("en", look.look());
        let source = WebSource::App { root: &drawio, entry: &entry };
        let page = EnginePage::new(Made {
            source: &source,
            area: kernel::Rect::new((0.0, 0.0), (600.0, 400.0)),
            scale: 1.0,
            inbox: Box::new(move |event| into.borrow_mut().push(event)),
            wake: Arc::new(|| {}),
            importer: gpu.frame_importer(),
        });
        let config = serde_json::json!({"action": "configure", "config": theme::config(&look)});
        let started = Instant::now();
        let mut loaded = false;
        kernel::eventually::Wait::up_to(FIRST_FRAME_WAIT)
            .every(Duration::from_millis(20))
            .for_("the diagrams' page to start")
            .surely(|| {
                platform_api::WebView::poll(&page);
                for event in told.borrow_mut().drain(..) {
                    let WebEvent::Message(text) = event else { continue };
                    if text.contains("\"configure\"") {
                        platform_api::WebView::send(&page, &config.to_string());
                    } else if text.contains("\"init\"") {
                        let xml = "<mxfile><diagram><mxGraphModel><root><mxCell id=\"0\"/></root></mxGraphModel></diagram></mxfile>";
                        let load = serde_json::json!({"action": "load", "xml": xml, "autosave": 1});
                        platform_api::WebView::send(&page, &load.to_string());
                        loaded = true;
                    }
                }
                loaded
            });
        // Its frames after the load drawn in.
        std::thread::sleep(Duration::from_millis(1500));
        platform_api::WebView::poll(&page);
        let mut scene = render_api::Scene::default();
        scene.reset(kernel::Rgba::rgb(0x808080));
        scene.push_layer(None).image(page.image(), kernel::Rect::new((0.0, 0.0), (600.0, 400.0)));
        gpu.draw(&scene, &mut NoGlyphs, true);
        let (_, _, pixels) = gpu.pixels()?;
        let sum: u64 =
            pixels.chunks(4).map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2])).sum();
        let mean = sum / (pixels.len() as u64 / 4 * 3);
        eprintln!(
            "draw.io {}: lightness {mean}, ready in {:?}",
            look.look().dark,
            started.elapsed()
        );
        Some(mean)
    };
    let (Some(dark), Some(light)) = (lightness(&dark_palette), lightness(&light_palette)) else {
        return;
    };
    assert!(dark < 100 && light > 160, "dark {dark}, light {light}");
    kernel::scratch::remove_all(&root);
}
