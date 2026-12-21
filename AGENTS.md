# JeraSim: notes for agents

- Rust only (egui/eframe); Android through NativeActivity, same egui/winit forks as JeraMath
  (helionacon-ui/jeralab), pinned in the root `Cargo.toml`.
- Clean room: no GPL/LGPL/AGPL source may be read, copied, linked or shipped. Don't use other
  products' trademarks as feature names; the two looks are «Banco de trabajo» and «Esquema
  clásico», both our own design.
- Dependencies: permissive licences only (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0…).
- User-facing text is Spanish. Only glyphs the bundled fonts have (no arrows or box drawing).
- Checks: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
  The APK builds in `.github/workflows/android.yml`.
- Engine changes need a test in `crates/engine/tests/it/main.rs` that would fail without them.
- Look at the app: `cargo run -p jerasim --bin jerasim-preview -- --device a54|tab`, with
  JERASIM_SKIN, JERASIM_EXAMPLE, JERASIM_TAB and JERASIM_SUB to open on a page.
- The manual (docs/manual/make_manual.py, PDF beside it) is updated in the same change as any new part, page or button.
