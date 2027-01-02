//! Preview: susun PDF, render, panel tengah, filmstrip, skema, dan export

use super::*;

/// Isi contoh yang ditempel ke preview
enum Sample {
    Stick(Stick),
    Ticket(crate::ticket::Ticket, usize),
}

impl App {
    pub(super) fn preview_panel(&mut self, ctx: &egui::Context, compact: bool) {
        self.size_label(ctx);
        let p = self.sheet_plan();
        let total = p.as_ref().map_or(1, |p| p.sheets.len());
        self.sheet = self.sheet.min(total - 1);

        let cp_frame = egui::Frame::none().inner_margin(egui::Margin::same(if compact { 4.0 } else { 8.0 }));
        egui::CentralPanel::default().frame(cp_frame).show(ctx, |ui| {
            let Ok(p) = p else {
                ui.centered_and_justified(|ui| {
                    ui.label(self.t("Halaman tidak muat. Perbesar kertas atau kurangi margin.",
                        "Page does not fit. Use a larger sheet or smaller margin."))
                });
                return;
            };
            if ui.rect_contains_pointer(ui.max_rect()) {
                self.pzoom = (self.pzoom * ctx.input(|i| i.zoom_delta())).clamp(1.0, 8.0);
                if self.pzoom <= 1.0 {
                    self.scroll += ctx.input(|i| i.raw_scroll_delta.y);
                    if self.scroll <= -30.0 {
                        self.sheet = (self.sheet + if self.pair() { 2 } else { 1 }).min(total - 1);
                        self.scroll = 0.0;
                    } else if self.scroll >= 30.0 {
                        self.sheet = self.sheet.saturating_sub(if self.pair() { 2 } else { 1 });
                        self.scroll = 0.0;
                    }
                }
            }
            if self.ready {
                self.render(ctx, total);
            }
            let shown = if self.pair() {
                let mut both = vec![self.sheet & !1, (self.sheet | 1).min(total - 1)];
                both.dedup();
                both
            } else {
                vec![self.sheet]
            };
            let n = shown.len() as f32;
            let avail = if compact {
                ui.available_size() - vec2(8.0 * n, if self.pair() { 26.0 } else { 8.0 })
            } else {
                ui.available_size() - vec2(16.0 * n, 44.0)
            };
            let k = (avail.x / (p.w * n)).min(avail.y / p.h).max(0.05) * self.pzoom;
            let pad = ((avail - vec2(p.w * n, p.h) * k) / 2.0).max(vec2(0.0, 0.0));
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(pad.y);
                ui.horizontal(|ui| {
                    ui.add_space(pad.x);
                    for index in shown {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            if self.pair() {
                                let name = if !self.two_sided() {
                                    format!("{} {}", self.t("Lembar", "Sheet"), index + 1)
                                } else if index % 2 == 0 {
                                    self.t("Depan", "Front").to_string()
                                } else {
                                    self.t("Belakang", "Back").to_string()
                                };
                                let label_h = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
                                let (rect, _) = ui.allocate_exact_size(vec2((p.w * k).max(1.0), label_h), egui::Sense::hover());
                                ui.painter().with_clip_rect(rect).text(
                                    rect.left_center(),
                                    egui::Align2::LEFT_CENTER,
                                    name,
                                    egui::TextStyle::Body.resolve(ui.style()),
                                    ui.visuals().text_color(),
                                );
                            }
                            self.side(ui, &p, index, k);
                        });
                    }
                });
            });
        });
    }

    pub(super) fn start_generate(&mut self, ctx: &egui::Context) {
        self.preview_reset();
        self.status.clear();
        let Some(input) = self.input.clone() else { return };
        let version = self.version;
        // Contoh nomor/tiket: dibuat dari file asli ke file sementara, lalu itu yang disusun
        let sample = self.live_ticket.clone().map(|(t, row)| Sample::Ticket(t, row))
            .or_else(|| self.live_stick.clone().map(Sample::Stick))
            .map(|sample| {
                let from = self.numbered_from.clone().unwrap_or_else(|| input.clone());
                (from, temp_dir().join(format!("contoh-{version}.pdf")), sample)
            });
        self.preview_sample = sample.is_some();
        let input = sample.as_ref().map_or(&input, |(_, to, _)| to).to_string_lossy().into_owned();
        let pdf_path = temp_dir().join(format!("preview-{version}.pdf"));
        let output = pdf_path.to_string_lossy().into_owned();
        let (cols, rows) = self.grid();
        let (mut o, gap) = (self.job(), self.gap);
        [o.margin_top, o.margin_bottom, o.margin_left, o.margin_right] = self.margins.map(Some);
        o.section = if self.kind == Kind::Perfect { self.section } else { 0 };
        let mode = if self.folded() {
            Mode::SaddleStitch { input, output, gap: self.saddle_gap, o }
        } else {
            let (stack, repeat) = (self.kind == Kind::Stack, self.kind == Kind::Repeat);
            Mode::Nup { input, output, cols, rows, gap, stack, repeat, o }
        };
        let single = self.single_opts();
        let sheet_stick = self.sheet_on.then(|| self.sheet_stick.clone());
        let edits = self.sheet_edits().cloned();
        let (tx, ctx) = (self.gen_tx.clone(), ctx.clone());
        self.gen_busy = true;
        let neutral = self.neutral;
        let source = match &mode {
            Mode::Nup { input, .. } | Mode::SaddleStitch { input, .. } => input.clone(),
        };
        std::thread::spawn(move || {
            let _t = Timer("proses imposisi", std::time::Instant::now());
            let result = std::fs::create_dir_all(temp_dir())
                .map_err(|e| e.to_string())
                .and_then(|_| match &sample {
                    Some((from, to, sample)) => {
                        let (from, to) = (from.to_string_lossy(), to.to_string_lossy());
                        match sample {
                            Sample::Stick(s) => stick::export(&from, &to, s, None),
                            Sample::Ticket(t, row) => crate::ticket::export(&from, &to, t, Some(*row)),
                        }.map_err(|e| e.to_string())
                    }
                    None => Ok(()),
                })
                .and_then(|_| {
                    let made = if neutral {
                        crate::single(&source, &pdf_path.to_string_lossy(), single)
                    } else {
                        run(mode, sheet_stick.as_ref(), edits.as_ref())
                    };
                    made.map_err(|e| e.to_string())
                })
                .map(|()| pdf_path.clone());
            if result.is_err() {
                let _ = std::fs::remove_file(&pdf_path);
            }
            if let Some((_, to, _)) = &sample {
                let _ = std::fs::remove_file(to);
            }
            let _ = tx.send((version, result));
            ctx.request_repaint();
        });
    }

    /// Minta render preview yang belum ada di cache
    pub(super) fn render(&mut self, ctx: &egui::Context, total: usize) {
        let Some(pdf) = self.ready_pdf.clone() else { return };
        let px = self.px();
        if self.pending.is_some() {
            return;
        }
        let last = total - 1;
        let partner = if self.pair() { (self.sheet ^ 1).min(last) } else { self.sheet };
        let wanted = [self.sheet, partner, (self.sheet + 2).min(last)];
        let mut keys = wanted.into_iter().map(|i| (self.version, i, px));
        let Some(key) = keys.find(|k| !self.cache.contains_key(k)) else { return };
        self.pending = Some(key);
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _t = Timer("render preview", std::time::Instant::now());
            let result = render_file(pdf, key.1 + 1, key.2).map_err(|e| e.to_string());
            let _ = tx.send((key, result));
            ctx.request_repaint();
        });
    }

    pub(super) fn export(&mut self) {
        let Some(src_pdf) = self.ready_pdf.clone() else { return };
        if self.preview_sample {
            self.alert = Some(self.t(
                "Isi preview baru contoh. Klik \"Pakai untuk disusun\" dulu, atau tutup jendela Nomor & teks.",
                "The preview only shows a sample. Click \"Use for imposing\" first, or close Text & numbers.",
            ).into());
            return;
        }
        let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("hasil.pdf");
        let Some(output) = dialog.save_file() else { return };
        if self.original_input() == Some(&output) || self.input.as_ref() == Some(&output) {
            self.status = self.t("Nama harus beda dengan file asal", "Use a different file name").into();
            return;
        }
        let result = std::fs::copy(&src_pdf, &output).map(|_| ()).map_err(|e| e.to_string());
        self.saved(&output, result);
    }

    /// Hasil menyimpan file; kalau gagal dimunculkan jendela, bukan cuma teks kecil
    pub(super) fn saved(&mut self, output: &Path, result: Result<(), String>) {
        match result {
            Ok(()) => self.status = format!("OK: {}", output.display()),
            Err(e) => {
                // file lama ada tapi tidak bisa ditulis = biasanya sedang dibuka program lain
                let locked = output.exists() && std::fs::OpenOptions::new().write(true).open(output).is_err();
                let reason = if locked {
                    self.t("File sedang dibuka program lain (misalnya Acrobat). Tutup dulu, lalu simpan lagi.",
                        "The file is open in another program. Close it and save again.").to_string()
                } else {
                    e
                };
                self.status = self.t("Gagal menyimpan", "Save failed").into();
                self.alert = Some(format!("{}\n{}\n\n{reason}", self.t("Gagal menyimpan", "Save failed"), output.display()));
            }
        }
    }

    /// Ukuran kecil di bawah halaman, muncul saat mouse didekatkan ke bawah
    fn size_label(&self, ctx: &egui::Context) {
        if self.input.is_none() {
            return;
        }
        let size = |(w, h): (f32, f32)| format!("{} × {}", (w * 10.0).round() / 10.0, (h * 10.0).round() / 10.0);
        let text = if self.neutral {
            let Some((from, to)) = self.page_mm(self.sheet) else { return };
            let changed = (from.0 - to.0).abs() > 0.1 || (from.1 - to.1).abs() > 0.1;
            let mut text = if changed { format!("{}  »  {} mm", size(from), size(to)) } else { format!("{} mm", size(from)) };
            if self.o.bleed > 0.0 {
                text += &format!("  + bleed {} mm", self.o.bleed);
            }
            text
        } else {
            let Ok(p) = self.sheet_plan() else { return };
            format!("{} {} mm", self.t("Lembar", "Sheet"), size((p.w, p.h)))
        };
        let free = ctx.available_rect();
        let near = ctx.input(|i| i.pointer.hover_pos())
            .is_some_and(|m| free.contains(m) && m.y > free.bottom() - 90.0);
        if !near {
            return;
        }
        egui::Area::new(egui::Id::new("ukuran_halaman"))
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(free.center().x, free.bottom() - 10.0))
            .interactable(false)
            .show(ctx, |ui| {
                let fill = ui.visuals().window_fill.gamma_multiply(0.6);
                egui::Frame::popup(ui.style()).shadow(egui::epaint::Shadow::NONE).stroke(Stroke::NONE).fill(fill).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(text).size(11.0)).extend());
                });
            });
    }

    /// Thumbnail di kanan: hanya yang terlihat yang dirender, di background
    pub(super) fn filmstrip(&mut self, ctx: &egui::Context, p: &layout::Plan, total: usize) {
        let unit = if self.two_sided() { 2 } else { 1 };
        let count = total.div_ceil(unit);
        let (compact, _, film_max) = panel_widths(ctx.screen_rect().width());
        let mut frame = card_frame(&ctx.style());
        if compact {
            frame.outer_margin = egui::Margin::symmetric(3.0, 4.0);
            frame.inner_margin = egui::Margin::symmetric(4.0, 4.0);
            frame.rounding = egui::Rounding::same(12.0);
        }
        let side = if compact {
            egui::SidePanel::right("film_compact")
                .show_separator_line(false)
                .frame(frame)
                .resizable(false)
                .exact_width(self.thumb_width.min(film_max))
        } else {
            egui::SidePanel::right("film")
                .show_separator_line(false)
                .frame(frame)
                .resizable(true)
                .default_width(self.thumb_width)
                .width_range(96.0..=360.0)
        };
        // blok & menu klik kanan hanya di mode netral, di sana satu thumbnail = satu halaman
        let pickable = self.neutral && self.input.is_some();
        let mut action = None;
        let panel = side.show(ctx, |ui| {
                let pad_x = if compact { 3.0 } else { 6.0 };
                // sisi kiri-kanan dibiarkan kosong untuk memulai blok pilihan
                let width = (ui.available_width() - if compact { 18.0 } else { 40.0 }).max(24.0);
                let height = width * p.h / p.w;
                let row = height + if compact { 20.0 } else { 26.0 };
                ui.add_space(if compact { 3.0 } else { 6.0 });
                // tarikan dipakai untuk memindah dan memblok, bukan menggulung
                let scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).drag_to_scroll(!pickable);
                scroll.show_rows(ui, row, count, |ui, rows| {
                    let pitch = row + ui.spacing().item_spacing.y;
                    let top = ui.max_rect().top() - rows.start as f32 * pitch; // posisi baris pertama
                    let view = ui.clip_rect();
                    let (origin, keys) = ui.input(|i| (i.pointer.press_origin(), i.modifiers));
                    let mut box_start = None;
                    if pickable {
                        // di bawah baris-barisnya, jadi hanya kena di area kosong
                        let empty = ui.interact(view, egui::Id::new("film_kosong"), egui::Sense::drag());
                        if empty.drag_started_by(egui::PointerButton::Primary) {
                            box_start = origin;
                        }
                    }
                    for n in rows {
                        let index = (n * unit).min(total - 1);
                        let sense = if pickable { egui::Sense::click_and_drag() } else { egui::Sense::click() };
                        let (area, click) = ui.allocate_exact_size(vec2(ui.available_width(), row), sense);
                        let image = Rect::from_min_size(pos2(area.center().x - width / 2.0, area.top() + 3.0), vec2(width, height));
                        let visuals = ui.visuals();
                        let border = if self.sheet / unit == n || (pickable && self.sel.contains(&index)) {
                            Stroke::new(2.0_f32, visuals.selection.bg_fill)
                        } else {
                            Stroke::new(2.0_f32, visuals.widgets.noninteractive.bg_stroke.color)
                        };
                        let tile = Rect::from_min_max(image.min - vec2(pad_x, 3.0), pos2(image.right() + pad_x, area.bottom() - 2.0));
                        ui.painter().rect(tile, if compact { 7.0 } else { 9.0 }, visuals.window_fill, border);
                        if self.input.is_none() {
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(image));
                            self.schematic(&mut child, p, (width / p.w).min(height / p.h), index);
                        } else if let Some(Some(texture)) = self.thumbs.get(&index) {
                            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                            ui.painter().image(texture.id(), image, uv, Color32::WHITE);
                        } else {
                            ui.painter().rect_filled(image, 4.0, ui.visuals().window_fill);
                            if self.ready && !self.thumb_busy && !self.thumbs.contains_key(&index) {
                                if let Some(pdf) = self.ready_pdf.clone() {
                                    self.thumb_busy = true;
                                    let (tx, ctx, version) = (self.thumb_tx.clone(), ui.ctx().clone(), self.version);
                                    std::thread::spawn(move || {
                                        let result = render_file(pdf, index + 1, 360).map_err(|e| e.to_string());
                                        let _ = tx.send((version, index, result));
                                        ctx.request_repaint();
                                    });
                                }
                            }
                        }
                        ui.painter().text(
                            pos2(image.center().x, image.bottom() + if compact { 8.0 } else { 10.0 }),
                            Align2::CENTER_CENTER,
                            (n + 1).to_string(),
                            FontId::proportional(if compact { 10.5 } else { 12.0 }),
                            ui.visuals().text_color(),
                        );
                        if click.clicked() {
                            let keys = ui.input(|i| i.modifiers);
                            if keys.shift {
                                let (a, b) = (self.anchor.min(index), self.anchor.max(index));
                                self.sel = (a..=b).collect();
                            } else if keys.command {
                                if !self.sel.remove(&index) {
                                    self.sel.insert(index);
                                }
                                self.anchor = index;
                            } else {
                                self.sel = [index].into();
                                self.anchor = index;
                            }
                            self.sheet = index;
                        }
                        if pickable && click.drag_started_by(egui::PointerButton::Primary) {
                            if origin.is_some_and(|p| image.expand(3.0).contains(p)) {
                                if !self.sel.contains(&index) {
                                    self.sel = [index].into();
                                    self.anchor = index;
                                }
                                self.pt.drag = Some(pages::FilmDrag::Pages);
                            } else {
                                box_start = origin;
                            }
                        }
                        if pickable {
                            // klik kanan di luar blok = pilih halaman itu saja
                            if click.secondary_clicked() && !self.sel.contains(&index) {
                                self.sel = [index].into();
                                self.anchor = index;
                            }
                            if click.secondary_clicked() {
                                self.pt.menu = click.interact_pointer_pos();
                            }
                        }
                    }
                    if let Some(p) = box_start {
                        let base = if keys.command { self.sel.clone() } else { Default::default() };
                        self.pt.drag = Some(pages::FilmDrag::Select { start: p.y - top, base });
                    }
                    let (pos, down, cancel) = ui.input(|i| {
                        (i.pointer.latest_pos(), i.pointer.primary_down(), i.key_pressed(egui::Key::Escape))
                    });
                    let (Some(drag), Some(pos)) = (self.pt.drag.take().filter(|_| pickable && !cancel), pos) else { return };
                    // gulung sendiri kalau tarikan mendekati tepi atas / bawah
                    if down && view.x_range().contains(pos.x) {
                        let step = if pos.y < view.top() + 28.0 { 9.0 } else if pos.y > view.bottom() - 28.0 { -9.0 } else { 0.0 };
                        if step != 0.0 {
                            ui.scroll_with_delta(vec2(0.0, step));
                            ui.ctx().request_repaint();
                        }
                    }
                    let accent = ui.visuals().selection.bg_fill;
                    // `view` sedikit lebih lebar dari kotak filmstrip, jadi gambarnya pakai batas isi
                    let inner = ui.max_rect().x_range();
                    let inner = egui::Rangef::new(inner.min + 4.0, inner.max - 4.0);
                    match &drag {
                        pages::FilmDrag::Select { start, base } => {
                            let now = pos.y - top;
                            let (a, b) = (start.min(now), start.max(now));
                            self.sel = base.clone();
                            self.sel.extend((0..count).filter(|&n| {
                                let y = n as f32 * pitch;
                                y < b && y + row > a
                            }));
                            self.anchor = self.sel.first().copied().unwrap_or(0);
                            let y = |v: f32| (top + v).clamp(view.top() + 4.0, view.bottom() - 4.0);
                            let area = Rect::from_x_y_ranges(inner, y(a)..=y(b));
                            ui.painter().rect(area, 3.0, accent.gamma_multiply(0.15), Stroke::new(1.0_f32, accent));
                        }
                        pages::FilmDrag::Pages => {
                            // disisipkan sebelum baris pertama yang tengahnya di bawah penunjuk
                            let at = ((pos.y - top - row / 2.0) / pitch).ceil().clamp(0.0, count as f32) as usize;
                            let copy = keys.alt || keys.command;
                            let moved = origin.map_or(true, |o| o.distance(pos) > 6.0);
                            if down {
                                if view.x_range().contains(pos.x) {
                                    let y = (top + at as f32 * pitch - 2.0).clamp(view.top() + 2.0, view.bottom() - 2.0);
                                    ui.painter().hline(inner, y, Stroke::new(3.0_f32, accent));
                                }
                                let word = if copy { self.t("Salin", "Copy") } else { self.t("Pindah", "Move") };
                                let tip = format!("{word} {} {}", self.sel.len(), self.t("hal.", "pages"));
                                let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("film_tarik"));
                                ui.ctx().layer_painter(layer).text(pos + vec2(-10.0, 14.0), Align2::RIGHT_TOP, tip,
                                    FontId::proportional(12.0), ui.visuals().text_color());
                                ui.ctx().set_cursor_icon(if copy { egui::CursorIcon::Copy } else { egui::CursorIcon::Grabbing });
                            } else if moved && view.x_range().contains(pos.x) {
                                action = Some(pages::PageAction::Drop(at, copy));
                            }
                        }
                    }
                    if down {
                        self.pt.drag = Some(drag);
                    }
                });
            });
        // lebar disimpan setelah selesai ditarik (hanya di mode normal agar mode sempit tidak menimpa)
        let width = panel.response.rect.width();
        if !compact && (width - self.thumb_width).abs() > 1.0 && !ctx.input(|i| i.pointer.any_down()) {
            self.thumb_width = width;
            let _ = std::fs::write(thumb_file(), width.to_string());
        }
        if pickable && !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                for event in &i.events {
                    match event {
                        egui::Event::Copy => action = Some(pages::PageAction::Copy),
                        egui::Event::Cut => action = Some(pages::PageAction::Cut),
                        egui::Event::Paste(_) if self.pt.can_paste() => action = Some(pages::PageAction::Paste),
                        egui::Event::Key { key: egui::Key::Z, pressed: true, modifiers, .. }
                            if modifiers.command && !modifiers.shift => action = Some(pages::PageAction::Undo),
                        _ => {}
                    }
                }
            });
        }
        if pickable {
            self.page_menu(ctx, &mut action);
        }
        if let Some(action) = action {
            self.page_action(ctx, action);
        }
    }

    /// Satu sisi lembar: preview asli kalau ada PDF, skema kalau belum
    pub(super) fn side(&mut self, ui: &mut egui::Ui, p: &layout::Plan, index: usize, k: f32) {
        let sheet = Rect::from_min_size(ui.cursor().min, vec2(p.w, p.h) * k);
        ui.painter().add(shadow(14.0, 34.0, 100).as_shape(sheet, egui::Rounding::ZERO));
        if self.input.is_none() {
            self.schematic(ui, p, k, index);
            self.manual_click(ui, p, index, sheet, k);
            return;
        }
        let Some(Some(tex)) = self.cache.get(&(self.version, index, self.px())) else {
            ui.add_sized(vec2(p.w, p.h) * k, egui::Spinner::new());
            return;
        };
        let area = ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(p.w, p.h) * k)).rect;
        self.manual_click(ui, p, index, area, k);
        self.crop_overlay(ui, p, index, area);
        self.ticket_overlay(ui, index, area, k);
        if !self.numbers || self.neutral {
            return;
        }
        let mirrored = self.sheet_edits().is_some_and(|e| e.mirrored(index));
        let (_, bg, _, _, _, accent) = THEMES[self.theme];
        let on = rgb(if self.theme == 0 { 0xffffff } else { bg });
        for s in &p.sheets[index] {
            let [mut x, y, w, h] = s.trim;
            if mirrored {
                x = p.w - x - w;
            }
            let center = pos2(area.left() + (x + w / 2.0) * k, area.bottom() - (y + h / 2.0) * k);
            let size = w.min(h) * k * 0.14;
            ui.painter().circle_filled(center, size, rgb(accent));
            page_number(ui.painter(), center, s, size, on, &self.chosen(), 0.0);
        }
    }

    /// Preview skema (nomor halaman) sebelum ada PDF
    pub(super) fn schematic(&self, ui: &mut egui::Ui, p: &layout::Plan, k: f32, index: usize) {
        let (area, painter) = ui.allocate_painter(vec2(p.w, p.h) * k, egui::Sense::hover());
        let at = |x: f32, y: f32| pos2(area.rect.left() + x * k, area.rect.bottom() - y * k);
        let edge = Color32::from_rgb(182, 187, 196);
        let ink = Color32::from_rgb(110, 117, 129);
        painter.rect_filled(area.rect, 0.0, Color32::WHITE);
        if self.neutral {
            return;
        }
        let slots = &p.sheets[index];
        let edits = self.sheet_edits();
        let flipped = edits.is_some_and(|e| e.mirrored(index));
        let across = |x: f32| if flipped { p.w - x } else { x };
        for (n, s) in slots.iter().enumerate() {
            let [x, y, w, h] = s.trim;
            let r = Rect::from_two_pos(at(across(x), y), at(across(x + w), y + h));
            painter.rect(r, 0.0, Color32::from_rgb(236, 237, 240), Stroke::new(1.0_f32, edge));
            let ov = edits.and_then(|e| e.slots.get(&(index, n)));
            let (deg, slot_mirror) = ov.map_or((0, false), |v| (v.rot_deg, v.mirror));
            // diputar 90/270 dan dimuat utuh: isi mengecil, gambarkan ukurannya
            let fits = ov.and_then(|v| v.fit).map_or(!self.o.stretch, |f| f == crate::manual::Fit::Muat);
            if deg % 180 == 90 && fits {
                let fit = (r.width() / r.height()).min(r.height() / r.width());
                let inner = Rect::from_center_size(r.center(), vec2(r.height(), r.width()) * fit);
                painter.rect_stroke(inner, 0.0, Stroke::new(1.0_f32, ink));
            }
            let mirrored = slot_mirror != flipped;
            let angle = f32::from(deg).to_radians() * if mirrored { -1.0 } else { 1.0 };
            let size = r.width().min(r.height()) * 0.28;
            page_number(&painter, r.center(), s, size, ink, &self.chosen(), angle);
            // arah putar sudah kelihatan dari nomor halamannya
            if mirrored {
                painter.text(r.center_bottom() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, self.t("cermin", "mirror"),
                    FontId::proportional((size * 0.4).max(9.0)), ink);
            }
        }
        if self.o.marks {
            for [a, b, c, d] in layout::marks(slots, (p.w, p.h), self.o.bleed, self.o.mark_off, self.o.mark_len) {
                painter.line_segment([at(across(a), b), at(across(c), d)], Stroke::new(1.0_f32, Color32::BLACK));
            }
        }
    }
}

/// Nomor halaman; diputar 180 derajat kalau dicetak kebalik
pub(super) fn page_number(painter: &egui::Painter, center: egui::Pos2, slot: &layout::Slot, size: f32, color: Color32, map: &[usize], turn: f32) {
    let label = slot.page.map_or("-".to_string(), |n| (map.get(n).copied().unwrap_or(n) + 1).to_string());
    let galley = painter.layout_no_wrap(label, FontId::proportional(size), color);
    let half = galley.size() / 2.0;
    let angle = turn + if slot.flip { std::f32::consts::PI } else { 0.0 };
    // putar di tengah teks
    let pos = center - egui::emath::Rot2::from_angle(angle) * half;
    painter.add(egui::epaint::TextShape::new(pos, galley, color).with_angle(angle));
}
