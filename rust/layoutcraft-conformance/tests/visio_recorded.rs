//! What Visio itself made of the public fixtures, recorded by `tools/record-visio-roundtrip.ps1` on a maintainer's machine (CI has no Visio), is
//! compared with what our importer reads from the same files: the same pages, the same number of top-level shapes and connectors, the same
//! texts. A change of the writer or the importer that Visio would see differently shows up here without Visio being present.
use serde_json::Value;
use std::path::Path;

fn read(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn our_reading_of_each_public_fixture_matches_what_visio_recorded() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/public");
    let recorded = read(&root.join("visio-recorded.json"));
    let fixtures = recorded["fixtures"].as_object().expect("fixtures");
    assert!(fixtures.len() >= 7, "every public fixture is recorded");
    let manifest = read(&root.join("manifest.json"));
    for entry in manifest["fixtures"].as_array().unwrap() {
        let id = entry["id"].as_str().unwrap();
        let seen = fixtures.get(id).unwrap_or_else(|| panic!("{id} is not in visio-recorded.json; run tools/record-visio-roundtrip.ps1"));
        assert_eq!(seen["savedByVisio"], true, "{id}: Visio saves the fixture");
        let model = read(&root.join(entry["model"].as_str().unwrap()));
        let ours = model["pages"].as_array().unwrap();
        let theirs = seen["opened"]["pages"].as_array().unwrap();
        assert_eq!(ours.len(), theirs.len(), "{id}: the number of pages");
        for (page, visio) in ours.iter().zip(theirs) {
            let name = page["name"].as_str().unwrap();
            assert_eq!(visio["name"].as_str(), Some(name), "{id}: the page name");
            let shapes = page["shapes"].as_array().unwrap();
            let connectors = page["connectors"].as_array().map_or(0, Vec::len);
            // Visio counts a group as one shape: members are ours alone
            let mut top = shapes.iter().filter(|s| s["group"].is_null()).count();
            let mut roots: Vec<&str> = shapes.iter().filter_map(|s| s["group"]["rootId"].as_str()).collect();
            roots.sort_unstable();
            roots.dedup();
            top += roots.len();
            assert_eq!(visio["shapes"].as_u64().unwrap() as usize, top + connectors, "{id}/{name}: top-level shapes and connectors");
            assert_eq!(visio["oneD"].as_u64().unwrap() as usize, connectors, "{id}/{name}: connectors");
            let mut texts: Vec<String> = shapes.iter().filter(|s| s["group"].is_null()).filter_map(|s| s["label"].as_str()).filter(|t| !t.is_empty()).map(str::to_string).collect();
            texts.sort();
            let mut recorded_texts: Vec<String> = visio["texts"].as_array().unwrap().iter().filter_map(|t| t.as_str()).map(str::to_string).collect();
            recorded_texts.sort();
            assert_eq!(texts, recorded_texts, "{id}/{name}: the texts");
        }
    }
}
