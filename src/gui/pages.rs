//! Jendela Page tools

use super::*;
use crate::pages::{Op, Range};

#[derive(Clone, Copy)]
pub(super) enum PageAction {
    InsertFile, InsertBlank, Extract, Replace, Delete, Rotate(i64), Crop, Cut, Copy, Paste, Revert,
}

struct Pick {
    path: PathBuf, // salinan PDF sumber di folder sementara
    name: String,
    count: usize,
    all: bool,
    text: String,
    remove: std::collections::BTreeSet<usize>,
    at: usize,
}

struct Crop {
    cut: [f32; 4], // atas, bawah, kiri, kanan (mm)
    same: bool,
    all: bool,
    selected: std::collections::BTreeSet<usize>,
}

pub(super) struct PageTools {
    pub(super) open: bool,
    clip: Option<PathBuf>, // halaman hasil Cut/Copy
    pick: Option<Pick>,
    crop: Option<Crop>,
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
        Self { crop: None, pick: None, clip: None, open: false, tab: 0, scope: 0, from: 1, to: 1, parity: 0, copies: 2, collate: true, dest: 0, after: 1, angle: 0, seq: 0 }
    }
}

impl PageTools {
    pub(super) fn forget_pick(&mut self) {
        self.pick = None;
        self.crop = None;
    }

    pub(super) fn can_paste(&self) -> bool {
        self.clip.is_some()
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
        // putar tidak menggeser nomor halaman, jadi editan Manual tetap
        self.pages_commit(matches!(op, Op::Rotate { .. }), |input, output| crate::pages::apply(input, output, op));
    }

    /// Menu klik kanan di filmstrip
    pub(super) fn page_menu(&self, ui: &mut egui::Ui, action: &mut Option<PageAction>) {
        let (_, bg, _, _, _, accent) = THEMES[self.theme];
        let colors = (rgb(accent), rgb(if self.theme == 0 { 0xffffff } else { bg }));
        highlight(ui, colors);
        let item = |ui: &mut egui::Ui, name: &str, keys: &str, value: PageAction, action: &mut Option<PageAction>| {
            if ui.add(egui::Button::new(name).shortcut_text(keys)).clicked() {
                *action = Some(value);
                ui.close_menu();
            }
        };
        ui.label(format!("{}: {}", self.t("Dipilih", "Selected"), self.sel.len()));
        ui.separator();
        ui.menu_button(self.t("Sisipkan halaman", "Insert pages"), |ui| {
            highlight(ui, colors);
            item(ui, self.t("Dari file...", "From file..."), "", PageAction::InsertFile, action);
            item(ui, self.t("Halaman kosong", "A blank page"), "", PageAction::InsertBlank, action);
        });
        item(ui, self.t("Ekstrak halaman...", "Extract pages..."), "", PageAction::Extract, action);
        item(ui, self.t("Ganti halaman...", "Replace pages..."), "", PageAction::Replace, action);
        item(ui, self.t("Hapus halaman", "Delete pages"), "", PageAction::Delete, action);
        ui.separator();
        item(ui, self.t("Crop halaman...", "Crop pages..."), "", PageAction::Crop, action);
        ui.menu_button(self.t("Putar halaman", "Rotate pages"), |ui| {
            highlight(ui, colors);
            for (name, degrees) in [("90° CW", 90), ("180°", 180), ("90° CCW", 270)] {
                item(ui, name, "", PageAction::Rotate(degrees), action);
            }
        });
        ui.separator();
        item(ui, "Cut", "Ctrl+X", PageAction::Cut, action);
        item(ui, "Copy", "Ctrl+C", PageAction::Copy, action);
        if self.pt.clip.is_some() {
            item(ui, "Paste", "Ctrl+V", PageAction::Paste, action);
        } else {
            ui.add_enabled(false, egui::Button::new("Paste").shortcut_text("Ctrl+V"));
        }
        if self.edited_from.is_some() {
            ui.separator();
            item(ui, self.t("Balik ke file asli", "Revert"), "", PageAction::Revert, action);
        }
    }

    pub(super) fn page_action(&mut self, ctx: &egui::Context, action: PageAction) {
        if self.input.is_none() {
            return;
        }
        let total = self.page_sizes.len();
        let mut selected = self.sel.clone();
        if selected.is_empty() {
            selected.insert(self.sheet.min(total.saturating_sub(1)));
        }
        let (Some(&first), Some(&last)) = (selected.first(), selected.last()) else { return };
        match action {
            PageAction::Delete => self.pages_selected(&selected, None),
            PageAction::Rotate(degrees) => self.pages_selected(&selected, Some(degrees)),
            PageAction::Revert => self.pages_revert(),
            PageAction::Crop => {
                if !selected.contains(&self.sheet) {
                    self.sheet = first;
                }
                self.pt.crop = Some(Crop { cut: [0.0; 4], same: true, all: false, selected });
            }
            PageAction::InsertFile => {
                if let Some(path) = pick_pages() {
                    self.pages_pick(Default::default(), last + 1, path);
                }
            }
            PageAction::Replace => {
                if let Some(path) = pick_pages() {
                    self.pages_pick(selected, first, path);
                }
            }
            PageAction::InsertBlank => {
                // seukuran halaman yang diklik
                let Some(&(w, h)) = self.page_sizes.get(last) else { return };
                let path = temp_dir().join("kosong.pdf");
                match std::fs::create_dir_all(temp_dir()).map_err(|e| e.to_string())
                    .and_then(|_| crate::pages::blank(&path.to_string_lossy(), w, h).map_err(|e| e.to_string()))
                {
                    Ok(()) => self.pages_splice(Default::default(), last + 1, path),
                    Err(e) => self.status = e,
                }
            }
            PageAction::Paste => {
                if let Some(path) = self.pt.clip.clone() {
                    self.pages_splice(Default::default(), last + 1, path);
                }
            }
            PageAction::Extract => {
                let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("ekstrak.pdf");
                if let Some(output) = dialog.save_file() {
                    if self.original_input() == Some(&output) || self.input.as_ref() == Some(&output) {
                        self.status = self.t("Nama harus beda dengan file asal", "Use a different file name").into();
                    } else {
                        let result = self.pages_write(&selected, &output);
                        self.saved(&output, result);
                    }
                }
            }
            PageAction::Copy | PageAction::Cut => {
                self.pt.seq += 1;
                let path = temp_dir().join(format!("salin-{}.pdf", self.pt.seq));
                if let Err(e) = self.pages_write(&selected, &path) {
                    self.status = e;
                    return;
                }
                self.pt.clip = Some(path);
                // isi clipboard sistem, supaya Ctrl+V diteruskan ke aplikasi
                ctx.output_mut(|o| o.copied_text = format!("{} halaman", selected.len()));
                if matches!(action, PageAction::Cut) {
                    self.pages_selected(&selected, None);
                } else {
                    self.status = format!("Copy: {} {}", selected.len(), self.t("halaman", "pages"));
                }
            }
        }
    }

    /// Simpan halaman yang dipilih saja ke `output`
    fn pages_write(&self, selected: &std::collections::BTreeSet<usize>, output: &std::path::Path) -> Result<(), String> {
        let Some(input) = &self.input else { return Ok(()) };
        std::fs::create_dir_all(temp_dir()).map_err(|e| e.to_string())?;
        let others = (0..self.page_sizes.len()).filter(|i| !selected.contains(i)).collect();
        crate::pages::apply_list(&input.to_string_lossy(), &output.to_string_lossy(), &others, None)
            .map(|_| ()).map_err(|e| e.to_string())
    }

    fn pages_selected(&mut self, selected: &std::collections::BTreeSet<usize>, degrees: Option<i64>) {
        self.pages_commit(degrees.is_some(), |input, output| {
            crate::pages::apply_list(input, output, selected, degrees)
        });
    }

    /// Bagian yang akan terbuang, digambar di atas preview selagi angkanya diisi
    pub(super) fn crop_overlay(&self, ui: &mut egui::Ui, p: &layout::Plan, index: usize, area: Rect) {
        let Some(crop) = &self.pt.crop else { return };
        if !self.neutral || !(crop.all || crop.selected.contains(&index)) || self.o.item_w > 0.0 {
            return;
        }
        let (Some(&(w, h)), Some(slot)) = (self.page_sizes.get(index), p.sheets[index].first()) else { return };
        let (w, h) = (w / crate::MM, h / crate::MM);
        // halaman utuh berada di tengah kotak potong pada ukuran aslinya
        let k = area.width() / p.w;
        let [x, y, tw, th] = slot.trim;
        let center = pos2(area.left() + (x + tw / 2.0) * k, area.bottom() - (y + th / 2.0) * k);
        let page = Rect::from_center_size(center, vec2(w, h) * k);
        let [t, b, l, r] = crop.cut;
        let keep = Rect::from_min_max(page.min + vec2(l, t) * k, page.max - vec2(r, b) * k);
        if !keep.is_positive() {
            return;
        }
        let shade = Color32::from_rgba_unmultiplied(220, 40, 40, 90);
        for part in [
            Rect::from_min_max(page.min, pos2(page.right(), keep.top())),
            Rect::from_min_max(pos2(page.left(), keep.bottom()), page.max),
            Rect::from_min_max(pos2(page.left(), keep.top()), pos2(keep.left(), keep.bottom())),
            Rect::from_min_max(pos2(keep.right(), keep.top()), pos2(page.right(), keep.bottom())),
        ] {
            ui.painter().rect_filled(part, 0.0, shade);
        }
        ui.painter().rect_stroke(keep, 0.0, Stroke::new(1.0_f32, Color32::RED));
    }

    pub(super) fn crop_window(&mut self, ctx: &egui::Context, ct: CardTheme) {
        let Some(mut crop) = self.pt.crop.take() else { return };
        let title = self.t("Crop halaman", "Crop pages");
        let pos = pos2(340.0, 100.0);
        let (mut open, mut ok) = (true, false);
        let size = self.page_sizes.get(self.sheet).map(|&(w, h)| (w / crate::MM, h / crate::MM));
        tool_window(ctx, title, Some("jendela_crop"), WinIcon::Tile, ct, &mut open, 330.0, pos, false, |ui| {
            card_box(ui, ct, |ui| {
                card_input_style(ui, ct);
                card_checkbox(ui, ct, &mut crop.same, self.t("Samakan semua sisi", "Same on all sides"));
                if crop.same {
                    let mut all = crop.cut[0];
                    card_drag_row(ui, ct, self.t("Potong", "Trim"), crop_drag(&mut all));
                    crop.cut = [all; 4];
                } else {
                    let names = [self.t("Atas", "Top"), self.t("Bawah", "Bottom"),
                        self.t("Kiri", "Left"), self.t("Kanan", "Right")];
                    for (name, value) in names.into_iter().zip(crop.cut.iter_mut()) {
                        card_drag_row(ui, ct, name, crop_drag(value));
                    }
                }
                let targets = [self.t("Yang dipilih", "Selected"), self.t("Semua halaman", "All pages")];
                if let Some(i) = win_seg_idx(ui, ct, usize::from(crop.all), &targets) {
                    crop.all = i == 1;
                }
                if let Some((w, h)) = size {
                    let [t, b, l, r] = crop.cut;
                    card_kv_row(ui, ct, self.t("Ukuran", "Size"),
                        &format!("{w:.1} × {h:.1}  »  {:.1} × {:.1} mm", w - l - r, h - t - b));
                }
                if self.o.item_w > 0.0 {
                    ui.label(egui::RichText::new(self.t("Garis potong tampil kalau Ukuran jadi ikut file.",
                        "The outline shows when Finished size follows the file.")).size(12.0).color(ct.note));
                }
            });
            ok = go_button(ui, ct, self.t("Potong", "Crop"), true).clicked();
        });
        if ok && crop.cut.iter().any(|&v| v > 0.0) {
            let selected = if crop.all { (0..self.page_sizes.len()).collect() } else { crop.selected.clone() };
            let cut = crop.cut.map(|v| v * crate::MM);
            self.pages_commit(true, |input, output| crate::pages::crop(input, output, &selected, cut));
            // gagal (misal terlalu besar) = jendela tetap terbuka
            if !self.status.starts_with("OK") {
                self.pt.crop = Some(crop);
            }
        } else if open {
            self.pt.crop = Some(crop);
            // garis di preview digambar lebih dulu, jadi perlu satu frame lagi
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// File lebih dari satu halaman: tanya dulu halaman mana yang diambil
    fn pages_pick(&mut self, remove: std::collections::BTreeSet<usize>, at: usize, source: PathBuf) {
        self.pt.seq += 1;
        let path = temp_dir().join(format!("sumber-{}.pdf", self.pt.seq));
        let opened = std::fs::create_dir_all(temp_dir()).map_err(|e| e.to_string()).and_then(|_| {
            let (mut doc, ids) = crate::open_doc(&source.to_string_lossy()).map_err(|e| e.to_string())?;
            doc.save(&path).map_err(|e| e.to_string())?;
            Ok(ids.len())
        });
        match opened {
            Ok(1) => self.pages_splice(remove, at, path),
            Ok(count) => {
                let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.pt.pick = Some(Pick { path, name, count, all: true, text: format!("1-{count}"), remove, at });
            }
            Err(e) => self.status = e,
        }
    }

    pub(super) fn pick_window(&mut self, ctx: &egui::Context, ct: CardTheme) {
        let Some(mut pick) = self.pt.pick.take() else { return };
        let title = self.t("Pilih halaman", "Choose pages");
        let pos = ctx.screen_rect().center() - vec2(170.0, 140.0);
        let (mut open, mut ok) = (true, false);
        let chosen = if pick.all {
            Some((0..pick.count).collect())
        } else {
            crate::pages::parse_list(&pick.text, pick.count)
        };
        tool_window(ctx, title, Some("jendela_pilih"), WinIcon::Tile, ct, &mut open, 340.0, pos, false, |ui| {
            card_box(ui, ct, |ui| {
                card_input_style(ui, ct);
                card_kv_row(ui, ct, &pick.name, &format!("{} {}", pick.count, self.t("halaman", "pages")));
                let kinds = [self.t("Semua", "All"), self.t("Sebagian", "Some")];
                if let Some(i) = win_seg_idx(ui, ct, usize::from(!pick.all), &kinds) {
                    pick.all = i == 0;
                }
                if !pick.all {
                    ui.add(egui::TextEdit::singleline(&mut pick.text).hint_text("1,3,5-8").desired_width(f32::INFINITY));
                    if chosen.is_none() {
                        ui.label(egui::RichText::new(self.t("Contoh: 1,3,5-8", "Example: 1,3,5-8"))
                            .size(12.0).color(ct.note));
                    }
                }
            });
            ok = go_button(ui, ct, self.t("Sisipkan", "Insert"), true).clicked();
        });
        match chosen {
            Some(chosen) if ok => {
                let chosen: std::collections::BTreeSet<usize> = chosen;
                let skip = (0..pick.count).filter(|i| !chosen.contains(i)).collect();
                let path = pick.path.to_string_lossy().into_owned();
                match crate::pages::apply_list(&path, &path, &skip, None) {
                    Ok(_) => self.pages_splice(pick.remove, pick.at, pick.path),
                    Err(e) => self.status = e.to_string(),
                }
            }
            _ if open => self.pt.pick = Some(pick),
            _ => {}
        }
    }

    fn pages_splice(&mut self, remove: std::collections::BTreeSet<usize>, at: usize, source: PathBuf) {
        self.pages_commit(false, |input, output| {
            let (other, _) = crate::open_doc(&source.to_string_lossy())?;
            crate::pages::splice(input, output, &remove, at, other)
        });
    }

    fn pages_commit(&mut self, keep_edits: bool, run: impl FnOnce(&str, &str) -> crate::Res<usize>) {
        let (Some(input), Some(original)) = (self.input.clone(), self.original_input().cloned()) else { return };
        self.pt.seq += 1;
        let output = temp_dir().join(format!("halaman-{}.pdf", self.pt.seq));
        let result = std::fs::create_dir_all(temp_dir())
            .map_err(|e| e.to_string())
            .and_then(|_| run(&input.to_string_lossy(), &output.to_string_lossy()).map_err(|e| e.to_string()));
        match result {
            Ok(total) => {
                if !keep_edits {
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
            if output == original || output == input {
                self.status = self.t("Nama harus beda dengan file asal", "Use a different file name").into();
            } else {
                let result = std::fs::copy(&input, &output).map(|_| ()).map_err(|e| e.to_string());
                self.saved(&output, result);
            }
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

fn highlight(ui: &mut egui::Ui, (fill, text): (Color32, Color32)) {
    let widgets = &mut ui.visuals_mut().widgets;
    for state in [&mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
        state.weak_bg_fill = fill;
        state.fg_stroke.color = text;
    }
}

fn crop_drag(value: &mut f32) -> egui::DragValue<'_> {
    egui::DragValue::new(value).update_while_editing(false).range(0.0..=1000.0).speed(0.1).suffix(" mm")
}

fn pick_pages() -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter("PDF / gambar", &["pdf", "png", "jpg", "jpeg"]).pick_file()
}

fn ui_drag(value: &mut usize, min: usize, max: usize) -> egui::DragValue<'_> {
    egui::DragValue::new(value).update_while_editing(false).range(min..=max)
}
