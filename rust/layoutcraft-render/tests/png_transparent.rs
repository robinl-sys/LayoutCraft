//! Transparent PNG export (`render_png_with` / `to_svg_scaled_with_options`): the paper rectangle is left out, so areas outside the
//! shapes come out with alpha 0, and the default export is unchanged (opaque paper).
use std::collections::BTreeMap;
use std::path::PathBuf;

use layoutcraft_render::{render_png, render_png_with, render_rgba_with, scene_from_document_with_media, to_svg, to_svg_scaled_with_options};
use layoutcraft_vsdx::{import_document, media_bytes, Package};

fn decode_png(png: &[u8]) -> (u32, u32, Vec<u8>) {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png).expect("decode").to_rgba8();
    (image.width(), image.height(), image.into_raw())
}

#[test]
fn a_transparent_export_leaves_the_paper_out_and_the_default_stays_opaque() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public/sources");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("fixture directory")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "vsdx"))
        .collect();
    paths.sort();
    let path = paths.first().expect("a public fixture");
    let package = Package::open(path).expect("open fixture");
    let document = import_document(&package).expect("import fixture");
    let mut media = BTreeMap::new();
    for (id, record) in &document.media {
        if let Some(bytes) = media_bytes(&package, record) {
            media.insert(id.clone(), bytes);
        }
    }
    let scene = scene_from_document_with_media(&document, 0, &media).expect("scene");

    let (w, h, opaque) = decode_png(&render_png(&scene, 1.0).expect("opaque png"));
    let (cw, ch, clear) = decode_png(&render_png_with(&scene, 1.0, true).expect("transparent png"));
    assert_eq!((w, h), (cw, ch), "the same pixels: only the background changes");
    let opaque_clear = opaque.chunks(4).filter(|px| px[3] == 0).count();
    assert_eq!(opaque_clear, 0, "the default export has no fully transparent pixel: the paper covers the page");
    let transparent = clear.chunks(4).filter(|px| px[3] == 0).count();
    assert!(transparent > 0, "a transparent export has transparent areas outside the shapes");
    // Shape pixels are the same in both; the paper pixels (white in the opaque export) become transparent.
    let paper_became_clear = opaque.chunks(4).zip(clear.chunks(4)).filter(|(a, b)| a[3] == 255 && b[3] == 0).count();
    assert!(paper_became_clear > 0, "paper pixels are left out");
    assert!(opaque.chunks(4).zip(clear.chunks(4)).any(|(a, b)| a == b && a[3] > 0), "shapes are still painted");

    // The direct RGBA path agrees with the PNG round trip.
    let (rw, rh, rgba) = render_rgba_with(&scene, 1.0, true).expect("rgba");
    assert_eq!((rw, rh), (w, h));
    assert_eq!(rgba, clear, "render_rgba_with gives the pixels the PNG holds");

    // The transparent SVG leaves the background rectangle out and a later normal SVG still has it.
    let without = to_svg_scaled_with_options(&scene, 1.0, false);
    assert!(!without.contains("fill=\"#ffffff\"/>"), "no paper rectangle");
    let normal = to_svg(&scene);
    assert!(normal.contains("fill=\"#ffffff\"/>"), "the default SVG still draws the paper");
}
