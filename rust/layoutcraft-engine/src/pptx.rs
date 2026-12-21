//! Export to a presentation (todo T4-01): one slide per page, each page a picture. The slide is as large as the page (at most 56 inches, the
//! limit of the format, the page scaled down to fit), the picture is the page drawn at 192 pixels to the inch, and the page name is its alternative
//! text. The pictures are NOT editable shapes: this is for showing a drawing in a talk, not for editing it in a presentation program. The package
//! follows the public Office Open XML (ECMA-376) layout with the one master and one layout every presentation needs; it was checked by reading it
//! again here, not opened in PowerPoint.
use crate::Engine;
use std::io::Write;

const EMU: f64 = 914_400.0;
/// The largest slide side the format allows (inches).
const MAX_SIDE: f64 = 56.0;
const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn theme() -> String {
    // the smallest theme the format accepts: three schemes of the plain Office kind, with our own colour values
    let colours = ["000000", "FFFFFF", "44546A", "E7E6E6", "4472C4", "ED7D31", "A5A5A5", "FFC000", "5B9BD5", "70AD47", "0563C1", "954F72"];
    let names = ["dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink"];
    let scheme: String = names.iter().zip(colours).map(|(n, c)| format!("<a:{n}><a:srgbClr val=\"{c}\"/></a:{n}>")).collect();
    let fill = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    let line = "<a:ln w=\"9525\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>";
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"LayoutCraft\"><a:themeElements><a:clrScheme name=\"LayoutCraft\">{scheme}</a:clrScheme><a:fontScheme name=\"LayoutCraft\"><a:majorFont><a:latin typeface=\"Arial\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont><a:minorFont><a:latin typeface=\"Arial\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme><a:fmtScheme name=\"LayoutCraft\"><a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst><a:lnStyleLst>{line}{line}{line}</a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"
    )
}

fn rels(items: &[(String, &str, String)]) -> String {
    let body: String = items.iter().map(|(id, kind, target)| format!("<Relationship Id=\"{id}\" Type=\"{REL}/{kind}\" Target=\"{target}\"/>")).collect();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{body}</Relationships>")
}

impl Engine {
    /// The drawing as a `.pptx` presentation: one slide per page, each a picture of the page (see the module comment).
    pub fn export_pptx(&self) -> Result<Vec<u8>, String> {
        let names: Vec<String> = serde_json::from_str(&self.page_names_json()?).map_err(|e| e.to_string())?;
        if names.is_empty() {
            return Err("the drawing has no page".to_string());
        }
        let size = |page: usize| -> Result<(f64, f64), String> {
            let info: serde_json::Value = serde_json::from_str(&self.page_size_json(page)?).map_err(|e| e.to_string())?;
            Ok((info["w"].as_f64().unwrap_or(11.0), info["h"].as_f64().unwrap_or(8.5)))
        };
        // every slide has the size of the first page (a presentation has one slide size); a page of another size is fitted inside it
        let (first_w, first_h) = size(0)?;
        let shrink = (MAX_SIDE / first_w.max(first_h)).min(1.0);
        let (slide_w, slide_h) = (first_w * shrink, first_h * shrink);
        let emu = |inches: f64| (inches * EMU).round() as i64;

        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut put = |name: &str, bytes: &[u8]| -> Result<(), String> {
            zip.start_file(name, stored).map_err(|e| e.to_string())?;
            zip.write_all(bytes).map_err(|e| e.to_string())
        };
        let n = names.len();
        // the drawing's document properties become the presentation's core properties (docProps/core.xml), when any is set
        let props = self.package.as_ref().map(layoutcraft_vsdx::docprops::read_doc_props).unwrap_or_default();
        let fields = [props.title.trim(), props.subject.trim(), props.creator.trim(), props.keywords.trim(), props.description.trim(), props.category.trim()];
        let has_props = fields.iter().any(|text| !text.is_empty());
        let mut types = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>");
        for i in 1..=n {
            types.push_str(&format!("<Override PartName=\"/ppt/slides/slide{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"));
        }
        if has_props {
            types.push_str("<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>");
        }
        types.push_str("</Types>");
        put("[Content_Types].xml", types.as_bytes())?;
        let core_rel = "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
        let root_rels = if has_props {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"ppt/presentation.xml\"/><Relationship Id=\"rId2\" Type=\"{core_rel}\" Target=\"docProps/core.xml\"/></Relationships>"
            )
        } else {
            rels(&[("rId1".into(), "officeDocument", "ppt/presentation.xml".into())])
        };
        put("_rels/.rels", root_rels.as_bytes())?;
        if has_props {
            let tag = |xml: &str, text: &str| if text.is_empty() { String::new() } else { format!("<{xml}>{}</{xml}>", escape(text)) };
            let core = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:dcmitype=\"http://purl.org/dc/dcmitype/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">{}{}{}{}{}{}</cp:coreProperties>",
                tag("dc:title", fields[0]),
                tag("dc:subject", fields[1]),
                tag("dc:creator", fields[2]),
                tag("cp:keywords", fields[3]),
                tag("dc:description", fields[4]),
                tag("cp:category", fields[5])
            );
            put("docProps/core.xml", core.as_bytes())?;
        }

        let slide_ids: String = (1..=n).map(|i| format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 255 + i, i + 2)).collect();
        let presentation = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{slide_ids}</p:sldIdLst><p:sldSz cx=\"{}\" cy=\"{}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>",
            emu(slide_w),
            emu(slide_h)
        );
        put("ppt/presentation.xml", presentation.as_bytes())?;
        let mut presentation_rels: Vec<(String, &str, String)> = vec![("rId1".into(), "slideMaster", "slideMasters/slideMaster1.xml".into()), ("rId2".into(), "theme", "theme/theme1.xml".into())];
        for i in 1..=n {
            presentation_rels.push((format!("rId{}", i + 2), "slide", format!("slides/slide{i}.xml")));
        }
        put("ppt/_rels/presentation.xml.rels", rels(&presentation_rels).as_bytes())?;
        put("ppt/theme/theme1.xml", theme().as_bytes())?;
        let empty_tree = "<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>";
        let master = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:sldMaster {NS}>{empty_tree}<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst></p:sldMaster>"
        );
        put("ppt/slideMasters/slideMaster1.xml", master.as_bytes())?;
        put("ppt/slideMasters/_rels/slideMaster1.xml.rels", rels(&[("rId1".into(), "slideLayout", "../slideLayouts/slideLayout1.xml".into()), ("rId2".into(), "theme", "../theme/theme1.xml".into())]).as_bytes())?;
        let layout = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:sldLayout {NS} type=\"blank\" preserve=\"1\">{empty_tree}</p:sldLayout>");
        put("ppt/slideLayouts/slideLayout1.xml", layout.as_bytes())?;
        put("ppt/slideLayouts/_rels/slideLayout1.xml.rels", rels(&[("rId1".into(), "slideMaster", "../slideMasters/slideMaster1.xml".into())]).as_bytes())?;

        for (index, name) in names.iter().enumerate() {
            let i = index + 1;
            let (w, h) = size(index)?;
            // fitted inside the slide, centred
            let fit = (slide_w / w).min(slide_h / h);
            let (pw, ph) = (w * fit, h * fit);
            let (x, y) = ((slide_w - pw) / 2.0, (slide_h - ph) / 2.0);
            let png = self.png(index, 2.0).ok_or("no document")??;
            put(&format!("ppt/media/image{i}.png"), &png)?;
            let slide = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:sld {NS}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/><p:pic><p:nvPicPr><p:cNvPr id=\"2\" name=\"Page {i}\" descr=\"{}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"rId2\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:spTree></p:cSld></p:sld>",
                escape(&format!("Drawing page {name}")),
                emu(x),
                emu(y),
                emu(pw),
                emu(ph)
            );
            put(&format!("ppt/slides/slide{i}.xml"), slide.as_bytes())?;
            put(&format!("ppt/slides/_rels/slide{i}.xml.rels"), rels(&[("rId1".into(), "slideLayout", "../slideLayouts/slideLayout1.xml".into()), ("rId2".into(), "image", format!("../media/image{i}.png"))]).as_bytes())?;
        }
        Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
    }
}
