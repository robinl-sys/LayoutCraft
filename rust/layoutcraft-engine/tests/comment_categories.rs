//! Comment categories (docs/88-comment-categories.md, BP-83 slice): defining, renaming and deleting categories, tagging comments,
//! filtering state in list JSON, one undo step per change, persistence in the package and refusals.
use layoutcraft_engine::Engine;

fn with_comment() -> (Engine, String) {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    engine.page_op(20, 0, 0, "|Me|ME|2026-12-25T03:00:00|Please check").unwrap();
    let list: serde_json::Value = serde_json::from_str(&engine.comments_json().unwrap()).unwrap();
    let id = list[0]["id"].as_str().unwrap().to_string();
    (engine, id)
}

fn categories(engine: &Engine) -> Vec<String> {
    serde_json::from_str(&engine.comment_categories_json().unwrap()).unwrap()
}

fn comment(engine: &Engine, id: &str) -> serde_json::Value {
    let list: serde_json::Value = serde_json::from_str(&engine.comments_json().unwrap()).unwrap();
    list.as_array().unwrap().iter().find(|c| c["id"].as_str() == Some(id)).unwrap().clone()
}

#[test]
fn categories_are_added_tagged_renamed_deleted_and_kept_in_the_package() {
    let (mut engine, id) = with_comment();
    assert!(categories(&engine).is_empty());
    assert!(comment(&engine, &id).get("category").is_none(), "an untagged comment has no category field");

    let depth = engine.undo_depth();
    assert_eq!(engine.add_comment_category("  Urgent  ").unwrap(), "Urgent");
    assert_eq!(engine.undo_depth(), depth + 1, "adding a category is one undo step");
    engine.add_comment_category("Review").unwrap();
    assert_eq!(categories(&engine), ["Urgent", "Review"]);
    assert!(engine.add_comment_category("urgent").unwrap_err().contains("already exists"), "a duplicate name without case is refused");
    assert!(engine.add_comment_category("   ").unwrap_err().contains("needs a name"));
    assert!(engine.add_comment_category(&"x".repeat(65)).unwrap_err().contains("64"));
    assert!(engine.add_comment_category("bad\tname").is_err());

    // tagging does not change the edit date and is one undo step
    let edit_date = comment(&engine, &id)["editDate"].as_str().unwrap().to_string();
    let depth = engine.undo_depth();
    engine.set_comment_category(&id, Some("Urgent")).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!(comment(&engine, &id)["category"], "Urgent");
    assert_eq!(comment(&engine, &id)["editDate"], edit_date);
    assert!(engine.set_comment_category(&id, Some("Missing")).unwrap_err().contains("no comment category"));
    assert!(engine.set_comment_category("999", Some("Urgent")).unwrap_err().contains("no comment"));
    engine.undo().unwrap();
    assert!(comment(&engine, &id).get("category").is_none(), "undo clears the tag");

    // a combined edit with text and category is still one undo step
    let depth = engine.undo_depth();
    engine.edit_comment_with_category(&id, Some("Checked"), None, None, Some(Some("Review")), "2026-12-25T03:01:00").unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!(comment(&engine, &id)["category"], "Review");
    assert_eq!(comment(&engine, &id)["text"], "Checked");
    assert_eq!(comment(&engine, &id)["editDate"], "2026-12-25T03:01:00");
    assert!(engine.edit_comment_with_category(&id, None, None, None, None, "").unwrap_err().contains("give text, author, resolved or category"));
    assert!(engine.edit_comment_with_category(&id, Some("x"), None, None, Some(Some("Missing")), "2026-12-25T03:02:00").is_err(), "an unknown category is refused");
    assert!(engine.edit_comment_with_category(&id, Some("x"), None, None, None, "today").is_err(), "a bad date is refused");

    // rename retags comments in one undo step
    let depth = engine.undo_depth();
    engine.rename_comment_category("Review", "Peer review").unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    assert_eq!(categories(&engine), ["Urgent", "Peer review"]);
    assert_eq!(comment(&engine, &id)["category"], "Peer review");
    assert!(engine.rename_comment_category("Review", "Other").unwrap_err().contains("no comment category"));
    assert!(engine.rename_comment_category("Urgent", "Peer review").unwrap_err().contains("already exists"));
    assert!(engine.rename_comment_category("Urgent", "Urgent").unwrap_err().contains("already has that name"));
    engine.rename_comment_category("Urgent", "URGENT").unwrap();
    assert_eq!(categories(&engine), ["URGENT", "Peer review"], "a case-only rename is allowed");
    engine.undo().unwrap();
    assert_eq!(categories(&engine), ["Urgent", "Peer review"]);
    engine.undo().unwrap();
    assert_eq!(categories(&engine), ["Urgent", "Review"]);
    assert_eq!(comment(&engine, &id)["category"], "Review", "undo brings the rename and the tag back together");

    // a category name with XML/JSON special characters survives a save and reopen
    let quoted = "Q&A 'quoted' \"name\"";
    assert_eq!(engine.add_comment_category(quoted).unwrap(), quoted);
    engine.set_comment_category(&id, Some(quoted)).unwrap();
    let bytes = engine.export().unwrap();
    let mut reopened = Engine::default();
    reopened.open(bytes.to_vec()).unwrap();
    assert!(categories(&reopened).contains(&quoted.to_string()));
    assert_eq!(comment(&reopened, &id)["category"], quoted);

    // deleting a category clears its tags and leaves the comment; one undo step
    let depth = reopened.undo_depth();
    reopened.delete_comment_category(quoted).unwrap();
    assert_eq!(reopened.undo_depth(), depth + 1);
    assert!(!categories(&reopened).contains(&quoted.to_string()));
    assert!(comment(&reopened, &id).get("category").is_none(), "the tag was cleared with the category");
    assert_eq!(comment(&reopened, &id)["text"], "Checked", "the comment stays");
    reopened.undo().unwrap();
    assert_eq!(comment(&reopened, &id)["category"], quoted, "undo restores the category and the tag together");
    assert!(reopened.delete_comment_category("Missing").unwrap_err().contains("no comment category"));
    // clearing with edit_comment_with_category
    reopened.edit_comment_with_category(&id, None, None, None, Some(None), "").unwrap();
    assert!(comment(&reopened, &id).get("category").is_none());
}

#[test]
fn categories_work_on_a_drawing_without_comments_and_deleting_a_comment_keeps_them() {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, true, "Page-1").unwrap();
    assert!(categories(&engine).is_empty());
    engine.add_comment_category("Question").unwrap();
    assert_eq!(categories(&engine), ["Question"]);
    engine.page_op(20, 0, 0, "|Me|ME|2026-12-25T03:00:00|A question").unwrap();
    let list: serde_json::Value = serde_json::from_str(&engine.comments_json().unwrap()).unwrap();
    let id = list[0]["id"].as_str().unwrap().to_string();
    engine.set_comment_category(&id, Some("Question")).unwrap();
    engine.page_op(22, 0, 0, &id).unwrap();
    assert_eq!(categories(&engine), ["Question"], "deleting the comment keeps the category");
    let saved = engine.export().unwrap();
    let mut reopened = Engine::default();
    reopened.open(saved.to_vec()).unwrap();
    assert_eq!(categories(&reopened), ["Question"]);
}
