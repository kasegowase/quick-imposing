#!/usr/bin/env bash
# Bikin build/Quick_Imposing-x86_64.AppImage (tambah --install untuk pasang ke menu)
set -euo pipefail
cd "$(dirname "$0")/.."

PDFIUM="${PDFIUM:-$HOME/.local/lib/quick-imposing/libpdfium.so}"
[ -f "$PDFIUM" ] || { echo "libpdfium.so tidak ada di $PDFIUM"; exit 1; }

cargo build --release

APPDIR=build/AppDir
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin/lib"
install -m755 target/release/imposisi "$APPDIR/usr/bin/imposisi"
cp "$PDFIUM" "$APPDIR/usr/bin/lib/"
mkdir -p "$APPDIR/usr/share/metainfo"
cp packaging/quick-imposing.appdata.xml "$APPDIR/usr/share/metainfo/"
cp packaging/quick-imposing.desktop packaging/quick-imposing.svg "$APPDIR/"
ln -s usr/bin/imposisi "$APPDIR/AppRun"
# ikon PNG untuk .DirIcon
if command -v rsvg-convert >/dev/null; then
    rsvg-convert -w 256 -h 256 packaging/quick-imposing.svg -o "$APPDIR/quick-imposing.png"
    ln -s quick-imposing.png "$APPDIR/.DirIcon"
fi

TOOL=build/appimagetool
if [ ! -x "$TOOL" ]; then
    curl -fL -o "$TOOL.part" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
    chmod +x "$TOOL.part"
    mv "$TOOL.part" "$TOOL"
fi

OUT=build/Quick_Imposing-x86_64.AppImage
ARCH=x86_64 "$TOOL" --appimage-extract-and-run "$APPDIR" "$OUT"

echo "Selesai: $OUT"

# pasang ke menu aplikasi hanya kalau diminta: build-appimage.sh --install
if [ "${1:-}" = "--install" ]; then
    APP="$HOME/Applications/Quick_Imposing.AppImage"
    mkdir -p "$HOME/Applications" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/scalable/apps"
    install -m755 "$OUT" "$APP"
    cp packaging/quick-imposing.svg "$HOME/.local/share/icons/hicolor/scalable/apps/"
    sed "s|^Exec=.*|Exec=\"$APP\"|" packaging/quick-imposing.desktop > "$HOME/.local/share/applications/quick-imposing.desktop"
    echo "Sudah dipasang di menu aplikasi: Quick Imposing"
fi
