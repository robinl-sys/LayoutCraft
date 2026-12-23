# Translatable engine messages (proposal, not built)

Scope: the words the engine returns (errors, loss notes, findings) that the app shows in English also when German or Spanish is
chosen. Date: 2026-12-23. Limits: a proposal for a decision; nothing here is built. The counts are a rough text search.

## Where it stands

The app's own words go through `i18n` tables (`rust/layoutcraft-app/src/i18n.rs`). The engine returns finished English sentences:
about 250 `Result<_, String>` signatures and a few hundred places that write an error or note, in about 40 files. The app places them
inside a translated frame ("Could not open {path}: {error}"), so a German status line ends in English.

## Options

1. **A message type in the engine** (recommended): `Message { id: &'static str, args: Vec<(&'static str, String)> }` with `Display`
   giving the English of today. CLI and MCP results do not change. The app looks the id up in its tables and falls back to the English.
   One core, no engine rule copied into a host (AGENTS rule 8). Cost: every converted signature changes; do one feature at a time
   (start with opening and saving, then the importers' notes, then edit refusals).
2. **The app matches English text** and translates by pattern. No engine change, but it breaks silently when a sentence is reworded
   and is a second copy of the engine's words. Not recommended.
3. **Leave the engine in English** and say so in the language option.

## To decide

Whether option 1 is worth its churn before a native speaker has reviewed the existing German and Spanish.
