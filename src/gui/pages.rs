//! Jendela Page tools

use super::*;
use crate::pages::{Op, Range};

#[derive(Clone, Copy)]
pub(super) enum PageAction {
    InsertFile, InsertBlank, Extract, Replace, Delete, Rotate(i64), Cut, Copy, Paste, Revert,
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

pub(super) struct PageTools {
    pub(super) open: bool,
    clip: Option<PathBuf>, // halaman hasil Cut/Copy
    pick: Option<Pick>,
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
        Self { pick: None, clip: None, open: false, tab: 0, scope: 0, from: 1, to: 1, parity: 0, copies: 2, collate: true, dest: 0, after: 1, angle: 0, seq: 0 }
    }
}

impl PageTools {
    pub(super) fn forget_pick(&mut self) {
        self.pick = None;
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
        ui.add_enabled(false, egui::Button::new(self.t("Crop halaman (nanti)", "Crop pages (soon)")));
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

fn pick_pages() -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter("PDF / gambar", &["pdf", "png", "jpg", "jpeg"]).pick_file()
}

fn ui_drag(value: &mut usize, min: usize, max: usize) -> egui::DragValue<'_> {
    egui::DragValue::new(value).update_while_editing(false).range(min..=max)
}
