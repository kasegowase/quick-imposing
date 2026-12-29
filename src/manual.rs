//! Modul terpisah untuk mode Manual (klik slot di preview, atur halaman, rotasi 90/180/270, dan mirror).
//! Dirancang supaya gampang di-merge ke `layout.rs`, `main.rs`, dan `gui.rs` saat fitur sudah mantap.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Pengaturan satu kotak (slot) pada lembar tertentu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotOverride {
    /// `Some(idx)` = nomor halaman 0-based; `None` = kosong (blank).
    pub page: Option<usize>,
    /// Rotasi tambahan dalam derajat: 0, 90, 180, atau 270.
    pub rot_deg: u16,
    /// Cerminkan halaman (horizontal mirror).
    pub mirror: bool,
}

impl SlotOverride {
    pub fn rotate_cw(mut self) -> Self {
        self.rot_deg = (self.rot_deg + 90) % 360;
        self
    }

    pub fn rotate_ccw(mut self) -> Self {
        self.rot_deg = (self.rot_deg + 270) % 360;
        self
    }

    pub fn toggle_mirror(mut self) -> Self {
        self.mirror = !self.mirror;
        self
    }
}

/// Kunci `(lembar_0based, slot_0based)`.
pub type SlotKey = (usize, usize);

/// Penyimpanan override manual untuk satu sesi/proyek imposisi.
#[derive(Clone, Debug, Default)]
pub struct ManualState {
    pub enabled: bool,
    pub selected: Option<SlotKey>,
    pub sheets: usize,
    pub slots: BTreeMap<SlotKey, SlotOverride>,
}

impl ManualState {
    /// Isi awal dari hasil plan otomatis (`sheets` berisi daftar `Option<usize>` per slot).
    pub fn seed_from_plan(&mut self, planned_sheets: &[Vec<Option<usize>>]) {
        self.sheets = planned_sheets.len().max(1);
        self.slots.clear();
        for (s_idx, slots) in planned_sheets.iter().enumerate() {
            for (k_idx, page) in slots.iter().enumerate() {
                self.slots.insert(
                    (s_idx, k_idx),
                    SlotOverride {
                        page: *page,
                        rot_deg: 0,
                        mirror: false,
                    },
                );
            }
        }
        if self.selected.is_none() {
            self.selected = Some((0, 0));
        }
    }

    pub fn get(&self, sheet: usize, slot: usize, fallback_page: Option<usize>) -> SlotOverride {
        self.slots.get(&(sheet, slot)).copied().unwrap_or(SlotOverride {
            page: fallback_page,
            rot_deg: 0,
            mirror: false,
        })
    }

    pub fn set(&mut self, sheet: usize, slot: usize, ov: SlotOverride) {
        self.sheets = self.sheets.max(sheet + 1);
        self.slots.insert((sheet, slot), ov);
    }

    pub fn add_sheet(&mut self, slot_count: usize) {
        let s_idx = self.sheets;
        self.sheets += 1;
        for k_idx in 0..slot_count {
            self.slots.entry((s_idx, k_idx)).or_default();
        }
    }

    pub fn remove_last_sheet(&mut self) {
        if self.sheets <= 1 {
            return;
        }
        let last = self.sheets - 1;
        self.slots.retain(|(s, _), _| *s != last);
        self.sheets -= 1;
        if let Some((sel_s, _)) = self.selected {
            if sel_s >= self.sheets {
                self.selected = Some((self.sheets - 1, 0));
            }
        }
    }

    pub fn clear_slot(&mut self, sheet: usize, slot: usize) {
        let mut ov = self.get(sheet, slot, None);
        ov.page = None;
        self.set(sheet, slot, ov);
    }

    pub fn reset_slot(&mut self, sheet: usize, slot: usize, fallback_page: Option<usize>) {
        self.set(
            sheet,
            slot,
            SlotOverride {
                page: fallback_page,
                rot_deg: 0,
                mirror: false,
            },
        );
    }

    /// Hitung matriks PDF `cm` untuk rotasi 90/180/270 dan/atau mirror di dalam kotak `(x, y, w, h)`.
    pub fn pdf_transform(x: f32, y: f32, w: f32, h: f32, rot_deg: u16, mirror: bool) -> [f32; 6] {
        let rot = (rot_deg % 360) / 90 * 90;
        let (mut a, mut b, mut c, mut d) = match rot {
            90 => (0.0, 1.0, -1.0, 0.0),
            180 => (-1.0, 0.0, 0.0, -1.0),
            270 => (0.0, -1.0, 1.0, 0.0),
            _ => (1.0, 0.0, 0.0, 1.0),
        };
        if mirror {
            a = -a;
            b = -b;
        }
        let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        for (px, py) in corners {
            let tx = a * px + c * py;
            let ty = b * px + d * py;
            if tx < min_x {
                min_x = tx;
            }
            if ty < min_y {
                min_y = ty;
            }
        }
        [a, b, c, d, x - min_x, y - min_y]
    }

    /// Format ringkas untuk disimpan ke file `.qimanual` (opsional).
    pub fn serialize(&self) -> String {
        let mut out = format!("sheets={}\n", self.sheets.max(1));
        for ((s, k), ov) in &self.slots {
            let p = ov.page.map_or_else(|| "-".to_string(), |v| v.to_string());
            out.push_str(&format!("{s}:{k}={p},{},{}\n", ov.rot_deg % 360, u8::from(ov.mirror)));
        }
        out
    }

    pub fn deserialize(text: &str) -> Self {
        let mut st = Self {
            enabled: true,
            selected: Some((0, 0)),
            sheets: 1,
            slots: BTreeMap::new(),
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("sheets=") {
                if let Ok(n) = rest.parse::<usize>() {
                    st.sheets = n.max(1);
                }
                continue;
            }
            let Some((lhs, rhs)) = line.split_once('=') else { continue };
            let Some((s_str, k_str)) = lhs.split_once(':') else { continue };
            let Ok(s) = s_str.parse::<usize>() else { continue };
            let Ok(k) = k_str.parse::<usize>() else { continue };
            let parts: Vec<&str> = rhs.split(',').collect();
            if parts.len() != 3 {
                continue;
            }
            let page = if parts[0] == "-" { None } else { parts[0].parse::<usize>().ok() };
            let rot_deg = parts[1].parse::<u16>().unwrap_or(0) % 360;
            let mirror = parts[2] == "1";
            st.slots.insert((s, k), SlotOverride { page, rot_deg, mirror });
            st.sheets = st.sheets.max(s + 1);
        }
        st
    }

    pub fn default_sidecar_path(pdf_path: &Path) -> PathBuf {
        let mut p = pdf_path.to_path_buf();
        p.set_extension("qimanual");
        p
    }

    pub fn save_sidecar(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, self.serialize())
    }

    pub fn load_sidecar(path: &Path) -> std::io::Result<Self> {
        let txt = std::fs::read_to_string(path)?;
        Ok(Self::deserialize(&txt))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotasi_90_180_270_dan_mirror() {
        let mut ov = SlotOverride { page: Some(0), rot_deg: 0, mirror: false };
        ov = ov.rotate_cw();
        assert_eq!(ov.rot_deg, 90);
        ov = ov.rotate_cw();
        assert_eq!(ov.rot_deg, 180);
        ov = ov.rotate_cw();
        assert_eq!(ov.rot_deg, 270);
        ov = ov.rotate_cw();
        assert_eq!(ov.rot_deg, 0);
        ov = ov.toggle_mirror();
        assert!(ov.mirror);

        let m = ManualState::pdf_transform(10.0, 20.0, 100.0, 50.0, 90, true);
        assert!(m.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn simpan_dan_muat_ulang_state() {
        let mut st = ManualState::default();
        st.seed_from_plan(&[vec![Some(0), None], vec![Some(1), Some(2)]]);
        st.set(0, 1, SlotOverride { page: Some(5), rot_deg: 180, mirror: true });
        let raw = st.serialize();
        let back = ManualState::deserialize(&raw);
        assert_eq!(back.sheets, 2);
        assert_eq!(back.get(0, 1, None), SlotOverride { page: Some(5), rot_deg: 180, mirror: true });
        assert_eq!(back.get(0, 0, None).page, Some(0));
    }
}
