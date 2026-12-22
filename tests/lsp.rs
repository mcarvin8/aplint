use lsp_server::Message;
use lsp_types::Url;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn request(id: i32, method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
}
fn notify(method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0","method":method,"params":params})
}
fn open(uri: &Url, text: &str) -> Value {
    notify(
        "textDocument/didOpen",
        json!({"textDocument":{"uri":uri,"text":text,"languageId":"apex","version":1}}),
    )
}
fn exchange(root: &Path, messages: Vec<Value>, status: i32) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .arg("server")
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = Vec::new();
    for message in messages {
        let body = message.to_string();
        write!(input, "Content-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
    }
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(status), "{out:?}");
    let mut reader = &out.stdout[..];
    let mut responses = Vec::new();
    while let Some(message) = Message::read(&mut reader).unwrap() {
        responses.push(serde_json::to_value(message).unwrap());
    }
    responses
}
fn range(line: u32, col: u32) -> Value {
    json!({"start":{"line":line,"character":col},"end":{"line":line,"character":col+1}})
}

#[test]
fn unsaved_versioned_diagnostics_and_actions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("my project");
    fs::create_dir(&root).unwrap();
    let path = root.join("X.cls");
    fs::write(&path, "class OnDisk {}").unwrap();
    fs::write(
        root.join("aplint.toml"),
        "select=['AL212','AL901']\n[rules.AL212]\nseverity='error'",
    )
    .unwrap();
    let uri = Url::from_file_path(&path).unwrap();
    let doc = json!({"uri":uri});
    let text = "@istest class X {\r\n String s = '\u{1f680}';  \r\n}";
    let col = " String s = '\u{1f680}';".encode_utf16().count() as u32;
    let action = |id, context| {
        request(
            id,
            "textDocument/codeAction",
            json!({"textDocument":doc,"range":range(0,0),"context":context}),
        )
    };
    let change = |version, text: &str| {
        notify(
            "textDocument/didChange",
            json!({"textDocument":{"uri":uri,"version":version},"contentChanges":[{"text":text}]}),
        )
    };
    let quick = json!({"diagnostics":[{"range":range(0,0),"code":"AL212","source":"aplint","message":"case"}]});
    let all = json!({"diagnostics":[],"only":["source.fixAll"]});
    let result = exchange(
        dir.path(),
        vec![
            request(
                0,
                "initialize",
                json!({"rootUri":Url::from_directory_path(root).unwrap(),"capabilities":{"workspace":{"workspaceEdit":{"documentChanges":true}}}}),
            ),
            notify("initialized", json!({})),
            open(&uri, text),
            action(1, quick.clone()),
            action(2, all.clone()),
            change(3, "class X {}"),
            change(2, text),
            change(3, text),
            action(3, quick),
            notify("textDocument/didClose", json!({"textDocument":doc})),
            change(4, text),
            action(4, all),
            request(5, "shutdown", Value::Null),
            notify("exit", Value::Null),
        ],
        0,
    );
    assert_eq!(result.len(), 9, "{result:?}");
    assert_eq!(
        result[0]["result"]["capabilities"]["textDocumentSync"]["change"],
        1
    );
    assert_eq!(result[1]["method"], "textDocument/publishDiagnostics");
    let published = &result[1]["params"];
    assert_eq!(published["uri"], uri.as_str());
    assert_eq!(published["version"], 1);
    let ds = published["diagnostics"].as_array().unwrap();
    assert_eq!(ds.len(), 2);
    let case = ds.iter().find(|d| d["code"] == "AL212").unwrap();
    assert_eq!(case["range"], range(0, 0));
    assert_eq!(case["severity"], 1);
    assert_eq!(case["source"], "aplint");
    let whitespace = ds.iter().find(|d| d["code"] == "AL901").unwrap();
    assert_eq!(whitespace["range"], range(1, col));
    assert_eq!(whitespace["severity"], 3);
    let quick = &result[2]["result"][0];
    assert_eq!(quick["kind"], "quickfix");
    let edit = &quick["edit"]["documentChanges"][0];
    assert_eq!(edit["textDocument"]["version"], 1);
    assert_eq!(
        edit["edits"][0]["newText"],
        text.replace("istest", "IsTest")
    );
    assert_eq!(
        edit["edits"][0]["range"]["end"],
        json!({"line":2,"character":1})
    );
    let all = &result[3]["result"][0];
    assert_eq!(all["kind"], "source.fixAll.aplint");
    assert_eq!(
        all["edit"]["documentChanges"][0]["edits"][0]["newText"],
        text.replace("istest", "IsTest").replace(";  ", ";")
    );
    assert_eq!(result[4]["params"]["version"], 3);
    assert_eq!(result[4]["params"]["diagnostics"], json!([]));
    assert_eq!(result[5]["result"], json!([]));
    assert_eq!(result[6]["params"]["diagnostics"], json!([]));
    assert_eq!(result[7]["result"], json!([]));
    assert_eq!(result[8]["id"], 5);
    assert_eq!(fs::read_to_string(path).unwrap(), "class OnDisk {}");
}

#[test]
fn workspace_filters_flow_and_custom_regex() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("aplint.toml"),
        r#"select=['AL705','AL212','Terms']
exclude=['ignored']
[per-file-ignores]
"Skip.cls"=['AL212']
[[regex]]
name='Terms'
message='Change word'
pattern='word'
files=['*.txt']
"#,
    )
    .unwrap();
    let file = |name: &str| Url::from_file_path(root.join(name)).unwrap();
    let out = exchange(
        root,
        vec![
            request(
                0,
                "initialize",
                json!({"workspaceFolders":[{"uri":Url::from_directory_path(root).unwrap(),"name":"local"}]}),
            ),
            open(&file("ignored/X.cls"), "@istest class X {}"),
            open(&file("Skip.cls"), "@istest class Skip {}"),
            open(
                &file("X.flow-meta.xml"),
                include_str!("fixtures/rules/AL705.flow-meta.xml"),
            ),
            open(&file("notes here.txt"), "\u{1f680} word"),
            open(&file("X.cls"), "@istest class X {}"),
            request(
                1,
                "textDocument/codeAction",
                json!({"textDocument":{"uri":file("X.cls")},"range":range(0,0),"context":{"diagnostics":[],"only":["source.fixAll.aplint"]}}),
            ),
            request(2, "shutdown", Value::Null),
            notify("exit", Value::Null),
        ],
        0,
    );
    for response in &out[1..3] {
        assert_eq!(response["params"]["diagnostics"], json!([]));
    }
    assert_eq!(out[3]["params"]["diagnostics"][0]["code"], "AL705");
    let custom = &out[4]["params"]["diagnostics"][0];
    assert_eq!(custom["code"], "Terms");
    assert_eq!(custom["message"], "Change word");
    assert_eq!(custom["range"], range(0, 3));
    assert_eq!(custom["severity"], 2);
    assert_eq!(
        out[6]["result"][0]["edit"]["changes"][file("X.cls").as_str()][0]["newText"],
        "@IsTest class X {}"
    );
}

#[test]
fn handle_invalid_requests_and_exit_status() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let out = exchange(
        root,
        vec![
            request(0, "unknown", Value::Null),
            request(1, "initialize", json!({})),
            request(2, "initialize", json!({})),
            request(3, "unknown", Value::Null),
            request(4, "textDocument/codeAction", Value::Null),
            notify("textDocument/didOpen", Value::Null),
            request(5, "shutdown", Value::Null),
            request(6, "shutdown", Value::Null),
            notify("textDocument/didOpen", Value::Null),
            notify("exit", Value::Null),
        ],
        0,
    );
    assert_eq!(out[0]["error"]["code"], -32002);
    assert_eq!(out[2]["error"]["code"], -32600);
    assert_eq!(out[3]["error"]["code"], -32601);
    assert_eq!(out[4]["error"]["code"], -32602);
    assert_eq!(out[5]["method"], "window/logMessage");
    assert_eq!(out[7]["error"]["code"], -32600);
    assert_eq!(out.len(), 8);
    fs::write(root.join("aplint.toml"), "unknown_option = true").unwrap();
    let failed = exchange(
        root,
        vec![
            request(7, "initialize", json!({})),
            notify("exit", Value::Null),
            request(8, "initialize", json!({})),
        ],
        1,
    );
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0]["error"]["code"], -32603);
    assert!(exchange(root, vec![notify("exit", Value::Null)], 1).is_empty());
    assert!(exchange(root, vec![], 1).is_empty());
}

#[test]
fn match_only_current_aplint_findings() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("aplint.toml"), "select=['AL212']").unwrap();
    let uri = Url::from_file_path(root.join("Example.cls")).unwrap();
    let action = |id, source: &str, col, only: &str| {
        request(
            id,
            "textDocument/codeAction",
            json!({
                "textDocument":{"uri":uri},"range":range(0,col),
                "context":{"only":[only],"diagnostics":[{"range":range(0,col),"source":source,"code":"AL212","message":"case"}]}
            }),
        )
    };
    let out = exchange(
        root,
        vec![
            request(0, "initialize", json!({})),
            open(&uri, "@istest class Example {}"),
            action(1, "another", 0, "quickfix"),
            action(2, "aplint", 3, "quickfix"),
            action(3, "aplint", 0, "refactor"),
            action(4, "aplint", 0, "quickfix"),
            request(5, "shutdown", Value::Null),
            notify("exit", Value::Null),
        ],
        0,
    );
    for response in &out[2..5] {
        assert_eq!(response["result"], json!([]));
    }
    assert_eq!(out[5]["result"][0]["kind"], "quickfix");
}
