//! `layoutcraft-mcp --root <folder>`: one JSON-RPC 2.0 message per line on stdin, the answers on stdout (docs/35-mcp-native.md).
//! The same server is in the app: `layoutcraft-app --mcp --root <folder>` (docs/32-mcp.md).
fn main() {
    let args: Vec<String> = std::env::args().collect();
    layoutcraft_mcp::serve_stdio(layoutcraft_mcp::root_from_args(&args));
}
