//! Render preview lewat PDFium

use super::*;
use pdfium_render::prelude::*;
use std::sync::{Mutex, OnceLock};

/// (nomor hasil imposisi, lembar, resolusi)
pub(super) type Key = (u32, usize, u32);

/// Cetak lama sebuah langkah ke terminal saat selesai
pub(super) struct Timer(pub(super) &'static str, pub(super) std::time::Instant);

impl Drop for Timer {
    fn drop(&mut self) {
        eprintln!("[waktu] {}: {} ms", self.0, self.1.elapsed().as_millis());
    }
}

pub(super) type RenderResult = Result<egui::ColorImage, String>;

/// (file PDF, halaman mulai 0, sisi terpanjang dalam piksel, tempat balasan)
pub(super) type Job = (PathBuf, usize, i32, Sender<RenderResult>);

/// Cari libpdfium di samping program, di ~/.local/lib, lalu di sistem
pub(super) fn open_pdfium() -> Result<Pdfium, String> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        dirs.push(dir.join("lib"));
        dirs.push(dir);
    }
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    dirs.push(home.join(".local/lib/quick-imposing"));
    for dir in dirs {
        let file = Pdfium::pdfium_platform_library_name_at_path(&dir);
        if file.exists() {
            return Pdfium::bind_to_library(&file).map(Pdfium::new).map_err(|e| e.to_string());
        }
    }
    Pdfium::bind_to_system_library()
        .map(Pdfium::new)
        .map_err(|_| "libpdfium tidak ditemukan".to_string())
}

pub(super) fn rasterize(pdfium: &Pdfium, path: &Path, page: usize, px: i32) -> RenderResult {
    let text = |e: PdfiumError| e.to_string();
    let document = pdfium.load_pdf_from_file(path, None).map_err(text)?;
    let page = document.pages().get(page as _).map_err(text)?;
    let config = PdfRenderConfig::new().set_target_width(px).set_maximum_height(px);
    let bitmap = page.render_with_config(&config).map_err(text)?;
    let size = [bitmap.width() as usize, bitmap.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, &bitmap.as_rgba_bytes()))
}

/// PDFium tidak aman dipakai banyak thread, jadi semua render lewat satu thread
pub(super) fn renderer() -> &'static Mutex<Sender<Job>> {
    static WORKER: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || {
            let pdfium = open_pdfium();
            for (path, page, px, reply) in rx {
                let result = match &pdfium {
                    Ok(pdfium) => rasterize(pdfium, &path, page, px),
                    Err(e) => Err(e.clone()),
                };
                let _ = reply.send(result);
            }
        });
        Mutex::new(tx)
    })
}

pub(super) fn render_file(path: PathBuf, page: usize, px: u32) -> Res<egui::ColorImage> {
    let (reply, answer) = channel();
    renderer()
        .lock()
        .map_err(|_| "renderer rusak")?
        .send((path, page - 1, px as i32, reply))?;
    Ok(answer.recv()??)
}
