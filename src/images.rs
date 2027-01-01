//! Buka JPG/PNG langsung: dibungkus jadi PDF satu halaman di memori
use crate::Res;
use lopdf::{dictionary, Document, Object, Stream};

pub fn is_image(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    [".jpg", ".jpeg", ".png"].iter().any(|e| p.ends_with(e))
}

fn be16(d: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*d.get(i)?, *d.get(i + 1)?]))
}

/// Info JPEG: lebar, tinggi, komponen, DPI, penanda Adobe, orientasi EXIF
pub fn jpeg_info(d: &[u8]) -> Option<(u32, u32, u8, f32, bool, u16)> {
    let (mut i, mut dpi, mut adobe, mut turn) = (2, 300.0, false, 1);
    loop {
        if *d.get(i)? != 0xFF {
            return None;
        }
        let marker = *d.get(i + 1)?;
        if marker == 0xFF {
            i += 1;
            continue;
        }
        let len = be16(d, i + 2)? as usize;
        let body = d.get(i + 4..i + 2 + len)?;
        match marker {
            0xE0 if body.starts_with(b"JFIF\0") => {
                let x = be16(body, 8)? as f32;
                match body.get(7) {
                    Some(1) if x > 1.0 => dpi = x,
                    Some(2) if x > 1.0 => dpi = x * 2.54,
                    _ => {}
                }
            }
            0xE1 if body.starts_with(b"Exif\0\0") => turn = orientation(&body[6..]).unwrap_or(1),
            0xEE if body.starts_with(b"Adobe") => adobe = true,
            0xC0..=0xC3 => {
                let (h, w) = (be16(body, 1)? as u32, be16(body, 3)? as u32);
                return Some((w, h, *body.get(5)?, dpi, adobe, turn));
            }
            _ => {}
        }
        i += 2 + len;
    }
}

fn orientation(t: &[u8]) -> Option<u16> {
    let little = t.starts_with(b"II");
    let n16 = |i: usize| -> Option<u16> {
        let b = [*t.get(i)?, *t.get(i + 1)?];
        Some(if little { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    };
    let (a, b) = (n16(4)? as usize, n16(6)? as usize);
    let start = if little { a | (b << 16) } else { (a << 16) | b };
    (0..n16(start)? as usize)
        .map(|i| start + 2 + i * 12)
        .find(|&e| n16(e) == Some(0x0112))
        .and_then(|e| n16(e + 8))
}

/// DPI dari chunk pHYs, default 300
fn png_dpi(d: &[u8]) -> f32 {
    d.windows(4).position(|w| w == b"pHYs")
        .and_then(|i| Some((d.get(i + 4..i + 8)?, d.get(i + 12)?)))
        .filter(|(_, unit)| **unit == 1)
        .map(|(v, _)| u32::from_be_bytes([v[0], v[1], v[2], v[3]]) as f32 * 0.0254)
        .filter(|dpi| *dpi > 1.0)
        .unwrap_or(300.0)
}

pub fn to_document(path: &str) -> Res<Document> {
    let data = std::fs::read(path)?;
    let mut doc = Document::with_version("1.5");
    let mut image = dictionary! { "Type" => "XObject", "Subtype" => "Image", "BitsPerComponent" => 8 };
    let (w, h, dpi, turn, bytes) = if data.starts_with(&[0xFF, 0xD8]) {
        // JPEG disalin apa adanya, tanpa kompres ulang
        let (w, h, comps, dpi, adobe, turn) = jpeg_info(&data).ok_or("JPEG tidak terbaca")?;
        let space = match comps {
            1 => "DeviceGray",
            4 => "DeviceCMYK",
            _ => "DeviceRGB",
        };
        image.set("ColorSpace", space);
        image.set("Filter", "DCTDecode");
        if comps == 4 && adobe {
            let flip: Vec<Object> = [1, 0, 1, 0, 1, 0, 1, 0].into_iter().map(Object::from).collect();
            image.set("Decode", flip);
        }
        (w, h, dpi, turn, data)
    } else {
        let rgba = image::load_from_memory(&data)?.to_rgba8();
        let (w, h) = rgba.dimensions();
        let rgb: Vec<u8> = rgba.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
        image.set("ColorSpace", "DeviceRGB");
        if rgba.pixels().any(|p| p[3] < 255) {
            let alpha: Vec<u8> = rgba.pixels().map(|p| p[3]).collect();
            let mask = doc.add_object(Stream::new(dictionary! {
                "Type" => "XObject", "Subtype" => "Image", "ColorSpace" => "DeviceGray",
                "Width" => w as i64, "Height" => h as i64, "BitsPerComponent" => 8,
            }, alpha));
            image.set("SMask", mask);
        }
        (w, h, png_dpi(&data), 1, rgb)
    };
    image.set("Width", w as i64);
    image.set("Height", h as i64);
    let image = doc.add_object(Stream::new(image, bytes));
    let (pw, ph) = (w as f32 * 72.0 / dpi, h as f32 * 72.0 / dpi);
    let content = doc.add_object(Stream::new(
        dictionary! {},
        format!("q {pw} 0 0 {ph} 0 0 cm /Im Do Q").into_bytes(),
    ));
    let pages = doc.new_object_id();
    let rotate = match turn {
        3 => 180,
        6 => 90,
        8 => 270,
        _ => 0,
    };
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages, "Contents" => content, "Rotate" => rotate,
        "MediaBox" => vec![0.into(), 0.into(), pw.into(), ph.into()],
        "Resources" => dictionary! { "XObject" => dictionary! { "Im" => image } },
    });
    doc.objects.insert(pages, Object::Dictionary(dictionary! {
        "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
    }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    Ok(doc)
}
