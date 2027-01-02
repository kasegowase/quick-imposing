#![allow(dead_code)] // sebagian fungsi cuma dipakai test
//! Modul terpisah untuk mode Manual (klik slot di preview, atur halaman, rotasi 90/180/270, dan mirror).
//! Dirancang supaya gampang di-merge ke `layout.rs`, `main.rs`, dan `gui.rs` saat fitur sudah mantap.

use crate::layout::Slot;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Cara isi halaman mengisi mata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// proporsional, seluruh isi kelihatan
    Muat,
    /// proporsional, mata penuh, kelebihannya terpotong
    Potong,
    /// mata penuh, bentuk boleh berubah
    Tarik,
}

pub const FITS: [(Fit, &str); 3] = [(Fit::Muat, "muat"), (Fit::Potong, "potong"), (Fit::Tarik, "tarik")];

/// Pengaturan satu kotak (slot) pada lembar tertentu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotOverride {
    /// `Some(idx)` = nomor halaman 0-based; `None` = kosong (blank).
    pub page: Option<usize>,
    /// Rotasi tambahan dalam derajat: 0, 90, 180, atau 270.
    pub rot_deg: u16,
    /// Cerminkan halaman (horizontal mirror).
    pub mirror: bool,
    /// `None` = ikut setelan "Proporsional" di panel kiri.
    pub fit: Option<Fit>,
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
    pub mirror_file: bool,
    pub mirror_sheets: BTreeSet<usize>,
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
                        fit: None,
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
            fit: None,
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
                fit: None,
            },
        );
    }

    /// Samakan jumlah lembar. `sheets` = 0 berarti ikut susunan otomatis.
    /// Lembar tambahan meniru posisi mata sisi yang sama, isinya kosong.
    pub fn resize(&self, list: &mut Vec<Vec<Slot>>) {
        if self.sheets == 0 || list.is_empty() {
            return;
        }
        list.truncate(self.sheets);
        while list.len() < self.sheets {
            let like = if list.len() % 2 == 1 && list.len() > 1 { 1 } else { 0 };
            let mut sheet = list[like].clone();
            sheet.iter_mut().for_each(|slot| slot.page = None);
            list.push(sheet);
        }
    }

    pub fn mirrored(&self, sheet: usize) -> bool {
        // cermin per lembar membalik lagi cermin per file
        self.mirror_file != self.mirror_sheets.contains(&sheet)
    }

    /// Matriks PDF `cm`: putar searah jarum jam lalu cerminkan kiri-kanan, berporos di tengah kotak.
    pub fn pdf_transform(x: f32, y: f32, w: f32, h: f32, rot_deg: u16, mirror: bool) -> [f32; 6] {
        let (mut a, b, mut c, d): (f32, f32, f32, f32) = match rot_deg % 360 {
            90 => (0.0, -1.0, 1.0, 0.0),
            180 => (-1.0, 0.0, 0.0, -1.0),
            270 => (0.0, 1.0, -1.0, 0.0),
            _ => (1.0, 0.0, 0.0, 1.0),
        };
        if mirror {
            a = -a;
            c = -c;
        }
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        [a, b, c, d, cx - a * cx - c * cy, cy - b * cx - d * cy]
    }

    /// Format ringkas untuk disimpan ke file `.qimanual` (opsional).
    pub fn serialize(&self) -> String {
        let mut out = format!("sheets={}\n", self.sheets.max(1));
        if self.mirror_file {
            out.push_str("mirror_file\n");
        }
        for s in &self.mirror_sheets {
            out.push_str(&format!("mirror_sheet={s}\n"));
        }
        for ((s, k), ov) in &self.slots {
            let p = ov.page.map_or_else(|| "-".to_string(), |v| v.to_string());
            // kolom ke-4 hanya ada kalau cara isinya dipilih sendiri
            let fit = FITS.iter().find(|f| Some(f.0) == ov.fit).map_or_else(String::new, |f| format!(",{}", f.1));
            out.push_str(&format!("{s}:{k}={p},{},{}{fit}\n", ov.rot_deg % 360, u8::from(ov.mirror)));
        }
        out
    }

    pub fn deserialize(text: &str) -> Self {
        let mut st = Self {
            enabled: true,
            selected: Some((0, 0)),
            sheets: 1,
            slots: BTreeMap::new(),
            mirror_file: false,
            mirror_sheets: BTreeSet::new(),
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
            if line == "mirror_file" {
                st.mirror_file = true;
                continue;
            }
            if let Some(n) = line.strip_prefix("mirror_sheet=") {
                st.mirror_sheets.extend(n.parse::<usize>().ok());
                continue;
            }
            let Some((lhs, rhs)) = line.split_once('=') else { continue };
            let Some((s_str, k_str)) = lhs.split_once(':') else { continue };
            let Ok(s) = s_str.parse::<usize>() else { continue };
            let Ok(k) = k_str.parse::<usize>() else { continue };
            let parts: Vec<&str> = rhs.split(',').collect();
            if !(3..=4).contains(&parts.len()) {
                continue;
            }
            let page = if parts[0] == "-" { None } else { parts[0].parse::<usize>().ok() };
            let rot_deg = parts[1].parse::<u16>().unwrap_or(0) % 360;
            let mirror = parts[2] == "1";
            let fit = parts.get(3).and_then(|v| FITS.iter().find(|f| f.1 == *v)).map(|f| f.0);
            st.slots.insert((s, k), SlotOverride { page, rot_deg, mirror, fit });
            st.sheets = st.sheets.max(s + 1);
        }
        st
    }

    /// Isi file `.qimanual`: semua mata seperti yang tampil, plus jumlah halaman dan mata.
    pub fn to_file(&self, shown: &[Vec<Option<usize>>], pages: usize) -> String {
        let mut st = self.clone();
        for (s, sheet) in shown.iter().enumerate() {
            for (k, page) in sheet.iter().enumerate() {
                st.slots.entry((s, k)).or_default().page = *page;
            }
        }
        st.sheets = shown.len();
        st.slots.retain(|(s, _), _| *s < shown.len());
        let per = shown.first().map_or(0, Vec::len);
        format!("pages={pages}\nper={per}\n{}", st.serialize())
    }

    /// Baca file `.qimanual`, hasilnya (editan, jumlah halaman waktu disimpan).
    /// `Err(Some(n))` = file untuk `n` mata per lembar, `Err(None)` = bukan file susunan.
    pub fn from_file(text: &str, per: usize) -> Result<(Self, usize), Option<usize>> {
        let number = |key: &str| text.lines().find_map(|l| l.trim().strip_prefix(key)?.parse::<usize>().ok());
        let (Some(pages), Some(saved), Some(sheets)) = (number("pages="), number("per="), number("sheets=")) else {
            return Err(None);
        };
        // batas biar file rusak tidak menghabiskan memori
        if sheets > 10_000 {
            return Err(None);
        }
        if saved != per {
            return Err(Some(saved));
        }
        let st = Self::deserialize(text);
        if st.sheets > sheets || st.slots.keys().any(|&(_, k)| k >= per) {
            return Err(None);
        }
        Ok((st, pages))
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
        let mut ov = SlotOverride { page: Some(0), rot_deg: 0, mirror: false, fit: None };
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
    fn putar_searah_jarum_jam_di_tengah_kotak() {
        let m = ManualState::pdf_transform(10.0, 20.0, 100.0, 100.0, 90, false);
        let at = |x: f32, y: f32| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
        assert_eq!(at(60.0, 70.0), (60.0, 70.0)); // tengah diam
        assert_eq!(at(60.0, 120.0), (110.0, 70.0)); // atas pindah ke kanan
    }

    #[test]
    fn cermin_per_file_dan_per_lembar() {
        let mut st = ManualState::default();
        st.mirror_sheets.insert(1);
        assert!(!st.mirrored(0) && st.mirrored(1));
        st.mirror_file = true;
        assert!(st.mirrored(0) && !st.mirrored(1));
        let back = ManualState::deserialize(&st.serialize());
        assert!(back.mirror_file && back.mirror_sheets.contains(&1));
    }

    #[test]
    fn file_susunan_utuh_dan_dicek() {
        let mut st = ManualState::default();
        st.set(0, 1, SlotOverride { page: Some(3), rot_deg: 90, mirror: true, fit: None });
        let text = st.to_file(&[vec![Some(0), Some(3)], vec![None, Some(1)]], 4);
        let (back, pages) = ManualState::from_file(&text, 2).unwrap();
        assert_eq!((back.sheets, back.slots.len(), pages), (2, 4, 4));
        assert_eq!(back.get(0, 1, None), SlotOverride { page: Some(3), rot_deg: 90, mirror: true, fit: None });
        assert_eq!(back.get(1, 0, Some(9)).page, None);
        assert_eq!(ManualState::from_file(&text, 4).unwrap_err(), Some(2));
        assert_eq!(ManualState::from_file("halo", 2).unwrap_err(), None);
    }

    #[test]
    fn cara_isi_ikut_tersimpan() {
        let mut st = ManualState::default();
        st.set(0, 0, SlotOverride { page: Some(0), fit: Some(Fit::Potong), ..Default::default() });
        st.set(0, 1, SlotOverride { page: Some(1), ..Default::default() });
        let back = ManualState::deserialize(&st.serialize());
        assert_eq!(back.get(0, 0, None).fit, Some(Fit::Potong));
        assert_eq!(back.get(0, 1, None).fit, None);
    }

    #[test]
    fn simpan_dan_muat_ulang_state() {
        let mut st = ManualState::default();
        st.seed_from_plan(&[vec![Some(0), None], vec![Some(1), Some(2)]]);
        st.set(0, 1, SlotOverride { page: Some(5), rot_deg: 180, mirror: true, fit: None });
        let raw = st.serialize();
        let back = ManualState::deserialize(&raw);
        assert_eq!(back.sheets, 2);
        assert_eq!(back.get(0, 1, None), SlotOverride { page: Some(5), rot_deg: 180, mirror: true, fit: None });
        assert_eq!(back.get(0, 0, None).page, Some(0));
    }
}
