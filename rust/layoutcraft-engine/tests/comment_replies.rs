//! Todo T3-12 step 1: replies to comments. A reply is a comment on the same page and shape that names its parent.
use layoutcraft_engine::Engine;
use serde_json::Value;

const NOW: &str = "2026-12-16T20:00:00";

fn list(engine: &Engine) -> Vec<Value> {
    serde_json::from_str::<Value>(&engine.comments_json().unwrap()).unwrap().as_array().unwrap().clone()
}

fn with_thread() -> (Engine, String) {
    let mut engine = Engine::default();
    engine.new_blank(8.0, 6.0, false, "Page-1").unwrap();
    let shape = engine.draw(0, 0, 1.0, 1.0, 3.0, 2.0).unwrap();
    engine.page_op(20, 0, 0, &format!("{shape}|Ann|A|{NOW}|Is this right?")).unwrap();
    (engine, shape)
}

#[test]
fn a_reply_sits_on_the_same_shape_and_names_its_parent() {
    let (mut engine, shape) = with_thread();
    let first = list(&engine)[0]["id"].as_str().unwrap().to_string();
    assert!(list(&engine)[0].get("parent").is_none(), "a comment that starts a thread is listed as before");
    engine.page_op(47, 0, 0, &format!("{first}|Bob|B|{NOW}|Yes, it is.")).unwrap();
    let all = list(&engine);
    assert_eq!(all.len(), 2);
    let reply = &all[1];
    assert_eq!((reply["parent"].as_str(), reply["shape"].as_str(), reply["page"].as_i64(), reply["author"].as_str()), (Some(first.as_str()), Some(shape.as_str()), Some(0), Some("Bob")));
    // a reply to a reply stays in the thread
    let second = reply["id"].as_str().unwrap().to_string();
    engine.page_op(47, 0, 0, &format!("{second}|Ann|A|{NOW}|Thanks | with a bar")).unwrap();
    assert_eq!(list(&engine)[2]["text"], "Thanks | with a bar", "the text may hold the separator");
}

#[test]
fn replies_survive_a_save_and_reopen() {
    let (mut engine, _) = with_thread();
    let first = list(&engine)[0]["id"].as_str().unwrap().to_string();
    engine.page_op(47, 0, 0, &format!("{first}|Bob|B|{NOW}|Yes")).unwrap();
    let bytes = engine.export().unwrap().to_vec();
    let mut again = Engine::default();
    again.open(bytes).unwrap();
    assert_eq!(list(&again)[1]["parent"].as_str(), Some(first.as_str()));
}

#[test]
fn deleting_a_comment_deletes_its_replies_and_one_undo_brings_them_back() {
    let (mut engine, _) = with_thread();
    let first = list(&engine)[0]["id"].as_str().unwrap().to_string();
    engine.page_op(47, 0, 0, &format!("{first}|Bob|B|{NOW}|one")).unwrap();
    let second = list(&engine)[1]["id"].as_str().unwrap().to_string();
    engine.page_op(47, 0, 0, &format!("{second}|Ann|A|{NOW}|two")).unwrap();
    engine.page_op(20, 0, 0, &format!("|Cy|C|{NOW}|an unrelated comment on the page")).unwrap();
    assert_eq!(list(&engine).len(), 4);
    let depth = engine.undo_depth();
    engine.page_op(22, 0, 0, &first).unwrap();
    assert_eq!(list(&engine).len(), 1, "the comment, its reply and the reply to the reply are gone; the other thread stays");
    assert_eq!(engine.undo_depth(), depth + 1, "one undo step");
    assert!(engine.undo().unwrap());
    assert_eq!(list(&engine).len(), 4);
}

#[test]
fn a_reply_to_nothing_or_with_no_text_is_refused() {
    let (mut engine, _) = with_thread();
    let before = engine.export().unwrap().to_vec();
    assert!(engine.page_op(47, 0, 0, &format!("999|Bob|B|{NOW}|x")).unwrap_err().contains("no comment"));
    assert!(engine.page_op(47, 0, 0, &format!("1|Bob|B|{NOW}|  ")).is_err());
    assert!(engine.page_op(47, 0, 0, "1|only|three").is_err());
    assert_eq!(engine.export().unwrap().to_vec(), before);
}
