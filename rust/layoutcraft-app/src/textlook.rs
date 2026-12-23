//! How the characters of a shape's text look, for the Edit text window: bold, italic, underline, strike-through and a colour of
//! their own, taken from the drawn text and carried along while the text is typed over. Size and font are not shown.
use eframe::egui::Color32;
use layoutcraft_render::SceneText;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Look {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Set only when the characters have a colour other than the text's own.
    pub colour: Option<Color32>,
}

/// The drawn text of a block (paragraphs joined by line breaks) and the look of each of its characters.
pub(crate) fn of_block(block: &SceneText) -> (String, Vec<Look>) {
    let mut text = String::new();
    let mut looks = Vec::new();
    for (index, paragraph) in block.paragraphs.iter().enumerate() {
        if index > 0 {
            text.push('\n');
            looks.push(Look::default());
        }
        for run in &paragraph.runs {
            let look = Look {
                bold: run.bold.unwrap_or(block.bold),
                italic: run.italic.unwrap_or(block.italic),
                underline: run.underline.unwrap_or(block.underline),
                strike: run.strike.unwrap_or(false),
                colour: run.color.as_deref().filter(|colour| !colour.eq_ignore_ascii_case(&block.color)).and_then(|colour| Color32::from_hex(colour).ok()),
            };
            text.push_str(&run.text);
            looks.extend(run.text.chars().map(|_| look));
        }
    }
    (text, looks)
}

/// The WCAG contrast ratio of two colours, 1 to 21.
pub(crate) fn contrast(a: Color32, b: Color32) -> f32 {
    let light = |colour: Color32| {
        let [r, g, b] = [colour.r(), colour.g(), colour.b()].map(|channel| {
            let c = f32::from(channel) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The looks for `now`, a typed-over `before` with the looks `looks`: what is unchanged at the start and at the end keeps its
/// look, and what was typed between takes the look of the character before it (the first one's at the very start).
pub(crate) fn carried(before: &str, looks: &[Look], now: &str) -> Vec<Look> {
    let (old, new): (Vec<char>, Vec<char>) = (before.chars().collect(), now.chars().collect());
    if old.len() != looks.len() {
        return vec![Look::default(); new.len()];
    }
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    let typed = looks.get(head.saturating_sub(1)).copied().unwrap_or_default();
    let mut out = looks[..head].to_vec();
    out.resize(new.len() - tail, typed);
    out.extend_from_slice(&looks[old.len() - tail..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_keeps_the_look_of_what_stays_and_continues_the_one_before() {
        let bold = Look { bold: true, ..Look::default() };
        let looks = [vec![bold; 5], vec![Look::default(); 6]].concat();
        let after = carried("Hello world", &looks, "Hello big world");
        assert_eq!(after, [vec![bold; 5], vec![Look::default(); 10]].concat());
        let grown = carried("Hello world", &looks, "Helloo world");
        assert!(grown[..6].iter().all(|look| look.bold) && !grown[6].bold, "typed after a bold letter it is bold");
        assert_eq!(carried("Hello world", &looks, "world"), vec![Look::default(); 5]);
        assert_eq!(carried("", &[], "ab"), vec![Look::default(); 2]);
        assert_eq!(carried("aaaa", &[bold; 4], "aa").len(), 2, "repeated letters are not counted twice");
    }
}
