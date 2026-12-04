//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for ImageViewer {
    fn status(&self) -> Option<String> {
        let (w, h) = self.size();
        let zoom = (self.current_zoom() / self.scale * 100.0).round();
        Some(format!("{} × {} · {} · {zoom}%", w as u32, h as u32, self.format))
    }
}

impl ui_components::Pointing for ImageViewer {
    fn hover_tells_changes(&self) -> bool {
        true
    }

    /// A hand over a button that can be pressed.
    fn cursor_at(&self, p: Point) -> Option<ui_components::ViewerCursor> {
        self.toolbar.hit(p).map(|_| ui_components::ViewerCursor::Pointer)
    }

    fn tooltip_at(&self, p: Point) -> Option<ui_components::Tip> {
        self.toolbar.tooltip_at(p)
    }
}

impl ui_components::Zoomable for ImageViewer {
    fn zoom_level(&self) -> Option<f32> {
        Some(self.current_zoom() / self.scale.max(0.01))
    }

    fn reset_zoom(&mut self) -> bool {
        // 100% = one image pixel per logical pixel.
        self.zoom = Some(self.scale);
        self.pan = Point::new(0.0, 0.0);
        true
    }

    fn zoom(&mut self, factor: f32, at: Point) -> bool {
        let old = self.current_zoom();
        let new = (old * factor).clamp(0.02 * self.scale, 32.0 * self.scale);
        if (new - old).abs() < f32::EPSILON {
            return false;
        }
        // The point under the mouse stays in place.
        let center = Point::new(
            self.bounds.min_x() + self.bounds.size.width / 2.0 + self.pan.x,
            self.bounds.min_y() + self.bounds.size.height / 2.0 + self.pan.y,
        );
        let k = new / old;
        self.pan = Point::new(
            self.pan.x + (center.x - at.x) * (k - 1.0),
            self.pan.y + (center.y - at.y) * (k - 1.0),
        );
        self.zoom = Some(new);
        self.clamp_pan();
        true
    }
}

impl ui_components::Upkeep for ImageViewer {
    /// Unseen for a while (or the caches cleared): the decoded image and its small copies
    /// go (RAM and GPU); decoded again from the file when shown.
    fn purge(&mut self) {
        self.shown = None;
        self.thumb = None;
        self.thumb_shown = None;
        // What's still queued is let go.
        self.file.send(ImageMessage::Forget);
        self.file.drain();
        self.failed = false;
    }

    /// A passing note (the save's): its hold's end and its fade's end.
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.note.next_frame(kernel::time::now())
    }

    /// A passing note fading in or out, the bottom pill gliding to its new width.
    fn is_animating(&self) -> bool {
        self.note.animating(kernel::time::now()) || self.pill.animating()
    }

    /// The image shown and its small copies: in memory until uploaded, then on the GPU.
    fn memory(&self) -> ui_components::ViewMemory {
        let images = self
            .shown
            .iter()
            .map(|s| &s.image)
            .chain(self.thumb.iter())
            .chain(self.thumb_shown.iter().map(|(_, i)| i));
        let mut memory = ui_components::ViewMemory::default();
        for image in images {
            memory.ram += image.memory() as u64;
            memory.gpu += image.gpu_memory();
        }
        memory
    }
}

impl ui_components::FileView for ImageViewer {
    /// Turned and not saved (a save being written counts as saved; failing, it's not).
    fn is_dirty(&self) -> bool {
        !self.transform.is_identity() && self.file.model().saving.is_none()
    }

    /// Written on a worker (the whole image read, turned, encoded and written), told by a
    /// poll; without a waker (tests: nothing would poll), here and now.
    fn save(&mut self) -> std::io::Result<()> {
        if !self.is_dirty() {
            return Ok(());
        }
        self.file.set_waker(&self.waker);
        self.file.send(ImageMessage::Save(self.transform));
        self.file.drain();
        Ok(())
    }
}
