# 65 Document parity

Written 2026-12-12. "Document parity" is the name of the pull requests #121 to #257 (2026-12-02 to 2026-12-12). Until this
note their method and their results were only in the commit messages. This note says what the work measures, what it
does not, and where the numbers are.

## What it is

A drawing made in Visio, opened in LayoutCraft, should look as it does in Visio: the same shapes, text, colours and
effects, in the same place, and an exported picture of the same size. Each pull request finds a page or master that
differs from Visio's own export, finds the cause, and changes the import or the renderer so the difference goes away,
without making other pages worse.

It is about faithful reading and drawing (`layoutcraft-vsdx` and `layoutcraft-render`), not about commands. Whether
LayoutCraft offers a Visio feature is tracked in [43](43-ui-parity.md) (command by command) and
[52](52-desktop-todo.md) (the working list, and the same feature in each host). A drawing can match Visio's picture
exactly and still use a feature LayoutCraft cannot edit: data graphics are drawn from what Visio saved but not rebound,
and a container is drawn but has only a menu of commands ([07](07-known-gaps.md) sections 2 and 5).

A few pull requests with this name changed behaviour that a drawing shows while it is edited, not only the picture:
snapping and moves on a page drawn to a scale (#155), a connector whose route must not change (#166), connection points
that follow a resized shape (#137), the connect arrows (#126, #130), picking a shape where it is seen (#127). Each was
measured against Visio in the same way.

## How it is measured

Two comparisons, both on a maintainer's machine with Visio and the private corpus ([38](38-private-fixtures.md)); neither
runs in CI.

- **Pages.** A collection of Visio drawings, 690 pages in the latest runs, is exported by Visio and rendered by
  LayoutCraft. A score table gives each page an error (lower is better) and the size error of the exported picture in
  percent along x and y. A change states how many pages changed, how many got better and worse, and the mean score of
  the changed pages before and after. Most changes made no page worse; where some got worse, the pull request says which
  and why (#235: 80 better, 32 worse, the size error closer on 35 pages and further on 14).
- **Masters.** Masters of vendor stencils are dropped on a page in Visio and in LayoutCraft and compared with
  `layoutcraft-render`'s `visual_diff` example (both pictures fitted on 640 x 480, a pixel differs when a channel differs
  by more than 48). The first number it prints is the share of differing pixels; a master passes at 0.10 or less.

The pages compared are third-party drawings, so they stay out of this repository (`AGENTS.md` rule 17), and so do the
score table and the scripts that make it (the maintainers' harness, [38](38-private-fixtures.md)). This note does not
record how the page score is made up from the picture difference and the size error: that is defined in the harness, not
here.

The page comparison is a check of the picture, not of pixel parity ([14](14-v1-scope-provenance.md) leaves pixel-perfect
parity out of scope). Fonts that Visio uses and LayoutCraft may not ship (`AGENTS.md` rule 20) leave a remaining
difference on most pages.

## What has been done

By subject, from the commit messages (each has its numbers):

- Text: vertical alignment and font style from the text style and the theme, line height, blanks, bullets, overflow of
  turned shapes, labels on thin lines and connectors (#121, #138, #146, #150, #151, #201, #228, #247, #250, #252).
- Themes and quick styles: theme per page, variation styles, theme gradients, quick-style fills and lines (#142, #165,
  #205, #207, #216 to #219).
- Shadows and effects: theme shadows, shadows of turned shapes and transparent fills, glow and soft edges, bevels (#131,
  #133, #144, #145, #203, #206, #238, #251).
- Pictures and metafiles: EMF, EMF+ and WMF records, oversized bounds, pictures of masters and embedded objects (#141,
  #157, #158, #161, #210, #211, #227, #242, #254, #257).
- Masters and groups: master children, group bodies, hidden labels and captions, members of containers (#124, #134, #140,
  #152, #153, #208, #233, #256, #257).
- Geometry and connectors: arcs, rounded corners, curved and turned connectors, arrowheads, lines without end points (#147,
  #159, #160, #163, #212, #213).
- The size of the exported picture: which ink, text and frames reach it (#149, #231, #235, #236, #240, #241, #248).
- Old binary drawings (`.vsd`): previews, captions, geometry order, shape data, instances (#135, #220, #222, #223, #225,
  #226).

## Where the numbers are

Each pull request's description and commit messages give the score table result and, for masters, the mismatch before and
after. They give the mean of the pages a change touched, not of the whole table, so the state of all 690 pages is not
recorded anywhere public yet. When the table is next run in full, write the date, the number of pages, the mean score and
the number of masters that pass here, so that the trend can be read without going through the commit history.

| Date | Pages | Mean score, all pages | Masters passing | Note |
|---|---|---|---|---|
| - | - | - | - | not run in full for this note |
