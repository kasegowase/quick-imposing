//! Barcode Code 128: angka genap pakai set C (lebih pendek), lainnya set B

// lebar garis dan celah bergantian untuk tiap simbol 0..=106
#[rustfmt::skip]
const PATTERNS: [&str; 107] = [
    "212222","222122","222221","121223","121322","131222","122213","122312",
    "132212","221213","221312","231212","112232","122132","122231","113222",
    "123122","123221","223211","221132","221231","213212","223112","312131",
    "311222","321122","321221","312212","322112","322211","212123","212321",
    "232121","111323","131123","131321","112313","132113","132311","211313",
    "231113","231311","112133","112331","132131","113123","113321","133121",
    "313121","211331","231131","213113","213311","213131","311123","311321",
    "331121","312113","312311","332111","314111","221411","431111","111224",
    "111422","121124","121421","141122","141221","112214","112412","122114",
    "122411","142112","142211","241211","221114","413111","241112","134111",
    "111242","121142","121241","114212","124112","124211","411212","421112",
    "421211","212141","214121","412121","111143","111341","131141","114113",
    "114311","411113","411311","113141","114131","311141","411131","211412",
    "211214","211232","2331112",
];

/// Nilai simbol termasuk start, checksum, dan stop. None = ada huruf yang tidak didukung.
fn symbols(text: &str) -> Option<Vec<usize>> {
    let b = text.as_bytes();
    if b.is_empty() || !b.iter().all(|c| (32..=126).contains(c)) {
        return None;
    }
    let mut out: Vec<usize> = if b.len() >= 4 && b.len() % 2 == 0 && b.iter().all(u8::is_ascii_digit) {
        std::iter::once(105)
            .chain(b.chunks(2).map(|p| usize::from(p[0] - b'0') * 10 + usize::from(p[1] - b'0')))
            .collect()
    } else {
        std::iter::once(104).chain(b.iter().map(|&c| usize::from(c) - 32)).collect()
    };
    let sum: usize = out.iter().enumerate().map(|(i, &v)| v * i.max(1)).sum();
    out.push(sum % 103);
    out.push(106);
    Some(out)
}

/// Garis hitam sebagai (awal, lebar) dalam modul, dan total modul tanpa ruang kosong
pub fn bars(text: &str) -> Option<(Vec<(u32, u32)>, u32)> {
    let (mut list, mut at) = (Vec::new(), 0);
    for s in symbols(text)? {
        for (i, d) in PATTERNS[s].bytes().enumerate() {
            let wide = u32::from(d - b'0');
            if i % 2 == 0 {
                list.push((at, wide));
            }
            at += wide;
        }
    }
    Some((list, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabel_dan_checksum() {
        for (i, p) in PATTERNS.iter().enumerate() {
            let sum: u32 = p.bytes().map(|d| u32::from(d - b'0')).sum();
            assert_eq!(sum, if i == 106 { 13 } else { 11 });
        }
        assert_eq!(symbols("0001"), Some(vec![105, 0, 1, 4, 106]));
        assert_eq!(symbols("A1"), Some(vec![104, 33, 17, 68, 106]));
        assert_eq!(bars("0001").unwrap().1, 57);
        assert_eq!(symbols("André"), None);
    }
}
