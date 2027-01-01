//! Jenis barcode: Code 128 (code128.rs), QR, EAN-13, Code 39

use crate::code128;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Symbology {
    Code128,
    Qr,
    Ean13,
    Code39,
}

/// (jenis, nama di layar, nama di file susunan)
pub const ALL: [(Symbology, &str, &str); 4] = [
    (Symbology::Code128, "Code 128", "code128"),
    (Symbology::Qr, "QR", "qr"),
    (Symbology::Ean13, "EAN-13", "ean13"),
    (Symbology::Code39, "Code 39", "code39"),
];

pub enum Shape {
    /// garis hitam (awal, lebar) dalam modul
    Bars(Vec<(u32, u32)>),
    /// kotak QR, baris demi baris dari atas; true = hitam
    Matrix(Vec<bool>),
}

pub struct Symbol {
    pub shape: Shape,
    pub modules: u32,  // lebar dalam modul, tanpa ruang kosong
    pub quiet: u32,    // ruang kosong minimal dalam modul
    pub label: String, // teks yang ditulis di bawah
}

/// None = isinya tidak cocok dengan jenis barcodenya
pub fn encode(kind: Symbology, text: &str) -> Option<Symbol> {
    let mut label = text.to_string();
    let (shape, modules, quiet) = match kind {
        Symbology::Code128 => {
            let (bars, n) = code128::bars(text)?;
            (Shape::Bars(bars), n, 10)
        }
        Symbology::Qr => {
            if text.is_empty() {
                return None;
            }
            let code = qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::M).ok()?;
            let dots = code.to_colors().iter().map(|&c| c == qrcode::Color::Dark).collect();
            (Shape::Matrix(dots), code.width() as u32, 4)
        }
        Symbology::Ean13 => {
            let (digits, bits) = ean13(text)?;
            label = digits;
            (Shape::Bars(runs(&bits)), bits.len() as u32, 11)
        }
        Symbology::Code39 => {
            let bits = code39(text)?;
            (Shape::Bars(runs(&bits)), bits.len() as u32, 10)
        }
    };
    Some(Symbol { shape, modules, quiet, label })
}

/// Lebar dalam modul, disimpan karena jendela Data merge mengecek semua baris tiap frame
pub fn modules(kind: Symbology, text: &str) -> Option<u32> {
    thread_local! {
        static SEEN: RefCell<HashMap<(Symbology, String), Option<u32>>> = RefCell::default();
    }
    SEEN.with(|seen| {
        let mut seen = seen.borrow_mut();
        if seen.len() > 50_000 {
            seen.clear();
        }
        *seen.entry((kind, text.to_string())).or_insert_with(|| encode(kind, text).map(|s| s.modules))
    })
}

/// Deretan modul (true = hitam) menjadi garis (awal, lebar)
fn runs(bits: &[bool]) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (i, _) in bits.iter().enumerate().filter(|p| *p.1) {
        match out.last_mut() {
            Some((at, wide)) if *at + *wide == i as u32 => *wide += 1,
            _ => out.push((i as u32, 1)),
        }
    }
    out
}

// pola L untuk angka 0..=9; R = kebalikan warna L, G = R dibaca mundur
const LEFT: [u8; 10] = [0x0D, 0x19, 0x13, 0x3D, 0x23, 0x31, 0x2F, 0x3B, 0x37, 0x0B];
// susunan L/G (bit 1 = G) menurut angka pertama
const PARITY: [u8; 10] = [0x00, 0x0B, 0x0D, 0x0E, 0x13, 0x19, 0x1C, 0x15, 0x16, 0x1A];

/// 12 angka (angka cek dihitung) atau 13 angka (angka cek harus benar)
fn ean13(text: &str) -> Option<(String, Vec<bool>)> {
    if !(12..=13).contains(&text.len()) || !text.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut d: Vec<u8> = text.bytes().map(|c| c - b'0').collect();
    let sum: u32 = d.iter().take(12).enumerate().map(|(i, &v)| u32::from(v) * if i % 2 == 0 { 1 } else { 3 }).sum();
    let check = ((10 - sum % 10) % 10) as u8;
    match d.get(12) {
        Some(&last) if last != check => return None,
        Some(_) => {}
        None => d.push(check),
    }
    let seven = |v: u8| (0..7).rev().map(move |i| v >> i & 1 == 1);
    let mut bits = vec![true, false, true];
    for (i, &n) in d[1..7].iter().enumerate() {
        let l = LEFT[usize::from(n)];
        if PARITY[usize::from(d[0])] >> (5 - i) & 1 == 1 {
            let mut g: Vec<bool> = seven(!l).collect();
            g.reverse();
            bits.extend(g);
        } else {
            bits.extend(seven(l));
        }
    }
    bits.extend([false, true, false, true, false]);
    for &n in &d[7..] {
        bits.extend(seven(!LEFT[usize::from(n)]));
    }
    bits.extend([true, false, true]);
    Some((d.iter().map(|&v| char::from(b'0' + v)).collect(), bits))
}

const CHARS39: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%*";
// 9 elemen (garis, celah, bergantian) per huruf; bit 1 = lebar
#[rustfmt::skip]
const WIDE39: [u16; 44] = [
    0x034,0x121,0x061,0x160,0x031,0x130,0x070,0x025,0x124,0x064,
    0x109,0x049,0x148,0x019,0x118,0x058,0x00D,0x10C,0x04C,0x01C,
    0x103,0x043,0x142,0x013,0x112,0x052,0x007,0x106,0x046,0x016,
    0x181,0x0C1,0x1C0,0x091,0x190,0x0D0,0x085,0x184,0x0C4,0x0A8,
    0x0A2,0x08A,0x02A,0x094,
];

fn code39(text: &str) -> Option<Vec<bool>> {
    if text.is_empty() || text.contains('*') {
        return None;
    }
    let mut bits = Vec::new();
    for c in std::iter::once('*').chain(text.chars()).chain(std::iter::once('*')) {
        let code = WIDE39[CHARS39.find(c)?];
        // celah sempit antar huruf
        if !bits.is_empty() {
            bits.push(false);
        }
        for i in 0..9 {
            let wide = if code >> (8 - i) & 1 == 1 { 3 } else { 1 };
            bits.extend(std::iter::repeat(i % 2 == 0).take(wide));
        }
    }
    Some(bits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ean13_angka_cek() {
        let s = encode(Symbology::Ean13, "400638133393").unwrap();
        assert_eq!(s.label, "4006381333931");
        assert_eq!(s.modules, 95);
        assert!(encode(Symbology::Ean13, "4006381333931").is_some());
        assert!(encode(Symbology::Ean13, "4006381333932").is_none());
        assert!(encode(Symbology::Ean13, "12345").is_none());
        assert!(encode(Symbology::Ean13, "40063813339A").is_none());
    }

    #[test]
    fn code39_tabel() {
        assert_eq!(CHARS39.len(), WIDE39.len());
        for (i, &v) in WIDE39.iter().enumerate() {
            assert_eq!(v.count_ones(), 3);
            assert!(!WIDE39[..i].contains(&v));
        }
        // *A* = 3 huruf x 15 modul + 2 celah
        assert_eq!(encode(Symbology::Code39, "A").unwrap().modules, 47);
        assert!(encode(Symbology::Code39, "abc").is_none());
        assert!(encode(Symbology::Code39, "A*B").is_none());
    }

    #[test]
    fn qr_kotak() {
        let s = encode(Symbology::Qr, "halo").unwrap();
        assert_eq!(s.modules, 21);
        let Shape::Matrix(dots) = s.shape else { panic!("bukan matriks") };
        assert_eq!(dots.len(), 21 * 21);
        assert!(dots[..7].iter().all(|&d| d) && !dots[7]);
        assert_eq!(modules(Symbology::Qr, "halo"), Some(21));
    }
}
