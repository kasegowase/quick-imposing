use crate::layout::{self, plan, Cfg, Kind};
use crate::{run, Mode, Opts, Res, MM};
use crate::stick::{self, Stick};
use crate::units::{self, Unit};
use eframe::egui::{self, pos2, vec2, Color32, FontId, Rect, Stroke};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use pdfium_render::prelude::*;
use std::sync::{Mutex, OnceLock};

const PAPERS: &[(&str, f32, f32)] = &[
    ("Otomatis", 0.0, 0.0), ("A0", 841.0, 1189.0), ("A1", 594.0, 841.0), ("A2", 420.0, 594.0),
    ("A3", 297.0, 420.0), ("A3+", 320.0, 480.0), ("A3+ (330x483)", 330.0, 483.0), ("A4", 210.0, 297.0), ("A5", 148.0, 210.0),
    ("SRA3", 320.0, 450.0), ("SRA4", 225.0, 320.0), ("B2", 500.0, 707.0), ("B3", 353.0, 500.0),
    ("B4", 250.0, 353.0), ("B5", 176.0, 250.0), ("F4 / Folio", 210.0, 330.0),
    ("Letter", 215.9, 279.4), ("Legal", 215.9, 355.6), ("Tabloid", 279.4, 431.8),
    ("12x18 inci", 304.8, 457.2), ("13x19 inci", 330.2, 482.6), ("Plano 65x100", 650.0, 1000.0),
    ("Plano 79x109", 790.0, 1090.0),
];

const ITEMS: &[(&str, f32, f32)] = &[
    ("Ikut file", 0.0, 0.0), ("Kartu nama 90x55", 90.0, 55.0), ("ID card", 85.6, 54.0),
    ("A3", 297.0, 420.0), ("A4", 210.0, 297.0), ("A5", 148.0, 210.0), ("A6", 105.0, 148.0),
    ("B5", 176.0, 250.0), ("F4", 210.0, 330.0), ("DL flyer", 99.0, 210.0),
    ("Foto 2R", 60.0, 90.0), ("Foto 3R", 89.0, 127.0), ("Foto 4R", 102.0, 152.0),
    ("Foto 5R", 127.0, 178.0), ("Pas foto 2x3", 20.0, 30.0), ("Pas foto 3x4", 30.0, 40.0),
    ("Pas foto 4x6", 40.0, 60.0),
];

/// Ukuran buatan sendiri, disimpan per baris: nama|lebar|tinggi
type Sizes = Vec<(String, f32, f32)>;

fn sizes_path(kind: &str) -> PathBuf {
    config().with_file_name(format!("quick-imposing-{kind}.sizes"))
}

fn load_sizes(kind: &str) -> Sizes {
    std::fs::read_to_string(sizes_path(kind)).unwrap_or_default().lines().filter_map(|l| {
        let mut part = l.rsplitn(3, '|');
        let h = part.next()?.parse().ok()?;
        let w = part.next()?.parse().ok()?;
        Some((part.next()?.to_string(), w, h))
    }).collect()
}

fn save_sizes(kind: &str, sizes: &Sizes) {
    let text: String = sizes.iter().map(|(n, w, h)| format!("{n}|{w}|{h}\n")).collect();
    let path = sizes_path(kind);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, text);
}

/// Pilihan template atau ukuran custom. Mengembalikan true kalau berubah.
#[allow(clippy::too_many_arguments)]
fn size_picker(
    ui: &mut egui::Ui,
    title: &str,
    list: &[(&str, f32, f32)],
    w: &mut f32,
    h: &mut f32,
    custom: &mut bool,
    default: (f32, f32),
    en: bool,
    kind: &str,
    mine: &mut Sizes,
    new_name: &mut String,
) -> bool {
    let mut changed = false;
    let same = |a: f32, b: f32| (a - b).abs() < 0.05;
    let fits = |tw: f32, th: f32, w: f32, h: f32| (same(tw, w) && same(th, h)) || (same(th, w) && same(tw, h));
    let own = mine.iter().position(|t| fits(t.1, t.2, *w, *h));
    let current = match (own, list.iter().find(|t| fits(t.1, t.2, *w, *h))) {
        (Some(i), _) => mine[i].0.clone(),
        (None, Some(t)) if !*custom => tr(t.0, en),
        _ => "Custom".to_string(),
    };
    ui.label(title);
    egui::ComboBox::from_id_salt(kind).selected_text(&current).width(ui.available_width() - 8.0).show_ui(ui, |ui| {
        if ui.selectable_label(current == "Custom", "Custom...").clicked() {
            *custom = true;
            if *w <= 0.0 || *h <= 0.0 {
                (*w, *h) = default;
                changed = true;
            }
        }
        // ukuran sendiri tampil paling atas
        for (name, tw, th) in mine.iter() {
            if ui.selectable_label(current == *name, name).clicked() {
                *custom = false;
                (*w, *h) = (*tw, *th);
                changed = true;
            }
        }
        for &(name, tw, th) in list {
            let label = tr(name, en);
            if ui.selectable_label(current == label, &label).clicked() {
                *custom = false;
                (*w, *h) = (tw, th);
                changed = true;
            }
        }
    });
    ui.horizontal(|ui| {
        let drag = egui::DragValue::new(w).update_while_editing(false).range(0.0..=2000.0).unit();
        let edited_w = ui.add(drag).changed();
        ui.label("x");
        let drag = egui::DragValue::new(h).update_while_editing(false).range(0.0..=2000.0).unit();
        let edited_h = ui.add(drag).changed();
        if edited_w || edited_h {
            *custom = true;
            changed = true;
        }
        if ui.button(if en { "Rotate" } else { "Putar" }).clicked() {
            std::mem::swap(w, h);
            changed = true;
        }
    });
    if let Some(i) = own {
        if ui.small_button(if en { "Delete this size" } else { "Hapus ukuran ini" }).clicked() {
            mine.remove(i);
            save_sizes(kind, mine);
            *custom = true;
        }
    } else if current == "Custom" && *w > 0.0 && *h > 0.0 {
        ui.horizontal(|ui| {
            let hint = if en { "Size name" } else { "Nama ukuran" };
            ui.add(egui::TextEdit::singleline(new_name).hint_text(hint).desired_width(130.0));
            let name = new_name.replace('|', "-").trim().to_string();
            if ui.button(if en { "Save size" } else { "Simpan" }).clicked() && !name.is_empty() {
                mine.retain(|t| t.0 != name);
                mine.push((name, *w, *h));
                save_sizes(kind, mine);
                new_name.clear();
            }
        });
    }
    changed
}

/// Terjemahan nama template dan tema
fn tr(name: &str, en: bool) -> String {
    if !en {
        return name.to_string();
    }
    match name {
        "Ikut file" => "From file".into(),
        "Otomatis" => "Auto".into(),
        "Terang" => "Light".into(),
        "Malam Biru" => "Night Blue".into(),
        "Kutub" => "Polar".into(),
        _ => name.replace("Kartu nama", "Business card").replace("Pas foto", "ID photo")
            .replace("Foto", "Photo").replace("inci", "in"),
    }
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// (nama, latar, panel, teks, teks redup, aksen)
const THEMES: [(&str, u32, u32, u32, u32, u32); 5] = [
    ("Terang", 0xfafafa, 0xffffff, 0x222222, 0x5f6368, 0x2563eb),
    ("Malam Biru", 0x1a1b26, 0x24283b, 0xc0caf5, 0x9aa5ce, 0x7aa2f7),
    ("Kutub", 0x2e3440, 0x3b4252, 0xeceff4, 0xd8dee9, 0x88c0d0),
    ("Lavender", 0x1e1e2e, 0x313244, 0xcdd6f4, 0xa6adc8, 0x89b4fa),
    ("Retro", 0x282828, 0x3c3836, 0xebdbb2, 0xbdae93, 0xfabd2f),
];

fn apply_theme(ctx: &egui::Context, index: usize) {
    let (_, bg, panel, text, muted, accent) = THEMES[index];
    let light = index == 0;
    ctx.set_theme(if light { egui::Theme::Light } else { egui::Theme::Dark });
    let mut v = if light { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = rgb(bg);
    v.window_fill = rgb(panel);
    v.extreme_bg_color = rgb(panel);
    v.selection.bg_fill = rgb(accent);
    v.selection.stroke = Stroke::new(1.0_f32, rgb(if light { 0xffffff } else { bg }));
    let line = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(136, 136, 136, 70));
    let w = &mut v.widgets;
    for (state, color) in [(&mut w.noninteractive, muted), (&mut w.inactive, text),
        (&mut w.hovered, text), (&mut w.active, text), (&mut w.open, text)] {
        state.bg_fill = rgb(panel);
        state.weak_bg_fill = rgb(panel);
        state.bg_stroke = line;
        state.fg_stroke.color = rgb(color);
        state.rounding = egui::Rounding::same(6.0);
    }
    w.hovered.bg_stroke = Stroke::new(1.0_f32, rgb(accent));
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.button_padding = vec2(11.0, 5.0);
        s.spacing.item_spacing = vec2(7.0, 8.0);
        s.spacing.interact_size.y = 28.0;
    });
}

/// Isian nomor dan teks, dipakai tab Halaman dan Ujung kertas
fn stick_form(ui: &mut egui::Ui, s: &mut Stick, en: bool) {
    let t = |id: &'static str, english: &'static str| if en { english } else { id };
    let int = |ui: &mut egui::Ui, v: &mut usize, min: usize| {
        ui.add(egui::DragValue::new(v).update_while_editing(false).range(min..=9_999_999));
    };
    ui.checkbox(&mut s.numbering, t("Pakai nomor", "Add numbers"));
    egui::Grid::new("stick_grid").num_columns(2).show(ui, |ui| {
        if s.numbering {
            for (label, v) in [(t("Nomor pertama", "First number"), &mut s.start),
                (t("Digit (nol di depan)", "Digits (leading zeros)"), &mut s.digits),
                (t("Ulangi tiap nomor", "Repeat each number"), &mut s.repeat),
                (t("Lalu naik", "Then increase by"), &mut s.step)] {
                ui.label(label);
                int(ui, v, 1);
                ui.end_row();
            }
        }
        for (label, v) in [(t("Teks sebelum", "Text before"), &mut s.before), (t("Teks sesudah", "Text after"), &mut s.after)] {
            ui.label(label);
            ui.add(egui::TextEdit::singleline(v).desired_width(140.0));
            ui.end_row();
        }
        ui.label(t("Tiap berapa halaman", "Every N pages"));
        int(ui, &mut s.every, 1);
        ui.end_row();
        ui.label("Font");
        egui::ComboBox::from_id_salt("font").selected_text(stick::FONTS[s.font]).show_ui(ui, |ui| {
            for (i, name) in stick::FONTS.iter().enumerate() {
                ui.selectable_value(&mut s.font, i, *name);
            }
        });
        ui.end_row();
        ui.label(t("Ukuran huruf", "Font size"));
        ui.add(egui::DragValue::new(&mut s.size).update_while_editing(false).range(4.0..=200.0).suffix(" pt"));
        ui.end_row();
    });
    ui.checkbox(&mut s.registration, t("Warna registrasi", "Registration colour"));
    egui::Grid::new("posisi_grid").num_columns(3).show(ui, |ui| {
        let names = [t("Atas kiri", "Top left"), t("Atas tengah", "Top centre"), t("Atas kanan", "Top right"),
            t("Bawah kiri", "Bottom left"), t("Bawah tengah", "Bottom centre"), t("Bawah kanan", "Bottom right")];
        for (i, name) in names.into_iter().enumerate() {
            ui.radio_value(&mut s.anchor, i, name);
            if i % 3 == 2 {
                ui.end_row();
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("X");
        ui.add(egui::DragValue::new(&mut s.x).update_while_editing(false).range(-1000.0..=1000.0).unit());
        ui.label("Y");
        ui.add(egui::DragValue::new(&mut s.y).update_while_editing(false).range(-1000.0..=1000.0).unit());
    });
    ui.horizontal(|ui| {
        ui.label(t("Dari", "From"));
        int(ui, &mut s.from, 1);
        ui.label(t("sampai (0 = akhir)", "to (0 = last)"));
        int(ui, &mut s.to, 0);
    });
    ui.horizontal(|ui| {
        for (i, name) in [t("Semua", "All"), t("Ganjil", "Odd"), t("Genap", "Even")].into_iter().enumerate() {
            ui.radio_value(&mut s.parity, i, name);
        }
    });
}

/// (nomor hasil imposisi, lembar, resolusi)
type Key = (u32, usize, u32);

/// Posisi atas tiap varian logo di file SVG, urut sesuai THEMES
const LOGO_TOP: [f32; 5] = [0.0, 276.217, 532.907, 800.913, 1081.898];

fn logos() -> [std::sync::Arc<[u8]>; 5] {
    let svg = include_str!("../assets/logo.svg");
    LOGO_TOP.map(|top| svg.replacen("VIEWBOX", &format!("42 {} 942 170", top + 15.0), 1).into_bytes().into())
}

fn unit_file() -> PathBuf {
    config().with_file_name("quick-imposing-unit")
}

/// Penanda cek update otomatis dimatikan
fn update_off() -> PathBuf {
    config().with_file_name("quick-imposing-noupdate")
}

fn preset_dir() -> PathBuf {
    config().with_file_name("quick-imposing-presets")
}

fn list_presets() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(preset_dir()).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().into_string().ok()?.strip_suffix(".preset").map(String::from))
        .collect();
    names.sort();
    names
}

/// Nilai sebuah kunci di file preset
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' '))
}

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
    link: bool, // margin keempat sisi disamakan
    focus: Option<egui::Id>,
    both: bool, // tampilkan depan dan belakang sekaligus
}

/// Cetak lama sebuah langkah ke terminal saat selesai
struct Timer(&'static str, std::time::Instant);

impl Drop for Timer {
    fn drop(&mut self) {
        eprintln!("[waktu] {}: {} ms", self.0, self.1.elapsed().as_millis());
    }
}

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("imposisi-{}", std::process::id()))
}

/// Windows: %APPDATA%\quick-imposing, lainnya: ~/.config
fn config() -> PathBuf {
    let dir = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("quick-imposing")
    } else {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
    };
    let _ = std::fs::create_dir_all(&dir);
    dir.join("quick-imposing.conf")
}

impl App {
    fn new() -> Self {
        let saved = std::fs::read_to_string(config()).unwrap_or_default();
        units::set(std::fs::read_to_string(unit_file()).ok().and_then(|u| u.trim().parse().ok()).unwrap_or(0));
        let (tx, rx) = channel();
        Self {
            version: 0, cache: HashMap::new(), pending: None, tx, rx,
            input: None, src: (148.0, 210.0), pages: 16, kind: Kind::Nup,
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
            stamp_page: 1, stamp: None, numbered_from: None, link: true, focus: None, margins: [0.0; 4],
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
        let o = self.job();
        if self.folded() { !(o.part == 2 && o.cover_single) } else { o.duplex }
    }

    /// Buka file dari awal (rentang halaman direset, isi file dibaca ulang)
    fn load_file(&mut self, path: PathBuf) {
        self.input = None;
        self.numbered_from = None;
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
    fn estimate(&mut self, ui: &mut egui::Ui) {
        ui.label(self.t("Memakai susunan yang lagi aktif.", "Uses the current job setup."));
        ui.add_space(8.0);
            let repeat = self.kind == Kind::Repeat;
            ui.horizontal(|ui| {
                ui.label(if repeat { self.t("Pesanan per desain (pcs)", "Pieces per design") }
                    else { self.t("Jumlah set / eksemplar", "Sets / copies") });
                ui.add(egui::DragValue::new(&mut self.qty).update_while_editing(false).range(1..=1_000_000));
            });
            ui.horizontal(|ui| {
                ui.label(self.t("Cadangan rusak", "Waste allowance"));
                ui.add(egui::DragValue::new(&mut self.waste).update_while_editing(false).range(0.0..=100.0).suffix(" %"));
            });
            match plan(self.cfg(), self.chosen().len(), self.src) {
                Ok(p) => {
                    let per = p.sheets[0].len();
                    let (exact, total, extra) = {
                        // dengan nomorator, jumlah lembar sudah ditentukan jumlah nomor
                        let fixed = repeat && self.o.num_on;
                        let qty = if fixed { 1 } else { self.qty };
                        layout::stock(p.sheets.len(), self.two_sided(), per, qty, self.waste, repeat && !fixed)
                    };
                    ui.label(format!("{}: {exact}", self.t("Lembar pas", "Exact sheets")));
                    ui.label(egui::RichText::new(format!("{}: {total} ({:.0} × {:.0} mm)",
                        self.t("Siapkan", "Prepare"), p.w, p.h)).strong());
                    if extra > 0 {
                        ui.label(format!("{}: {extra} pcs", self.t("Kelebihan", "Surplus")));
                    }
                }
                Err(_) => {
                    ui.label(self.t("Susunan belum muat", "Layout does not fit"));
                }
            }
    }

    /// Menu preset; true kalau setting berubah
    fn preset_menu(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
            ui.horizontal(|ui| {
                let hint = self.t("Nama preset", "Preset name");
                ui.add(egui::TextEdit::singleline(&mut self.preset_name).hint_text(hint).desired_width(150.0));
                if ui.button(self.t("Simpan", "Save")).clicked() {
                    self.save_preset();
                }
            });
            for name in self.presets.clone() {
                ui.horizontal(|ui| {
                    if ui.button(&name).clicked() {
                        changed |= self.load_preset(&name);
                    }
                    // hapus perlu dua kali klik
                    let asking = self.confirm_delete.as_ref() == Some(&name);
                    if ui.button(if asking { self.t("Hapus?", "Delete?") } else { "x" }).clicked() {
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
        changed
    }

    /// Tema, bahasa, dan ukuran teks
    fn settings_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let before = (self.en, self.theme);
        let mut zoom = ctx.zoom_factor();
        let old_zoom = zoom;
                        ui.label(self.t("Tema", "Theme"));
                        for (i, t) in THEMES.iter().enumerate() {
                            let name = tr(t.0, self.en);
                            ui.radio_value(&mut self.theme, i, name);
                        }
                        ui.separator();
                        ui.label(self.t("Bahasa", "Language"));
                        ui.radio_value(&mut self.en, false, "Indonesia");
                        ui.radio_value(&mut self.en, true, "English");
                        ui.separator();
                        ui.label(self.t("Ukuran teks", "Text size"));
                        ui.horizontal(|ui| {
                            for z in [1.0_f32, 1.3, 1.5, 1.75] {
                                ui.selectable_value(&mut zoom, z, format!("{:.0}%", z * 100.0));
                            }
                        });
        if zoom != old_zoom {
            ctx.set_zoom_factor(zoom);
        }
        ui.separator();
        ui.label(self.t("Satuan", "Units"));
        ui.horizontal(|ui| {
            let mut unit = units::get();
            for (i, (name, _, _)) in units::UNITS.iter().enumerate() {
                if ui.selectable_value(&mut unit, i, *name).changed() {
                    units::set(i);
                    let _ = std::fs::write(unit_file(), i.to_string());
                }
            }
        });
        self.updater.settings(ui, self.en, update_off());
        if before != (self.en, self.theme) {
            self.save_config();
        }
    }

    /// Alat: nomor di halaman, di ujung kertas, atau nomor tiket
    fn number_window(&mut self, ui: &mut egui::Ui) {
        let names = [self.t("Halaman", "Pages"), self.t("Ujung kertas", "Sheet corner"), self.t("Tiket / nota", "Tickets")];
        ui.horizontal(|ui| {
            for (i, name) in names.into_iter().enumerate() {
                ui.selectable_value(&mut self.number_tab, i, name);
            }
        });
        ui.separator();
        match self.number_tab {
            0 => self.page_tab(ui),
            1 => {
                let label = self.t("Nomori lembar hasil susunan", "Number the imposed sheets");
                let mut changed = ui.checkbox(&mut self.sheet_on, label).changed();
                if self.sheet_on {
                    ui.label(self.t("Posisi dihitung dari tepi kertas. Depan dan belakang dihitung terpisah; isi \"Ulangi\" 2 kalau mau sama.",
                        "Measured from the paper edges. Front and back count separately; set Repeat to 2 to match them."));
                    let before = self.sheet_stick.clone();
                    stick_form(ui, &mut self.sheet_stick, self.en);
                    changed |= before != self.sheet_stick;
                }
                self.dirty |= changed;
            }
            _ => self.ticket_tab(ui),
        }
    }

    /// Nomor di halaman file, dengan preview di sebelah setting
    fn page_tab(&mut self, ui: &mut egui::Ui) {
        let Some(input) = self.input.clone() else {
            ui.label(self.t("Buka file dulu", "Open a file first"));
            return;
        };
        // selalu kerjakan file asli supaya revisi tidak menumpuk
        let source = self.numbered_from.clone().unwrap_or_else(|| input.clone());
        let total = if self.numbered_from.is_some() { self.pages } else { self.file_pages };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| stick_form(ui, &mut self.stick, self.en));
            ui.separator();
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(self.t("Preview halaman", "Preview page"));
                    ui.add(egui::DragValue::new(&mut self.stamp_page).update_while_editing(false).range(1..=total.max(1)));
                });
                let stale = self.stamp.as_ref().map_or(true, |(file, settings, page, _)| {
                    *file != source || *settings != self.stick || *page != self.stamp_page
                });
                if stale && !ui.input(|i| i.pointer.any_down()) {
                    let pdf = temp_dir().join("stamp.pdf");
                    let result = std::fs::create_dir_all(temp_dir()).map_err(Into::into)
                        .and_then(|_| stick::export(&source.to_string_lossy(), &pdf.to_string_lossy(),
                            &self.stick, Some(self.stamp_page)))
                        .and_then(|_| render_file(pdf, 1, 900));
                    match result {
                        Ok(image) => {
                            let texture = ui.ctx().load_texture("stamp", image, Default::default());
                            self.stamp = Some((source.clone(), self.stick.clone(), self.stamp_page, texture));
                        }
                        Err(e) => {
                            self.status = e.to_string();
                        }
                    }
                }
                if let Some((.., texture)) = &self.stamp {
                    ui.add(egui::Image::new(texture).max_size(vec2(320.0, 440.0)));
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(self.t("Pakai untuk disusun", "Use for imposing")).clicked() {
                let output = temp_dir().join(format!("bernomor-{}.pdf", self.version));
                match stick::export(&source.to_string_lossy(), &output.to_string_lossy(), &self.stick, None) {
                    Ok(()) => {
                        self.load_file(output);
                        self.numbered_from = Some(source.clone());
                    }
                    Err(e) => self.status = e.to_string(),
                }
            }
            if self.numbered_from.is_some() && ui.button(self.t("Lepas nomor", "Remove numbers")).clicked() {
                self.load_file(source.clone());
            }
            if ui.button("Export PDF...").clicked() {
                let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("bernomor.pdf");
                if let Some(output) = dialog.save_file() {
                    self.status = if output == source {
                        self.t("Nama harus beda dengan file asal", "Use a different file name").into()
                    } else {
                        match stick::export(&source.to_string_lossy(), &output.to_string_lossy(), &self.stick, None) {
                            Ok(()) => format!("OK: {}", output.display()),
                            Err(e) => e.to_string(),
                        }
                    };
                }
            }
        });
        ui.label(&self.status);
    }

    /// Nomor urut per potongan, khusus Step & Repeat
    fn ticket_tab(&mut self, ui: &mut egui::Ui) {
        if self.kind != Kind::Repeat {
            ui.label(self.t("Khusus mode Step & Repeat.", "Step & Repeat mode only."));
            if ui.button(self.t("Pindah ke Step & Repeat", "Switch to Step & Repeat")).clicked() {
                self.kind = Kind::Repeat;
                self.sheet = 0;
                self.dirty = true;
            }
            return;
        }
        let en = self.en;
        let t = |id: &'static str, english: &'static str| if en { english } else { id };
        let o = &mut self.o;
        let mut changed = ui.checkbox(&mut o.num_on, t("Pakai nomor urut", "Add serial numbers")).changed();
        if o.num_on {
            changed |= ui.checkbox(&mut o.num_label, "\"No. \"").changed();
            egui::Grid::new("nomor_grid").num_columns(2).show(ui, |ui| {
                for (label, v, max) in [(t("Mulai dari", "Start at"), &mut o.num_start, 9_999_999),
                    (t("Jumlah", "Count"), &mut o.num_count, 20_000), (t("Digit", "Digits"), &mut o.num_digits, 12)] {
                    ui.label(label);
                    changed |= ui.add(egui::DragValue::new(v).update_while_editing(false).range(1..=max)).changed();
                    ui.end_row();
                }
                for (label, v) in [(t("Dari kiri", "From left"), &mut o.num_x), (t("Dari bawah", "From bottom"), &mut o.num_y)] {
                    ui.label(label);
                    let drag = egui::DragValue::new(v).update_while_editing(false).range(0.0..=1000.0).unit();
                    changed |= ui.add(drag).changed();
                    ui.end_row();
                }
                ui.label(t("Ukuran huruf", "Font size"));
                let drag = egui::DragValue::new(&mut o.num_size).update_while_editing(false).range(4.0..=72.0).suffix(" pt");
                changed |= ui.add(drag).changed();
                ui.end_row();
            });
        }
        self.dirty |= changed;
    }

    /// Alat: pecah halaman besar ke beberapa lembar
    fn tile_window(&mut self, ui: &mut egui::Ui) {
        let t = crate::tile::Tile {
            paper: if self.o.width > 0.0 && self.o.height > 0.0 { (self.o.width, self.o.height) } else { (320.0, 450.0) },
            width: self.tile.0,
            overlap: self.tile.1,
            margin: self.tile.2,
        };
        ui.label(format!("{}: {:.0} × {:.0} mm", self.t("Kertas", "Paper"), t.paper.0, t.paper.1));
        egui::Grid::new("tile_grid").num_columns(2).show(ui, |ui| {
            let (a, b) = (self.t("Lebar poster (0 = asli)", "Poster width (0 = original)"), self.t("Sambungan", "Overlap"));
            let rows = [(a, &mut self.tile.0, 20000.0), (b, &mut self.tile.1, 100.0),
                ("Margin", &mut self.tile.2, 50.0)];
            for (label, v, max) in rows {
                ui.label(label);
                ui.add(egui::DragValue::new(v).update_while_editing(false).range(0.0..=max).unit());
                ui.end_row();
            }
        });
        let Some(input) = self.input.clone() else {
            ui.label(self.t("Buka file dulu", "Open a file first"));
            return;
        };
        let w = if t.width > 0.0 { t.width } else { self.src.0 };
        let size = (w, w * self.src.1 / self.src.0.max(1.0));
        let (_, cols, rows) = crate::tile::grid(size, t);
        ui.label(format!("{:.0} × {:.0} mm = {cols} × {rows} = {} {}", size.0, size.1, cols * rows,
            self.t("lembar per halaman", "sheets per page")));
        if ui.button("Export PDF...").clicked() {
            let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("tile.pdf");
            if let Some(output) = dialog.save_file() {
                if output == input {
                    self.status = self.t("Nama harus beda dengan file asal", "Use a different file name").into();
                } else {
                    let result = crate::tile::export(&input.to_string_lossy(), &output.to_string_lossy(), t);
                    self.status = match result {
                        Ok(()) => format!("OK: {}", output.display()),
                        Err(e) => e.to_string(),
                    };
                }
            }
        }
        ui.label(&self.status);
    }

    fn pair(&self) -> bool {
        self.both
    }

    /// Resolusi preview, tinggi hanya saat di-zoom
    fn px(&self) -> u32 {
        if self.pzoom > 1.2 { 2800 } else { 1400 }
    }

    /// Satu sisi lembar: preview asli kalau ada PDF, skema kalau belum
    fn side(&self, ui: &mut egui::Ui, p: &layout::Plan, index: usize, k: f32) {
        if self.input.is_none() {
            self.schematic(ui, p, k, index);
            return;
        }
        let Some(Some(tex)) = self.cache.get(&(self.version, index, self.px())) else {
            ui.add_sized(vec2(p.w, p.h) * k, egui::Spinner::new());
            return;
        };
        let area = ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(p.w, p.h) * k)).rect;
        if !self.numbers {
            return;
        }
        let (_, bg, _, _, _, accent) = THEMES[self.theme];
        let on = rgb(if self.theme == 0 { 0xffffff } else { bg });
        for s in &p.sheets[index] {
            let [x, y, w, h] = s.trim;
            let center = pos2(area.left() + (x + w / 2.0) * k, area.bottom() - (y + h / 2.0) * k);
            let size = w.min(h) * k * 0.14;
            ui.painter().circle_filled(center, size, rgb(accent));
            page_number(ui.painter(), center, s, size, on, &self.chosen());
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
        match crate::load(&path.to_string_lossy()) {
            Ok((_, pages)) => {
                let (w, h) = crate::source_trim(pages[0], self.o);
                self.src = (w / MM, h / MM);
                if self.input.as_ref() != Some(&path) {
                    (self.o.from, self.o.to) = (1, pages.len());
                }
                self.file_pages = pages.len();
                self.pages = pages.len();
                self.input = Some(path);
                self.sheet = 0;
                self.dirty = true;
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    fn generate(&mut self, _ctx: &egui::Context) {
        let _t = Timer("proses imposisi", std::time::Instant::now());
        self.ready = false;
        self.version += 1;
        self.cache.clear();
        self.status.clear();
        let Some(input) = self.input.clone() else { return };
        let input = input.to_string_lossy().into_owned();
        let output = temp_dir().join("preview.pdf").to_string_lossy().into_owned();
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
        match std::fs::create_dir_all(temp_dir()).map_err(Into::into).and_then(|_| run(mode)).and_then(|_| {
            if !self.sheet_on {
                return Ok(());
            }
            let pdf = temp_dir().join("preview.pdf").to_string_lossy().into_owned();
            stick::export(&pdf, &pdf, &self.sheet_stick, None)
        }) {
            Ok(()) => {
                self.ready = true;
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    /// Ambil hasil render yang sudah jadi, lalu minta yang belum ada
    fn render(&mut self, ctx: &egui::Context, total: usize) {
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
            let result = render_page(&temp_dir(), key.1 + 1, key.2).map_err(|e| e.to_string());
            let _ = tx.send((key, result));
            ctx.request_repaint();
        });
    }

    fn export(&mut self) {
        let dialog = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name("hasil.pdf");
        let Some(output) = dialog.save_file() else { return };
        if self.input.as_ref() == Some(&output) {
            self.status = self.t("Nama harus beda dengan file asal", "Use a different file name").into();
            return;
        }
        self.status = match std::fs::copy(temp_dir().join("preview.pdf"), &output) {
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
        let slots = &p.sheets[index];
        for s in slots {
            let [x, y, w, h] = s.trim;
            let r = Rect::from_two_pos(at(x, y), at(x + w, y + h));
            painter.rect(r, 0.0, Color32::from_rgb(236, 237, 240), Stroke::new(1.0_f32, edge));
            page_number(&painter, r.center(), s, r.width().min(r.height()) * 0.28, ink, &self.chosen());
        }
        if self.o.marks {
            for [a, b, c, d] in layout::marks(slots, self.o.bleed, self.o.mark_off, self.o.mark_len) {
                painter.line_segment([at(a, b), at(c, d)], Stroke::new(1.0_f32, Color32::BLACK));
            }
        }
    }
}

/// Nomor halaman; diputar 180 derajat kalau dicetak kebalik
fn page_number(painter: &egui::Painter, center: egui::Pos2, slot: &layout::Slot, size: f32, color: Color32, map: &[usize]) {
    let label = slot.page.map_or("-".to_string(), |n| (map.get(n).copied().unwrap_or(n) + 1).to_string());
    let galley = painter.layout_no_wrap(label, FontId::proportional(size), color);
    let half = galley.size() / 2.0;
    let angle = if slot.flip { std::f32::consts::PI } else { 0.0 };
    let pos = if slot.flip { center + half } else { center - half };
    painter.add(egui::epaint::TextShape::new(pos, galley, color).with_angle(angle));
}

type RenderResult = Result<egui::ColorImage, String>;
/// (file PDF, halaman mulai 0, sisi terpanjang dalam piksel, tempat balasan)
type Job = (PathBuf, usize, i32, Sender<RenderResult>);

/// Cari libpdfium di samping program, di ~/.local/lib, lalu di sistem
fn open_pdfium() -> Result<Pdfium, String> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        dirs.push(dir.join("lib"));
        dirs.push(dir);
    }
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    dirs.push(home.join(".local/lib/quick-imposing"));
    for dir in dirs {
        let file = Pdfium::pdfium_platform_library_name_at_path(&dir);
        if file.exists() {
            return Pdfium::bind_to_library(&file).map(Pdfium::new).map_err(|e| e.to_string());
        }
    }
    Pdfium::bind_to_system_library()
        .map(Pdfium::new)
        .map_err(|_| "libpdfium tidak ditemukan".to_string())
}

fn rasterize(pdfium: &Pdfium, path: &Path, page: usize, px: i32) -> RenderResult {
    let text = |e: PdfiumError| e.to_string();
    let document = pdfium.load_pdf_from_file(path, None).map_err(text)?;
    let page = document.pages().get(page as _).map_err(text)?;
    let config = PdfRenderConfig::new().set_target_width(px).set_maximum_height(px);
    let bitmap = page.render_with_config(&config).map_err(text)?;
    let size = [bitmap.width() as usize, bitmap.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, &bitmap.as_rgba_bytes()))
}

/// PDFium tidak aman dipakai banyak thread, jadi semua render lewat satu thread
fn renderer() -> &'static Mutex<Sender<Job>> {
    static WORKER: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || {
            let pdfium = open_pdfium();
            for (path, page, px, reply) in rx {
                let result = match &pdfium {
                    Ok(pdfium) => rasterize(pdfium, &path, page, px),
                    Err(e) => Err(e.clone()),
                };
                let _ = reply.send(result);
            }
        });
        Mutex::new(tx)
    })
}

fn render_page(dir: &Path, page: usize, px: u32) -> Res<egui::ColorImage> {
    let _t = Timer("render preview", std::time::Instant::now());
    render_file(dir.join("preview.pdf"), page, px)
}

fn render_file(path: PathBuf, page: usize, px: u32) -> Res<egui::ColorImage> {
    let (reply, answer) = channel();
    renderer()
        .lock()
        .map_err(|_| "renderer rusak")?
        .send((path, page - 1, px as i32, reply))?;
    Ok(answer.recv()??)
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_theme(ctx, self.theme);
        self.updater.banner(ctx, self.en);
        let (_, bg, _, text, _, accent) = THEMES[self.theme];
        let on = rgb(if self.theme == 0 { 0xffffff } else { bg });
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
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

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let uri = format!("bytes://logo{}.svg", self.theme);
                ctx.include_bytes(uri.clone(), self.logos[self.theme].clone());
                let size = vec2(222.0, 40.0);
                let px = size * ctx.pixels_per_point() * 2.0;
                let hint = egui::load::SizeHint::Size(px.x.round() as u32, px.y.round() as u32);
                if let Ok(egui::load::TexturePoll::Ready { texture }) =
                    ctx.try_load_texture(&uri, egui::TextureOptions::LINEAR, hint)
                {
                    ui.add(egui::Image::new(texture).fit_to_exact_size(size));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ctx.zoom_factor() != self.zoom {
                        self.zoom = ctx.zoom_factor();
                        self.save_config();
                    }
                    if ui.button(self.t("Tambah file", "Add file")).clicked() {
                        if let Some(f) = rfd::FileDialog::new().add_filter("PDF / JPG / PNG", &["pdf", "jpg", "jpeg", "png"]).pick_file() {
                            self.load_file(f);
                        }
                    }
                    if let Some(path) = self.input.clone() {
                        if ui.button(self.t("Muat ulang", "Reload")).clicked() {
                            self.load_file(path);
                        }
                    }
                    if let Some(f) = &self.input {
                        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        ui.add(egui::Label::new(name).truncate());
                    }
                });
            });
            ui.add_space(6.0);
            ui.separator();
            ui.horizontal(|ui| {
                for (kind, name) in [(Kind::Nup, "N-Up"), (Kind::Repeat, "Step & Repeat"), (Kind::Saddle, "Saddle Stitch"),
                    (Kind::Perfect, "Perfect Bound"), (Kind::Stack, "Cut & Stack")] {
                    let selected = self.kind == kind;
                    let label = egui::RichText::new(name).color(if selected { on } else { rgb(text) });
                    let fill = if selected { rgb(accent) } else { Color32::TRANSPARENT };
                    if ui.add(egui::Button::new(label).fill(fill).stroke(Stroke::NONE)).clicked() && !selected {
                        self.kind = kind;
                        self.sheet = 0;
                        changed = true;
                    }
                }
                ui.menu_button("Tools", |ui| {
                    if ui.button(self.t("Hitungan bahan...", "Paper estimate...")).clicked() {
                        self.tools = true;
                        ui.close_menu();
                    }
                    if ui.button(self.t("Nomor & teks...", "Text & numbers...")).clicked() {
                        self.number_open = true;
                        ui.close_menu();
                    }
                    if ui.button("Tile poster...").clicked() {
                        self.tile_open = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button("Preset", |ui| changed |= self.preset_menu(ui));
                    ui.menu_button(self.t("Pengaturan", "Settings"), |ui| self.settings_menu(ui, ctx));
                });
            });
            ui.add_space(4.0);
        });

        egui::SidePanel::left("opsi").exact_width(280.0).resizable(false).show(ctx, |ui| {
            egui::TopBottomPanel::bottom("export").show_inside(ui, |ui| {
                ui.add_space(10.0);
                let export = egui::Button::new(egui::RichText::new("Export PDF").strong().color(on))
                    .fill(rgb(accent))
                    .min_size(vec2(ui.available_width() - 8.0, 38.0));
                if ui.add_enabled(self.ready && !self.dirty, export).clicked() {
                    self.export();
                }
                ui.vertical_centered(|ui| {
                    if self.input.is_none() {
                        ui.label(self.t("Buka PDF dulu", "Open a PDF first"));
                    }
                    ui.label(&self.status);
                });
            });
            egui::ScrollArea::vertical().show(ui, |ui| {
                let saddle = self.folded();
                let group = |title: &str, id: &str, open: bool| {
                    egui::CollapsingHeader::new(egui::RichText::new(title).strong()).id_salt(id).default_open(open)
                };
                // baris "label + angka mm"
                let mm = |ui: &mut egui::Ui, label: &str, v: &mut f32, min: f32, max: f32| {
                    ui.label(label);
                    let drag = egui::DragValue::new(v).update_while_editing(false).range(min..=max).speed(0.1).max_decimals(2).unit();
                    let changed = ui.add(drag).changed();
                    ui.end_row();
                    changed
                };
                ui.add_space(4.0);
                group(self.t("Kertas & ukuran", "Paper & size"), "kertas", true).show(ui, |ui| {
                    let title = self.t("Kertas cetak", "Print sheet");
                    changed |= size_picker(ui, title, PAPERS, &mut self.o.width, &mut self.o.height, &mut self.custom_paper, (320.0, 450.0), self.en, "kertas", &mut self.sizes[0], &mut self.size_names[0]);
                    let title = self.t("Ukuran jadi", "Finished size");
                    changed |= size_picker(ui, title, ITEMS, &mut self.o.item_w, &mut self.o.item_h, &mut self.custom_item, (148.0, 210.0), self.en, "jadi", &mut self.sizes[1], &mut self.size_names[1]);
                    ui.horizontal(|ui| {
                        ui.label(self.t("Jumlah halaman", "Page count"));
                        let drag = egui::DragValue::new(&mut self.pages).update_while_editing(false).range(1..=2000);
                        changed |= ui.add_enabled(self.input.is_none(), drag).changed();
                    });
                    if self.input.is_some() {
                        ui.horizontal(|ui| {
                            ui.label(self.t("Dari hal.", "From page"));
                            changed |= ui.add(egui::DragValue::new(&mut self.o.from).update_while_editing(false).range(1..=self.file_pages)).changed();
                            ui.label(self.t("sampai", "to"));
                            changed |= ui.add(egui::DragValue::new(&mut self.o.to).update_while_editing(false).range(self.o.from..=self.file_pages)).changed();
                        });
                    }
                });
                group(self.t("Susunan", "Layout"), "susunan", true).show(ui, |ui| {
                    if saddle {
                        ui.label(self.t("Halaman per sisi", "Pages per side"));
                        ui.horizontal(|ui| {
                            for (n, label) in [(0, "Auto"), (2, "2-Up"), (4, "4-Up"), (8, "8-Up")] {
                                changed |= ui.selectable_value(&mut self.o.up, n, label).changed();
                            }
                        });
                        if self.kind == Kind::Perfect {
                            ui.label(self.t("Halaman per katern (2-Up)", "Pages per section (2-Up)"));
                            ui.horizontal(|ui| {
                                for n in [8, 16, 32] {
                                    changed |= ui.selectable_value(&mut self.section, n, n.to_string()).changed();
                                }
                            });
                        }
                        ui.separator();
                        let (all, body, cover) = (self.t("Semua", "All"), self.t("Isi", "Body"), "Cover");
                        ui.label(self.t("Pisahkan cover", "Separate cover"));
                        ui.horizontal(|ui| {
                            for (i, label) in [all, body, cover].into_iter().enumerate() {
                                if ui.selectable_value(&mut self.o.part, i, label).changed() {
                                    self.sheet = 0;
                                    changed = true;
                                }
                            }
                        });
                        if self.o.part != 0 {
                            let (two, one) = (self.t("Bolak-balik (2+2)", "Two-sided (2+2)"), self.t("Satu muka (1+1)", "One-sided (1+1)"));
                            ui.horizontal(|ui| {
                                changed |= ui.selectable_value(&mut self.o.cover_single, false, two).changed();
                                changed |= ui.selectable_value(&mut self.o.cover_single, true, one).changed();
                            });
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
                    ui.horizontal(|ui| {
                        changed |= ui.selectable_value(&mut self.o.duplex, false, one).changed();
                        changed |= ui.selectable_value(&mut self.o.duplex, true, two).changed();
                    });
                    let label = self.t("Kolom/baris otomatis", "Auto columns/rows");
                    changed |= ui.checkbox(&mut self.auto_grid, label).changed();
                    if self.auto_grid {
                        if let Ok(p) = plan(self.cfg(), self.chosen().len(), self.src) {
                            let got = self.t("Dapat per lembar", "Per sheet");
                            ui.label(format!("{got}: {} × {} = {}", p.cols, p.rows, p.cols * p.rows));
                        }
                        return;
                    }
                    ui.horizontal(|ui| {
                        ui.label(self.t("Kolom", "Columns"));
                        changed |= ui.add(egui::DragValue::new(&mut self.cols).update_while_editing(false).range(1..=12)).changed();
                        ui.label(self.t("Baris", "Rows"));
                        changed |= ui.add(egui::DragValue::new(&mut self.rows).update_while_editing(false).range(1..=12)).changed();
                    });
                });
                group(self.t("Margin & jarak", "Margins & gaps"), "margin", false).show(ui, |ui| {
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
                            ui.add_space(52.0); // kira-kira di tengah empat kolom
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
                group("Bleed", "bleed", false).show(ui, |ui| {
                    egui::Grid::new("bleed_grid").num_columns(2).show(ui, |ui| {
                        changed |= mm(ui, "Bleed", &mut self.o.bleed, 0.0, 20.0);
                    });
                    let (file, grow) = (self.t("Sudah ada di file", "Already in file"), self.t("Perbesar", "Enlarge"));
                    let mut source = if self.o.mirror { 2 } else if self.o.make_bleed { 1 } else { 0 };
                    ui.horizontal(|ui| {
                        for (i, label) in [file, grow, "Mirror"].into_iter().enumerate() {
                            if ui.selectable_value(&mut source, i, label).changed() {
                                self.o.make_bleed = i == 1;
                                self.o.mirror = i == 2;
                                changed = true;
                            }
                        }
                    });
                    if let Some(path) = &self.input {
                        if ui.button(self.t("Deteksi bleed file", "Detect file bleed")).clicked() {
                            let item = (self.o.item_w, self.o.item_h);
                            match crate::detect_bleed(&path.to_string_lossy(), item) {
                                Some(b) => {
                                    (self.o.bleed, self.o.make_bleed, self.o.mirror) = (b, false, false);
                                    self.status = format!("Bleed: {b} mm");
                                    changed = true;
                                }
                                None => {
                                    self.status = self.t("Tidak terbaca: pilih Ukuran jadi dulu",
                                        "Not found: choose a Finished size first").into();
                                }
                            }
                        }
                        ui.label(&self.status);
                    }
                    let mut keep = !self.o.stretch;
                    let label = self.t("Proporsional", "Keep proportions");
                    if ui.checkbox(&mut keep, label).changed() {
                        self.o.stretch = !keep;
                        changed = true;
                    }
                });
                group(self.t("Tanda potong", "Crop marks"), "tanda", false).show(ui, |ui| {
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
        if self.dirty && !ctx.input(|i| i.pointer.any_down()) {
            self.dirty = false;
            if let Some(path) = self.input.clone() {
                let sheet = self.sheet;
                self.open(path);
                self.sheet = sheet;
                self.dirty = false;
            }
            let total = plan(self.cfg(), self.chosen().len(), self.src).map_or(1, |p| p.sheets.len());
            self.sheet = self.sheet.min(total - 1);
            self.generate(ctx);
        }

        let p = plan(self.cfg(), self.chosen().len(), self.src);
        let total = p.as_ref().map_or(1, |p| p.sheets.len());
        self.sheet = self.sheet.min(total - 1);

        egui::TopBottomPanel::bottom("nav").show_separator_line(false).show(ctx, |ui| {
            ui.add_space(4.0);
            let pad = ((ui.available_width() - self.bars[0]) / 2.0).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                let start = ui.cursor().left();
                let saddle = self.folded();
                if ui.button("|<").clicked() {
                    self.sheet = 0;
                }
                if ui.button("<").clicked() {
                    self.sheet = self.sheet.saturating_sub(if self.pair() { 2 } else { 1 });
                }
                let (n, all) = if self.two_sided() { (self.sheet / 2 + 1, total.div_ceil(2)) } else { (self.sheet + 1, total) };
                let label = egui::Label::new(format!("{} {n} / {all}", self.t("Lembar", "Sheet")));
                ui.add_sized([130.0, 28.0], label);
                if ui.button(">").clicked() {
                    self.sheet = (self.sheet + if self.pair() { 2 } else { 1 }).min(total - 1);
                }
                if ui.button(">|").clicked() {
                    self.sheet = total - 1;
                }
                if saddle && !self.both {
                    let side = if self.sheet % 2 == 0 { self.t("Sisi depan", "Front side") }
                        else { self.t("Sisi belakang", "Back side") };
                    if ui.add_sized([120.0, 28.0], egui::Button::new(side)).clicked() {
                        self.sheet = (self.sheet ^ 1).min(total - 1);
                    }
                }
                self.bars[0] = ui.min_rect().right() - start;
            });
            let pad = ((ui.available_width() - self.bars[1]) / 2.0).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                let start = ui.cursor().left();
                if ui.button("−").clicked() {
                    self.pzoom = (self.pzoom / 1.25).max(1.0);
                }
                ui.add_sized([52.0, 28.0], egui::Label::new(format!("{:.0}%", self.pzoom * 100.0)));
                if ui.button("+").clicked() {
                    self.pzoom = (self.pzoom * 1.25).min(8.0);
                }
                if ui.button(self.t("Pas", "Fit")).clicked() {
                    self.pzoom = 1.0;
                }
                {
                    let label = self.t("Dua sisi", "Both sides");
                    ui.checkbox(&mut self.both, label);
                }
                if self.input.is_some() {
                    let label = self.t("Nomor halaman", "Page numbers");
                    ui.checkbox(&mut self.numbers, label);
                }
                self.bars[1] = ui.min_rect().right() - start;
            });
            if let Ok(p) = &p {
                let mut info = format!("{} {} × {} · {} {:.1}%", self.t("Susunan", "Layout"), p.cols, p.rows,
                    self.t("Skala", "Scale"), p.scale * 100.0);
                let blanks = (p.sheets.len() * p.sheets[0].len()).saturating_sub(self.chosen().len());
                if self.folded() && blanks > 0 {
                    info += &format!(" · {} {blanks}", self.t("Halaman kosong:", "Blank pages:"));
                }
                ui.vertical_centered(|ui| ui.label(info));
            }
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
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
            let avail = ui.available_size() - vec2(16.0 * n, 44.0);
            let k = (avail.x / (p.w * n)).min(avail.y / p.h).max(0.05) * self.pzoom;
            let pad = ((avail - vec2(p.w * n, p.h) * k) / 2.0).max(vec2(0.0, 0.0));
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(pad.y);
                ui.horizontal(|ui| {
                    ui.add_space(pad.x);
                    for index in shown {
                        ui.vertical(|ui| {
                            if self.pair() {
                                let name = if !self.two_sided() {
                                    format!("{} {}", self.t("Lembar", "Sheet"), index + 1)
                                } else if index % 2 == 0 {
                                    self.t("Depan", "Front").to_string()
                                } else {
                                    self.t("Belakang", "Back").to_string()
                                };
                                ui.label(name);
                            }
                            self.side(ui, &p, index, k);
                        });
                    }
                });
            });
        });

        // jendela alat mengambang di atas tampilan utama
        let mut open = self.tools;
        egui::Window::new(self.t("Hitungan bahan", "Paper estimate"))
            .id(egui::Id::new("jendela_bahan"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(320.0)
            .default_pos(pos2(360.0, 140.0))
            .show(ctx, |ui| self.estimate(ui));
        self.tools = open;
        let mut open = self.number_open;
        egui::Window::new(self.t("Nomor & teks", "Text & numbers"))
            .id(egui::Id::new("jendela_nomor"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(pos2(340.0, 90.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.number_window(ui));
            });
        self.number_open = open;
        let mut open = self.tile_open;
        egui::Window::new("Tile poster")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(pos2(380.0, 160.0))
            .show(ctx, |ui| self.tile_window(ui));
        self.tile_open = open;
    }
}

pub fn start() -> Res<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 700.0]).with_app_id("quick-imposing")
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
