# Translatable engine messages

Scope: the words the engine returns (errors, loss notes, findings) that the app shows in English also when German or Spanish is
chosen. Date: 2026-12-23. Limits: machine translations, not read by a native speaker and not looked at on screen; the list of
messages was made by a text search, so some may be missing.

## Where it stands

The app's own words go through `i18n` tables (`rust/layoutcraft-app/src/i18n.rs`). The engine returns finished English sentences:
about 250 `Result<_, String>` signatures and a few hundred places that write an error or note, in about 40 files. The app places them
inside a translated frame ("Could not open {path}: {error}"), so a German status line ends in English.

## What was built (2026-12-23)

The app translates the finished English text when it shows it (`rust/layoutcraft-app/src/enginetext.rs`). The tables
`locales/engine.de.json` and `engine.es.json` map each message as written in the source (`{}` and `{name}` mark values) to its
translation; 1172 messages each. The engine, CLI and MCP results are unchanged, so no engine rule is copied into a host.

- A message with values is recognised by its fixed words; several messages joined into one line are split again; a value that is
  itself a message (the error inside "Could not open: ...") is translated too.
- Applied to: values of `trf` texts, the status line, the check, repair and process-check lists, loss notes of exports, and the
  notes of the table, link and review windows.
- A second search on 2026-12-23 added the file-reading errors the first one missed (DWG, package and binary Visio readers).
- A test fails when a key is no longer written by any source file or the marks of a translation differ, so a reworded message
  cannot go stale silently. Nothing forces a NEW message into the tables: it shows in English until added.
- Left in English: developer notes of the formula functions, debug output, and whatever matches no key.

A message type in the engine (an id and values instead of a finished sentence) would be sturdier and remains possible; it was not
taken because it changes some 250 signatures.
