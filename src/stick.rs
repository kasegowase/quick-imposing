//! Stick on text & numbers: tulis teks dan nomor ke halaman PDF
use crate::{load, write, Res, Sheet, MM};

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

/// `only`: hanya tulis halaman itu (untuk preview), nomornya tetap sama
pub fn export(input: &str, output: &str, s: &Stick, only: Option<usize>) -> Res<()> {
    let (doc, pages) = load(input)?;
    let mut sheets = Vec::new();
    let mut seen = 0; // halaman yang lolos rentang dan ganjil/genap
    let mut stamped = 0;
    for (i, page) in pages.iter().enumerate() {
        let n = i + 1;
        let mut sheet = Sheet { size: Some((page.w, page.h)), ..Default::default() };
        let name = format!("P{}", page.id.0);
        sheet.ops += &format!("q /{name} Do Q\n");
        sheet.xobjects.set(name, page.id);
        let chosen = n >= s.from && (s.to == 0 || n <= s.to)
            && (s.parity == 0 || n % 2 == s.parity % 2);
        if chosen {
            if seen % s.every.max(1) == 0 {
                let mut text = s.before.clone();
                if s.numbering {
                    let value = s.start + stamped / s.repeat.max(1) * s.step;
                    text += &format!("{value:0w$}", w = s.digits.clamp(1, 12));
                }
                text += &s.after;
                stamped += 1;
                let (dx, dy, wide) = (s.x * MM, s.y * MM, width(&text, s.font) * s.size);
                let x = match s.anchor % 3 {
                    0 => dx,
                    1 => (page.w - wide) / 2.0 + dx,
                    _ => page.w - dx - wide,
                };
                let y = if s.anchor < 3 { page.h - dy - s.size * 0.72 } else { dy };
                let color = if s.registration { "1 1 1 1" } else { "0 0 0 1" };
                sheet.ops += &format!("q BT {color} k /F{} {} Tf {x} {y} Td ({}) Tj ET Q\n",
                    s.font, s.size, escape(&text));
            }
            seen += 1;
        }
        if only.map_or(true, |p| p == n) {
            sheets.push(sheet);
        }
    }
    write(doc, sheets, 0.0, 0.0, output)
}
