# Peta Quick Imposing

Kasih file ini ke AI di awal chat baru, plus file yang mau diubah saja.

## src/
- main.rs: CLI, proses imposisi, tulis PDF, test
- layout.rs: susunan, urutan halaman, tanda potong
- stick.rs: nomor & teks / tile.rs: poster / images.rs: JPG, PNG
- units.rs: mm/cm/inch / update.rs: update otomatis
- manual.rs: mesin mode Manual (isi mata, putar, cermin)
- gui/manual.rs: menu klik mata, susunan semu mode netral
- ticket.rs: mesin Data merge (CSV, teks, barcode, foto, satu halaman per baris)
- barcode.rs: jenis barcode (QR, EAN-13, Code 39) / code128.rs: Code 128 / fonts.rs: font sistem TTF
- gui/ticket.rs: jendela Data merge, kotak geser/resize di preview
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

## Status (2 Jan 2027)
- v0.9.1 siap dirilis. v0.9.0 sudah rilis (tiga file: zip Windows, AppImage, update exe).
- Sudah ada: mode Manual + simpan/muat susunan (.qimanual), mode netral, Page tools, menu klik kanan gaya kartu, jendela tool bisa ditarik ukurannya, contoh nomor di preview utama.
- Data merge (menu Tools sendiri): CSV, teks, barcode, foto, font sistem, geser/resize pakai mouse.
- Baru di 0.9.0: simpan/muat susunan field (.qimerge, JSON), barcode QR / EAN-13 / Code 39. Sudah dites aman.
- Update otomatis dan mirror Potong tepi sudah dites aman.
- Baru di 0.9.1: mode Manual pakai tombol Putar kiri/kanan (tanpa angka derajat) dan pilihan Isi mata: Muat utuh / Penuhi / Tarik (ikut tersimpan di .qimanual).
- Jendela Nomor & teks: tab Halaman dan Ujung kertas saja.

## Catatan teknis
- widgets.rs tool_window: jangan panggil fungsi Context lain di dalam ctx.data_mut (freeze).
- Preview berisi contoh nomor/data (preview_sample) tidak boleh diexport.
- Data merge: desain harus 1 halaman; geser cuma di tampilan satu halaman.
- Foto: potong tengah, 300 dpi, JPEG RGB (CMYK ikut jadi RGB).
- Font: cuma .ttf, WinAnsi (huruf Latin), ditanam utuh kalau lisensi mengizinkan.
- EAN-13: 12 digit (angka cek dihitung) atau 13 (diverifikasi). QR selalu kotak (sisi = w).
- barcode::modules menyimpan hasil hitungan karena Ticket::check dipanggil tiap frame.

## Mirror "Potong tepi file" (main.rs, fn place)
- Tepi dipotong, sisanya ditarik ke ukuran asal, lalu dicermin di garis potong.
- Dua lapis (alas bertumpuk 0,5 pt + cermin persis). Jangan digabung.

## Belum
- Data merge: font .otf/.ttc, kartu bolak-balik.
- Kalau mau: pecah main.rs, crop geser mouse.
