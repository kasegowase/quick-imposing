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
mod sidebar;
mod footer;
mod header;
mod preview;
mod number;
mod ticket;
mod tools;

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
    alert: Option<String>, // pesan peringatan
    neutral_marks: bool, // tanda potong di mode netral, awalnya mati
    sel: std::collections::BTreeSet<usize>, // halaman yang diblok di filmstrip
    anchor: usize, // awal blok Shift+klik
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
    data_open: bool, // jendela Data merge
    sheet_on: bool,
    sheet_stick: Stick,
    numbered_from: Option<PathBuf>, // file asli sebelum diberi nomor
    edited_from: Option<PathBuf>, // file asli sebelum diubah Page tools
    pt: pages::PageTools,
    thumb_width: f32,
    side_chosen: f32, // lebar panel kiri pilihan pengguna, 0 = otomatis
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
    live_stick: Option<Stick>,    // nomor contoh yang sedang ditampilkan di preview
    applied_stick: Option<Stick>, // setelan nomor yang sudah dipakai ke file
    preview_sample: bool,         // PDF preview berisi nomor contoh, jangan diexport
    ticket: Option<crate::ticket::Ticket>,
    ticket_row: usize, // baris CSV yang sedang dilihat
    live_ticket: Option<(crate::ticket::Ticket, usize)>, // contoh tiket di preview
    ticket_applied: bool, // file yang sedang disusun hasil tiket
    font_list: Option<Vec<crate::fonts::Entry>>, // dibaca saat pertama dibutuhkan
    font_pick: Option<usize>, // kolom yang sedang memilih font sistem
    font_query: String,
    ticket_sel: usize, // kolom yang setelannya sedang ditampilkan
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
        Self {
            version: 0, cache: HashMap::new(), pending: None, tx, rx,
            input: None, src: (148.0, 210.0), pages: 16, kind: Kind::Nup, film_open: false, neutral: true, alert: None, neutral_marks: false, sel: Default::default(), anchor: 0, manual_on: false, manual: Default::default(), manual_per: 0, manual_pos: None,
            custom_paper: true, custom_item: false, cols: 2, rows: 2, auto_grid: true, gap: 4.0,
            saddle_gap: 0.0, section: 16, numbers: false, scroll: 0.0, pzoom: 1.0,
            zoom: saved.split_whitespace().nth(2).and_then(|z| z.parse().ok()).unwrap_or(1.3),
            o: Opts { width: 480.0, height: 320.0, item_w: 0.0, item_h: 0.0, stretch: false,
                bleed: 0.0, make_bleed: false, margin: 8.0, marks: true, mirror: false, edge: 0.0, section: 0, num_on: false, num_start: 1, num_count: 100, num_digits: 4,
                num_x: 5.0, num_y: 5.0, num_size: 10.0, num_label: true, part: 0, cover_single: false, cover_fill: false, spine: 0.0, duplex: false, from: 1, to: 0, reg: false, colorbar: false, info: false, up: 0, margin_top: None, margin_bottom: None,
                margin_left: None, margin_right: None, fold_gap: 6.0, creep: 0.0, shift_x: 0.0, shift_y: 0.0, mark_len: 5.0, mark_off: 2.0, mark_w: 0.25 },
            en: saved.contains("en"), theme: saved.split_whitespace().nth(1).and_then(|t| t.parse().ok()).unwrap_or(1).min(4),
            bars: [0.0; 2],
            status: String::new(), dirty: false, ready: false, sheet: 0, both: true, logos: logos(), file_pages: 0, spine: 3.0, qty: 100, waste: 5.0, preset_name: String::new(), presets: list_presets(),
            confirm_delete: None, tools: false, sizes: [load_sizes("kertas"), load_sizes("jadi")], size_names: Default::default(), updater: crate::update::Updater::new(update_off()), tile_open: false, tile: (0.0, 10.0, 5.0), stick: Stick::default(), number_open: false, number_tab: 0, data_open: false, sheet_on: false,
            sheet_stick: Stick { anchor: 3, x: 3.0, y: 3.0, size: 8.0, digits: 2, ..Stick::default() },
            numbered_from: None, edited_from: None, pt: Default::default(),
            thumb_width: std::fs::read_to_string(thumb_file()).ok().and_then(|w| w.trim().parse().ok()).unwrap_or(150.0),
            side_chosen: std::fs::read_to_string(side_file()).ok().and_then(|w| w.trim().parse().ok()).unwrap_or(0.0),
            thumbs: HashMap::new(), thumb_busy: false, thumb_tx, thumb_rx, menu: false, preset_open: false, settings_open: false, menu_anchor: Rect::NOTHING, link: true, focus: None, margins: [0.0; 4],
            page_sizes: Vec::new(), bleed_status: String::new(), gen_busy: false, gen_tx, gen_rx,
            ready_pdf: None, stale_pdfs: Vec::new(), numbered_tmp: None,
            stamp_seq: 0, live_stick: None, applied_stick: None, preview_sample: false,
            ticket: None, ticket_row: 0, live_ticket: None, ticket_applied: false,
            font_list: None, font_pick: None, font_query: String::new(), ticket_sel: 0,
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

    /// Buka file dari awal (rentang halaman direset, isi file dibaca ulang)
    fn load_file(&mut self, path: PathBuf) {
        self.sel.clear();
        self.pt.forget_pick();
        self.anchor = 0;
        if let Some(old) = self.numbered_tmp.take() {
            if old != path {
                self.stale_pdfs.push(old);
            } else {
                self.numbered_tmp = Some(old);
            }
        }
        self.input = None;
        self.numbered_from = None;
        self.ticket_applied = false;
        self.page_sizes.clear();
        self.bleed_status.clear();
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
                ("mark_len", &mut o.mark_len), ("mark_off", &mut o.mark_off), ("mark_w", &mut o.mark_w), ("edge", &mut o.edge),
                ("gap", &mut self.gap), ("saddle_gap", &mut self.saddle_gap), ("spine", &mut self.spine),
                ("top", top), ("bottom", bottom), ("left", left), ("right", right)],
            vec![("part", &mut o.part), ("up", &mut o.up), ("cols", &mut self.cols),
                ("rows", &mut self.rows), ("section", &mut self.section)],
            vec![("stretch", &mut o.stretch), ("make_bleed", &mut o.make_bleed), ("mirror", &mut o.mirror),
                ("marks", &mut o.marks), ("reg", &mut o.reg), ("colorbar", &mut o.colorbar),
                ("info", &mut o.info), ("cover_single", &mut o.cover_single), ("cover_fill", &mut o.cover_fill), ("duplex", &mut o.duplex),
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
        self.preview_reset();
        self.pages = 16;
        self.file_pages = 0;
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

    fn pair(&self) -> bool {
        !self.neutral && self.both
    }

    /// Resolusi preview, tinggi hanya saat di-zoom
    fn px(&self) -> u32 {
        if self.pzoom > 1.2 { 2800 } else { 1400 }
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
            duplex: o.duplex, front_only: cover && o.cover_single, cover_fill: cover && o.cover_fill,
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
                        self.input = Some(path);
                self.sheet = 0;
                self.dirty = true;
                self.status.clear();
            }
            Err(e) => {
                self.pages = 16;
                self.file_pages = 0;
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
        if self.pending.is_none()
            && !self.thumb_busy
            && !self.gen_busy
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

        self.header(ctx);

        self.tools_popup(ctx);

        let (compact, _, _) = panel_widths(ctx.screen_rect().width());
        let opsi_w = side_width(ctx.screen_rect().width(), self.side_chosen);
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

        self.footer(ctx, &p0, total0, compact, opsi_w, opsi_pad_x);

        changed |= self.sidebar(ctx, compact, opsi_w, opsi_pad_x);

        self.dirty |= changed;
        // Tab Halaman terbuka = preview utama menampilkan contoh nomor
        if !ctx.input(|i| i.pointer.any_down()) {
            let applied = self.numbered_from.is_some() && self.applied_stick.as_ref() == Some(&self.stick);
            let want = (self.number_open && self.number_tab == 0 && self.input.is_some() && !applied)
                .then(|| self.stick.clone());
            if want != self.live_stick {
                self.live_stick = want;
                self.dirty = true;
            }
            // Jendela Data merge terbuka di tampilan satu halaman = contoh satu baris data
            let ready = self.data_open && self.neutral && self.input.is_some()
                && (1..=2).contains(&self.file_pages) && !(self.ticket_applied && self.numbered_from.is_some());
            let want = self.ticket.clone().filter(|_| ready).map(|t| (t, self.ticket_row));
            if want != self.live_ticket {
                // selama contoh masih tampil, sisi yang sedang dilihat jangan dipindah
                if want.is_none() {
                    self.sheet = 0;
                }
                self.live_ticket = want;
                self.dirty = true;
            }
        }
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

        self.preview_panel(ctx, compact);

        self.manual_windows(ctx);

        self.tool_windows(ctx);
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
        install_tool_font(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(app.zoom);
        Ok(Box::new(app))
    }))
        .map_err(|e| e.to_string().into())
}
