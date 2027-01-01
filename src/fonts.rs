//! Font TTF yang terpasang di sistem: daftar, ukuran huruf, dan penanaman ke PDF
use crate::Res;
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use std::path::PathBuf;

/// Satu pilihan di daftar; isi filenya baru dibaca saat dipilih
pub struct Entry {
    pub name: String,
    path: PathBuf,
    ps: String,
    italic: bool,
}

pub struct SysFont {
    pub name: String,
    pub embed: bool, // false = lisensinya tidak mengizinkan ditanam
    ps: String,
    data: Vec<u8>,
    widths: Vec<u16>, // kode WinAnsi 32..=255, per 1000 em
    bbox: [i64; 4],
    ascent: i64,
    descent: i64,
    cap: i64,
    italic: bool,
}

impl PartialEq for SysFont {
    fn eq(&self, other: &Self) -> bool {
        self.ps == other.ps && self.name == other.name
    }
}

pub fn list() -> Vec<Entry> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let mut out: Vec<Entry> = db.faces().filter_map(|face| {
        let fontdb::Source::File(path) = &face.source else { return None };
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ttf")) {
            return None;
        }
        let family = &face.families.first()?.0;
        let weight = match face.weight.0 {
            0..=149 => " Thin",
            150..=249 => " ExtraLight",
            250..=349 => " Light",
            350..=449 => "",
            450..=549 => " Medium",
            550..=649 => " SemiBold",
            650..=749 => " Bold",
            750..=849 => " ExtraBold",
            _ => " Black",
        };
        let italic = face.style != fontdb::Style::Normal;
        let name = format!("{family}{weight}{}", if italic { " Italic" } else { "" });
        let ps = face.post_script_name.clone();
        Some(Entry { name, path: path.clone(), ps, italic })
    }).collect();
    out.sort_by_key(|e| e.name.to_lowercase());
    out.dedup_by(|a, b| a.name == b.name);
    out
}

/// Huruf untuk satu kode WinAnsi yang kita pakai
fn winansi(code: u8) -> Option<char> {
    match code {
        32..=126 | 160..=255 => Some(code as char),
        0x80 => Some('€'),
        0x91 => Some('‘'),
        0x92 => Some('’'),
        0x93 => Some('“'),
        0x94 => Some('”'),
        0x96 => Some('–'),
        0x97 => Some('—'),
        _ => None,
    }
}

pub fn load(entry: &Entry) -> Res<SysFont> {
    let data = std::fs::read(&entry.path)?;
    if !(data.starts_with(&[0, 1, 0, 0]) || data.starts_with(b"true")) {
        return Err("font ini bukan TrueType".into());
    }
    let face = ttf_parser::Face::parse(&data, 0).map_err(|_| "font tidak terbaca")?;
    if face.glyph_index('A').is_none() || face.glyph_index('a').is_none() {
        return Err("font ini tidak punya huruf Latin".into());
    }
    let scale = 1000.0 / f32::from(face.units_per_em());
    let to = |v: i16| (f32::from(v) * scale).round() as i64;
    let widths = (32..=255u8).map(|code| {
        winansi(code)
            .and_then(|c| face.glyph_index(c))
            .and_then(|g| face.glyph_hor_advance(g))
            .map_or(0, |w| (f32::from(w) * scale).round() as u16)
    }).collect();
    let b = face.global_bounding_box();
    let bbox = [to(b.x_min), to(b.y_min), to(b.x_max), to(b.y_max)];
    let (ascent, descent) = (to(face.ascender()), to(face.descender()));
    let cap = face.capital_height().map_or(ascent, to);
    let embed = !matches!(face.permissions(), Some(ttf_parser::Permissions::Restricted));
    let ps = entry.ps.replace(' ', "");
    Ok(SysFont { name: entry.name.clone(), embed, ps, data, widths, bbox, ascent, descent, cap, italic: entry.italic })
}

impl SysFont {
    /// Lebar satu kode WinAnsi dalam 1/1000 em
    pub fn advance(&self, code: u8) -> u16 {
        self.widths.get(usize::from(code.saturating_sub(32))).copied().unwrap_or(0)
    }

    pub fn add_to(&self, doc: &mut Document) -> ObjectId {
        let flags: i64 = if self.italic { 32 + 64 } else { 32 };
        let mut descriptor = dictionary! {
            "Type" => "FontDescriptor", "FontName" => self.ps.as_str(), "Flags" => flags,
            "FontBBox" => self.bbox.iter().map(|&v| Object::from(v)).collect::<Vec<_>>(),
            "ItalicAngle" => if self.italic { -12i64 } else { 0i64 },
            "Ascent" => self.ascent, "Descent" => self.descent, "CapHeight" => self.cap, "StemV" => 80i64,
        };
        if self.embed {
            let file = doc.add_object(Stream::new(
                dictionary! { "Length1" => self.data.len() as i64 }, self.data.clone()));
            descriptor.set("FontFile2", file);
        }
        let descriptor = doc.add_object(descriptor);
        doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => self.ps.as_str(),
            "Encoding" => "WinAnsiEncoding", "FirstChar" => 32i64, "LastChar" => 255i64,
            "Widths" => self.widths.iter().map(|&w| Object::from(i64::from(w))).collect::<Vec<_>>(),
            "FontDescriptor" => descriptor,
        })
    }

    #[cfg(test)]
    pub fn dummy(embed: bool) -> Self {
        Self { name: "Uji".into(), embed, ps: "Uji".into(), data: vec![0; 16], widths: vec![500; 224],
            bbox: [0, 0, 1000, 1000], ascent: 800, descent: -200, cap: 700, italic: false }
    }
}
