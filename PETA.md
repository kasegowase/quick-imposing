# Peta Quick Imposing

Kasih file ini ke AI di awal chat baru, plus file yang mau diubah saja.

## src/
- main.rs: CLI, proses imposisi, tulis PDF, test
- layout.rs: susunan, urutan halaman, tanda potong
- stick.rs: nomor & teks / tile.rs: poster / images.rs: JPG, PNG
- units.rs: mm/cm/inch / update.rs: update otomatis
- manual.rs: mode Manual, BELUM disambung (tidak ada `mod manual`)

## src/gui/
- mod.rs: struct App, semua method App, tampilan utama (update), start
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
- Versi 0.4.2. Tahap 1 pemecahan gui.rs selesai ditulis, belum di-compile.
- Berikutnya: tahap 2 (pecah mod.rs: menu, tools, preview, header, sidebar, footer), lalu rapikan tampilan.
