# 88. Comment categories

Status: standalone slice of BP-83 built 2026-12-25 in the BPMN implementation loop: user-defined comment categories, assigning one
category per comment, filtering the Comments pane by category, and the MCP `comment_categories` tool. Built from the Bizagi manual's
"Using Categories" behaviour (the private analysis note) in our own words and design; no copied wording, artwork or file. It does not
add lock/unlock, sync, conflict handling or user profiles (those remain not loopable without a design; cloud stays out of scope).

## Storage (same file as the comments)

- **Categories:** `visio/comments.xml` root attribute `LayoutCraftCategories` holds a JSON array of category names in their order
  (`["Urgent","Review"]`); the attribute is absent when there are none. Names are trimmed, non-empty, unique without case, at most 64
  characters and without control characters.
- **A comment's category:** `LayoutCraftCategory` attribute on its `CommentEntry`, holding the category name (one category per comment);
  the attribute is absent for an untagged comment. `list_comments` JSON only carries `"category"` when a comment is tagged, so the JSON of
  untagged comments is unchanged.
- **Visio:** unknown attributes on the comments root and entries are expected to be ignored, like `LayoutCraftResolved` and
  `ParentCommentID`; this was not separately measured with Visio. Saving in Visio is expected to drop them (not measured).
- **Persistence:** categories live with the drawing's comments in the package; they survive a save and reopen, adding the first category to
  a drawing with no comments creates the comments part, and deleting a comment keeps the categories.

## Engine operations (one undo step each, refused calls write nothing)

- `Engine::comment_categories_json` lists the categories; `add_comment_category(name)` adds one (trimmed; duplicate without case, blank or
  overlong refused) and returns the stored name.
- `rename_comment_category(from, to)` renames a category and retags every comment carrying it in one package write; a case-only rename is
  allowed, a name conflict, unknown category or no-change rename is refused.
- `delete_comment_category(name)` removes a category and clears its tag from every comment carrying it.
- `set_comment_category(comment_id, category)` tags a comment with a defined category or clears the tag with `None`; the comment's edit
  date does not change. A missing comment or unknown category is refused.
- `edit_comment_with_category(comment_id, text, author, resolved, category, now)` combines text, author, resolved and category changes in
  one undo step; `Some(None)` clears the category, `None` leaves it. The existing `edit_comment` keeps its signature and delegates with no
  category change. Its refusal text now names category too.

## App (Comments pane)

- A **Filter by** choice at the top of the Comments pane offers **All categories** and each defined category; **Categories...** opens the
  category editor inline.
- The **category editor** lists the categories with **Rename** and **Delete**, and has a **New category** field with **Add category**.
  Renaming shows the new name field with Save and Cancel; actions are one undo step and errors show in the status line.
- Each comment has a category choice (**No category** or a defined category); choosing one tags or clears it in one undo step.
- With a filter chosen, a thread is shown when any comment in it has that category, and the whole thread stays visible (ancestors and
  replies); threads without a comment in the category are hidden. **No comments in this category** is shown when nothing matches.
  Clearing the filter (or deleting the filtered category) shows every comment again. New comments start untagged.
- Labels are in English, German and Spanish (`comments.filter_by`, `comments.all_categories`, `comments.categories`,
  `comments.categories_title`, `comments.no_categories`, `comments.new_category`, `comments.add_category`, `comments.rename_category`,
  `comments.delete_category`, `comments.new_name`, `comments.save_category`, `comments.cancel_category`, `comments.category_added`,
  `comments.category_renamed`, `comments.category_deleted`, `comments.category_changed`, `comments.no_category`,
  `comments.none_in_category`).

## MCP

- **`comment_categories`** (new tool, 135 tools in all): with no arguments lists the categories as a JSON array; `add` adds a name;
  `rename: {from, to}` renames and retags; `delete` removes and clears its tags. One action at a time; returns the categories in order.
- **`edit_comment`** accepts `category`: a category name tags the comment, `null` or an empty string clears it, and leaving it out keeps the
  current category; it combines with text, author and `resolved` in one undo step. `list_comments` shows `category` on tagged comments.
- The oracle tool list (`rust/layoutcraft-mcp/tests/oracle/tools-list.json`) is updated and its count test expects 135.
- The new reader/message texts are in the German and Spanish engine tables (`locales/engine.de.json`, `engine.es.json`).

## Tests

- `cargo test -p layoutcraft-vsdx --offline --test comments`: the existing comments tests; category storage is covered through the engine
  tests below (root attribute escaping/removal is exercised by a name with XML/JSON special characters).
- `cargo test -p layoutcraft-engine --offline --test comment_categories --test comments_resolve_author`: adding, duplicate/blank/long
  refusals, tagging and date unchanged, combined edit, rename/retag and conflict refusals, case-only rename, undo for each change,
  special characters surviving save and reopen, deleting a category clearing tags and undo restoring both, categories on a drawing with
  no comments, deleting a comment keeping categories, and the existing resolve/author tests.
- `cargo test -p layoutcraft-app --offline`: existing Comments pane tests, the new frame test
  `comment_categories_are_defined_assigned_and_filtered_in_the_pane`, and the engine text table test.
- `cargo test -p layoutcraft-mcp --offline`: `comment_categories_work_over_mcp` (list/add/rename/delete, duplicate and unknown refusals,
  one action at a time, tag/clear through `edit_comment`, `list_comments` shows the category) and the 135-tool list test.

## Limits

- One category per comment; categories are model-wide (not per page or per user) and are plain names (no colours, icons or hierarchy).
- No lock/unlock, sync, conflict resolution, user profiles, or cloud comment categories; no per-user category permissions.
- Category attributes are LayoutCraft's own; Visio handling was not measured, and saving in Visio is expected to drop them.
- No bulk tagging, no category assignment when adding a comment through MCP (add the comment, then `edit_comment` with `category`), and no
  translation of the category names (they are user data).
- Not checked by eye in a release build; nothing was compared with Bizagi Modeler.
