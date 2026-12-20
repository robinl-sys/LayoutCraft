//! Spelling check of page texts (F7): the English dictionary built into the engine finds misspellings with byte ranges and suggestions.
use layoutcraft_engine::Engine;

fn drawing() -> (Engine, String) {
    let mut engine = Engine::default();
    engine.new_blank(11.0, 8.5, false, "Page-1").unwrap();
    let id = engine.draw(0, 0, 1.0, 1.0, 4.0, 2.0).unwrap();
    engine.edit(0, 8, &format!("{id}\nBackgroud recieve with BPMN and the"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    (engine, id)
}

#[test]
fn misspellings_are_found_with_their_ranges_and_suggestions() {
    let (engine, owner) = drawing();
    let issues: serde_json::Value = serde_json::from_str(&engine.spellcheck_page_json(0, &[]).unwrap()).unwrap();
    let issues = issues.as_array().unwrap();
    let words: Vec<&str> = issues.iter().map(|i| i["word"].as_str().unwrap()).collect();
    assert_eq!(words, ["Backgroud", "recieve"], "acronyms and ordinary words are left alone: {issues:?}");
    let text = "Backgroud recieve with BPMN and the";
    for issue in issues {
        assert_eq!(issue["owner"].as_str(), Some(owner.as_str()));
        let (start, end) = (issue["start"].as_u64().unwrap() as usize, issue["end"].as_u64().unwrap() as usize);
        assert_eq!(&text[start..end], issue["word"].as_str().unwrap());
        let suggestions: Vec<&str> = issue["suggestions"].as_array().unwrap().iter().filter_map(|s| s.as_str()).collect();
        if issue["word"] == "Backgroud" {
            assert!(suggestions.contains(&"Background"), "{suggestions:?}");
        } else {
            assert!(suggestions.contains(&"receive"), "{suggestions:?}");
        }
    }
    // a word added by the person is not reported
    let fewer: serde_json::Value = serde_json::from_str(&engine.spellcheck_page_json(0, &["Backgroud".to_string()]).unwrap()).unwrap();
    assert_eq!(fewer.as_array().unwrap().len(), 1);
}

#[test]
fn no_document_is_an_error() {
    let engine = Engine::default();
    assert!(engine.spellcheck_page_json(0, &[]).is_err());
}
