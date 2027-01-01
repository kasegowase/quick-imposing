<p align="center">
  <img src="docs/logo.svg" alt="Quick Imposing" width="100%">
</p>

<p align="center"><b>English</b> | <a href="README.id.md">Bahasa Indonesia</a></p>

A PDF imposition app for print shops, written in Rust.


https://github.com/user-attachments/assets/afd5834c-8739-49db-8567-56a6db66ae12


## Features

- **Layouts:** N-Up, Step & Repeat, Saddle Stitch, Perfect Bound, Cut & Stack
- **Binding:** folded signatures, separate cover, spine width, creep compensation
- **Bleed:** from the file (with auto detection), enlarge, or mirror
- **Input:** PDF, JPG, PNG
- **Extras:** serial numbering, poster tiling
- **Print marks:** crop marks, registration marks, color bar, file name
- **Tools:** paper estimate, presets, custom sizes, 5 themes, Indonesian/English

## Install (Linux 64-bit)

1. Open the **Releases** page and download `Quick_Imposing-x86_64.AppImage`.
2. Make it executable, then run it:

```bash
cd ~/Downloads
chmod +x Quick_Imposing-x86_64.AppImage
./Quick_Imposing-x86_64.AppImage
```

You can also do this in your file manager: right-click, **Properties**, allow executing, then double-click.

Requirements: GTK 3 and FUSE (usually already installed). If you get a FUSE error, run:

```bash
./Quick_Imposing-x86_64.AppImage --appimage-extract-and-run
```

## Install (Windows 64-bit)

1. Open the **Releases** page and download `Quick_Imposing-windows-x64.zip`.
2. Right-click it and choose **Extract All**.
3. Open the extracted folder and double-click `quick-imposing.exe`. Keep `pdfium.dll` in the same folder.

The app is not code-signed, so Windows may show a SmartScreen warning. Choose **More info**, then **Run anyway**.

## Build from source (Linux)

You need Rust, a C compiler, GTK 3, and `curl`.

```bash
# library used for the PDF preview
mkdir -p ~/.local/lib/quick-imposing
curl -L https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-linux-x64.tgz \
  | tar -xz -C /tmp lib/libpdfium.so
cp /tmp/lib/libpdfium.so ~/.local/lib/quick-imposing/

cargo run --release              # run
bash packaging/build-appimage.sh # build the AppImage (add --install for the app menu)
```

## Note

Before a production run, print one dummy and check the page order and sizes.

The preview uses [PDFium](https://pdfium.googlesource.com/pdfium/).

## License

MIT — see [LICENSE](LICENSE).

See also [CHANGELOG.md](CHANGELOG.md), [CONTRIBUTING.md](CONTRIBUTING.md), and [SECURITY.md](SECURITY.md).
