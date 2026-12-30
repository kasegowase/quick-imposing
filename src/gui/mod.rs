use crate::layout::{self, plan, Cfg, Kind};
use crate::{run, Mode, Opts, Res, MM};
use crate::stick::{self, Stick};
use crate::units::{self, Unit};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Stroke};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

mod theme;
mod draw;
mod widgets;
mod forms;
mod config;
mod render;
mod manual;
mod pages;

use theme::*;
use draw::*;
use widgets::*;
use forms::*;
use config::*;
use render::*;

const KINDS: [Kind; 5] = [Kind::Nup, Kind::Repeat, Kind::Saddle, Kind::Perfect, Kind::Stack];

struct App {
    logos: [std::sync::Arc<[u8]>; 5],
    version: u32,
    cache: HashMap<Key, Option<egui::TextureHandle>>, // None = gagal
    pending: Option<Key>,
    tx: Sender<(Key, Result<egui::ColorImage, String>)>,
    rx: Receiver<(Key, Result<egui::ColorImage, String>)>,
    input: Option<PathBuf>,
    src: (f32, f32),
    pages: usize,
    kind: Kind,
    film_open: bool, // filmstrip disembunyikan sampai tombol di tepi kanan diklik
    neutral: bool, // belum pilih mode: tampil satu halaman apa adanya
    manual_on: bool, // mode Manual menumpang di atas `kind`
    manual: crate::manual::ManualState,
    manual_per: usize, // mata per lembar saat diedit
    manual_pos: Option<egui::Pos2>, // jendela mata terbuka
    custom_paper: bool,
    custom_item: bool,
    cols: usize,
    rows: usize,
    auto_grid: bool,
    gap: f32,
    saddle_gap: f32,
    section: usize,
    numbers: bool,
    scroll: f32,
    zoom: f32,
    pzoom: f32,
    o: Opts,
    en: bool,
    theme: usize,
    bars: [f32; 2], // lebar baris tombol, untuk rata tengah
    status: String,
    dirty: bool,
    ready: bool,
    sheet: usize,
    margins: [f32; 4], // atas, bawah, kiri, kanan
    file_pages: usize,
    spine: f32,
    qty: usize,
    waste: f32,
    preset_name: String,
    presets: Vec<String>,
    confirm_delete: Option<String>,
    tools: bool,
    sizes: [Sizes; 2],
    size_names: [String; 2],
    updater: crate::update::Updater,
    tile_open: bool,
    tile: (f32, f32, f32),
    stick: Stick,
    number_open: bool,
    number_tab: usize,
    sheet_on: bool,
    sheet_stick: Stick,
    stamp_page: usize,
    stamp: Option<(PathBuf, Stick, usize, egui::TextureHandle)>,
    numbered_from: Option<PathBuf>, // file asli sebelum diberi nomor
    edited_from: Option<PathBuf>, // file asli sebelum diubah Page tools
    pt: pages::PageTools,
    thumb_width: f32,
    thumbs: HashMap<usize, Option<egui::TextureHandle>>,
    thumb_busy: bool,
    thumb_tx: Sender<(u32, usize, Result<egui::ColorImage, String>)>,
    thumb_rx: Receiver<(u32, usize, Result<egui::ColorImage, String>)>,
    menu: bool,
    preset_open: bool,
    settings_open: bool,
    menu_anchor: Rect,
    link: bool, // margin keempat sisi disamakan
    focus: Option<egui::Id>,
    both: bool, // tampilkan depan dan belakang sekaligus
    page_sizes: Vec<(f32, f32)>,
    bleed_status: String,
    gen_busy: bool,
    gen_tx: Sender<(u32, Result<PathBuf, String>)>,
    gen_rx: Receiver<(u32, Result<PathBuf, String>)>,
    ready_pdf: Option<PathBuf>,
    stale_pdfs: Vec<PathBuf>,
    numbered_tmp: Option<PathBuf>,
    stamp_seq: u32,
    stamp_busy: bool,
    stamp_key: Option<(u32, PathBuf, Stick, usize)>,
    stamp_tx: Sender<(u32, PathBuf, Stick, usize, Result<egui::ColorImage, String>)>,
    stamp_rx: Receiver<(u32, PathBuf, Stick, usize, Result<egui::ColorImage, String>)>,
    applied_theme: Option<usize>,
    footer_h: [f32; 2], // tinggi isi kartu export dan nav di footer gabungan
}

impl App {
    fn new() -> Self {
        let saved = std::fs::read_to_string(config()).unwrap_or_default();
        units::set(std::fs::read_to_string(unit_file()).ok().and_then(|u| u.trim().parse().ok()).unwrap_or(0));
        let (tx, rx) = channel();
        let (thumb_tx, thumb_rx) = channel();
        let (gen_tx, gen_rx) = channel();
        let (stamp_tx, stamp_rx) = channel();
        Self {
            version: 0, cache: HashMap::new(), pending: None, tx, rx,
            input: None, src: (148.0, 210.0), pages: 16, kind: Kind::Nup, film_open: false, neutral: true, manual_on: false, manual: Default::default(), manual_per: 0, manual_pos: None,
            custom_paper: true, custom_item: false, cols: 2, rows: 2, auto_grid: true, gap: 4.0,
            saddle_gap: 0.0, section: 16, numbers: false, scroll: 0.0, pzoom: 1.0,
            zoom: saved.split_whitespace().nth(2).and_then(|z| z.parse().ok()).unwrap_or(1.3),
            o: Opts { width: 480.0, height: 320.0, item_w: 0.0, item_h: 0.0, stretch: false,
                bleed: 0.0, make_bleed: false, margin: 8.0, marks: true, mirror: false, section: 0, num_on: false, num_start: 1, num_count: 100, num_digits: 4,
                num_x: 5.0, num_y: 5.0, num_size: 10.0, num_label: true, part: 0, cover_single: false, spine: 0.0, duplex: false, from: 1, to: 0, reg: false, colorbar: false, info: false, up: 0, margin_top: None, margin_bottom: None,
                margin_left: None, margin_right: None, fold_gap: 6.0, creep: 0.0, shift_x: 0.0, shift_y: 0.0, mark_len: 5.0, mark_off: 2.0, mark_w: 0.25 },
            en: saved.contains("en"), theme: saved.split_whitespace().nth(1).and_then(|t| t.parse().ok()).unwrap_or(1).min(4),
            bars: [0.0; 2],
            status: String::new(), dirty: false, ready: false, sheet: 0, both: true, logos: logos(), file_pages: 0, spine: 3.0, qty: 100, waste: 5.0, preset_name: String::new(), presets: list_presets(),
            confirm_delete: None, tools: false, sizes: [load_sizes("kertas"), load_sizes("jadi")], size_names: Default::default(), updater: crate::update::Updater::new(update_off()), tile_open: false, tile: (0.0, 10.0, 5.0), stick: Stick::default(), number_open: false, number_tab: 0, sheet_on: false,
            sheet_stick: Stick { anchor: 3, x: 3.0, y: 3.0, size: 8.0, digits: 2, ..Stick::default() },
            stamp_page: 1, stamp: None, numbered_from: None, edited_from: None, pt: Default::default(),
            thumb_width: std::fs::read_to_string(thumb_file()).ok().and_then(|w| w.trim().parse().ok()).unwrap_or(150.0),
            thumbs: HashMap::new(), thumb_busy: false, thumb_tx, thumb_rx, menu: false, preset_open: false, settings_open: false, menu_anchor: Rect::NOTHING, link: true, focus: None, margins: [0.0; 4],
            page_sizes: Vec::new(), bleed_status: String::new(), gen_busy: false, gen_tx, gen_rx,
            ready_pdf: None, stale_pdfs: Vec::new(), numbered_tmp: None,
            stamp_seq: 0, stamp_busy: false, stamp_key: None, stamp_tx, stamp_rx,
            applied_theme: None,
            footer_h: [49.0, 51.0],
        }
    }

    fn save_config(&self) {
        let lang = if self.en { "en" } else { "id" };
        let theme = self.theme;
        let _ = std::fs::write(config(), format!("{lang} {theme} {}", self.zoom));
    }

    /// Mode yang dilipat di tengah (2 halaman per sisi)
    /// Setting efektif: opsi cover hanya berlaku di mode jilid
    fn job(&self) -> Opts {
        let mut o = self.o;
        if !self.folded() {
            o.part = 0;
        } else {
            o.duplex = false;
        }
        o.spine = if self.kind == Kind::Perfect { self.spine } else { self.saddle_gap };
        o
    }

    /// Halaman yang dipakai (indeks asli di file)
    fn chosen(&self) -> Vec<usize> {
        let o = self.job();
        let list = layout::select(self.pages, o.from, o.to, o.part, o.cover_single);
        crate::numbered(list, self.cfg(), self.src, o)
    }

    /// Hasilnya bolak-balik?
    fn two_sided(&self) -> bool {
        if self.neutral {
            return false;
        }
        let o = self.job();
        if self.folded() { !(o.part == 2 && o.cover_single) } else { o.duplex }
    }

    /// Perbarui `src` dari ukuran halaman pertama sesuai setting bleed saat ini
    fn refresh_src(&mut self) {
        if let Some(&(w, h)) = self.page_sizes.first() {
            let (tw, th) = crate::trim_from_pt(w, h, self.o);
            self.src = (tw / MM, th / MM);
        }
    }

    fn reset_stamp(&mut self) {
        self.stamp = None;
        self.stamp_key = None;
        self.stamp_seq = self.stamp_seq.wrapping_add(1);
    }

    /// Buka file dari awal (rentang halaman direset, isi file dibaca ulang)
    fn load_file(&mut self, path: PathBuf) {
        if let Some(old) = self.numbered_tmp.take() {
            if old != path {
                self.stale_pdfs.push(old);
            } else {
                self.numbered_tmp = Some(old);
            }
        }
        self.input = None;
        self.numbered_from = None;
        self.page_sizes.clear();
        self.bleed_status.clear();
        self.reset_stamp();
        self.preview_reset();
        self.open(path);
    }

    /// Semua setting yang disimpan di preset
    fn fields(&mut self) -> (Vec<(&'static str, &mut f32)>, Vec<(&'static str, &mut usize)>, Vec<(&'static str, &mut bool)>) {
        let [top, bottom, left, right] = &mut self.margins;
        let o = &mut self.o;
        (
            vec![("width", &mut o.width), ("height", &mut o.height), ("item_w", &mut o.item_w),
                ("item_h", &mut o.item_h), ("bleed", &mut o.bleed), ("fold_gap", &mut o.fold_gap),
                ("creep", &mut o.creep), ("shift_x", &mut o.shift_x), ("shift_y", &mut o.shift_y),
                ("mark_len", &mut o.mark_len), ("mark_off", &mut o.mark_off), ("mark_w", &mut o.mark_w),
                ("gap", &mut self.gap), ("saddle_gap", &mut self.saddle_gap), ("spine", &mut self.spine),
                ("top", top), ("bottom", bottom), ("left", left), ("right", right)],
            vec![("part", &mut o.part), ("up", &mut o.up), ("cols", &mut self.cols),
                ("rows", &mut self.rows), ("section", &mut self.section)],
            vec![("stretch", &mut o.stretch), ("make_bleed", &mut o.make_bleed), ("mirror", &mut o.mirror),
                ("marks", &mut o.marks), ("reg", &mut o.reg), ("colorbar", &mut o.colorbar),
                ("info", &mut o.info), ("cover_single", &mut o.cover_single), ("duplex", &mut o.duplex),
                ("auto_grid", &mut self.auto_grid), ("link", &mut self.link),
                ("custom_paper", &mut self.custom_paper), ("custom_item", &mut self.custom_item)],
        )
    }

    fn save_preset(&mut self) {
        let name = self.preset_name.replace('/', "-").trim().trim_start_matches('.').to_string();
        if name.is_empty() {
            self.status = self.t("Isi nama preset dulu", "Enter a preset name").into();
            return;
        }
        let kind = KINDS.iter().position(|k| *k == self.kind).unwrap_or(0);
        let mut text = format!("kind {kind}\n");
        let (floats, ints, flags) = self.fields();
        for (key, v) in floats {
            text += &format!("{key} {v}\n");
        }
        for (key, v) in ints {
            text += &format!("{key} {v}\n");
        }
        for (key, v) in flags {
            text += &format!("{key} {v}\n");
        }
        let result = std::fs::create_dir_all(preset_dir())
            .and_then(|_| std::fs::write(preset_dir().join(format!("{name}.preset")), text));
        self.status = match result {
            Ok(()) => format!("{}: {name}", self.t("Tersimpan", "Saved")),
            Err(e) => e.to_string(),
        };
        self.presets = list_presets();
    }

    fn load_preset(&mut self, name: &str) -> bool {
        let Ok(text) = std::fs::read_to_string(preset_dir().join(format!("{name}.preset"))) else { return false };
        if let Some(kind) = value(&text, "kind").and_then(|v| v.parse::<usize>().ok()) {
            self.kind = KINDS[kind.min(4)];
            self.neutral = false;
        }
        let (floats, ints, flags) = self.fields();
        for (key, v) in floats {
            if let Some(new) = value(&text, key).and_then(|t| t.parse().ok()) {
                *v = new;
            }
        }
        for (key, v) in ints {
            if let Some(new) = value(&text, key).and_then(|t| t.parse().ok()) {
                *v = new;
            }
        }
        for (key, v) in flags {
            if let Some(new) = value(&text, key).and_then(|t| t.parse().ok()) {
                *v = new;
            }
        }
        self.preset_name = name.to_string();
        self.sheet = 0;
        true
    }

    /// Alat: hitungan bahan
    fn estimate(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
        if self.neutral {
            let msg = self.t("Pilih mode dulu", "Choose a mode first");
            res_box(ui, ct, |ui| {
                ui.label(egui::RichText::new(msg).size(13.5).color(ct.tx));
            });
            return;
        }
        let repeat = self.kind == Kind::Repeat;
        let calc = self.sheet_plan().ok().map(|p| {
            let per = p.sheets[0].len();
            // dengan nomorator, jumlah lembar sudah ditentukan jumlah nomor
            let fixed = repeat && self.o.num_on;
            let qty = if fixed { 1 } else { self.qty };
            let (exact, total, extra) = layout::stock(p.sheets.len(), self.two_sided(), per, qty, self.waste, repeat && !fixed);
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
                ui.label(egui::RichText::new(prep_label).size(13.0).color(ct.tx));
                ui.label(egui::RichText::new(total.to_string()).size(30.0).strong().color(ct.tx));
                ui.label(egui::RichText::new(format!("{sheets_label} · {pw:.0} × {ph:.0} mm")).size(12.5).color(ct.note));
            } else {
                ui.label(egui::RichText::new(no_fit).size(13.5).color(ct.tx));
            }
        });
    }

    /// Menu preset; true kalau setting berubah
    fn preset_menu(&mut self, ui: &mut egui::Ui, ct: CardTheme) -> bool {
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
                let save_w = (ui.painter().layout_no_wrap(save_label.to_string(), FontId::proportional(13.5), ct.on).size().x + 32.0).max(76.0);
                let edit_w = (ui.available_width() - save_w - 8.0).max(80.0);
                let margin_x = 10.0_f32;
                let edit_h = 34.0_f32;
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
                            let (nrect, nresp) = ui.allocate_exact_size(vec2(name_w, 32.0), egui::Sense::click());
                            let nstroke = Stroke::new(1.0_f32, if nresp.hovered() { ct.ac } else { ct.ln });
                            let nfill = if nresp.hovered() { mix(ct.inp, ct.ac, 0.08) } else { ct.inp };
                            ui.painter().rect(nrect, 9.0, nfill, nstroke);
                            paint_star(ui.painter(), pos2(nrect.left() + 15.0, nrect.center().y), 5.6, 2.5, ct.ac);
                            let text_clip = Rect::from_min_max(pos2(nrect.left() + 26.0, nrect.top()), pos2(nrect.right() - 8.0, nrect.bottom()));
                            let clipped = ui.painter().with_clip_rect(text_clip);
                            let galley = clipped.layout_no_wrap(name.clone(), FontId::proportional(13.0), ct.tx);
                            clipped.galley(pos2(text_clip.left(), nrect.center().y - galley.size().y * 0.5), galley, ct.tx);
                            if nresp.on_hover_text(&name).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                changed |= self.load_preset(&name);
                            }
                            let (drect, dresp) = ui.allocate_exact_size(vec2(del_w, 32.0), egui::Sense::click());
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
    fn settings_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, ct: CardTheme) {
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

    /// Alat: nomor di halaman, di ujung kertas, atau nomor tiket
    fn number_window(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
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
    fn page_tab(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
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
    fn ticket_tab(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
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

    /// Alat: pecah halaman besar ke beberapa lembar
    fn tile_window(&mut self, ui: &mut egui::Ui, ct: CardTheme) {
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
        let mut new_status = None;
        res_box(ui, ct, |ui| {
            let Some(input) = input else {
                ui.label(egui::RichText::new(open_first).size(13.5).color(ct.tx));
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
                    new_status = Some(if orig.as_ref() == Some(&output) || output == input {
                        diff_name.into()
                    } else {
                        match crate::tile::export(&input.to_string_lossy(), &output.to_string_lossy(), t) {
                            Ok(()) => format!("OK: {}", output.display()),
                            Err(e) => e.to_string(),
                        }
                    });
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
    }

    /// File asli sebelum diubah Page tools atau diberi nomor (kalau ada)
    fn original_input(&self) -> Option<&PathBuf> {
        self.edited_from.as_ref().or(self.numbered_from.as_ref()).or(self.input.as_ref())
    }

    /// Kembali ke keadaan tanpa file
    fn close_file(&mut self) {
        if let Some(old) = self.numbered_tmp.take() {
            self.stale_pdfs.push(old);
        }
        self.input = None;
        self.numbered_from = None;
        self.edited_from = None;
        self.neutral = true;
        self.page_sizes.clear();
        self.bleed_status.clear();
        self.reset_stamp();
        self.preview_reset();
        self.pages = 16;
        self.file_pages = 0;
        self.stamp_page = 1;
        self.src = (148.0, 210.0);
        (self.o.from, self.o.to) = (1, 0);
        self.sheet = 0;
        self.dirty = false;
        self.status.clear();
        self.manual_clear();
    }

    fn preview_reset(&mut self) {
        self.ready = false;
        self.version += 1;
        self.cache.clear();
        self.thumbs.clear();
        if let Some(old) = self.ready_pdf.take() {
            self.stale_pdfs.push(old);
        }
    }

    /// Thumbnail di kanan: hanya yang terlihat yang dirender, di background
    fn filmstrip(&mut self, ctx: &egui::Context, p: &layout::Plan, total: usize) {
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
        let panel = side.show(ctx, |ui| {
                let pad_x = if compact { 3.0 } else { 6.0 };
                let width = (ui.available_width() - if compact { 10.0 } else { 28.0 }).max(24.0);
                let height = width * p.h / p.w;
                let row = height + if compact { 20.0 } else { 26.0 };
                ui.add_space(if compact { 3.0 } else { 6.0 });
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, row, count, |ui, rows| {
                    for n in rows {
                        let index = (n * unit).min(total - 1);
                        let (area, click) = ui.allocate_exact_size(vec2(ui.available_width(), row), egui::Sense::click());
                        let image = Rect::from_min_size(pos2(area.center().x - width / 2.0, area.top() + 3.0), vec2(width, height));
                        let visuals = ui.visuals();
                        let border = if self.sheet / unit == n {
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
                            self.sheet = index;
                        }
                    }
                });
            });
        // lebar disimpan setelah selesai ditarik (hanya di mode normal agar mode sempit tidak menimpa)
        let width = panel.response.rect.width();
        if !compact && (width - self.thumb_width).abs() > 1.0 && !ctx.input(|i| i.pointer.any_down()) {
            self.thumb_width = width;
            let _ = std::fs::write(thumb_file(), width.to_string());
        }
    }

    /// Menu Tools; true kalau setting berubah
    fn tools_popup(&mut self, ctx: &egui::Context) {
        if !self.menu {
            return;
        }
        let anchor = self.menu_anchor;
        let width = 260.0;
        let frame = egui::Frame::popup(&ctx.style()).inner_margin(8.0).rounding(14.0);
        let area = egui::Area::new(egui::Id::new("tools_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(anchor.right() - width - 16.0, anchor.bottom() + 10.0))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    if menu_row(ui, "", self.t("Hitungan bahan...", "Paper estimate..."), None) {
                        self.tools = true;
                        self.menu = false;
                    }
                    if menu_row(ui, "#", self.t("Nomor & teks...", "Text & numbers..."), None) {
                        self.number_open = true;
                        self.menu = false;
                    }
                    if menu_row(ui, "", "Page tools...", None) {
                        self.pt.open = true;
                        self.menu = false;
                    }
                    if menu_row(ui, "", "Tile poster...", None) {
                        self.tile_open = true;
                        self.menu = false;
                    }
                    if menu_row(ui, "★", "Preset", None) {
                        self.preset_open = true;
                        self.menu = false;
                    }
                    if menu_row(ui, "⚙", self.t("Pengaturan", "Settings"), None) {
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

    fn pair(&self) -> bool {
        !self.neutral && self.both
    }

    /// Resolusi preview, tinggi hanya saat di-zoom
    fn px(&self) -> u32 {
        if self.pzoom > 1.2 { 2800 } else { 1400 }
    }

    /// Satu sisi lembar: preview asli kalau ada PDF, skema kalau belum
    fn side(&mut self, ui: &mut egui::Ui, p: &layout::Plan, index: usize, k: f32) {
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

    fn folded(&self) -> bool {
        matches!(self.kind, Kind::Saddle | Kind::Perfect)
    }

    fn t<'a>(&self, id: &'a str, en: &'a str) -> &'a str {
        if self.en { en } else { id }
    }

    fn grid(&self) -> (usize, usize) {
        if self.auto_grid { (0, 0) } else { (self.cols, self.rows) }
    }

    fn cfg(&self) -> Cfg {
        let (cols, rows) = self.grid();
        let o = self.job();
        let cover = o.part == 2;
        Cfg { kind: if cover { Kind::Saddle } else { self.kind }, paper: (o.width, o.height), item: (o.item_w, o.item_h), cols, rows,
            margin: layout::sides(self.margins).0, offset: layout::sides(self.margins).1, up: if cover { 2 } else { o.up },
            gap: if cover { o.spine } else if self.folded() { self.saddle_gap } else { self.gap },
            duplex: o.duplex, front_only: cover && o.cover_single,
            bleed: o.bleed, section: self.section, fold_gap: o.fold_gap }
    }

    fn open(&mut self, path: PathBuf) {
        let _t = Timer("baca PDF", std::time::Instant::now());
        match crate::inspect(&path.to_string_lossy()) {
            Ok(sizes) => {
                let count = sizes.len();
                self.page_sizes = sizes;
                self.refresh_src();
                if self.input.as_ref() != Some(&path) {
                    (self.o.from, self.o.to) = (1, count);
                }
                self.file_pages = count;
                self.pages = count;
                self.stamp_page = self.stamp_page.clamp(1, count.max(1));
                self.reset_stamp();
                self.input = Some(path);
                self.sheet = 0;
                self.dirty = true;
                self.status.clear();
            }
            Err(e) => {
                self.pages = 16;
                self.file_pages = 0;
                self.stamp_page = 1;
                self.src = (148.0, 210.0);
                (self.o.from, self.o.to) = (1, 0);
                self.sheet = 0;
                self.dirty = false;
                self.status = e.to_string();
            }
        }
    }

    fn poll_workers(&mut self, ctx: &egui::Context) {
        while let Ok((version, result)) = self.gen_rx.try_recv() {
            self.gen_busy = false;
            if version != self.version {
                if let Ok(pdf) = result {
                    self.stale_pdfs.push(pdf);
                }
                continue;
            }
            match result {
                Ok(pdf) => {
                    if let Some(old) = self.ready_pdf.replace(pdf) {
                        self.stale_pdfs.push(old);
                    }
                    self.ready = true;
                }
                Err(e) => self.status = e,
            }
        }
        while let Ok((key, result)) = self.rx.try_recv() {
            self.pending = None;
            if key.0 != self.version {
                continue; // hasil lama, buang
            }
            if self.cache.len() >= 8 {
                self.cache.clear();
            }
            let texture = match result {
                Ok(img) => Some(ctx.load_texture("preview", img, Default::default())),
                Err(e) => {
                    self.status = format!("Preview: {e}");
                    None
                }
            };
            self.cache.insert(key, texture);
        }
        while let Ok((version, index, result)) = self.thumb_rx.try_recv() {
            self.thumb_busy = false;
            if version != self.version {
                continue;
            }
            if self.thumbs.len() > 200 {
                self.thumbs.clear();
            }
            let texture = result.ok().map(|img| ctx.load_texture("thumb", img, Default::default()));
            self.thumbs.insert(index, texture);
        }
        while let Ok((seq, file, settings, page, result)) = self.stamp_rx.try_recv() {
            self.stamp_busy = false;
            if seq != self.stamp_seq {
                continue;
            }
            match result {
                Ok(image) => {
                    let texture = ctx.load_texture("stamp", image, Default::default());
                    self.stamp = Some((file, settings, page, texture));
                }
                Err(e) => {
                    self.status = e;
                }
            }
        }
        if self.pending.is_none()
            && !self.thumb_busy
            && !self.gen_busy
            && !self.stamp_busy
            && !self.stale_pdfs.is_empty()
        {
            for path in self.stale_pdfs.drain(..) {
                if self.ready_pdf.as_ref() != Some(&path)
                    && self.numbered_tmp.as_ref() != Some(&path)
                    && self.input.as_ref() != Some(&path)
                {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
    }

    fn start_generate(&mut self, ctx: &egui::Context) {
        self.preview_reset();
        self.status.clear();
        let Some(input) = self.input.clone() else { return };
        let input = input.to_string_lossy().into_owned();
        let version = self.version;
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
        let sheet_stick = self.sheet_on.then(|| self.sheet_stick.clone());
        let edits = self.sheet_edits().cloned();
        let (tx, ctx) = (self.gen_tx.clone(), ctx.clone());
        self.gen_busy = true;
        let neutral = self.neutral;
        let source = self.input.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        std::thread::spawn(move || {
            let _t = Timer("proses imposisi", std::time::Instant::now());
            let result = std::fs::create_dir_all(temp_dir())
                .map_err(|e| e.to_string())
                .and_then(|_| {
                    let made = if neutral {
                        crate::open_doc(&source).and_then(|(mut doc, _)| {
                            doc.save(&pdf_path)?;
                            Ok(())
                        })
                    } else {
                        run(mode, sheet_stick.as_ref(), edits.as_ref())
                    };
                    made.map_err(|e| e.to_string())
                })
                .map(|()| pdf_path.clone());
            if result.is_err() {
                let _ = std::fs::remove_file(&pdf_path);
            }
            let _ = tx.send((version, result));
            ctx.request_repaint();
        });
    }

    /// Minta render preview yang belum ada di cache
    fn render(&mut self, ctx: &egui::Context, total: usize) {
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

    fn export(&mut self) {
        let Some(src_pdf) = self.ready_pdf.clone() else { return };
        let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("hasil.pdf");
        let Some(output) = dialog.save_file() else { return };
        if self.original_input() == Some(&output) || self.input.as_ref() == Some(&output) {
            self.status = self.t("Nama harus beda dengan file asal", "Use a different file name").into();
            return;
        }
        self.status = match std::fs::copy(&src_pdf, &output) {
            Ok(_) => format!("OK: {}", output.display()),
            Err(e) => e.to_string(),
        };
    }

    /// Preview skema (nomor halaman) sebelum ada PDF
    fn schematic(&self, ui: &mut egui::Ui, p: &layout::Plan, k: f32, index: usize) {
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
            // diputar 90/270: isi mengecil, gambarkan ukurannya
            if deg % 180 == 90 {
                let fit = (r.width() / r.height()).min(r.height() / r.width());
                let inner = Rect::from_center_size(r.center(), vec2(r.height(), r.width()) * fit);
                painter.rect_stroke(inner, 0.0, Stroke::new(1.0_f32, ink));
            }
            let mirrored = slot_mirror != flipped;
            let angle = f32::from(deg).to_radians() * if mirrored { -1.0 } else { 1.0 };
            let size = r.width().min(r.height()) * 0.28;
            page_number(&painter, r.center(), s, size, ink, &self.chosen(), angle);
            if deg != 0 || mirrored {
                let mut note = Vec::new();
                if deg != 0 {
                    note.push(format!("{deg}°"));
                }
                if mirrored {
                    note.push(self.t("cermin", "mirror").to_string());
                }
                painter.text(r.center_bottom() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, note.join(" · "),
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
fn page_number(painter: &egui::Painter, center: egui::Pos2, slot: &layout::Slot, size: f32, color: Color32, map: &[usize], turn: f32) {
    let label = slot.page.map_or("-".to_string(), |n| (map.get(n).copied().unwrap_or(n) + 1).to_string());
    let galley = painter.layout_no_wrap(label, FontId::proportional(size), color);
    let half = galley.size() / 2.0;
    let angle = turn + if slot.flip { std::f32::consts::PI } else { 0.0 };
    // putar di tengah teks
    let pos = center - egui::emath::Rot2::from_angle(angle) * half;
    painter.add(egui::epaint::TextShape::new(pos, galley, color).with_angle(angle));
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(temp_dir());
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_workers(ctx);
        if self.applied_theme != Some(self.theme) {
            apply_theme(ctx, self.theme);
            self.applied_theme = Some(self.theme);
        }
        background(ctx, self.theme);
        self.updater.banner(ctx, self.en);
        let (_, bg, _, _, _, accent) = THEMES[self.theme];
        let on = rgb(if self.theme == 0 { 0xffffff } else { bg });
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            self.edited_from = None;
            if self.input.is_some() {
                self.manual_clear();
            }
            self.load_file(path);
        }
        // pindah kolom (Tab) langsung memblok isinya, jadi tinggal ketik
        let focus = ctx.memory(|m| m.focused());
        if focus != self.focus {
            self.focus = focus;
            if let Some(id) = focus {
                use egui::text::{CCursor, CCursorRange};
                let mut state = egui::widgets::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
                state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(100))));
                state.store(ctx, id);
                ctx.request_repaint();
            }
        }
        let mut changed = false;

        let mut head = card_frame(&ctx.style());
        head.inner_margin = egui::Margin::symmetric(10.0, 6.0);
        egui::TopBottomPanel::top("header").show_separator_line(false).frame(head).show(ctx, |ui| {
            if ctx.zoom_factor() != self.zoom {
                self.zoom = ctx.zoom_factor();
                self.save_config();
            }
            // tiap bagian ditaruh di kotak sendiri supaya tepat di tengah baris
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), egui::Sense::hover());
            let middle = row.center().y;

            let uri = format!("bytes://logo{}.svg", self.theme);
            ctx.include_bytes(uri.clone(), self.logos[self.theme].clone());
            let size = vec2(156.0, 28.0);
            let px = size * ctx.pixels_per_point() * 2.0;
            let hint = egui::load::SizeHint::Size(px.x.round() as u32, px.y.round() as u32);
            if let Ok(egui::load::TexturePoll::Ready { texture }) =
                ctx.try_load_texture(&uri, egui::TextureOptions::LINEAR, hint)
            {
                let logo = Rect::from_min_size(pos2(row.left(), middle - size.y / 2.0), size);
                ui.put(logo, egui::Image::new(texture).fit_to_exact_size(size));
            }

            let right_left = (row.left() + size.x + 12.0).min(row.right());
            let right = Rect::from_min_max(pos2(right_left, middle - 14.0), pos2(row.right(), middle + 14.0));
            let mut side = ui.new_child(egui::UiBuilder::new().max_rect(right)
                .layout(egui::Layout::right_to_left(egui::Align::Center)));
            side.spacing_mut().interact_size.y = 28.0;
            let ui = &mut side;
            let tools = ui.button("☰  Tools");
            if tools.clicked() {
                self.menu = !self.menu;
            }
            self.menu_anchor = tools.rect;
            let add = egui::Button::new(egui::RichText::new(self.t("Tambah file", "Add file")).color(on).strong())
                .fill(rgb(accent));
            if ui.add(add).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("PDF / JPG / PNG", &["pdf", "jpg", "jpeg", "png"]).pick_file() {
                    self.edited_from = None;
                    if self.input.is_some() {
                        self.manual_clear();
                    }
                    self.load_file(f);
                }
            }
            if let Some(path) = self.original_input().cloned() {
                if ui.button(self.t("Tutup file", "Close file")).clicked() {
                    self.close_file();
                }
                if ui.button(self.t("Muat ulang", "Reload")).clicked() {
                    // muat ulang = baca file asli lagi, hasil Page tools dibuang
                    if self.edited_from.take().is_some() {
                        self.manual_clear();
                    }
                    self.load_file(path.clone());
                }
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let label = if self.edited_from.is_some() {
                    format!("{name} ({})", self.t("halaman diubah", "pages edited"))
                } else if self.numbered_from.is_some() {
                    format!("{name} ({})", self.t("bernomor", "numbered"))
                } else {
                    name
                };
                ui.add(egui::Label::new(label).truncate());
            }
        });

        self.tools_popup(ctx);

        let (compact, opsi_w, _) = panel_widths(ctx.screen_rect().width());
        let opsi_pad_x = if compact { 4.0 } else { 6.0 };

        let p0 = self.sheet_plan();
        let total0 = p0.as_ref().map_or(1, |p| p.sheets.len());
        self.sheet = self.sheet.min(total0 - 1);
        if let Ok(p) = &p0 {
            if self.film_open {
                self.filmstrip(ctx, p, total0);
            }
            // tab kecil mengambang di tengah tepi kanan, tidak memakan ruang preview
            let free = ctx.available_rect();
            egui::Area::new(egui::Id::new("film_toggle"))
                .fixed_pos(pos2(free.right() - 12.0, free.center().y - 22.0))
                .show(ctx, |ui| {
                    let (icon, hint) = if self.film_open {
                        ("⏵", self.t("Sembunyikan daftar halaman", "Hide thumbnails"))
                    } else {
                        ("⏴", self.t("Tampilkan daftar halaman", "Show thumbnails"))
                    };
                    ui.spacing_mut().button_padding = vec2(0.0, 0.0);
                    ui.spacing_mut().interact_size = vec2(0.0, 0.0);
                    let tab = egui::Button::new(egui::RichText::new(icon).size(8.0))
                        .min_size(vec2(12.0, 44.0))
                        .rounding(egui::Rounding { nw: 6.0, sw: 6.0, ne: 0.0, se: 0.0 });
                    if ui.add(tab).on_hover_text(hint).clicked() {
                        self.film_open = !self.film_open;
                    }
                });
        }

        // Satu panel bawah gabungan agar kartu export (kiri) dan nav (tengah) selalu setinggi & sejajar persis
        let footer_frame = egui::Frame::none().inner_margin(egui::Margin::same(opsi_pad_x));
        egui::TopBottomPanel::bottom("footer").show_separator_line(false).frame(footer_frame).show(ctx, |ui| {
            let full = ui.available_width();
            let gap = if compact { 8.0_f32 } else { 12.0_f32 };
            let left_w = (opsi_w - 2.0 * opsi_pad_x).min(full);
            let right_w = (full - left_w - gap).max(0.0);
            let mut base = card_frame(ui.style());
            if compact {
                base.rounding = egui::Rounding::same(12.0);
            }
            let pad_y = if compact { 6.0_f32 } else { 10.0_f32 };
            let pad_xl = if compact { 6.0_f32 } else { 8.0_f32 };
            let pad_xr = if compact { 6.0_f32 } else { base.inner_margin.left };
            let content_h = self.footer_h[0].max(self.footer_h[1]);
            let bar_h = content_h + 2.0 * pad_y;
            let origin = ui.cursor().min;

            let left_shadow_slot = ui.painter().add(egui::Shape::Noop);
            let left_box_slot = ui.painter().add(egui::Shape::Noop);
            let right_shadow_slot = ui.painter().add(egui::Shape::Noop);
            let right_box_slot = ui.painter().add(egui::Shape::Noop);

            let left_inner = Rect::from_min_size(
                pos2(origin.x + pad_xl, origin.y + pad_y),
                vec2((left_w - 2.0 * pad_xl).max(0.0), content_h),
            );
            let mut left_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            let left_pad = ((content_h - self.footer_h[0]) / 2.0).max(0.0);
            if left_pad > 0.0 {
                left_ui.add_space(left_pad);
            }
            let left_content = left_ui.scope(|ui| {
                let export = egui::Button::new(egui::RichText::new("Export PDF").strong().color(on)).fill(rgb(accent));
                let size = vec2(ui.available_width(), if compact { 28.0 } else { 32.0 });
                let ready = !self.neutral && self.ready && !self.dirty && !self.gen_busy && self.ready_pdf.is_some();
                if ui.add_enabled_ui(ready, |ui| ui.add_sized(size, export)).inner.clicked() {
                    self.export();
                }
                let hint = if self.input.is_none() && self.status.is_empty() {
                    self.t("Buka PDF dulu", "Open a PDF first").to_string()
                } else if self.gen_busy {
                    self.t("Menyusun preview...", "Building preview...").to_string()
                } else if self.neutral && self.status.is_empty() {
                    self.t("Pilih mode dulu", "Choose a mode first").to_string()
                } else {
                    self.status.clone()
                };
                if !hint.is_empty() {
                    ui.vertical_centered(|ui| ui.small(hint));
                }
            });
            let left_raw_h = left_content.response.rect.height();

            let right_inner = Rect::from_min_size(
                pos2(origin.x + left_w + gap + pad_xr, origin.y + pad_y),
                vec2((right_w - 2.0 * pad_xr).max(0.0), content_h),
            );
            let mut right_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            let right_pad = ((content_h - self.footer_h[1]) / 2.0).max(0.0);
            if right_pad > 0.0 {
                right_ui.add_space(right_pad);
            }
            let right_content = right_ui.scope(|ui| {
                if compact {
                    for style in [egui::TextStyle::Body, egui::TextStyle::Button] {
                        ui.style_mut().text_styles.insert(style, FontId::proportional(11.0));
                    }
                    ui.spacing_mut().button_padding = vec2(5.0, 2.0);
                    ui.spacing_mut().item_spacing = vec2(3.5, 3.0);
                    ui.spacing_mut().interact_size = vec2(22.0, 22.0);
                }
                let pad = ((ui.available_width() - self.bars[0]) / 2.0).max(0.0);
                let nav_h = if compact { 22.0 } else { 28.0 };
                let sheet_w = if compact { 72.0 } else { 130.0 };
                let side_w = if compact { 88.0 } else { 120.0 };
                let zoom_w = if compact { 38.0 } else { 52.0 };
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(pad);
                    let start = ui.cursor().left();
                    let saddle = !self.neutral && self.folded();
                    if ui.button("|<").clicked() {
                        self.sheet = 0;
                    }
                    if ui.button("<").clicked() {
                        self.sheet = self.sheet.saturating_sub(if self.pair() { 2 } else { 1 });
                    }
                    let (n, all) = if self.two_sided() { (self.sheet / 2 + 1, total0.div_ceil(2)) } else { (self.sheet + 1, total0) };
                    let label = egui::Label::new(format!("{} {n} / {all}",
                        if self.neutral { self.t("Halaman", "Page") } else { self.t("Lembar", "Sheet") }));
                    ui.add_sized([sheet_w, nav_h], label);
                    if ui.button(">").clicked() {
                        self.sheet = (self.sheet + if self.pair() { 2 } else { 1 }).min(total0 - 1);
                    }
                    if ui.button(">|").clicked() {
                        self.sheet = total0 - 1;
                    }
                    if saddle && !self.both {
                        let side = if self.sheet % 2 == 0 { self.t("Sisi depan", "Front side") }
                            else { self.t("Sisi belakang", "Back side") };
                        if ui.add_sized([side_w, nav_h], egui::Button::new(side)).clicked() {
                            self.sheet = (self.sheet ^ 1).min(total0 - 1);
                        }
                    }
                    ui.separator();
                    if ui.button("−").clicked() {
                        self.pzoom = (self.pzoom / 1.25).max(1.0);
                    }
                    ui.add_sized([zoom_w, nav_h], egui::Label::new(format!("{:.0}%", self.pzoom * 100.0)));
                    if ui.button("+").clicked() {
                        self.pzoom = (self.pzoom * 1.25).min(8.0);
                    }
                    if ui.button(self.t("Pas", "Fit")).clicked() {
                        self.pzoom = 1.0;
                    }
                    if !self.neutral {
                        let label = self.t("Dua sisi", "Both sides");
                        ui.checkbox(&mut self.both, label);
                    }
                    if self.input.is_some() && !self.neutral {
                        let label = self.t("Nomor halaman", "Page numbers");
                        ui.checkbox(&mut self.numbers, label);
                    }
                    self.bars[0] = ui.min_rect().right() - start;
                });
                if let (false, Ok(p)) = (self.neutral, &p0) {
                    let mut info = format!("{} {} × {} · {} {:.1}%", self.t("Susunan", "Layout"), p.cols, p.rows,
                        self.t("Skala", "Scale"), p.scale * 100.0);
                    let blanks = (p.sheets.len() * p.sheets[0].len()).saturating_sub(self.chosen().len());
                    if self.folded() && blanks > 0 {
                        info += &format!(" · {} {blanks}", self.t("Halaman kosong:", "Blank pages:"));
                    }
                    ui.vertical_centered(|ui| ui.label(info));
                }
            });
            let right_raw_h = right_content.response.rect.height();

            if (left_raw_h - self.footer_h[0]).abs() > 0.5 || (right_raw_h - self.footer_h[1]).abs() > 0.5 {
                self.footer_h = [left_raw_h, right_raw_h];
                ctx.request_repaint();
            }

            let outer_h = (left_raw_h.max(right_raw_h) + 2.0 * pad_y).max(bar_h);
            let left_rect = Rect::from_min_size(origin, vec2(left_w, outer_h));
            let right_rect = Rect::from_min_size(pos2(origin.x + left_w + gap, origin.y), vec2(right_w, outer_h));
            ui.painter().set(left_shadow_slot, base.shadow.as_shape(left_rect, base.rounding));
            ui.painter().set(left_box_slot, egui::epaint::RectShape::new(left_rect, base.rounding, base.fill, base.stroke));
            ui.painter().set(right_shadow_slot, base.shadow.as_shape(right_rect, base.rounding));
            ui.painter().set(right_box_slot, egui::epaint::RectShape::new(right_rect, base.rounding, base.fill, base.stroke));
            ui.allocate_space(vec2(full, outer_h));
        });

        egui::SidePanel::left("opsi").show_separator_line(false)
            .frame(egui::Frame::none().inner_margin(egui::Margin { left: opsi_pad_x, right: opsi_pad_x, top: 4.0, bottom: 0.0 })).exact_width(opsi_w).resizable(false).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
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
                if self.neutral {
                    return;
                }
                let saddle = self.folded();
                card(ui, 2, self.t("Kertas & ukuran", "Paper & size"), "kertas", true, |ui| {
                    let title = self.t("Kertas cetak", "Print sheet");
                    changed |= size_picker(ui, title, PAPERS, &mut self.o.width, &mut self.o.height, &mut self.custom_paper, (320.0, 450.0), self.en, "kertas", &mut self.sizes[0], &mut self.size_names[0]);
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    let title = self.t("Ukuran jadi", "Finished size");
                    changed |= size_picker(ui, title, ITEMS, &mut self.o.item_w, &mut self.o.item_h, &mut self.custom_item, (148.0, 210.0), self.en, "jadi", &mut self.sizes[1], &mut self.size_names[1]);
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
                    let mut keep = !self.o.stretch;
                    let label = self.t("Proporsional", "Keep proportions");
                    if ui.checkbox(&mut keep, label).changed() {
                        self.o.stretch = !keep;
                        changed = true;
                    }
                });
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
                card(ui, 4, "Bleed", "bleed", false, |ui| {
                    egui::Grid::new("bleed_grid").num_columns(2).show(ui, |ui| {
                        changed |= mm(ui, "Bleed", &mut self.o.bleed, 0.0, 20.0);
                    });
                    let (file, grow) = (self.t("Sudah ada di file", "Already in file"), self.t("Perbesar", "Enlarge"));
                    let mut source = if self.o.mirror { 2 } else if self.o.make_bleed { 1 } else { 0 };
                    if seg(ui, &mut source, &[(0, file), (1, grow), (2, "Mirror")]) {
                        self.o.make_bleed = source == 1;
                        self.o.mirror = source == 2;
                        changed = true;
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
                card(ui, 6, self.t("Tanda potong", "Crop marks"), "tanda", false, |ui| {
                    let label = self.t("Tampilkan", "Show");
                    changed |= ui.checkbox(&mut self.o.marks, label).changed();
                    let label = self.t("Tanda registrasi", "Registration marks");
                    changed |= ui.checkbox(&mut self.o.reg, label).changed();
                    changed |= ui.checkbox(&mut self.o.colorbar, "Color bar").changed();
                    let label = self.t("Nama file", "File name");
                    changed |= ui.checkbox(&mut self.o.info, label).changed();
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
        });

        self.dirty |= changed;
        if self.dirty && !self.gen_busy && !ctx.input(|i| i.pointer.any_down()) {
            self.dirty = false;
            if self.input.is_some() {
                self.refresh_src();
            }
            let total = self.sheet_plan().map_or(1, |p| p.sheets.len());
            self.sheet = self.sheet.min(total - 1);
            if self.input.is_some() {
                self.start_generate(ctx);
            }
        }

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

        self.manual_windows(ctx);

        // jendela alat mengambang di atas tampilan utama
        let ct = CardTheme::from_index(self.theme);
        let sr = ctx.screen_rect();
        let est_pos = pos2(360.0_f32.min((sr.right() - 350.0).max(12.0)), 140.0);
        let tile_pos = pos2(380.0_f32.min((sr.right() - 350.0).max(12.0)), 160.0);
        let corner_preset = pos2((sr.right() - 350.0).max(12.0), 70.0);
        let corner_settings = pos2((sr.right() - 400.0).max(12.0), 70.0);
        let mut open = self.tools;
        let est_title = if self.en { "Paper estimate" } else { "Hitungan bahan" };
        tool_window(ctx, est_title, Some("jendela_bahan"), WinIcon::Estimate, ct, &mut open, 330.0, est_pos, false, |ui| {
            self.estimate(ui, ct);
        });
        self.tools = open;
        let num_w = if self.number_tab == 0 && self.input.is_some() {
            720.0_f32.min((sr.width() - 40.0).max(380.0))
        } else if self.number_tab == 1 && self.sheet_on {
            440.0_f32
        } else {
            380.0_f32
        };
        let num_pos = pos2(340.0_f32.min((sr.right() - num_w - 20.0).max(12.0)), 90.0);
        let mut open = self.number_open;
        let num_title = if self.en { "Text & numbers" } else { "Nomor & teks" };
        tool_window(ctx, num_title, Some("jendela_nomor"), WinIcon::Number, ct, &mut open, num_w, num_pos, true, |ui| {
            self.number_window(ui, ct);
        });
        self.number_open = open;
        let mut open = self.pt.open;
        tool_window(ctx, "Page tools", Some("jendela_halaman"), WinIcon::Tile, ct, &mut open, 360.0, pos2(340.0, 90.0), true, |ui| {
            self.pages_window(ui, ct);
        });
        self.pt.open = open;
        let mut open = self.preset_open;
        tool_window(ctx, "Preset", None, WinIcon::Preset, ct, &mut open, 330.0, corner_preset, false, |ui| {
            let changed = self.preset_menu(ui, ct);
            self.dirty |= changed;
        });
        self.preset_open = open;
        let mut open = self.settings_open;
        let set_title = if self.en { "Settings" } else { "Pengaturan" };
        tool_window(ctx, set_title, Some("jendela_pengaturan"), WinIcon::Settings, ct, &mut open, 380.0, corner_settings, true, |ui| {
            self.settings_menu(ui, ctx, ct);
        });
        self.settings_open = open;
        let mut open = self.tile_open;
        tool_window(ctx, "Tile poster", None, WinIcon::Tile, ct, &mut open, 330.0, tile_pos, false, |ui| {
            self.tile_window(ui, ct);
        });
        self.tile_open = open;
    }
}

pub fn start() -> Res<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1360.0, 800.0]).with_app_id("quick-imposing")
            .with_icon(egui::IconData {
                rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
                width: 256,
                height: 256,
            }),
        ..Default::default()
    };
    eframe::run_native("Quick Imposing", options, Box::new(|cc| {
        let mut app = App::new();
        app.updater.auto_check(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(app.zoom);
        Ok(Box::new(app))
    }))
        .map_err(|e| e.to_string().into())
}
