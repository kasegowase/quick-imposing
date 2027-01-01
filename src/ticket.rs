//! Data merge: satu desain + data CSV = satu halaman per baris
use crate::code128;
use crate::fonts::SysFont;
use crate::images::{is_image, jpeg_info};
use crate::{open_doc, to_xobject, write, Res, Sheet, MM};
use image::{codecs::jpeg::JpegEncoder, imageops::FilterType};
use lopdf::{dictionary, Dictionary, Object, ObjectId, Stream};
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
                    stretch: 1.0, kind: Kind::Teks, w: (w * 0.6).min(40.0), h: 10.0, label: true };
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
            (f.w, f.y - f.h, f.h + extra)
        } else {
            let wide = f.width(&self.value(row, col)) * line * f.stretch;
            (wide.max(line), f.y - line * 0.8, line)
        };
        [f.x - wide * f.rata.part(), top, wide, tall]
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
                match code128::bars(&text) {
                    Some((_, modules)) => {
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

impl Field {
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
fn photo(path: &Path, (w, h): (f32, f32)) -> Res<Stream> {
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
    let (iw, ih) = (img.width() as f32, img.height() as f32);
    let (cw, ch) = if iw / ih > w / h { (ih * w / h, ih) } else { (iw, iw * h / w) };
    let (cw, ch) = ((cw.round() as u32).max(1), (ch.round() as u32).max(1));
    let mut img = img.crop_imm((img.width() - cw.min(img.width())) / 2, (img.height() - ch.min(img.height())) / 2, cw, ch);
    let (tw, th) = ((w / 25.4 * 300.0).round() as u32, (h / 25.4 * 300.0).round() as u32);
    if img.width() > tw {
        img = img.resize_exact(tw.max(1), th.max(1), FilterType::Lanczos3);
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
    if ids.len() != 1 {
        return Err("desain data merge harus 1 halaman".into());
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
    let page = to_xobject(&mut doc, ids[0])?;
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
    let mut saved: HashMap<(PathBuf, u32, u32), ObjectId> = HashMap::new();
    for row in rows {
        let mut ops = String::new();
        let mut images = Dictionary::new();
        for (col, f) in t.fields.iter().enumerate() {
            let text = t.value(row, col);
            if !f.on || text.is_empty() {
                continue;
            }
            let font = if f.custom.is_some() { format!("S{col}") } else { format!("T{}", f.font.min(BASE.len() - 1)) };
            let [left, _, wide, _] = t.bounds(row, col);
            let (left, wide, y) = (left * MM, wide * MM, page.h - f.y * MM);
            if f.kind == Kind::Foto {
                let (x, tall) = (left, f.h * MM);
                let key = t.folder.find(&text).map(|p| (p.clone(), f.w.to_bits(), f.h.to_bits()));
                let id = match key {
                    Some(key) => match saved.get(&key) {
                        Some(&id) => Some(id),
                        None => match photo(&key.0, (f.w, f.h)) {
                            Ok(stream) => {
                                let id = doc.add_object(stream);
                                saved.insert(key, id);
                                Some(id)
                            }
                            Err(e) if only.is_none() => return Err(format!("foto {text}: {e}").into()),
                            Err(_) => None,
                        },
                    },
                    None => None,
                };
                match id {
                    Some(id) => {
                        let name = format!("I{}", id.0);
                        ops += &format!("q {wide} 0 0 {tall} {x} {y} cm /{name} Do Q\n");
                        images.set(name, id);
                    }
                    // cuma bisa terjadi di preview: kotak abu-abu
                    None => ops += &format!("0 0 0 0.15 k {x} {y} {wide} {tall} re f\n"),
                }
                continue;
            }
            if f.kind == Kind::Teks {
                ops += &show(&text, &font, f.size, f.stretch, left, y);
                continue;
            }
            let Some((bars, modules)) = code128::bars(&text) else { continue };
            let module = wide / modules as f32;
            let (quiet, tall) = (module * 10.0, f.h * MM);
            let drop = if f.label { f.size } else { 1.0 };
            // alas putih dengan ruang kosong 10 modul supaya bisa discan
            ops += &format!("0 0 0 0 k {} {} {} {} re f\n",
                left - quiet, y - drop, wide + 2.0 * quiet, tall + drop + 1.0);
            ops += "0 0 0 1 k\n";
            for (at, n) in bars {
                ops += &format!("{} {y} {} {tall} re\n", left + at as f32 * module, n as f32 * module);
            }
            ops += "f\n";
            if f.label {
                let x = left + (wide - f.width(&text) * f.size) / 2.0;
                ops += &show(&text, &font, f.size, 1.0, x, y - f.size * 0.85);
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
        let cut = photo(&dir.join("a.jpg"), (20.0, 25.0)).unwrap();
        let side = |k: &[u8]| cut.dict.get(k).unwrap().as_i64().unwrap();
        assert_eq!((side(b"Width"), side(b"Height")), (236, 295));
        export(&design.to_string_lossy(), &out.to_string_lossy(), &t, None).unwrap();
        assert_eq!(lopdf::Document::load(&out).unwrap().get_pages().len(), 3);
        let _ = std::fs::remove_dir_all(dir);
    }
}
