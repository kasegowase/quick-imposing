//! Jendela Nomor & teks

use super::*;

impl App {
    /// Alat: nomor di halaman, di ujung kertas, atau nomor tiket
    pub(super) fn number_window(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        let names = [self.t("Halaman", "Pages"), self.t("Ujung kertas", "Sheet corner"), self.t("Tiket / nota", "Tickets")];
        if let Some(i) = win_seg_idx(ui, ct, self.number_tab, &names) {
            self.number_tab = i;
        }
        match self.number_tab {
            0 => self.page_tab(ui, ct),
            1 => {
                let title = self.t("Ujung kertas", "Sheet corner");
                let label = self.t("Nomori lembar hasil susunan", "Number the imposed sheets");
                let hint = self.t(
                    "Posisi dihitung dari tepi kertas. Depan dan belakang dihitung terpisah; isi \"Ulangi\" 2 kalau mau sama.",
                    "Measured from the paper edges. Front and back count separately; set Repeat to 2 to match them.",
                );
                let mut changed = false;
                card_box(ui, ct, |ui| {
                    card_h3(ui, ct, title);
                    card_input_style(ui, ct);
                    changed = card_checkbox(ui, ct, &mut self.sheet_on, label).changed();
                    if self.sheet_on {
                        if self.neutral {
                            ui.label(egui::RichText::new(self.t("Baru kelihatan setelah pilih mode.", "Shows once a mode is chosen."))
                                .size(12.0).color(ct.note));
                        }
                        ui.label(egui::RichText::new(hint).size(12.0).color(ct.note));
                        let before = self.sheet_stick.clone();
                        stick_form(ui, &mut self.sheet_stick, self.en, ct);
                        changed |= before != self.sheet_stick;
                    }
                });
                self.dirty |= changed;
            }
            _ => self.ticket_tab(ui, ct),
        }
    }

    /// Nomor di halaman file, dengan preview di sebelah setting
    pub(super) fn page_tab(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        let Some(input) = self.input.clone() else {
            let msg = self.t("Buka file dulu", "Open a file first");
            res_box(ui, ct, |ui| {
                ui.label(egui::RichText::new(msg).size(13.5).color(ct.tx));
            });
            return;
        };
        // selalu kerjakan file asli supaya revisi tidak menumpuk
        let source = self.numbered_from.clone().unwrap_or_else(|| input.clone());
        let total = if self.numbered_from.is_some() { self.pages } else { self.file_pages };
        let avail = ui.available_width();
        let left_w = ((avail - 10.0) * 0.56).max(340.0);
        let right_w = (avail - 10.0 - left_w).max(200.0);
        let form_title = self.t("Nomor & teks", "Numbers & text");
        let prev_label = self.t("Preview halaman", "Preview page");
        let use_label = self.t("Pakai untuk disusun", "Use for imposing");
        let rem_label = self.t("Lepas nomor", "Remove numbers");
        let diff_name = self.t("Nama harus beda dengan file asal", "Use a different file name");
        let has_numbered = self.numbered_from.is_some();

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.vertical(|ui| {
                ui.set_width(left_w);
                card_box(ui, ct, |ui| {
                    card_h3(ui, ct, form_title);
                    card_input_style(ui, ct);
                    stick_form(ui, &mut self.stick, self.en, ct);
                });
            });
            ui.vertical(|ui| {
                ui.set_width(right_w);
                card_box(ui, ct, |ui| {
                    card_h3(ui, ct, "Preview");
                    card_input_style(ui, ct);
                    card_drag_row(ui, ct, prev_label, egui::DragValue::new(&mut self.stamp_page).update_while_editing(false).range(1..=total.max(1)));
                    let desired = (self.stamp_seq, source.clone(), self.stick.clone(), self.stamp_page);
                    let have_tex = self.stamp.as_ref().map_or(false, |(file, settings, page, _)| {
                        *file == source && *settings == self.stick && *page == self.stamp_page
                    });
                    let attempted = self.stamp_key.as_ref() == Some(&desired);
                    if !have_tex && !attempted && !self.stamp_busy && !ui.input(|i| i.pointer.any_down()) {
                        self.stamp_busy = true;
                        self.stamp_key = Some(desired);
                        let (seq, stick, page) = (self.stamp_seq, self.stick.clone(), self.stamp_page);
                        let src_job = source.clone();
                        let (tx, ctx) = (self.stamp_tx.clone(), ui.ctx().clone());
                        std::thread::spawn(move || {
                            let pdf = temp_dir().join(format!("stamp-{seq}-{page}.pdf"));
                            let result = std::fs::create_dir_all(temp_dir())
                                .map_err(|e| e.to_string())
                                .and_then(|_| {
                                    stick::export(&src_job.to_string_lossy(), &pdf.to_string_lossy(), &stick, Some(page))
                                        .map_err(|e| e.to_string())
                                })
                                .and_then(|_| render_file(pdf.clone(), 1, 900).map_err(|e| e.to_string()));
                            let _ = std::fs::remove_file(&pdf);
                            let _ = tx.send((seq, src_job, stick, page, result));
                            ctx.request_repaint();
                        });
                    }
                    ui.vertical_centered(|ui| {
                        if self.stamp_busy {
                            ui.spinner();
                        } else if let Some((.., texture)) = &self.stamp {
                            ui.add(egui::Image::new(texture).max_size(vec2((right_w - 28.0).max(160.0), 360.0)));
                        }
                    });
                });
            });
        });

        let (mut do_use, mut do_remove, mut do_export) = (false, false, false);
        let status_text = self.status.clone();
        card_box(ui, ct, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                if go_button(ui, ct, use_label, false).clicked() {
                    do_use = true;
                }
                if has_numbered && card_sec_button(ui, ct, rem_label).clicked() {
                    do_remove = true;
                }
                if card_sec_button(ui, ct, "Export PDF...").clicked() {
                    do_export = true;
                }
            });
            if !status_text.is_empty() {
                ui.label(egui::RichText::new(status_text).size(12.0).color(ct.note));
            }
        });
        if do_use {
            self.stamp_seq = self.stamp_seq.wrapping_add(1);
            let output = temp_dir().join(format!("bernomor-{}.pdf", self.stamp_seq));
            let result = std::fs::create_dir_all(temp_dir())
                .map_err(|e| e.to_string())
                .and_then(|_| {
                    stick::export(&source.to_string_lossy(), &output.to_string_lossy(), &self.stick, None)
                        .map_err(|e| e.to_string())
                });
            match result {
                Ok(()) => {
                    self.load_file(output.clone());
                    if self.input.is_some() {
                        self.numbered_from = Some(source.clone());
                        self.numbered_tmp = Some(output);
                    } else {
                        self.stale_pdfs.push(output);
                    }
                }
                Err(e) => self.status = e,
            }
        }
        if do_remove {
            self.load_file(source.clone());
        }
        if do_export {
            let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("bernomor.pdf");
            if let Some(output) = dialog.save_file() {
                self.status = if output == source || output == input || self.original_input() == Some(&output) {
                    diff_name.into()
                } else {
                    match stick::export(&source.to_string_lossy(), &output.to_string_lossy(), &self.stick, None) {
                        Ok(()) => format!("OK: {}", output.display()),
                        Err(e) => e.to_string(),
                    }
                };
            }
        }
    }

    /// Nomor urut per potongan, khusus Step & Repeat
    pub(super) fn ticket_tab(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        if self.neutral || self.kind != Kind::Repeat {
            let title = self.t("Tiket / nota", "Tickets");
            let msg = self.t("Khusus mode Step & Repeat.", "Step & Repeat mode only.");
            let btn = self.t("Pindah ke Step & Repeat", "Switch to Step & Repeat");
            let mut switch = false;
            card_box(ui, ct, |ui| {
                card_h3(ui, ct, title);
                ui.label(egui::RichText::new(msg).size(12.5).color(ct.note));
                if go_button(ui, ct, btn, true).clicked() {
                    switch = true;
                }
            });
            if switch {
                self.kind = Kind::Repeat;
                self.neutral = false;
                self.sheet = 0;
                self.dirty = true;
            }
            return;
        }
        let en = self.en;
        let t = |id: &'static str, english: &'static str| if en { english } else { id };
        let o = &mut self.o;
        let mut changed = false;
        card_box(ui, ct, |ui| {
            card_h3(ui, ct, t("Tiket / nota", "Tickets"));
            card_input_style(ui, ct);
            changed |= card_checkbox(ui, ct, &mut o.num_on, t("Pakai nomor urut", "Add serial numbers")).changed();
            if o.num_on {
                changed |= card_checkbox(ui, ct, &mut o.num_label, "\"No. \"").changed();
                let before = (o.num_start, o.num_count, o.num_digits, o.num_x, o.num_y, o.num_size);
                for (label, v, max) in [
                    (t("Mulai dari", "Start at"), &mut o.num_start, 9_999_999),
                    (t("Jumlah", "Count"), &mut o.num_count, 20_000),
                    (t("Digit", "Digits"), &mut o.num_digits, 12),
                ] {
                    card_drag_row(ui, ct, label, egui::DragValue::new(v).update_while_editing(false).range(1..=max));
                }
                for (label, v) in [(t("Dari kiri", "From left"), &mut o.num_x), (t("Dari bawah", "From bottom"), &mut o.num_y)] {
                    card_drag_row(ui, ct, label, egui::DragValue::new(v).update_while_editing(false).range(0.0..=1000.0).unit());
                }
                card_drag_row(ui, ct, t("Ukuran huruf", "Font size"), egui::DragValue::new(&mut o.num_size).update_while_editing(false).range(4.0..=72.0).suffix(" pt"));
                changed |= before != (o.num_start, o.num_count, o.num_digits, o.num_x, o.num_y, o.num_size);
            }
        });
        self.dirty |= changed;
    }
}
