//! Page tools: gandakan, pindah, hapus, dan putar halaman PDF

use crate::{inherited, Res};
use lopdf::{dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

/// Rentang halaman (mulai dari 1). `parity`: 0 semua, 1 ganjil, 2 genap.
#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub from: usize,
    pub to: usize,
    pub parity: u8,
}

impl Range {
    fn has(&self, page: usize) -> bool {
        page >= self.from && page <= self.to && (self.parity == 0 || page % 2 == usize::from(self.parity % 2))
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Op {
    /// `copies` = jumlah akhir tiap halaman
    Duplicate { range: Range, copies: usize, collate: bool },
    /// `after` = 0 berarti sebelum halaman pertama
    Move { from: usize, to: usize, after: usize },
    Delete { range: Range },
    /// derajat searah jarum jam
    Rotate { range: Range, degrees: i64 },
}

/// Susunan halaman baru: (indeks halaman asal, tambahan putaran)
pub fn sequence(op: Op, count: usize) -> Result<Vec<(usize, i64)>, &'static str> {
    let (from, to) = match op {
        Op::Move { from, to, .. } => (from, to),
        Op::Duplicate { range, .. } | Op::Delete { range } | Op::Rotate { range, .. } => (range.from, range.to),
    };
    if from == 0 || from > to || to > count {
        return Err("Rentang halaman tidak valid");
    }
    let all: Vec<(usize, i64)> = (0..count).map(|i| (i, 0)).collect();
    let out = match op {
        Op::Duplicate { range, copies, collate } => {
            let picked: Vec<(usize, i64)> = all.iter().copied().filter(|p| range.has(p.0 + 1)).collect();
            if picked.len().saturating_mul(copies) > 20_000 {
                return Err("Hasilnya terlalu banyak halaman");
            }
            if collate {
                // blok 1 2 3 diulang utuh, ditaruh di tempat rentang itu
                let mut out = all[..from - 1].to_vec();
                for n in 0..copies.max(1) {
                    out.extend(all[from - 1..to].iter().filter(|p| n == 0 || range.has(p.0 + 1)));
                }
                out.extend_from_slice(&all[to..]);
                out
            } else {
                all.iter()
                    .flat_map(|&p| std::iter::repeat(p).take(if range.has(p.0 + 1) { copies.max(1) } else { 1 }))
                    .collect()
            }
        }
        Op::Move { after, .. } => {
            if after > count || (after >= from && after < to) {
                return Err("Tujuan ada di dalam halaman yang dipindah");
            }
            let moved = &all[from - 1..to];
            let mut out = Vec::with_capacity(count);
            if after == 0 {
                out.extend_from_slice(moved);
            }
            for &p in &all {
                let page = p.0 + 1;
                if page < from || page > to {
                    out.push(p);
                }
                if page == after {
                    out.extend_from_slice(moved);
                }
            }
            out
        }
        Op::Delete { range } => all.into_iter().filter(|p| !range.has(p.0 + 1)).collect(),
        Op::Rotate { range, degrees } => all.into_iter()
            .map(|(i, _)| (i, if range.has(i + 1) { degrees } else { 0 }))
            .collect(),
    };
    if out.is_empty() {
        return Err("Tidak boleh menghapus semua halaman");
    }
    Ok(out)
}

/// Tulis PDF baru hasil operasi; mengembalikan jumlah halamannya
pub fn apply(input: &str, output: &str, op: Op) -> Res<usize> {
    rebuild(input, output, |count| sequence(op, count))
}

/// Urutan baru setelah halaman terpilih dipindah atau disalin ke depan indeks `at`
/// (0..=jumlah halaman, dihitung dari urutan lama)
pub fn reorder(count: usize, selected: &BTreeSet<usize>, at: usize, copy: bool) -> Vec<(usize, i64)> {
    let at = at.min(count);
    let kept = |i: &usize| copy || !selected.contains(i);
    (0..at).filter(kept)
        .chain(selected.iter().copied().filter(|&i| i < count))
        .chain((at..count).filter(kept))
        .map(|i| (i, 0))
        .collect()
}

pub fn arrange(input: &str, output: &str, selected: &BTreeSet<usize>, at: usize, copy: bool) -> Res<usize> {
    rebuild(input, output, |count| Ok(reorder(count, selected, at, copy)))
}

/// Halaman terpilih (mulai 0) diputar, atau dihapus kalau `degrees` kosong
pub fn apply_list(input: &str, output: &str, selected: &BTreeSet<usize>, degrees: Option<i64>) -> Res<usize> {
    rebuild(input, output, |count| {
        let out: Vec<(usize, i64)> = (0..count)
            .filter(|i| degrees.is_some() || !selected.contains(i))
            .map(|i| (i, degrees.filter(|_| selected.contains(&i)).unwrap_or(0)))
            .collect();
        if out.is_empty() {
            return Err("Tidak boleh menghapus semua halaman");
        }
        Ok(out)
    })
}

fn rebuild(input: &str, output: &str,
    plan: impl FnOnce(usize) -> Result<Vec<(usize, i64)>, &'static str>) -> Res<usize> {
    let mut doc = Document::load(input)?;
    let old: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let order = plan(old.len())?;
    let root = doc.catalog()?.get(b"Pages")?.as_reference()?;

    // pohon halaman diratakan, jadi warisan dari induk disalin ke tiap halaman dulu
    let mut pages = Vec::with_capacity(old.len());
    for &id in &old {
        let mut dict = doc.get_dictionary(id)?.clone();
        for key in ["Resources", "MediaBox", "CropBox", "Rotate"] {
            if let Some(value) = inherited(&doc, id, key.as_bytes()) {
                dict.set(key, value);
            }
        }
        dict.set("Parent", root);
        pages.push(dict);
    }

    let mut used = vec![false; old.len()];
    let mut kids = Vec::with_capacity(order.len());
    for &(i, extra) in &order {
        let mut dict = pages[i].clone();
        if extra != 0 {
            let now = dict.get(b"Rotate").and_then(Object::as_i64).unwrap_or(0);
            dict.set("Rotate", (now + extra).rem_euclid(360));
        }
        // salinan kedua dan seterusnya jadi objek halaman baru, isinya dipakai bersama
        let id = if used[i] {
            doc.add_object(dict)
        } else {
            used[i] = true;
            doc.objects.insert(old[i], Object::Dictionary(dict));
            old[i]
        };
        kids.push(Object::Reference(id));
    }
    let total = kids.len();
    let tree = doc.get_object_mut(root)?.as_dict_mut()?;
    tree.set("Kids", kids);
    tree.set("Count", total as i64);
    doc.prune_objects();
    crate::save(&mut doc, output)?;
    Ok(total)
}

/// "1,3,5-8" -> indeks mulai 0; `None` kalau tidak valid
pub fn parse_list(text: &str, count: usize) -> Option<BTreeSet<usize>> {
    let mut out = BTreeSet::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b) = (a.trim().parse::<usize>().ok()?, b.trim().parse::<usize>().ok()?);
        if a == 0 || a > b || b > count {
            return None;
        }
        out.extend(a - 1..b);
    }
    (!out.is_empty()).then_some(out)
}

/// Potongan [atas, bawah, kiri, kanan] menurut tampilan -> kotak halaman baru.
/// `rotate` = putaran halaman; hasilnya dalam koordinat asli halaman.
fn cropped(b: [f32; 4], rotate: i32, [t, bt, l, r]: [f32; 4]) -> [f32; 4] {
    let [left, bottom, right, top] = match rotate.rem_euclid(360) {
        90 => [t, l, bt, r],
        180 => [r, t, l, bt],
        270 => [bt, r, t, l],
        _ => [l, bt, r, t],
    };
    [b[0] + left, b[1] + bottom, b[2] - right, b[3] - top]
}

/// Potong batas halaman terpilih. Isinya tidak dibuang, hanya tidak ditampilkan.
pub fn crop(input: &str, output: &str, selected: &BTreeSet<usize>, cut: [f32; 4]) -> Res<usize> {
    let (mut doc, ids) = crate::open_doc(input)?;
    for (i, &id) in ids.iter().enumerate() {
        if !selected.contains(&i) {
            continue;
        }
        let (b, rotate, w, h) = crate::page_metrics(&doc, id)?;
        if w - cut[2] - cut[3] < 5.0 || h - cut[0] - cut[1] < 5.0 {
            return Err(format!("Potongan terlalu besar untuk halaman {}", i + 1).into());
        }
        let boxed: Vec<Object> = cropped(b, rotate, cut).iter().map(|&v| v.into()).collect();
        let page = doc.get_object_mut(id)?.as_dict_mut()?;
        page.set("MediaBox", boxed.clone());
        page.set("CropBox", boxed);
        for key in [&b"BleedBox"[..], b"TrimBox", b"ArtBox"] {
            page.remove(key);
        }
    }
    crate::save(&mut doc, output)?;
    Ok(ids.len())
}

/// Tulis PDF halaman kosong seukuran `w` x `h` pt
pub fn blank(output: &str, w: f32, h: f32) -> Res<()> {
    let mut doc = Document::with_version("1.5");
    let root = doc.new_object_id();
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => root, "MediaBox" => vec![0.into(), 0.into(), w.into(), h.into()],
    });
    doc.objects.insert(root, Object::Dictionary(dictionary! {
        "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
    }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    doc.trailer.set("Root", catalog);
    crate::save(&mut doc, output)?;
    Ok(())
}

/// Salin warisan induk ke tiap halaman supaya halamannya bisa dipindah pohon
fn flatten(doc: &mut Document) -> Res<Vec<ObjectId>> {
    let ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for &id in &ids {
        let mut dict = doc.get_dictionary(id)?.clone();
        for key in ["Resources", "MediaBox", "CropBox", "Rotate"] {
            if let Some(value) = inherited(doc, id, key.as_bytes()) {
                dict.set(key, value);
            }
        }
        doc.objects.insert(id, Object::Dictionary(dict));
    }
    Ok(ids)
}

/// Buang halaman `remove` (mulai 0) lalu sisipkan semua halaman `other` sebelum indeks `at`
pub fn splice(input: &str, output: &str, remove: &BTreeSet<usize>, at: usize, mut other: Document) -> Res<usize> {
    let mut doc = Document::load(input)?;
    let old = flatten(&mut doc)?;
    let root = doc.catalog()?.get(b"Pages")?.as_reference()?;
    other.renumber_objects_with(doc.max_id + 1);
    let added = flatten(&mut other)?;
    doc.max_id = other.max_id;
    doc.objects.extend(other.objects);

    let at = at.min(old.len());
    let keep = |from: usize, to: usize| (from..to).filter(|i| !remove.contains(i)).map(|i| old[i]).collect::<Vec<_>>();
    let order = [keep(0, at), added, keep(at, old.len())].concat();
    for &id in &order {
        doc.get_object_mut(id)?.as_dict_mut()?.set("Parent", root);
    }
    let total = order.len();
    let tree = doc.get_object_mut(root)?.as_dict_mut()?;
    tree.set("Kids", order.into_iter().map(Object::Reference).collect::<Vec<_>>());
    tree.set("Count", total as i64);
    doc.prune_objects();
    crate::save(&mut doc, output)?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sisa_prev_dari_file_asal_tidak_ikut_tersimpan() {
        let path = std::env::temp_dir().join(format!("qi-prev-{}.pdf", std::process::id()));
        let name = path.to_string_lossy();
        super::blank(&name, 200.0, 100.0).unwrap();
        let mut doc = lopdf::Document::load(&path).unwrap();
        doc.trailer.set("Prev", 938007); // meniru PDF linearized
        crate::save(&mut doc, &name).unwrap();
        let back = lopdf::Document::load(&path).unwrap();
        assert!(back.trailer.get(b"Prev").is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn urutan_pindah_dan_salin() {
        let sel = std::collections::BTreeSet::from([1, 3]);
        let pages = |at, copy| super::reorder(5, &sel, at, copy).into_iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(pages(0, false), [1, 3, 0, 2, 4]);
        assert_eq!(pages(5, false), [0, 2, 4, 1, 3]);
        assert_eq!(pages(3, false), [0, 2, 1, 3, 4]);
        assert_eq!(pages(2, true), [0, 1, 1, 3, 2, 3, 4]);
    }

    use super::*;

    fn pages(op: Op, count: usize) -> Vec<usize> {
        sequence(op, count).unwrap().iter().map(|p| p.0 + 1).collect()
    }

    fn range(from: usize, to: usize, parity: u8) -> Range {
        Range { from, to, parity }
    }

    #[test]
    fn gandakan_collate_dan_tidak() {
        let r = range(2, 3, 0);
        assert_eq!(pages(Op::Duplicate { range: r, copies: 2, collate: true }, 4), [1, 2, 3, 2, 3, 4]);
        assert_eq!(pages(Op::Duplicate { range: r, copies: 2, collate: false }, 4), [1, 2, 2, 3, 3, 4]);
    }

    #[test]
    fn sisip_dan_ganti_halaman() {
        let file = |name: &str| {
            std::env::temp_dir().join(format!("qi-splice-{name}-{}.pdf", std::process::id()))
                .to_string_lossy().into_owned()
        };
        let (a, b) = (file("a"), file("b"));
        blank(&a, 100.0, 200.0).unwrap();
        let other = || {
            blank(&b, 50.0, 50.0).unwrap();
            Document::load(&b).unwrap()
        };
        assert_eq!(splice(&a, &a, &BTreeSet::new(), 1, other()).unwrap(), 2);
        assert_eq!(splice(&a, &a, &BTreeSet::from([0]), 0, other()).unwrap(), 2);
        assert_eq!(Document::load(&a).unwrap().get_pages().len(), 2);
        let _ = (std::fs::remove_file(a), std::fs::remove_file(b));
    }

    #[test]
    fn baca_daftar_halaman() {
        assert_eq!(parse_list("1, 3-4", 5), Some(BTreeSet::from([0, 2, 3])));
        assert_eq!(parse_list("6", 5), None);
        assert_eq!(parse_list("", 5), None);
    }

    #[test]
    fn potong_ikut_tampilan() {
        let b = [0.0, 0.0, 100.0, 200.0];
        let cut = [10.0, 0.0, 0.0, 0.0]; // potong atas menurut layar
        assert_eq!(cropped(b, 0, cut), [0.0, 0.0, 100.0, 190.0]);
        assert_eq!(cropped(b, 90, cut), [10.0, 0.0, 100.0, 200.0]);
        assert_eq!(cropped(b, 180, cut), [0.0, 10.0, 100.0, 200.0]);
        assert_eq!(cropped(b, 270, cut), [0.0, 0.0, 90.0, 200.0]);
    }

    #[test]
    fn pindah_halaman() {
        assert_eq!(pages(Op::Move { from: 3, to: 4, after: 0 }, 5), [3, 4, 1, 2, 5]);
        assert_eq!(pages(Op::Move { from: 1, to: 2, after: 5 }, 5), [3, 4, 5, 1, 2]);
        assert!(sequence(Op::Move { from: 2, to: 4, after: 3 }, 5).is_err());
    }

    #[test]
    fn hapus_dan_putar_ganjil_genap() {
        assert_eq!(pages(Op::Delete { range: range(1, 5, 1) }, 5), [2, 4]);
        assert!(sequence(Op::Delete { range: range(1, 5, 0) }, 5).is_err());
        let turned = sequence(Op::Rotate { range: range(1, 4, 2), degrees: 90 }, 4).unwrap();
        assert_eq!(turned.iter().map(|p| p.1).collect::<Vec<_>>(), [0, 90, 0, 90]);
    }
}
