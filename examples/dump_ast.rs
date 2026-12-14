//! Print the tree-sitter AST of an Apex file: `cargo run --example dump_ast -- Foo.cls`.
//! Handy when writing a rule and you need the node kinds and field names.
fn main() {
    let path = std::env::args().nth(1).expect("usage: dump_ast <file.cls>");
    let src = std::fs::read_to_string(&path).expect("read file");
    let mut p = tree_sitter::Parser::new();
    p.set_language(&tree_sitter_sfapex::apex::LANGUAGE.into())
        .expect("load Apex grammar");
    let tree = p.parse(&src, None).expect("parse");
    let mut cursor = tree.walk();
    let mut depth = 0usize;
    loop {
        let n = cursor.node();
        if n.is_named() {
            let field = cursor
                .field_name()
                .map(|f| format!("{f}: "))
                .unwrap_or_default();
            let text = if n.child_count() == 0 {
                format!(" {:?}", &src[n.byte_range()])
            } else {
                String::new()
            };
            println!(
                "{}{field}{} [{}:{}]{text}",
                "  ".repeat(depth),
                n.kind(),
                n.start_position().row + 1,
                n.start_position().column + 1
            );
        }
        if cursor.goto_first_child() {
            depth += 1;
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
            depth -= 1;
        }
    }
}
