//! Logika susunan halaman (satuan mm, titik nol kiri bawah), terpisah dari UI dan PDF
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Nup, Saddle, Repeat, Stack, Perfect }

#[derive(Clone, Copy)]
pub struct Cfg {
    pub kind: Kind,
    pub paper: (f32, f32),
    pub item: (f32, f32),
    pub cols: usize,
    pub rows: usize,
    pub duplex: bool,     // cetak bolak-balik (mode tanpa lipatan)
    pub front_only: bool, // cover satu muka
    pub cover_fill: bool, // cover digandakan sebanyak yang muat di lembar
    pub margin: (f32, f32), // rata-rata kiri-kanan, atas-bawah
    pub offset: (f32, f32), // geser akibat margin yang tidak sama
    pub up: usize,          // halaman per sisi di katern lipat, 0 = otomatis
    pub gap: f32,
    pub bleed: f32,
    pub section: usize, // halaman per katern (perfect bound)
    pub fold_gap: f32,  // ruang potong antar pasangan halaman di katern lipat
}

#[derive(Clone)]
pub struct Slot {
    pub page: Option<usize>, // mulai 0, None = kosong
    pub trim: [f32; 4],      // x, y, w, h
    pub clip: [f32; 4],      // x0, y0, x1, y1
    pub flip: bool,          // diputar 180 derajat (katern lipat)
    pub creep: f32,          // kelipatan creep, positif = geser ke kanan
}

pub struct Plan {
    pub w: f32,
    pub h: f32,
    pub cols: usize,
    pub rows: usize,
    pub scale: f32,
    pub rot: bool,
    pub sheets: Vec<Vec<Slot>>,
}

/// Range halaman 1-based (`to` = 0 berarti sampai akhir) jadi indeks [a, b)
pub fn range(total: usize, from: usize, to: usize) -> (usize, usize) {
    let a = from.clamp(1, total.max(1)) - 1;
    let b = if to == 0 { total } else { to.min(total).max(a + 1) };
    (a, b.min(total))
}

/// Kebutuhan kertas: (lembar pas, lembar + cadangan, kelebihan pcs).
/// `repeat`: `qty` adalah pcs per desain, selain itu jumlah set/eksemplar.
pub fn stock(sides: usize, two_sided: bool, per: usize, qty: usize, waste: f32, repeat: bool)
    -> (usize, usize, usize) {
    let physical = if two_sided { sides.div_ceil(2) } else { sides };
    let runs = if repeat { qty.div_ceil(per.max(1)) } else { qty };
    let exact = physical * runs;
    // dikurangi sedikit supaya 100 + 5% tetap 105, bukan 106
    let total = (exact as f64 * (1.0 + waste as f64 / 100.0) - 1e-6).ceil().max(0.0) as usize;
    (exact, total, if repeat { runs * per - qty } else { 0 })
}

/// Indeks halaman yang dipakai. `part`: 0 semua, 1 isi, 2 cover
pub fn select(total: usize, from: usize, to: usize, part: usize, single: bool) -> Vec<usize> {
    let (a, b) = range(total, from, to);
    let all: Vec<usize> = (a..b).collect();
    let (n, edge) = (all.len(), if single { 1 } else { 2 });
    if part == 0 {
        return all;
    }
    if n < 2 * edge {
        return Vec::new();
    }
    let (first, last) = (all[0], all[n - 1]);
    match part {
        1 => all[edge..n - edge].to_vec(),
        // satu muka: diulang supaya sisi depan jadi [belakang | depan]
        _ if single => vec![first, first, last, last],
        _ => vec![first, all[1], all[n - 2], last],
    }
}

/// Margin [atas, bawah, kiri, kanan] jadi (margin, geser)
pub fn sides([t, b, l, r]: [f32; 4]) -> ((f32, f32), (f32, f32)) {
    (((l + r) / 2.0, (t + b) / 2.0), ((l - r) / 2.0, (b - t) / 2.0))
}

pub fn plan(c: Cfg, pages: usize, src: (f32, f32)) -> Result<Plan, &'static str> {
    let mut p = arrange(c, pages, src)?;
    if c.front_only {
        p.sheets.truncate(1);
    }
    let (dx, dy) = c.offset;
    let two_sided = c.duplex || matches!(c.kind, Kind::Saddle | Kind::Perfect);
    for (i, s) in p.sheets.iter_mut().enumerate().flat_map(|(i, v)| v.iter_mut().map(move |s| (i, s))) {
        // di sisi belakang, geseran kiri-kanan dicerminkan supaya tetap pas
        let dx = if two_sided && i % 2 == 1 { -dx } else { dx };
        s.trim[0] += dx;
        s.trim[1] += dy;
        for (i, v) in s.clip.iter_mut().enumerate() {
            *v += if i % 2 == 0 { dx } else { dy };
        }
    }
    Ok(p)
}

/// Halaman tiap posisi: [depan, belakang], baris bawah dulu, lalu baris atas (dicetak kebalik)
const FOLD8: [&[usize]; 2] = [&[8, 1, 5, 4], &[2, 7, 3, 6]];
const FOLD16: [&[usize]; 2] = [&[4, 13, 16, 1, 5, 12, 9, 8], &[2, 15, 14, 3, 7, 10, 11, 6]];

/// Saddle stitch dan perfect bound: kalau muat, satu lembar dilipat jadi katern 8 atau 16 halaman
fn arrange(c: Cfg, pages: usize, src: (f32, f32)) -> Result<Plan, &'static str> {
    let folded = matches!(c.kind, Kind::Saddle | Kind::Perfect);
    if folded && c.cover_fill {
        return cover_fill(c, pages, src);
    }
    let (a, b) = c.paper;
    if !folded || a <= 0.0 || b <= 0.0 || pages == 0 {
        return single(c, pages, src);
    }
    let (iw, ih) = if c.item.0 > 0.0 && c.item.1 > 0.0 { c.item } else { src };
    let (m, between) = ((c.margin.0.max(c.bleed), c.margin.1.max(c.bleed)), c.fold_gap.max(2.0 * c.bleed));
    let spread = 2.0 * iw + c.gap; // c.gap = jarak di punggung
    let fits2 = |room: f32, size: f32, m: f32| 2.0 * size + between + 2.0 * m <= room + 0.01;
    let (long, short) = (a.max(b), a.min(b));
    let options = [(long, short), (short, long)].map(|(w, h)| {
        let tall = c.up != 2 && fits2(h, ih, m.1) && spread + 2.0 * m.0 <= w + 0.01;
        let across = if tall && c.up != 4 && fits2(w, spread, m.0) { 2 } else { 1 };
        (w, h, across, if tall { 2 } else { 1 })
    });
    let (w, h, nx, ny) = if options[1].2 * options[1].3 > options[0].2 * options[0].3 { options[1] } else { options[0] };
    // jumlah yang dipaksa tapi tidak muat
    if (c.up == 4 && ny < 2) || (c.up == 8 && nx * ny < 4) {
        return Err("nofit");
    }
    if ny < 2 {
        return single(c, pages, src);
    }
    let table = if nx == 2 { FOLD16 } else { FOLD8 };
    let size = 8 * nx; // halaman per katern
    let total = pages.div_ceil(size) * size;
    let cols = 2 * nx;
    let left = (w - nx as f32 * spread - (nx - 1) as f32 * between) / 2.0;
    let bottom = (h - 2.0 * ih - between) / 2.0;
    let bl = c.bleed;
    let sheets = (0..total / size * 2).map(|i| {
        let (sig, side) = (i / 2, i % 2);
        table[side].iter().enumerate().map(|(pos, &q)| {
            let (col, row) = (pos % cols, pos / cols);
            // saddle: katern disisipkan satu ke dalam yang lain; perfect bound: ditumpuk
            let n = match c.kind {
                Kind::Saddle if q <= size / 2 => sig * size / 2 + q,
                Kind::Saddle => total - sig * size / 2 - (size - q),
                _ => sig * size + q,
            } - 1;
            let (in_book, len) = if c.kind == Kind::Saddle { (n, total) } else { (q - 1, size) };
            let depth = (in_book.min(len - 1 - in_book) / 2) as f32;
            let right = col % 2; // 0 = kiri punggung, 1 = kanan
            let x = left + (col / 2) as f32 * (spread + between) + right as f32 * (iw + c.gap);
            let y = bottom + row as f32 * (ih + between);
            let mut clip = [x - bl, y - bl, x + iw + bl, y + ih + bl];
            if right == 0 {
                clip[2] = clip[2].min(x + iw + c.gap / 2.0);
            } else {
                clip[0] = clip[0].max(x - c.gap / 2.0);
            }
            Slot {
                page: (n < pages).then_some(n),
                trim: [x, y, iw, ih],
                clip,
                creep: if right == 0 { depth } else { -depth },
                flip: row == 1,
            }
        }).collect()
    }).collect();
    Ok(Plan { w, h, cols, rows: 2, scale: 1.0, rot: false, sheets })
}

/// Bentang cover (2 halaman + punggung) diulang sebanyak yang muat, tegak atau diputar 90 derajat.
/// `pages` = 4 halaman cover yang sudah dipilih: sisi luar [3, 0], sisi dalam [1, 2].
fn cover_fill(c: Cfg, pages: usize, src: (f32, f32)) -> Result<Plan, &'static str> {
    let (iw, ih) = if c.item.0 > 0.0 && c.item.1 > 0.0 { c.item } else { src };
    let bl = c.bleed;
    let (mx, my) = (c.margin.0.max(bl), c.margin.1.max(bl));
    let spine = c.gap;
    let long = 2.0 * iw + spine;
    let between = c.fold_gap.max(2.0 * bl);
    let (mut w, mut h) = c.paper;
    if w <= 0.0 || h <= 0.0 {
        (w, h) = (long + 2.0 * mx, ih + 2.0 * my);
    }
    let count = |size: f32, room: f32| ((room + between + 0.01) / (size + between)).floor().max(0.0) as usize;
    let upright = (count(long, w - 2.0 * mx), count(ih, h - 2.0 * my));
    let turned = (count(ih, w - 2.0 * mx), count(long, h - 2.0 * my));
    let rot = turned.0 * turned.1 > upright.0 * upright.1;
    let (nx, ny) = if rot { turned } else { upright };
    if nx * ny == 0 || pages == 0 {
        return Err("nofit");
    }
    let (cw, ch) = if rot { (ih, long) } else { (long, ih) };
    let ox = (w - nx as f32 * cw - (nx - 1) as f32 * between) / 2.0;
    let oy = (h - ny as f32 * ch - (ny - 1) as f32 * between) / 2.0;
    let sheets = [[3usize, 0], [1, 2]].iter().enumerate().map(|(side, pair)| {
        // sisi belakang: kertas dibalik kiri-kanan, jadi yang diputar menghadap arah sebaliknya
        let back = side == 1;
        let flip = rot && back;
        let mut slots = Vec::new();
        for row in 0..ny {
            for col in 0..nx {
                let mut x = ox + col as f32 * (cw + between);
                let y = oy + (ny - 1 - row) as f32 * (ch + between);
                if back {
                    x = w - x - cw;
                }
                for (k, &p) in pair.iter().enumerate() {
                    // `first` = halaman ini ada di awal bentang (kiri, atau bawah kalau diputar)
                    let first = (k == 0) != flip;
                    let at = if first { 0.0 } else { iw + spine };
                    let trim = if rot { [x, y + at, ih, iw] } else { [x + at, y, iw, ih] };
                    let [tx, ty, tw, th] = trim;
                    let mut clip = [tx - bl, ty - bl, tx + tw + bl, ty + th + bl];
                    // bleed tidak boleh melewati garis lipat
                    let axis = usize::from(rot);
                    if first {
                        clip[axis + 2] = clip[axis + 2].min(trim[axis] + iw + spine / 2.0);
                    } else {
                        clip[axis] = clip[axis].max(trim[axis] - spine / 2.0);
                    }
                    slots.push(Slot { page: (p < pages).then_some(p), trim, clip, flip, creep: 0.0 });
                }
            }
        }
        slots
    }).collect();
    let (cols, rows) = if rot { (nx, 2 * ny) } else { (2 * nx, ny) };
    Ok(Plan { w, h, cols, rows, scale: 1.0, rot, sheets })
}

/// `src` = ukuran potong halaman asal, dipakai kalau ukuran jadi = 0 (ikut file)
fn single(c: Cfg, pages: usize, src: (f32, f32)) -> Result<Plan, &'static str> {
    let saddle = matches!(c.kind, Kind::Saddle | Kind::Perfect);
    let b = c.bleed;
    let (mx, my) = (c.margin.0.max(b), c.margin.1.max(b));
    let g = if saddle { c.gap } else { c.gap.max(2.0 * b) };
    let (iw, ih) = if c.item.0 > 0.0 && c.item.1 > 0.0 { c.item } else { src };
    let (mut w, mut h) = c.paper;
    if w <= 0.0 || h <= 0.0 {
        (w, h) = if saddle { (2.0 * iw + g + 2.0 * mx, ih + 2.0 * my) } else { (320.0, 450.0) };
    }
    if saddle && h > w {
        (w, h) = (h, w);
    }
    let (uw, uh) = (w - 2.0 * mx, h - 2.0 * my);
    let (mut cols, mut rows) = if saddle { (2, 1) } else { (c.cols, c.rows) };
    let count = |a: f32, l: f32| ((l + g + 0.01) / (a + g)).floor().max(0.0) as usize;
    let fit = |a: f32, bb: f32, cl: usize, r: usize| {
        ((uw - (cl - 1) as f32 * g) / (cl as f32 * a)).min((uh - (r - 1) as f32 * g) / (r as f32 * bb))
    };
    let (rot, scale) = if c.kind == Kind::Repeat {
        if cols == 0 || rows == 0 {
            let (p, l) = ((count(iw, uw), count(ih, uh)), (count(ih, uw), count(iw, uh)));
            let rot = l.0 * l.1 > p.0 * p.1;
            (cols, rows) = if rot { l } else { p };
            (rot, 1.0)
        } else {
            let normal = fit(iw, ih, cols, rows) >= 0.999;
            if !normal && fit(ih, iw, cols, rows) < 0.999 {
                return Err("nofit");
            }
            (!normal, 1.0)
        }
    } else {
        if cols == 0 || rows == 0 {
            // otomatis: pilih arah yang muat paling banyak di ukuran 100%
            let (p, l) = ((count(iw, uw), count(ih, uh)), (count(ih, uw), count(iw, uh)));
            (cols, rows) = if l.0 * l.1 > p.0 * p.1 { l } else { p };
            (cols, rows) = (cols.max(1), rows.max(1));
        }
        let (a, r90) = (fit(iw, ih, cols, rows), fit(ih, iw, cols, rows));
        let rot = !saddle && r90.min(1.0) > a.min(1.0);
        (rot, if rot { r90 } else { a }.min(1.0))
    };
    let per = cols * rows;
    if per == 0 || scale <= 0.0 || pages == 0 {
        return Err("nofit");
    }
    let (mut cw, mut ch) = if rot { (ih, iw) } else { (iw, ih) };
    cw *= scale;
    ch *= scale;
    let ox = (w - cols as f32 * cw - (cols - 1) as f32 * g) / 2.0;
    let oy = (h - rows as f32 * ch - (rows - 1) as f32 * g) / 2.0;
    let n4 = pages.div_ceil(4) * 4;
    let two = c.duplex && !saddle;
    let total = match c.kind {
        Kind::Saddle | Kind::Perfect => n4 / 2, // jumlah sisi
        Kind::Repeat if two => pages + pages % 2,
        Kind::Stack if two => pages.div_ceil(2 * per) * 2,
        Kind::Nup if two => pages.div_ceil(per) + pages.div_ceil(per) % 2,
        Kind::Repeat => pages,
        _ => pages.div_ceil(per),
    };
    let sheets = (0..total)
        .map(|i| {
            (0..per)
                .map(|k| {
                    let p = match c.kind {
                        Kind::Nup => i * per + k,
                        Kind::Stack => k * total + i,
                        Kind::Repeat => i,
                        Kind::Saddle | Kind::Perfect => {
                            // saddle = satu katern berisi semua halaman
                            let sec = if c.kind == Kind::Perfect { (c.section / 4).max(1) * 4 } else { n4 };
                            let base = i / (sec / 2) * sec;
                            let len = sec.min(n4 - base);
                            let s = i % (sec / 2) / 2;
                            let pair = if i % 2 == 0 {
                                [len - 1 - 2 * s, 2 * s]
                            } else {
                                [2 * s + 1, len - 2 - 2 * s]
                            };
                            base + pair[k]
                        }
                    };
                    // sisi belakang dicerminkan kiri-kanan
                    let column = if two && i % 2 == 1 { cols - 1 - k % cols } else { k % cols };
                    let x = ox + column as f32 * (cw + g);
                    let y = oy + (rows - 1 - k / cols) as f32 * (ch + g);
                    let mut clip = [x - b, y - b, x + cw + b, y + ch + b];
                    if saddle {
                        // bleed tidak boleh melewati garis lipat
                        if k == 0 {
                            clip[2] = clip[2].min(w / 2.0);
                        } else {
                            clip[0] = clip[0].max(w / 2.0);
                        }
                    }
                    // lembar makin dalam, isi makin digeser ke arah lipatan
                    let creep = if saddle {
                        let sec = if c.kind == Kind::Perfect { (c.section / 4).max(1) * 4 } else { n4 };
                        let depth = (i % (sec / 2) / 2) as f32;
                        if k == 0 { depth } else { -depth }
                    } else {
                        0.0
                    };
                    Slot { page: (p < pages).then_some(p), trim: [x, y, cw, ch], clip, creep, flip: false }
                })
                .collect()
        })
        .collect();
    Ok(Plan { w, h, cols, rows, scale, rot, sheets })
}

/// Garis tanda potong. `sheet` = ukuran kertas (mm), `off` = jarak dari garis potong, `length` = panjang (mm)
pub fn marks(slots: &[Slot], sheet: (f32, f32), bleed: f32, off: f32, length: f32) -> Vec<[f32; 4]> {
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for s in slots {
        let [x, y, w, h] = s.trim;
        xs.extend([x, x + w]);
        ys.extend([y, y + h]);
    }
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    ys.sort_by(f32::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    let (Some(&l), Some(&r), Some(&bt), Some(&tp)) = (xs.first(), xs.last(), ys.first(), ys.last()) else {
        return Vec::new();
    };
    let off = off.max(bleed); // jangan masuk area bleed
    let len_l = (l - off).min(length);
    let len_r = (sheet.0 - r - off).min(length);
    let len_b = (bt - off).min(length);
    let len_t = (sheet.1 - tp - off).min(length);
    let mut out = Vec::new();
    for x in xs {
        if len_b > 0.0 {
            out.push([x, bt - off, x, bt - off - len_b]);
        }
        if len_t > 0.0 {
            out.push([x, tp + off, x, tp + off + len_t]);
        }
    }
    for y in ys {
        if len_l > 0.0 {
            out.push([l - off, y, l - off - len_l, y]);
        }
        if len_r > 0.0 {
            out.push([r + off, y, r + off + len_r, y]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn cover_a5_dua_per_lembar() {
        let c = Cfg { kind: Kind::Saddle, paper: (480.0, 320.0), item: (148.0, 210.0), cols: 0, rows: 0,
            duplex: false, front_only: false, cover_fill: true, margin: (8.0, 8.0), offset: (0.0, 0.0), up: 2, gap: 0.0, bleed: 0.0, section: 16, fold_gap: 0.0 };
        let p = super::plan(c, 4, (148.0, 210.0)).unwrap();
        assert!(p.rot);
        assert_eq!((p.sheets.len(), p.sheets[0].len()), (2, 4));
        let pages: Vec<_> = p.sheets[0].iter().map(|s| s.page).collect();
        assert_eq!(pages, [Some(3), Some(0), Some(3), Some(0)]);
        // luar: cover depan di atas; dalam (dibalik): halaman 2 di atas
        assert!(p.sheets[0][1].trim[1] > p.sheets[0][0].trim[1]);
        assert!(p.sheets[1][0].trim[1] > p.sheets[1][1].trim[1] && p.sheets[1][0].flip);
        // tiap cover punya pasangan tepat di baliknya
        assert!((p.sheets[0][0].trim[0] - (480.0 - p.sheets[1][0].trim[0] - 210.0)).abs() < 0.01);
        assert_eq!(super::plan(Cfg { front_only: true, ..c }, 4, (148.0, 210.0)).unwrap().sheets.len(), 1);
        assert!(super::plan(Cfg { paper: (200.0, 200.0), ..c }, 4, (148.0, 210.0)).is_err());
    }

    use super::*;

    fn first(kind: Kind, sheet: usize) -> (usize, Vec<usize>) {
        let n = if kind == Kind::Repeat { 0 } else { 2 };
        let c = Cfg { kind, paper: (320.0, 450.0), item: (148.0, 210.0), cols: n, rows: n,
            duplex: false, front_only: false, cover_fill: false, margin: (8.0, 8.0), offset: (0.0, 0.0), up: 0, gap: 4.0, bleed: 0.0, section: 16, fold_gap: 0.0 };
        let p = plan(c, 16, c.item).unwrap();
        (p.sheets.len(), p.sheets[sheet].iter().map(|s| s.page.unwrap() + 1).collect())
    }

    #[test]
    fn perfect_bound_per_katern() {
        let c = Cfg { kind: Kind::Perfect, paper: (320.0, 450.0), item: (148.0, 210.0), cols: 2, rows: 1,
            duplex: false, front_only: false, cover_fill: false, margin: (8.0, 8.0), offset: (0.0, 0.0), up: 0, gap: 0.0, bleed: 0.0, section: 16, fold_gap: 0.0 };
        let p = plan(c, 32, c.item).unwrap();
        let pages: Vec<_> = p.sheets[0].iter().map(|s| s.page.unwrap() + 1).collect();
        assert_eq!((p.sheets.len(), pages), (8, vec![8, 1, 5, 4]));
    }

    #[test]
    fn creep_ke_arah_lipatan() {
        let c = Cfg { kind: Kind::Saddle, paper: (320.0, 450.0), item: (148.0, 210.0), cols: 2, rows: 1,
            duplex: false, front_only: false, cover_fill: false, margin: (8.0, 8.0), offset: (0.0, 0.0), up: 0, gap: 0.0, bleed: 0.0, section: 16, fold_gap: 0.0 };
        let p = plan(c, 16, c.item).unwrap();
        let creep: Vec<_> = p.sheets[2].iter().map(|s| s.creep).collect();
        assert_eq!(creep, vec![2.0, -2.0, 3.0, -3.0]);
    }

    #[test]
    fn hitungan_bahan() {
        // kartu nama 2 muka, 25 per lembar, pesan 1000
        assert_eq!(stock(2, true, 25, 1000, 5.0, true), (40, 42, 0));
        // buku 16 halaman, 2 per sisi, 100 eksemplar
        assert_eq!(stock(8, true, 2, 100, 5.0, false), (400, 420, 0));
    }

    #[test]
    fn pisah_cover() {
        assert_eq!(select(10, 1, 0, 2, false), vec![0, 1, 8, 9]);
        assert_eq!(select(10, 1, 0, 1, false), vec![2, 3, 4, 5, 6, 7]);
        assert_eq!(select(10, 1, 0, 1, true), (1..9).collect::<Vec<_>>());
    }

    #[test]
    fn sesuai_brief() {
        assert_eq!(first(Kind::Nup, 0), (4, vec![1, 2, 3, 4]));
        assert_eq!(first(Kind::Saddle, 0), (4, vec![16, 1, 13, 4]));
        assert_eq!(first(Kind::Saddle, 1), (4, vec![2, 15, 3, 14]));
        assert_eq!(first(Kind::Repeat, 0), (16, vec![1, 1, 1, 1]));
        assert_eq!(first(Kind::Stack, 0), (4, vec![1, 5, 9, 13]));
    }

    #[test]
    fn marks_batas_dan_dedup() {
        assert!(marks(&[], (320.0, 450.0), 0.0, 2.0, 5.0).is_empty());
        let a = Slot { page: Some(0), trim: [10.0, 10.0, 100.0, 100.0], clip: [10.0, 10.0, 110.0, 110.0], flip: false, creep: 0.0 };
        let b = Slot { page: Some(1), trim: [110.0, 10.0, 100.0, 100.0], clip: [110.0, 10.0, 210.0, 110.0], flip: false, creep: 0.0 };
        // kertas 214 x 120: kanan tersisa 2 mm setelah offset 2 mm, sisi lain penuh 5 mm
        let m = marks(&[a, b], (214.0, 120.0), 0.0, 2.0, 5.0);
        // 3 nilai x unik x 2 sisi + 2 nilai y unik x 2 sisi = 10 garis
        assert_eq!(m.len(), 10);
        assert!(m.iter().any(|l| (l[0] - 212.0).abs() < 0.01 && (l[2] - 214.0).abs() < 0.01));
    }
}
