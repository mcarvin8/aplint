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
    run_server(root, messages, status, &[])
}

fn project(root: &Path, mut events: Vec<Value>) -> Vec<Value> {
    let uri = Url::from_directory_path(root).unwrap();
    events.insert(0, request(0, "initialize", json!({"rootUri":uri})));
    events.push(request(99, "shutdown", Value::Null));
    events.push(notify("exit", Value::Null));
    let mut replies = run_server(root, events, 0, &["--project"]);
    assert_eq!(replies.remove(0)["result"]["serverInfo"]["name"], "aplint");
    assert_eq!(replies.pop().unwrap()["id"], 99);
    replies
}

fn run_server(root: &Path, messages: Vec<Value>, status: i32, args: &[&str]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .arg("server")
        .args(args)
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

fn changed(uri: &Url, version: i32, text: &str) -> Value {
    notify(
        "textDocument/didChange",
        json!({
            "textDocument":{"uri":uri,"version":version},"contentChanges":[{"text":text}]
        }),
    )
}

fn close(uri: &Url) -> Value {
    notify("textDocument/didClose", json!({"textDocument":{"uri":uri}}))
}

fn expect_codes(reply: &Value, uri: &Url, version: i32, expected: &[&str]) {
    let params = &reply["params"];
    assert_eq!(params["uri"], json!(uri), "{reply}");
    assert_eq!(params["version"], version);
    let codes: Vec<_> = params["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, expected, "{reply}");
}

#[test]
fn flow_edit_preserves_apex_project_findings() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("aplint.toml"), "select=['AL310','AL701']").unwrap();
    fs::write(
        root.join("Caller.cls"),
        "class Caller { void useIt() { Service.run(); } }",
    )
    .unwrap();
    let service = Url::from_file_path(root.join("Service.cls")).unwrap();
    let flow = Url::from_file_path(root.join("Edit.flow-meta.xml")).unwrap();
    let source = "class Service {\n public static void run() {}\n public static void stale() {}\n}";
    let out = project(root, vec![open(&service, source), open(&flow, "<Flow/>")]);
    assert_eq!(out.len(), 2, "{out:?}");
    expect_codes(&out[0], &service, 1, &["AL310"]);
    expect_codes(&out[1], &flow, 1, &[]);
}

#[test]
fn project_callers_use_open_text_and_restore_disk_on_close() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("aplint.toml"), "select=['AL310']").unwrap();
    fs::write(
        root.join("sfdx-project.json"),
        r#"{"packageDirectories":[{"path":"lib"},{"path":"app"}]}"#,
    )
    .unwrap();
    fs::create_dir(root.join("lib")).unwrap();
    fs::create_dir(root.join("app")).unwrap();
    let service = Url::from_file_path(root.join("lib/Service.cls")).unwrap();
    let caller = Url::from_file_path(root.join("app/Caller.cls")).unwrap();
    let source = "class Service {\n public static void run() {}\n public static void stale() {}\n}";
    let one = "class Caller { void useIt() { Service.run(); } }";
    let both = "class Caller { void useIt() { Service.run(); Service.stale(); } }";
    fs::write(root.join("app/Caller.cls"), one).unwrap();
    fs::write(root.join("Outside.cls"), both).unwrap();
    let out = project(
        root,
        vec![
            open(&service, source),
            open(&caller, one),
            changed(&caller, 2, both),
            changed(&caller, 1, one),
            close(&caller),
        ],
    );
    assert_eq!(out.len(), 6, "{out:?}");
    expect_codes(&out[0], &service, 1, &["AL310"]);
    assert_eq!(
        out[0]["params"]["diagnostics"][0]["range"]["start"]["line"],
        2
    );
    expect_codes(&out[1], &caller, 1, &[]);
    expect_codes(&out[2], &caller, 2, &[]);
    expect_codes(&out[3], &service, 1, &[]);
    assert_eq!(out[4]["params"]["diagnostics"], json!([]));
    expect_codes(&out[5], &service, 1, &["AL310"]);
}

#[test]
fn project_interface_implementation_can_be_unsaved() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("aplint.toml"), "select=['AL417']").unwrap();
    fs::write(root.join("Key.cls"), "public interface Key {}").unwrap();
    let client = Url::from_file_path(root.join("Client.cls")).unwrap();
    let base = Url::from_file_path(root.join("Base.cls")).unwrap();
    let out = project(
        root,
        vec![
            open(&client, "class Client { Map<Key,String> values; }"),
            open(
                &base,
                "abstract class Base implements Key { public Integer hashCode(){return 1;} }",
            ),
            close(&base),
        ],
    );
    assert_eq!(out.len(), 5, "{out:?}");
    expect_codes(&out[0], &client, 1, &[]);
    expect_codes(&out[2], &client, 1, &["AL417"]);
    expect_codes(&out[4], &client, 1, &[]);
}

#[test]
fn project_subflow_cycle_changes_in_both_open_documents() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("aplint.toml"), "select=['AL701']").unwrap();
    let caller = Url::from_file_path(root.join("AL701.flow-meta.xml")).unwrap();
    let callee = Url::from_file_path(root.join("AL701_callee.flow-meta.xml")).unwrap();
    let a = include_str!("fixtures/rules/AL701.flow-meta.xml");
    let b = include_str!("fixtures/rules/AL701_callee.flow-meta.xml");
    fs::write(callee.to_file_path().unwrap(), b).unwrap();
    let out = project(
        root,
        vec![
            open(&caller, a),
            open(&callee, b),
            changed(&callee, 2, "<Flow/>"),
            close(&callee),
        ],
    );
    assert_eq!(out.len(), 6, "{out:?}");
    expect_codes(&out[0], &caller, 1, &["AL701"]);
    expect_codes(&out[1], &callee, 1, &["AL701"]);
    expect_codes(&out[2], &callee, 2, &[]);
    expect_codes(&out[3], &caller, 1, &[]);
    expect_codes(&out[5], &caller, 1, &["AL701"]);
}

#[test]
fn project_exclusions_and_root_boundaries_apply_to_unsaved_callers() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("aplint.toml"),
        "select=['AL310']\nexclude=['ignored']",
    )
    .unwrap();
    let service = Url::from_file_path(root.join("Service.cls")).unwrap();
    let excluded = Url::from_file_path(root.join("ignored/Caller.cls")).unwrap();
    let outside = Url::from_file_path(dir.path().join("Caller.cls")).unwrap();
    let caller = "class Caller { void go(){ Service.run(); } }";
    let out = project(
        &root,
        vec![
            open(&excluded, caller),
            open(&outside, caller),
            open(
                &service,
                "class Service { public static void run(){} public static void stale(){} }",
            ),
        ],
    );
    assert_eq!(out.len(), 3);
    expect_codes(&out[0], &excluded, 1, &[]);
    expect_codes(&out[2], &service, 1, &[]);
}

#[test]
fn project_fix_preview_preserves_cross_file_findings() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("aplint.toml"), "select=['AL417','AL901']").unwrap();
    fs::write(root.join("Key.cls"), "interface Key {}").unwrap();
    fs::write(
        root.join("Base.cls"),
        "abstract class Base implements Key { public Integer hashCode(){return 1;} }",
    )
    .unwrap();
    let client = Url::from_file_path(root.join("Client.cls")).unwrap();
    let text = "class Client { Map<Key,String> values; }  \n";
    let out = project(
        root,
        vec![
            open(&client, text),
            request(
                1,
                "textDocument/codeAction",
                json!({
                    "textDocument":{"uri":client},"range":range(0,0),
                    "context":{"diagnostics":[],"only":["source.fixAll.aplint"]}
                }),
            ),
            changed(&client, 2, text),
        ],
    );
    expect_codes(&out[0], &client, 1, &["AL417", "AL901"]);
    assert_eq!(
        out[1]["result"][0]["edit"]["changes"][client.as_str()][0]["newText"],
        text.replace("  \n", "\n")
    );
    expect_codes(&out[2], &client, 2, &["AL417", "AL901"]);
}

#[test]
fn xpath_diagnostics_follow_unsaved_apex_in_both_modes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("aplint.toml"),
        r#"select=['xpath']
[[xpath]]
name='Policy'
expression="//MethodCallExpression[@MethodName='debug']"
pmd_message=true
message='Review {0}'
severity='error'
"#,
    )
    .unwrap();
    let uri = Url::from_file_path(root.join("Example.cls")).unwrap();
    for args in [&[][..], &["--project"][..]] {
        let out = run_server(
            root,
            vec![
                request(
                    0,
                    "initialize",
                    json!({"rootUri":Url::from_directory_path(root).unwrap()}),
                ),
                open(&uri, "class Example { void f(){ System.debug(1); } }"),
                notify(
                    "textDocument/didChange",
                    json!({"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":"class Example {}"}]}),
                ),
                request(1, "shutdown", Value::Null),
                notify("exit", Value::Null),
            ],
            0,
            args,
        );
        let hit = &out[1]["params"]["diagnostics"][0];
        assert_eq!(hit["code"], "Policy");
        assert_eq!(hit["severity"], 1);
        assert_eq!(hit["message"], "Review debug");
        assert_eq!(hit["range"], range(0, 26));
        assert_eq!(out[2]["params"]["diagnostics"], json!([]));
    }
}

#[test]
fn lwc_imports_use_utf16_ranges_on_unsaved_edits() {
    javascript_edit(
        "lwc",
        "lwc/example/example.js",
        "import 'wire-service';",
        "import { wire } from 'lwc';",
        "LP031",
    );
}

#[test]
fn typescript_lwc_imports_use_utf16_ranges_on_unsaved_edits() {
    javascript_edit(
        "lwc",
        "lwc/example/example.ts",
        "import 'wire-service'; export const id: string = 'abc';",
        "import { wire } from 'lwc'; export const id: string = 'abc';",
        "LP031",
    );
}

#[test]
fn aura_events_use_utf16_ranges_on_unsaved_edits() {
    javascript_edit(
        "aura",
        "aura/Card/CardHelper.js",
        "$A.getEvt('c:Ready');",
        "$A.getEvt('markup://c:Ready');",
        "AU003",
    );
}

fn javascript_edit(category: &str, path: &str, before: &str, after: &str, code: &str) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("aplint.toml"), format!("select=['{category}']")).unwrap();
    let uri = Url::from_file_path(root.join(path)).unwrap();
    let out = exchange(
        root,
        vec![
            request(
                0,
                "initialize",
                json!({"rootUri":Url::from_directory_path(root).unwrap()}),
            ),
            open(&uri, &format!("/* \u{1f680} */ {before}")),
            notify(
                "textDocument/didChange",
                json!({"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":after}]}),
            ),
            request(1, "shutdown", Value::Null),
            notify("exit", Value::Null),
        ],
        0,
    );
    let d = &out[1]["params"]["diagnostics"][0];
    assert_eq!(d["code"], code);
    assert_eq!(d["range"], range(0, 9));
    assert_eq!(out[2]["params"]["diagnostics"], json!([]));
}
