<p align="center">
  <img src="docs/logo.svg" alt="Quick Imposing" width="100%">
</p>

<p align="center"><a href="README.md">English</a> | <b>Bahasa Indonesia</b></p>

Aplikasi imposisi PDF untuk percetakan, ditulis dengan Rust.

https://github.com/user-attachments/assets/afd5834c-8739-49db-8567-56a6db66ae12

## Fitur

- **Susunan:** N-Up, Step & Repeat, Saddle Stitch, Perfect Bound, Cut & Stack
- **Jilid:** katern lipat, pisah cover, tebal punggung, kompensasi creep
- **Bleed:** dari file (ada deteksi otomatis), perbesar, atau mirror
- **File masuk:** PDF, JPG, PNG
- **Tambahan:** nomorator, tile poster
- **Tanda cetak:** crop mark, tanda registrasi, color bar, nama file
- **Tools:** hitungan bahan, preset, ukuran kertas sendiri, 5 tema, Indonesia/English

## Cara install (Linux 64-bit)

1. Buka halaman **Releases**, lalu download `Quick_Imposing-x86_64.AppImage`.
2. Jadikan bisa dijalankan, lalu buka:

```bash
cd ~/Downloads
chmod +x Quick_Imposing-x86_64.AppImage
./Quick_Imposing-x86_64.AppImage
```

Bisa juga lewat file manager: klik kanan, **Properties**, centang izin eksekusi, lalu klik dua kali.

Yang dibutuhkan sistem: GTK 3 dan FUSE (biasanya sudah ada). Kalau muncul error soal FUSE, jalankan dengan:

```bash
./Quick_Imposing-x86_64.AppImage --appimage-extract-and-run
```

## Cara install (Windows 64-bit)

1. Buka halaman **Releases**, lalu download `Quick_Imposing-windows-x64.zip`.
2. Klik kanan, **Extract All**.
3. Buka folder hasilnya, klik dua kali `quick-imposing.exe`. Biarkan `pdfium.dll` di folder yang sama.

Aplikasinya belum ditandatangani, jadi Windows bisa menampilkan peringatan SmartScreen. Pilih **More info**, lalu **Run anyway**.

## Build sendiri

Butuh Rust, compiler C, GTK 3, dan `curl`.

```bash
# library untuk preview PDF
mkdir -p ~/.local/lib/quick-imposing
curl -L https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-linux-x64.tgz \
  | tar -xz -C /tmp lib/libpdfium.so
cp /tmp/lib/libpdfium.so ~/.local/lib/quick-imposing/

cargo run --release              # jalankan
bash packaging/build-appimage.sh # bikin AppImage (tambah --install untuk ke menu)
```

## Catatan

Sebelum produksi, cetak satu dummy dulu dan cek urutan halaman serta ukurannya.

Preview memakai [PDFium](https://pdfium.googlesource.com/pdfium/).

## Lisensi

MIT — lihat [LICENSE](LICENSE).

Lihat juga [CHANGELOG.md](CHANGELOG.md), [CONTRIBUTING.md](CONTRIBUTING.md), dan [SECURITY.md](SECURITY.md).
