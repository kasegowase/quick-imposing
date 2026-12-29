# Contributing to Quick Imposing

Thanks for your interest in improving Quick Imposing!

## Reporting Bugs or Suggesting Features

Open an issue on GitHub using the provided templates:
- **Bug report:** include the app version, OS (Linux AppImage / Windows), imposition mode, and steps to reproduce. Please do not upload confidential client PDFs.
- **Feature request:** explain the print-shop problem you want to solve and how the feature should behave.

## Local Development (Linux)

You need Rust (stable), a C compiler, GTK 3 dev headers, and `curl`.

```bash
# Optional for PDF preview at runtime (not required to run cargo test)
mkdir -p ~/.local/lib/quick-imposing
curl -fL https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-linux-x64.tgz \
  | tar -xz -C /tmp lib/libpdfium.so
cp /tmp/lib/libpdfium.so ~/.local/lib/quick-imposing/

cargo test
cargo run --release
```

## Pull Requests

1. Create a branch from `main`.
2. Keep changes focused and small.
3. Run `cargo test` before pushing.
4. Make sure no build artifacts (`target/`, `build/`, `.AppImage`, `.zip`) or temporary files are committed.
5. Open a Pull Request and fill in the checklist.

## Releases (Maintainer Note)

`.github/workflows/release.yml` builds Linux AppImage and Windows binaries automatically when a tag `vX.Y.Z` is pushed, and verifies that `Cargo.toml` has the exact matching `version = "X.Y.Z"`.
