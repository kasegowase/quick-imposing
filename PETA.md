# Peta Quick Imposing

Kasih file ini ke AI di awal chat baru, plus file yang mau diubah saja.

## src/
- main.rs: CLI, proses imposisi, tulis PDF, test
- layout.rs: susunan, urutan halaman, tanda potong
- stick.rs: nomor & teks / tile.rs: poster / images.rs: JPG, PNG
- units.rs: mm/cm/inch / update.rs: update otomatis
- manual.rs: mode Manual. Mesin (isi mata, putar, cermin) sudah disambung ke main.rs; menu klik ada di gui/manual.rs
- pages.rs + gui/pages.rs: Page tools (gandakan, pindah, hapus, putar).

## src/gui/
- mod.rs: struct App, buka/tutup file, preset, worker, kerangka update, start
- sidebar.rs: panel kiri (kartu Mode sampai Tanda potong). Ubah setelan di panel kiri = buka file ini
- footer.rs: panel bawah (Export PDF, navigasi, zoom, info susunan)
- header.rs: baris atas (logo, tombol file, nama file, Tools)
- preview.rs: susun PDF, render, panel tengah, filmstrip, skema, export
- number.rs: jendela Nomor & teks
- tools.rs: menu Tools, jendela hitungan bahan, preset, pengaturan, tile
- theme.rs: warna, tema, latar
- draw.rs: gradasi, ikon, bintang
- widgets.rs: kartu, tombol, segmen, jendela
- forms.rs: ukuran kertas, isian nomor & teks
- config.rs: file pengaturan, preset, logo
- render.rs: preview PDFium

## Aturan
- Bahasa Indonesia santai. Jelaskan rencana dulu untuk perubahan besar.
- Jangan hapus fitur atau ganti framework tanpa tanya.
- Perubahan tampilan tidak boleh mengubah logika imposisi/export.
- AI tidak bisa compile: pengguna yang menjalankan `cargo test`.

## Status
- Versi 0.5.0. Tahap 1 pemecahan gui.rs lolos dan di-commit.
- Mode Manual: mesin dan menu klik selesai ditulis.
- Tahap 2 selesai (mod.rs dipecah). Berikutnya: rapikan tampilan, pecah main.rs.
- Mode awal netral (field neutral di App): preview satu halaman sampai mode dipilih.
- Mode netral: panel kiri (ukuran jadi, bleed, tanda potong) + Export per halaman (single() di main.rs). Filmstrip netral: blok halaman, klik kanan hapus/putar. Belum di-compile.
- Menu klik kanan filmstrip: sisipkan, ekstrak, ganti, hapus, putar, cut/copy/paste (gui/pages.rs). Belum di-compile.
- Sisipkan/Ganti: bisa pilih halaman sumber. Gagal simpan sekarang memunculkan jendela (saved() di gui/preview.rs). Belum di-compile.
- Mirror: opsi Potong tepi file (--edge, mm): tepi dipotong, sisanya diperbesar, baru dicermin. Belum di-compile.
- Crop halaman (menu filmstrip): hanya mengubah batas halaman, crop() di pages.rs. Belum di-compile.
