# Mimiq

A visual clipboard library for **Windows 11**: everything that gets copied (text, links, images, screenshots, colors, code, files) is kept, previewed as rich cards, organized by type, by source app and into custom categories, then reused in one gesture (paste, drag and drop, shortcut).

It is **not** just a Win+V replacement: it's a library to browse, organize and reuse what was copied.
Local-first, fast, native Windows 11.

Built in Rust with GPUI around the Companion, a small animated character above the taskbar that morphs into the clips panel.

## How to work

- The app UI is in **English**; code, comments and commits too.
- **Do not launch the app**, nor screenshot or monitor it: the user tests it themself. Stick to static checks: `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` (unit tests at the bottom of each file, the database ones on SQLite in memory).
- The user often edits files themself: re-read before editing, and keep their changes.
- Look at the code directly instead of guessing.
- CI: `site.yml` type checks the showcase site (Vercel builds it). The app has no CI yet.
- Commits that only touch the showcase site (`site/`) never use `feat:`, `fix:` or `perf:`: use `chore(site):`, `docs(site):` or `style(site):`, so they stay out of the app's release notes.

## Stack

- **Rust**, edition 2024.
- **GPUI** from our fork `meetmimiq/gpui` (itself a fork of `sonorahq/gpui`, which adds `pixel_snap`, layer transforms and text placed between pixels while it moves), pinned to one git `rev`. Pre-1.0 with frequent breaking changes: bump on purpose only.
- **SQLite** through `rusqlite`.
- **Win32** through the `windows` crate, only in `crates/platform/src/windows/`; the rest of the code stays portable.
- Animations: GPUI's `with_spring` for elements, `ui::Spring` (fixed 1/240 s substeps, interruptible with velocity kicks) for the companion drawn in a `canvas`.

## Crate layout

Cargo workspace, edition 2024, resolver 3, toolchain pinned in `rust-toolchain.toml`.

```
crates/
  mimiq/       binary: main, opens the companion's window
  views/       the companion, the clips panel it morphs into, and the settings window
  state/       GPUI entities shared by the views: the clips, kept in step with the clipboard,
               with their links' favicons fetched from the sites (ureq) and their images' text
               read in the background, the milestones, and the settings
  storage/     SQLite (no GPUI): schema and migrations, clips, copied images (PNG, thumbnail
               and the text read in them),
               favicons (per host), collections (Favorites is the first), settings, kind detection
  ui/          design system: theme (colors, metrics, font), Spring, the text input, controls,
               icons (Gravity UI) and the Outfit and Geist Mono fonts, all embedded from assets/
  sound/       the companion's sound effects (no GPUI), embedded from assets/sounds and
               played with rodio
  platform/    OS integration: the overlay window (click-through, no activation, moved,
               hidden), the tray and window icons, launch at startup, the foreground app and
               whether it is full screen, the clipboard, sending a paste, dragging a clip out,
               reading the text in an image
               (Win32 in src/windows/, no-ops elsewhere)
```

Dependency direction is strict, no back edge: `mimiq → views → state → storage`, `views → ui`, `mimiq, views → sound`, and `views, state → platform`.

- `ui` never knows about clips, storage or the platform.
- Only `platform` touches Win32.
- Migrations live in `storage/src/store.rs`, counted by `user_version`: append only, never edit one that shipped.
- Never hardcode a color, radius or size in a view: read them from `cx.theme()`. A literal is allowed only for a local detail declared as a module `const`.

## Product rules

- **History** = real copies (Ctrl+C). Content **dropped** from another app only goes into a collection, never into the history, until it is actually copied.
- Removing only takes a clip out of the shown tab; a clip left nowhere is deleted.
- The history stays in copy order; only a collection can be rearranged, by dragging its clips.
- Copies made from the app have "Mimiq" as their source.
- No "restore" detection: the app mirrors the real clipboard.
