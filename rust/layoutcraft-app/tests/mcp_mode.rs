//! The app is the MCP server when it is started with `--mcp`: no window, the protocol on stdin and stdout, and it ends when stdin closes
//! (docs/32-mcp.md). An AI client starts it exactly so.
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn the_app_answers_the_mcp_handshake_with_mcp_and_ends_when_stdin_closes() {
    let root = std::env::temp_dir().join("layoutcraft-app-mcp-mode-test");
    std::fs::create_dir_all(&root).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_layoutcraft-app"))
        .arg("--mcp")
        .arg("--root")
        .arg(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2024-11-05","capabilities":{{}},"clientInfo":{{"name":"test","version":"0"}}}}}}"#).unwrap();
    writeln!(stdin, r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#).unwrap();
    writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
    drop(stdin);
    // stdin closed: the server ends by itself (no window is waiting)
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{:?}", output.status);
    let text = String::from_utf8(output.stdout).unwrap();
    let answers: Vec<serde_json::Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(answers.len(), 2, "an answer to initialize and to tools/list, none to the notification: {text}");
    assert!(answers[0]["result"]["serverInfo"].is_object());
    assert!(answers[1]["result"]["tools"].as_array().is_some_and(|tools| tools.len() > 50));
    let _ = std::fs::remove_dir(&root);
}
