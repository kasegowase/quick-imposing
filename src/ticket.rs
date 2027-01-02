//! Data merge: satu desain + data CSV = satu halaman per baris
use crate::barcode::{self, Shape, Symbology};
use crate::manual::{Fit, FITS};
use crate::fonts::SysFont;
use crate::images::{is_image, jpeg_info};
use crate::{open_doc, to_xobject, write, Res, Sheet, MM};
use image::{codecs::jpeg::JpegEncoder, imageops::FilterType};
use lopdf::{dictionary, Dictionary, Object, ObjectId, Stream};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const FONTS: [&str; 3] = ["Helvetica", "Helvetica Bold", "Courier"];
const BASE: [&str; 3] = ["Helvetica", "Helvetica-Bold", "Courier"];

// lebar huruf ASCII 32..=126 dalam 1/1000 em (metrik standar Adobe)
#[rustfmt::skip]
const REGULAR: [u16; 95] = [
    278,278,355,556,556,889,667,191,333,333,389,584,278,333,278,278,
    556,556,556,556,556,556,556,556,556,556,278,278,584,584,584,556,
    1015,667,667,722,722,667,611,778,722,278,500,667,556,833,722,778,
    667,778,722,667,611,722,667,944,667,667,611,278,278,278,469,556,
    333,556,556,500,556,556,278,556,556,222,222,500,222,833,556,556,
    556,556,333,500,278,556,500,722,500,500,500,334,260,334,584];
#[rustfmt::skip]
const BOLD: [u16; 95] = [
    278,333,474,556,556,889,722,238,333,333,389,584,278,333,278,278,
    556,556,556,556,556,556,556,556,556,556,333,333,584,584,584,611,
    975,722,722,722,722,667,611,778,722,278,556,722,611,833,722,778,
    667,778,722,667,611,722,667,944,667,667,611,333,278,333,584,556,
    333,556,611,556,611,556,333,611,611,278,278,556,278,889,611,611,
    611,611,389,556,333,611,556,778,556,556,500,389,280,389,584];

#[derive(Debug, PartialEq, Eq)]
pub struct Table {
    pub head: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Yang dilakukan kalau teks lebih lebar dari batas kotaknya
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Over {
    Kecil,  // ukuran huruf diperkecil
    Gepeng, // lebar huruf dirapatkan
    Baris,  // turun baris per kata
}

const OVERS: [(Over, &str); 3] = [(Over::Kecil, "kecil"), (Over::Gepeng, "gepeng"), (Over::Baris, "baris")];

/// Susunan satu teks setelah disesuaikan dengan batas kotaknya
pub struct Layout {
    pub lines: Vec<String>,
    pub size: f32,
    pub stretch: f32,
    pub shrunk: bool, // dikecilkan atau dirapatkan
    pub over: bool,   // tetap tidak muat walau sudah di batas paling kecil
}

/// Jarak antar baris, kali ukuran huruf
const LEADING: f32 = 1.2;

/// Potong per kata; kata yang lebih lebar dari batas berdiri sendiri
fn wrap(text: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if fits(&format!("{line} {word}")) => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rata {
    Kiri,
    Tengah,
    Kanan,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Teks,
    Barcode,
    Foto,
}

/// Daftar gambar di folder foto, dipindai sekali saat dipilih
#[derive(Default, PartialEq, Eq)]
pub struct Folder {
    pub path: PathBuf,
    files: HashMap<String, PathBuf>, // nama huruf kecil -> file
}

impl Folder {
    pub fn scan(path: &Path) -> Self {
        let files = std::fs::read_dir(path).into_iter().flatten().flatten()
            .map(|e| e.path())
            .filter(|p| is_image(&p.to_string_lossy()))
            .filter_map(|p| Some((p.file_name()?.to_string_lossy().to_lowercase(), p.clone())))
            .collect();
        Self { path: path.to_path_buf(), files }
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Nama di CSV boleh tanpa akhiran, huruf besar/kecil bebas
    pub fn find(&self, name: &str) -> Option<&PathBuf> {
        let name = name.rsplit(['/', '\\']).next().unwrap_or(name).to_lowercase();
        ["", ".jpg", ".jpeg", ".png"].iter().find_map(|end| self.files.get(&format!("{name}{end}")))
    }
}

#[derive(Clone, PartialEq)]
pub struct Field {
    pub on: bool,
    pub x: f32, // mm dari kiri desain
    pub y: f32, // mm dari atas desain ke garis dasar teks
    pub size: f32, // pt
    pub font: usize,
    pub custom: Option<Arc<SysFont>>, // font sistem, menggantikan `font`
    pub rata: Rata,
    pub lock: bool,   // ukuran diubah proporsional
    pub stretch: f32, // lebar huruf, 1.0 = asli
    pub kind: Kind,
    pub back: bool, // dicetak di halaman belakang (desain 2 halaman)
    pub fit: Fit,   // cara foto mengisi kotaknya
    pub max_w: f32,     // batas lebar teks dalam mm, 0 = tanpa batas
    pub over: Over,     // kalau teks melewati batas
    pub max_lines: u8,  // untuk Over::Baris
    pub min_size: f32,  // ukuran huruf paling kecil saat disesuaikan (pt)
    pub pos: (f32, f32), // mode Penuhi: bagian foto yang dipertahankan (0 = kiri/atas, 1 = kanan/bawah)
    pub code: Symbology, // jenis barcode
    pub w: f32,      // lebar barcode atau foto (mm)
    pub h: f32,      // tinggi (mm); y = tepi bawah
    pub label: bool, // isi ditulis di bawah barcode
}

#[derive(Clone, PartialEq)]
pub struct Ticket {
    pub table: Arc<Table>,
    pub fields: Vec<Field>, // urutannya sama dengan kolom
    pub folder: Arc<Folder>,
}

impl Ticket {
    /// Susunan awal: teks di tengah, berbaris ke bawah. Kolom bernama sama memakai setelan lama.
    pub fn new(table: Table, (w, h): (f32, f32), old: Option<&Ticket>) -> Self {
        let mut line = 0;
        let fields = table.head.iter().map(|name| {
            let kept = old.and_then(|o| o.table.head.iter().position(|n| n == name).map(|i| o.fields[i].clone()));
            kept.unwrap_or_else(|| {
                let text = Field { on: true, x: w / 2.0, y: 0.0, size: 10.0, font: 0, custom: None, rata: Rata::Tengah, lock: true,
                    stretch: 1.0, back: false, fit: Fit::Muat, pos: (0.5, 0.5), max_w: 0.0, over: Over::Kecil, max_lines: 2, min_size: 5.0, kind: Kind::Teks, code: Symbology::Code128, w: (w * 0.6).min(40.0), h: 10.0, label: true };
                if name.eq_ignore_ascii_case("foto") {
                    return Field { kind: Kind::Foto, x: w * 0.18, y: h - 4.0, w: 20.0, h: 25.0, ..text };
                }
                let y = (h / 2.0 + line as f32 * 5.0).min(h - 2.0);
                line += 1;
                Field { y, ..text }
            })
        }).collect();
        let folder = old.map(|o| o.folder.clone()).unwrap_or_default();
        Self { table: Arc::new(table), fields, folder }
    }

    pub fn cell(&self, row: usize, col: usize) -> &str {
        self.table.rows.get(row).and_then(|r| r.get(col)).map_or("", String::as_str)
    }

    /// Isi sel yang sudah dirapikan untuk dicetak
    pub fn value(&self, row: usize, col: usize) -> String {
        self.cell(row, col).trim().replace(['\n', '\r'], " ")
    }

    /// Kotak field (kiri, atas, lebar, tinggi) dalam mm dari kiri atas desain
    pub fn bounds(&self, row: usize, col: usize) -> [f32; 4] {
        let f = &self.fields[col];
        let line = f.size / MM;
        let (wide, top, tall) = if f.kind != Kind::Teks {
            let extra = if f.kind == Kind::Barcode && f.label { line } else { 0.0 };
            if f.is_qr() {
                // QR selalu kotak; teksnya diberi jarak sebesar ruang kosong
                let gap = if f.label { f.w * QR_GAP } else { 0.0 };
                (f.w, f.y - f.w, f.w + extra + gap)
            } else {
                (f.w, f.y - f.h, f.h + extra)
            }
        } else if f.max_w > 0.0 {
            let lay = f.fit_text(&self.value(row, col));
            let line = lay.size / MM;
            let more = lay.lines.len().saturating_sub(1) as f32 * LEADING;
            (f.max_w, f.y - line * 0.8, line * (1.0 + more))
        } else {
            let wide = f.width(&self.value(row, col)) * line * f.stretch;
            (wide.max(line), f.y - line * 0.8, line)
        };
        [f.x - wide * f.rata.part(), top, wide, tall]
    }

    /// (baris yang teksnya dikecilkan, baris yang tetap tidak muat)
    pub fn squeezed(&self) -> (Vec<usize>, Vec<usize>) {
        let (mut small, mut over) = (Vec::new(), Vec::new());
        for row in 0..self.table.rows.len() {
            let mut found = (false, false);
            for (col, f) in self.fields.iter().enumerate() {
                if f.on && f.kind == Kind::Teks && f.max_w > 0.0 {
                    let lay = f.fit_text(&self.value(row, col));
                    found = (found.0 || lay.shrunk, found.1 || lay.over);
                }
            }
            if found.1 {
                over.push(row + 1);
            } else if found.0 {
                small.push(row + 1);
            }
        }
        (small, over)
    }

    /// Nomor baris yang nama fotonya tidak ada di folder (sel kosong dilewati)
    pub fn missing(&self) -> Vec<usize> {
        let cols: Vec<usize> = (0..self.fields.len())
            .filter(|&c| self.fields[c].on && self.fields[c].kind == Kind::Foto)
            .collect();
        (0..self.table.rows.len())
            .filter(|&row| cols.iter().any(|&c| {
                let name = self.value(row, c);
                !name.is_empty() && self.folder.find(&name).is_none()
            }))
            .map(|row| row + 1)
            .collect()
    }

    /// Cek semua baris: (nomor baris yang tidak bisa dibarcode, garis tertipis dalam mm)
    pub fn check(&self) -> (Vec<usize>, Option<f32>) {
        let (mut bad, mut thin) = (Vec::new(), None::<f32>);
        for (col, f) in self.fields.iter().enumerate().filter(|(_, f)| f.on && f.kind == Kind::Barcode) {
            for row in 0..self.table.rows.len() {
                let text = self.value(row, col);
                if text.is_empty() {
                    continue;
                }
                match barcode::modules(f.code, &text) {
                    Some(modules) => {
                        let m = f.w / modules as f32;
                        thin = Some(thin.map_or(m, |t| t.min(m)));
                    }
                    None => bad.push(row + 1),
                }
            }
        }
        bad.sort_unstable();
        bad.dedup();
        (bad, thin)
    }
}

/// Hasil memuat susunan: hal-hal yang perlu diberitahukan ke pengguna
#[derive(Default, Debug)]
pub struct Loaded {
    pub matched: usize,
    pub untouched: Vec<String>,   // kolom CSV yang tidak ada di susunan
    pub unused: Vec<String>,      // kolom susunan yang tidak ada di CSV
    pub fonts: Vec<String>,       // font sistem yang tidak ketemu
    pub size: Option<(f32, f32)>, // ukuran desain waktu disimpan, kalau beda
}

const KINDS: [(Kind, &str); 3] = [(Kind::Teks, "teks"), (Kind::Barcode, "barcode"), (Kind::Foto, "foto")];
const RATAS: [(Rata, &str); 3] = [(Rata::Kiri, "kiri"), (Rata::Tengah, "tengah"), (Rata::Kanan, "kanan")];

fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

impl Ticket {
    /// Isi file `.qimerge`: setelan tiap kolom, tanpa data CSV. `(w, h)` = ukuran desain dalam mm.
    pub fn to_file(&self, (w, h): (f32, f32)) -> String {
        let fields: Vec<Value> = self.table.head.iter().zip(&self.fields).map(|(name, f)| json!({
            "name": name,
            "on": f.on,
            "side": if f.back { "belakang" } else { "depan" },
            "kind": KINDS.iter().find(|k| k.0 == f.kind).map(|k| k.1),
            "symbology": barcode::ALL.iter().find(|c| c.0 == f.code).map(|c| c.2),
            "x": f.x,
            "y": f.y,
            "w": f.w,
            "h": f.h,
            "size": f.size,
            "font": f.font,
            "system_font": f.custom.as_ref().map(|c| c.name.as_str()),
            "align": RATAS.iter().find(|r| r.0 == f.rata).map(|r| r.1),
            "lock": f.lock,
            "max_width": f.max_w,
            "overflow": OVERS.iter().find(|o| o.0 == f.over).map(|o| o.1),
            "max_lines": f.max_lines,
            "min_size": f.min_size,
            "pos_x": f.pos.0,
            "pos_y": f.pos.1,
            "fit": FITS.iter().find(|x| x.0 == f.fit).map(|x| x.1),
            "stretch": f.stretch,
            "label": f.label,
        })).collect();
        format!("{:#}", json!({ "qimerge": 1, "width": w, "height": h, "fields": fields }))
    }

    /// Terapkan susunan ke kolom yang namanya sama. Kalau gagal, tidak ada yang berubah.
    pub fn apply_file(
        &mut self,
        text: &str,
        (w, h): (f32, f32),
        mut find_font: impl FnMut(&str) -> Option<Arc<SysFont>>,
    ) -> Res<Loaded> {
        let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|_| "ini bukan file susunan Data merge")?;
        if root["qimerge"].as_u64() != Some(1) {
            return Err("ini bukan file susunan Data merge, atau dari versi yang lebih baru".into());
        }
        let saved = root["fields"].as_array().ok_or("file susunan rusak")?;
        let mut used = vec![false; saved.len()];
        let mut out = Loaded::default();
        let mut fields = self.fields.clone();
        for (name, f) in self.table.head.iter().zip(fields.iter_mut()) {
            let found = (0..saved.len())
                .find(|&i| !used[i] && saved[i]["name"].as_str().is_some_and(|n| key(n) == key(name)));
            let Some(i) = found else {
                out.untouched.push(name.clone());
                continue;
            };
            used[i] = true;
            out.matched += 1;
            let v = &saved[i];
            let num = |id: &str, old: f32| v[id].as_f64().map(|n| n as f32).filter(|n| n.is_finite()).unwrap_or(old);
            let flag = |id: &str, old: bool| v[id].as_bool().unwrap_or(old);
            f.on = flag("on", f.on);
            // file lama belum menyimpan sisi: depan
            f.back = v["side"].as_str() == Some("belakang");
            f.lock = flag("lock", f.lock);
            // file lama belum menyimpan cara isi foto: muat utuh
            f.fit = FITS.iter().find(|x| v["fit"].as_str() == Some(x.1)).map_or(Fit::Muat, |x| x.0);
            f.label = flag("label", f.label);
            f.max_w = num("max_width", 0.0).clamp(0.0, 300.0);
            f.over = OVERS.iter().find(|o| v["overflow"].as_str() == Some(o.1)).map_or(Over::Kecil, |o| o.0);
            f.max_lines = v["max_lines"].as_u64().map_or(2, |n| n.clamp(1, 6) as u8);
            f.min_size = num("min_size", 5.0).clamp(3.0, 200.0);
            f.pos = (num("pos_x", 0.5).clamp(0.0, 1.0), num("pos_y", 0.5).clamp(0.0, 1.0));
            f.x = num("x", f.x);
            f.y = num("y", f.y);
            f.w = num("w", f.w).clamp(5.0, 300.0);
            f.h = num("h", f.h).clamp(3.0, 200.0);
            f.size = num("size", f.size).clamp(3.0, 200.0);
            f.stretch = num("stretch", f.stretch).clamp(0.2, 5.0);
            if let Some(k) = KINDS.iter().find(|k| v["kind"].as_str() == Some(k.1)) {
                f.kind = k.0;
            }
            // file lama belum menyimpan jenis barcode: Code 128
            f.code = barcode::ALL.iter().find(|c| v["symbology"].as_str() == Some(c.2))
                .map_or(Symbology::Code128, |c| c.0);
            if let Some(r) = RATAS.iter().find(|r| v["align"].as_str() == Some(r.1)) {
                f.rata = r.0;
            }
            f.font = v["font"].as_u64().map_or(f.font, |n| n as usize).min(FONTS.len() - 1);
            f.custom = None;
            if let Some(font) = v["system_font"].as_str() {
                f.custom = find_font(font);
                if f.custom.is_none() {
                    f.font = 0;
                    if !out.fonts.iter().any(|n| n == font) {
                        out.fonts.push(font.to_string());
                    }
                }
            }
        }
        if out.matched == 0 {
            return Err("tidak ada nama kolom yang cocok dengan CSV ini".into());
        }
        out.unused = saved.iter().zip(&used).filter(|p| !*p.1)
            .filter_map(|(v, _)| v["name"].as_str().map(String::from))
            .collect();
        let size = (root["width"].as_f64().unwrap_or(0.0) as f32, root["height"].as_f64().unwrap_or(0.0) as f32);
        if size.0 > 0.0 && size.1 > 0.0 && ((size.0 - w).abs() > 0.5 || (size.1 - h).abs() > 0.5) {
            out.size = Some(size);
        }
        self.fields = fields;
        Ok(out)
    }
}

/// Jarak teks di bawah QR, sebagai bagian dari sisinya
const QR_GAP: f32 = 0.2;

impl Field {
    /// Baris, ukuran, dan lebar huruf yang benar-benar dicetak
    pub fn fit_text(&self, text: &str) -> Layout {
        let (mut size, mut stretch) = (self.size, self.stretch);
        let mut lines = vec![text.to_string()];
        if self.max_w <= 0.0 {
            return Layout { lines, size, stretch, shrunk: false, over: false };
        }
        let limit = self.max_w * MM;
        let floor = self.min_size.min(self.size);
        let wide = self.width(text); // pada 1 pt, tanpa peregangan
        match self.over {
            Over::Kecil => {
                let need = limit / (wide * size * stretch);
                if need < 1.0 {
                    size = (size * need).max(floor);
                }
            }
            Over::Gepeng => {
                let need = limit / (wide * size * stretch);
                if need < 1.0 {
                    // dirapatkan sampai separuhnya saja; sisanya baru dikecilkan
                    stretch *= need.max(0.5);
                    size = (limit / (wide * stretch)).min(size).max(floor);
                }
            }
            Over::Baris => loop {
                let fits = |s: &str| self.width(s) * size * stretch <= limit + 0.01;
                lines = wrap(text, fits);
                let done = lines.len() <= usize::from(self.max_lines.max(1)) && lines.iter().all(|l| fits(l));
                if done || size <= floor {
                    break;
                }
                size = (size - 0.25).max(floor);
            },
        }
        let too_wide = lines.iter().any(|l| self.width(l) * size * stretch > limit + 0.01);
        let too_many = self.over == Over::Baris && lines.len() > usize::from(self.max_lines.max(1));
        Layout { lines, size, stretch, shrunk: size < self.size || stretch < self.stretch, over: too_wide || too_many }
    }

    pub fn is_qr(&self) -> bool {
        self.kind == Kind::Barcode && self.code == Symbology::Qr
    }

    /// Lebar teks dalam em, sesuai font yang dipilih
    pub fn width(&self, text: &str) -> f32 {
        match &self.custom {
            Some(font) => text.chars().map(|c| f32::from(font.advance(code(c)))).sum::<f32>() / 1000.0,
            None => width(text, self.font),
        }
    }
}

impl Rata {
    /// Bagian lebar yang ada di kiri titik acuan
    pub fn part(self) -> f32 {
        match self {
            Rata::Kiri => 0.0,
            Rata::Tengah => 0.5,
            Rata::Kanan => 1.0,
        }
    }
}

/// UTF-8, atau Windows-1252 kalau bukan (simpanan "CSV" biasa dari Excel)
fn decode(data: &[u8]) -> String {
    match std::str::from_utf8(data) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
        Err(_) => data.iter().map(|&b| match b {
            0x91 => '‘',
            0x92 => '’',
            0x93 => '“',
            0x94 => '”',
            0x96 => '–',
            0x97 => '—',
            _ => b as char,
        }).collect(),
    }
}

/// Pemisah ditebak dari baris judul: koma, titik koma, atau tab
pub fn parse(data: &[u8]) -> Res<Table> {
    let text = decode(data);
    let first = text.lines().next().unwrap_or("");
    let sep = [';', '\t'].into_iter()
        .fold(',', |best, c| if first.matches(c).count() > first.matches(best).count() { c } else { best });
    let mut records: Vec<Vec<String>> = Vec::new();
    let (mut record, mut cell, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c != '"' {
                cell.push(c);
            } else if chars.peek() == Some(&'"') {
                cell.push('"');
                chars.next();
            } else {
                quoted = false;
            }
        } else if c == '"' && cell.is_empty() {
            quoted = true;
        } else if c == sep {
            record.push(std::mem::take(&mut cell));
        } else if c == '\n' {
            record.push(std::mem::take(&mut cell));
            records.push(std::mem::take(&mut record));
        } else if c != '\r' {
            cell.push(c);
        }
    }
    if !cell.is_empty() || !record.is_empty() {
        record.push(cell);
        records.push(record);
    }
    records.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    if records.len() < 2 {
        return Err("CSV harus punya baris judul dan minimal satu baris data".into());
    }
    let head = records.remove(0);
    Ok(Table { head, rows: records })
}

/// Kode huruf di WinAnsiEncoding; yang tidak ada jadi '?'
fn code(c: char) -> u8 {
    match c {
        ' '..='~' | '\u{a0}'..='\u{ff}' => c as u8,
        '€' => 0x80,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '–' => 0x96,
        '—' => 0x97,
        _ => b'?',
    }
}

fn literal(text: &str) -> String {
    text.chars().map(|c| match code(c) {
        b @ (b'(' | b')' | b'\\') => format!("\\{}", b as char),
        b @ 32..=126 => (b as char).to_string(),
        b => format!("\\{b:03o}"),
    }).collect()
}

/// Huruf beraksen lebarnya sama dengan huruf dasarnya
fn plain(c: char) -> char {
    match c {
        'À'..='Å' => 'A',
        'Ç' => 'C',
        'È'..='Ë' => 'E',
        'Ì'..='Ï' => 'I',
        'Ñ' => 'N',
        'Ò'..='Ö' => 'O',
        'Ù'..='Ü' => 'U',
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        '‘' | '’' => '\'',
        '“' | '”' => '"',
        _ => c,
    }
}

/// Lebar teks dalam em
pub fn width(text: &str, font: usize) -> f32 {
    text.chars().map(|c| {
        if font == 2 {
            return 600;
        }
        let table = if font == 1 { &BOLD } else { &REGULAR };
        match plain(c) {
            c @ ' '..='~' => table[c as usize - 32],
            _ => 556,
        }
    }).map(f32::from).sum::<f32>() / 1000.0
}

/// Putar sesuai EXIF, potong tengah seukuran kotak, kecilkan ke 300 dpi, simpan JPEG
fn photo(path: &Path, (w, h): (f32, f32), fit: Fit, (px, py): (f32, f32)) -> Res<Stream> {
    let data = std::fs::read(path)?;
    let turn = jpeg_info(&data).map_or(1, |i| i.5);
    let mut img = image::load_from_memory(&data)?;
    img = match turn {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    };
    // ukuran kotak dalam piksel pada 300 dpi; foto hanya diperkecil, tidak diperbesar
    let (tw, th) = (((w / 25.4 * 300.0).round() as u32).max(1), ((h / 25.4 * 300.0).round() as u32).max(1));
    if fit == Fit::Potong {
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let (cw, ch) = if iw / ih > w / h { (ih * w / h, ih) } else { (iw, iw * h / w) };
        let (cw, ch) = ((cw.round() as u32).max(1), (ch.round() as u32).max(1));
        let spare = |all: u32, cut: u32, at: f32| ((all - cut.min(all)) as f32 * at.clamp(0.0, 1.0)).round() as u32;
        img = img.crop_imm(spare(img.width(), cw, px), spare(img.height(), ch, py), cw, ch);
        if img.width() > tw {
            img = img.resize_exact(tw, th, FilterType::Lanczos3);
        }
    } else if img.width() > tw || img.height() > th {
        img = if fit == Fit::Muat {
            img.resize(tw, th, FilterType::Lanczos3)
        } else {
            img.resize_exact(img.width().min(tw), img.height().min(th), FilterType::Lanczos3)
        };
    }
    // bagian transparan jadi putih
    let rgba = img.to_rgba8();
    let rgb = image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y);
        let on_white = |c: u8| ((u32::from(c) * u32::from(p[3]) + 255 * (255 - u32::from(p[3]))) / 255) as u8;
        image::Rgb([on_white(p[0]), on_white(p[1]), on_white(p[2])])
    });
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 90).encode_image(&rgb)?;
    Ok(Stream::new(dictionary! {
        "Type" => "XObject", "Subtype" => "Image", "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
        "Width" => rgba.width() as i64, "Height" => rgba.height() as i64, "Filter" => "DCTDecode",
    }, jpeg))
}

/// Satu baris teks hitam
fn show(text: &str, font: &str, size: f32, stretch: f32, x: f32, y: f32) -> String {
    format!("BT 0 0 0 1 k /{font} {size} Tf {} Tz {x} {y} Td ({}) Tj ET\n", stretch * 100.0, literal(text))
}

/// `only`: hanya baris itu (untuk preview)
pub fn export(design: &str, output: &str, t: &Ticket, only: Option<usize>) -> Res<()> {
    let (mut doc, ids) = open_doc(design)?;
    if !(1..=2).contains(&ids.len()) {
        return Err("desain data merge harus 1 halaman (depan) atau 2 halaman (depan-belakang)".into());
    }
    if only.is_none() && ids.len() == 1 && t.fields.iter().any(|f| f.on && f.back) {
        return Err("ada kolom di sisi Belakang, tapi desainnya cuma 1 halaman".into());
    }
    let rows: Vec<usize> = match only {
        Some(i) => vec![i.min(t.table.rows.len().saturating_sub(1))],
        None => (0..t.table.rows.len()).collect(),
    };
    if only.is_none() {
        let bad = t.check().0;
        if !bad.is_empty() {
            let list: Vec<String> = bad.iter().take(5).map(usize::to_string).collect();
            return Err(format!("{} baris tidak bisa dijadikan barcode (baris data {})", bad.len(), list.join(", ")).into());
        }
        let lost = t.missing();
        if !lost.is_empty() {
            let list: Vec<String> = lost.iter().take(5).map(usize::to_string).collect();
            return Err(format!("{} foto tidak ditemukan (baris data {})", lost.len(), list.join(", ")).into());
        }
    }
    let mut pages = Vec::new();
    for &id in &ids {
        pages.push(to_xobject(&mut doc, id)?);
    }
    let mut fonts = Dictionary::new();
    for (i, base) in BASE.iter().enumerate() {
        let id = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => *base, "Encoding" => "WinAnsiEncoding",
        });
        fonts.set(format!("T{i}"), id);
    }
    // font sistem cukup ditanam sekali walau dipakai banyak kolom
    let mut added: HashMap<&str, ObjectId> = HashMap::new();
    for (col, f) in t.fields.iter().enumerate() {
        let used = f.on && (f.kind == Kind::Teks || (f.kind == Kind::Barcode && f.label));
        let Some(font) = f.custom.as_deref().filter(|_| used) else { continue };
        let id = *added.entry(font.name.as_str()).or_insert_with(|| font.add_to(&mut doc));
        fonts.set(format!("S{col}"), id);
    }
    let mut sheets = Vec::new();
    // foto yang sama dengan ukuran sama cukup disimpan sekali
    let mut saved: HashMap<(PathBuf, [u32; 4], &str), (ObjectId, f32, f32)> = HashMap::new();
    for row in rows {
        // urutan hasil: depan, belakang, depan, belakang, ...
        for (side, page) in pages.iter().enumerate() {
            let mut ops = String::new();
            let mut images = Dictionary::new();
            for (col, f) in t.fields.iter().enumerate() {
                let text = t.value(row, col);
                if !f.on || text.is_empty() || f.back != (side == 1) {
                    continue;
                }
                let font = if f.custom.is_some() { format!("S{col}") } else { format!("T{}", f.font.min(BASE.len() - 1)) };
                let [left, _, wide, _] = t.bounds(row, col);
                let (left, wide, y) = (left * MM, wide * MM, page.h - f.y * MM);
                if f.kind == Kind::Foto {
                    let tall = f.h * MM;
                    let how = FITS.iter().find(|x| x.0 == f.fit).map_or("", |x| x.1);
                    let key = t.folder.find(&text).map(|p| (p.clone(), [f.w, f.h, f.pos.0, f.pos.1].map(f32::to_bits), how));
                    let found = match key {
                        Some(key) => match saved.get(&key) {
                            Some(&known) => Some(known),
                            None => match photo(&key.0, (f.w, f.h), f.fit, f.pos) {
                                Ok(stream) => {
                                    let px = |k: &[u8]| stream.dict.get(k).and_then(Object::as_i64).unwrap_or(1) as f32;
                                    let (iw, ih) = (px(b"Width"), px(b"Height"));
                                    let known = (doc.add_object(stream), iw, ih);
                                    saved.insert(key, known);
                                    Some(known)
                                }
                                Err(e) if only.is_none() => return Err(format!("foto {text}: {e}").into()),
                                Err(_) => None,
                            },
                        },
                        None => None,
                    };
                    match found {
                        Some((id, iw, ih)) => {
                            // muat utuh: bentuk foto dipertahankan, ditaruh di tengah kotak
                            let (dw, dh) = if f.fit == Fit::Muat {
                                let k = (wide / iw).min(tall / ih);
                                (iw * k, ih * k)
                            } else {
                                (wide, tall)
                            };
                            let (x, low) = (left + (wide - dw) / 2.0, y + (tall - dh) / 2.0);
                            let name = format!("I{}", id.0);
                            ops += &format!("q {dw} 0 0 {dh} {x} {low} cm /{name} Do Q\n");
                            images.set(name, id);
                        }
                        // cuma bisa terjadi di preview: kotak abu-abu
                        None => ops += &format!("0 0 0 0.15 k {left} {y} {wide} {tall} re f\n"),
                    }
                    continue;
                }
                if f.kind == Kind::Teks {
                    let lay = f.fit_text(&text);
                    let anchor = left + wide * f.rata.part();
                    for (n, line) in lay.lines.iter().enumerate() {
                        let x = anchor - f.width(line) * lay.size * lay.stretch * f.rata.part();
                        ops += &show(line, &font, lay.size, lay.stretch, x, y - n as f32 * lay.size * LEADING);
                    }
                    continue;
                }
                let Some(code) = barcode::encode(f.code, &text) else { continue };
                let module = wide / code.modules as f32;
                let quiet = module * code.quiet as f32;
                let (tall, gap) = if f.is_qr() { (wide, wide * QR_GAP) } else { (f.h * MM, 0.0) };
                let drop = match (f.label, f.is_qr()) {
                    (true, _) => f.size + gap,
                    (false, true) => quiet,
                    (false, false) => 1.0,
                };
                let above = if f.is_qr() { quiet } else { 1.0 };
                // alas putih dengan ruang kosong supaya bisa discan
                ops += &format!("0 0 0 0 k {} {} {} {} re f\n",
                    left - quiet, y - drop, wide + 2.0 * quiet, tall + drop + above);
                ops += "0 0 0 1 k\n";
                match &code.shape {
                    Shape::Bars(bars) => {
                        for &(at, n) in bars {
                            ops += &format!("{} {y} {} {tall} re\n", left + at as f32 * module, n as f32 * module);
                        }
                    }
                    Shape::Matrix(dots) => {
                        // kotak hitam bersebelahan digabung supaya tidak ada garis rambut
                        for (r, line) in dots.chunks(code.modules as usize).enumerate() {
                            let low = y + tall - (r + 1) as f32 * module;
                            let mut c = 0;
                            while c < line.len() {
                                let run = line[c..].iter().take_while(|&&d| d).count();
                                if run > 0 {
                                    ops += &format!("{} {low} {} {module} re\n", left + c as f32 * module, run as f32 * module);
                                }
                                c += run.max(1);
                            }
                        }
                    }
                }
                ops += "f\n";
                if f.label {
                    let x = left + (wide - f.width(&code.label) * f.size) / 2.0;
                    ops += &show(&code.label, &font, f.size, 1.0, x, y - gap - f.size * 0.85);
                }
            }
            // teks dibungkus sendiri supaya font-nya tidak bentrok dengan punya desain
            let layer = doc.add_object(Stream::new(dictionary! {
                "Type" => "XObject", "Subtype" => "Form",
                "BBox" => vec![Object::from(0), 0.into(), page.w.into(), page.h.into()],
                "Resources" => dictionary! { "Font" => fonts.clone(), "XObject" => images },
            }, ops.into_bytes()));
            let mut sheet = Sheet { size: Some((page.w, page.h)), ..Default::default() };
            let (design_name, text_name) = (format!("P{}", page.id.0), format!("T{}", layer.0));
            sheet.ops += &format!("q /{design_name} Do Q\nq /{text_name} Do Q\n");
            sheet.xobjects.set(design_name, page.id);
            sheet.xobjects.set(text_name, layer);
            sheets.push(sheet);
        }
    }
    write(doc, sheets, 0.0, 0.0, output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_titik_koma_kutip_dan_bom() {
        let t = parse("\u{feff}nama;nomor\r\n\"Budi; \"\"Bud\"\"\";0001\r\n\r\nSiti;0002".as_bytes()).unwrap();
        assert_eq!(t.head, vec!["nama", "nomor"]);
        assert_eq!(t.rows, vec![vec!["Budi; \"Bud\"", "0001"], vec!["Siti", "0002"]]);
    }

    #[test]
    fn huruf_beraksen_dan_windows_1252() {
        let t = parse(b"nama\nAndr\xe9").unwrap();
        assert_eq!(t.rows[0][0], "André");
        assert_eq!(literal("André (A)"), "Andr\\351 \\(A\\)");
        assert_eq!(width("é", 0), width("e", 0));
    }

    #[test]
    fn font_sistem_ditanam_sekali_kalau_boleh() {
        let dir = std::env::temp_dir().join(format!("qi-font-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (design, out) = (dir.join("desain.pdf"), dir.join("hasil.pdf"));
        let blank = Sheet { size: Some((243.0, 153.0)), ..Default::default() };
        write(lopdf::Document::with_version("1.5"), vec![blank], 0.0, 0.0, &design.to_string_lossy()).unwrap();
        for (embed, files) in [(true, 1), (false, 0)] {
            let mut t = Ticket::new(parse(b"a,b\nx,y\nz,w").unwrap(), (85.6, 54.0), None);
            let font = Arc::new(SysFont::dummy(embed));
            t.fields.iter_mut().for_each(|f| f.custom = Some(font.clone()));
            assert_eq!(t.fields[0].width("ab"), 1.0);
            export(&design.to_string_lossy(), &out.to_string_lossy(), &t, None).unwrap();
            let doc = lopdf::Document::load(&out).unwrap();
            let found = doc.objects.values()
                .filter(|o| o.as_dict().is_ok_and(|d| d.get(b"FontFile2").is_ok()))
                .count();
            assert_eq!(found, files);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn satu_halaman_per_baris() {
        let dir = std::env::temp_dir().join(format!("qi-tiket-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (design, out) = (dir.join("desain.pdf"), dir.join("hasil.pdf"));
        let blank = Sheet { size: Some((243.0, 153.0)), ..Default::default() };
        write(lopdf::Document::with_version("1.5"), vec![blank], 0.0, 0.0, &design.to_string_lossy()).unwrap();
        let t = Ticket::new(parse(b"nama,foto\nA,a.jpg\nB,b.jpg\nC,c.jpg").unwrap(), (85.6, 54.0), None);
        assert_eq!(t.fields[1].kind, Kind::Foto);
        let mut t = t;
        assert_eq!(t.missing(), vec![1, 2, 3]);
        for name in ["a.jpg", "b.jpg", "c.jpg"] {
            image::RgbImage::new(600, 400).save(dir.join(name)).unwrap();
        }
        t.folder = Arc::new(Folder::scan(&dir));
        assert!(t.missing().is_empty());
        // foto 600 x 400 di kotak 20 x 25 mm
        for (fit, want) in [(Fit::Potong, (236, 295)), (Fit::Tarik, (236, 295)), (Fit::Muat, (236, 157))] {
            let got = photo(&dir.join("a.jpg"), (20.0, 25.0), fit, (0.5, 0.5)).unwrap();
            let side = |k: &[u8]| got.dict.get(k).unwrap().as_i64().unwrap();
            assert_eq!((side(b"Width"), side(b"Height")), want);
        }
        // atas hitam, bawah putih: posisi 0 mempertahankan atas, 1 mempertahankan bawah
        image::RgbImage::from_fn(600, 400, |_, y| image::Rgb([if y < 200 { 0 } else { 255 }; 3]))
            .save(dir.join("d.png")).unwrap();
        let light = |py| {
            let got = photo(&dir.join("d.png"), (40.0, 10.0), Fit::Potong, (0.5, py)).unwrap();
            let img = image::load_from_memory(&got.content).unwrap().to_luma8();
            img.pixels().map(|p| u64::from(p[0])).sum::<u64>() / u64::from(img.width() * img.height())
        };
        assert!(light(0.0) < 40 && light(1.0) > 215);
        export(&design.to_string_lossy(), &out.to_string_lossy(), &t, None).unwrap();
        assert_eq!(lopdf::Document::load(&out).unwrap().get_pages().len(), 3);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod susunan_tests {
    use super::*;

    fn ticket(csv: &str) -> Ticket {
        Ticket::new(parse(csv.as_bytes()).unwrap(), (90.0, 55.0), None)
    }

    #[test]
    fn semua_jenis_barcode_bisa_diexport() {
        let dir = std::env::temp_dir().join(format!("qi-barcode-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (design, out) = (dir.join("desain.pdf"), dir.join("hasil.pdf"));
        let blank = Sheet { size: Some((243.0, 153.0)), ..Default::default() };
        write(lopdf::Document::with_version("1.5"), vec![blank], 0.0, 0.0, &design.to_string_lossy()).unwrap();
        let mut t = ticket("a,b,c,d\nhalo,400638133393,ABC-1,x1");
        let codes = [Symbology::Qr, Symbology::Ean13, Symbology::Code39, Symbology::Code128];
        for (f, code) in t.fields.iter_mut().zip(codes) {
            (f.kind, f.code) = (Kind::Barcode, code);
        }
        assert!(t.check().0.is_empty());
        export(&design.to_string_lossy(), &out.to_string_lossy(), &t, None).unwrap();
        assert_eq!(lopdf::Document::load(&out).unwrap().get_pages().len(), 1);
        t.fields[1].code = Symbology::Code39;
        t.fields[2].code = Symbology::Ean13;
        assert_eq!(t.check().0, vec![1]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn bolak_balik_berurutan_depan_belakang() {
        let dir = std::env::temp_dir().join(format!("qi-sisi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (one, two, out) = (dir.join("satu.pdf"), dir.join("dua.pdf"), dir.join("hasil.pdf"));
        let blank = || Sheet { size: Some((243.0, 153.0)), ..Default::default() };
        write(lopdf::Document::with_version("1.5"), vec![blank()], 0.0, 0.0, &one.to_string_lossy()).unwrap();
        write(lopdf::Document::with_version("1.5"), vec![blank(), blank()], 0.0, 0.0, &two.to_string_lossy()).unwrap();
        let mut t = ticket("nama,nomor\nAni,1\nBudi,2\nCici,3");
        t.fields[1].back = true;
        let out_name = out.to_string_lossy();
        export(&two.to_string_lossy(), &out_name, &t, None).unwrap();
        assert_eq!(lopdf::Document::load(&out).unwrap().get_pages().len(), 6);
        export(&two.to_string_lossy(), &out_name, &t, Some(1)).unwrap();
        assert_eq!(lopdf::Document::load(&out).unwrap().get_pages().len(), 2);
        assert!(export(&one.to_string_lossy(), &out_name, &t, None).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn teks_kepanjangan_disesuaikan() {
        let t = ticket("nama\nx");
        let long = "Muhammad Abdurrahman Wahid Setiawan Nusantara";
        let base = Field { size: 10.0, max_w: 40.0, min_size: 3.0, ..t.fields[0].clone() };
        let limit = 40.0 * MM + 0.01;
        for over in [Over::Kecil, Over::Gepeng, Over::Baris] {
            let f = Field { over, max_lines: 3, ..base.clone() };
            let lay = f.fit_text(long);
            assert!(!lay.over);
            assert!(lay.lines.iter().all(|l| f.width(l) * lay.size * lay.stretch <= limit));
            assert_eq!(lay.lines.join(" "), long);
        }
        // pendek: tidak diubah
        let lay = base.fit_text("Ani");
        assert!(!lay.shrunk && lay.size == 10.0);
        // batas paling kecil dihormati dan dilaporkan
        let lay = Field { min_size: 9.0, ..base.clone() }.fit_text(long);
        assert!(lay.over && lay.size == 9.0);
        // tanpa batas: sama seperti dulu
        assert!(!Field { max_w: 0.0, ..base }.fit_text(long).shrunk);
    }

    #[test]
    fn simpan_lalu_muat_sama_walau_urutan_kolom_beda() {
        let mut a = ticket("nama,kode,foto\nAni,A1,a.jpg");
        a.fields[0] = Field { x: 12.3, y: 8.7, size: 14.5, font: 1, rata: Rata::Kiri, lock: false, stretch: 1.4, ..a.fields[0].clone() };
        a.fields[1] = Field { kind: Kind::Barcode, code: Symbology::Ean13, w: 33.0, h: 9.0, label: false, ..a.fields[1].clone() };
        a.fields[2].on = false;
        a.fields[1].back = true;
        let mut b = ticket("Foto,Nama,KODE\nb.jpg,Budi,B2");
        let got = b.apply_file(&a.to_file((90.0, 55.0)), (90.0, 55.0), |_| None).unwrap();
        assert!(b.fields[0] == a.fields[2] && b.fields[1] == a.fields[0] && b.fields[2] == a.fields[1]);
        assert_eq!(got.matched, 3);
        assert!(got.untouched.is_empty() && got.unused.is_empty() && got.fonts.is_empty() && got.size.is_none());
    }

    #[test]
    fn kolom_tidak_cocok_dan_ukuran_beda_dilaporkan() {
        let a = ticket("nama,kelas\nAni,7");
        let mut b = ticket("nama,alamat\nBudi,Jalan");
        let before = b.fields[1].clone();
        let got = b.apply_file(&a.to_file((90.0, 55.0)), (100.0, 70.0), |_| None).unwrap();
        assert_eq!(got.untouched, ["alamat"]);
        assert_eq!(got.unused, ["kelas"]);
        assert_eq!(got.size, Some((90.0, 55.0)));
        assert!(b.fields[1] == before);
    }

    #[test]
    fn font_sistem_dimuat_atau_diganti_helvetica() {
        let mut a = ticket("nama\nAni");
        a.fields[0].custom = Some(Arc::new(SysFont::dummy(true)));
        let file = a.to_file((90.0, 55.0));

        let mut b = ticket("nama\nBudi");
        b.apply_file(&file, (90.0, 55.0), |n| (n == "Uji").then(|| Arc::new(SysFont::dummy(true)))).unwrap();
        assert!(b.fields[0] == a.fields[0]);

        let mut c = ticket("nama\nCici");
        c.fields[0].font = 2;
        let got = c.apply_file(&file, (90.0, 55.0), |_| None).unwrap();
        assert_eq!(got.fonts, ["Uji"]);
        assert!(c.fields[0].custom.is_none() && c.fields[0].font == 0);
    }

    #[test]
    fn file_salah_ditolak_tanpa_mengubah_susunan() {
        let mut b = ticket("nama\nBudi");
        let before = b.fields.clone();
        let other = ticket("lain\nx").to_file((90.0, 55.0));
        for text in ["bukan json", "{}", "{\"qimerge\":2,\"fields\":[]}", other.as_str()] {
            assert!(b.apply_file(text, (90.0, 55.0), |_| None).is_err());
        }
        assert!(b.fields == before);
    }
}
