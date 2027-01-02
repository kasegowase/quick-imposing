//! Jendela Data merge: muat CSV, atur field, geser di preview

use super::*;
use crate::barcode::{self, Symbology};
use crate::manual::Fit;
use crate::ticket::{self as engine, Field, Folder, Kind, Rata, Ticket, Over};
use std::sync::Arc;
use crate::fonts;

impl App {
    pub(super) fn ticket_tab(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        let title = "Data merge";
        let Some(input) = self.input.clone() else {
            let msg = self.t("Buka file desain dulu", "Open a design file first");
            res_box(ui, ct, |ui| {
                ui.label(egui::RichText::new(msg).size(12.0).color(ct.tx));
            });
            return;
        };
        let applied = self.ticket_applied && self.numbered_from.is_some();
        // selalu kerjakan desain asli supaya data tidak menumpuk
        let source = self.numbered_from.clone().unwrap_or_else(|| input.clone());
        let en = self.en;
        let t = |id: &'static str, english: &'static str| if en { english } else { id };
        let neutral = self.neutral;
        let (mut load, mut go_single, mut do_use, mut do_back, mut do_export) = (false, false, false, false, false);
        let mut pick_folder = false;
        let (mut save_cfg, mut load_cfg) = (false, false);

        let two_sides = self.file_pages == 2;
        let mut go_side: Option<usize> = None;

        card_box(ui, ct, |ui| {
            card_h3(ui, ct, title);
            card_input_style(ui, ct);
            if card_sec_button(ui, ct, t("Muat CSV...", "Load CSV...")).clicked() {
                load = true;
            }
            if self.ticket.is_some() && !applied {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                    save_cfg = card_sec_button(ui, ct, t("Simpan susunan", "Save layout")).clicked();
                    load_cfg = card_sec_button(ui, ct, t("Muat susunan", "Load layout")).clicked();
                });
            }
            let Some(ticket) = self.ticket.as_mut() else {
                ui.label(egui::RichText::new(t("Baris pertama CSV = nama kolom.", "The first CSV row holds column names."))
                    .size(12.0).color(ct.note));
                return;
            };
            let count = ticket.table.rows.len();
            self.ticket_row = self.ticket_row.min(count - 1);
            ui.horizontal(|ui| {
                if ui.button("◀").clicked() {
                    self.ticket_row = self.ticket_row.saturating_sub(1);
                }
                let mut shown = self.ticket_row + 1;
                if ui.add(egui::DragValue::new(&mut shown).range(1..=count)).changed() {
                    self.ticket_row = shown - 1;
                }
                if ui.button("▶").clicked() {
                    self.ticket_row = (self.ticket_row + 1).min(count - 1);
                }
                ui.label(format!("/ {count}"));
            });
            if applied {
                return;
            }
            if !neutral {
                ui.label(egui::RichText::new(t("Posisi diatur di tampilan satu halaman.", "Positions are set in single-page view."))
                    .size(12.0).color(ct.note));
                if card_sec_button(ui, ct, t("Tampilkan satu halaman", "Show single page")).clicked() {
                    go_single = true;
                }
            } else {
                ui.label(egui::RichText::new(t("Geser kotak di preview; tarik pojoknya untuk ubah ukuran.", "Drag a box in the preview; drag its corner to resize."))
                    .size(12.0).color(ct.note));
            }
            if two_sides {
                ui.horizontal(|ui| {
                    ui.label(t("Lihat sisi", "View side"));
                    if card_sec_button(ui, ct, t("Depan", "Front")).clicked() {
                        go_side = Some(0);
                    }
                    if card_sec_button(ui, ct, t("Belakang", "Back")).clicked() {
                        go_side = Some(1);
                    }
                });
            }
            if ticket.fields.iter().any(|f| f.on && f.kind == Kind::Foto) {
                if card_sec_button(ui, ct, t("Folder foto...", "Photo folder...")).clicked() {
                    pick_folder = true;
                }
                let name = ticket.folder.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let msg = if en { "images" } else { "gambar" };
                ui.label(egui::RichText::new(format!("{name}: {} {msg}", ticket.folder.len())).size(12.0).color(ct.note));
            }
            ui.separator();
            // daftar ringkas; setelan hanya untuk kolom yang dipilih
            self.ticket_sel = self.ticket_sel.min(ticket.fields.len().saturating_sub(1));
            egui::ScrollArea::vertical().id_salt("kolom_tiket").max_height(140.0).auto_shrink([false, true])
                .show(ui, |ui| {
                    for (i, (name, f)) in ticket.table.head.iter().zip(ticket.fields.iter_mut()).enumerate() {
                        ui.horizontal(|ui| {
                            card_checkbox(ui, ct, &mut f.on, "");
                            if ui.selectable_label(self.ticket_sel == i, name.as_str()).clicked() {
                                self.ticket_sel = i;
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let kind = match f.kind {
                                    Kind::Teks => t("Teks", "Text"),
                                    Kind::Barcode => "Barcode",
                                    Kind::Foto => t("Foto", "Photo"),
                                };
                                ui.label(egui::RichText::new(kind).size(12.0).color(ct.note));
                            });
                        });
                    }
                });
            ui.separator();

            let i = self.ticket_sel;
            let Some(f) = ticket.fields.get_mut(i) else { return };
            if !f.on {
                ui.label(egui::RichText::new(t("Kolom ini tidak dicetak. Centang untuk memakainya.",
                    "This column is not printed. Tick it to use it.")).size(12.0).color(ct.note));
            } else {
                let has_text = f.kind == Kind::Teks || (f.kind == Kind::Barcode && f.label);
                egui::Grid::new("setelan_tiket").num_columns(2).spacing(vec2(16.0, 10.0)).show(ui, |ui| {
                    ui.label(t("Jenis", "Type"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut f.kind, Kind::Teks, t("Teks", "Text"));
                        ui.selectable_value(&mut f.kind, Kind::Barcode, "Barcode");
                        ui.selectable_value(&mut f.kind, Kind::Foto, t("Foto", "Photo"));
                    });
                    ui.end_row();

                    // tetap muncul di desain 1 halaman kalau susunan yang dimuat memakai sisi belakang
                    if two_sides || f.back {
                        ui.label(t("Sisi", "Side"));
                        ui.horizontal(|ui| {
                            for (back, name) in [(false, t("Depan", "Front")), (true, t("Belakang", "Back"))] {
                                if ui.selectable_value(&mut f.back, back, name).changed() && two_sides {
                                    go_side = Some(usize::from(back));
                                }
                            }
                        });
                        ui.end_row();
                    }

                    ui.label(t("Posisi", "Position"));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut f.x).speed(0.1).prefix("X ").suffix(" mm"));
                        ui.add(egui::DragValue::new(&mut f.y).speed(0.1).prefix("Y ").suffix(" mm"));
                    });
                    ui.end_row();

                    if f.kind == Kind::Barcode {
                        ui.label(t("Tipe", "Symbology"));
                        let current = barcode::ALL.iter().find(|c| c.0 == f.code).map_or("", |c| c.1);
                        egui::ComboBox::from_id_salt(("tipe_barcode", i)).selected_text(current).width(140.0)
                            .show_ui(ui, |ui| {
                                for (code, name, _) in barcode::ALL {
                                    if ui.selectable_label(f.code == code, name).clicked() && f.code != code {
                                        f.code = code;
                                        if code == Symbology::Qr {
                                            (f.w, f.label) = (f.w.min(20.0), false);
                                        }
                                    }
                                }
                            });
                        ui.end_row();
                    }

                    if f.is_qr() {
                        ui.label(t("Ukuran", "Size"));
                        ui.add(egui::DragValue::new(&mut f.w).speed(0.2).range(5.0..=200.0)
                            .prefix(t("Sisi ", "Side ")).suffix(" mm"));
                        ui.end_row();
                    } else if f.kind != Kind::Teks {
                        ui.label(t("Ukuran", "Size"));
                        ui.horizontal(|ui| {
                            let (w, h) = (f.w, f.h);
                            let wide = ui.add(egui::DragValue::new(&mut f.w).speed(0.2).range(5.0..=300.0)
                                .prefix(t("L ", "W ")).suffix(" mm")).changed();
                            let tall = ui.add(egui::DragValue::new(&mut f.h).speed(0.2).range(3.0..=200.0)
                                .prefix(t("T ", "H ")).suffix(" mm")).changed();
                            if f.lock && wide {
                                f.h = h * f.w / w;
                            } else if f.lock && tall {
                                f.w = w * f.h / h;
                            }
                        });
                        ui.end_row();
                    }

                    if f.kind == Kind::Foto {
                        ui.label(t("Isi kotak", "Fill box"));
                        ui.horizontal(|ui| {
                            for (fit, name, hint) in [
                                (Fit::Muat, t("Muat utuh", "Fit"), t("Seluruh foto, tidak gepeng", "Whole photo, keeps shape")),
                                (Fit::Tarik, t("Tarik", "Stretch"), t("Ikut kotak, bisa gepeng", "Follows the box, may distort")),
                                (Fit::Potong, t("Penuhi", "Fill"), t("Penuh, tepinya terpotong", "Fills the box, edges are cut")),
                            ] {
                                ui.selectable_value(&mut f.fit, fit, name).on_hover_text(hint);
                            }
                        });
                        ui.end_row();
                        if f.fit == Fit::Potong {
                            for (label, value) in [
                                (t("Geser ↔", "Pan ↔"), &mut f.pos.0),
                                (t("Geser ↕", "Pan ↕"), &mut f.pos.1),
                            ] {
                                ui.label(label);
                                let mut percent = *value * 100.0;
                                let slider = egui::Slider::new(&mut percent, 0.0..=100.0).suffix("%").fixed_decimals(0);
                                if ui.add(slider).on_hover_text(t("Bisa juga Ctrl+drag di kotaknya", "Or Ctrl+drag inside the box")).changed() {
                                    *value = percent / 100.0;
                                }
                                ui.end_row();
                            }
                        }
                    }

                    if !f.is_qr() {
                        ui.label("");
                        card_checkbox(ui, ct, &mut f.lock, t("Proporsional", "Keep ratio"));
                        ui.end_row();
                    }

                    if f.kind == Kind::Barcode {
                        ui.label("");
                        card_checkbox(ui, ct, &mut f.label, t("Tulis isi di bawah", "Print value below"));
                        ui.end_row();
                    }

                    if has_text {
                        ui.label(t("Huruf", "Font size"));
                        ui.add(egui::DragValue::new(&mut f.size).speed(0.2).range(3.0..=200.0).suffix(" pt"));
                        ui.end_row();

                        ui.label("Font");
                        let current = f.custom.as_ref().map_or(engine::FONTS[f.font], |c| c.name.as_str()).to_string();
                        egui::ComboBox::from_id_salt(("font_tiket", i)).selected_text(current).width(190.0)
                            .show_ui(ui, |ui| {
                                for (n, font) in engine::FONTS.iter().enumerate() {
                                    if ui.selectable_label(f.custom.is_none() && f.font == n, *font).clicked() {
                                        (f.font, f.custom) = (n, None);
                                    }
                                }
                                if ui.selectable_label(false, t("Font sistem...", "System fonts...")).clicked() {
                                    self.font_pick = Some(i);
                                    self.font_query.clear();
                                }
                            });
                        ui.end_row();
                    }

                    if f.kind == Kind::Teks {
                        ui.label(t("Batasi lebar", "Limit width"));
                        ui.horizontal(|ui| {
                            let mut limited = f.max_w > 0.0;
                            if card_checkbox(ui, ct, &mut limited, "").changed() {
                                f.max_w = if limited { 40.0 } else { 0.0 };
                            }
                            if f.max_w > 0.0 {
                                ui.add(egui::DragValue::new(&mut f.max_w).speed(0.2).range(5.0..=300.0).suffix(" mm"));
                            }
                        });
                        ui.end_row();
                        if f.max_w > 0.0 {
                            ui.label(t("Kepanjangan", "If too long"));
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut f.over, Over::Kecil, t("Kecilkan", "Shrink"));
                                ui.selectable_value(&mut f.over, Over::Gepeng, t("Gepengkan", "Condense"));
                                ui.selectable_value(&mut f.over, Over::Baris, t("Turun baris", "Wrap"));
                            });
                            ui.end_row();
                            if f.over == Over::Baris {
                                ui.label(t("Maks. baris", "Max lines"));
                                ui.add(egui::DragValue::new(&mut f.max_lines).speed(0.05).range(1..=6));
                                ui.end_row();
                            }
                            ui.label(t("Huruf minimal", "Smallest size"));
                            ui.add(egui::DragValue::new(&mut f.min_size).speed(0.1).range(3.0..=200.0).suffix(" pt"));
                            ui.end_row();
                        }
                    }

                    if f.kind == Kind::Teks && !f.lock {
                        ui.label(t("Lebar huruf", "Letter width"));
                        let mut percent = f.stretch * 100.0;
                        if ui.add(egui::DragValue::new(&mut percent).range(20.0..=500.0).suffix("%")).changed() {
                            f.stretch = percent / 100.0;
                        }
                        ui.end_row();
                    }

                    ui.label(t("Rata", "Align"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut f.rata, Rata::Kiri, t("Kiri", "Left"));
                        ui.selectable_value(&mut f.rata, Rata::Tengah, t("Tengah", "Center"));
                        ui.selectable_value(&mut f.rata, Rata::Kanan, t("Kanan", "Right"));
                    });
                    ui.end_row();
                });

                if has_text && f.custom.as_ref().is_some_and(|c| !c.embed) {
                    ui.label(egui::RichText::new(t("Font ini tidak boleh ditanam; di komputer lain bisa diganti.",
                        "This font cannot be embedded; other computers may substitute it.")).size(12.0).color(ct.ac));
                }
                if has_text && self.font_pick == Some(i) {
                    let list = self.font_list.get_or_insert_with(fonts::list);
                    let mut close = false;
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.font_query)
                            .desired_width(ui.available_width() - 40.0)
                            .hint_text(t("Cari font...", "Search fonts...")));
                        close = ui.button("✖").clicked();
                    });
                    let query = self.font_query.to_lowercase();
                    let found: Vec<&fonts::Entry> = list.iter().filter(|e| e.name.to_lowercase().contains(&query)).collect();
                    ui.scope(|ui| {
                        // baris dirapatkan supaya banyak font kelihatan
                        ui.spacing_mut().button_padding = vec2(6.0, 2.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.spacing_mut().interact_size.y = 22.0;
                        egui::ScrollArea::vertical().id_salt(("daftar_font", i)).max_height(220.0)
                            .auto_shrink([false, true])
                            .show_rows(ui, 22.0, found.len(), |ui, range| {
                                for entry in &found[range] {
                                    if ui.selectable_label(false, entry.name.as_str()).clicked() {
                                        match fonts::load(entry) {
                                            Ok(font) => f.custom = Some(Arc::new(font)),
                                            Err(e) => self.alert = Some(e.to_string()),
                                        }
                                        close = true;
                                    }
                                }
                            });
                    });
                    if close {
                        self.font_pick = None;
                    }
                }
            }
            let (bad, thin) = ticket.check();
            if !bad.is_empty() {
                let msg = if en { "Rows that cannot be barcoded" } else { "Baris yang tidak bisa dibarcode" };
                let list: Vec<String> = bad.iter().take(5).map(usize::to_string).collect();
                ui.label(egui::RichText::new(format!("{msg}: {} ({})", bad.len(), list.join(", "))).size(12.0).color(ct.ac));
            }
            let lost = ticket.missing();
            if !lost.is_empty() {
                let msg = if en { "Photos not found" } else { "Foto tidak ditemukan" };
                let list: Vec<String> = lost.iter().take(5).map(usize::to_string).collect();
                ui.label(egui::RichText::new(format!("{msg}: {} ({})", lost.len(), list.join(", "))).size(12.0).color(ct.ac));
            }
            let (small, over) = ticket.squeezed();
            for (rows, msg) in [
                (over, t("Teks tetap tidak muat di baris", "Text still does not fit in rows")),
                (small, t("Teks dikecilkan di baris", "Text shrunk in rows")),
            ] {
                if !rows.is_empty() {
                    let list: Vec<String> = rows.iter().take(5).map(usize::to_string).collect();
                    ui.label(egui::RichText::new(format!("{msg}: {} ({})", rows.len(), list.join(", "))).size(12.0).color(ct.ac));
                }
            }
            if thin.is_some_and(|m| m < 0.25) {
                ui.label(egui::RichText::new(t("Barcode terlalu rapat, besarkan.", "Barcode is too dense, make it bigger."))
                    .size(12.0).color(ct.ac));
            }
        });

        let status = self.status.clone();
        if self.ticket.is_some() {
            card_box(ui, ct, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                    if applied {
                        do_back = card_sec_button(ui, ct, t("Balik ke desain", "Back to design")).clicked();
                    } else {
                        do_use = go_button(ui, ct, t("Pakai untuk disusun", "Use for imposing"), false).clicked();
                    }
                    do_export = card_sec_button(ui, ct, "Export PDF...").clicked();
                });
                if !status.is_empty() {
                    ui.label(egui::RichText::new(status).size(12.0).color(ct.note));
                }
            });
        }

        if go_single {
            (self.neutral, self.manual_on, self.sheet, self.dirty) = (true, false, 0, true);
        }
        if let Some(side) = go_side {
            (self.neutral, self.manual_on, self.sheet, self.dirty) = (true, false, side, true);
        }
        if load {
            self.load_csv();
        }
        if save_cfg {
            self.save_merge_layout();
        }
        if load_cfg {
            self.load_merge_layout();
        }
        if pick_folder {
            if let (Some(dir), Some(ticket)) = (rfd::FileDialog::new().pick_folder(), self.ticket.as_mut()) {
                ticket.folder = Arc::new(Folder::scan(&dir));
            }
        }
        if do_back {
            self.load_file(source.clone());
            return;
        }
        let Some(ticket) = self.ticket.clone() else { return };
        if do_use {
            self.stamp_seq = self.stamp_seq.wrapping_add(1);
            let output = temp_dir().join(format!("data-merge-{}.pdf", self.stamp_seq));
            let result = std::fs::create_dir_all(temp_dir())
                .map_err(|e| e.to_string())
                .and_then(|_| {
                    engine::export(&source.to_string_lossy(), &output.to_string_lossy(), &ticket, None)
                        .map_err(|e| e.to_string())
                });
            match result {
                Ok(()) => {
                    self.load_file(output.clone());
                    if self.input.is_some() {
                        self.numbered_from = Some(source.clone());
                        self.numbered_tmp = Some(output);
                        self.applied_stick = None;
                        self.ticket_applied = true;
                    } else {
                        self.stale_pdfs.push(output);
                    }
                }
                Err(e) => self.status = e,
            }
        }
        if do_export {
            let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("data-merge.pdf");
            if let Some(output) = dialog.save_file() {
                if output == source || output == input || self.original_input() == Some(&output) {
                    self.status = self.t("Nama harus beda dengan file asal", "Use a different file name").into();
                } else {
                    let result = engine::export(&source.to_string_lossy(), &output.to_string_lossy(), &ticket, None)
                        .map_err(|e| e.to_string());
                    self.saved(&output, result);
                }
            }
        }
    }

    fn load_csv(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("CSV", &["csv", "txt"]).pick_file() else { return };
        let Some(&(w, h)) = self.page_sizes.first() else { return };
        let table = std::fs::read(&path).map_err(|e| e.to_string())
            .and_then(|d| engine::parse(&d).map_err(|e| e.to_string()));
        match table {
            Ok(table) => {
                let mut ticket = Ticket::new(table, (w / MM, h / MM), self.ticket.as_ref());
                // foto dicari di folder CSV dulu
                if let Some(found) = path.parent().map(Folder::scan) {
                    if found.len() > 0 || ticket.folder.len() == 0 {
                        ticket.folder = Arc::new(found);
                    }
                }
                self.ticket = Some(ticket);
                self.ticket_row = 0;
                self.status.clear();
            }
            Err(e) => self.alert = Some(e),
        }
    }

    fn save_merge_layout(&mut self) {
        let Some(&(w, h)) = self.page_sizes.first() else { return };
        let Some(ticket) = self.ticket.as_ref() else { return };
        let dialog = rfd::FileDialog::new().add_filter("Susunan Data merge", &["qimerge"]).set_file_name("susunan.qimerge");
        let Some(mut path) = dialog.save_file() else { return };
        path.set_extension("qimerge");
        match std::fs::write(&path, ticket.to_file((w / MM, h / MM))) {
            Ok(()) => self.status = if self.en { "Layout saved" } else { "Susunan disimpan" }.into(),
            Err(e) => {
                let msg = if self.en { "Could not save the layout." } else { "Susunan gagal disimpan." };
                self.alert = Some(format!("{msg}\n{}\n\n{e}", path.display()));
            }
        }
    }

    fn load_merge_layout(&mut self) {
        let Some(&(w, h)) = self.page_sizes.first() else { return };
        if self.ticket.is_none() {
            return;
        }
        let dialog = rfd::FileDialog::new().add_filter("Susunan Data merge", &["qimerge"]);
        let Some(path) = dialog.pick_file() else { return };
        let en = self.en;
        let list = &mut self.font_list;
        let Some(ticket) = self.ticket.as_mut() else { return };
        // daftar font sistem baru dibaca kalau susunannya memakai font sistem
        let find = |name: &str| {
            let entry = list.get_or_insert_with(fonts::list).iter().find(|e| e.name == name)?;
            fonts::load(entry).ok().map(Arc::new)
        };
        let result = std::fs::read_to_string(&path).map_err(|e| e.to_string())
            .and_then(|text| ticket.apply_file(&text, (w / MM, h / MM), find).map_err(|e| e.to_string()));
        let got = match result {
            Ok(got) => got,
            Err(e) => {
                let msg = if en { "Could not load the layout." } else { "Susunan gagal dimuat." };
                self.alert = Some(format!("{msg}\n\n{e}"));
                return;
            }
        };
        self.font_pick = None;
        self.status = if en { "Layout loaded" } else { "Susunan dimuat" }.into();
        let mut notes = Vec::new();
        let mut note = |id: &str, english: &str, names: &[String]| {
            if !names.is_empty() {
                notes.push(format!("{}: {}", if en { english } else { id }, names.join(", ")));
            }
        };
        note("Kolom CSV yang tidak ada di susunan (tidak diubah)", "CSV columns not in the layout (unchanged)", &got.untouched);
        note("Kolom susunan yang tidak ada di CSV", "Layout columns not in the CSV", &got.unused);
        note("Font tidak ditemukan, diganti Helvetica", "Fonts not found, replaced with Helvetica", &got.fonts);
        if let Some((sw, sh)) = got.size {
            let msg = if en { "Design size differs, check the positions" } else { "Ukuran desain beda, cek posisinya" };
            notes.push(format!("{msg}: {sw:.1} x {sh:.1} mm → {:.1} x {:.1} mm", w / MM, h / MM));
        }
        if !notes.is_empty() {
            self.alert = Some(notes.join("\n\n"));
        }
    }

    /// Kotak field di atas preview satu halaman; ditarik untuk memindah
    pub(super) fn ticket_overlay(&mut self, ui: &mut egui::Ui, index: usize, area: Rect, k: f32) {
        if !self.neutral || index > 1 || self.live_ticket.is_none() {
            return;
        }
        // halaman 1 = depan, halaman 2 = belakang
        let Some(&(w, h)) = self.page_sizes.get(index) else { return };
        // letak desain di lembar preview, hitungannya sama dengan Sheet::place
        let o = self.single_opts();
        let (pad, b) = (crate::single_pad(o) * MM, o.bleed * MM);
        let (tw, th) = crate::single_trim(w, h, o);
        let grow = o.make_bleed && !o.mirror && b > 0.0;
        let (sw, sh) = crate::trim_from_pt(w, h, o);
        let (mut sx, mut sy) = if grow { ((tw + 2.0 * b) / w, (th + 2.0 * b) / h) } else { (tw / sw, th / sh) };
        if !o.stretch {
            let s = if grow { sx.max(sy) } else { sx.min(sy) };
            (sx, sy) = (s, s);
        }
        let dx = pad + (tw - w * sx) / 2.0 + o.shift_x * MM;
        let dy = pad + (th - h * sy) / 2.0 + o.shift_y * MM;
        let px = k / MM; // piksel per pt lembar
        let (left, top) = (area.left() + dx * px, area.bottom() - (dy + h * sy) * px);
        let row = self.ticket_row;
        let accent = rgb(THEMES[self.theme].5);
        let Some(ticket) = self.ticket.as_mut() else { return };
        // piksel layar per mm desain
        let (ux, uy) = (MM * sx * px, MM * sy * px);
        for i in 0..ticket.fields.len() {
            if !ticket.fields[i].on || ticket.fields[i].back != (index == 1) {
                continue;
            }
            let [bx, by, bw, bh] = ticket.bounds(row, i);
            let rect = Rect::from_min_size(pos2(left + bx * ux, top + by * uy), vec2(bw * ux, bh * uy));
            let body = ui.interact(rect, egui::Id::new(("field_tiket", i)), egui::Sense::click_and_drag());
            // teks cuma pojok kanan bawah, QR empat pojok, barcode dan foto empat sisi + empat pojok
            let f = &ticket.fields[i];
            let spots: &[(i8, i8)] = if f.kind == Kind::Teks && f.max_w > 0.0 {
                &[(-1, 0), (1, 0)]
            } else if f.kind == Kind::Teks {
                &[(1, 1)]
            } else if f.is_qr() {
                &[(-1, -1), (1, -1), (-1, 1), (1, 1)]
            } else {
                &[(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)]
            };
            // pegangan dibuat belakangan supaya menang di tepi
            let handles: Vec<_> = spots.iter().map(|&(hx, hy)| {
                let at = rect.center() + vec2(f32::from(hx) * rect.width() / 2.0, f32::from(hy) * rect.height() / 2.0);
                let area = Rect::from_center_size(at, vec2(9.0, 9.0));
                let id = egui::Id::new(("ukuran_tiket", i, hx, hy));
                (area, (hx, hy), ui.interact(area, id, egui::Sense::drag()))
            }).collect();
            let text = ticket.value(row, i);
            let dragged = handles.iter().find(|h| h.2.dragged()).map(|h| (h.1, h.2.drag_delta()));
            let hovered = handles.iter().find(|h| h.2.hovered()).map(|h| h.1);
            if body.clicked() || body.dragged() || dragged.is_some() {
                self.ticket_sel = i;
            }
            let thick = if self.ticket_sel == i { 2.0_f32 } else { 1.0 };
            let f = &mut ticket.fields[i];
            let cursor = |side: (i8, i8)| match side {
                (0, _) => egui::CursorIcon::ResizeVertical,
                (_, 0) => egui::CursorIcon::ResizeHorizontal,
                (x, y) if x == y => egui::CursorIcon::ResizeNwSe,
                _ => egui::CursorIcon::ResizeNeSw,
            };
            let panning = f.kind == Kind::Foto && f.fit == Fit::Potong && ui.input(|input| input.modifiers.command);
            if let Some((side, d)) = dragged {
                if f.kind == Kind::Teks && f.max_w > 0.0 {
                    // sisi seberang kotak teks diam
                    let left = f.x - f.max_w * f.rata.part();
                    let wide = (f.max_w + f32::from(side.0) * d.x / ux).clamp(5.0, 300.0);
                    let left = if side.0 < 0 { left + f.max_w - wide } else { left };
                    (f.x, f.max_w) = (left + wide * f.rata.part(), wide);
                } else if f.kind == Kind::Teks {
                    resize(f, (bw, bh), (d.x / ux, d.y / uy));
                } else {
                    resize_box(f, side, (d.x / ux, d.y / uy));
                }
                ui.ctx().set_cursor_icon(cursor(side));
            } else if body.dragged() && panning {
                // foto ikut gerakan mouse: digeser ke bawah berarti bagian atasnya yang terlihat
                let d = body.drag_delta();
                f.pos.0 = (f.pos.0 - d.x / ux / f.w).clamp(0.0, 1.0);
                f.pos.1 = (f.pos.1 - d.y / uy / f.h).clamp(0.0, 1.0);
                ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
            } else if body.dragged() {
                let d = body.drag_delta();
                f.x = (f.x + d.x / ux).clamp(0.0, w / MM);
                f.y = (f.y + d.y / uy).clamp(0.0, h / MM);
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if f.kind == Kind::Teks && f.max_w <= 0.0 {
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, &text,
                        FontId::proportional(rect.height() * 0.9), accent);
                }
            } else if let Some(side) = hovered {
                ui.ctx().set_cursor_icon(cursor(side));
            } else if body.hovered() {
                ui.ctx().set_cursor_icon(if panning { egui::CursorIcon::Move } else { egui::CursorIcon::Grab });
            }
            ui.painter().rect_stroke(rect, 2.0, Stroke::new(thick, accent));
            for (area, ..) in &handles {
                ui.painter().rect_filled(area.shrink(1.0), 1.0, accent);
            }
        }
    }
}

/// Tarik sisi / pojok kotak barcode atau foto sejauh (dx, dy) mm; sisi seberangnya diam.
/// `side`: -1 kiri/atas, 1 kanan/bawah, 0 arah itu tidak ikut berubah.
fn resize_box(f: &mut Field, (hx, hy): (i8, i8), (dx, dy): (f32, f32)) {
    let (dx, dy) = (dx * f32::from(hx), dy * f32::from(hy));
    let old_h = if f.is_qr() { f.w } else { f.h };
    let left = f.x - f.w * f.rata.part();
    // pojok yang terkunci (dan QR): gerakan mouse diproyeksikan ke diagonal kotak
    let k = 1.0 + (dx * f.w + dy * old_h) / (f.w * f.w + old_h * old_h).max(0.01);
    let (w, h) = if f.is_qr() {
        let side = (f.w * k).clamp(5.0, 200.0);
        (side, side)
    } else if f.lock && hx != 0 && hy != 0 {
        ((f.w * k).clamp(5.0, 300.0), (f.h * k).clamp(3.0, 200.0))
    } else {
        ((f.w + dx).clamp(5.0, 300.0), (f.h + dy).clamp(3.0, 200.0))
    };
    let left = if hx < 0 { left + f.w - w } else { left };
    f.x = left + w * f.rata.part();
    // y = tepi bawah, jadi hanya bergeser kalau yang ditarik sisi bawah
    if hy > 0 {
        f.y += h - old_h;
    }
    f.w = w;
    if !f.is_qr() {
        f.h = h;
    }
}

/// Tarik pojok kanan bawah teks sejauh (dx, dy) mm; pojok kiri atas tetap di tempat
fn resize(f: &mut Field, (bw, bh): (f32, f32), (dx, dy): (f32, f32)) {
    // saat terkunci, gerakan mouse diproyeksikan ke diagonal kotak
    let k = 1.0 + (dx * bw + dy * bh) / (bw * bw + bh * bh).max(0.01);
    let tall = if f.lock { k } else { (bh + dy) / bh };
    let size = (f.size * tall).clamp(3.0, 200.0);
    let grow = size / f.size;
    let stretch = if f.lock {
        f.stretch
    } else {
        (f.stretch * (bw + dx) / bw / grow).clamp(0.2, 5.0)
    };
    let wide = bw * grow * stretch / f.stretch;
    f.x += (wide - bw) * f.rata.part();
    f.y += (size - f.size) / MM * 0.8;
    (f.size, f.stretch) = (size, stretch);
}
