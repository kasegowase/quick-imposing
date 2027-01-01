# Rangkuman Quick Imposing (s.d. 2 Jan 2027, v0.9.1)

Baca bareng `PETA.md`.

## Dikerjakan di chat terakhir
1. Simpan/muat susunan field Data merge (.qimerge).
2. Barcode QR, EAN-13, Code 39 (crate qrcode).
3. v0.9.0 rilis.
4. Mode Manual: Putar kiri/kanan dan Isi mata (Muat utuh / Penuhi / Tarik).
5. Versi dinaikkan ke 0.9.1.

## Rencana berikutnya (belum ditentukan urutannya)
- Data merge: font .otf/.ttc, kartu bolak-balik.
- Lihat bagian "Belum" di PETA.md.

Bawa ke chat baru: PETA.md, RANGKUMAN.md, src.zip terbaru (+ Cargo.toml).

## Cara kerja
- Santai (gw/lu, "bang"). Jelaskan rencana dulu, tunggu "gas".
- AI tidak bisa compile: kirim `imposisi.zip`, pengguna jalankan `cargo test`.

```bash
cd ~/Projects/quick-imposing
rm ~/Downloads/imposisi*.zip   # sebelum download zip baru
unzip -o ~/Downloads/imposisi.zip -d /tmp/qi && cp -r /tmp/qi/imposisi/. .
cargo test && cargo run --release
```
