# Rangkuman chat Quick Imposing (s.d. 31 Des 2026)

Baca bareng `PETA.md` (daftar file dan aturan). Fix berikutnya dikerjakan di chat baru.

## Yang dikerjakan, urut
1. **Mode Manual** (seperti Imposer Pro): klik mata, isi halaman bebas, putar, cermin per mata / lembar / file, tambah-kurang lembar, bisa diatur tanpa file.
2. **Page tools**: gandakan (collate/uncollate), pindah, hapus, putar. Sudut bebas sengaja dilewat.
3. **Mode netral**: awal buka tampil satu halaman; panel ukuran jadi, bleed, tanda potong; bisa export per halaman.
4. **Filmstrip**: tersembunyi, dibuka lewat tab kecil di kanan. Klik kanan: sisipkan (dengan pilih halaman), ekstrak, ganti, hapus, putar, crop, cut/copy/paste.
5. **Info ukuran halaman** di bawah preview, muncul saat mouse didekatkan.
6. **Pecah `gui/mod.rs`** (1.969 baris jadi sekitar 600) ke sidebar, footer, header, preview, tools, number.
7. **Pesan gagal simpan**: sekarang muncul jendela.
8. **Mirror "Potong tepi file"** untuk menghilangkan garis putih.

## Rilis
- v0.5.0 dan v0.6.0 sudah dibikin; v0.6.0 sukses di Windows dan Linux.
- v0.6.1: perintahnya sudah diberikan, **hasilnya belum dicek** (`gh release view v0.6.1`).

## Pelajaran soal garis mirror
- Cara akhir: potong tepi, tarik ke ukuran asal (tidak proporsional), lalu cermin. Dua lapis: alas bertumpuk, di atasnya cermin persis.
- Yang gagal: menimpa dengan pantulan, memperbesar lalu melebihkan gambar tengah, menggeser cermin 1 pt.
- Preview tidak cukup untuk menilai; cek hasil export dengan zoom.

## Belum beres / belum dites
- Potong tepi baru dicoba sedikit file. Tes: melintang, diputar, ukuran campur, teks mepet pinggir.
- Export menimpa file yang sedang dibuka Acrobat (Windows) belum dites ulang.
- Ide lanjutan: pecah `main.rs`, rapikan tampilan, crop dengan geser mouse.
- Editan mode Manual belum disimpan ke file.

## Cara kerja yang dipakai
- Ngobrol santai (gw/lu, "bang"). Jelaskan rencana dulu, tunggu "gas".
- AI tidak bisa compile Rust: kirim `imposisi.zip`, pengguna jalankan `cargo test`.

```bash
cd ~/Projects/quick-imposing
unzip -o ~/Downloads/imposisi.zip -d /tmp/qi && cp -r /tmp/qi/imposisi/. .
cargo test && cargo run --release
```
