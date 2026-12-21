//! Copy Format: the look of one shape as a style that `Engine::edit` op 10 can give to others.

use crate::Engine;

/// A whole number of a style cell (a type or a size code), when the cell holds one.
fn whole_of(value: &serde_json::Value) -> Option<u64> {
    value.as_f64().filter(|v| v.is_finite() && *v >= 0.0).map(|v| v.round() as u64)
}

impl Engine {
    /// The look of shape `id` of `page` as the JSON style of `edit` op 10: fill, line, shadow and text from what the
    /// shape is drawn with (colours that came from a theme are copied as plain colours), and from the shape's own cells
    /// the fill gradient, the fill pattern and its background colour, the line ends, the line's cap and rounding, and the
    /// glow, soft edges, reflection and bevel. A cell the shape leaves to its style or theme is not copied: the target
    /// keeps its own.
    pub fn format_of(&self, page: usize, id: &str) -> Result<String, String> {
        let on_page = self.document().and_then(|document| document.pages.get(page));
        let shape = on_page.and_then(|page| page.shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)));
        // a line or connector has only a line to copy: its colour, weight and pattern, and its ends
        let connector = on_page.and_then(|page| page.connectors.iter().find(|connector| connector.visio_id.as_deref() == Some(id)));
        let (stroke, stroke_width, stroke_style) = match (shape, connector) {
            (Some(shape), _) => (shape.stroke.clone(), shape.stroke_width, shape.stroke_style.clone()),
            (None, Some(connector)) => (connector.stroke.clone(), connector.stroke_width, connector.stroke_style.clone()),
            (None, None) => return Err(format!("shape {id} has no format to copy")),
        };
        let mut style = serde_json::Map::new();
        let mut put = |key: &str, value: serde_json::Value| {
            style.insert(key.to_string(), value);
        };
        let colour = |value: &Option<String>| value.clone().filter(|value| value == "none" || (value.len() == 7 && value.starts_with('#')));
        if let Some(fill) = shape.and_then(|shape| colour(&shape.fill)) {
            put("fill", fill.into());
        }
        if let Some(line) = colour(&stroke) {
            put("line", line.into());
        }
        if let Some(width) = stroke_width.filter(|width| *width >= 0.0) {
            put("weight", width.into());
        }
        // the cells of the shape itself (`GroupEditor::style_info`): null where the shape has no value of its own
        let info = self.style_info_json(page, id).ok().and_then(|info| serde_json::from_str::<serde_json::Value>(&info).ok()).unwrap_or_default();
        for key in ["beginArrow", "endArrow", "beginArrowSize", "endArrowSize", "fillPattern", "lineCap", "bevel"] {
            if let Some(value) = whole_of(&info[key]) {
                put(key, value.into());
            }
        }
        for (key, to) in [("glow", "glowPx"), ("softEdges", "softEdgesPx"), ("glowTrans", "glowTrans")] {
            if let Some(value) = info[key].as_f64().filter(|v| v.is_finite()) {
                put(to, value.into());
            }
        }
        if let Some(inches) = info["rounding"].as_f64().filter(|v| v.is_finite() && *v >= 0.0) {
            put("rounding", (inches * 96.0).into());
        }
        if let Some(on) = info["reflection"].as_bool() {
            put("reflection", on.into());
        }
        for key in ["fillBack", "glowColor"] {
            if let Some(colour) = info[key].as_str() {
                put(key, colour.into());
            }
        }
        let gradient = &info["gradient"];
        if let Some(on) = gradient["enabled"].as_bool() {
            put("gradientEnabled", on.into());
        }
        if let Some(stops) = gradient["stops"].as_array().filter(|stops| !stops.is_empty()) {
            put("gradientStops", stops.clone().into());
        }
        if let Some(dir) = whole_of(&gradient["dir"]) {
            put("gradientDir", dir.into());
        }
        if let Some(angle) = gradient["angleDeg"].as_f64().filter(|v| v.is_finite()) {
            put("gradientAngle", angle.into());
        }
        if let Some(value) = info["bevelPx"].as_f64().filter(|v| v.is_finite() && *v >= 0.0) {
            put("bevelPx", value.into());
        }
        // the shadow's colour, offset, blur, transparency and kind belong to the shadow: only when it is on
        if info["shadow"].as_bool() == Some(true) {
            if let Some(colour) = info["shadowColor"].as_str() {
                put("shadowColor", colour.into());
            }
            for key in ["shadowDx", "shadowDy", "shadowBlur", "shadowTrans", "shadowScale", "shadowAngle"] {
                if let Some(value) = info[key].as_f64().filter(|v| v.is_finite()) {
                    put(key, value.into());
                }
            }
            if let Some(kind) = whole_of(&info["shadowType"]) {
                put("shadowType", kind.into());
            }
        }
        // the line pattern's number is a cell the drawing keeps; a plain line needs none
        let pattern = info["linePattern"].as_f64();
        match pattern {
            Some(pattern) => put("pattern", (pattern.round().clamp(0.0, 23.0) as u32).into()),
            None if stroke_style.as_deref().is_none_or(|name| name == "solid") && stroke.as_deref() != Some("none") => put("pattern", 1.into()),
            None => {}
        }
        let Some(shape) = shape else {
            return Ok(serde_json::Value::Object(style).to_string());
        };
        put("fillTrans", (1.0 - shape.fill_opacity.unwrap_or(1.0)).clamp(0.0, 1.0).into());
        put("lineTrans", (1.0 - shape.stroke_opacity.unwrap_or(1.0)).clamp(0.0, 1.0).into());
        put("shadow", shape.shadow.is_some().into());
        if let Some(text) = colour(&shape.text_color).filter(|value| value != "none") {
            put("textColor", text.into());
        }
        if let Some(pixels) = shape.font_size.filter(|size| *size > 0.0) {
            put("fontPt", ((pixels * 72.0 / 96.0 * 100.0).round() / 100.0).into());
        }
        if let Some(family) = shape.font_family.clone().filter(|family| !family.is_empty()) {
            put("fontFamily", family.into());
        }
        put("bold", shape.bold.unwrap_or(false).into());
        put("italic", shape.italic.unwrap_or(false).into());
        put("underline", shape.underline.unwrap_or(false).into());
        if let Some(place) = shape.v_align.clone() {
            put("vAlign", place.into());
        }
        Ok(serde_json::Value::Object(style).to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::Engine;

    #[test]
    fn the_copied_format_gives_another_shape_the_same_look() {
        let mut engine = Engine::new();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
        let b = engine.draw(0, 0, 5.0, 1.0, 7.0, 2.0).unwrap();
        let style = r##"{"fill":"#ff8800","line":"#003366","weight":4,"pattern":2,"fillTrans":0.25,"shadow":true,"textColor":"#112233","fontPt":18,"bold":true,"vAlign":"top"}"##;
        engine.edit(0, 10, &format!("{a}\n{style}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let look = |engine: &Engine, id: &str| {
            let shape = engine.document().unwrap().pages[0].shapes.iter().find(|shape| shape.visio_id.as_deref() == Some(id)).unwrap().clone();
            (shape.fill, shape.stroke, shape.stroke_width, shape.stroke_style, shape.fill_opacity, shape.shadow.is_some(), shape.text_color, shape.font_size, shape.bold, shape.v_align)
        };
        let frame = |engine: &Engine| engine.document().unwrap().pages[0].shapes.iter().map(|shape| (shape.x, shape.y, shape.w, shape.h)).collect::<Vec<_>>();
        let places = frame(&engine);
        assert_ne!(look(&engine, &a), look(&engine, &b));
        let copied = engine.format_of(0, &a).unwrap();
        engine.edit(0, 10, &format!("{b}\n{copied}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        assert_eq!(look(&engine, &a), look(&engine, &b), "{copied}");
        assert_eq!(frame(&engine), places, "only the look is copied");
        assert!(engine.format_of(0, "999").is_err());
    }

    #[test]
    fn gradients_patterns_line_ends_and_effects_are_copied_too() {
        let mut engine = Engine::new();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
        let b = engine.draw(0, 0, 5.0, 1.0, 7.0, 2.0).unwrap();
        let line = engine.draw(0, 6, 1.0, 4.0, 3.0, 4.0).unwrap();
        let other_line = engine.draw(0, 6, 5.0, 4.0, 7.0, 4.0).unwrap();
        let rich = r##"{"gradientEnabled":true,"gradientStops":[[0,"#ff0000",0],[1,"#0000ff",0.5]],"gradientDir":1,"gradientAngle":45,"glowPx":6,"glowColor":"#00ff00","softEdgesPx":3,"reflection":true,"bevel":2,"rounding":8}"##;
        engine.edit(0, 10, &format!("{a}\n{rich}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let ends = r##"{"beginArrow":4,"endArrow":13,"beginArrowSize":3,"endArrowSize":1,"lineCap":1}"##;
        engine.edit(0, 10, &format!("{line}\n{ends}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let info = |engine: &Engine, id: &str| serde_json::from_str::<serde_json::Value>(&engine.style_info_json(0, id).unwrap()).unwrap();
        let keys = ["gradient", "glow", "glowColor", "softEdges", "reflection", "bevel", "rounding"];
        let pick = |value: &serde_json::Value, keys: &[&str]| keys.iter().map(|key| value[*key].clone()).collect::<Vec<_>>();
        assert_ne!(pick(&info(&engine, &a), &keys), pick(&info(&engine, &b), &keys));
        let copied = engine.format_of(0, &a).unwrap();
        engine.edit(0, 10, &format!("{b}\n{copied}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        assert_eq!(pick(&info(&engine, &a), &keys), pick(&info(&engine, &b), &keys), "{copied}");

        let end_keys = ["beginArrow", "endArrow", "beginArrowSize", "endArrowSize", "lineCap"];
        assert_ne!(pick(&info(&engine, &line), &end_keys), pick(&info(&engine, &other_line), &end_keys));
        let copied = engine.format_of(0, &line).unwrap();
        engine.edit(0, 10, &format!("{other_line}\n{copied}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        assert_eq!(pick(&info(&engine, &line), &end_keys), pick(&info(&engine, &other_line), &end_keys), "{copied}");

        // a fill pattern and its background colour
        let c = engine.draw(0, 0, 1.0, 6.0, 3.0, 7.0).unwrap();
        let d = engine.draw(0, 0, 5.0, 6.0, 7.0, 7.0).unwrap();
        engine.edit(0, 10, &format!("{c}\n{}", r##"{"fill":"#336699","fillPattern":5,"fillBack":"#ffcc00"}"##), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let copied = engine.format_of(0, &c).unwrap();
        engine.edit(0, 10, &format!("{d}\n{copied}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        assert_eq!(pick(&info(&engine, &c), &["fillPattern", "fillBack"]), pick(&info(&engine, &d), &["fillPattern", "fillBack"]), "{copied}");
        assert_eq!(info(&engine, &d)["fillPattern"].as_f64(), Some(5.0));
    }

    #[test]
    fn the_shadow_details_and_the_bevel_size_are_copied_too() {
        let mut engine = Engine::new();
        engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
        let a = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
        let b = engine.draw(0, 0, 5.0, 1.0, 7.0, 2.0).unwrap();
        let style = r##"{"shadow":true,"shadowColor":"#112233","shadowDx":7,"shadowDy":5,"shadowBlur":9,"shadowTrans":0.4,"shadowType":2,"shadowScale":1.5,"shadowAngle":30,"bevel":2,"bevelPx":12}"##;
        engine.edit(0, 10, &format!("{a}\n{style}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        let info = |engine: &Engine, id: &str| serde_json::from_str::<serde_json::Value>(&engine.style_info_json(0, id).unwrap()).unwrap();
        let keys = ["shadow", "shadowColor", "shadowDx", "shadowDy", "shadowBlur", "shadowTrans", "shadowType", "shadowScale", "shadowAngle", "bevel", "bevelPx"];
        let differ = |a: &serde_json::Value, b: &serde_json::Value| keys.iter().filter(|key| {
            match (a[**key].as_f64(), b[**key].as_f64()) {
                (Some(x), Some(y)) => (x - y).abs() > 1e-6,
                _ => a[**key] != b[**key],
            }
        }).count();
        assert!(differ(&info(&engine, &a), &info(&engine, &b)) >= 5, "the shadow details and bevel size differ before copying");
        let copied = engine.format_of(0, &a).unwrap();
        engine.edit(0, 10, &format!("{b}\n{copied}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        assert_eq!(differ(&info(&engine, &a), &info(&engine, &b)), 0, "{copied}\n{:?}\n{:?}", info(&engine, &a), info(&engine, &b));
        // a shape with its shadow off does not pass shadow detail on
        let plain = engine.draw(0, 0, 1.0, 5.0, 3.0, 6.0).unwrap();
        let target = engine.draw(0, 0, 5.0, 5.0, 7.0, 6.0).unwrap();
        let off = engine.format_of(0, &plain).unwrap();
        engine.edit(0, 10, &format!("{target}\n{off}"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
        assert_eq!(info(&engine, &target)["shadow"].as_bool(), Some(false), "{off}");
    }
}
