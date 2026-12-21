# Release checklist: notes, front page, version

Until now this list was not written down: the release chain is described only in private release notes (`34-desktop-build.md`), and
the changelog is `CHANGELOG.md`. This page is the public part: what to do so that a release says what is new and the front page
tells the truth. A person publishes a release (`AGENTS.md` rule 3); an agent may prepare every step below and must stop before 7.

## 1. Collect what changed since the last release

- List the merged pull requests and commits since the last tag (`git log <last tag>..main --oneline`, or the pull request list).
  The pull request bodies say what ran and what did not; use them, do not guess from titles.
- Sort each change into one of: **new feature** (a thing a person can now do), **better fidelity** (a file looks or saves more like
  Visio's), **fix**, **inside only** (tests, refactors, dependencies: leave out of the notes unless it changes behaviour).
- Keep the highlights to the few that a user would notice: about three to six lines. Everything else goes under "Also".
- Check the todo and gap lists: close what the release finished in `07-known-gaps.md` and `52-desktop-todo.md`, and tick the items
  in the issue list that the release answers.
- Check craft-libs: `cargo xtask craft-libs --online` (from `rust/`) says whether storytold/craft-libs moved since the review in
  `51-craft-libs.md` and which vendored crates have upstream changes; update what is wanted and record the review before the next
  release.
- Check ArtCraft practices: `cargo xtask artcraft --online` (from `rust/`) says whether the tracked practice files in
  storytold/artcraft changed since the review in `75-artcraft-practices.md`; read what changed, adopt what fits and record the
  review before the next release.

## 2. Write the release notes

- Plain words, no internal names: say "Export a page as PNG from File > Export", not the command's identifier.
- One line per change, the most useful first; name the host when it matters (desktop app, MCP server, browser build).
- A "Known limits" line for anything a person might expect and not find (for example "no part selection in the app yet").
- Say what the files are compatible with, never that the product is Microsoft's or approved by them (`AGENTS.md` rule 19).
- Move the "Not released yet" part of `CHANGELOG.md` under a heading with the version and date, start a new empty "Not released yet" section, and use the highlights as the release text.
- Keep the notes in one place the release job can read; the release carries them together with `SHA256SUMS.txt`.

## 3. Bring the front page (README.md) up to date

- **How far along is it?** Recount the two command rows from `43-ui-parity.md` (a command that is only partly there counts half);
  update the other rows only with a reason you can name (a measured result in `65-document-parity.md`, a finished item). Change the
  date and the version in the small print under the table. Never raise a bar for work that is not in the release.
- **What you can do with LayoutCraft:** add a bullet for each new feature of step 1 that changes what a person can do; remove or reword
  a bullet that is no longer true.
- **Supported files** and the **questions** (stencils, older formats, platforms): check each sentence against the release.
- **MCP section:** the tool count and the tool names listed there match `layoutcraft-mcp/tests/oracle/tools-list.json`.
- **Download section:** file names and the first-start text match what `release.yml` builds.
- Screenshots and sample files, if any, are our own work with provenance recorded (`AGENTS.md` rules 16 and 21).

## 4. Version

- Raise the version in `rust/Cargo.toml` and the crates' `Cargo.toml` files, and in the places that quote it (README small print,
  About text takes it from Cargo). The release job refuses a tag that does not match the Cargo version.
- Regenerate the licence list: `CARGO_TOOLCHAIN= cargo xtask notices`, and check it with `cargo xtask notices --check`.

## 5. Checks before tagging

Run the checks of `AGENTS.md` for every crate that changed, and the full gate on a maintainer's machine for engine, vsdx, render and
wasm changes. Then `cargo xtask provenance`, the public build (`LAYOUTCRAFT_PUBLIC_BUILD=1 cargo test --workspace`), and the wasm build
(`tools/build-web-host.sh public`). Write down what ran and what did not in the release pull request.

## 6. Dry run

Start the `release` workflow by hand (`workflow_dispatch`): it builds every package and keeps the files as workflow artifacts without
creating a release. Install one package, open a drawing, save it, start the MCP server.

## 7. Tag and publish (a person does this)

Pushing a tag `v<version>` makes the workflow build everything, create the release with all files and `SHA256SUMS.txt`, compare the checksums
and **publish it itself** (it does not stop at a draft; 0.2.5 showed this). The text is GitHub's generated list of pull requests: replace it
at once with the notes of step 2 (`gh release edit v<version> --notes-file <file>`) and check the checksums. Only a person pushes the tag. Code signing follows `50-code-signing-policy.md`
once it takes effect; until then the notes say the Windows builds are not signed.

## 8. After the release

- Merge nothing else into the release commit's version line; start the next section of notes (a "Next" list kept in the pull
  request that carries the rolling work).
- Check that the download links and the checksums on the release page work from a clean browser.
