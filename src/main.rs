#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use clap::{Args, Parser, Subcommand};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use std::error::Error;

mod gui;
mod images;
mod tile;
mod stick;
mod ticket;
mod code128;
mod barcode;
mod fonts;
mod units;
mod layout;
mod manual;
mod pages;
mod update;
use layout::{plan, Cfg, Kind};

type Res<T> = Result<T, Box<dyn Error>>;
const MM: f32 = 72.0 / 25.4;

#[derive(Parser)]
#[command(about = "Imposisi PDF sederhana")]
struct Cli {
    #[command(subcommand)]
    mode: Mode,
}

#[derive(Args, Clone, Copy)]
struct Opts {
    /// Lebar kertas (mm). 0 = otomatis (booklet) / A3+ (nup)
    #[arg(long, default_value_t = 0.0)]
    width: f32,
    #[arg(long, default_value_t = 0.0)]
    height: f32,
    /// Ukuran jadi per halaman (mm). 0 = ikut file
    #[arg(long, default_value_t = 0.0)]
    item_w: f32,
    #[arg(long, default_value_t = 0.0)]
    item_h: f32,
    /// Tarik gambar memenuhi ukuran jadi (tidak proporsional)
    #[arg(long)]
    stretch: bool,
    /// Bleed (mm)
    #[arg(long, default_value_t = 0.0)]
    bleed: f32,
    /// File belum punya bleed: buat dengan memperbesar gambar
    #[arg(long)]
    make_bleed: bool,
    /// Margin kertas (mm)
    #[arg(long, default_value_t = 0.0)]
    margin: f32,
    /// Panjang tanda potong (mm)
    #[arg(long, default_value_t = 5.0)]
    mark_len: f32,
    /// Jarak tanda potong dari garis potong (mm)
    #[arg(long, default_value_t = 2.0)]
    mark_off: f32,
    /// Bleed dibuat dengan memantulkan tepi halaman
    #[arg(long)]
    mirror: bool,
    /// Mirror: potong tepi file sebesar ini (mm), sisanya ditarik ke ukuran asal lalu dicerminkan
    #[arg(long, default_value_t = 0.0)]
    edge: f32,
    /// Halaman per katern untuk perfect bound (0 = saddle stitch)
    #[arg(long, default_value_t = 0)]
    section: usize,
    /// Creep per lembar (mm), untuk saddle stitch dan perfect bound
    #[arg(long, default_value_t = 0.0)]
    creep: f32,
    /// Geser isi ke kanan (mm), negatif = ke kiri
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    shift_x: f32,
    /// Geser isi ke atas (mm), negatif = ke bawah
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    shift_y: f32,
    /// Ruang potong antar pasangan halaman di katern lipat (mm)
    #[arg(long, default_value_t = 6.0)]
    fold_gap: f32,
    /// Margin per sisi (mm), kalau kosong ikut --margin
    #[arg(long)]
    margin_top: Option<f32>,
    #[arg(long)]
    margin_bottom: Option<f32>,
    #[arg(long)]
    margin_left: Option<f32>,
    #[arg(long)]
    margin_right: Option<f32>,
    /// Halaman per sisi di katern lipat: 0 = otomatis, 2, 4, atau 8
    #[arg(long, default_value_t = 0)]
    up: usize,
    /// Halaman pertama yang dipakai
    #[arg(long, default_value_t = 1)]
    from: usize,
    /// Halaman terakhir (0 = sampai akhir)
    #[arg(long, default_value_t = 0)]
    to: usize,
    /// Tanda registrasi
    #[arg(long)]
    reg: bool,
    /// Color bar CMYK
    #[arg(long)]
    colorbar: bool,
    /// Nama file dan nomor lembar di margin atas
    #[arg(long)]
    info: bool,
    /// Tebal tanda potong (pt), 0.25 = hairline
    #[arg(long, default_value_t = 0.25)]
    mark_w: f32,
    /// 0 = semua halaman, 1 = isi saja, 2 = cover saja
    #[arg(long, default_value_t = 0)]
    part: usize,
    /// Cover satu muka (ambil halaman pertama dan terakhir saja)
    #[arg(long)]
    cover_single: bool,
    /// cover digandakan sebanyak yang muat di lembar
    #[arg(long)]
    cover_fill: bool,
    /// Tebal punggung cover (mm)
    #[arg(long, default_value_t = 0.0)]
    spine: f32,
    /// Cetak bolak-balik untuk nup
    #[arg(long)]
    duplex: bool,
    /// Nomorator di Step & Repeat
    #[arg(long)]
    num_on: bool,
    #[arg(long, default_value_t = 1)]
    num_start: usize,
    /// Jumlah nomor yang dicetak
    #[arg(long, default_value_t = 100)]
    num_count: usize,
    #[arg(long, default_value_t = 4)]
    num_digits: usize,
    /// Posisi nomor dari kiri bawah hasil jadi (mm)
    #[arg(long, default_value_t = 5.0)]
    num_x: f32,
    #[arg(long, default_value_t = 5.0)]
    num_y: f32,
    #[arg(long, default_value_t = 10.0)]
    num_size: f32,
    /// Awali nomor dengan "No. "
    #[arg(long)]
    num_label: bool,
    /// Tambah tanda potong
    #[arg(long)]
    marks: bool,
}

#[derive(Subcommand)]
enum Mode {
    /// Saddle stitch (jilid tengah)
    #[command(alias = "booklet")]
    SaddleStitch {
        input: String,
        output: String,
        /// Jarak di lipatan (mm)
        #[arg(long, default_value_t = 0.0)]
        gap: f32,
        #[command(flatten)]
        o: Opts,
    },
    /// Susun banyak halaman dalam satu lembar
    Nup {
        input: String,
        output: String,
        #[arg(long, default_value_t = 2)]
        cols: usize,
        #[arg(long, default_value_t = 2)]
        rows: usize,
        /// Jarak antar item (mm), minimal 2x bleed
        #[arg(long, default_value_t = 0.0)]
        gap: f32,
        /// Cut and stack
        #[arg(long)]
        stack: bool,
        /// Step and repeat (--cols 0 = otomatis)
        #[arg(long)]
        repeat: bool,
        #[command(flatten)]
        o: Opts,
    },
}

/// Halaman asal yang sudah dibungkus jadi Form XObject
#[derive(Clone, Copy)]
struct Page {
    id: ObjectId,
    w: f32,
    h: f32,
}

fn num(o: &Object) -> f32 {
    match o {
        Object::Integer(i) => *i as f32,
        Object::Real(r) => *r as f32,
        _ => 0.0,
    }
}

/// Cari atribut halaman, termasuk yang diwarisi dari Parent
fn inherited(doc: &Document, mut id: ObjectId, key: &[u8]) -> Option<Object> {
    loop {
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(value) = dict.get(key) {
            return doc.dereference(value).ok().map(|(_, o)| o.clone());
        }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
}

/// Ambil (bbox, rotasi, lebar, tinggi) halaman PDF tanpa membangun Form XObject
fn page_metrics(doc: &Document, page: ObjectId) -> Res<([f32; 4], i32, f32, f32)> {
    let boxed = inherited(doc, page, b"CropBox")
        .or_else(|| inherited(doc, page, b"MediaBox"))
        .ok_or("halaman tanpa MediaBox")?;
    let b: Vec<f32> = boxed.as_array()?.iter().map(num).collect();
    if b.len() < 4 {
        return Err("MediaBox tidak valid".into());
    }
    let (x0, y0) = (b[0].min(b[2]), b[1].min(b[3]));
    let (x1, y1) = (b[0].max(b[2]), b[1].max(b[3]));
    let rotate = inherited(doc, page, b"Rotate").map_or(0, |o| num(&o) as i32);
    let (w, h) = match rotate.rem_euclid(360) {
        90 | 270 => (y1 - y0, x1 - x0),
        _ => (x1 - x0, y1 - y0),
    };
    Ok(([x0, y0, x1, y1], rotate, w, h))
}

fn to_xobject(doc: &mut Document, page: ObjectId) -> Res<Page> {
    let ([x0, y0, x1, y1], rotate, w, h) = page_metrics(doc, page)?;

    // Geser ke titik (0,0) sekaligus terapkan rotasi halaman
    let m = match rotate.rem_euclid(360) {
        90 => [0.0, -1.0, 1.0, 0.0, -y0, x1],
        180 => [-1.0, 0.0, 0.0, -1.0, x1, y1],
        270 => [0.0, 1.0, -1.0, 0.0, y1, -x0],
        _ => [1.0, 0.0, 0.0, 1.0, -x0, -y0],
    };
    let resources = inherited(doc, page, b"Resources")
        .unwrap_or_else(|| Object::Dictionary(Dictionary::new()));
    let content = doc.get_page_content(page)?;
    let group = doc.get_dictionary(page)?.get(b"Group").ok().cloned();
    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Form",
        "BBox" => vec![x0.into(), y0.into(), x1.into(), y1.into()],
        "Matrix" => m.iter().map(|&v| Object::from(v)).collect::<Vec<_>>(),
        "Resources" => resources,
    };
    // tanpa ini transparansi dan blend mode bisa berubah warnanya
    if let Some(group) = group {
        dict.set("Group", group);
    }
    let id = doc.add_object(Stream::new(dict, content));
    Ok(Page { id, w, h })
}

/// Satu lembar hasil cetak
#[derive(Default)]
struct Sheet {
    size: Option<(f32, f32)>, // kalau beda dari ukuran lembar lain
    ops: String,
    xobjects: Dictionary,
}

/// Ukuran potong dalam pt dari dimensi halaman (w, h) pt (tanpa bleed bawaan file)
fn trim_from_pt(w: f32, h: f32, o: Opts) -> (f32, f32) {
    let b = if o.make_bleed || o.mirror { 0.0 } else { o.bleed * MM };
    ((w - 2.0 * b).max(1.0), (h - 2.0 * b).max(1.0))
}

/// Ukuran potong halaman asal dalam pt (tanpa bleed bawaan file)
fn source_trim(p: Page, o: Opts) -> (f32, f32) {
    trim_from_pt(p.w, p.h, o)
}

impl Sheet {
    fn place(&mut self, p: Page, t: [f32; 4], clip: [f32; 4], rot: bool, shift: [f32; 2], flip: bool, o: Opts,
        edit: Option<(u16, bool, Option<manual::Fit>)>) {
        let b = o.bleed * MM;
        let [x, y, mut w, mut h] = t;
        // putar 90/270: isi dipaskan ke kotak yang sisinya ditukar, jadi mengecil, tidak terpotong
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        if edit.is_some_and(|(deg, ..)| deg % 180 == 90) {
            (w, h) = (h, w);
        }
        let (x, y) = (cx - w / 2.0, cy - h / 2.0);
        let (mut pw, mut ph) = (p.w, p.h);
        let (mut tw, mut th) = source_trim(p, o);
        if rot {
            (pw, ph, tw, th) = (ph, pw, th, tw);
        }
        let grow = o.make_bleed && !o.mirror && b > 0.0;
        let (mut sx, mut sy) = if grow {
            ((w + 2.0 * b) / pw, (h + 2.0 * b) / ph)
        } else {
            (w / tw, h / th)
        };
        // mata yang diedit boleh punya cara isi sendiri
        let fit = edit.and_then(|(.., fit)| fit);
        let stretch = fit.map_or(o.stretch, |f| f == manual::Fit::Tarik);
        if !stretch {
            let k = if grow || fit == Some(manual::Fit::Potong) { sx.max(sy) } else { sx.min(sy) };
            (sx, sy) = (k, k);
        }
        let dx = x + (w - pw * sx) / 2.0;
        let dy = y + (h - ph * sy) / 2.0;
        // hanya isi yang bergeser; tanda potong dan batas potong tetap
        // untuk mata yang diedit, geseran dipasang setelah diputar supaya arahnya tetap
        let (dx, dy) = if edit.is_some() { (dx, dy) } else { (dx + shift[0], dy + shift[1]) };
        let matrix = if rot {
            format!("0 {sy} {} 0 {} {dy}", -sx, dx + pw * sx)
        } else {
            format!("{sx} 0 0 {sy} {dx} {dy}")
        };
        let [x0, y0, x1, y1] = clip;
        let (cw, ch) = (x1 - x0, y1 - y0);
        let name = format!("P{}", p.id.0);
        // mirror: 8 salinan pantulan di sekeliling halaman, terpotong oleh clip
        // putar 180 derajat di titik tengah kotak potong
        let turn = if flip { format!("-1 0 0 -1 {} {} cm ", 2.0 * x + w, 2.0 * y + h) } else { String::new() };
        let extra = edit.map_or_else(String::new, |(deg, mirror, _)| {
            let mut v = manual::ManualState::pdf_transform(x, y, w, h, deg, mirror);
            v[4] += shift[0];
            v[5] += shift[1];
            format!("{} {} {} {} {} {} cm ", v[0], v[1], v[2], v[3], v[4], v[5])
        });
        let steps: &[i32] = if o.mirror && b > 0.0 { &[-1, 1, 0] } else { &[0] };
        let flip = |i: i32, lo: f32, hi: f32| match i {
            // pantulan masuk 0,5 pt ke bawah halaman asli supaya tidak ada celah
            -1 => (-1, 2.0 * lo + 0.5),
            1 => (-1, 2.0 * hi - 0.5),
            _ => (1, 0.0),
        };
        // potong tepi: isi dibuang selebar `e` di tiap sisi, hasilnya ditarik kembali ke
        // ukuran asal (tidak harus proporsional), baru dicerminkan di tepi ukuran jadi.
        let e = if o.mirror && b > 0.0 { (o.edge * MM).clamp(0.0, (pw * sx).min(ph * sy) / 4.0) } else { 0.0 };
        let (width, height) = (pw * sx, ph * sy);
        const SEAM: f32 = 0.5; // tumpang tindih penutup sambungan
        let zoom = if e > 0.0 {
            let (kx, ky) = (width / (width - 2.0 * e), height / (height - 2.0 * e));
            let (tx, ty) = ((dx + width / 2.0) * (1.0 - kx), (dy + height / 2.0) * (1.0 - ky));
            format!("{kx} 0 0 {ky} {tx} {ty} cm ")
        } else {
            String::new()
        };
        // petak (awal, lebar) salinan kiri/bawah, tengah, kanan/atas; yang tengah digambar terakhir
        let tile = |i: i32, lo: f32, size: f32, seam: f32| {
            let (a, z) = (lo, lo + size);
            match i {
                -1 => (a - 14400.0, 14400.0 + seam),
                1 => (z - seam, 14400.0),
                _ => (a, z - a),
            }
        };
        // cermin di garis potong. `seam` > 0 hanya untuk lapisan alas: digeser supaya daerah
        // tumpang tindihnya tetap dari dalam potongan
        let fold = |i: i32, lo: f32, size: f32, seam: f32| match i {
            -1 => (-1, 2.0 * lo + 2.0 * seam),
            1 => (-1, 2.0 * (lo + size) - 2.0 * seam),
            _ => (1, 0.0),
        };
        let layers: &[f32] = if e > 0.0 { &[SEAM, 0.0] } else { &[0.0] };
        for (&seam, &ix) in layers.iter().flat_map(|s| steps.iter().map(move |i| (s, i))) {
            for &iy in steps {
                let ((fx, tx), (fy, ty), inner) = if e > 0.0 {
                    let ((px, w), (py, h)) = (tile(ix, dx, width, seam), tile(iy, dy, height, seam));
                    (fold(ix, dx, width, seam), fold(iy, dy, height, seam), format!("{px} {py} {w} {h} re W n "))
                } else {
                    (flip(ix, dx, dx + width), flip(iy, dy, dy + height), String::new())
                };
                self.ops += &format!(
                    "q {x0} {y0} {cw} {ch} re W n {turn}{extra}{inner}{fx} 0 0 {fy} {tx} {ty} cm {zoom}{matrix} cm /{name} Do Q\n");
            }
        }
        self.xobjects.set(name, p.id);
    }

    fn line(&mut self, l: [f32; 4], width: f32) {
        let [a, b, c, d] = l.map(|v| v * MM);
        self.ops += &format!("q {width} w 1 1 1 1 K {a} {b} m {c} {d} l S Q\n");
    }
}

impl Sheet {
    /// Tanda registrasi dan color bar di area margin (mm), hanya kalau ruangnya cukup
    fn extras(&mut self, slots: &[layout::Slot], w: f32, h: f32, info: &str, o: Opts) {
        let Some(first) = slots.first() else { return };
        let [fx, fy, fw, fh] = first.trim;
        let left = slots.iter().map(|s| s.trim[0]).fold(w, f32::min);
        let bottom = slots.iter().map(|s| s.trim[1]).fold(h, f32::min);
        let right = slots.iter().map(|s| s.trim[0] + s.trim[2]).fold(0.0, f32::max);
        let top = slots.iter().map(|s| s.trim[1] + s.trim[3]).fold(0.0, f32::max);
        if o.reg {
            // di tengah kotak pertama supaya tidak menimpa garis potong
            let (mx, my) = (fx + fw / 2.0, fy + fh / 2.0);
            let d = 3.5; // jarak pusat tanda dari garis potong (mm)
            for (x, y, room) in [(mx, bottom - d, bottom), (mx, top + d, h - top),
                (left - d, my, left), (right + d, my, w - right)] {
                if room >= 6.0 {
                    self.target(x * MM, y * MM, 1.6 * MM);
                }
            }
        }
        let above = top + 8.0;
        if o.info && h - above >= 2.5 {
            self.text(left.max(6.0) * MM, above * MM, 6.0, false, info);
        }
        if o.colorbar {
            let span = right - left - 12.0;
            let use_span = span >= 22.0;
            let avail_w = if use_span { span } else { (w - 12.0).max(0.0) };
            let size = (avail_w / 11.0).min(5.0).min(h - top - 1.0);
            let base_x = if use_span {
                left + 6.0
            } else {
                (w - size * 11.0) / 2.0
            };
            if size >= 2.0 {
                let colors: [[f32; 4]; 11] = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.],
                    [0., 0., 0., 1.], [1., 1., 0., 0.], [1., 0., 1., 0.], [0., 1., 1., 0.],
                    [0., 0., 0., 0.75], [0., 0., 0., 0.5], [0., 0., 0., 0.25], [1., 1., 1., 1.]];
                for (i, [c, m, y, k]) in colors.into_iter().enumerate() {
                    let (x, by, s) = ((base_x + i as f32 * size) * MM, (top + 1.0) * MM, size * MM);
                    self.ops += &format!("q {c} {m} {y} {k} k {x} {by} {s} {s} re f Q\n");
                    let label = ["C", "M", "Y", "K", "CM", "CY", "MY", "75", "50", "25", "CMYK"][i];
                    let font = s * 0.28;
                    // huruf putih di kotak gelap
                    let white = k >= 0.5 || c + m >= 2.0;
                    let tx = x + (s - label.len() as f32 * font * 0.68) / 2.0;
                    self.text(tx, by + (s - font * 0.7) / 2.0, font, white, label);
                }
            }
        }
    }

    fn text(&mut self, x: f32, y: f32, size: f32, white: bool, text: &str) {
        let k = if white { 0 } else { 1 };
        // Helvetica standar: hanya ASCII, kurung dan backslash di-escape
        let safe: String = text.chars().map(|c| match c {
            '(' | ')' | '\\' => format!("\\{c}"),
            c if c.is_ascii() && !c.is_ascii_control() => c.to_string(),
            _ => "?".to_string(),
        }).collect();
        self.ops += &format!("q BT 0 0 0 {k} k /F0 {size} Tf {x} {y} Td ({safe}) Tj ET Q\n");
    }

    fn number(&mut self, t: [f32; 4], rot: bool, value: usize, o: Opts) {
        let prefix = if o.num_label { "No. " } else { "" };
        let text = format!("{prefix}{value:0width$}", width = o.num_digits.min(12));
        let [x, y, w, _] = t;
        let (matrix, size) = (
            if rot {
                format!("0 1 -1 0 {} {}", (x + w - o.num_y) * MM, (y + o.num_x) * MM)
            } else {
                format!("1 0 0 1 {} {}", (x + o.num_x) * MM, (y + o.num_y) * MM)
            },
            o.num_size,
        );
        self.ops += &format!("q BT 0 0 0 1 k /F0 {size} Tf {matrix} Tm ({text}) Tj ET Q\n");
    }

    /// Lingkaran dengan garis silang, dalam warna registrasi
    fn target(&mut self, x: f32, y: f32, r: f32) {
        let (c, e) = (r * 0.5523, r * 1.5);
        self.ops += &format!("q 0.25 w 1 1 1 1 K {} {y} m ", x + r);
        for [x1, y1, x2, y2, x3, y3] in [[r, c, c, r, 0.0, r], [-c, r, -r, c, -r, 0.0],
            [-r, -c, -c, -r, 0.0, -r], [c, -r, r, -c, r, 0.0]] {
            self.ops += &format!("{} {} {} {} {} {} c ", x + x1, y + y1, x + x2, y + y2, x + x3, y + y3);
        }
        self.ops += &format!("{} {y} m {} {y} l {x} {} m {x} {} l S Q\n", x - e, x + e, y - e, y + e);
    }
}

/// Dengan nomorator, desain diulang sebanyak lembar yang dibutuhkan
fn numbered<T: Copy>(list: Vec<T>, cfg: Cfg, src: (f32, f32), o: Opts) -> Vec<T> {
    if !o.num_on || cfg.kind != Kind::Repeat || list.is_empty() {
        return list;
    }
    let per = plan(cfg, 1, src).map_or(1, |p| p.sheets[0].len()).max(1);
    let sheets = o.num_count.div_ceil(per).max(1);
    if cfg.duplex {
        // desain 1 halaman diduplikasi ke sisi depan & belakang tiap lembar
        let pair = if list.len() > 1 { [list[0], list[1]] } else { [list[0], list[0]] };
        pair.repeat(sheets)
    } else {
        list[..1].repeat(sheets)
    }
}

fn impose(input: &str, output: &str, kind: Kind, cols: usize, rows: usize, gap: f32, o: Opts,
    sheet_stick: Option<&stick::Stick>, edits: Option<&manual::ManualState>) -> Res<()> {
    let (doc, pages) = load(input)?;
    let chosen = layout::select(pages.len(), o.from, o.to, o.part, o.cover_single);
    let pages: Vec<Page> = chosen.iter().map(|&i| pages[i]).collect();
    if pages.is_empty() {
        return Err("halaman tidak cukup untuk dipisah cover".into());
    }
    let (mut kind, mut gap, mut o) = (kind, gap, o);
    if o.part == 2 {
        (kind, gap, o.up) = (Kind::Saddle, o.spine, 2);
    }
    let (tw, th) = source_trim(pages[0], o);
    let (margin, offset) = layout::sides([o.margin_top, o.margin_bottom, o.margin_left, o.margin_right]
        .map(|m| m.unwrap_or(o.margin)));
    let cfg = Cfg { kind, paper: (o.width, o.height), item: (o.item_w, o.item_h), cols, rows,
        margin, offset, up: o.up, gap, duplex: o.duplex,
        front_only: o.part == 2 && o.cover_single, cover_fill: o.part == 2 && o.cover_fill, bleed: o.bleed, section: o.section, fold_gap: o.fold_gap };
    let pages = numbered(pages, cfg, (tw / MM, th / MM), o);
    let mut p = plan(cfg, pages.len(), (tw / MM, th / MM))
        .map_err(|_| "halaman tidak muat: perbesar kertas atau kurangi margin")?;
    let name: String = std::path::Path::new(input).file_name().unwrap_or_default()
        .to_string_lossy().chars().take(60).collect();
    if let Some(e) = edits {
        e.resize(&mut p.sheets);
    }
    let total = p.sheets.len();
    let (mut seen, mut stamped) = (0, 0);
    let sheets = p.sheets.iter().enumerate().map(|(n, slots)| {
        let mut s = Sheet::default();
        for (k, slot) in slots.iter().enumerate() {
            let ov = edits.and_then(|e| e.slots.get(&(n, k)));
            // mata yang diedit memakai halaman pilihan sendiri; nomor di luar file = kosong
            let page = ov.map_or(slot.page, |v| v.page).filter(|&i| i < pages.len());
            if let Some(i) = page {
                let (sx, sy) = if slot.flip {
                    (-slot.creep * o.creep - o.shift_x, -o.shift_y)
                } else {
                    (slot.creep * o.creep + o.shift_x, o.shift_y)
                };
                s.place(pages[i], slot.trim.map(|v| v * MM), slot.clip.map(|v| v * MM), p.rot,
                    [sx * MM, sy * MM], slot.flip, o,
                    ov.map(|v| (v.rot_deg, v.mirror, v.fit)));
            }
        }
        if o.marks {
            for l in layout::marks(slots, (p.w, p.h), o.bleed, o.mark_off, o.mark_len) {
                s.line(l, o.mark_w);
            }
        }
        let two = o.duplex && total > 1;
        if o.num_on && kind == Kind::Repeat && !(two && n % 2 == 1) {
            // urutan potong-tumpuk: tiap posisi berisi nomor berurutan ke bawah
            let (sheet, count) = if two { (n / 2, total / 2) } else { (n, total) };
            for (k, slot) in slots.iter().enumerate() {
                let index = k * count + sheet;
                if index < o.num_count {
                    s.number(slot.trim, p.rot, o.num_start + index, o);
                }
            }
        }
        s.extras(slots, p.w, p.h, &format!("{name}   {}/{total}", n + 1), o);
        if let Some(st) = sheet_stick {
            stick::stamp_sheet(&mut s, st, n + 1, (p.w * MM, p.h * MM), &mut seen, &mut stamped);
        }
        // cermin satu lembar utuh, termasuk posisi mata dan tanda potong
        if edits.is_some_and(|e| e.mirrored(n)) {
            s.ops = format!("q -1 0 0 1 {} 0 cm\n{}\nQ\n", p.w * MM, s.ops);
        }
        s
    }).collect();
    write(doc, sheets, p.w * MM, p.h * MM, output)
}

/// Lebihan di tiap sisi (mm) untuk mode tanpa susunan: ruang bleed dan tanda potong
fn single_pad(o: Opts) -> f32 {
    o.bleed.max(if o.marks { o.mark_off + o.mark_len } else { 0.0 })
}

/// Ukuran jadi (pt): pilihan sendiri kalau diisi, kalau tidak ikut file
fn single_trim(w: f32, h: f32, o: Opts) -> (f32, f32) {
    if o.item_w > 0.0 && o.item_h > 0.0 { (o.item_w * MM, o.item_h * MM) } else { trim_from_pt(w, h, o) }
}

/// Tanpa imposisi: tiap halaman jadi satu lembar seukuran jadi + lebihan
fn single(input: &str, output: &str, o: Opts) -> Res<()> {
    let (doc, pages) = load(input)?;
    let pad = single_pad(o);
    let sheets: Vec<Sheet> = pages.iter().map(|&page| {
        let (tw, th) = single_trim(page.w, page.h, o);
        let (tw, th) = (tw / MM, th / MM);
        let (w, h, b) = (tw + 2.0 * pad, th + 2.0 * pad, o.bleed);
        let slot = layout::Slot {
            page: Some(0), trim: [pad, pad, tw, th],
            clip: [pad - b, pad - b, pad + tw + b, pad + th + b], flip: false, creep: 0.0,
        };
        let mut s = Sheet::default();
        s.size = Some((w * MM, h * MM));
        s.place(page, slot.trim.map(|v| v * MM), slot.clip.map(|v| v * MM), false,
            [o.shift_x * MM, o.shift_y * MM], false, o, None);
        if o.marks {
            for l in layout::marks(std::slice::from_ref(&slot), (w, h), b, o.mark_off, o.mark_len) {
                s.line(l, o.mark_w);
            }
        }
        s
    }).collect();
    let (w, h) = sheets.first().and_then(|s| s.size).ok_or("PDF tidak punya halaman")?;
    write(doc, sheets, w, h, output)
}

/// Ganti daftar halaman lama dengan lembar hasil imposisi
fn write(mut doc: Document, sheets: Vec<Sheet>, w: f32, h: f32, path: &str) -> Res<()> {
    let root = doc.new_object_id();
    let mut kids: Vec<Object> = Vec::new();
    for s in sheets {
        let content = doc.add_object(Stream::new(Dictionary::new(), s.ops.into_bytes()));
        let (w, h) = s.size.unwrap_or((w, h));
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => root,
            "MediaBox" => vec![0.into(), 0.into(), w.into(), h.into()],
            "Resources" => dictionary! {
                "XObject" => s.xobjects,
                "Font" => dictionary! { "F0" => dictionary! {
                    "Type" => "Font", "Subtype" => "Type1", "BaseFont" => stick::FONTS[0],
                }, "F1" => dictionary! {
                    "Type" => "Font", "Subtype" => "Type1", "BaseFont" => stick::FONTS[1],
                }, "F2" => dictionary! {
                    "Type" => "Font", "Subtype" => "Type1", "BaseFont" => stick::FONTS[2],
                } },
            },
            "Contents" => content,
        });
        kids.push(page.into());
    }
    let count = kids.len() as i64;
    doc.objects.insert(root, Object::Dictionary(dictionary! {
        "Type" => "Pages", "Kids" => kids, "Count" => count,
    }));
    let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => root };
    if let Ok(old) = doc.catalog() {
        for key in ["OutputIntents", "OCProperties", "Metadata"] {
            if let Ok(value) = old.get(key.as_bytes()) {
                catalog.set(key, value.clone());
            }
        }
    }
    let catalog = doc.add_object(catalog);
    doc.trailer.set("Root", catalog);
    doc.prune_objects();
    doc.compress();
    save(&mut doc, path)?;
    println!("Selesai: {count} halaman -> {path}");
    Ok(())
}

/// Simpan PDF hasil olahan. Semua yang menyimpan dokumen hasil `load` harus lewat sini.
fn save(doc: &mut Document, path: &str) -> Res<()> {
    // sisa daftar isi file asal (mis. PDF "Fast Web View" dari Illustrator): kalau ikut
    // tersimpan, /Prev menunjuk ke tempat yang salah dan hasilnya dianggap rusak
    for key in ["Prev", "XRefStm", "Type", "W", "Index", "Filter", "DecodeParms", "Length"] {
        doc.trailer.remove(key.as_bytes());
    }
    doc.save(path)?;
    Ok(())
}

/// Lebar bleed (mm) yang sudah ada di file: dari TrimBox, atau dari selisih ukuran jadi
fn detect_bleed(path: &str, item: (f32, f32)) -> Option<f32> {
    let doc = Document::load(path).ok()?;
    let id = doc.get_pages().into_values().next()?;
    let size = |key: &[u8]| -> Option<(f32, f32)> {
        let b: Vec<f32> = inherited(&doc, id, key)?.as_array().ok()?.iter().map(num).collect();
        let (w, h) = ((b.get(2)? - b.get(0)?).abs(), (b.get(3)? - b.get(1)?).abs());
        Some((w.min(h), w.max(h)))
    };
    let page = size(b"CropBox").or_else(|| size(b"MediaBox"))?;
    let trim = size(b"TrimBox")
        .filter(|t| page.0 - t.0 > 0.5)
        .or_else(|| (item.0 > 0.0 && item.1 > 0.0)
            .then(|| (item.0.min(item.1) * MM, item.0.max(item.1) * MM)))?;
    let bleed = (page.0 - trim.0) / 2.0 / MM;
    (bleed > 0.1 && bleed <= 20.0).then(|| (bleed * 100.0).round() / 100.0)
}

/// Buka PDF/gambar, tolak dokumen terenkripsi atau kosong, kembalikan daftar id halaman
fn open_doc(path: &str) -> Res<(Document, Vec<ObjectId>)> {
    let doc = if images::is_image(path) { images::to_document(path)? } else { Document::load(path)? };
    if doc.is_encrypted() {
        return Err("PDF terenkripsi belum didukung".into());
    }
    let ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
    if ids.is_empty() {
        return Err("PDF tidak punya halaman".into());
    }
    Ok((doc, ids))
}

/// Baca ukuran semua halaman (pt) tanpa membangun Form XObject atau menyalin isi halaman
fn inspect(path: &str) -> Res<Vec<(f32, f32)>> {
    let (doc, ids) = open_doc(path)?;
    ids.into_iter()
        .map(|id| page_metrics(&doc, id).map(|(_, _, w, h)| (w, h)))
        .collect()
}

fn load(path: &str) -> Res<(Document, Vec<Page>)> {
    let (mut doc, ids) = open_doc(path)?;
    let pages = ids
        .into_iter()
        .map(|id| to_xobject(&mut doc, id))
        .collect::<Res<Vec<_>>>()?;
    Ok((doc, pages))
}

fn main() -> Res<()> {
    // Tanpa argumen: buka jendela GUI
    if std::env::args().len() == 1 {
        return gui::start();
    }
    run(Cli::parse().mode, None, None)
}

fn run(mode: Mode, sheet_stick: Option<&stick::Stick>, edits: Option<&manual::ManualState>) -> Res<()> {
    match mode {
        Mode::SaddleStitch { input, output, gap, o } => {
            let kind = if o.section > 0 { Kind::Perfect } else { Kind::Saddle };
            impose(&input, &output, kind, 2, 1, gap, o, sheet_stick, edits)
        }
        Mode::Nup { input, output, cols, rows, gap, stack, repeat, o } => {
            let kind = if repeat { Kind::Repeat } else if stack { Kind::Stack } else { Kind::Nup };
            impose(&input, &output, kind, cols, rows, gap, o, sheet_stick, edits)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_bersih_dan_lengkap() {
        let file = |name: &str| {
            std::env::temp_dir().join(format!("qi-{name}-{}.pdf", std::process::id()))
                .to_string_lossy().into_owned()
        };
        let (input, output) = (file("asal"), file("hasil"));
        let mut doc = Document::with_version("1.5");
        let pages = doc.new_object_id();
        let content = doc.add_object(Stream::new(Dictionary::new(), b"0 0 10 10 re f".to_vec()));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), 100.into(), 100.into()],
            "Group" => dictionary! { "S" => "Transparency" },
        });
        doc.objects.insert(pages, Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
        }));
        let catalog = doc.add_object(dictionary! {
            "Type" => "Catalog", "Pages" => pages,
            "OutputIntents" => Vec::<Object>::new(), "OCProperties" => Dictionary::new(),
        });
        doc.trailer.set("Root", catalog);
        doc.save(&input).unwrap();

        let (mut doc, loaded) = load(&input).unwrap();
        doc.trailer.set("Prev", 978266); // meniru file yang pernah disimpan bertahap
        let mut sheet = Sheet::default();
        sheet.xobjects.set("P", loaded[0].id);
        write(doc, vec![sheet], 200.0, 200.0, &output).unwrap();

        let bytes = std::fs::read(&output).unwrap();
        assert!(!bytes.windows(5).any(|w| w == b"/Prev"));
        let result = Document::load(&output).unwrap();
        let catalog = result.catalog().unwrap();
        assert!(catalog.has(b"OutputIntents") && catalog.has(b"OCProperties"));
        assert!(result.objects.values().any(|o| matches!(o, Object::Stream(s) if s.dict.has(b"Group"))));
        let _ = (std::fs::remove_file(input), std::fs::remove_file(output));
    }

    #[test]
    fn nomor_tiket_satu_halaman_bolak_balik() {
        let Mode::Nup { o, .. } = Cli::try_parse_from([
            "imposisi", "nup", "a.pdf", "b.pdf",
            "--repeat", "--duplex", "--num-on", "--num-count", "75",
        ]).unwrap().mode else { panic!("mode harus Nup") };
        let cfg = Cfg {
            kind: Kind::Repeat, paper: (320.0, 450.0), item: (90.0, 55.0),
            cols: 0, rows: 0, margin: (0.0, 0.0), offset: (0.0, 0.0), up: 0,
            gap: 0.0, duplex: true, front_only: false, cover_fill: false, bleed: 0.0, section: 0, fold_gap: 0.0,
        };
        let per = plan(cfg, 1, (90.0, 55.0)).unwrap().sheets[0].len();
        let sheets = 75_usize.div_ceil(per);
        let one = numbered(vec![42usize], cfg, (90.0, 55.0), o);
        assert_eq!(one.len(), sheets * 2);
        assert!(one.iter().all(|&p| p == 42));
        let two = numbered(vec![1usize, 2], cfg, (90.0, 55.0), o);
        assert_eq!(two.len(), sheets * 2);
        assert_eq!(&two[..4.min(two.len())], &[1, 2, 1, 2][..4.min(two.len())]);
        let mut simplex = cfg;
        simplex.duplex = false;
        let single = numbered(vec![7usize], simplex, (90.0, 55.0), o);
        assert_eq!(single.len(), sheets);
    }

    #[test]
    fn manual_putar_tambah_lembar_dan_cermin() {
        let file = |name: &str| {
            std::env::temp_dir().join(format!("qi-manual-{name}-{}.pdf", std::process::id()))
                .to_string_lossy().into_owned()
        };
        let (input, output) = (file("asal"), file("hasil"));
        let mut doc = Document::with_version("1.5");
        let pages = doc.new_object_id();
        let content = doc.add_object(Stream::new(Dictionary::new(), b"0 0 10 10 re f".to_vec()));
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), 100.into(), 200.into()],
        });
        doc.objects.insert(pages, Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
        }));
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        doc.trailer.set("Root", catalog);
        doc.save(&input).unwrap();

        let mut edits = manual::ManualState { sheets: 2, mirror_file: true, ..Default::default() };
        edits.set(1, 0, manual::SlotOverride { page: Some(0), rot_deg: 90, mirror: false, fit: None });
        let mode = Cli::parse_from(["imposisi", "nup", input.as_str(), output.as_str()]).mode;
        run(mode, None, Some(&edits)).unwrap();

        let result = Document::load(&output).unwrap();
        let sheets: Vec<_> = result.get_pages().into_values().collect();
        assert_eq!(sheets.len(), 2);
        let text = String::from_utf8_lossy(&result.get_page_content(sheets[1]).unwrap()).into_owned();
        assert!(text.starts_with("q -1 0 0 1 "));
        assert!(text.contains("0 -1 1 0 ")); // putar 90 searah jarum jam
        assert_eq!(text.matches(" Do Q").count(), 1);
        let _ = (std::fs::remove_file(input), std::fs::remove_file(output));
    }

    #[test]
    fn tanpa_susunan_tambah_lebihan() {
        let Mode::Nup { o, .. } = Cli::parse_from(["imposisi", "nup", "a.pdf", "b.pdf", "--bleed", "3", "--mirror"]).mode
        else { panic!("mode harus Nup") };
        assert_eq!(single_pad(Opts { marks: false, ..o }), 3.0);
        assert_eq!(single_trim(100.0, 200.0, o), (100.0, 200.0));
    }

    #[test]
    fn cara_isi_mata_manual() {
        let Mode::Nup { o, .. } = Cli::parse_from(["imposisi", "nup", "a.pdf", "b.pdf", "--bleed", "0"]).mode
        else { panic!("mode harus Nup") };
        for (fit, want) in [
            (manual::Fit::Muat, "0.5 0 0 0.5 45 20"),
            (manual::Fit::Potong, "1 0 0 1 20 -30"),
            (manual::Fit::Tarik, "1 0 0 0.5 20 20"),
        ] {
            let mut sheet = Sheet::default();
            let page = Page { id: (1, 0), w: 100.0, h: 200.0 };
            sheet.place(page, [20.0, 20.0, 100.0, 100.0], [20.0, 20.0, 120.0, 120.0], false,
                [0.0, 0.0], false, o, Some((0, false, Some(fit))));
            assert!(sheet.ops.contains(&format!("{want} cm /P1 Do")), "{}", sheet.ops);
        }
    }

    #[test]
    fn mirror_timpa_tepi() {
        let ops = |edge: &str| {
            let Mode::Nup { o, .. } = Cli::parse_from(["imposisi", "nup", "a.pdf", "b.pdf",
                "--bleed", "3", "--mirror", "--edge", edge]).mode
            else { panic!("mode harus Nup") };
            let mut sheet = Sheet::default();
            let page = Page { id: (1, 0), w: 100.0, h: 100.0 };
            sheet.place(page, [20.0, 20.0, 100.0, 100.0], [10.0, 10.0, 130.0, 130.0], false,
                [0.0, 0.0], false, o, None);
            sheet.ops
        };
        assert_eq!(ops("0").matches("re W n").count(), 9);
        assert_eq!(ops("1").matches("re W n").count(), 36);
    }
}
