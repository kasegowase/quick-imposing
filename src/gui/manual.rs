//! Mode Manual di tampilan: klik mata di preview, atur halaman, putar, dan cermin

use super::*;
use crate::manual::{Fit, ManualState, SlotOverride};

impl App {
    fn base_plan(&self) -> Result<layout::Plan, &'static str> {
        plan(self.cfg(), self.chosen().len(), self.src)
    }

    pub(super) fn has_edits(&self) -> bool {
        !self.manual.slots.is_empty() || self.manual.sheets != 0
    }

    /// Jumlah mata per lembar berubah padahal sudah ada editan?
    fn manual_conflict(&self, p: &layout::Plan) -> bool {
        self.has_edits() && p.sheets[0].len() != self.manual_per
    }

    /// Editan yang dipakai preview dan export
    pub(super) fn sheet_edits(&self) -> Option<&ManualState> {
        let ok = self.manual_on && self.base_plan().is_ok_and(|p| !self.manual_conflict(&p));
        ok.then_some(&self.manual)
    }

    /// Susunan yang tampil: otomatis, ditambah editan Manual kalau aktif
    pub(super) fn sheet_plan(&self) -> Result<layout::Plan, &'static str> {
        if self.neutral {
            return Ok(self.single_plan());
        }
        let mut p = self.base_plan()?;
        if !self.manual_on || self.manual_conflict(&p) {
            return Ok(p);
        }
        self.manual.resize(&mut p.sheets);
        let count = self.chosen().len();
        for (&(n, k), ov) in &self.manual.slots {
            if let Some(slot) = p.sheets.get_mut(n).and_then(|s| s.get_mut(k)) {
                slot.page = ov.page.filter(|&i| i < count);
            }
        }
        Ok(p)
    }

    /// Setelan untuk mode netral: semua halaman, tanda potong punya saklar sendiri
    pub(super) fn single_opts(&self) -> Opts {
        let mut o = self.job();
        (o.marks, o.from, o.to, o.part) = (self.neutral_marks, 1, 0, 0);
        o
    }

    /// Ukuran asli dan ukuran jadi (mm) satu halaman
    pub(super) fn page_mm(&self, i: usize) -> Option<((f32, f32), (f32, f32))> {
        let &(w, h) = self.page_sizes.get(i)?;
        let (tw, th) = crate::single_trim(w, h, self.single_opts());
        Some(((w / crate::MM, h / crate::MM), (tw / crate::MM, th / crate::MM)))
    }

    /// Susunan semu mode netral: tiap "lembar" = satu halaman
    fn single_plan(&self) -> layout::Plan {
        let has_file = self.input.is_some();
        let total = if has_file { self.page_sizes.len().max(1) } else { 1 };
        let o = self.single_opts();
        let pad = if has_file { crate::single_pad(o) } else { 0.0 };
        let (tw, th) = self.page_mm(self.sheet.min(total - 1)).filter(|_| has_file)
            .map_or((210.0, 297.0), |(_, trim)| trim);
        let (w, h, b) = (tw + 2.0 * pad, th + 2.0 * pad, o.bleed.min(pad));
        let sheets = (0..total)
            .map(|i| vec![layout::Slot {
                page: has_file.then_some(i), trim: [pad, pad, tw, th],
                clip: [pad - b, pad - b, pad + tw + b, pad + th + b], flip: false, creep: 0.0,
            }])
            .collect();
        layout::Plan { w, h, cols: 1, rows: 1, scale: 1.0, rot: false, sheets }
    }

    /// Buang editan isi mata (dipakai saat ganti file)
    pub(super) fn manual_clear(&mut self) {
        self.manual = ManualState::default();
        self.manual_pos = None;
    }

    /// Tombol tambahan di kartu Mode. `true` = preview harus disusun ulang.
    pub(super) fn manual_controls(&mut self, ui: &mut egui::Ui) -> bool {
        let Ok(p) = self.sheet_plan() else { return false };
        let mut changed = false;
        ui.label(self.t("Klik mata di preview untuk mengatur.", "Click a slot in the preview."));
        let step = if self.two_sided() { 2 } else { 1 };
        let total = p.sheets.len();
        ui.horizontal_wrapped(|ui| {
            if ui.button(self.t("+ Lembar", "+ Sheet")).clicked() {
                self.manual.sheets = total + step;
                changed = true;
            }
            if ui.add_enabled(total > step, egui::Button::new(self.t("− Lembar", "− Sheet"))).clicked() {
                self.manual.sheets = total - step;
                let keep = self.manual.sheets;
                self.manual.slots.retain(|(n, _), _| *n < keep);
                changed = true;
            }
        });
        if self.manual.sheets != 0 {
            ui.label(format!("{}: {total}", self.t("Jumlah lembar dikunci", "Sheet count locked")));
        }
        let label = self.t("Cermin semua lembar", "Mirror all sheets");
        changed |= ui.checkbox(&mut self.manual.mirror_file, label).changed();
        ui.horizontal_wrapped(|ui| {
            if ui.button(self.t("Kosongkan semua", "Clear all")).clicked() {
                for (n, sheet) in p.sheets.iter().enumerate() {
                    for k in 0..sheet.len() {
                        let mut ov = self.manual.get(n, k, None);
                        ov.page = None;
                        self.manual.set(n, k, ov);
                    }
                }
                self.manual.sheets = total;
                changed = true;
            }
            if ui.button(self.t("Reset editan", "Reset edits")).clicked() {
                self.manual_clear();
                changed = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(self.t("Simpan susunan", "Save layout")).clicked() {
                self.save_layout(&p);
            }
            if ui.button(self.t("Muat susunan", "Load layout")).clicked() {
                changed |= self.load_layout(p.sheets[0].len());
            }
        });
        changed
    }

    fn save_layout(&mut self, p: &layout::Plan) {
        let dialog = rfd::FileDialog::new().add_filter("Susunan Manual", &["qimanual"]).set_file_name("susunan.qimanual");
        let Some(mut path) = dialog.save_file() else { return };
        path.set_extension("qimanual");
        let shown: Vec<Vec<Option<usize>>> = p.sheets.iter().map(|s| s.iter().map(|slot| slot.page).collect()).collect();
        if let Err(e) = std::fs::write(&path, self.manual.to_file(&shown, self.chosen().len())) {
            self.alert = Some(format!("{}\n{}\n\n{e}", self.t("Susunan gagal disimpan.", "Could not save the layout."), path.display()));
        }
    }

    /// `true` = susunan dimuat, preview harus disusun ulang.
    fn load_layout(&mut self, per: usize) -> bool {
        let dialog = rfd::FileDialog::new().add_filter("Susunan Manual", &["qimanual"]);
        let Some(path) = dialog.pick_file() else { return false };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => {
                self.alert = Some(format!("{}\n\n{e}", self.t("File susunan gagal dibuka.", "Could not open the layout file.")));
                return false;
            }
        };
        match ManualState::from_file(&text, per) {
            Ok((st, pages)) => {
                let now = self.chosen().len();
                if pages != now {
                    self.alert = Some(format!("{} {pages}, {} {now}.\n{}",
                        self.t("Susunan dimuat, tapi halamannya beda: waktu disimpan", "Layout loaded, but page counts differ: saved"),
                        self.t("sekarang", "now"),
                        self.t("Cek lagi isi tiap mata.", "Check every slot.")));
                }
                (self.manual, self.manual_per, self.manual_pos) = (st, per, None);
                true
            }
            Err(saved) => {
                self.alert = Some(match saved {
                    Some(n) => format!("{} {n}, {} {per}.\n{}",
                        self.t("Susunan ini untuk mata per lembar:", "This layout needs slots per sheet:"),
                        self.t("sekarang", "now"),
                        self.t("Samakan dulu setelannya, lalu muat lagi.", "Match the settings, then load again.")),
                    None => self.t("Bukan file susunan yang valid.", "Not a valid layout file.").into(),
                });
                false
            }
        }
    }

    /// Bikin mata bisa diklik dan tandai yang sedang dipilih
    pub(super) fn manual_click(&mut self, ui: &mut egui::Ui, p: &layout::Plan, index: usize, area: Rect, k: f32) {
        if self.sheet_edits().is_none() {
            return;
        }
        let mirrored = self.manual.mirrored(index);
        for (n, slot) in p.sheets[index].iter().enumerate() {
            let [mut x, y, w, h] = slot.trim;
            if mirrored {
                x = p.w - x - w;
            }
            let rect = Rect::from_min_size(pos2(area.left() + x * k, area.bottom() - (y + h) * k), vec2(w, h) * k);
            let click = ui.interact(rect, ui.id().with(("mata", index, n)), egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if click.clicked() {
                self.manual.selected = Some((index, n));
                // posisi awal di pojok kanan atas preview; sesudah itu ikut tempat terakhir
                let view = ui.clip_rect();
                self.manual_pos = Some(pos2(view.right() - 320.0, view.top() + 12.0));
            }
            let chosen = self.manual_pos.is_some() && self.manual.selected == Some((index, n));
            if chosen || click.hovered() {
                let width = if chosen { 3.0_f32 } else { 1.5 };
                ui.painter().rect_stroke(rect, 0.0, Stroke::new(width, ui.visuals().selection.bg_fill));
            }
        }
    }

    /// Jendela pilihan mata, dan pertanyaan kalau jumlah mata berubah
    pub(super) fn manual_windows(&mut self, ctx: &egui::Context) {
        let Ok(base) = self.base_plan() else { return };
        if !self.has_edits() {
            self.manual_per = base.sheets[0].len();
        }
        if !self.manual_on {
            self.manual_pos = None;
            return;
        }
        if self.manual_conflict(&base) {
            self.manual_pos = None;
            let ct = CardTheme::from_index(self.theme);
            let title = self.t("Jumlah mata berubah", "Slot count changed");
            let center = ctx.screen_rect().center() - vec2(160.0, 120.0);
            let mut open = true;
            let (mut discard, mut leave) = (false, false);
            tool_window(ctx, title, Some("jendela_mata_berubah"), WinIcon::Tile, ct, &mut open, 320.0, center, |ui| {
                card_box(ui, ct, |ui| {
                    card_kv_row(ui, ct, self.t("Mata per lembar", "Slots per sheet"),
                        &format!("{} → {}", self.manual_per, base.sheets[0].len()));
                    ui.label(egui::RichText::new(self.t("Editan lama tidak cocok lagi.", "Old edits no longer fit."))
                        .size(12.5).color(ct.note));
                });
                discard = go_button(ui, ct, self.t("Hapus editan", "Discard edits"), true).clicked();
                leave = card_sec_button(ui, ct, self.t("Simpan, matikan Manual", "Keep, leave Manual")).clicked();
            });
            if discard {
                self.manual.slots.clear();
                self.manual.sheets = 0;
            }
            // tombol × sama dengan "simpan editan"
            if leave || !open {
                self.manual_on = false;
            }
            if discard || !self.manual_on {
                self.dirty = true;
                ctx.request_repaint();
            }
            return;
        }
        let (Some(pos), Some((n, k))) = (self.manual_pos, self.manual.selected) else { return };
        let Ok(p) = self.sheet_plan() else { return };
        let Some(slot) = p.sheets.get(n).and_then(|s| s.get(k)) else {
            self.manual_pos = None;
            return;
        };
        let chosen = self.chosen();
        let before = self.manual.slots.get(&(n, k)).copied()
            .unwrap_or(SlotOverride { page: slot.page, ..Default::default() });
        let mut ov = before;
        let mut mirror_sheet = self.manual.mirrored(n);
        let (mut open, mut reset, mut sheet_changed) = (true, false, false);
        let panel_fit = if self.o.stretch { Fit::Tarik } else { Fit::Muat };
        let title = format!("{} {} · {} {}", self.t("Lembar", "Sheet"), n + 1, self.t("mata", "slot"), k + 1);
        let ct = CardTheme::from_index(self.theme);
        tool_window(ctx, &title, Some("jendela_mata"), WinIcon::Tile, ct, &mut open, 260.0, pos, |ui| {
            let mut blank = ov.page.is_none();
            card_box(ui, ct, |ui| {
                card_input_style(ui, ct);
                if card_checkbox(ui, ct, &mut blank, self.t("Kosong", "Blank")).changed() {
                    ov.page = (!blank).then_some(0);
                }
                if let (Some(&first), Some(&last)) = (chosen.first(), chosen.last()) {
                    let mut number = ov.page.and_then(|i| chosen.get(i)).map_or(first, |&c| c) + 1;
                    ui.add_enabled_ui(!blank, |ui| {
                        let before = number;
                        let drag = egui::DragValue::new(&mut number).update_while_editing(false)
                            .range(first.min(last) + 1..=first.max(last) + 1);
                        card_drag_row(ui, ct, self.t("Halaman", "Page"), drag);
                        if number != before {
                            ov.page = chosen.iter().position(|&c| c + 1 >= number).or(Some(chosen.len() - 1));
                        }
                    });
                }
            });
            card_box(ui, ct, |ui| {
                card_h3(ui, ct, self.t("Putar", "Rotate"));
                // di tampilan cermin arah putar matriksnya terbalik, jadi tombolnya ditukar
                let flipped = ov.mirror != mirror_sheet;
                ui.horizontal_wrapped(|ui| {
                    let left = card_sec_button(ui, ct, self.t("Putar kiri", "Rotate left")).clicked();
                    let right = card_sec_button(ui, ct, self.t("Putar kanan", "Rotate right")).clicked();
                    if left || right {
                        ov = if right != flipped { ov.rotate_cw() } else { ov.rotate_ccw() };
                    }
                });
                ui.label(self.t("Isi mata", "Fill slot"));
                let fits = [Fit::Muat, Fit::Potong, Fit::Tarik];
                let current = fits.iter().position(|&f| f == ov.fit.unwrap_or(panel_fit)).unwrap_or(0);
                let labels = [self.t("Muat utuh", "Fit"), self.t("Penuhi", "Fill"), self.t("Tarik", "Stretch")];
                if let Some(i) = win_seg_idx(ui, ct, current, &labels) {
                    ov.fit = Some(fits[i.min(2)]);
                }
                let hint = match fits[current] {
                    Fit::Muat => self.t("Tidak gepeng, bisa ada sisa putih.", "Keeps shape, may leave white space."),
                    Fit::Potong => self.t("Tidak gepeng, kelebihannya terpotong.", "Keeps shape, overflow is cut off."),
                    Fit::Tarik => self.t("Penuh, bisa gepeng.", "Fills the slot, may distort."),
                };
                ui.label(egui::RichText::new(hint).size(12.0).color(ct.note));
                card_checkbox(ui, ct, &mut ov.mirror, self.t("Cermin mata ini", "Mirror this slot"));
                sheet_changed = card_checkbox(ui, ct, &mut mirror_sheet, self.t("Cermin lembar ini", "Mirror this sheet")).changed();
            });
            reset = card_sec_button(ui, ct, self.t("Kembalikan mata ini", "Reset this slot")).clicked();
        });
        if reset {
            self.manual.slots.remove(&(n, k));
        } else if ov != before {
            // `set` ikut menaikkan jumlah lembar terkunci, padahal cuma isi mata yang berubah
            self.manual.slots.insert((n, k), ov);
        }
        if sheet_changed && !self.manual.mirror_sheets.remove(&n) {
            self.manual.mirror_sheets.insert(n);
        }
        if reset || ov != before || sheet_changed {
            self.dirty = true;
            ctx.request_repaint();
        }
        if !open {
            self.manual_pos = None;
        }
    }
}
