//! Help: the product name, the About text and ONE table of the keyboard shortcuts of the native app (shown by Help > Keyboard shortcuts).
//! The wording is the one the JavaScript shell used (the shell was removed, docs/71); the manual (`docs/67-keyboard-shortcuts.md`) lists the same rows.

use eframe::egui;

pub const PRODUCT: &str = "LayoutCraft";

/// The changelog of the program, shown by Help > What's New.
pub const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// The notes of this build for Help > What's New: the bullets of the "Not released yet" section of the changelog, or of the newest
/// release when nothing is pending. Markdown bold and code marks are removed for the window; continuation lines join their bullet.
pub fn whats_new_notes(markdown: &str) -> Vec<String> {
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    let mut heading = String::new();
    let mut lines: Vec<&str> = Vec::new();
    for line in markdown.lines().chain(std::iter::once("## ")) {
        if let Some(title) = line.strip_prefix("## ") {
            let clean = |text: &str| text.replace("**", "").replace('`', "");
            let mut bullets: Vec<String> = Vec::new();
            for raw in std::mem::take(&mut lines) {
                let trimmed = raw.trim();
                if let Some(rest) = trimmed.strip_prefix("- ") {
                    bullets.push(clean(rest.trim()));
                } else if !trimmed.is_empty() && raw.starts_with("  ") {
                    if let Some(last) = bullets.last_mut() {
                        last.push(' ');
                        last.push_str(&clean(trimmed));
                    }
                }
            }
            if !heading.is_empty() {
                sections.push((heading.clone(), bullets));
            }
            heading = title.trim().to_string();
        } else {
            lines.push(line);
        }
    }
    let unreleased = sections.iter().find(|(title, _)| title.eq_ignore_ascii_case("Not released yet")).filter(|(_, bullets)| !bullets.is_empty());
    if let Some((_, bullets)) = unreleased {
        return bullets.clone();
    }
    sections.into_iter().find(|(title, bullets)| !title.eq_ignore_ascii_case("Not released yet") && !bullets.is_empty()).map(|(_, bullets)| bullets).unwrap_or_default()
}

/// The logo of the About window, with a little extra for the curious.
#[derive(Default)]
pub struct Logo {
    texture: Option<egui::TextureHandle>,
    clicks: Vec<f64>,
    extra: bool,
}

impl Logo {
    /// A click at `time` (seconds).
    fn click(&mut self, time: f64) {
        self.clicks.retain(|earlier| time - earlier <= 15.0);
        self.clicks.push(time);
        if !self.extra && self.clicks.len() >= 5 {
            self.extra = true;
            self.texture = None;
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(96.0), egui::Sense::click());
        if response.clicked() {
            self.click(ui.input(|input| input.time));
        }
        let name = if self.extra { "Sheep".to_string() } else { crate::i18n::trf("about.logo", &[("product", PRODUCT)]) };
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(name));
        if self.texture.is_none() {
            if let Some(image) = if self.extra { extra_picture() } else { logo_picture() } {
                let options = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
                self.texture = Some(ui.ctx().load_texture("about-logo", image, options));
            }
        }
        if let Some(texture) = &self.texture {
            egui::Image::new(texture).paint_at(ui, rect);
        } else if self.extra {
            // no font here has the picture
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Baa!", egui::FontId::proportional(32.0), ui.visuals().text_color());
        }
    }
}

/// The picture of the window icon (`rust/resources`).
fn logo_picture() -> Option<egui::ColorImage> {
    let image = image::load_from_memory(include_bytes!("../../resources/layoutcraft-256.png")).ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw()))
}

/// An emoji as the system's emoji font draws it (the toolkit's own fonts lack it); `None` without such a font.
fn extra_picture() -> Option<egui::ColorImage> {
    let fonts = resvg::usvg::FontdbResolver::system();
    let resolvers = resvg::usvg::Resolvers { font: &fonts, ..Default::default() };
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='256' height='256'><text x='128' y='210' font-size='190' text-anchor='middle'>&#x1F411;</text></svg>";
    let tree = resvg::usvg::Tree::from_str(svg, &Default::default(), &resolvers).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(256, 256)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    let drawn = pixmap.data().chunks_exact(4).any(|pixel| pixel[3] > 0);
    drawn.then(|| egui::ColorImage::from_rgba_premultiplied([256, 256], pixmap.data()))
}

pub fn about_text() -> String {
    crate::i18n::trf("about.text", &[("version", env!("CARGO_PKG_VERSION"))])
}

#[cfg(test)]
fn about_english() -> String {
    format!(
        "A viewer and editor for drawings in the .vsdx format used by Visio. LayoutCraft is an independent project and is not affiliated with or endorsed by Microsoft. The drawing core is written in Rust; this is the native desktop application (version {}).\n\nFiles are opened and saved on your computer; the drawing is never uploaded.",
        env!("CARGO_PKG_VERSION")
    )
}

/// (group, rows of (keys, what it does)).
pub const SHORTCUTS: &[(&str, &[(&str, &str)])] = &[
    (
        "Editing",
        &[
            ("Ctrl+Z", "Undo"),
            ("Ctrl+Y or Ctrl+Shift+Z", "Redo"),
            ("Ctrl+X / Ctrl+C / Ctrl+V", "Cut / copy / paste"),
            ("Ctrl+D", "Duplicate"),
            ("Delete or Backspace", "Delete the selection"),
            ("F2 or Ctrl+E", "Edit the text of the selected shape"), ("Type", "Add to the text of the one selected shape"), ("F2 or Ctrl+Enter while editing", "Keep the text and return to the shape"), ("F7", "Spell check the text of the page"),
            ("Ctrl+S", "Save (over the opened file)"), ("Ctrl+T", "New tab (another drawing in the same window)"), ("Ctrl+P", "Print"), ("Ctrl+B / Ctrl+I / Ctrl+U", "Bold / italic / underline"), ("Ctrl+Shift+> / Ctrl+Shift+<", "Larger / smaller font"), ("Ctrl+Shift+L / C / R / J", "Align text left / centre / right / justify"),
        ],
    ),
    (
        "Shapes",
        &[
            ("Click, Shift+click", "Select, add to or remove from the selection"), ("Ctrl+click", "Add to or remove from the selection; follow a page link on the shape"),
            ("Drag a shape", "Move it"), ("Shift while dragging", "Move straight, across or up and down"),
            ("Drag a corner handle", "Resize it"),
            ("Ctrl+A", "Select all"), ("Tab / Shift+Tab", "Next / previous shape (a shape selected on the page)"),
            ("Arrow keys, with Shift", "Move the selection a small or a large step"),
        ],
    ),
    (
        "Arrange",
        &[
            ("Ctrl+G or Ctrl+Shift+G", "Group"),
            ("Ctrl+Shift+U", "Ungroup"),
            ("Ctrl+Shift+F / Ctrl+Shift+B", "Bring to front / send to back"),
            ("Ctrl+L / Ctrl+R", "Turn left / right"),
            ("Ctrl+H / Ctrl+J", "Flip horizontally / vertically"),
            ("Ctrl+Shift+M", "Lay out the page (opens the Lay out the page window)"),
        ],
    ),
    (
        "Tools",
        &[
            ("Ctrl+1", "Pointer tool"),
            ("Ctrl+2", "Text tool (draw a text box)"), ("Ctrl+Shift+1", "Connection point tool"), ("Ctrl+3", "Connector tool"),
            ("Ctrl+Shift+4", "Text block tool (move the text inside a shape)"),
            ("Ctrl+4 / Ctrl+5 / Ctrl+6 / Ctrl+7 / Ctrl+8 / Ctrl+9", "Draw with the pencil / freeform / line / arc / rectangle / ellipse"),
            ("Enter with a draw tool", "Place the chosen shape at the centre of the view (next to the selected shape and connected when one is selected)"), ("Ctrl+Shift+Enter", "Connect the selected shape to the next shape, or two selected shapes"),
        ],
    ),
    ("View", &[("Ctrl+F", "Find text on the page"), ("Ctrl+Tab / Ctrl+F6", "Next open tab"), ("Ctrl+Shift+Tab", "Previous open tab"), ("Alt+Q", "Search the commands"), ("Ctrl+K", "Hyperlinks of the selected shape"), ("Alt+Left", "Back to the page a page link came from"), ("F5, Esc", "Full screen, and leave it"), ("Page Down / Page Up (full screen)", "Next / previous page"), ("Alt+F9", "Snap and Attach"), ("F3", "Style settings of the selected shape, in the inspector"), ("F8", "Align buttons for the selected shapes, in the inspector"), ("F1", "This list of shortcuts"), ("Alt+F6 / Alt+Shift+F6", "Zoom in / out"), ("Ctrl+Shift+W", "Fit the page to the window"), ("Ctrl+Page Down / Ctrl+Page Up", "Next / previous page"), ("Ctrl+Plus / Ctrl+Minus", "Zoom in / out"), ("Mouse wheel, with Shift", "Scroll up and down, or sideways"), ("Ctrl+mouse wheel", "Zoom at the pointer"), ("Ctrl+Shift+click / right click", "Zoom in / out at the pointer"), ("Ctrl+Shift+drag", "Zoom into the box; with the right button, pan"), ("Drag the empty page", "Pan the page")]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_help_table_and_the_about_text_are_in_the_english_table() {
        let rows = SHORTCUTS.iter().flat_map(|(group, rows)| {
            let rows = rows.iter().flat_map(|(keys, what)| [(format!("helpkeys.{keys}"), keys.to_string()), (format!("help.{what}"), what.to_string())]);
            rows.chain([(format!("helpgroup.{group}"), group.to_string())])
        });
        let about = about_english().replace(env!("CARGO_PKG_VERSION"), "{version}");
        crate::i18n::assert_english_has(rows.chain([("about.text".to_string(), about)]));
    }

    #[test]
    fn the_table_lists_every_shortcut_the_app_handles() {
        let keys: Vec<&str> = SHORTCUTS.iter().flat_map(|(_, rows)| rows.iter().map(|(keys, _)| *keys)).collect();
        for handled in ["Ctrl+Z", "Ctrl+Y or Ctrl+Shift+Z", "Ctrl+X / Ctrl+C / Ctrl+V", "Ctrl+D", "Delete or Backspace", "F2 or Ctrl+E", "Ctrl+S", "Ctrl+P", "Ctrl+Shift+U", "Ctrl+L / Ctrl+R", "Ctrl+1", "Ctrl+Shift+W"] {
            assert!(keys.contains(&handled), "{handled} is listed");
        }
    }

    /// The manual (`docs/67-keyboard-shortcuts.md`) lists every row of the table the app shows, with the same words.
    #[test]
    fn the_keyboard_manual_has_every_row_of_the_table() {
        let manual = include_str!("../../../docs/67-keyboard-shortcuts.md");
        for (group, rows) in SHORTCUTS {
            assert!(manual.contains(&format!("## {group}")), "the manual has the group {group}");
            for (keys, what) in *rows {
                let row = format!("| {} | {} |", keys.replace('|', "\\|"), what.replace('|', "\\|"));
                assert!(manual.contains(&row), "the manual has the row {keys} / {what}");
            }
        }
    }

    #[test]
    fn about_names_the_product_and_the_privacy_line() {
        assert_eq!(PRODUCT, "LayoutCraft");
        assert!(about_text().contains("never uploaded") && about_text().contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn whats_new_takes_the_unreleased_notes_or_the_latest_release() {
        let sample = "# Changelog\n\n## Not released yet\n\n- First **change** with `code`.\n- Second change\n  continued here.\n\n## 1.0.0\n\n- Old.\n";
        assert_eq!(whats_new_notes(sample), ["First change with code.", "Second change continued here."]);
        let released = "# Changelog\n\n## Not released yet\n\n## 1.0.0\n\n- Old one.\n- Old two.\n";
        assert_eq!(whats_new_notes(released), ["Old one.", "Old two."]);
        assert!(whats_new_notes("# Changelog\n").is_empty());
        assert!(!whats_new_notes(CHANGELOG).is_empty(), "this build has notes");
    }
}
