# Changelog

All notable changes to Quick Imposing are documented in this file.

## [0.4.1] - 2026-12-29

### Fixed
- **Step & Repeat + Duplex numbering:** 1-page designs now duplicate to both front and back sides of each sheet instead of dropping the back side.
- **Open file error handling:** opening an unreadable or encrypted PDF resets stale page count, range, source size, and status state properly.
- **Numbered file workflow:** reload/re-apply, bleed detection, and overwrite protection (`original_input`) now guard the original file correctly across imposisi, tile, and page-numbering exports.
- **Sheet corner stamping:** sheet-level text/numbers are now stamped in a single pass during imposition.
- **Unit test:** fixed `Cfg` tuple fields (`margin` and `offset`) in `nomor_tiket_satu_halaman_bolak_balik`.

### Added
- MIT `LICENSE` (`Copyright (c) 2026 kasegowase`) and license metadata in `Cargo.toml` and `packaging/quick-imposing.appdata.xml`.
- Standard GitHub repository files: `.gitignore`, `.gitattributes`, CI workflow (`.github/workflows/ci.yml`), issue/PR templates, `CONTRIBUTING.md`, `SECURITY.md`, and `CHANGELOG.md`.

## [0.4.0]
- Baseline version prior to `0.4.1` fixes and MIT license metadata.
