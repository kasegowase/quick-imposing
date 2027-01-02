//! Menu Tools dan jendela: hitungan bahan, preset, pengaturan, tile

use super::*;

impl App {
    fn alert_window(&mut self, ctx: &egui::Context, ct: CardTheme) {
        let Some(message) = self.alert.clone() else { return };
        let title = self.t("Perhatian", "Notice");
        let pos = ctx.screen_rect().center() - vec2(190.0, 110.0);
        let (mut open, mut ok) = (true, false);
        tool_window(ctx, title, Some("jendela_gagal"), WinIcon::Tile, ct, &mut open, 380.0, pos, |ui| {
            card_box(ui, ct, |ui| {
                ui.label(egui::RichText::new(message).size(12.0).color(ct.tx));
            });
            ok = go_button(ui, ct, "OK", true).clicked();
        });
        if ok || !open {
            self.alert = None;
        }
    }

    pub(super) fn tool_windows(&mut self, ctx: &egui::Context) {
        // jendela alat mengambang di atas tampilan utama
        let ct = CardTheme::from_index(self.theme);
        self.alert_window(ctx, ct);
        self.pick_window(ctx, ct);
        self.crop_window(ctx, ct);
        let sr = ctx.screen_rect();
        let est_pos = pos2(360.0_f32.min((sr.right() - 350.0).max(12.0)), 140.0);
        let tile_pos = pos2(380.0_f32.min((sr.right() - 350.0).max(12.0)), 160.0);
        let corner_preset = pos2((sr.right() - 350.0).max(12.0), 70.0);
        let corner_settings = pos2((sr.right() - 400.0).max(12.0), 70.0);
        let mut open = self.tools;
        let est_title = if self.en { "Paper estimate" } else { "Hitungan bahan" };
        tool_window(ctx, est_title, Some("jendela_bahan"), WinIcon::Estimate, ct, &mut open, 290.0, est_pos, |ui| {
            self.estimate(ui, ct);
        });
        self.tools = open;
        let num_w = 390.0_f32;
        let num_pos = pos2(340.0_f32.min((sr.right() - num_w - 20.0).max(12.0)), 90.0);
        let mut open = self.number_open;
        let num_title = if self.en { "Text & numbers" } else { "Nomor & teks" };
        tool_window(ctx, num_title, Some("jendela_nomor"), WinIcon::Number, ct, &mut open, num_w, num_pos, |ui| {
            self.number_window(ui, ct);
        });
        self.number_open = open;
        let mut open = self.data_open;
        tool_window(ctx, "Data merge", Some("jendela_data"), WinIcon::Data, ct, &mut open, num_w, num_pos, |ui| {
            self.ticket_tab(ui, ct);
        });
        self.data_open = open;
        let mut open = self.pt.open;
        tool_window(ctx, "Page tools", Some("jendela_halaman"), WinIcon::Pages, ct, &mut open, 310.0, pos2(340.0, 90.0), |ui| {
            self.pages_window(ui, ct);
        });
        self.pt.open = open;
        let mut open = self.preset_open;
        tool_window(ctx, "Preset", None, WinIcon::Preset, ct, &mut open, 290.0, corner_preset, |ui| {
            let changed = self.preset_menu(ui, ct);
            self.dirty |= changed;
        });
        self.preset_open = open;
        let mut open = self.settings_open;
        let set_title = if self.en { "Settings" } else { "Pengaturan" };
        tool_window(ctx, set_title, Some("jendela_pengaturan"), WinIcon::Settings, ct, &mut open, 330.0, corner_settings, |ui| {
            self.settings_menu(ui, ctx, ct);
        });
        self.settings_open = open;
        let mut open = self.tile_open;
        tool_window(ctx, "Tile poster", None, WinIcon::Tile, ct, &mut open, 290.0, tile_pos, |ui| {
            self.tile_window(ui, ct);
        });
        self.tile_open = open;
    }

    /// Menu Tools; true kalau setting berubah
    pub(super) fn tools_popup(&mut self, ctx: &egui::Context) {
        if !self.menu {
            return;
        }
        let anchor = self.menu_anchor;
        let width = 230.0;
        let frame = egui::Frame::popup(&ctx.style()).inner_margin(6.0).rounding(12.0);
        let area = egui::Area::new(egui::Id::new("tools_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(anchor.right() - width - 16.0, anchor.bottom() + 10.0))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    if menu_row(ui, WinIcon::Estimate, self.t("Hitungan bahan...", "Paper estimate..."), None) {
                        self.tools = true;
                        self.menu = false;
                    }
                    if menu_row(ui, WinIcon::Number, self.t("Nomor & teks...", "Text & numbers..."), None) {
                        self.number_open = true;
                        self.data_open = false;
                        self.menu = false;
                    }
                    if menu_row(ui, WinIcon::Data, "Data merge...", None) {
                        self.data_open = true;
                        self.number_open = false;
                        self.menu = false;
                    }
                    if menu_row(ui, WinIcon::Pages, "Page tools...", None) {
                        self.pt.open = true;
                        self.menu = false;
                    }
                    if menu_row(ui, WinIcon::Tile, "Tile poster...", None) {
                        self.tile_open = true;
                        self.menu = false;
                    }
                    if menu_row(ui, WinIcon::Preset, "Preset", None) {
                        self.preset_open = true;
                        self.menu = false;
                    }
                    if menu_row(ui, WinIcon::Settings, self.t("Pengaturan", "Settings"), None) {
                        self.settings_open = true;
                        self.menu = false;
                    }
                    if self.updater.settings(ui, self.en, update_off()) {
                        self.menu = false;
                    }
                });
            });
        // ujung runcing yang menunjuk ke tombol Tools
        let rect = area.response.rect;
        let visuals = ctx.style().visuals.clone();
        let painter = ctx.layer_painter(area.response.layer_id);
        let tip = pos2(anchor.center().x, rect.top() - 8.0);
        let (left, right) = (pos2(tip.x - 9.0, rect.top() + 1.5), pos2(tip.x + 9.0, rect.top() + 1.5));
        painter.add(egui::Shape::convex_polygon(vec![tip, right, left], visuals.window_fill, Stroke::NONE));
        painter.line_segment([left, tip], visuals.window_stroke);
        painter.line_segment([tip, right], visuals.window_stroke);
        // klik di luar atau Esc menutup menu
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p) && !anchor.contains(p))
        });
        if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.menu = false;
        }
    }

    /// Alat: hitungan bahan
    pub(super) fn estimate(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        if self.neutral {
            let msg = self.t("Pilih mode dulu", "Choose a mode first");
            res_box(ui, ct, |ui| {
                ui.label(egui::RichText::new(msg).size(12.0).color(ct.tx));
            });
            return;
        }
        let repeat = self.kind == Kind::Repeat;
        let calc = self.sheet_plan().ok().map(|p| {
            let per = p.sheets[0].len();
            // dengan nomorator, jumlah lembar sudah ditentukan jumlah nomor
            let fixed = repeat && self.o.num_on;
            let qty = if fixed { 1 } else { self.qty };
            // cover "Penuhi lembar": satu lembar berisi beberapa eksemplar (2 mata per cover)
            let o = self.job();
            let filled = o.part == 2 && o.cover_fill && self.folded();
            let (per, by_piece) = if filled { (per / 2, true) } else { (per, repeat && !fixed) };
            let (exact, total, extra) = layout::stock(p.sheets.len(), self.two_sided(), per, qty, self.waste, by_piece);
            (exact, total, extra, p.w, p.h)
        });
        let note = self.t("Memakai susunan yang lagi aktif.", "Uses the current job setup.");
        let qty_label = if repeat { self.t("Pesanan per desain (pcs)", "Pieces per design") } else { self.t("Jumlah set / eksemplar", "Sets / copies") };
        let waste_label = self.t("Cadangan rusak", "Waste allowance");
        let exact_label = self.t("Lembar pas", "Exact sheets");
        let extra_label = self.t("Kelebihan", "Surplus");
        let prep_label = self.t("Siapkan", "Prepare");
        let sheets_label = self.t("lembar", "sheets");
        let no_fit = self.t("Susunan belum muat", "Layout does not fit");
        card_box(ui, ct, |ui| {
            ui.label(egui::RichText::new(note).size(12.0).color(ct.note));
            card_input_style(ui, ct);
            card_drag_row(ui, ct, qty_label, egui::DragValue::new(&mut self.qty).update_while_editing(false).range(1..=1_000_000));
            card_drag_row(ui, ct, waste_label, egui::DragValue::new(&mut self.waste).update_while_editing(false).range(0.0..=100.0).suffix(" %"));
            if let Some((exact, _, extra, _, _)) = calc {
                card_kv_row(ui, ct, exact_label, &exact.to_string());
                if extra > 0 {
                    card_kv_row(ui, ct, extra_label, &format!("{extra} pcs"));
                }
            }
        });
        res_box(ui, ct, |ui| {
            if let Some((_, total, _, pw, ph)) = calc {
                ui.label(egui::RichText::new(prep_label).size(12.0).color(ct.tx));
                ui.label(egui::RichText::new(total.to_string()).size(30.0).strong().color(ct.tx));
                ui.label(egui::RichText::new(format!("{sheets_label} · {pw:.0} × {ph:.0} mm")).size(12.5).color(ct.note));
            } else {
                ui.label(egui::RichText::new(no_fit).size(12.0).color(ct.tx));
            }
        });
    }

    /// Menu preset; true kalau setting berubah
    pub(super) fn preset_menu(&mut self, ui: &mut egui::Ui, ct: CardTheme) -> bool {
        let mut changed = false;
        let en = self.en;
        let t = |id: &'static str, english: &'static str| if en { english } else { id };
        let mut do_save = false;
        card_box(ui, ct, |ui| {
            card_h3(ui, ct, t("Simpan setelan sekarang", "Save current setup"));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                card_input_style(ui, ct);
                let save_label = t("Simpan", "Save");
                let save_w = (ui.painter().layout_no_wrap(save_label.to_string(), FontId::new(12.5, egui::TextStyle::Body.resolve(ui.style()).family), ct.on).size().x + 22.0).max(60.0);
                let edit_w = (ui.available_width() - save_w - 8.0).max(80.0);
                let margin_x = 10.0_f32;
                let edit_h = 28.0_f32;
                let font_h = ui.text_style_height(&egui::TextStyle::Body);
                let margin_y = ((edit_h - font_h) * 0.5).max(5.0);
                // desired_width egui = lebar teks dalam, kurangi margin kiri-kanan + 2px stroke
                let inner_w = (edit_w - margin_x * 2.0 - 2.0).max(40.0);
                let edit = egui::TextEdit::singleline(&mut self.preset_name)
                    .hint_text(t("Nama preset", "Preset name"))
                    .desired_width(inner_w)
                    .margin(egui::Margin::symmetric(margin_x, margin_y));
                let edit_resp = ui.add_sized([edit_w, edit_h], edit);
                paint_inset_top(ui.painter(), edit_resp.rect, 6.0, ct.light);
                if go_button(ui, ct, save_label, false).clicked() {
                    do_save = true;
                }
            });
        });
        if do_save {
            self.save_preset();
        }
        let presets = self.presets.clone();
        card_box(ui, ct, |ui| {
            card_h3(ui, ct, t("Tersimpan", "Saved"));
            if presets.is_empty() {
                ui.label(egui::RichText::new(t("Belum ada preset", "No presets yet")).size(12.0).color(ct.note));
            } else {
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for name in presets {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            // hapus perlu dua kali klik
                            let asking = self.confirm_delete.as_ref() == Some(&name);
                            let del_label = if asking { t("Hapus?", "Delete?") } else { "×" };
                            let del_w = if asking { 66.0 } else { 30.0 };
                            let name_w = (ui.available_width() - del_w - 6.0).max(80.0);
                            let (nrect, nresp) = ui.allocate_exact_size(vec2(name_w, 26.0), egui::Sense::click());
                            let nstroke = Stroke::new(1.0_f32, if nresp.hovered() { ct.ac } else { ct.ln });
                            let nfill = if nresp.hovered() { mix(ct.inp, ct.ac, 0.08) } else { ct.inp };
                            ui.painter().rect(nrect, 9.0, nfill, nstroke);
                            paint_star(ui.painter(), pos2(nrect.left() + 15.0, nrect.center().y), 5.6, 2.5, ct.ac);
                            let text_clip = Rect::from_min_max(pos2(nrect.left() + 26.0, nrect.top()), pos2(nrect.right() - 8.0, nrect.bottom()));
                            let clipped = ui.painter().with_clip_rect(text_clip);
                            let galley = clipped.layout_no_wrap(name.clone(), FontId::proportional(12.0), ct.tx);
                            clipped.galley(pos2(text_clip.left(), nrect.center().y - galley.size().y * 0.5), galley, ct.tx);
                            if nresp.on_hover_text(&name).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                changed |= self.load_preset(&name);
                            }
                            let (drect, dresp) = ui.allocate_exact_size(vec2(del_w, 26.0), egui::Sense::click());
                            let danger = rgb(0xd94848);
                            let (dfill, dstroke, dcol) = if asking {
                                (danger, Stroke::new(1.0_f32, danger), Color32::WHITE)
                            } else if dresp.hovered() {
                                (mix(ct.inp, danger, 0.14), Stroke::new(1.0_f32, danger), danger)
                            } else {
                                (ct.inp, Stroke::new(1.0_f32, ct.ln), ct.note)
                            };
                            ui.painter().rect(drect, 9.0, dfill, dstroke);
                            ui.painter().text(drect.center(), Align2::CENTER_CENTER, del_label, FontId::proportional(if asking { 12.0 } else { 15.0 }), dcol);
                            if dresp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                if asking {
                                    let _ = std::fs::remove_file(preset_dir().join(format!("{name}.preset")));
                                    self.presets = list_presets();
                                    self.confirm_delete = None;
                                } else {
                                    self.confirm_delete = Some(name.clone());
                                }
                            }
                        });
                    }
                });
            }
        });
        changed
    }

    /// Tema, bahasa, dan ukuran teks
    pub(super) fn settings_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, ct: CardTheme) {
        let before = (self.en, self.theme);
        let mut zoom = ctx.zoom_factor();
        let old_zoom = zoom;
        let en = self.en;
        let t = |id: &'static str, english: &'static str| if en { english } else { id };
        card_box(ui, ct, |ui| {
            ui.spacing_mut().item_spacing.y = 7.0;
            card_h3(ui, ct, t("Tema", "Theme"));
            ui.horizontal(|ui| {
                let gap = 6.0;
                ui.spacing_mut().item_spacing.x = gap;
                let each = ((ui.available_width() - gap * (THEMES.len() as f32 - 1.0)) / THEMES.len() as f32).max(40.0);
                for (i, theme) in THEMES.iter().enumerate() {
                    let name = tr(theme.0, en);
                    if theme_swatch(ui, ct, each, theme.1, theme.5, &name, self.theme == i) {
                        self.theme = i;
                    }
                }
            });
        });
        card_box(ui, ct, |ui| {
            ui.spacing_mut().item_spacing.y = 7.0;
            card_h3(ui, ct, t("Bahasa", "Language"));
            if let Some(i) = win_seg_idx(ui, ct, usize::from(self.en), &["Indonesia", "English"]) {
                self.en = i == 1;
            }
            card_h3(ui, ct, t("Ukuran teks", "Text size"));
            let zooms = [1.0_f32, 1.3, 1.5, 1.75];
            let cur_z = zooms.iter().position(|&z| (z - zoom).abs() < 0.02).unwrap_or(usize::MAX);
            if let Some(i) = win_seg_idx(ui, ct, cur_z, &["100%", "130%", "150%", "175%"]) {
                zoom = zooms[i];
            }
            card_h3(ui, ct, t("Satuan", "Units"));
            let unit_names: Vec<&str> = units::UNITS.iter().map(|(n, _, _)| *n).collect();
            let cur_u = units::get();
            if let Some(i) = win_seg_idx(ui, ct, cur_u, &unit_names) {
                units::set(i);
                let _ = std::fs::write(unit_file(), i.to_string());
            }
        });
        if zoom != old_zoom {
            ctx.set_zoom_factor(zoom);
        }
        if before != (self.en, self.theme) {
            self.save_config();
        }
    }

    /// Alat: pecah halaman besar ke beberapa lembar
    pub(super) fn tile_window(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        let t = crate::tile::Tile {
            paper: if self.o.width > 0.0 && self.o.height > 0.0 { (self.o.width, self.o.height) } else { (320.0, 450.0) },
            width: self.tile.0,
            overlap: self.tile.1,
            margin: self.tile.2,
        };
        let paper_label = self.t("Kertas", "Paper");
        let w_label = self.t("Lebar poster (0 = asli)", "Poster width (0 = original)");
        let ov_label = self.t("Sambungan", "Overlap");
        let open_first = self.t("Buka file dulu", "Open a file first");
        let per_page = self.t("lembar per halaman", "sheets per page");
        let diff_name = self.t("Nama harus beda dengan file asal", "Use a different file name");
        card_box(ui, ct, |ui| {
            card_kv_row(ui, ct, paper_label, &format!("{:.0} × {:.0} mm", t.paper.0, t.paper.1));
        });
        card_box(ui, ct, |ui| {
            card_input_style(ui, ct);
            card_drag_row(ui, ct, w_label, egui::DragValue::new(&mut self.tile.0).update_while_editing(false).range(0.0..=20000.0).unit());
            card_drag_row(ui, ct, ov_label, egui::DragValue::new(&mut self.tile.1).update_while_editing(false).range(0.0..=100.0).unit());
            card_drag_row(ui, ct, "Margin", egui::DragValue::new(&mut self.tile.2).update_while_editing(false).range(0.0..=50.0).unit());
        });
        let input = self.input.clone();
        let orig = self.original_input().cloned();
        let src = self.src;
        let status = self.status.clone();
        let mut written: Option<(PathBuf, Result<(), String>)> = None;
        let mut new_status = None;
        res_box(ui, ct, |ui| {
            let Some(input) = input else {
                ui.label(egui::RichText::new(open_first).size(12.0).color(ct.tx));
                return;
            };
            let w = if t.width > 0.0 { t.width } else { src.0 };
            let size = (w, w * src.1 / src.0.max(1.0));
            let (_, cols, rows) = crate::tile::grid(size, t);
            ui.label(egui::RichText::new(format!("{:.0} × {:.0} mm · {cols} × {rows}", size.0, size.1)).size(12.5).color(ct.note));
            ui.label(egui::RichText::new(format!("{}", cols * rows)).size(28.0).strong().color(ct.tx));
            ui.label(egui::RichText::new(per_page).size(12.5).color(ct.note));
            ui.add_space(6.0);
            if go_button(ui, ct, "Export PDF...", true).clicked() {
                let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("tile.pdf");
                if let Some(output) = dialog.save_file() {
                    if orig.as_ref() == Some(&output) || output == input {
                        new_status = Some(diff_name.into());
                    } else {
                        let result = crate::tile::export(&input.to_string_lossy(), &output.to_string_lossy(), t)
                            .map_err(|e| e.to_string());
                        written = Some((output, result));
                    }
                }
            }
            if !status.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(status).size(12.0).color(ct.note));
            }
        });
        if let Some(s) = new_status {
            self.status = s;
        }
        if let Some((output, result)) = written {
            self.saved(&output, result);
        }
    }
}
