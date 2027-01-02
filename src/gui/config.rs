//! Lokasi file pengaturan, preset, ukuran sendiri, logo

use super::*;
use std::sync::OnceLock;

/// Ukuran buatan sendiri, disimpan per baris: nama|lebar|tinggi
pub(super) type Sizes = Vec<(String, f32, f32)>;

pub(super) fn sizes_path(kind: &str) -> PathBuf {
    config().with_file_name(format!("quick-imposing-{kind}.sizes"))
}

pub(super) fn load_sizes(kind: &str) -> Sizes {
    std::fs::read_to_string(sizes_path(kind)).unwrap_or_default().lines().filter_map(|l| {
        let mut part = l.rsplitn(3, '|');
        let h = part.next()?.parse().ok()?;
        let w = part.next()?.parse().ok()?;
        Some((part.next()?.to_string(), w, h))
    }).collect()
}

pub(super) fn save_sizes(kind: &str, sizes: &Sizes) {
    let text: String = sizes.iter().map(|(n, w, h)| format!("{n}|{w}|{h}\n")).collect();
    let path = sizes_path(kind);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, text);
}

/// Posisi atas tiap varian logo di file SVG, urut sesuai THEMES
pub(super) const LOGO_TOP: [f32; 5] = [0.0, 276.217, 532.907, 800.913, 1081.898];

pub(super) fn logos() -> [std::sync::Arc<[u8]>; 5] {
    let svg = include_str!("../../assets/logo.svg");
    LOGO_TOP.map(|top| svg.replacen("VIEWBOX", &format!("42 {} 942 170", top + 15.0), 1).into_bytes().into())
}

pub(super) fn thumb_file() -> PathBuf {
    config().with_file_name("quick-imposing-thumb")
}

/// Lebar panel kiri pilihan pengguna
pub(super) fn side_file() -> PathBuf {
    config().with_file_name("quick-imposing-side")
}

pub(super) fn unit_file() -> PathBuf {
    config().with_file_name("quick-imposing-unit")
}

/// Penanda cek update otomatis dimatikan
pub(super) fn update_off() -> PathBuf {
    config().with_file_name("quick-imposing-noupdate")
}

pub(super) fn preset_dir() -> PathBuf {
    config().with_file_name("quick-imposing-presets")
}

pub(super) fn list_presets() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(preset_dir()).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().into_string().ok()?.strip_suffix(".preset").map(String::from))
        .collect();
    names.sort();
    names
}

/// Nilai sebuah kunci di file preset
pub(super) fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' '))
}

pub(super) fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("imposisi-{}", std::process::id()))
}

/// Pindahkan file/folder pengaturan lama dari ~/.config ke ~/.config/quick-imposing
#[cfg(not(windows))]
pub(super) fn migrate_config(old_dir: &Path, new_dir: &Path) {
    let names = [
        "quick-imposing.conf",
        "quick-imposing-noupdate",
        "quick-imposing-presets",
        "quick-imposing-unit",
        "quick-imposing-thumb",
        "quick-imposing-kertas.sizes",
        "quick-imposing-jadi.sizes",
    ];
    for name in names {
        let old = old_dir.join(name);
        let new = new_dir.join(name);
        if old.exists() && !new.exists() {
            let _ = std::fs::rename(&old, &new);
        }
    }
}

/// Windows: %APPDATA%\quick-imposing, lainnya: ~/.config/quick-imposing
pub(super) fn config() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        #[cfg(windows)]
        let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("quick-imposing");
        #[cfg(not(windows))]
        let dir = {
            let base = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config");
            let sub = base.join("quick-imposing");
            let _ = std::fs::create_dir_all(&sub);
            migrate_config(&base, &sub);
            sub
        };
        let _ = std::fs::create_dir_all(&dir);
        dir.join("quick-imposing.conf")
    }).clone()
}
