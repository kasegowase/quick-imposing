//! Render ikon dari SVG saat build: untuk jendela aplikasi, dan untuk file .exe di Windows
use resvg::{tiny_skia, usvg};
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=packaging/quick-imposing.svg");
    let svg = std::fs::read_to_string("packaging/quick-imposing.svg").expect("ikon SVG");
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("SVG tidak valid");
    let mut pixmap = tiny_skia::Pixmap::new(256, 256).expect("pixmap");
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let rgba: Vec<u8> = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }).collect();
    std::fs::write(out.join("icon.rgba"), rgba).expect("tulis ikon");

    #[cfg(windows)]
    {
        // file .ico berisi satu gambar PNG 256x256
        let png = pixmap.encode_png().expect("PNG");
        let mut ico = vec![0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0];
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(22u32.to_le_bytes());
        ico.extend(png);
        let path = out.join("icon.ico");
        std::fs::write(&path, ico).expect("tulis ico");
        winresource::WindowsResource::new()
            .set_icon(path.to_str().expect("path"))
            .compile()
            .expect("pasang ikon exe");
    }
}
