//! Cek dan pasang versi baru dari GitHub Releases. Tidak pernah memasang tanpa diklik.
use eframe::egui;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

const API: &str = "https://api.github.com/repos/kasegowase/quick-imposing/releases/latest";
const ASSET: &str = if cfg!(windows) { "update-windows-x64.exe" } else { "Quick_Imposing-x86_64.AppImage" };

#[derive(Clone)]
struct Release {
    tag: String,
    url: String,
    sha256: String,
}

enum State {
    Idle,
    Busy(&'static str, &'static str),
    Latest,
    Available(Release),
    Done(PathBuf),
    Failed(String),
}

pub struct Updater {
    state: State,
    auto: bool,
    manual: bool,
    tx: Sender<State>,
    rx: Receiver<State>,
}

/// File yang akan diganti; None kalau bukan AppImage atau .exe rilis
fn target() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::current_exe().ok()
    } else if cfg!(target_os = "linux") {
        std::env::var_os("APPIMAGE").map(PathBuf::from)
    } else {
        None
    }
}

fn version(text: &str) -> Vec<u32> {
    text.trim_start_matches('v').split('.').filter_map(|n| n.parse().ok()).collect()
}

fn get(url: &str, seconds: u64) -> Result<ureq::Response, String> {
    ureq::get(url)
        .set("User-Agent", "quick-imposing")
        .timeout(Duration::from_secs(seconds))
        .call()
        .map_err(|e| e.to_string())
}

fn latest() -> Result<State, String> {
    let text = get(API, 20)?.into_string().map_err(|e| e.to_string())?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let tag = json["tag_name"].as_str().ok_or("rilis tidak terbaca")?.to_string();
    if version(&tag) <= version(env!("CARGO_PKG_VERSION")) {
        return Ok(State::Latest);
    }
    let asset = json["assets"].as_array().into_iter().flatten()
        .find(|a| a["name"].as_str() == Some(ASSET))
        .ok_or("file untuk sistem ini belum ada")?;
    let url = asset["browser_download_url"].as_str().ok_or("alamat unduhan kosong")?.to_string();
    let sha256 = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:"))
        .ok_or("checksum tidak tersedia")?.to_string();
    Ok(State::Available(Release { tag, url, sha256 }))
}

fn install(release: &Release) -> Result<PathBuf, String> {
    let text = |e: std::io::Error| e.to_string();
    let path = target().ok_or("bukan versi rilis")?;
    let mut bytes = Vec::new();
    get(&release.url, 600)?.into_reader().take(500_000_000).read_to_end(&mut bytes).map_err(text)?;
    let hash: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if hash != release.sha256 {
        return Err("checksum tidak cocok, update dibatalkan".into());
    }
    let new = path.with_extension("new");
    std::fs::write(&new, bytes).map_err(text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(text)?;
    }
    if cfg!(windows) {
        // program yang sedang jalan tidak bisa ditimpa, tapi bisa diganti namanya
        let old = path.with_extension("old");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&path, &old).map_err(text)?;
        if let Err(e) = std::fs::rename(&new, &path) {
            let _ = std::fs::rename(&old, &path);
            return Err(e.to_string());
        }
    } else {
        std::fs::rename(&new, &path).map_err(text)?;
    }
    Ok(path)
}

impl Updater {
    /// `off_file`: kalau file ini ada, cek otomatis dimatikan
    pub fn new(off_file: PathBuf) -> Self {
        let (tx, rx) = channel();
        Self { state: State::Idle, auto: !off_file.exists(), manual: false, tx, rx }
    }

    fn run(&mut self, ctx: &egui::Context, busy: State, job: impl FnOnce() -> Result<State, String> + Send + 'static) {
        self.state = busy;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(job().unwrap_or_else(State::Failed));
            ctx.request_repaint();
        });
    }

    pub fn auto_check(&mut self, ctx: &egui::Context) {
        if self.auto && target().is_some() {
            self.run(ctx, State::Busy("Mengecek update...", "Checking for updates..."), latest);
        }
    }

    /// Baris pemberitahuan di paling atas
    pub fn banner(&mut self, ctx: &egui::Context, en: bool) {
        while let Ok(state) = self.rx.try_recv() {
            self.state = state;
        }
        let t = |id: &'static str, english: &'static str| if en { english } else { id };
        let visible = match &self.state {
            State::Available(_) | State::Done(_) => true,
            State::Idle => false,
            _ => self.manual,
        };
        if !visible {
            return;
        }
        let mut download = None;
        let mut close = false;
        egui::TopBottomPanel::top("update").show(ctx, |ui| {
            ui.horizontal(|ui| {
                match &self.state {
                    State::Available(r) => {
                        ui.label(format!("{} {}", t("Versi baru tersedia:", "New version available:"), r.tag));
                        if ui.button("Update").clicked() {
                            download = Some(r.clone());
                        }
                    }
                    State::Done(path) => {
                        ui.label(t("Update terpasang.", "Update installed."));
                        if ui.button(t("Buka ulang", "Restart")).clicked()
                            && std::process::Command::new(path).spawn().is_ok()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    State::Busy(id, english) => {
                        ui.spinner();
                        ui.label(t(id, english));
                    }
                    State::Latest => {
                        ui.label(t("Sudah versi terbaru.", "You are up to date."));
                    }
                    State::Failed(e) => {
                        ui.label(format!("{} {e}", t("Update gagal:", "Update failed:")));
                    }
                    State::Idle => {}
                }
                if !matches!(self.state, State::Busy(..)) && ui.button("x").clicked() {
                    close = true;
                }
            });
        });
        if close {
            self.state = State::Idle;
        }
        if let Some(release) = download {
            self.manual = true;
            self.run(ctx, State::Busy("Mengunduh update...", "Downloading update..."),
                move || install(&release).map(State::Done));
        }
    }

    /// Isi menu Pengaturan. Mengembalikan true kalau tombol cek update diklik.
    pub fn settings(&mut self, ui: &mut egui::Ui, en: bool, off_file: PathBuf) -> bool {
        ui.separator();
        ui.label(format!("Quick Imposing {}", env!("CARGO_PKG_VERSION")));
        let label = if en { "Check for updates on start" } else { "Cek update saat dibuka" };
        if ui.checkbox(&mut self.auto, label).changed() {
            let _ = if self.auto { std::fs::remove_file(off_file) } else { std::fs::write(off_file, "") };
        }
        let busy = matches!(self.state, State::Busy(..) | State::Done(_));
        let label = if en { "Check now" } else { "Cek sekarang" };
        let clicked = ui.add_enabled(!busy, egui::Button::new(label)).clicked();
        if clicked {
            self.manual = true;
            let ctx = ui.ctx().clone();
            self.run(&ctx, State::Busy("Mengecek update...", "Checking for updates..."), latest);
            ui.close_menu();
        }
        clicked
    }
}
