//! Panel kiri: kartu Mode sampai Tanda potong

use super::*;

impl App {
    /// `true` = ada setelan yang berubah, preview harus disusun ulang
    pub(super) fn sidebar(&mut self, ctx: &egui::Context, compact: bool, opsi_w: f32, opsi_pad_x: f32) -> bool {
        let mut changed = false;
        egui::SidePanel::left("opsi").show_separator_line(false)
            .frame(egui::Frame::none().inner_margin(egui::Margin { left: opsi_pad_x, right: opsi_pad_x, top: 4.0, bottom: 0.0 })).exact_width(opsi_w).resizable(false).show(ctx, |ui| {
            let inside = ui.max_rect();
            egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                // baris "label + angka mm"
                let mm = |ui: &mut egui::Ui, label: &str, v: &mut f32, min: f32, max: f32| {
                    ui.label(label);
                    let drag = egui::DragValue::new(v).update_while_editing(false).range(min..=max).speed(0.1).max_decimals(2).unit();
                    let changed = ui.add(drag).changed();
                    ui.end_row();
                    changed
                };
                ui.add_space(4.0);
                card(ui, 1, "Mode", "mode", true, |ui| {
                    let modes = [
                        (Kind::Nup, "N-Up"),
                        (Kind::Repeat, "Step & Repeat"),
                        (Kind::Saddle, "Saddle Stitch"),
                        (Kind::Perfect, "Perfect Bound"),
                        (Kind::Stack, "Cut & Stack"),
                    ];
                    let current = if self.neutral { self.t("Pilih mode", "Choose a mode") } else if self.manual_on { "Manual" } else {
                        modes.iter().find(|(k, _)| *k == self.kind).map_or("N-Up", |(_, name)| *name)
                    };
                    egui::ComboBox::from_id_salt("mode_combo")
                        .selected_text(current)
                        .width((ui.available_width() - if compact { 6.0 } else { 8.0 }).max(40.0))
                        .show_ui(ui, |ui| {
                            let netral = self.t("Netral (tanpa susunan)", "None (single page)");
                            if ui.selectable_label(self.neutral, netral).clicked() && !self.neutral {
                                (self.neutral, self.manual_on, self.sheet) = (true, false, 0);
                                changed = true;
                            }
                            for (kind, name) in modes {
                                let selected = !self.neutral && !self.manual_on && self.kind == kind;
                                if ui.selectable_label(selected, name).clicked() && !selected {
                                    self.kind = kind;
                                    self.neutral = false;
                                    self.manual_on = false;
                                    self.sheet = 0;
                                    changed = true;
                                }
                            }
                            // susunan mode yang sedang aktif jadi titik awal
                            if ui.selectable_label(self.manual_on, "Manual").clicked() && !self.manual_on {
                                if self.neutral {
                                    (self.neutral, self.sheet) = (false, 0);
                                }
                                self.manual_on = true;
                                changed = true;
                            }
                        });
                    if self.manual_on {
                        changed |= self.manual_controls(ui);
                    }
                });
                let saddle = self.folded();
                card(ui, 2, self.t("Kertas & ukuran", "Paper & size"), "kertas", true, |ui| {
                    if !self.neutral {
                    let title = self.t("Kertas cetak", "Print sheet");
                    changed |= size_picker(ui, title, PAPERS, &mut self.o.width, &mut self.o.height, &mut self.custom_paper, (320.0, 450.0), self.en, "kertas", &mut self.sizes[0], &mut self.size_names[0]);
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    }
                    let title = self.t("Ukuran jadi", "Finished size");
                    changed |= size_picker(ui, title, ITEMS, &mut self.o.item_w, &mut self.o.item_h, &mut self.custom_item, (148.0, 210.0), self.en, "jadi", &mut self.sizes[1], &mut self.size_names[1]);
                    if !self.neutral {
                    ui.horizontal(|ui| {
                        ui.label(self.t("Jumlah halaman", "Page count"));
                        let drag = egui::DragValue::new(&mut self.pages).update_while_editing(false).range(1..=2000);
                        changed |= ui.add_enabled(self.input.is_none(), drag).changed();
                    });
                    if self.input.is_some() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(self.t("Dari hal.", "From page"));
                            changed |= ui.add(egui::DragValue::new(&mut self.o.from).update_while_editing(false).range(1..=self.file_pages)).changed();
                            ui.label(self.t("sampai", "to"));
                            changed |= ui.add(egui::DragValue::new(&mut self.o.to).update_while_editing(false).range(self.o.from..=self.file_pages)).changed();
                        });
                    }
                    }
                    let mut keep = !self.o.stretch;
                    let label = self.t("Proporsional", "Keep proportions");
                    if ui.checkbox(&mut keep, label).changed() {
                        self.o.stretch = !keep;
                        changed = true;
                    }
                });
                if !self.neutral {
                card(ui, 3, self.t("Susunan", "Layout"), "susunan", true, |ui| {
                    if saddle {
                        ui.label(self.t("Halaman per sisi", "Pages per side"));
                        changed |= seg(ui, &mut self.o.up, &[(0, "Auto"), (2, "2-Up"), (4, "4-Up"), (8, "8-Up")]);
                        if self.kind == Kind::Perfect {
                            ui.label(self.t("Halaman per katern (2-Up)", "Pages per section (2-Up)"));
                            changed |= seg(ui, &mut self.section, &[(8, "8"), (16, "16"), (32, "32")]);
                        }
                        ui.separator();
                        let (all, body, cover) = (self.t("Semua", "All"), self.t("Isi", "Body"), "Cover");
                        ui.label(self.t("Pisahkan cover", "Separate cover"));
                        if seg(ui, &mut self.o.part, &[(0, all), (1, body), (2, cover)]) {
                            self.sheet = 0;
                            changed = true;
                        }
                        if self.o.part != 0 {
                            let (two, one) = (self.t("Bolak-balik (2+2)", "Two-sided (2+2)"), self.t("Satu muka (1+1)", "One-sided (1+1)"));
                            changed |= seg(ui, &mut self.o.cover_single, &[(false, two), (true, one)]);
                        }
                        if self.o.part == 2 {
                            let label = self.t("Penuhi lembar", "Fill sheet");
                            let hint = self.t("Cover digandakan sebanyak yang muat", "Repeat the cover as many times as fits");
                            changed |= ui.checkbox(&mut self.o.cover_fill, label).on_hover_text(hint).changed();
                        }
                        if self.o.part == 2 && self.kind == Kind::Perfect {
                            ui.horizontal(|ui| {
                                ui.label(self.t("Tebal punggung", "Spine width"));
                                let drag = egui::DragValue::new(&mut self.spine).update_while_editing(false)
                                    .range(0.0..=100.0).speed(0.1).unit();
                                changed |= ui.add(drag).changed();
                            });
                        }
                        return;
                    }
                    let (one, two) = (self.t("1 muka", "One-sided"), self.t("Bolak-balik", "Two-sided"));
                    changed |= seg(ui, &mut self.o.duplex, &[(false, one), (true, two)]);
                    let label = self.t("Kolom/baris otomatis", "Auto columns/rows");
                    changed |= ui.checkbox(&mut self.auto_grid, label).changed();
                    if self.auto_grid {
                        if let Ok(p) = self.sheet_plan() {
                            let got = self.t("Dapat per lembar", "Per sheet");
                            ui.label(format!("{got}: {} × {} = {}", p.cols, p.rows, p.cols * p.rows));
                        }
                        return;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(self.t("Kolom", "Columns"));
                        changed |= ui.add(egui::DragValue::new(&mut self.cols).update_while_editing(false).range(1..=12)).changed();
                        ui.label(self.t("Baris", "Rows"));
                        changed |= ui.add(egui::DragValue::new(&mut self.rows).update_while_editing(false).range(1..=12)).changed();
                    });
                });
                }
                card(ui, 4, "Bleed", "bleed", false, |ui| {
                    egui::Grid::new("bleed_grid").num_columns(2).show(ui, |ui| {
                        changed |= mm(ui, "Bleed", &mut self.o.bleed, 0.0, 20.0);
                    });
                    let (file, grow) = (self.t("Dari file", "From file"), self.t("Perbesar", "Enlarge"));
                    let mut source = if self.o.mirror { 2 } else if self.o.make_bleed { 1 } else { 0 };
                    if seg(ui, &mut source, &[(0, file), (1, grow), (2, "Mirror")]) {
                        self.o.make_bleed = source == 1;
                        self.o.mirror = source == 2;
                        changed = true;
                    }
                    if self.o.mirror {
                        // tutup garis putih di tepi file; 1 px dihitung pada 300 dpi
                        ui.label(self.t("Potong tepi file", "Trim file edge"));
                        ui.horizontal(|ui| {
                            for (name, value) in [("0", 0.0), ("2 px", 0.17), ("4 px", 0.34)] {
                                if ui.selectable_label((self.o.edge - value).abs() < 0.001, name).clicked() {
                                    self.o.edge = value;
                                    changed = true;
                                }
                            }
                            let drag = egui::DragValue::new(&mut self.o.edge).update_while_editing(false)
                                .range(0.0..=2.0).speed(0.01).max_decimals(3).suffix(" mm");
                            changed |= ui.add(drag).changed();
                        });
                    }
                    if self.input.is_some() {
                        if ui.button(self.t("Deteksi bleed file", "Detect file bleed")).clicked() {
                            let item = (self.o.item_w, self.o.item_h);
                            let path = self.original_input().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                            match crate::detect_bleed(&path, item) {
                                Some(b) => {
                                    (self.o.bleed, self.o.make_bleed, self.o.mirror) = (b, false, false);
                                    self.bleed_status = format!("Bleed: {b} mm");
                                    changed = true;
                                }
                                None => {
                                    self.bleed_status = self.t("Tidak terbaca: pilih Ukuran jadi dulu",
                                        "Not found: choose a Finished size first").into();
                                }
                            }
                        }
                        if !self.bleed_status.is_empty() {
                            ui.label(&self.bleed_status);
                        }
                    }
                });
                if !self.neutral {
                card(ui, 5, self.t("Margin & jarak", "Margins & gaps"), "margin", false, |ui| {
                    ui.horizontal(|ui| {
                        egui::Grid::new("margin_grid").num_columns(2).show(ui, |ui| {
                            let names = [self.t("Margin atas", "Top margin"), self.t("Margin bawah", "Bottom margin"),
                                self.t("Margin kiri", "Left margin"), self.t("Margin kanan", "Right margin")];
                            for (i, label) in names.into_iter().enumerate() {
                                if mm(ui, label, &mut self.margins[i], 0.0, 50.0) {
                                    changed = true;
                                    if self.link {
                                        self.margins = [self.margins[i]; 4];
                                    }
                                }
                            }
                        });
                        ui.vertical(|ui| {
                            ui.add_space(if compact { 34.0 } else { 52.0 }); // kira-kira di tengah empat kolom
                            let icon = if self.link { "🔒" } else { "🔓" };
                            let hint = self.t("Samakan semua margin", "Link all margins");
                            if ui.selectable_label(self.link, icon).on_hover_text(hint).clicked() {
                                self.link = !self.link;
                                if self.link {
                                    self.margins = [self.margins[0]; 4];
                                    changed = true;
                                }
                            }
                        });
                    });
                    egui::Grid::new("gap_grid").num_columns(2).show(ui, |ui| {
                        if saddle {
                            let (spine, fold) = (self.t("Jarak punggung", "Spine gap"), self.t("Jarak antar lipatan", "Fold gap"));
                            changed |= mm(ui, spine, &mut self.saddle_gap, 0.0, 50.0);
                            changed |= mm(ui, fold, &mut self.o.fold_gap, 0.0, 30.0);
                        } else {
                            let label = self.t("Jarak antar item", "Item gap");
                            changed |= mm(ui, label, &mut self.gap, 0.0, 50.0);
                        }
                    });
                    ui.separator();
                    egui::Grid::new("koreksi_grid").num_columns(2).show(ui, |ui| {
                        if saddle {
                            let label = self.t("Creep per lembar", "Creep per sheet");
                            changed |= mm(ui, label, &mut self.o.creep, 0.0, 2.0);
                        }
                        let (sx, sy) = (self.t("Geser kanan", "Shift right"), self.t("Geser atas", "Shift up"));
                        changed |= mm(ui, sx, &mut self.o.shift_x, -50.0, 50.0);
                        changed |= mm(ui, sy, &mut self.o.shift_y, -50.0, 50.0);
                    });
                });
                }
                card(ui, 6, self.t("Tanda potong", "Crop marks"), "tanda", false, |ui| {
                    let label = self.t("Tampilkan", "Show");
                    let marks = if self.neutral { &mut self.neutral_marks } else { &mut self.o.marks };
                    changed |= ui.checkbox(marks, label).changed();
                    if !self.neutral {
                    let label = self.t("Tanda registrasi", "Registration marks");
                    changed |= ui.checkbox(&mut self.o.reg, label).changed();
                    changed |= ui.checkbox(&mut self.o.colorbar, "Color bar").changed();
                    let label = self.t("Nama file", "File name");
                    changed |= ui.checkbox(&mut self.o.info, label).changed();
                    }
                    egui::Grid::new("tanda_grid").num_columns(2).show(ui, |ui| {
                        let (len, off) = (self.t("Panjang", "Length"), self.t("Jarak", "Offset"));
                        changed |= mm(ui, len, &mut self.o.mark_len, 0.0, 30.0);
                        changed |= mm(ui, off, &mut self.o.mark_off, 0.0, 30.0);
                        ui.label(self.t("Tebal", "Weight"));
                        let drag = egui::DragValue::new(&mut self.o.mark_w).update_while_editing(false)
                            .range(0.1..=3.0).speed(0.01).max_decimals(2).suffix(" pt");
                        changed |= ui.add(drag).changed();
                        ui.end_row();
                    });
                });
            });

            // tepi kanan panel bisa digeser; klik dua kali kembali otomatis
            let edge = inside.right() + opsi_pad_x - 2.0;
            let grip = Rect::from_x_y_ranges(edge - 4.0..=edge + 2.0, inside.y_range());
            let response = ui.interact(grip, egui::Id::new("geser_panel_kiri"), egui::Sense::click_and_drag());
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                let color = ui.visuals().selection.bg_fill;
                ui.painter().vline(edge, inside.y_range(), Stroke::new(2.0_f32, color));
            }
            if response.dragged() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let wanted = pos.x - (inside.left() - opsi_pad_x);
                    // disimpan yang sudah dibatasi supaya geser balik langsung terasa
                    self.side_chosen = side_width(ui.ctx().screen_rect().width(), wanted.max(1.0));
                    ui.ctx().request_repaint();
                }
            }
            if response.double_clicked() {
                self.side_chosen = 0.0;
                let _ = std::fs::remove_file(side_file());
                ui.ctx().request_repaint();
            } else if response.drag_stopped() {
                let _ = std::fs::write(side_file(), self.side_chosen.to_string());
            }
        });
        changed
    }
}
