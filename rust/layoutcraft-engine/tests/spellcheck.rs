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
fn whole_document_check_reports_each_page() {
    let (mut engine, owner) = drawing();
    engine.page_op(1, 0, 0, "Page-2").unwrap();
    let second = engine.draw(1, 0, 1.0, 1.0, 4.0, 2.0).unwrap();
    engine.edit(1, 8, &format!("{second}\nA recieve"), 0.0, 0.0, 0.0, 0.0, 0).unwrap();
    let issues: serde_json::Value = serde_json::from_str(&engine.spellcheck_document_json(&[]).unwrap()).unwrap();
    let rows: Vec<(u64, &str, &str)> = issues
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["page"].as_u64().unwrap(), i["owner"].as_str().unwrap(), i["word"].as_str().unwrap()))
        .collect();
    assert_eq!(rows, [(0, owner.as_str(), "Backgroud"), (0, owner.as_str(), "recieve"), (1, second.as_str(), "recieve")], "{issues}");
    // an extra word is accepted on every page
    let fewer: serde_json::Value = serde_json::from_str(&engine.spellcheck_document_json(&["recieve".to_string()]).unwrap()).unwrap();
    assert_eq!(fewer.as_array().unwrap().len(), 1);
    assert_eq!(fewer[0]["page"], 0);
}

#[test]
fn any_text_can_be_checked_for_live_underlines() {
    let engine = Engine::default();
    let text = "Backgroud recieve with BPMN and the";
    let ranges: serde_json::Value = serde_json::from_str(&engine.spellcheck_ranges_json(text, &[])).unwrap();
    let issues = ranges.as_array().unwrap();
    let words: Vec<&str> = issues.iter().map(|i| i["word"].as_str().unwrap()).collect();
    assert_eq!(words, ["Backgroud", "recieve"]);
    for issue in issues {
        let (start, end) = (issue["start"].as_u64().unwrap() as usize, issue["end"].as_u64().unwrap() as usize);
        assert_eq!(&text[start..end], issue["word"].as_str().unwrap());
        assert!(issue.get("suggestions").is_none(), "ranges only, no slow suggestions: {issue}");
    }
    let fewer: serde_json::Value = serde_json::from_str(&engine.spellcheck_ranges_json(text, &["Backgroud".to_string()])).unwrap();
    assert_eq!(fewer.as_array().unwrap().len(), 1);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&engine.spellcheck_ranges_json("Background receive", &[])).unwrap().as_array().unwrap().len(), 0);
}

#[test]
fn no_document_is_an_error() {
    let engine = Engine::default();
    assert!(engine.spellcheck_page_json(0, &[]).is_err());
    assert!(engine.spellcheck_document_json(&[]).is_err());
}
