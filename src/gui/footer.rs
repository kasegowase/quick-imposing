//! Panel bawah: Export PDF, navigasi lembar, zoom, info susunan

use super::*;

impl App {
    pub(super) fn footer(&mut self, ctx: &egui::Context, p0: &Result<layout::Plan, &'static str>,
        total0: usize, compact: bool, opsi_w: f32, opsi_pad_x: f32) {
        let (_, bg, _, _, _, accent) = THEMES[self.theme];
        let on = rgb(if self.theme == 0 { 0xffffff } else { bg });
        // Satu panel bawah gabungan agar kartu export (kiri) dan nav (tengah) selalu setinggi & sejajar persis
        let footer_frame = egui::Frame::none().inner_margin(egui::Margin::same(opsi_pad_x));
        egui::TopBottomPanel::bottom("footer").show_separator_line(false).frame(footer_frame).show(ctx, |ui| {
            let full = ui.available_width();
            let gap = if compact { 8.0_f32 } else { 12.0_f32 };
            let left_w = (opsi_w - 2.0 * opsi_pad_x).min(full);
            let right_w = (full - left_w - gap).max(0.0);
            let mut base = card_frame(ui.style());
            if compact {
                base.rounding = egui::Rounding::same(12.0);
            }
            let pad_y = if compact { 6.0_f32 } else { 10.0_f32 };
            let pad_xl = if compact { 6.0_f32 } else { 8.0_f32 };
            let pad_xr = if compact { 6.0_f32 } else { base.inner_margin.left };
            let content_h = self.footer_h[0].max(self.footer_h[1]);
            let bar_h = content_h + 2.0 * pad_y;
            let origin = ui.cursor().min;

            let left_shadow_slot = ui.painter().add(egui::Shape::Noop);
            let left_box_slot = ui.painter().add(egui::Shape::Noop);
            let right_shadow_slot = ui.painter().add(egui::Shape::Noop);
            let right_box_slot = ui.painter().add(egui::Shape::Noop);

            let left_inner = Rect::from_min_size(
                pos2(origin.x + pad_xl, origin.y + pad_y),
                vec2((left_w - 2.0 * pad_xl).max(0.0), content_h),
            );
            let mut left_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            let left_pad = ((content_h - self.footer_h[0]) / 2.0).max(0.0);
            if left_pad > 0.0 {
                left_ui.add_space(left_pad);
            }
            let left_content = left_ui.scope(|ui| {
                let export = egui::Button::new(egui::RichText::new("Export PDF").strong().color(on)).fill(rgb(accent));
                let size = vec2(ui.available_width(), if compact { 28.0 } else { 32.0 });
                let ready = !self.neutral && self.ready && !self.dirty && !self.gen_busy && self.ready_pdf.is_some();
                if ui.add_enabled_ui(ready, |ui| ui.add_sized(size, export)).inner.clicked() {
                    self.export();
                }
                let hint = if self.input.is_none() && self.status.is_empty() {
                    self.t("Buka PDF dulu", "Open a PDF first").to_string()
                } else if self.gen_busy {
                    self.t("Menyusun preview...", "Building preview...").to_string()
                } else if self.neutral && self.status.is_empty() {
                    self.t("Pilih mode dulu", "Choose a mode first").to_string()
                } else {
                    self.status.clone()
                };
                if !hint.is_empty() {
                    ui.vertical_centered(|ui| ui.small(hint));
                }
            });
            let left_raw_h = left_content.response.rect.height();

            let right_inner = Rect::from_min_size(
                pos2(origin.x + left_w + gap + pad_xr, origin.y + pad_y),
                vec2((right_w - 2.0 * pad_xr).max(0.0), content_h),
            );
            let mut right_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            let right_pad = ((content_h - self.footer_h[1]) / 2.0).max(0.0);
            if right_pad > 0.0 {
                right_ui.add_space(right_pad);
            }
            let right_content = right_ui.scope(|ui| {
                if compact {
                    for style in [egui::TextStyle::Body, egui::TextStyle::Button] {
                        ui.style_mut().text_styles.insert(style, FontId::proportional(11.0));
                    }
                    ui.spacing_mut().button_padding = vec2(5.0, 2.0);
                    ui.spacing_mut().item_spacing = vec2(3.5, 3.0);
                    ui.spacing_mut().interact_size = vec2(22.0, 22.0);
                }
                let pad = ((ui.available_width() - self.bars[0]) / 2.0).max(0.0);
                let nav_h = if compact { 22.0 } else { 28.0 };
                let sheet_w = if compact { 72.0 } else { 130.0 };
                let side_w = if compact { 88.0 } else { 120.0 };
                let zoom_w = if compact { 38.0 } else { 52.0 };
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(pad);
                    let start = ui.cursor().left();
                    let saddle = !self.neutral && self.folded();
                    if ui.button("|<").clicked() {
                        self.sheet = 0;
                    }
                    if ui.button("<").clicked() {
                        self.sheet = self.sheet.saturating_sub(if self.pair() { 2 } else { 1 });
                    }
                    let (n, all) = if self.two_sided() { (self.sheet / 2 + 1, total0.div_ceil(2)) } else { (self.sheet + 1, total0) };
                    let label = egui::Label::new(format!("{} {n} / {all}",
                        if self.neutral { self.t("Halaman", "Page") } else { self.t("Lembar", "Sheet") }));
                    ui.add_sized([sheet_w, nav_h], label);
                    if ui.button(">").clicked() {
                        self.sheet = (self.sheet + if self.pair() { 2 } else { 1 }).min(total0 - 1);
                    }
                    if ui.button(">|").clicked() {
                        self.sheet = total0 - 1;
                    }
                    if saddle && !self.both {
                        let side = if self.sheet % 2 == 0 { self.t("Sisi depan", "Front side") }
                            else { self.t("Sisi belakang", "Back side") };
                        if ui.add_sized([side_w, nav_h], egui::Button::new(side)).clicked() {
                            self.sheet = (self.sheet ^ 1).min(total0 - 1);
                        }
                    }
                    ui.separator();
                    if ui.button("−").clicked() {
                        self.pzoom = (self.pzoom / 1.25).max(1.0);
                    }
                    ui.add_sized([zoom_w, nav_h], egui::Label::new(format!("{:.0}%", self.pzoom * 100.0)));
                    if ui.button("+").clicked() {
                        self.pzoom = (self.pzoom * 1.25).min(8.0);
                    }
                    if ui.button(self.t("Pas", "Fit")).clicked() {
                        self.pzoom = 1.0;
                    }
                    if !self.neutral {
                        let label = self.t("Dua sisi", "Both sides");
                        ui.checkbox(&mut self.both, label);
                    }
                    if self.input.is_some() && !self.neutral {
                        let label = self.t("Nomor halaman", "Page numbers");
                        ui.checkbox(&mut self.numbers, label);
                    }
                    self.bars[0] = ui.min_rect().right() - start;
                });
                if let (false, Ok(p)) = (self.neutral, &p0) {
                    let mut info = format!("{} {} × {} · {} {:.1}%", self.t("Susunan", "Layout"), p.cols, p.rows,
                        self.t("Skala", "Scale"), p.scale * 100.0);
                    let blanks = (p.sheets.len() * p.sheets[0].len()).saturating_sub(self.chosen().len());
                    if self.folded() && blanks > 0 {
                        info += &format!(" · {} {blanks}", self.t("Halaman kosong:", "Blank pages:"));
                    }
                    ui.vertical_centered(|ui| ui.label(info));
                }
            });
            let right_raw_h = right_content.response.rect.height();

            if (left_raw_h - self.footer_h[0]).abs() > 0.5 || (right_raw_h - self.footer_h[1]).abs() > 0.5 {
                self.footer_h = [left_raw_h, right_raw_h];
                ctx.request_repaint();
            }

            let outer_h = (left_raw_h.max(right_raw_h) + 2.0 * pad_y).max(bar_h);
            let left_rect = Rect::from_min_size(origin, vec2(left_w, outer_h));
            let right_rect = Rect::from_min_size(pos2(origin.x + left_w + gap, origin.y), vec2(right_w, outer_h));
            ui.painter().set(left_shadow_slot, base.shadow.as_shape(left_rect, base.rounding));
            ui.painter().set(left_box_slot, egui::epaint::RectShape::new(left_rect, base.rounding, base.fill, base.stroke));
            ui.painter().set(right_shadow_slot, base.shadow.as_shape(right_rect, base.rounding));
            ui.painter().set(right_box_slot, egui::epaint::RectShape::new(right_rect, base.rounding, base.fill, base.stroke));
            ui.allocate_space(vec2(full, outer_h));
        });
    }
}
