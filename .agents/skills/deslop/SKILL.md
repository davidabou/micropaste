---
name: deslop
description: Remove AI-generated slop from recent changes and bring them in line with the codebase's style
---

# Remove AI code slop

Clean up the uncommitted changes, or the unpushed commits if the tree is clean. Only touch lines they added or modified.

## Focus areas

- Comments: keep only those that explain a non-obvious *why*, in the local tone. Remove paraphrases of the code, obvious examples, banners and comments about the change itself. Doc comments stay short, like the ones around them.
- Defensive code: no fallback for a case that cannot happen, no `Option` or `Result` threaded through for nothing. Errors that can really happen (storage, platform, sound) are handled as the code around them does, logged with `eprintln!("mimiq: …")`.
- Types: no needless `clone()`, `to_owned()`, `Box` or `as` casts; borrow when it is enough.
- Structure: let-else and early returns over nesting, short plain names, no helper, trait or struct for a single caller, no new field when a value can be derived.
- Styling: colors, radii and sizes from `cx.theme()`; a literal only as a named module `const`. Animations go through `ui::Spring` in the rig, with the presets of `motion.rs`.

## Guardrails

- Keep behavior unchanged unless fixing a clear bug.
- Do not launch the app. Run `cargo fmt`, then `cargo clippy --all-targets -- -D warnings` and `cargo test`.
- Keep the final summary concise (1-3 sentences).
