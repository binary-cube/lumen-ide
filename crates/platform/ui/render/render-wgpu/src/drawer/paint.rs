//! `Drawer` drawn: its parts painted on the scene.

use super::*;

impl Drawer {
    /// The batches of the `area`-th area (`rect`), in order: runs of primitives cut by
    /// their own clips, and the images and blurs between them cut by their layers'.
    /// Returns the draw calls.
    pub(crate) fn draw_batches(
        &self,
        (pass, state): (&mut wgpu::RenderPass<'_>, &SharedState),
        ((area, rect), layers): ((usize, PixelRect), &Range<usize>),
    ) -> usize {
        let scissor = |pass: &mut wgpu::RenderPass<'_>, r: PixelRect| {
            pass.set_scissor_rect(r.x0 as u32, r.y0 as u32, r.width(), r.height());
        };
        let mut draw_calls = 0;
        // The primitives' state stays bound from one run to the next unless an image or a
        // blur changed it.
        let mut prims_bound = false;
        let batches = self.area_batches.get(area).map_or(&[][..], |r| &self.batches[r.clone()]);
        for batch in batches.iter().filter(|b| layers.contains(&b.layer)) {
            match &batch.step {
                Step::Prims(range) => {
                    if !prims_bound {
                        scissor(pass, rect);
                        pass.set_pipeline(&self.pipelines.prim);
                        // One bind for every layer: an instance not muted ignores the
                        // emphasis.
                        pass.set_bind_group(0, self.globals_for(0), &[]);
                        pass.set_bind_group(1, &state.atlas_bind_group, &[]);
                        pass.set_vertex_buffer(0, self.prim_buffer.buffer.slice(..));
                        prims_bound = true;
                    }
                    pass.draw(0..4, range.clone());
                    draw_calls += 1;
                }
                Step::Images { scissor: clip, range } => {
                    prims_bound = false;
                    scissor(pass, *clip);
                    pass.set_pipeline(&self.pipelines.image);
                    pass.set_bind_group(0, self.globals_for(batch.layer), &[]);
                    pass.set_vertex_buffer(0, self.image_buffer.buffer.slice(..));
                    // The same image drawn again in a row (a decoration's particles): one
                    // draw for all of them, its texture bound once.
                    let ids = &self.image_ids[range.start as usize..range.end as usize];
                    for run in same_image_runs(ids) {
                        let Some(gpu) = state.textures.get(&ids[run.start]) else { continue };
                        pass.set_bind_group(1, &gpu.bind_group, &[]);
                        let first = range.start + run.start as u32;
                        pass.draw(0..4, first..first + run.len() as u32);
                        draw_calls += 1;
                    }
                }
                Step::Blurs { scissor: clip, range } => {
                    let (Some(pipelines), Some(buffer), Some(blur)) = (
                        &self.blur_pipelines,
                        &self.blur_buffer,
                        self.blurs.iter().find(|b| b.of.layer == batch.layer),
                    ) else {
                        continue;
                    };
                    prims_bound = false;
                    scissor(pass, *clip);
                    pass.set_pipeline(&pipelines.composite);
                    pass.set_bind_group(0, self.globals_for(batch.layer), &[]);
                    pass.set_bind_group(1, &blur.composite, &[]);
                    pass.set_vertex_buffer(0, buffer.buffer.slice(..));
                    pass.draw(0..4, range.clone());
                    draw_calls += 1;
                }
            }
        }
        draw_calls
    }

    /// Draws `scene` into the kept frame (`kept`: only where it changed, as
    /// [`Self::compute_damage`] found) or straight into `direct`, encoding into `encoder`.
    /// Returns the draw calls and the pixels drawn.
    pub(crate) fn draw(
        &mut self,
        (ctx, encoder): (&GpuContext, &mut wgpu::CommandEncoder),
        (scene, size): (&Scene, PhysicalSize),
        (rasterizer, direct): (&mut dyn GlyphRasterizer, Option<&wgpu::TextureView>),
    ) -> (usize, u64) {
        let partial = direct.is_none() && !self.damage.is_full();
        if direct.is_some() {
            // Drawn straight into the surface's image (nothing kept to blur): no blurs.
            self.release_blurs();
        }
        let whole = [PixelRect::of_size(size)];
        let damage = std::mem::take(&mut self.damage);
        let areas = if partial { damage.rects() } else { &whole };
        self.prepare_frame((ctx, scene), areas, rasterizer);
        // The glyphs placed meanwhile (by any window: the atlas is shared) on the GPU first.
        ctx.state().atlas.flush(&ctx.device, &ctx.queue, encoder);
        self.damage = damage;
        self.ready_blurs(ctx);
        let extras = self.upload((ctx, encoder), (scene, size));
        let state = ctx.state();
        let (view, areas) = match (direct, &self.kept) {
            (Some(view), _) => (view, None),
            (None, Some(kept)) => (&kept.view, partial.then(|| self.damage.rects())),
            (None, None) => return (0, 0),
        };
        let target = Target { view, scene, size, extras, state: &state, areas };
        let draw_calls = self.encode_frame(encoder, &target);
        let drawn = match areas {
            Some(areas) => areas.iter().map(|a| a.area() as u64).sum(),
            None => u64::from(size.width) * u64::from(size.height),
        };
        (draw_calls, drawn)
    }

    /// Draws `scene` into the kept frame — only the damage [`Self::compute_damage`] found,
    /// or whole if the texture is new — and records it for the next frame's damage.
    pub(crate) fn draw_kept(
        &mut self,
        (ctx, encoder): (&GpuContext, &mut wgpu::CommandEncoder),
        (scene, size): (&Scene, PhysicalSize),
        rasterizer: &mut dyn GlyphRasterizer,
    ) -> (usize, u64) {
        // Behind (whole frames went straight on screen): drawn whole again.
        let made = !self.ensure_kept(&ctx.device, size);
        let behind = std::mem::take(&mut self.kept_stale);
        if made || behind {
            self.damage.set_full();
        }
        self.direct_frames = 0;
        let drawn = self.draw((ctx, encoder), (scene, size), (rasterizer, None));
        // Live images as compared (a frame come since is drawn by the next).
        self.tracker.commit_drawn(scene, size, &self.damage);
        drawn
    }

    /// A whole frame (its damage full) drawn straight into `view`, the screen's: the frame
    /// kept falls behind (drawn whole when a partial one comes); after [`DIRECT_RELEASE`]
    /// of them in a row, its memory goes.
    pub(crate) fn draw_straight(
        &mut self,
        (ctx, encoder): (&GpuContext, &mut wgpu::CommandEncoder),
        (scene, size): (&Scene, PhysicalSize),
        (rasterizer, view): (&mut dyn GlyphRasterizer, &wgpu::TextureView),
    ) -> (usize, u64) {
        let drawn = self.draw((ctx, encoder), (scene, size), (rasterizer, Some(view)));
        // Live images as compared, as for a kept frame.
        self.tracker.commit_drawn(scene, size, &self.damage);
        self.kept_stale = true;
        self.direct_frames = self.direct_frames.saturating_add(1);
        if self.direct_frames >= DIRECT_RELEASE {
            self.kept = None;
        }
        drawn
    }
}
