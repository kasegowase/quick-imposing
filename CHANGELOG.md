# Changelog

All notable changes to Quick Imposing are documented in this file.

## [0.4.2] - 2026-12-30

### Changed
- **Preview zoom:** locked sheet header labels (`Sheet N` / `Front` / `Back`) to a single clipped line and top-aligned columns so zooming in does not wrap text or shift sheets vertically.
- **Paper & size:** moved the `Keep proportions` (`Proporsional`) checkbox to the bottom of `Paper & size`, below `From page`.
- **Paper & size:** added spacing and a separator between `Print sheet` and `Finished size` so both sections read clearly as separate groups.
- **Sidebar order:** swapped `Bleed` (now #4) and `Margins & gaps` (now #5).

### Fixed
- **Windows build:** replaced `if cfg!(windows)` with `#[cfg(windows)]` / `#[cfg(not(windows))]` around `migrate_config` in `src/gui.rs`.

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
