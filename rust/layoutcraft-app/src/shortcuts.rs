//! Keyboard shortcuts that can be changed in File > Options (T3-11): the tool, arrange, text and view keys the app handles
//! through its shortcut tables. Editing keys handled inline elsewhere (Ctrl+C, Ctrl+V, Ctrl+Z, F2 ...) stay fixed and are not
//! listed here. Defaults are the documented keys; changes are kept in `shortcuts.txt` as `id=keys` lines, and a binding that
//! would repeat another one in this list is refused.
use std::collections::BTreeMap;

use eframe::egui;

/// A key combination: Ctrl / Shift / Alt and one key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: egui::Key,
}

impl Binding {
    pub const fn new(ctrl: bool, shift: bool, alt: bool, key: egui::Key) -> Self {
        Self { ctrl, shift, alt, key }
    }

    /// The modifiers handed to `InputState::consume_key`.
    pub fn modifiers(&self) -> egui::Modifiers {
        egui::Modifiers { alt: self.alt, ctrl: self.ctrl, shift: self.shift, mac_cmd: false, command: false }
    }

    /// How many of Ctrl / Shift / Alt the binding holds (for checking the more specific bindings first).
    pub fn specificity(&self) -> u8 {
        u8::from(self.ctrl) + u8::from(self.shift) + u8::from(self.alt)
    }

    /// The binding as it is written and kept: `Ctrl+Shift+W`, `Alt+F6`, `Ctrl+Shift+>` ...
    pub fn display(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        let key = match self.key {
            egui::Key::Period => ">".to_string(),
            egui::Key::Comma => "<".to_string(),
            other => other.symbol_or_name().to_string(),
        };
        parts.push(key);
        parts.join("+")
    }

    /// Read a binding such as `Ctrl+Shift+W` (the modifiers in any order; `>` and `<` as the manual writes them).
    pub fn parse(text: &str) -> Option<Self> {
        let mut rest = text.trim();
        let (mut ctrl, mut shift, mut alt) = (false, false, false);
        loop {
            let lower = rest.to_ascii_lowercase();
            if let Some(after) = lower.strip_prefix("ctrl+") {
                ctrl = true;
                rest = &rest[rest.len() - after.len()..];
            } else if let Some(after) = lower.strip_prefix("alt+") {
                alt = true;
                rest = &rest[rest.len() - after.len()..];
            } else if let Some(after) = lower.strip_prefix("shift+") {
                shift = true;
                rest = &rest[rest.len() - after.len()..];
            } else {
                break;
            }
        }
        let key = match rest {
            ">" => egui::Key::Period,
            "<" => egui::Key::Comma,
            other => egui::Key::from_name(other)?,
        };
        Some(Self { ctrl, shift, alt, key })
    }
}

/// One command whose shortcut can be changed: its stable id, its group, what it does and its default binding.
pub struct Shortcut {
    pub id: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub default: Binding,
}

impl Shortcut {
    /// What it does, as shown.
    pub fn name(&self) -> String {
        crate::i18n::named("shortcut", self.id, self.label)
    }
}

/// A group of shortcuts as shown.
pub fn group_title(group: &str) -> String {
    crate::i18n::named("shortcutgroup", group, group)
}

/// The editable shortcuts, in the order the groups are listed. Key names follow egui's `Key::name` (Num1, PageDown, Period ...).
pub const SHORTCUTS: &[Shortcut] = &[
    Shortcut { id: "tool.select", group: "Tools", label: "Pointer tool", default: Binding::new(true, false, false, egui::Key::Num1) },
    Shortcut { id: "tool.text", group: "Tools", label: "Text tool (draws a text box)", default: Binding::new(true, false, false, egui::Key::Num2) },
    Shortcut { id: "tool.connector", group: "Tools", label: "Connector tool", default: Binding::new(true, false, false, egui::Key::Num3) },
    Shortcut { id: "tool.pencil", group: "Tools", label: "Pencil tool", default: Binding::new(true, false, false, egui::Key::Num4) },
    Shortcut { id: "tool.freeform", group: "Tools", label: "Freeform tool", default: Binding::new(true, false, false, egui::Key::Num5) },
    Shortcut { id: "tool.line", group: "Tools", label: "Line tool", default: Binding::new(true, false, false, egui::Key::Num6) },
    Shortcut { id: "tool.arc", group: "Tools", label: "Arc tool", default: Binding::new(true, false, false, egui::Key::Num7) },
    Shortcut { id: "tool.rectangle", group: "Tools", label: "Rectangle tool", default: Binding::new(true, false, false, egui::Key::Num8) },
    Shortcut { id: "tool.ellipse", group: "Tools", label: "Ellipse tool", default: Binding::new(true, false, false, egui::Key::Num9) },
    Shortcut { id: "tool.connectionPoint", group: "Tools", label: "Connection point tool", default: Binding::new(true, true, false, egui::Key::Num1) },
    Shortcut { id: "tool.textBlock", group: "Tools", label: "Text block tool", default: Binding::new(true, true, false, egui::Key::Num4) },
    Shortcut { id: "arrange.group", group: "Arrange", label: "Group", default: Binding::new(true, false, false, egui::Key::G) },
    Shortcut { id: "arrange.ungroup", group: "Arrange", label: "Ungroup", default: Binding::new(true, true, false, egui::Key::U) },
    Shortcut { id: "arrange.front", group: "Arrange", label: "Bring to front", default: Binding::new(true, true, false, egui::Key::F) },
    Shortcut { id: "arrange.back", group: "Arrange", label: "Send to back", default: Binding::new(true, true, false, egui::Key::B) },
    Shortcut { id: "arrange.rotateLeft", group: "Arrange", label: "Rotate left", default: Binding::new(true, false, false, egui::Key::L) },
    Shortcut { id: "arrange.rotateRight", group: "Arrange", label: "Rotate right", default: Binding::new(true, false, false, egui::Key::R) },
    Shortcut { id: "arrange.flipH", group: "Arrange", label: "Flip horizontally", default: Binding::new(true, false, false, egui::Key::H) },
    Shortcut { id: "arrange.flipV", group: "Arrange", label: "Flip vertically", default: Binding::new(true, false, false, egui::Key::J) },
    Shortcut { id: "arrange.autoLayout", group: "Arrange", label: "Auto layout of the page", default: Binding::new(true, true, false, egui::Key::M) },
    Shortcut { id: "text.bold", group: "Text", label: "Bold", default: Binding::new(true, false, false, egui::Key::B) },
    Shortcut { id: "text.italic", group: "Text", label: "Italic", default: Binding::new(true, false, false, egui::Key::I) },
    Shortcut { id: "text.underline", group: "Text", label: "Underline", default: Binding::new(true, false, false, egui::Key::U) },
    Shortcut { id: "text.alignLeft", group: "Text", label: "Align text left", default: Binding::new(true, true, false, egui::Key::L) },
    Shortcut { id: "text.alignCenter", group: "Text", label: "Align text centre", default: Binding::new(true, true, false, egui::Key::C) },
    Shortcut { id: "text.alignRight", group: "Text", label: "Align text right", default: Binding::new(true, true, false, egui::Key::R) },
    Shortcut { id: "text.alignJustify", group: "Text", label: "Justify text", default: Binding::new(true, true, false, egui::Key::J) },
    Shortcut { id: "text.larger", group: "Text", label: "Larger font", default: Binding::new(true, true, false, egui::Key::Period) },
    Shortcut { id: "text.smaller", group: "Text", label: "Smaller font", default: Binding::new(true, true, false, egui::Key::Comma) },
    Shortcut { id: "view.fit", group: "View", label: "Fit the page to the window", default: Binding::new(true, true, false, egui::Key::W) },
    Shortcut { id: "view.nextPage", group: "View", label: "Next page", default: Binding::new(true, false, false, egui::Key::PageDown) },
    Shortcut { id: "view.previousPage", group: "View", label: "Previous page", default: Binding::new(true, false, false, egui::Key::PageUp) },
    Shortcut { id: "view.find", group: "View", label: "Find text on the page", default: Binding::new(true, false, false, egui::Key::F) },
    Shortcut { id: "view.hyperlink", group: "View", label: "Hyperlinks of the selected shape", default: Binding::new(true, false, false, egui::Key::K) },
    Shortcut { id: "view.styleSettings", group: "View", label: "Style settings in the inspector", default: Binding::new(false, false, false, egui::Key::F3) },
    Shortcut { id: "view.fullScreen", group: "View", label: "Full screen", default: Binding::new(false, false, false, egui::Key::F5) },
    Shortcut { id: "view.alignButtons", group: "View", label: "Align buttons in the inspector", default: Binding::new(false, false, false, egui::Key::F8) },
    Shortcut { id: "view.snapDialog", group: "View", label: "Snap and Attach window", default: Binding::new(false, false, true, egui::Key::F9) },
    Shortcut { id: "view.spellCheck", group: "View", label: "Spell check the page", default: Binding::new(false, false, false, egui::Key::F7) },
    Shortcut { id: "view.shortcuts", group: "View", label: "This list of shortcuts", default: Binding::new(false, false, false, egui::Key::F1) },
    Shortcut { id: "view.zoomIn", group: "View", label: "Zoom in", default: Binding::new(false, false, true, egui::Key::F6) },
    Shortcut { id: "view.zoomOut", group: "View", label: "Zoom out", default: Binding::new(false, true, true, egui::Key::F6) },
];

/// The shortcut with `id`, its default binding and its label.
pub fn find(id: &str) -> Option<&'static Shortcut> {
    SHORTCUTS.iter().find(|shortcut| shortcut.id == id)
}

/// The groups in the order they are listed, each with its shortcuts.
pub fn groups() -> Vec<(&'static str, Vec<&'static Shortcut>)> {
    let mut out: Vec<(&'static str, Vec<&'static Shortcut>)> = Vec::new();
    for shortcut in SHORTCUTS {
        if let Some((_, rows)) = out.iter_mut().find(|(group, _)| *group == shortcut.group) {
            rows.push(shortcut);
        } else {
            out.push((shortcut.group, vec![shortcut]));
        }
    }
    out
}

/// The shortcut bindings in use: the defaults with the person's changes from `shortcuts.txt` over them.
#[derive(Clone, Default)]
pub struct ShortcutMap {
    custom: BTreeMap<String, Binding>,
}

impl ShortcutMap {
    /// The binding of `id` now (the default when it was not changed).
    pub fn binding(&self, id: &str) -> Option<Binding> {
        if let Some(changed) = self.custom.get(id) {
            return Some(changed.clone());
        }
        find(id).map(|shortcut| shortcut.default.clone())
    }

    /// Whether `id` was changed from its default.
    pub fn is_custom(&self, id: &str) -> bool {
        self.custom.contains_key(id)
    }

    /// Takes the key of `id` from the input when it was pressed this frame.
    pub fn consume(&self, input: &mut egui::InputState, id: &str) -> bool {
        match self.binding(id) {
            Some(binding) => input.consume_key(binding.modifiers(), binding.key),
            None => false,
        }
    }

    /// Sets `id` to `binding`; a binding equal to the default is no change (so it is not kept in `shortcuts.txt`).
    pub fn set(&mut self, id: &str, binding: Binding) {
        let default = find(id).map(|shortcut| shortcut.default.clone());
        if default.as_ref() == Some(&binding) {
            self.custom.remove(id);
        } else if default.is_some() {
            self.custom.insert(id.to_string(), binding);
        }
    }

    /// Puts one shortcut back to its default.
    pub fn reset(&mut self, id: &str) {
        self.custom.remove(id);
    }

    /// Puts every shortcut back to its default.
    pub fn reset_all(&mut self) {
        self.custom.clear();
    }

    /// The label of another shortcut in the list that already uses `binding`, if any.
    pub fn conflict(&self, id: &str, binding: &Binding) -> Option<String> {
        SHORTCUTS.iter().find(|other| other.id != id && self.binding(other.id).as_ref() == Some(binding)).map(Shortcut::name)
    }

    /// The changes as the lines of `shortcuts.txt`: `id=keys`, one per changed shortcut, in list order.
    pub fn save_text(&self) -> String {
        let mut out = String::new();
        for shortcut in SHORTCUTS {
            if let Some(binding) = self.custom.get(shortcut.id) {
                out.push_str(&format!("{}={}\n", shortcut.id, binding.display()));
            }
        }
        out
    }

    /// Read the changes from `shortcuts.txt`; unknown ids and unreadable keys are left at their defaults.
    pub fn load(&mut self, text: &str) {
        self.custom.clear();
        for line in text.lines() {
            let Some((id, keys)) = line.trim().split_once('=') else { continue };
            let (Some(binding), Some(_)) = (Binding::parse(keys), find(id.trim())) else { continue };
            self.set(id.trim(), binding);
        }
    }
}

/// A key captured for a shortcut: needs Ctrl or Alt (a plain key or Shift-only types text), then checked against the list.
pub fn captured_binding(modifiers: egui::Modifiers, key: egui::Key) -> Result<Binding, String> {
    if !modifiers.ctrl && !modifiers.alt {
        return Err("A shortcut needs Ctrl or Alt (a plain key or Shift+key types text).".to_string());
    }
    Ok(Binding { ctrl: modifiers.ctrl, shift: modifiers.shift, alt: modifiers.alt, key })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bindings_are_written_and_read_back() {
        for shortcut in SHORTCUTS {
            let shown = shortcut.default.display();
            assert_eq!(Binding::parse(&shown), Some(shortcut.default.clone()), "{shown}");
        }
        assert_eq!(Binding::parse("Shift+Ctrl+W"), Binding::parse("Ctrl+Shift+W"), "modifier order does not matter");
        assert!(Binding::parse("NotAKey").is_none() && Binding::parse("Ctrl+").is_none());
        assert_eq!(Binding::parse("Ctrl+Shift+>"), Some(Binding::new(true, true, false, egui::Key::Period)));
        assert_eq!(Binding::new(true, true, false, egui::Key::Period).display(), "Ctrl+Shift+>");
        assert_eq!(Binding::new(false, true, true, egui::Key::F6).display(), "Alt+Shift+F6");
    }

    #[test]
    fn every_default_is_unique_and_ids_are_distinct() {
        assert!(SHORTCUTS.len() >= 30);
        for (index, shortcut) in SHORTCUTS.iter().enumerate() {
            for other in &SHORTCUTS[index + 1..] {
                assert_ne!(shortcut.id, other.id, "id {}", shortcut.id);
                assert_ne!(shortcut.default, other.default, "{} and {} share {}", shortcut.label, other.label, shortcut.default.display());
            }
        }
        assert_eq!(groups().iter().map(|(group, _)| *group).collect::<Vec<_>>(), ["Tools", "Arrange", "Text", "View"]);
    }

    #[test]
    fn changes_are_kept_loaded_reset_and_conflicts_are_refused() {
        let mut map = ShortcutMap::default();
        let custom = Binding::new(true, false, false, egui::Key::W);
        assert_eq!(map.conflict("view.fit", &Binding::new(true, true, false, egui::Key::W)), None, "its own binding is no conflict");
        assert_eq!(map.conflict("view.fit", &Binding::new(true, false, false, egui::Key::F)), Some("Find text on the page".to_string()));
        map.set("view.fit", custom.clone());
        assert!(map.is_custom("view.fit") && map.binding("view.fit") == Some(custom.clone()));
        let text = map.save_text();
        assert_eq!(text, "view.fit=Ctrl+W\n");
        let mut loaded = ShortcutMap::default();
        loaded.load(&text);
        assert_eq!(loaded.binding("view.fit"), Some(custom.clone()));
        // unknown lines are ignored; defaults are not saved; reset puts the default back
        loaded.load("view.fit=Ctrl+W\nnope=Ctrl+Q\nview.find=BadKey\n");
        assert!(!loaded.is_custom("view.find"));
        loaded.reset("view.fit");
        assert!(!loaded.is_custom("view.fit") && loaded.binding("view.fit") == Some(find("view.fit").unwrap().default.clone()));
        loaded.set("view.fit", custom);
        loaded.reset_all();
        assert_eq!(loaded.save_text(), "");
    }

    #[test]
    fn a_captured_key_needs_ctrl_or_alt() {
        assert!(captured_binding(egui::Modifiers::NONE, egui::Key::K).is_err());
        assert!(captured_binding(egui::Modifiers::SHIFT, egui::Key::K).is_err());
        let binding = captured_binding(egui::Modifiers::CTRL, egui::Key::K).unwrap();
        assert_eq!(binding, Binding::new(true, false, false, egui::Key::K));
        let binding = captured_binding(egui::Modifiers::ALT | egui::Modifiers::SHIFT, egui::Key::F6).unwrap();
        assert_eq!(binding.display(), "Alt+Shift+F6");
    }

    #[test]
    fn every_shortcut_name_is_in_the_english_table() {
        crate::i18n::assert_english_has(SHORTCUTS.iter().flat_map(|shortcut| {
            [(format!("shortcut.{}", shortcut.id), shortcut.label.to_string()), (format!("shortcutgroup.{}", shortcut.group), shortcut.group.to_string())]
        }));
    }
}
