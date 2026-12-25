# 90. On-premise collaboration design (BP-83 remainder; design only)

Status: design note written 2026-12-25 in the BPMN implementation loop for maintainer approval. **No collaboration code is built yet**
and no tests for it exist; the only BP-83 code is comment categories ([88](88-comment-categories.md)). Scope, wording and storage
below are proposals, not commitments. Cloud collaboration, accounts, billing and any server stay out of scope.

## What the manual describes (behaviour, not wording)

Bizagi Modeler's on-premise collaboration is a shared-folder workflow: a collaboration file (`.bpmc`) with an annex folder is put on a
file server or in a synchronised folder (OneDrive, Dropbox and similar); anyone with access to the location can open the model. All
diagrams are read-only by default; a person clicks **Lock Diagram** to edit one diagram and everyone else sees it locked; on
**Unlock Diagram** the others are notified of the change. Comments are shown in real time in the Comments window (model, diagram and
element level); a History window lists date, time and user of additions; user profiles (nickname, name, picture) are local to each
computer and shown with comments; a lock can be forced open with a warning that conflicts may occur. Offline work is possible when the
shared folder is available offline: lock before disconnecting, edit, unlock and synchronise when reconnected. If two people changed the
same diagram flow or the attribute/documentation of an element of the same diagram (online vs offline), synchronisation shows a
conflict window with both versions and lets the synchronising person keep their own or the online version (and save a copy of the one
not kept). When collaboration ends the model is saved as an ordinary file.

## Goals for LayoutCraft

1. Shared-folder collaboration on Windows, macOS and Linux with no server process, no database and no network code: the drawing lives
   in a folder that a file share or synchronised folder can carry.
2. One editor per page at a time when online: a page is read-only until the person holds its lock; the lock is visible to the others;
   unlocking and saving publishes the change and a notification/refresh reaches the others.
3. Offline work is safe: edits made offline (or without a lock) never overwrite another person's newer drawing silently; a detected
   conflict is shown per page or per element/attribute/documentation before anything is replaced.
4. Local user identity: a local profile (display name, nickname, initials and optional picture) identifies comments and history entries;
   the profile is not authoritative security and is not shared as a credential.
5. Engine-first: lock records, leases, revision/hash checks, conflict detection and merge plans are pure engine code that the desktop app
   (and later MCP or a test harness) calls; file access stays in the host. The browser build has no shared-folder access and says so.
6. No `.bpmc` compatibility claim: this is LayoutCraft's own collaboration format; `.bpmc` files are not opened or written.

## Proposed shared bundle

A collaboration model is one folder the user saves, shares and opens, e.g. `Travel Request.lccollab/`:

| Part | Content | Why |
|---|---|---|
| `model.vsdx` | The ordinary LayoutCraft drawing, including comments and categories (`visio/comments.xml`) | One source of truth; any tool can read it; no parallel model format |
| `collab.json` | Format marker and version, a random `modelId`, and the revision number and hash of the last published `model.vsdx` | Detects that someone else published a newer drawing |
| `locks/<page-key>.json` | One page lock: `owner` (client id), `profile` (display name/id), `acquiredAt`, `expiresAt`, `nonce`, page index and page id | Per-page single editor; separate files so acquiring page A never rewrites page B's lock |
| `history.jsonl` | Append-only one line per published change: revision, model hash, client id, profile, time, pages changed, short summary, lock nonce used | History window and a readable audit trail without a server |
| `conflicts/<stamp>-<client>/` | Optional copies written when a person chooses "save a copy" during conflict resolution | Keeps the version not kept, as the manual offers |
| Local profile (not in the bundle) | `collab-profile.json` in the app's local settings folder: id, name, nickname, initials, picture file path or bytes | Per-computer identity, as the manual says |

Rules that keep this safe on shares and sync folders:

- Writes use existing atomic-write helpers; `model.vsdx` is written first, then `collab.json` and `history.jsonl` are updated. A reader
  whose `collab.json` revision/hash does not match the model it read refuses to treat the pair as consistent and reloads.
- A lock file is acquired by creating it exclusively (`create_new`); refresh rewrites it only if the stored `nonce` is still ours; release
  deletes it only if the nonce is ours. If exclusive create is unavailable (some sync clients), the same rules are applied with a
  unique temp file and rename, and a conflict is reported instead of overwriting.
- Leases expire (`expiresAt`, proposed 30 seconds with a heartbeat refresh every 10 seconds while editing; numbers for the design only).
  An expired lock is shown as stale and may be taken, with a note; **force unlock** of a live lock needs an explicit warning and
  confirmation, records the forcing client in history, and leaves the original owner's next save as a conflict rather than overwriting.
- Time stamps are UTC from the host (the engine does not read the clock; hosts pass `now` as comments already do). The engine owns the
  validation: owner/nonce match, expiry comparison, lock state transitions, revision/hash consistency, page key mapping.
- File-system permissions are the real access control: anyone who can write the bundle can edit its files; LayoutCraft's locks are
  cooperative and do not pretend to be security. The design keeps credentials and private data out of the bundle.

## Profiles (local)

`Profile { id, name, nickname, initials, picture }` is stored on each computer (picture bytes limited and kept local, never written into
the drawing or history). Comments and history entries show nickname/name and initial initials; the existing comment author fields stay
as they are, so a bundle opened without the profile still reads. The profile id is a local random id, not an account; two computers
can share a name without sharing an identity. The app adds a Profile window (display name, nickname, initials, optional picture) and
passes the profile to the engine when locking, unlocking, saving history and tagging comments; MCP can read or set the local profile
through the host later if wanted.

## Engine surface (proposed)

A new pure module `layoutcraft-engine/src/collab.rs` (no file I/O, wasm-compatible):

- `CollabProfile`, `CollabIdentity` (client id + profile) validation.
- `LockRecord { page_key, owner, profile, acquired_at, expires_at, nonce }`; `lock_state(record, now) -> Free | HeldByMe | HeldByOther |
  Stale`; `can_acquire`, `refresh_lock`, `release_lock`, `force_unlock` with explicit `now`.
- `CollabState { model_id, revision, model_hash }`; checks that a loaded model hash matches the state.
- `CollabChange { client, profile, base_revision, new_hash, pages, summary }`; `sync_plan(local, remote, base) -> UpToDate | Reload |
  Publish | Conflict { page_conflicts, element_conflicts }` with three-way comparison using the base drawing, the local drawing and the
  remote drawing (the engine's existing page/model comparison code is the starting point; no new diff engine).
- `ConflictResolution { KeepMine, KeepTheirs, KeepBothCopy }` per page/conflict; a merge plan lists the pages/elements changed on each
  side, never a silent last-writer-wins.
- `HistoryEntry` parse/write for `history.jsonl` (fixed field order, capped size, tolerant of a bad line with a note).

The host (desktop app) owns the bundle folder: create/open/save as collaboration file, read/write `collab.json`, lock files, history and
conflict copies; polling (for example on focus and every few seconds while open) re-reads `collab.json` and lock files and calls the
engine's pure decisions. MCP and the browser: MCP can expose the same engine decisions over an open bundle later; the browser has no
local shared folder and reports that collaboration is unavailable, as other host-file features do.

## Sync and conflict flow (proposed)

1. Open bundle: read `model.vsdx` and `collab.json`; verify the hash; show pages read-only except pages whose lock is held by this
   client/profile. A page locked by someone else is read-only with the holder's name and the lock state; a stale lock shows as stale.
2. Lock a page: engine checks the page is free or stale and the client holds the lock; host writes the lock file; other clients see
   it on their next poll. A page is editable only while this client holds a live lock (or after a recorded force unlock).
3. Save while holding the lock: write `model.vsdx` atomically, increment revision, write `collab.json`, append `history.jsonl`, keep
   the lock until Unlock Diagram (or release it on Unlock). Other clients' poll sees a newer revision/hash and offers reload; if they
   have no local changes they reload; if they have local changes or were offline, the sync plan becomes a conflict.
4. Offline or unlocked edits: the local base revision is remembered. On reconnect/open, if the remote revision/hash is still the base,
   publish as usual; if it advanced, compare base, local and remote per page: changed flow (nodes, connectors, layout), changed
   element/attribute/documentation, and comments. Pages changed only on one side merge automatically; pages changed on both sides
   produce the conflict window with both versions; the synchronising person chooses Keep mine, Keep theirs or Save a copy for the
   version not kept. Nothing is overwritten until a choice is made.
5. Force unlock: shown with a warning and confirmation; recorded in history; the previous holder's next save is treated as a conflict.
6. History: a window lists time, profile, pages and summary from `history.jsonl` plus the comments' own dates/authors; no hidden
   telemetry.

## Phases (each a separate loop slice, only after this design is approved)

1. **Profile and locks:** engine lock/lease/identity types and tests; desktop bundle read/write, Lock Diagram / Unlock Diagram, read-only
   pages for others, stale lock and force unlock with warning; MCP read-only status if cheap.
2. **Publish, poll and history:** revision/hash in `collab.json`, atomic model write, history entries and window, polling/reload and
   change notification for clients without local edits.
3. **Conflict detection and resolution:** three-way compare against the base, conflict classification per page/flow/attribute/
   documentation, conflict window with Keep mine / Keep theirs / Save a copy, and never silent overwrite; offline flow included.
4. **Real-time comments and polish:** comment polling/refresh on a shared comment file or the drawing (comment edits are small; decide
   whether comments get their own lock or merge rule), notification wording, translations and manual two-client guidance.

Not planned: cloud service, accounts, permissions server, `.bpmc` import/export, real-time co-editing of the same page (single editor
per page remains the rule), or automatic merging of conflicting flow changes.

## Tests planned (when code is approved)

- Engine unit tests for lock state transitions (free, mine, other, expiry, nonce mismatch, force unlock), revision/hash consistency,
  lock file JSON validation, history parsing (including a corrupt line), and three-way sync plans for every case (up to date, publish,
  reload, auto-merge one-sided page changes, conflict on flow, conflict on attribute/documentation, comment changes).
- Host tests for bundle creation/opening, atomic writes, lock acquisition failure when another client holds it, stale lock takeover,
  force unlock warning path, conflict copy creation and reload after another client's publish.
- App frame tests for read-only state of a page locked by another client, Lock/Unlock controls and the History window; no timing or real
  network asserted.
- Manual two-computer/two-folder check and a sync-folder simulation remain manual checks, recorded as "not tried" until someone runs
  them; nothing is claimed as tested in another tool.
