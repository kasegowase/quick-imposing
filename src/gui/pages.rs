//! Jendela Page tools

use super::*;
use crate::pages::{Op, Range};

pub(super) struct PageTools {
    pub(super) open: bool,
    tab: usize,
    scope: usize, // 0 satu halaman, 1 semua, 2 dari-sampai
    from: usize,
    to: usize,
    parity: usize,
    copies: usize,
    collate: bool,
    dest: usize, // 0 awal, 1 akhir, 2 setelah halaman
    after: usize,
    angle: usize,
    seq: u64,
}

impl Default for PageTools {
    fn default() -> Self {
        Self { open: false, tab: 0, scope: 0, from: 1, to: 1, parity: 0, copies: 2, collate: true, dest: 0, after: 1, angle: 0, seq: 0 }
    }
}

impl App {
    /// Buang hasil Page tools dan buka lagi file aslinya
    fn pages_revert(&mut self) {
        if let Some(path) = self.edited_from.take() {
            self.manual_clear();
            self.load_file(path);
        }
    }

    fn pages_apply(&mut self, op: Op) {
        let (Some(input), Some(original)) = (self.input.clone(), self.original_input().cloned()) else { return };
        self.pt.seq += 1;
        let output = temp_dir().join(format!("halaman-{}.pdf", self.pt.seq));
        let result = std::fs::create_dir_all(temp_dir())
            .map_err(|e| e.to_string())
            .and_then(|_| {
                crate::pages::apply(&input.to_string_lossy(), &output.to_string_lossy(), op)
                    .map_err(|e| e.to_string())
            });
        match result {
            Ok(total) => {
                // putar tidak menggeser nomor halaman, jadi editan Manual tetap
                if !matches!(op, Op::Rotate { .. }) {
                    self.manual_clear();
                }
                self.load_file(output);
                self.edited_from = Some(original);
                self.status = format!("OK: {total} {}", self.t("halaman", "pages"));
            }
            Err(e) => self.status = e,
        }
    }

    fn pages_save(&mut self) {
        let (Some(input), Some(original)) = (self.input.clone(), self.original_input().cloned()) else { return };
        let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("halaman.pdf");
        if let Some(output) = dialog.save_file() {
            self.status = if output == original || output == input {
                self.t("Nama harus beda dengan file asal", "Use a different file name").into()
            } else {
                match std::fs::copy(&input, &output) {
                    Ok(_) => format!("OK: {}", output.display()),
                    Err(e) => e.to_string(),
                }
            };
        }
    }

    pub(super) fn pages_window(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        if self.input.is_none() {
            let msg = self.t("Buka file dulu", "Open a file first");
            res_box(ui, ct, |ui| {
                ui.label(egui::RichText::new(msg).size(13.5).color(ct.tx));
            });
            return;
        }
        let en = self.en;
        let t = |id: &'static str, english: &'static str| if en { english } else { id };
        let total = if self.numbered_from.is_some() { self.pages } else { self.file_pages }.max(1);
        let warn = self.has_edits() && self.pt.tab != 3;

        let tabs = [t("Gandakan", "Duplicate"), t("Pindah", "Move"), t("Hapus", "Delete"), t("Putar", "Rotate")];
        if let Some(i) = win_seg_idx(ui, ct, self.pt.tab, &tabs) {
            self.pt.tab = i;
            self.pt.scope = if i == 2 { 0 } else { 1 };
        }
        let s = &mut self.pt;
        s.from = s.from.clamp(1, total);
        s.to = s.to.clamp(s.from, total);
        s.after = s.after.min(total);

        card_box(ui, ct, |ui| {
            card_input_style(ui, ct);
            card_kv_row(ui, ct, t("Jumlah halaman", "Page count"), &total.to_string());
            if s.tab == 1 {
                card_drag_row(ui, ct, t("Dari halaman", "From page"), ui_drag(&mut s.from, 1, total));
                card_drag_row(ui, ct, t("Sampai", "To"), ui_drag(&mut s.to, 1, total));
                return;
            }
            let scopes = [t("Satu", "One"), t("Semua", "All"), t("Dari–sampai", "Range")];
            if let Some(i) = win_seg_idx(ui, ct, s.scope, &scopes) {
                s.scope = i;
            }
            if s.scope == 0 {
                card_drag_row(ui, ct, t("Halaman", "Page"), ui_drag(&mut s.from, 1, total));
                return;
            }
            if s.scope == 2 {
                card_drag_row(ui, ct, t("Dari halaman", "From page"), ui_drag(&mut s.from, 1, total));
                card_drag_row(ui, ct, t("Sampai", "To"), ui_drag(&mut s.to, 1, total));
            }
            let parity = [t("Semuanya", "All pages"), t("Ganjil", "Odd"), t("Genap", "Even")];
            if let Some(i) = win_seg_idx(ui, ct, s.parity, &parity) {
                s.parity = i;
            }
        });

        if s.tab != 2 {
            card_box(ui, ct, |ui| {
                card_input_style(ui, ct);
                match s.tab {
                    0 => {
                        card_drag_row(ui, ct, t("Jumlah copy", "Copies"), ui_drag(&mut s.copies, 2, 1000));
                        let kinds = ["Collate (123 123)", "Uncollate (111 222)"];
                        if let Some(i) = win_seg_idx(ui, ct, usize::from(!s.collate), &kinds) {
                            s.collate = i == 0;
                        }
                    }
                    1 => {
                        card_h3(ui, ct, t("Pindah ke", "Move to"));
                        let dest = [t("Awal", "Start"), t("Akhir", "End"), t("Setelah hal.", "After page")];
                        if let Some(i) = win_seg_idx(ui, ct, s.dest, &dest) {
                            s.dest = i;
                        }
                        if s.dest == 2 {
                            card_drag_row(ui, ct, t("Halaman", "Page"), ui_drag(&mut s.after, 1, total));
                        }
                    }
                    _ => {
                        if let Some(i) = win_seg_idx(ui, ct, s.angle, &["90° CW", "180°", "90° CCW"]) {
                            s.angle = i;
                        }
                    }
                }
            });
        }

        let range = match s.scope {
            0 => Range { from: s.from, to: s.from, parity: 0 },
            1 => Range { from: 1, to: total, parity: s.parity as u8 },
            _ => Range { from: s.from, to: s.to.max(s.from), parity: s.parity as u8 },
        };
        let op = match s.tab {
            0 => Op::Duplicate { range, copies: s.copies, collate: s.collate },
            1 => Op::Move {
                from: s.from,
                to: s.to.max(s.from),
                after: match s.dest { 0 => 0, 1 => total, _ => s.after },
            },
            2 => Op::Delete { range },
            _ => Op::Rotate { range, degrees: [90, 180, 270][s.angle.min(2)] },
        };

        if warn {
            ui.label(egui::RichText::new(t("Editan Manual akan direset.", "Manual edits will be reset."))
                .size(12.5).color(ct.note));
        }
        if go_button(ui, ct, t("Terapkan", "Apply"), true).clicked() {
            self.pages_apply(op);
        }
        if self.edited_from.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if card_sec_button(ui, ct, t("Balik ke file asli", "Revert")).clicked() {
                    self.pages_revert();
                }
                if card_sec_button(ui, ct, t("Simpan PDF...", "Save PDF...")).clicked() {
                    self.pages_save();
                }
            });
        }
        if !self.status.is_empty() {
            ui.label(egui::RichText::new(&self.status).size(12.0).color(ct.note));
        }
    }
}

fn ui_drag(value: &mut usize, min: usize, max: usize) -> egui::DragValue<'_> {
    egui::DragValue::new(value).update_while_editing(false).range(min..=max)
}
