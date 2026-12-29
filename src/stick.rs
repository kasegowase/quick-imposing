//! Stick on text & numbers: tulis teks dan nomor ke halaman PDF
use crate::{open_doc, to_xobject, write, Res, Sheet, MM};

pub const FONTS: [&str; 3] = ["Helvetica", "Times-Roman", "Courier"];

#[derive(Clone, PartialEq)]
pub struct Stick {
    pub numbering: bool,
    pub start: usize,
    pub digits: usize,
    pub repeat: usize, // tiap nomor dipakai sekian kali
    pub step: usize,   // lalu naik sekian
    pub before: String,
    pub after: String,
    pub every: usize,
    pub font: usize,
    pub size: f32, // pt
    pub registration: bool,
    pub anchor: usize, // 0..3 atas (kiri, tengah, kanan), 3..6 bawah
    pub x: f32,        // mm
    pub y: f32,
    pub from: usize,
    pub to: usize,     // 0 = halaman terakhir
    pub parity: usize, // 0 semua, 1 ganjil, 2 genap
}

impl Default for Stick {
    fn default() -> Self {
        Self { numbering: true, start: 1, digits: 1, repeat: 1, step: 1, before: String::new(),
            after: String::new(), every: 1, font: 0, size: 12.0, registration: false, anchor: 4,
            x: 0.0, y: 8.0, from: 1, to: 0, parity: 0 }
    }
}

/// Perkiraan lebar teks (dalam em); angka tepat, huruf mendekati
fn width(text: &str, font: usize) -> f32 {
    text.chars().map(|c| match (font, c) {
        (2, _) => 0.6,
        (_, '0'..='9') => if font == 0 { 0.556 } else { 0.5 },
        (_, ' ' | '.' | ',' | ':' | 'i' | 'l' | 'I') => 0.27,
        (_, 'A'..='Z') => 0.69,
        _ => if font == 0 { 0.53 } else { 0.47 },
    }).sum()
}

fn escape(text: &str) -> String {
    text.chars().map(|c| match c {
        '(' | ')' | '\\' => format!("\\{c}"),
        c if c.is_ascii() && !c.is_ascii_control() => c.to_string(),
        _ => "?".to_string(),
    }).collect()
}

/// Hitung teks untuk halaman ke-`n` (mulai 1) sambil memajukan penghitung `seen`/`stamped`
fn next_text(s: &Stick, n: usize, seen: &mut usize, stamped: &mut usize) -> Option<String> {
    let chosen = n >= s.from && (s.to == 0 || n <= s.to)
        && (s.parity == 0 || n % 2 == s.parity % 2);
    if !chosen {
        return None;
    }
    let out = if *seen % s.every.max(1) == 0 {
        let mut text = s.before.clone();
        if s.numbering {
            let value = s.start + *stamped / s.repeat.max(1) * s.step;
            text += &format!("{value:0w$}", w = s.digits.clamp(1, 12));
        }
        text += &s.after;
        *stamped += 1;
        Some(text)
    } else {
        None
    };
    *seen += 1;
    out
}

/// Tambah teks/nomor ke `sheet` jika halaman/lembar ke-`n` (mulai 1) lolos filter
pub(crate) fn stamp_sheet(sheet: &mut Sheet, s: &Stick, n: usize, (w, h): (f32, f32),
    seen: &mut usize, stamped: &mut usize) {
    let Some(text) = next_text(s, n, seen, stamped) else { return };
    let (dx, dy, wide) = (s.x * MM, s.y * MM, width(&text, s.font) * s.size);
    let x = match s.anchor % 3 {
        0 => dx,
        1 => (w - wide) / 2.0 + dx,
        _ => w - dx - wide,
    };
    let y = if s.anchor < 3 { h - dy - s.size * 0.72 } else { dy };
    let color = if s.registration { "1 1 1 1" } else { "0 0 0 1" };
    sheet.ops += &format!("q BT {color} k /F{} {} Tf {x} {y} Td ({}) Tj ET Q\n",
        s.font.min(FONTS.len() - 1), s.size, escape(&text));
}

/// `only`: hanya bangun dan tulis halaman itu (untuk preview), nomornya tetap sama
pub fn export(input: &str, output: &str, s: &Stick, only: Option<usize>) -> Res<()> {
    let (mut doc, ids) = open_doc(input)?;
    let mut sheets = Vec::new();
    let mut seen = 0; // halaman yang lolos rentang dan ganjil/genap
    let mut stamped = 0;
    for (i, id) in ids.into_iter().enumerate() {
        let n = i + 1;
        if let Some(p) = only {
            if n > p {
                break;
            }
            if n < p {
                let _ = next_text(s, n, &mut seen, &mut stamped);
                continue;
            }
        }
        let page = to_xobject(&mut doc, id)?;
        let mut sheet = Sheet { size: Some((page.w, page.h)), ..Default::default() };
        let name = format!("P{}", page.id.0);
        sheet.ops += &format!("q /{name} Do Q\n");
        sheet.xobjects.set(name, page.id);
        stamp_sheet(&mut sheet, s, n, (page.w, page.h), &mut seen, &mut stamped);
        sheets.push(sheet);
    }
    write(doc, sheets, 0.0, 0.0, output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urutan_nomor_parity_dan_lompat() {
        let s = Stick { start: 10, digits: 3, every: 2, parity: 1, from: 1, to: 10, ..Default::default() };
        let (mut seen, mut stamped) = (0, 0);
        let got: Vec<_> = (1..=6).map(|n| next_text(&s, n, &mut seen, &mut stamped)).collect();
        assert_eq!(got, vec![Some("010".into()), None, None, None, Some("011".into()), None]);
    }
}
