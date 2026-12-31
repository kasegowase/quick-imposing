# Peta Quick Imposing

Kasih file ini ke AI di awal chat baru, plus file yang mau diubah saja.

## src/
- main.rs: CLI, proses imposisi, tulis PDF, test
- layout.rs: susunan, urutan halaman, tanda potong
- stick.rs: nomor & teks / tile.rs: poster / images.rs: JPG, PNG
- units.rs: mm/cm/inch / update.rs: update otomatis
- manual.rs: mesin mode Manual (isi mata, putar, cermin)
- gui/manual.rs: menu klik mata, susunan semu mode netral
- pages.rs: operasi halaman PDF (gandakan, pindah, hapus, putar, sisip, ekstrak, crop)
- gui/pages.rs: jendela Page tools, menu klik kanan filmstrip, pilih halaman, crop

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

## Status (31 Des 2026)
- Rilis terakhir yang sukses: v0.6.0. Perintah rilis v0.6.1 (mirror potong tepi) sudah diberikan, hasilnya belum dicek: `gh release view v0.6.1`.
- Sudah ada: mode Manual, mode netral + export per halaman, Page tools, menu filmstrip, crop, mirror "Potong tepi file", pesan gagal simpan.

## Mirror "Potong tepi file" (main.rs, fn place)
- Tepi dipotong, sisanya ditarik ke ukuran asal (tidak proporsional), lalu dicermin di garis potong.
- Dua lapis: alas bertumpuk 0,5 pt menutup celah, di atasnya cermin persis. Jangan digabung: dulu muncul garis putih / cermin tidak pas.

## Belum
- Tes Potong tepi ke banyak file (melintang, diputar, ukuran campur, teks mepet pinggir).
- Tes di Windows: Export menimpa file yang sedang dibuka Acrobat harus memunculkan jendela gagal.
- Kalau mau: pecah main.rs, rapikan tampilan, crop dengan geser mouse.
