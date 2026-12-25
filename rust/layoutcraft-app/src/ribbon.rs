//! The ribbon as DATA (docs/34, step N3.1; docs/71, stage 6): the tabs, groups and commands (`ribbon-web.json`, the data of the app now: it was
//! dumped from the JavaScript shell's ribbon once, and is edited by hand since the shell was removed), the icon files (`assets/icons`, embedded
//! by `ribbon_icons.rs`) and the map from a command id to what the app can do with it today. The ids are the shell's and stay as they are.
use std::collections::BTreeMap;

use serde::Deserialize;

include!("ribbon_icons.rs");

const WEB_RIBBON: &str = include_str!("ribbon-web.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Tab {
    pub name: String,
    #[serde(default)]
    pub note: Option<String>,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Group {
    pub name: String,
    pub items: Vec<Item>,
}

/// A command id, or a drop-down menu holding several ids (the web puts them behind one button; the native ribbon lists them in the group).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Item {
    Command { id: String },
    Menu {
        #[allow(dead_code)] // the drop-down label of the web; the native ribbon lists the commands in the group
        menu: String,
        ids: Vec<String>,
    },
}

#[derive(Debug, Deserialize)]
struct Dump {
    tabs: Vec<Tab>,
    icons: BTreeMap<String, String>,
}

/// The ribbon: its tabs and the icon file name of each command id.
pub struct Ribbon {
    pub tabs: Vec<Tab>,
    pub icons: BTreeMap<String, String>,
}

impl Ribbon {
    pub fn load() -> Self {
        let dump: Dump = serde_json::from_str(WEB_RIBBON).expect("ribbon-web.json is valid");
        Self { tabs: dump.tabs, icons: dump.icons }
    }

    /// The web's ribbon as the desktop app groups it: on the Design tab the border commands are one drop-down in the
    /// Backgrounds group, View > Show has a switch for the app's own right-hand panel, and commands the app does not have
    /// are left out (with the groups and drop-downs that held nothing else); a tab left empty says why.
    pub fn for_desktop() -> Self {
        let mut ribbon = Self::load();
        if let Some(design) = ribbon.tabs.iter_mut().find(|tab| tab.name == "Design") {
            let borders = design.groups.iter().position(|group| group.name == "Borders & Titles");
            if let Some(at) = borders {
                if design.groups.iter().any(|group| group.name == "Backgrounds") {
                    let borders = design.groups.remove(at);
                    let ids = borders.items.iter().filter_map(|item| match item {
                        Item::Command { id } => Some(id.clone()),
                        Item::Menu { .. } => None,
                    });
                    let menu = Item::Menu { menu: borders.name.clone(), ids: ids.collect() };
                    if let Some(backgrounds) = design.groups.iter_mut().find(|group| group.name == "Backgrounds") {
                        backgrounds.items.insert(0, menu);
                        backgrounds.items.insert(1, Item::Command { id: "backgroundPage".to_string() });
                    }
                }
            }
        }
        if let Some(insert) = ribbon.tabs.iter_mut().find(|tab| tab.name == "Insert") {
            let at = insert.groups.iter().position(|group| group.name == "Links").unwrap_or(insert.groups.len());
            insert.groups.insert(
                at,
                Group {
                    name: "Diagram Parts".to_string(),
                    items: vec![
                        Item::Command { id: "insertContainer".to_string() },
                        Item::Command { id: "insertTable".to_string() },
                        Item::Command { id: "addCallout".to_string() },
                        Item::Command { id: "makeList".to_string() },
                    ],
                },
            );
            insert.groups.insert(at + 1, Group { name: "Layout".to_string(), items: vec![Item::Command { id: "autoLayout".to_string() }] });
        }
        let tools = ribbon.tabs.iter_mut().find(|tab| tab.name == "Home").and_then(|tab| tab.groups.iter_mut().find(|group| group.name == "Tools"));
        if let Some(tools) = tools {
            // the two point commands share one drop-down, first in the group: that pairs the buttons into the narrowest columns,
            // and Home fits a 1920 wide window (the drawing tools are on the Draw tab)
            let points: Vec<String> = ["editPointsBtn", "fitCurveBtn"].into_iter().filter(|id| tools.items.iter().any(|item| matches!(item, Item::Command { id: have } if have == id))).map(str::to_string).collect();
            tools.items.retain(|item| !matches!(item, Item::Command { id } if points.contains(id)));
            if !points.is_empty() {
                tools.items.insert(0, Item::Menu { menu: "Points".to_string(), ids: points });
            }
            tools.items.push(Item::Command { id: "textBlockTool".to_string() });
        }
        let editing = ribbon.tabs.iter_mut().find(|tab| tab.name == "Home").and_then(|tab| tab.groups.iter_mut().find(|group| group.name == "Editing"));
        if let Some(editing) = editing {
            editing.items.push(Item::Command { id: "selectMenu".to_string() });
        }
        let arrange = ribbon.tabs.iter_mut().find(|tab| tab.name == "Home").and_then(|tab| tab.groups.iter_mut().find(|group| group.name == "Arrange"));
        if let Some(arrange) = arrange {
            arrange.items.push(Item::Command { id: "tidySpacing".to_string() });
        }
        let show = ribbon.tabs.iter_mut().find(|tab| tab.name == "View").and_then(|tab| tab.groups.iter_mut().find(|group| group.name == "Show"));
        if let Some(show) = show {
            show.items.push(Item::Command { id: "paneInspector".to_string() });
        }
        for tab in &mut ribbon.tabs {
            for group in &mut tab.groups {
                group.items.retain_mut(|item| match item {
                    Item::Command { id } => is_built(id),
                    Item::Menu { ids, .. } => {
                        ids.retain(|id| is_built(id));
                        !ids.is_empty()
                    }
                });
            }
            tab.groups.retain(|group| !group.items.is_empty());
        }
        ribbon
    }
}

/// Leave out the commands `hidden` (the Options window's choice), with the menus and groups that held nothing else.
impl Ribbon {
    pub fn hide(&mut self, hidden: &std::collections::BTreeSet<String>) {
        for tab in &mut self.tabs {
            for group in &mut tab.groups {
                group.items.retain_mut(|item| match item {
                    Item::Command { id } => !hidden.contains(id),
                    Item::Menu { ids, .. } => {
                        ids.retain(|id| !hidden.contains(id));
                        !ids.is_empty()
                    }
                });
            }
            tab.groups.retain(|group| !group.items.is_empty());
        }
    }
}

/// The everyday commands the simplified ribbon keeps (about twenty), with their ids as on the full ribbon.
pub const SIMPLIFIED_COMMANDS: [&str; 23] = [
    "newBtn", "file", "exportBtn", "paste", "copy", "cut", "dup", "del", "connectTool", "handTool", "p:fontFamily", "p:fontSize", "p:bold", "p:fillColor", "p:lineColor", "findBtn", "insertPicture", "insertTextBox", "spellCheck", "showRulers", "showGrid", "fit", "zoom100",
];

/// Leave out every command not in `SIMPLIFIED_COMMANDS`, with the menus, groups and tabs that hold nothing else (opt-in
/// simplified ribbon, T3-11; the full ribbon comes back by clearing the choice).
impl Ribbon {
    pub fn simplify(&mut self) {
        for tab in &mut self.tabs {
            for group in &mut tab.groups {
                group.items.retain_mut(|item| match item {
                    Item::Command { id } => SIMPLIFIED_COMMANDS.contains(&id.as_str()),
                    Item::Menu { ids, .. } => {
                        ids.retain(|id| SIMPLIFIED_COMMANDS.contains(&id.as_str()));
                        !ids.is_empty()
                    }
                });
            }
            tab.groups.retain(|group| !group.items.is_empty());
        }
        self.tabs.retain(|tab| !tab.groups.is_empty());
    }
}

/// Whether the app does something with a web command id: a native command, or a control it draws itself.
pub fn is_built(id: &str) -> bool {
    native(id).is_some()
        || matches!(
            id,
            "drawTools" | "selectMenu" | "gridStep" | "themeGallery" | "variantGallery" | "paletteSel" | "zl" | "designOrientation" | "designSize" | "pageTools" | "p:bold" | "p:strike" | "p:alignL" | "p:indLeft" | "p:lineSp" | "p:fontSize" | "p:fontFamily" | "p:fillColor" | "p:lineColor" | "p:shadow"
        )
}

/// The built commands whose name or group holds every word of `query`, as (tab, group, command id), each command once;
/// those whose name starts with the query come first. When no command holds the words as typed, the commands with a word that is one typo away
/// from each query word (a letter more, less, different or two letters swapped; words of four letters or more) are listed instead.
pub fn search(ribbon: &Ribbon, query: &str) -> Vec<(String, String, String)> {
    let query = query.trim().to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut found: Vec<(bool, String, String, String)> = Vec::new();
    for tab in &ribbon.tabs {
        for group in &tab.groups {
            let ids = group.items.iter().flat_map(|item| match item {
                Item::Command { id } => std::slice::from_ref(id),
                Item::Menu { ids, .. } => ids.as_slice(),
            });
            for id in ids {
                let name = label(id).to_lowercase();
                let text = format!("{name} {}", group_title(&group.name).to_lowercase());
                if !words.is_empty() && is_built(id) && words.iter().all(|word| text.contains(word)) && !found.iter().any(|(.., other)| other == id) {
                    found.push((!name.starts_with(&query), tab.name.clone(), group.name.clone(), id.clone()));
                }
            }
        }
    }
    found.sort_by_key(|(later, ..)| *later);
    if found.is_empty() && words.iter().any(|word| word.chars().count() >= 4) {
        for tab in &ribbon.tabs {
            for group in &tab.groups {
                let ids = group.items.iter().flat_map(|item| match item {
                    Item::Command { id } => std::slice::from_ref(id),
                    Item::Menu { ids, .. } => ids.as_slice(),
                });
                for id in ids {
                    let text = format!("{} {}", label(id).to_lowercase(), group_title(&group.name).to_lowercase());
                    let near = |word: &&str| text.contains(word) || (word.chars().count() >= 4 && text.split(|c: char| !c.is_alphanumeric()).any(|have| one_typo_apart(word, have)));
                    if is_built(id) && words.iter().all(near) && !found.iter().any(|(.., other)| other == id) {
                        found.push((true, tab.name.clone(), group.name.clone(), id.clone()));
                    }
                }
            }
        }
    }
    found.into_iter().map(|(_, tab, group, id)| (tab, group, id)).collect()
}

/// Whether `a` and `b` differ by one letter more, less or different, or by two letters swapped (not equal).
fn one_typo_apart(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a == b || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (rest_a, rest_b) = (&a[common..], &b[common..]);
    match (rest_a.len(), rest_b.len()) {
        (n, m) if n == m && n >= 2 && rest_a[0] == rest_b[1] && rest_a[1] == rest_b[0] && rest_a[2..] == rest_b[2..] => true,
        (n, m) if n == m => rest_a[1..] == rest_b[1..],
        (n, m) if n + 1 == m => rest_a == &rest_b[1..],
        _ => rest_a[1..] == *rest_b,
    }
}

/// The commands that switch something on or off, drawn as check boxes.
/// The key tip letter of each ribbon tab, in the tabs' order: the letters Visio shows for its own tabs (File F, Home H, Insert N, Draw D, Design G,
/// Data A, Process P, Review R, View W, Help Y), and for a tab it does not know the first letter of its name that no other tab has taken. Q stays free
/// for the command search (Alt+Q). Never two tabs with one letter.
pub fn key_tip_letters(names: &[&str]) -> Vec<char> {
    let known = |name: &str| match name {
        "File" => Some('F'),
        "Home" => Some('H'),
        "Insert" => Some('N'),
        "Draw" => Some('D'),
        "Design" => Some('G'),
        "Data" => Some('A'),
        "Process" => Some('P'),
        "Review" => Some('R'),
        "View" => Some('W'),
        "Help" => Some('Y'),
        _ => None,
    };
    let mut taken: Vec<char> = vec!['Q'];
    let mut out: Vec<Option<char>> = names.iter().map(|name| known(name)).collect();
    taken.extend(out.iter().flatten());
    for (letter, name) in out.iter_mut().zip(names) {
        if letter.is_none() {
            let pick = name.chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase()).chain('A'..='Z').find(|c| !taken.contains(c));
            if let Some(c) = pick {
                taken.push(c);
            }
            *letter = pick;
        }
    }
    out.into_iter().map(|l| l.unwrap_or(' ')).collect()
}

/// The second-level key tip letters for the native command buttons of `tab`, in order: each command takes the first letter of its
/// name that no other command on the tab has taken, else a later letter of its name, else the first free letter. Q stays free for
/// the command search. Commands behind a drop-down menu (an `Item::Menu`) are not listed: their menu button has no letter of its
/// own. Never two commands with one letter.
pub fn command_key_tip_letters(tab: &Tab) -> Vec<(String, char)> {
    let mut ids: Vec<&str> = Vec::new();
    for group in &tab.groups {
        for item in &group.items {
            if let Item::Command { id } = item {
                if native(id).is_some() && !ids.contains(&id.as_str()) {
                    ids.push(id);
                }
            }
        }
    }
    let mut taken = vec!['Q'];
    let mut out = Vec::new();
    for id in ids {
        let letters: Vec<char> = label(id).chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase()).collect();
        let pick = letters.first().copied().filter(|c| !taken.contains(c)).or_else(|| letters.iter().copied().find(|c| !taken.contains(c))).or_else(|| ('A'..='Z').find(|c| !taken.contains(c)));
        if let Some(letter) = pick {
            taken.push(letter);
            out.push((id.to_string(), letter));
        }
    }
    out
}

/// The second-level key tip letters for the quick access toolbar commands, avoiding the letters of `tab` (and Q for the search).
/// A command that is also on the tab keeps the tab's letter, so one command never shows two letters.
pub fn qat_key_tip_letters(ids: &[String], tab: &[(String, char)]) -> Vec<(String, char)> {
    let mut used: Vec<char> = tab.iter().map(|(_, letter)| *letter).collect();
    used.push('Q');
    let mut out = Vec::new();
    for id in ids {
        if native(id).is_none() {
            continue;
        }
        if let Some(letter) = tab.iter().find(|(known, _)| known == id).map(|(_, letter)| *letter) {
            out.push((id.clone(), letter));
            continue;
        }
        let letters: Vec<char> = label(id).chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase()).collect();
        let pick = letters.first().copied().filter(|c| !used.contains(c)).or_else(|| letters.iter().copied().find(|c| !used.contains(c))).or_else(|| ('A'..='Z').find(|c| !used.contains(c)));
        if let Some(letter) = pick {
            used.push(letter);
            out.push((id.clone(), letter));
        }
    }
    out
}

/// The key tip letters for a list of command labels (the File page entries): each label takes the first letter of its first word
/// that no earlier label took, then a later word's first letter, then any free letter of the label, then the first free A..Z.
/// Q stays free for the command search.
pub fn label_key_tip_letters(labels: &[&str]) -> Vec<char> {
    let mut taken = vec!['Q'];
    labels
        .iter()
        .map(|label| {
            let initials: Vec<char> = label.split_whitespace().filter_map(|word| word.chars().find(|c| c.is_alphabetic()).map(|c| c.to_ascii_uppercase())).collect();
            let letters: Vec<char> = label.chars().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase()).collect();
            let pick = initials.iter().copied().find(|c| !taken.contains(c)).or_else(|| letters.iter().copied().find(|c| !taken.contains(c))).or_else(|| ('A'..='Z').find(|c| !taken.contains(c))).unwrap_or(' ');
            taken.push(pick);
            pick
        })
        .collect()
}

pub fn is_check(id: &str) -> bool {
    matches!(id, "paneInspector" | "showRulers" | "showGrid" | "showGuides" | "snapGrid" | "snapShapes" | "snapGuides" | "autoConnectToggle" | "lockShape" | "textBlockTool" | "showBreaks")
}

/// The SVG text of an icon file (without the `.svg`), drawn in `color` instead of the files' black.
pub fn icon_svg(name: &str, color: &str) -> Option<String> {
    ICON_SVGS.iter().find(|(file, _)| *file == name).map(|(_, svg)| svg.replace("stroke=\"#000\"", &format!("stroke=\"{color}\"")))
}

// ---- the layout of a group, as the web ribbon does it (web/shell.html: `.rgitems{display:grid;grid-auto-flow:column;grid-template-rows:repeat(2,auto)}`) ----

/// Below this window width (logical px) the buttons that have an icon and a text show only the icon (the web's compact mode, `@media (max-width:1750px)`).
pub const COMPACT_BELOW: f32 = 1750.0;

pub fn is_compact(width: f32) -> bool {
    width < COMPACT_BELOW
}

/// From this window width on, Home shows the Font and Paragraph controls in the ribbon instead of behind a drop-down.
pub const UNFOLD_FROM: f32 = 1500.0;
/// Below this window width the unfolded Home tab shows its other small commands as icons only, to make room.
pub const UNFOLDED_COMPACT_BELOW: f32 = 1900.0;

/// The rows of command ids of a menu that is laid out in the ribbon of a window `width` wide; `None` = it stays a drop-down.
pub fn unfolded(menu: &str, width: f32) -> Option<&'static [&'static [&'static str]]> {
    if width < UNFOLD_FROM {
        return None;
    }
    match menu {
        "Font" => Some(&[&["p:fontFamily", "p:fontSize"], &["p:bold", "p:strike"]]),
        "Paragraph" => Some(&[&["p:alignL"], &["p:indLeft", "p:lineSp"]]),
        _ => None,
    }
}

/// The size of the ribbon's command area, chosen in File > Options (kept in `ribbon-size.txt`). Normal (the default) is
/// tighter than the ribbon used to be, with smaller buttons and icons; Small leaves the most room for the drawing and Large
/// is roomier.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RibbonSize {
    Small,
    Normal,
    Large,
}

impl Default for RibbonSize {
    fn default() -> Self {
        Self::Normal
    }
}

impl RibbonSize {
    pub const ALL: [RibbonSize; 3] = [Self::Small, Self::Normal, Self::Large];
    pub fn label(self) -> String {
        match self {
            Self::Small => crate::i18n::tr("ribbonsize.small"),
            Self::Normal => crate::i18n::tr("ribbonsize.normal"),
            Self::Large => crate::i18n::tr("ribbonsize.large"),
        }
    }
    pub fn stored(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Normal => "normal",
            Self::Large => "large",
        }
    }
    pub fn parse(text: &str) -> Self {
        match text.trim().to_ascii_lowercase().as_str() {
            "small" => Self::Small,
            "large" => Self::Large,
            _ => Self::Normal,
        }
    }
    /// The height of a group's commands: a large button, or two small ones above each other.
    pub fn items_height(self) -> f32 {
        match self {
            Self::Small => 52.0,
            Self::Normal => 58.0,
            Self::Large => 68.0,
        }
    }
    /// The side of a large button's icon.
    pub fn large_icon(self) -> f32 {
        match self {
            Self::Small => 18.0,
            Self::Normal => 22.0,
            Self::Large => 28.0,
        }
    }
    /// The gap between a large button's icon and its name.
    pub fn large_gap(self) -> f32 {
        match self {
            Self::Small => 0.0,
            Self::Normal => 0.0,
            Self::Large => 2.0,
        }
    }
    /// The room under the items for the group's name.
    pub fn label_height(self) -> f32 {
        match self {
            Self::Small => 12.0,
            Self::Normal => 12.0,
            Self::Large => 14.0,
        }
    }
    /// The vertical gap between the items and the group's name.
    pub fn group_spacing(self) -> f32 {
        match self {
            Self::Small => 0.5,
            Self::Normal => 1.0,
            Self::Large => 2.0,
        }
    }
    /// The height of the ribbon tabs.
    pub fn tab_height(self) -> f32 {
        match self {
            Self::Small => 20.0,
            Self::Normal => 22.0,
            Self::Large => 24.0,
        }
    }
}

/// The commands shown large (icon over name, the full height of the group): the main command of a group.
pub fn is_large(id: &str) -> bool {
    matches!(id, "paste" | "pageSetup" | "pageAdd" | "changeShapeBtn" | "insertHyperlink" | "insertTextBox" | "dataBtn" | "checkDiagram" | "checkProcess" | "simulateProcess" | "bpmnDocs" | "bpmnProps" | "bpmnPerformers" | "bpmnCalendars" | "spellCheck" | "newComment" | "reportBtn" | "fullScreen" | "newBtn" | "exportBtn" | "docPropsBtn")
}

/// The columns of a group, as lists of cell indices: a large cell has a column to itself, small cells go two to a column,
/// the first on top. The order of the cells is kept.
pub fn columns(large: &[bool]) -> Vec<Vec<usize>> {
    let mut columns: Vec<Vec<usize>> = Vec::new();
    for (index, is_large) in large.iter().enumerate() {
        match columns.last_mut() {
            Some(column) if !is_large && column.len() == 1 && !large[column[0]] => column.push(index),
            _ => columns.push(vec![index]),
        }
    }
    columns
}

/// What the native app does for a web command id (the ids of `ribbon.js`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Native {
    /// show or hide the right-hand panel
    Inspector,
    /// a new container round the selected shapes
    InsertContainer,
    /// straighten and evenly space the selected shapes
    Tidy,
    /// put a picture file on the page
    InsertPicture,
    /// copy the look of the selected shape to the next one clicked
    Painter,
    Undo,
    Redo,
    Save,
    Copy,
    Cut,
    Paste,
    Duplicate,
    Delete,
    Group,
    Ungroup,
    /// 2 to front, 3 to back, 4 forward, 5 backward
    Order(i32),
    RotateQuarter,
    RotateLeft,
    Flip(bool),
    /// (width, height): the other selected shapes take the first one's width and / or height
    SameSize(bool, bool),
    /// `Engine::group_op` 6..12: union, combine, fragment, intersect, subtract, join, trim
    ShapeOp(i32),
    /// 0 left, 1 centre, 2 right, 3 top, 4 middle, 5 bottom
    Align(u32),
    Distribute(bool),
    PageAdd,
    PageDuplicate,
    PageRename,
    PageDelete,
    PageMove(i32),
    Connector,
    Fit,
    /// The page as wide as the view.
    FitWidth,
    ActualSize,
    ZoomIn,
    ZoomOut,
    NewDrawing,
    OpenFile,
    DocProps,
    HelpShortcuts,
    HelpAbout,
    /// Show the notes of this build (Help > What's New).
    WhatsNew,
    /// Show the welcome and first-steps guide (Help > First steps).
    FirstSteps,
    HelpMcp,
    TextBox,
    PageSetup,
    Comments,
    CheckDiagram,
    /// Check the BPMN process the shown page draws.
    CheckProcess,
    /// Simulate the BPMN process the shown page draws (Level 1 validation or Level 2 time analysis).
    Simulate,
    /// Author the BPMN process and element documentation and the typed extended attributes.
    BpmnDocs,
    /// Show the dedicated BPMN element properties and transform commands.
    BpmnProps,
    /// Show the BPMN performers and resources window.
    BpmnPerformers,
    /// Show the BPMN simulation calendars window.
    BpmnCalendars,
    /// Check the spelling of the shown page's texts (Review > Proofing, F7).
    Spelling,
    Compare,
    Reports,
    Borders,
    Export,
    ShapesPane,
    /// The Find window.
    Find,
    /// Show or hide the Layers window.
    Layers,
    /// A picture of the page to the clipboard.
    CopyPicture,
    /// Show or hide the Shape Formulas window.
    ShapeFormulas,
    SizePosition,
    /// The Lay out the page window (layers or tree layout).
    AutoLayout,
    /// Show or hide the Page Overview window (the whole page with the part the canvas shows).
    PageOverview,
    /// show or hide the Outline window (pages, shapes and connectors)
    Outline,
    ConnectionPoint,
    Styles,
    /// Enter or leave the full-screen view.
    FullScreen,
    /// Show or hide the Shape Data window.
    ShapeData,
    /// The Hyperlink window of the selected shape.
    Hyperlink,
    /// Wait for a click in the Shapes panel and change the selected shapes into that one.
    ChangeShape,
    /// The Pan (hand) tool: a left-button drag moves the view.
    Hand,
    /// Snap dragged shapes to the grid / to other shapes / to the ruler guides, and the grid spacing (state of the app, like the web checkboxes).
    SnapGrid,
    SnapShapes,
    SnapGuides,
    GridStep,
    /// Show the grid lines on the page.
    ShowGrid,
    /// Show the rulers beside the canvas.
    ShowRulers,
    /// Show the ruler guides on the page.
    ShowGuides,
    /// Show the arrows around a shape under the pointer that add a connection.
    ConnectArrows,
    /// Swap the begin and the end of the selected connectors.
    ReverseEnds,
    /// Lock or unlock the selected shapes: position, size, rotation and delete.
    Lock,
    /// The Background page window of the Design tab.
    BackgroundPage,
    /// The view-only paper colour of the Design tab.
    PaperColour,
    /// The Text Block tool: drag the text inside a shape.
    TextBlock,
    /// The Insert table window (rows, columns, cell size, header row).
    InsertTable,
    /// Add a callout attached to the selected shape.
    AddCallout,
    /// Put the selected shapes into a list, left to right.
    MakeList,
    /// Edit a freeform shape's points.
    EditPoints,
    /// Fit a smooth curve through the selected polyline's points.
    FitCurve,
    /// Show where the printed page is cut into sheets.
    PageBreaks,
}

impl Native {
    /// Commands that work without an open drawing.
    pub fn needs_document(self) -> bool {
        !matches!(self, Native::NewDrawing | Native::OpenFile | Native::HelpShortcuts | Native::HelpAbout | Native::HelpMcp)
    }
}

/// The native command behind a web command id, if the app has one.
pub fn native(id: &str) -> Option<Native> {
    Some(match id {
        "undo" => Native::Undo,
        "redo" => Native::Redo,
        "save" => Native::Save,
        "copy" => Native::Copy,
        "cut" => Native::Cut,
        "paste" => Native::Paste,
        "dup" => Native::Duplicate,
        "del" => Native::Delete,
        "grp" => Native::Group,
        "ungrp" => Native::Ungroup,
        "zFront" => Native::Order(2),
        "zBack" => Native::Order(3),
        "zFwd" => Native::Order(4),
        "zBwd" => Native::Order(5),
        "rotR" => Native::RotateQuarter,
        "rotL" => Native::RotateLeft,
        "flipH" => Native::Flip(false),
        "flipV" => Native::Flip(true),
        "sameW" => Native::SameSize(true, false),
        "sameH" => Native::SameSize(false, true),
        "sameWH" => Native::SameSize(true, true),
        "opUnion" => Native::ShapeOp(6),
        "opCombine" => Native::ShapeOp(7),
        "opFragment" => Native::ShapeOp(8),
        "opIntersect" => Native::ShapeOp(9),
        "opSubtract" => Native::ShapeOp(10),
        "opJoin" => Native::ShapeOp(11),
        "opTrim" => Native::ShapeOp(12),
        "arrL" => Native::Align(0),
        "arrCx" => Native::Align(1),
        "arrRt" => Native::Align(2),
        "arrT" => Native::Align(3),
        "arrM" => Native::Align(4),
        "arrB" => Native::Align(5),
        "arrDistH" => Native::Distribute(false),
        "arrDistV" => Native::Distribute(true),
        "pageAdd" => Native::PageAdd,
        "pageDup" => Native::PageDuplicate,
        "pageRename" => Native::PageRename,
        "pageDel" => Native::PageDelete,
        "pageLeft" => Native::PageMove(-1),
        "pageRight" => Native::PageMove(1),
        "connectTool" => Native::Connector,
        "handTool" => Native::Hand,
        "snapGrid" => Native::SnapGrid,
        "snapShapes" => Native::SnapShapes,
        "snapGuides" => Native::SnapGuides,
        "showGrid" => Native::ShowGrid,
        "showRulers" => Native::ShowRulers,
        "showGuides" => Native::ShowGuides,
        "autoConnectToggle" => Native::ConnectArrows,
        "reverseEnds" => Native::ReverseEnds,
        "lockShape" => Native::Lock,
        "backgroundPage" => Native::BackgroundPage,
        "paperColor" => Native::PaperColour,
        "textBlockTool" => Native::TextBlock,
        "editPointsBtn" => Native::EditPoints,
        "fitCurveBtn" => Native::FitCurve,
        "showBreaks" => Native::PageBreaks,
        "gridStep" => Native::GridStep,
        "fit" => Native::Fit,
        "zoomWidth" => Native::FitWidth,
        "zoom100" => Native::ActualSize,
        "zin" => Native::ZoomIn,
        "zout" => Native::ZoomOut,
        "newBtn" => Native::NewDrawing,
        "file" => Native::OpenFile,
        "docPropsBtn" => Native::DocProps,
        "helpShortcuts" => Native::HelpShortcuts,
        "helpAbout" => Native::HelpAbout,
        "whatsNew" => Native::WhatsNew,
        "firstSteps" => Native::FirstSteps,
        "mcpInfo" => Native::HelpMcp,
        "insertTextBox" => Native::TextBox,
        "pageSetup" => Native::PageSetup,
        "checkDiagram" => Native::CheckDiagram,
        "checkProcess" => Native::CheckProcess,
        "simulateProcess" => Native::Simulate,
        "bpmnDocs" => Native::BpmnDocs,
        "bpmnProps" => Native::BpmnProps,
        "bpmnPerformers" => Native::BpmnPerformers,
        "bpmnCalendars" => Native::BpmnCalendars,
        "spellCheck" => Native::Spelling,
        "compareBtn" => Native::Compare,
        "reportBtn" => Native::Reports,
        "exportBtn" => Native::Export,
        "paneShapes" => Native::ShapesPane,
        "findBtn" => Native::Find,
        "layersBtn" => Native::Layers,
        "copyImgBtn" => Native::CopyPicture,
        "paneSheet" => Native::ShapeFormulas,
        "paneSizePos" => Native::SizePosition,
        "panePanZoom" => Native::PageOverview,
        "paneOutline" => Native::Outline,
        "connPointTool" => Native::ConnectionPoint,
        "stylesBtn" => Native::Styles,
        "fullScreen" => Native::FullScreen,
        "dataBtn" => Native::ShapeData,
        "insertHyperlink" => Native::Hyperlink,
        "changeShapeBtn" => Native::ChangeShape,
        "borderStyle" | "borderTitle" | "borderApply" | "borderRemove" => Native::Borders,
        "showComments" => Native::Comments,
        "newComment" => Native::Comments,
        "paneInspector" => Native::Inspector,
        "insertContainer" => Native::InsertContainer,
        "autoLayout" => Native::AutoLayout,
        "insertTable" => Native::InsertTable,
        "addCallout" => Native::AddCallout,
        "makeList" => Native::MakeList,
        "insertPicture" => Native::InsertPicture,
        "painter" => Native::Painter,
        "tidySpacing" => Native::Tidy,
        _ => return None,
    })
}

/// A readable label for a web command id ("zFront" -> "Z front", "p:fontSize" -> "Font size").
pub fn label(id: &str) -> String {
    let id = id.strip_prefix("p:").unwrap_or(id);
    crate::i18n::named("cmd", id, &english_label(id))
}

/// The group name as shown.
pub fn group_title(name: &str) -> String {
    crate::i18n::named("group", name, name)
}

fn english_label(id: &str) -> String {
    let known = match id {
        "newBtn" => "New",
        "file" => "Open",
        "docPropsBtn" => "Document Properties",
        "helpShortcuts" => "Keyboard shortcuts",
        "helpAbout" => "About",
        "whatsNew" => "What's New",
        "firstSteps" => "First steps",
        "mcpInfo" => "AI assistant (MCP)",
        "insertTextBox" => "Text Box",
        "pageSetup" => "Page Setup",
        "checkDiagram" => "Check Drawing",
        "checkProcess" => "Check Process",
        "simulateProcess" => "Simulate",
        "bpmnDocs" => "Documentation",
        "bpmnProps" => "BPMN Properties",
        "bpmnPerformers" => "Performers",
        "bpmnCalendars" => "Calendars",
        "spellCheck" => "Spelling",
        "compareBtn" => "Compare File",
        "reportBtn" => "Reports",
        "exportBtn" => "Export...",
        "paneShapes" => "Shapes",
        "paneInspector" => "Inspector",
        "insertContainer" => "Container",
        "autoLayout" => "Auto Layout",
        "insertTable" => "Table",
        "addCallout" => "Callout",
        "makeList" => "List",
        "insertPicture" => "Picture",
        "tidySpacing" => "Tidy Spacing",
        "stylesBtn" => "Styles",
        "copyImgBtn" => "Copy as Picture",
        "paneSheet" => "Shape Formulas",
        "paneSizePos" => "Size and Position",
        "panePanZoom" => "Page Overview",
        "paneOutline" => "Outline",
        "autoConnectToggle" => "Add and Connect Arrows",
        "lockShape" => "Lock",
        "backgroundPage" => "Background page",
        "paperColor" => "Paper colour",
        "textBlockTool" => "Text Block",
        "borderStyle" => "Border Style",
        "borderTitle" => "Border Title",
        "borderApply" => "Add Border",
        "borderRemove" => "Remove Border",
        "showComments" => "Show Comments",
        "newComment" => "New Comment",
        "zin" => "Zoom In",
        "zout" => "Zoom Out",
        "paste" => "Paste",
        "cut" => "Cut",
        "copy" => "Copy",
        "painter" => "Copy Format",
        "connectTool" => "Connector",
        "connPointTool" => "Connection Point",
        "editPointsBtn" => "Edit Points",
        "fitCurveBtn" => "Fit Curve",
        "showBreaks" => "Page Breaks",
        "handTool" => "Pan",
        "grp" => "Group",
        "ungrp" => "Ungroup",
        "dup" => "Duplicate",
        "del" => "Delete",
        "changeShapeBtn" => "Change Shape",
        "findBtn" => "Find",
        "fullScreen" => "Full Screen",
        "dataBtn" => "Shape Fields",
        "layersBtn" => "Layers",
        "zFront" => "Bring to Front",
        "zFwd" => "Bring Forward",
        "zBwd" => "Send Backward",
        "zBack" => "Send to Back",
        "rotL" => "Rotate Left",
        "rotR" => "Rotate Right",
        "flipH" => "Flip Horizontal",
        "flipV" => "Flip Vertical",
        "sameW" => "Same Width",
        "sameH" => "Same Height",
        "sameWH" => "Same Size",
        "opUnion" => "Union",
        "opCombine" => "Combine",
        "opFragment" => "Fragment",
        "opIntersect" => "Intersect",
        "opSubtract" => "Subtract",
        "opJoin" => "Join",
        "opTrim" => "Trim",
        "arrL" => "Align Left",
        "arrCx" => "Align Center",
        "arrRt" => "Align Right",
        "arrT" => "Align Top",
        "arrM" => "Align Middle",
        "arrB" => "Align Bottom",
        "arrDistH" => "Distribute Horizontally",
        "arrDistV" => "Distribute Vertically",
        "pageAdd" => "Add Page",
        "pageDup" => "Duplicate Page",
        "pageRename" => "Rename Page",
        "pageDel" => "Delete Page",
        "pageLeft" => "Previous Page",
        "pageRight" => "Next Page",
        "undo" => "Undo",
        "redo" => "Redo",
        "save" => "Save",
        "fit" => "Fit to Window",
        "zoom100" => "100%",
        "zoomWidth" => "Page Width",
        _ => "",
    };
    if !known.is_empty() {
        return known.to_string();
    }
    // camelCase -> words
    let mut out = String::new();
    for (at, c) in id.chars().enumerate() {
        if c.is_uppercase() && at > 0 {
            out.push(' ');
        }
        out.push(if at == 0 { c.to_ascii_uppercase() } else { c });
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_typo_of_one_letter_still_finds_the_command_and_exact_words_are_not_changed() {
        let ribbon = Ribbon::load();
        let names = |query: &str| search(&ribbon, query).into_iter().map(|(_, _, id)| label(&id).to_lowercase()).collect::<Vec<_>>();
        let exact = names("align");
        assert!(!exact.is_empty());
        for typo in ["alighn", "aling", "algin", "alignn"] {
            assert_eq!(names(typo), exact, "{typo} finds what align finds");
        }
        assert!(names("alq").is_empty(), "short words are not guessed");
        assert!(names("zzzzzz").is_empty());
        assert_eq!(names("align"), exact);
    }

    #[test]
    fn small_commands_stack_in_pairs_and_a_large_one_has_its_column() {
        assert_eq!(columns(&[false; 5]), [vec![0, 1], vec![2, 3], vec![4]]);
        assert_eq!(columns(&[true, false, false, false]), [vec![0], vec![1, 2], vec![3]]);
        // a half-filled column stays half-filled when a large command follows, and nothing joins the large one
        assert_eq!(columns(&[false, true, false]), [vec![0], vec![1], vec![2]]);
        assert_eq!(columns(&[true, true]), [vec![0], vec![1]]);
        assert!(columns(&[]).is_empty());
    }

    #[test]
    fn ribbon_sizes_shrink_the_ribbon_height_in_order_and_normal_is_default() {
        assert_eq!(RibbonSize::default(), RibbonSize::Normal);
        assert!(RibbonSize::Small.items_height() < RibbonSize::Normal.items_height() && RibbonSize::Normal.items_height() < RibbonSize::Large.items_height());
        assert!(RibbonSize::Normal.items_height() < 70.0, "the default ribbon is shorter than the old 70 px items");
        assert!(RibbonSize::Small.large_icon() < RibbonSize::Normal.large_icon() && RibbonSize::Normal.large_icon() < RibbonSize::Large.large_icon());
        assert!(RibbonSize::Small.tab_height() <= RibbonSize::Normal.tab_height() && RibbonSize::Normal.tab_height() <= RibbonSize::Large.tab_height());
        assert!(RibbonSize::Small.group_spacing() <= RibbonSize::Normal.group_spacing());
        for size in RibbonSize::ALL {
            assert_eq!(RibbonSize::parse(size.stored()), size);
        }
        assert_eq!(RibbonSize::parse("something else"), RibbonSize::Normal);
    }

    #[test]
    fn the_compact_mode_starts_below_1750_pixels() {
        assert!(is_compact(1296.0) && is_compact(1749.9));
        assert!(!is_compact(1750.0) && !is_compact(1920.0));
    }

    use super::*;

    #[test]
    fn key_tip_letters_are_visios_for_known_tabs_and_never_repeat() {
        let names: Vec<String> = Ribbon::load().tabs.iter().map(|tab| tab.name.clone()).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let letters = key_tip_letters(&refs);
        assert_eq!(letters.iter().collect::<String>(), "FHNDGAPRWY");
        let mut again = letters.clone();
        again.sort_unstable();
        again.dedup();
        assert_eq!(again.len(), letters.len(), "no letter twice");
        // a tab Visio does not have takes its own first free letter, never Q
        let more = key_tip_letters(&["Home", "Hide", "Quick", "Hint"]);
        assert_eq!(more, ['H', 'I', 'U', 'N']);
    }

    #[test]
    fn command_key_tips_take_the_first_free_letter_of_each_command_and_never_repeat() {
        let tab = Tab {
            name: "Test".to_string(),
            note: None,
            groups: vec![Group {
                name: "G".to_string(),
                items: vec![Item::Command { id: "copy".to_string() }, Item::Command { id: "cut".to_string() }, Item::Command { id: "paste".to_string() }],
            }],
        };
        let letters = command_key_tip_letters(&tab);
        assert_eq!(letters[0], ("copy".to_string(), 'C'));
        assert_eq!(letters[1], ("cut".to_string(), 'U'), "C is taken, so Cut takes its next free letter");
        assert_eq!(letters[2], ("paste".to_string(), 'P'));
        let home = Ribbon::for_desktop().tabs.into_iter().find(|tab| tab.name == "Home").unwrap();
        let home_letters = command_key_tip_letters(&home);
        assert!(home_letters.len() >= 15, "Home has its command buttons: {}", home_letters.len());
        let mut unique: Vec<char> = home_letters.iter().map(|(_, c)| *c).collect();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), home_letters.len(), "no command letter is used twice: {home_letters:?}");
        assert!(!unique.contains(&'Q'), "Q stays free for the command search");
        assert!(home_letters.iter().any(|(id, _)| id == "connectTool"), "Home's Connector button has a letter");
    }

    #[test]
    fn quick_access_toolbar_key_tips_avoid_the_tab_letters_and_reuse_a_shared_command() {
        let tab = vec![("save".to_string(), 'S'), ("paste".to_string(), 'P')];
        let qat = vec!["save".to_string(), "undo".to_string(), "redo".to_string()];
        let letters = qat_key_tip_letters(&qat, &tab);
        assert_eq!(letters, vec![("save".to_string(), 'S'), ("undo".to_string(), 'U'), ("redo".to_string(), 'R')]);
        let mut all: Vec<char> = tab.iter().map(|(_, c)| *c).chain(letters.iter().map(|(_, c)| *c)).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 4, "one letter per command, Save shared with the tab: {letters:?}");
    }

    #[test]
    fn file_page_labels_get_unique_letters_from_their_words() {
        let letters = label_key_tip_letters(&["\u{2190} Back", "New", "New tab", "New from template...", "Open...", "Open in new tab...", "Save", "Save as...", "Save a copy"]);
        assert_eq!(letters[0], 'B');
        assert_eq!(letters[1], 'N');
        assert_eq!(letters[2], 'T', "second word of New tab");
        assert_eq!(letters[3], 'F', "second word of New from template");
        assert_eq!(letters[4], 'O');
        assert_eq!(letters[5], 'I', "second word of Open in new tab");
        assert_eq!(letters[6], 'S');
        assert_eq!(letters[7], 'A', "second word of Save as");
        assert_eq!(letters[8], 'C', "third word of Save a copy");
        let mut unique = letters.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), letters.len(), "no label letter is used twice: {letters:?}");
        assert!(!unique.contains(&'Q'));
    }

    #[test]
    fn the_ribbon_has_the_tabs_of_the_web_in_order() {
        let ribbon = Ribbon::load();
        let names: Vec<&str> = ribbon.tabs.iter().map(|tab| tab.name.as_str()).collect();
        assert_eq!(names, ["File", "Home", "Insert", "Draw", "Design", "Data", "Process", "Review", "View", "Help"]);
    }

    #[test]
    fn the_home_tab_has_the_groups_of_the_web() {
        let ribbon = Ribbon::load();
        let home = ribbon.tabs.iter().find(|tab| tab.name == "Home").unwrap();
        let groups: Vec<&str> = home.groups.iter().map(|group| group.name.as_str()).collect();
        assert_eq!(groups, ["Clipboard", "Font", "Paragraph", "Tools", "Shape Styles", "Arrange", "Editing"]);
    }

    #[test]
    fn every_icon_of_the_dump_exists_and_is_drawn_in_the_requested_colour() {
        let ribbon = Ribbon::load();
        assert!(ribbon.icons.len() > 50);
        for (id, file) in &ribbon.icons {
            let svg = icon_svg(file, "#e6e6e6").unwrap_or_else(|| panic!("icon {file} of {id}"));
            assert!(svg.contains("stroke=\"#e6e6e6\"") && !svg.contains("stroke=\"#000\""), "{file}");
        }
    }

    #[test]
    fn the_native_commands_are_commands_of_the_web_ribbon() {
        let ribbon = Ribbon::load();
        let mut web_ids = std::collections::BTreeSet::new();
        for tab in &ribbon.tabs {
            for group in &tab.groups {
                for item in &group.items {
                    match item {
                        Item::Command { id } => {
                            web_ids.insert(id.clone());
                        }
                        Item::Menu { ids, .. } => web_ids.extend(ids.iter().cloned()),
                    }
                }
            }
        }
        // the quick access toolbar ids are not in TABS; the icon map names every command the web ribbon shows
        web_ids.extend(ribbon.icons.keys().cloned());
        web_ids.extend(["save", "undo", "redo"].map(String::from));
        let expected = [
            "undo", "redo", "save", "copy", "cut", "paste", "dup", "del", "grp", "ungrp", "zFront", "zBack", "zFwd", "zBwd", "rotR", "rotL", "flipH", "flipV", "sameW", "sameH", "sameWH", "opUnion", "opCombine", "opFragment", "opIntersect", "opSubtract", "opJoin", "opTrim", "arrL", "arrCx", "arrRt", "arrT",
            "arrM", "arrB", "arrDistH", "arrDistV", "pageAdd", "pageDup", "pageRename", "pageDel", "pageLeft", "pageRight", "connectTool", "handTool", "snapGrid", "snapShapes", "snapGuides", "showGrid", "showRulers", "showGuides", "autoConnectToggle", "reverseEnds", "lockShape", "paperColor", "editPointsBtn", "fitCurveBtn", "showBreaks", "gridStep", "fit", "zoomWidth", "zoom100", "zin", "zout", "newBtn", "file", "docPropsBtn", "helpShortcuts", "helpAbout", "whatsNew", "firstSteps", "mcpInfo", "insertTextBox", "pageSetup", "showComments", "newComment", "checkDiagram", "checkProcess", "simulateProcess", "bpmnDocs", "bpmnProps", "bpmnPerformers", "bpmnCalendars", "spellCheck", "compareBtn", "reportBtn", "exportBtn", "paneShapes", "copyImgBtn", "paneSheet", "paneSizePos", "panePanZoom", "paneOutline", "connPointTool", "stylesBtn", "layersBtn", "fullScreen", "dataBtn", "findBtn", "insertPicture", "painter", "insertHyperlink", "changeShapeBtn", "borderStyle", "borderTitle", "borderApply", "borderRemove", "insertTable", "addCallout", "makeList", "autoLayout",
        ];
        for id in expected {
            assert!(web_ids.contains(id), "{id} is a command id of the web ribbon");
            assert!(native(id).is_some(), "{id} is a native command");
        }
        // and nothing else is mapped: every id of the web that maps is in the expected list
        for id in &web_ids {
            if native(id).is_some() {
                assert!(expected.contains(&id.as_str()), "{id} maps to a native command but is not in the list this test knows");
            }
        }
        assert!(native("pictureFile").is_none());
        // the desktop's own Backgrounds entry (it is not a command of the web ribbon)
        assert!(native("backgroundPage").is_some() && native("textBlockTool").is_some());
    }

    #[test]
    fn the_desktop_grouping_keeps_every_command_of_the_web() {
        let commands = |ribbon: Ribbon| {
            let mut ids = std::collections::BTreeSet::new();
            for tab in ribbon.tabs {
                for item in tab.groups.into_iter().flat_map(|group| group.items) {
                    match item {
                        Item::Command { id } => {
                            ids.insert(format!("{} {id}", tab.name));
                        }
                        Item::Menu { ids: inside, .. } => ids.extend(inside.into_iter().map(|id| format!("{} {id}", tab.name))),
                    }
                }
            }
            ids
        };
        let mut expected = commands(Ribbon::load());
        // what the app does not have is left out
        expected.retain(|command| is_built(command.split_once(' ').unwrap().1));
        // the desktop's own additions
        expected.insert("View paneInspector".to_string());
        expected.insert("Insert insertContainer".to_string());
        expected.insert("Insert autoLayout".to_string());
        expected.insert("Insert insertTable".to_string());
        expected.insert("Insert addCallout".to_string());
        expected.insert("Insert makeList".to_string());
        expected.insert("Design backgroundPage".to_string());
        expected.insert("Home selectMenu".to_string());
        expected.insert("Home tidySpacing".to_string());
        expected.insert("Home textBlockTool".to_string());
        assert_eq!(commands(Ribbon::for_desktop()), expected);
        let design = Ribbon::for_desktop().tabs.into_iter().find(|tab| tab.name == "Design").unwrap();
        assert!(!design.groups.iter().any(|group| group.name == "Borders & Titles"), "it is a menu of Backgrounds now");
        for id in Ribbon::load().tabs.iter().flat_map(|tab| &tab.groups).flat_map(|group| &group.items).filter_map(|item| match item { Item::Command { id } => Some(id), Item::Menu { .. } => None }) {
            assert!(!is_check(id) || native(id).is_some(), "{id} can be switched");
        }
    }

    #[test]
    fn no_command_the_app_lacks_is_shown_and_an_empty_tab_says_why() {
        let ribbon = Ribbon::for_desktop();
        let shown: Vec<(&str, &str)> = ribbon
            .tabs
            .iter()
            .flat_map(|tab| {
                tab.groups.iter().flat_map(move |group| {
                    assert!(!group.items.is_empty(), "{} {}", tab.name, group.name);
                    group.items.iter().flat_map(move |item| match item {
                        Item::Command { id } => vec![(tab.name.as_str(), id.as_str())],
                        Item::Menu { ids, .. } => ids.iter().map(|id| (tab.name.as_str(), id.as_str())).collect(),
                    })
                })
            })
            .collect();
        for gone in ["pictureFile", "compareFile", "wheelZoom", "newWindow"] {
            assert!(!shown.iter().any(|(_, id)| *id == gone), "{gone}");
        }
        // a command listed twice on a tab would be a duplicate button
        let mut once = std::collections::BTreeSet::new();
        assert!(shown.iter().all(|command| once.insert(command)), "{shown:?}");
        for tab in &ribbon.tabs {
            assert!(!tab.groups.is_empty() || tab.note.as_ref().is_some_and(|note| !note.is_empty()), "{}", tab.name);
        }
    }

    #[test]
    fn the_simplified_ribbon_keeps_the_everyday_commands_only() {
        let mut ribbon = Ribbon::for_desktop();
        let full: usize = ribbon
            .tabs
            .iter()
            .flat_map(|tab| &tab.groups)
            .map(|group| group.items.iter().map(|item| match item {
                Item::Command { .. } => 1,
                Item::Menu { ids, .. } => ids.len(),
            }).sum::<usize>())
            .sum();
        ribbon.simplify();
        let kept: Vec<&str> = ribbon
            .tabs
            .iter()
            .flat_map(|tab| &tab.groups)
            .flat_map(|group| &group.items)
            .flat_map(|item| match item {
                Item::Command { id } => vec![id.as_str()],
                Item::Menu { ids, .. } => ids.iter().map(String::as_str).collect(),
            })
            .collect();
        assert_eq!(kept.len(), SIMPLIFIED_COMMANDS.len(), "{kept:?}");
        assert!(kept.len() < full, "the simplified ribbon is shorter than the full one ({kept:?} of {full})");
        for id in ["newBtn", "file", "exportBtn", "paste", "connectTool", "insertTextBox", "spellCheck", "fit", "zoom100"] {
            assert!(kept.contains(&id), "{id} stays");
        }
        for gone in ["opUnion", "borderStyle", "dataBtn", "themeGallery", "arrDistH"] {
            assert!(!kept.contains(&gone), "{gone} is left out");
        }
        assert!(ribbon.tabs.iter().all(|tab| !tab.groups.is_empty()), "no empty tab is left");
        assert!(ribbon.tabs.len() < Ribbon::for_desktop().tabs.len(), "fewer tabs than the full ribbon");
    }

    #[test]
    fn every_ribbon_name_is_in_the_english_table() {
        let mut missing = std::collections::BTreeMap::new();
        for ribbon in [Ribbon::load(), Ribbon::for_desktop()] {
            let mut need = |prefix: &str, id: &str, english: String| {
                if !crate::i18n::english_is(&format!("{prefix}.{id}"), &english) {
                    missing.insert(format!("{prefix}.{id}"), english);
                }
            };
            for tab in &ribbon.tabs {
                need("tab", &tab.name, tab.name.clone());
                if let Some(note) = &tab.note {
                    need("tabnote", &tab.name, note.clone());
                }
                for group in &tab.groups {
                    need("group", &group.name, group.name.clone());
                    for item in &group.items {
                        let ids = match item {
                            Item::Command { id } => std::slice::from_ref(id),
                            Item::Menu { menu, ids } => {
                                need("menu", menu, menu.clone());
                                ids.as_slice()
                            }
                        };
                        for id in ids {
                            need("cmd", id, english_label(id));
                        }
                    }
                }
            }
        }
        crate::i18n::assert_english_has(missing);
    }

    #[test]
    fn labels_are_readable() {
        assert_eq!(label("zFront"), "Bring to Front");
        assert_eq!(label("p:fontSize"), "Font Size");
        assert_eq!(label("showRulers"), "Show Rulers");
    }
}
