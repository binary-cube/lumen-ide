//! Markdown's blocks walked: a tag opened and closed, headings and paragraphs ended.

use super::*;

impl Walk<'_> {
    pub(super) fn start_tag(&mut self, tag: Tag<'_>, range: Range<usize>) {
        match tag {
            Tag::Heading { level, .. } => self.heading_start(level),
            Tag::List(start) => {
                self.flush_item();
                self.lists.push(ListState { next: start });
            }
            Tag::Item => self.item_start(),
            Tag::BlockQuote(kind) => self.quote_start(kind, range),
            Tag::CodeBlock(kind) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(l) => {
                        l.split_whitespace().next().unwrap_or("").to_owned()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                self.flush_paragraph(false);
                self.code = Some((lang, String::new(), range.start));
            }
            Tag::HtmlBlock => self.html_block = Some(String::new()),
            Tag::FootnoteDefinition(label) => {
                self.reading = Some(((label.to_string(), Vec::new()), 0));
            }
            Tag::Emphasis => self.style.italic = true,
            Tag::Strong => self.style.bold = true,
            Tag::Strikethrough => self.style.strike = true,
            Tag::Superscript => self.style.sup = true,
            Tag::Subscript => self.style.sub = true,
            Tag::Link { link_type, dest_url, .. } => {
                let dest = match link_type {
                    LinkType::WikiLink { .. } => wikilink(&dest_url),
                    _ => dest_url.to_string(),
                };
                self.link = Some(dest);
                self.style.link = true;
            }
            Tag::Image { dest_url, .. } => self.image = Some((dest_url.to_string(), String::new())),
            Tag::Table(aligns) => {
                self.table = Some(TableState { aligns, rows: Vec::new() });
            }
            Tag::TableHead => {
                if let Some(t) = &mut self.table {
                    t.rows.push((true, Vec::new()));
                }
            }
            Tag::TableRow => {
                if let Some(t) = &mut self.table {
                    t.rows.push((false, Vec::new()));
                }
            }
            Tag::MetadataBlock(_) => self.metadata = Some(String::new()),
            Tag::DefinitionListTitle => self.style.bold = true,
            Tag::DefinitionListDefinition => {
                self.flush_paragraph(false);
                self.definitions_depth += 1;
            }
            Tag::Paragraph | Tag::TableCell | Tag::DefinitionList => {}
        }
    }

    pub(super) fn end(&mut self, end: TagEnd) {
        match end {
            TagEnd::Heading(_) => self.heading_end(),
            TagEnd::Paragraph => self.paragraph_end(),
            TagEnd::List(_) => {
                self.flush_item();
                self.lists.pop();
                if self.lists.is_empty() {
                    self.b.y += self.gap();
                }
            }
            TagEnd::Item => self.flush_item(),
            TagEnd::BlockQuote(_) => self.quote_end(),
            TagEnd::CodeBlock => {
                if let Some(code) = self.code.take() {
                    self.code_end(code);
                }
            }
            TagEnd::HtmlBlock => {
                if let Some(html) = self.html_block.take() {
                    self.html(&html);
                    self.flush_paragraph(true);
                }
            }
            TagEnd::Emphasis => self.style.italic = false,
            TagEnd::Strong => self.style.bold = false,
            TagEnd::Strikethrough => self.style.strike = false,
            TagEnd::Superscript => self.style.sup = false,
            TagEnd::Subscript => self.style.sub = false,
            TagEnd::Link => {
                self.link = None;
                self.style.link = false;
            }
            TagEnd::Image => self.image_end(),
            TagEnd::TableCell => {
                if let Some((_, row)) = self.table.as_mut().and_then(|t| t.rows.last_mut()) {
                    row.push(std::mem::take(&mut self.spans));
                }
            }
            TagEnd::Table => {
                if let Some(t) = self.table.take() {
                    let x0 = self.indent();
                    blocks::table(&mut self.b, &t, x0);
                    self.b.y += self.gap();
                }
            }
            TagEnd::MetadataBlock(_) => {
                if let Some(text) = self.metadata.take() {
                    let x0 = self.indent();
                    if blocks::front_matter(&mut self.b, &text, x0) {
                        self.b.y += self.gap();
                    }
                }
            }
            TagEnd::DefinitionListTitle => {
                self.style.bold = false;
                self.flush_paragraph(false);
                self.b.y += self.b.px(TIGHT_GAP);
            }
            TagEnd::DefinitionListDefinition => {
                self.flush_paragraph(false);
                self.definitions_depth = self.definitions_depth.saturating_sub(1);
                self.b.y += self.b.px(space::XS);
            }
            TagEnd::DefinitionList => self.b.y += self.gap(),
            TagEnd::TableHead | TagEnd::TableRow | TagEnd::FootnoteDefinition => {}
        }
    }

    /// A code block ended: a formula (`math`), a diagram (`mermaid`), or code in its colors.
    fn code_end(&mut self, (lang, body, start): (String, String, usize)) {
        let x0 = self.indent();
        if lang.eq_ignore_ascii_case("math") {
            self.display_math(&body);
            return;
        }
        if lang.eq_ignore_ascii_case("mermaid") {
            let line = self.source[..start].matches('\n').count();
            crate::diagrams::block(self, (&body, line), x0);
            self.b.y += self.gap();
            return;
        }
        let highlight = self.highlight(&lang, &body);
        blocks::code_block(
            &mut self.b,
            (&lang, &body, highlight.as_deref().map(Vec::as_slice)),
            x0,
        );
        self.b.y += self.gap();
    }

    pub(super) fn heading_start(&mut self, level: HeadingLevel) {
        self.flush_paragraph(false);
        let level = level_number(level);
        self.block = Block::Heading(level);
        if self.b.y > self.b.px(TOP_ZONE) {
            self.b.y += self.b.px(if level <= 2 { 14.0 } else { 8.0 });
        }
        if let Some(h) = self.outline.headings.get(self.heading) {
            self.b.anchors.push((h.anchor.clone(), self.b.y));
        }
        self.heading += 1;
    }

    pub(super) fn heading_end(&mut self) {
        let Block::Heading(level) = self.block else { return };
        let factor = [2.0, 1.55, 1.28, 1.1, 1.0, 0.92][usize::from(level - 1)];
        let size = (self.b.body * factor).round();
        let x0 = self.indent();
        let (right, text_color, align) = (self.b.right, self.b.palette.text, self.align());
        let flowed = std::mem::take(&mut self.spans);
        self.b.flow(
            &flowed,
            Run {
                x0,
                x1: right,
                size,
                weight: Font::SEMIBOLD,
                color: text_color,
                line: 1.35,
                align,
            },
        );
        if level <= 2 {
            self.b.y += self.b.px(HEADING_RULE_GAP);
            self.b.rule(x0, right);
        }
        self.b.y += self.gap();
        self.block = Block::Paragraph;
    }

    pub(super) fn paragraph_end(&mut self) {
        self.callout_line = false;
        if self.is_toc() {
            self.spans.clear();
            self.toc();
            return;
        }
        let x0 = self.indent();
        if let Some(marker) = self.item_marker.take() {
            self.marker(marker, x0);
        }
        let color = self.text_color();
        self.flow_body(x0, color);
        self.b.y += if self.lists.is_empty() && self.definitions_depth == 0 {
            self.gap()
        } else {
            self.b.px(space::XS)
        };
    }

    /// The pending text as a paragraph of its own (before a block that starts without
    /// closing it: a heading or a table in HTML, a code block in a list item).
    pub(super) fn flush_paragraph(&mut self, gap: bool) {
        if self.spans.iter().all(|s| s.image.is_none() && s.text.trim().is_empty()) {
            self.spans.clear();
            return;
        }
        let x0 = self.indent();
        if let Some(marker) = self.item_marker.take() {
            self.marker(marker, x0);
        }
        let color = self.text_color();
        self.flow_body(x0, color);
        if gap {
            self.b.y += self.gap();
        }
    }
}
