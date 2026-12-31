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

    /// Nomor di halaman file; contohnya tampil di preview utama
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
        let form_title = self.t("Nomor & teks", "Numbers & text");
        let use_label = self.t("Pakai untuk disusun", "Use for imposing");
        let rem_label = self.t("Lepas nomor", "Remove numbers");
        let diff_name = self.t("Nama harus beda dengan file asal", "Use a different file name");
        let has_numbered = self.numbered_from.is_some();
        let note = self.live_stick.is_some().then(|| self.t(
            "Nomor belum dipakai. Yang di preview baru contoh.",
            "Numbers not applied yet. The preview only shows a sample.",
        ));

        card_box(ui, ct, |ui| {
            card_h3(ui, ct, form_title);
            card_input_style(ui, ct);
            stick_form(ui, &mut self.stick, self.en, ct);
            if let Some(note) = note {
                ui.label(egui::RichText::new(note).size(12.0).color(ct.ac));
            }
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
                        self.applied_stick = Some(self.stick.clone());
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
                if output == source || output == input || self.original_input() == Some(&output) {
                    self.status = diff_name.into();
                } else {
                    let result = stick::export(&source.to_string_lossy(), &output.to_string_lossy(), &self.stick, None)
                        .map_err(|e| e.to_string());
                    self.saved(&output, result);
                }
            }
        }
    }

    /// Tiket / nota: nanti datanya diambil dari CSV atau Excel
    pub(super) fn ticket_tab(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        let title = self.t("Tiket / nota", "Tickets");
        let msg = self.t("Segera hadir: isi tiket dari data CSV atau Excel.", "Coming soon: fill tickets from CSV or Excel data.");
        card_box(ui, ct, |ui| {
            card_h3(ui, ct, title);
            ui.label(egui::RichText::new(msg).size(12.5).color(ct.note));
        });
    }
}
