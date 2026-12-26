//! The window's surface: how it's configured, made again, given back while hidden, and
//! its next image asked for; the bytes its images hold.

use super::*;

impl WgpuRenderer {
    pub(crate) fn surface_config(
        surface: &wgpu::Surface<'_>,
        (adapter, size): (&wgpu::Adapter, PhysicalSize),
        options: &RenderOptions,
    ) -> Result<wgpu::SurfaceConfiguration, RenderError> {
        let mut config =
            surface.get_default_config(adapter, size.width.max(1), size.height.max(1)).ok_or_else(
                || RenderError::Surface("the surface isn't supported by the adapter".into()),
            )?;
        let caps = surface.get_capabilities(adapter);

        // Format without sRGB conversion: blending in sRGB space gives text closer
        // to the system's native rendering (no thinned glyphs).
        if let Some(format) = caps.formats.iter().find(|f| !f.is_srgb()) {
            config.format = *format;
        }
        // Transparent where the scene leaves it so (the window's corners, a floating layer),
        // when it can be: premultiplied (DX12, Vulkan); on Metal "post-multiplied" only makes
        // the layer not opaque — Core Animation reads its pixels premultiplied, as drawn.
        if options.transparent {
            if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::PreMultiplied) {
                config.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied;
            } else if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::PostMultiplied) {
                config.alpha_mode = wgpu::CompositeAlphaMode::PostMultiplied;
            }
        }
        config.present_mode =
            present_mode(&caps.present_modes, (options, adapter.get_info().backend));
        // 1 = two images (one shown, one drawn): an editor's frames are few and quick. The
        // third one exists only while resizing (see `resize`): on Metal, with only two,
        // presenting in sync with the window blocks acquiring the next frame for up to ~1 s;
        // elsewhere a drag's frames come close. A window-sized image less the rest of the time.
        config.desired_maximum_frame_latency = 1;
        Ok(config)
    }

    /// The surface set up at the window's size; one refused is set up again before the next
    /// frame ([`Self::unconfigured`]), told in the log once, not at each attempt.
    pub(crate) fn reconfigure(&mut self) {
        if self.config.width == 0 || self.config.height == 0 {
            return;
        }
        match configure(&self.ctx, &self.surface, &self.config) {
            Ok(()) => self.unconfigured = false,
            Err(e) if !self.unconfigured => {
                tracing::warn!(error = %e, "the window's surface wasn't set up; tried again");
                self.unconfigured = true;
            }
            Err(e) => tracing::debug!(error = %e, "the window's surface still isn't set up"),
        }
    }

    fn recreate_surface(&mut self) -> Result<(), RenderError> {
        self.replace_surface()?;
        self.reconfigure();
        Ok(())
    }

    /// A new surface for the window, not configured yet; the old one goes with all its images
    /// (on macOS its layer is taken out of the window first: left there, it would keep
    /// showing — and holding — its last image).
    fn replace_surface(&mut self) -> Result<(), RenderError> {
        let surface = self
            .ctx
            .instance
            .create_surface(Arc::clone(&self.target))
            .map_err(|e| RenderError::Surface(e.to_string()))?;
        #[cfg(target_os = "macos")]
        {
            macos::detach_layer(&self.surface);
            macos::configure_layer(&surface);
            macos::lower_layer(&surface);
            if self.transactional_until.is_some() {
                macos::set_transactional(&surface, true);
            }
            self.spare_released = false;
        }
        self.surface = surface;
        self.spare_held_since = None;
        Ok(())
    }

    /// A window hidden a while gives back its surface's images, `true` when it did (the next
    /// frame sets the surface up again). macOS: the layer goes, with every image it holds
    /// (a covered window is given no image to replace them with: wgpu skips it,
    /// gfx-rs/wgpu#8309); a new, empty one takes its place.
    #[cfg(target_os = "macos")]
    pub(crate) fn give_back_surface(&mut self) -> bool {
        match self.replace_surface() {
            Ok(()) => true,
            Err(e) => {
                tracing::debug!(error = %e, "the hidden window's surface stays");
                false
            }
        }
    }

    /// Elsewhere: the surface made one pixel large, its images given back once a 1×1 frame
    /// replaces the one on screen.
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn give_back_surface(&mut self) -> bool {
        let tiny = wgpu::SurfaceConfiguration {
            width: 1,
            height: 1,
            desired_maximum_frame_latency: 1,
            ..self.config.clone()
        };
        if let Err(e) = configure(&self.ctx, &self.surface, &tiny) {
            tracing::debug!(error = %e, "the hidden window's surface stays");
            return false;
        }
        if let wgpu::CurrentSurfaceTexture::Success(frame)
        | wgpu::CurrentSurfaceTexture::Suboptimal(frame) = self.surface.get_current_texture()
        {
            let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
            let mut encoder = self
                .ctx
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("hidden") });
            drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hidden"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            }));
            self.ctx.queue.submit([encoder.finish()]);
            self.ctx.queue.present(frame);
        }
        true
    }

    /// The surface's next image. On resize the surface may be "outdated": it's reconfigured
    /// and asked again immediately, in the same frame, so the window doesn't show a stretched
    /// image (resize jitter).
    /// The surface's image not on screen goes back too (macOS keeps a pool of two).
    pub(crate) fn release_spare_image(&mut self) {
        self.spare_held_since = None;
        #[cfg(target_os = "macos")]
        {
            let size = (self.config.width, self.config.height);
            macos::release_spare_drawables(&self.surface, size);
            self.spare_released = true;
        }
        // What was dropped goes when the GPU says it's done with it: no frame may follow.
        let _ = self.ctx.device.poll(wgpu::PollType::Poll);
    }

    pub(crate) fn acquire_frame(&mut self) -> Result<Acquired, RenderError> {
        let skipped = FrameStats { skipped: true, ..FrameStats::default() };
        let retry = FrameStats { retry: true, ..skipped };
        let mut attempts = 0;
        loop {
            attempts += 1;
            // After every configuration, which forgets them.
            #[cfg(target_os = "macos")]
            macos::follow_display_colors(&self.surface);
            match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame) => {
                    return Ok(Acquired::Frame { frame, suboptimal: false });
                }
                // Draw anyway (otherwise the old image stays), then reconfigure.
                wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                    return Ok(Acquired::Frame { frame, suboptimal: true });
                }
                wgpu::CurrentSurfaceTexture::Outdated if attempts < 2 => {
                    tracing::debug!("surface outdated; reconfiguring");
                    self.reconfigure();
                }
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Timeout => {
                    tracing::debug!("frame unavailable; retrying");
                    return Ok(Acquired::Skipped(retry));
                }
                wgpu::CurrentSurfaceTexture::Occluded => {
                    tracing::debug!("window hidden; frame skipped");
                    return Ok(Acquired::Skipped(skipped));
                }
                wgpu::CurrentSurfaceTexture::Lost => {
                    tracing::debug!("surface lost; recreating it");
                    self.recreate_surface()?;
                    return Ok(Acquired::Skipped(retry));
                }
                wgpu::CurrentSurfaceTexture::Validation => {
                    return Err(RenderError::Surface("surface validation error".into()));
                }
            }
        }
    }
}

/// The result of asking the surface for its next image.
pub(crate) enum Acquired {
    /// An image to draw into; `suboptimal`: the surface is reconfigured after presenting it.
    Frame { frame: wgpu::SurfaceTexture, suboptimal: bool },
    /// No image this time: the frame is skipped with these stats.
    Skipped(FrameStats),
}

/// The errors a surface's setup is caught for: every kind wgpu reports.
const SETUP_ERRORS: [wgpu::ErrorFilter; 3] =
    [wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Internal];

/// `surface` set up as `config` says, or why wgpu refused (the surface keeps what it had).
/// Nothing is submitted from another thread meanwhile (a page's frame): wgpu sets a surface
/// up only with the queue empty. Its error is caught here, never left to wgpu's handler,
/// which would end the app on it.
pub(crate) fn configure(
    ctx: &GpuContext,
    surface: &wgpu::Surface<'_>,
    config: &wgpu::SurfaceConfiguration,
) -> Result<(), wgpu::Error> {
    let _alone = ctx.configuring();
    let scopes = SETUP_ERRORS.map(|filter| ctx.device.push_error_scope(filter));
    surface.configure(&ctx.device, config);
    // Popped the last pushed first.
    let mut refused = None;
    for scope in scopes.into_iter().rev() {
        if let Some(e) = pollster::block_on(scope.pop()) {
            refused.get_or_insert(e);
        }
    }
    refused.map_or(Ok(()), Err)
}

/// How a surface presents, of the modes it offers (`offered`):
/// - through the system's compositor (DX12 through DirectComposition: a transparent window
///   on DX12), handed over at once ("mailbox"): the compositor shows the newest frame at its
///   own refresh, so nothing tears, and a frame is drawn with the newest input instead of
///   waiting a display's frame to be taken, then another to be shown. The app paces those
///   frames to the display ([`render_api::Renderer::paced_by_app`]);
/// - elsewhere in sync with the display (`Fifo`), unless vsync is off (`EDITOR_VSYNC=0`);
/// - `Fifo` too when the one wanted isn't offered (every surface offers it).
pub(crate) fn present_mode(
    offered: &[wgpu::PresentMode],
    (options, backend): (&RenderOptions, wgpu::Backend),
) -> wgpu::PresentMode {
    let composited = options.transparent && backend == wgpu::Backend::Dx12;
    let wanted: &[wgpu::PresentMode] = match (options.vsync, composited) {
        (true, false) => &[],
        (true, true) => &[wgpu::PresentMode::Mailbox],
        (false, _) => &[wgpu::PresentMode::Mailbox, wgpu::PresentMode::Immediate],
    };
    wanted.iter().copied().find(|m| offered.contains(m)).unwrap_or(wgpu::PresentMode::Fifo)
}

/// Frames wanted at the display's pace (`vsync`) but presented without waiting for it
/// (`mode`): the app paces them. Vsync turned off, they come as fast as they're asked.
pub(crate) fn paced_by_app(vsync: bool, mode: wgpu::PresentMode) -> bool {
    vsync && !matches!(mode, wgpu::PresentMode::Fifo | wgpu::PresentMode::FifoRelaxed)
}

/// Whether `size` changes the surface set up by `config`.
pub(crate) fn resizes(config: &wgpu::SurfaceConfiguration, size: PhysicalSize) -> bool {
    (config.width, config.height) != (size.width, size.height)
}

/// The bytes a window's surface images hold (4 a pixel): one per frame in flight
/// (`latency`) plus the one on screen; only that one once the spare went (macOS); while
/// hidden none (macOS: the layer went with them) or one pixel's (elsewhere: made 1×1).
pub(crate) fn surface_bytes(
    size: PhysicalSize,
    latency: u32,
    (spare_released, hidden): (bool, bool),
) -> u64 {
    let images = if spare_released { 1 } else { u64::from(latency) + 1 };
    let (width, height) = match hidden {
        false => (size.width, size.height),
        true if cfg!(target_os = "macos") => return 0,
        true => (1, 1),
    };
    u64::from(width) * u64::from(height) * 4 * images
}
