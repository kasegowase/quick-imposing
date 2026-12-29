//! Tile: pecah halaman besar jadi beberapa lembar untuk disambung
use crate::{layout, load, write, Res, Sheet, MM};

#[derive(Clone, Copy)]
pub struct Tile {
    pub paper: (f32, f32),
    pub width: f32, // lebar jadi poster (mm), 0 = ukuran asli
    pub overlap: f32,
    pub margin: f32,
}

/// Jumlah (kolom, baris) untuk satu ukuran kertas
fn count(size: (f32, f32), paper: (f32, f32), t: Tile) -> (usize, usize) {
    let one = |len: f32, sheet: f32| {
        let room = (sheet - 2.0 * t.margin - t.overlap).max(1.0);
        ((len - t.overlap - 0.01) / room).ceil().max(1.0) as usize
    };
    (one(size.0, paper.0), one(size.1, paper.1))
}

/// Arah kertas dengan lembar paling sedikit: (kertas, kolom, baris)
pub fn grid(size: (f32, f32), t: Tile) -> ((f32, f32), usize, usize) {
    let (a, b) = t.paper;
    let (p, q) = (count(size, (a, b), t), count(size, (b, a), t));
    if q.0 * q.1 < p.0 * p.1 { ((b, a), q.0, q.1) } else { ((a, b), p.0, p.1) }
}

pub fn export(input: &str, output: &str, t: Tile) -> Res<()> {
    if t.paper.0.min(t.paper.1) <= 2.0 * t.margin + t.overlap + 10.0 {
        return Err("kertas terlalu kecil untuk margin dan sambungan".into());
    }
    let (doc, pages) = load(input)?;
    let mut sheets = Vec::new();
    let mut size = None;
    for (n, &page) in pages.iter().enumerate() {
        let k = if t.width > 0.0 { t.width * MM / page.w } else { 1.0 };
        let (w, h) = (page.w * k / MM, page.h * k / MM);
        let (paper, cols, rows) = grid((w, h), t);
        // semua lembar dalam satu file memakai arah kertas halaman pertama
        let paper = *size.get_or_insert(paper);
        let (cols, rows) = if size == Some(paper) { count((w, h), paper, t) } else { (cols, rows) };
        let (cw, ch) = (paper.0 - 2.0 * t.margin, paper.1 - 2.0 * t.margin);
        for row in 0..rows {
            for col in 0..cols {
                let left = col as f32 * (cw - t.overlap);
                let top = row as f32 * (ch - t.overlap);
                let (vw, vh) = ((w - left).min(cw), (h - top).min(ch));
                let (x, y) = (t.margin, paper.1 - t.margin - vh);
                let mut sheet = Sheet::default();
                let name = format!("P{}", page.id.0);
                let (dx, dy) = ((x - left) * MM, (y - (h - top - vh)) * MM);
                sheet.ops += &format!(
                    "q {} {} {} {} re W n {k} 0 0 {k} {dx} {dy} cm /{name} Do Q\n",
                    x * MM, y * MM, vw * MM, vh * MM);
                sheet.xobjects.set(name, page.id);
                let slot = layout::Slot {
                    page: None, trim: [x, y, vw, vh], clip: [x, y, x + vw, y + vh],
                    creep: 0.0, flip: false,
                };
                for line in layout::marks(&[slot], paper, 0.0, 1.0, 5.0) {
                    sheet.line(line, 0.25);
                }
                let label = format!("hal {}  baris {}  kolom {}", n + 1, row + 1, col + 1);
                sheet.text((x + 8.0) * MM, (y - 4.0).max(1.0) * MM, 6.0, false, &label);
                sheets.push(sheet);
            }
        }
    }
    let paper = size.ok_or("tidak ada halaman")?;
    write(doc, sheets, paper.0 * MM, paper.1 * MM, output)
}
