# Rencana Merge Mode Manual ke Fitur Utama (`quick-imposing`)

Modul `src/manual.rs` di paket add-on ini sengaja dipisah supaya:
1. Cabang rilis utama (`v0.4.2`) tetap bersih dan tidak terganggu saat kamu menguji interaksi klik slot.
2. Saat alur klik -> ganti halaman -> putar `90/180/270` -> `mirror` sudah pas di lapangan, penggabungannya tinggal 3 titik:

## 1. `src/layout.rs`
- Tambah `Kind::Manual` di `enum Kind`.
- Pada `plan()`, perlakukan `Kind::Manual` seperti grid dasar (`Nup` / `Repeat`) agar `cols`, `rows`, `trim`, `clip`, dan `marks` tetap terhitung.

## 2. `src/main.rs`
- Daftarkan `mod manual;` (hanya kalau ingin dipakai di CLI/exporter).
- Di `impose()`, saat `kind == Kind::Manual`, baca override `(page, rot_deg, mirror)` dari `ManualState` per `(sheet_idx, slot_idx)`.
- Terapkan `ManualState::pdf_transform(x, y, w, h, ov.rot_deg, ov.mirror)` sebelum menggambar Form XObject slot tersebut.

## 3. `src/gui.rs`
- Simpan `manual: crate::manual::ManualState` di `struct App`.
- Tambah `(Kind::Manual, "Manual")` di daftar `modes` kartu `Mode`.
- Di area preview (`side()`), deteksi klik pada rect tiap slot untuk mengubah `manual.selected = Some((index, slot_idx))`, lalu tampilkan panel kecil untuk:
  - Isi nomor halaman bebas (atau `Kosong`)
  - Putar `90°`, `180°`, `270°` (CW/CCW)
  - Toggle `Mirror`
  - `Tambah lembar` / `Hapus lembar` / `Isi ulang dari auto`
