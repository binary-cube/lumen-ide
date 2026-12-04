//! The layout built through the preview's model: right away (the caches lent) or on its
//! pool, taken when it comes, installed with its palette.

use super::*;
use crate::application::layout_build::LayoutMessage;
use reactive::Handoff;

impl MarkdownViewer {
    /// `message` applied to the layout's model now.
    pub(super) fn tell_layout(&mut self, message: LayoutMessage) {
        self.layout_model.send(message);
        self.layout_model.drain();
    }

    /// A layout built for `want`: right away when the caches say so (tests) or when there's
    /// nothing to show yet and the text is small (no empty frame on opening); otherwise on
    /// the pool, the layout there is drawn meanwhile. With the caches away (a build on its
    /// way), nothing: what's wanted is built once they're back.
    pub(super) fn build(&mut self, want: build::Want, text: &mut text_layout::TextSystem) {
        if !self.layout_model.model().home() {
            return;
        }
        self.dirty = false;
        let inline = self.layout_model.model().inline()
            || (self.layout.is_none() && self.source.len() <= build::FIRST_INLINE);
        if !inline {
            let input = build::Input {
                source: self.source.clone(),
                dir: self.dir.clone(),
                toggled: self.toggled.clone(),
            };
            self.tell_layout(LayoutMessage::Build(Box::new((want, input))));
            return;
        }
        self.tell_layout(LayoutMessage::Lend);
        let lent = self.layout_model.model().lent.get().as_ref().and_then(Handoff::take);
        let Some((mut caches, kept)) = lent else { return };
        let page = Page {
            source: &self.source,
            version: want.version,
            width: want.width,
            scale: want.scale,
            dir: &self.dir,
            toggled: &self.toggled,
        };
        let layout = Layout::build(page, &mut caches, (text, &want.palette));
        self.tell_layout(LayoutMessage::Give(Box::new((caches, kept))));
        self.install(layout, want.palette);
    }

    /// The layout built on the pool, put in place once it's there.
    pub(super) fn take_built(&mut self) {
        self.layout_model.drain();
        if !self.built_seen.changed(self.layout_model.model().built.stamp()) {
            return;
        }
        let built = self.layout_model.model().built.get().as_ref().and_then(Handoff::take);
        if let Some((layout, palette)) = built {
            self.install(layout, palette);
        }
    }

    /// A layout put in place (built with `palette`): the line at the top stays there (or
    /// the source line asked for comes to the top), what was selected in another text goes,
    /// the pixels of pictures it no longer shows go.
    fn install(&mut self, layout: Layout, palette: ui_components::Palette) {
        if self.layout.as_ref().is_some_and(|l| l.version != layout.version) {
            self.selection = None;
            self.selecting = None;
        }
        let anchor = self
            .layout
            .as_ref()
            .filter(|_| self.scroll > 0.0)
            .map(|l| l.lines.line_at(self.scroll));
        // Asked for this text: only a layout of it takes it (an older one keeps it waiting).
        let asked = if layout.version == self.version { self.sync_to.take() } else { None };
        if let Some(line) = asked.or(anchor) {
            self.scroll = layout.lines.y_of(line);
        }
        self.drawn.images.keep(&layout);
        self.layout = Some(layout);
        if self.built_with.as_ref() != Some(&palette) {
            self.built_with = Some(palette);
        }
    }
}
