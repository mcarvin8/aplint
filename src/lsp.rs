//! Single-workspace, full-document LSP over stdio. Only protocol frames go to stdout.
use crate::{
    Workspace,
    diagnostic::{Diagnostic, Severity},
};
use anyhow::Result;
use lsp_server::{Message, Notification, Request, Response};
use lsp_types::{
    CodeActionParams, Diagnostic as LspDiagnostic, DiagnosticSeverity, DidChangeTextDocumentParams,
    DidCloseTextDocumentParams, DidOpenTextDocumentParams, NumberOrString, Position, Range, Url,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

pub(crate) fn run(load: impl Fn(&Path) -> Result<Workspace>) -> Result<u8> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut server = Server::default();
    while let Some(message) = Message::read(&mut input)? {
        let replies = match message {
            Message::Request(req) => vec![Message::Response(server.request(req, &load))],
            Message::Notification(note) if note.method == "exit" => {
                return Ok(u8::from(!server.shutdown));
            }
            Message::Notification(note) if !server.shutdown => match server.notify(note) {
                Ok(notes) => notes.into_iter().map(Message::Notification).collect(),
                Err(err) => vec![Message::Notification(Notification::new(
                    "window/logMessage".into(),
                    json!({"type":2,"message":err.to_string()}),
                ))],
            },
            _ => continue,
        };
        for reply in replies {
            reply.write(&mut output)?;
        }
        io::Write::flush(&mut output)?;
    }
    Ok(u8::from(!server.shutdown))
}

/// Exercise the editor handlers in memory without filesystem discovery or stdio.
#[cfg(feature = "bench-internals")]
pub fn benchmark_session() -> impl FnMut(Message) -> Message {
    let mut server = Server::default();
    move |message| match message {
        Message::Notification(note) => {
            Message::Notification(server.notify(note).unwrap().pop().unwrap())
        }
        Message::Request(req) => Message::Response(
            server.request(req, |root| Workspace::new(crate::config::Config::new(root))),
        ),
        Message::Response(_) => unreachable!(),
    }
}

#[derive(Default)]
struct Server {
    workspace: Option<Workspace>,
    documents: HashMap<Url, Document>,
    shutdown: bool,
    versioned_edits: bool,
}

impl Server {
    fn request(&mut self, req: Request, load: impl Fn(&Path) -> Result<Workspace>) -> Response {
        let Request { id, method, params } = req;
        if self.shutdown {
            return Response::new_err(id, -32600, "Server has shut down".into());
        }
        if method == "initialize" {
            if self.workspace.is_some() {
                return Response::new_err(id, -32600, "Already initialized".into());
            }
            let root = params
                .pointer("/workspaceFolders/0/uri")
                .or_else(|| params.get("rootUri"))
                .and_then(Value::as_str)
                .and_then(|uri| Url::parse(uri).ok())
                .and_then(|url| url.to_file_path().ok())
                .unwrap_or_else(|| PathBuf::from("."));
            match load(&root) {
                Ok(workspace) => self.workspace = Some(workspace),
                Err(e) => return Response::new_err(id, -32603, format!("{e:#}")),
            }
            self.versioned_edits = params
                .pointer("/capabilities/workspace/workspaceEdit/documentChanges")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            return Response::new_ok(
                id,
                json!({
                    "serverInfo":{"name":"aplint","version":env!("CARGO_PKG_VERSION")},
                    "capabilities":{"positionEncoding":"utf-16","textDocumentSync":{"openClose":true,"change":1},
                        "codeActionProvider":{"codeActionKinds":["quickfix","source.fixAll.aplint"]}}
                }),
            );
        }
        let Some(workspace) = &self.workspace else {
            return Response::new_err(id, -32002, "Server not initialized".into());
        };
        match method.as_str() {
            "shutdown" => {
                self.shutdown = true;
                Response::new_ok(id, Value::Null)
            }
            "textDocument/codeAction" => {
                let params: CodeActionParams = match serde_json::from_value(params) {
                    Ok(p) => p,
                    Err(e) => return Response::new_err(id, -32602, e.to_string()),
                };
                let actions = self
                    .documents
                    .get(&params.text_document.uri)
                    .map(|doc| doc.actions(workspace, &params, self.versioned_edits))
                    .unwrap_or_default();
                Response::new_ok(id, actions)
            }
            _ => Response::new_err(id, -32601, format!("Unsupported method {method}")),
        }
    }

    fn notify(&mut self, note: Notification) -> Result<Vec<Notification>> {
        let Some(workspace) = &mut self.workspace else {
            return Ok(Vec::new());
        };
        let (uri, version, text) = match note.method.as_str() {
            "textDocument/didOpen" => {
                let item =
                    serde_json::from_value::<DidOpenTextDocumentParams>(note.params)?.text_document;
                (item.uri, item.version, item.text)
            }
            "textDocument/didChange" => {
                let change: DidChangeTextDocumentParams = serde_json::from_value(note.params)?;
                let item = change.text_document;
                let Some(doc) = self.documents.get(&item.uri) else {
                    return Ok(Vec::new());
                };
                if item.version <= doc.version {
                    return Ok(Vec::new());
                }
                let Some(last) = change.content_changes.into_iter().last() else {
                    return Ok(Vec::new());
                };
                anyhow::ensure!(
                    last.range.is_none(),
                    "aplint requires full document synchronization"
                );
                (item.uri, item.version, last.text)
            }
            "workspace/didChangeWatchedFiles" => {
                let event: lsp_types::DidChangeWatchedFilesParams =
                    serde_json::from_value(note.params)?;
                let mut affected = HashMap::new();
                for change in event.changes {
                    let Ok(path) = change.uri.to_file_path() else {
                        continue;
                    };
                    if self.documents.values().any(|doc| doc.path == path) {
                        continue;
                    }
                    if workspace.update_index(&path, None) {
                        affected.insert(crate::is_apex_path(&path), path);
                    }
                }
                let mut replies = Vec::new();
                for path in affected.values() {
                    refresh(
                        workspace,
                        &mut self.documents,
                        path,
                        None,
                        true,
                        &mut replies,
                    );
                }
                return Ok(replies);
            }
            "textDocument/didClose" => {
                let item = serde_json::from_value::<DidCloseTextDocumentParams>(note.params)?
                    .text_document;
                let mut replies = vec![publish(json!({"uri":item.uri,"diagnostics":[]}))];
                if let Some(doc) = self.documents.remove(&item.uri) {
                    if !workspace.update_index(&doc.path, None) {
                        return Ok(replies);
                    }
                    refresh(
                        workspace,
                        &mut self.documents,
                        &doc.path,
                        None,
                        true,
                        &mut replies,
                    );
                }
                return Ok(replies);
            }
            _ => return Ok(Vec::new()),
        };
        let Ok(path) = uri.to_file_path() else {
            return Ok(Vec::new());
        };
        let invalidate = workspace.update_index(&path, Some(&text));
        self.documents.insert(
            uri.clone(),
            Document {
                path: path.clone(),
                text,
                version,
                findings: Vec::new(),
                diagnostics: Vec::new(),
            },
        );
        let mut replies = Vec::new();
        refresh(
            workspace,
            &mut self.documents,
            &path,
            Some(&uri),
            invalidate,
            &mut replies,
        );
        Ok(replies)
    }
}

// Publish the edited document first. Dependents retain their own version and
// receive a notification only when their visible diagnostics actually change.
fn refresh(
    workspace: &Workspace,
    documents: &mut HashMap<Url, Document>,
    path: &Path,
    changed: Option<&Url>,
    invalidate: bool,
    replies: &mut Vec<Notification>,
) {
    let linter = workspace.editor_linter(path, None);
    for (uri, doc) in documents {
        let direct = Some(uri) == changed;
        let caller;
        let checker = if direct {
            &linter
        } else if !invalidate {
            continue;
        } else if linter.checks_metadata(&doc.path) {
            // A metadata target can change in a different language. Resolve the
            // caller with its own Flow context and its own package identity.
            caller = workspace.editor_linter(&doc.path, None);
            &caller
        } else if workspace.indexed(&doc.path)
            && crate::is_apex_path(path) == crate::is_apex_path(&doc.path)
        {
            &linter
        } else {
            continue;
        };
        doc.findings = workspace.lint_buffer(checker, &doc.path, &doc.text);
        let lines: Vec<_> = doc.text.split('\n').collect();
        let diagnostics: Vec<_> = doc.findings.iter().map(|d| diagnostic(d, &lines)).collect();
        if direct || diagnostics != doc.diagnostics {
            doc.diagnostics = diagnostics;
            let reply =
                publish(json!({"uri":uri,"version":doc.version,"diagnostics":doc.diagnostics}));
            if direct {
                replies.insert(0, reply);
            } else {
                replies.push(reply);
            }
        }
    }
}

// aplint reports one-based Unicode scalar positions. The protocol uses
// zero-based UTF-16 offsets. Highlight one complete character, or a point at EOL.
fn diagnostic(d: &Diagnostic, lines: &[&str]) -> LspDiagnostic {
    let line = d.line.saturating_sub(1);
    let source = lines
        .get(line)
        .copied()
        .unwrap_or_default()
        .trim_end_matches('\r');
    let mut chars = source.chars();
    let col: usize = chars
        .by_ref()
        .take(d.column.saturating_sub(1))
        .map(char::len_utf16)
        .sum();
    let end = col + chars.next().map_or(0, char::len_utf16);
    let severity = match d.severity {
        Severity::Error => DiagnosticSeverity::ERROR,
        Severity::Warning => DiagnosticSeverity::WARNING,
        Severity::Info => DiagnosticSeverity::INFORMATION,
    };
    LspDiagnostic {
        range: Range::new(
            Position::new(line as u32, col as u32),
            Position::new(line as u32, end as u32),
        ),
        code: Some(NumberOrString::String(d.code.to_string())),
        source: Some("aplint".into()),
        message: d.message.clone(),
        severity: Some(severity),
        ..Default::default()
    }
}

fn publish(params: Value) -> Notification {
    Notification::new("textDocument/publishDiagnostics".into(), params)
}

struct Document {
    path: PathBuf,
    text: String,
    version: i32,
    findings: Vec<Diagnostic>,
    diagnostics: Vec<LspDiagnostic>,
}

impl Document {
    fn actions(
        &self,
        workspace: &Workspace,
        params: &CodeActionParams,
        versioned: bool,
    ) -> Vec<Value> {
        let uri = &params.text_document.uri;
        let mut actions = Vec::new();
        let mut add = |title: String, kind: &str, selected: &[Diagnostic]| {
            if let Some(plan) =
                workspace.fix_buffer(&self.path, &self.text, selected, &self.findings)
            {
                let last = self.text.rsplit('\n').next().unwrap_or_default();
                let end = Position::new(
                    self.text.matches('\n').count() as u32,
                    last.encode_utf16().count() as u32,
                );
                let edits =
                    json!([{"range":Range::new(Position::default(),end),"newText":plan.updated()}]);
                let edit = if versioned {
                    json!({"documentChanges":[{"textDocument":{"uri":uri,"version":self.version},"edits":edits}]})
                } else {
                    json!({"changes":{(uri.as_str()):edits}})
                };
                actions.push(json!({"title":title,"kind":kind,"edit":edit}));
            }
        };
        let only = params.context.only.as_deref();
        if only.is_none_or(|kinds| kinds.iter().any(|k| k.as_str() == "quickfix")) {
            for (finding, published) in self.findings.iter().zip(&self.diagnostics) {
                if params.context.diagnostics.iter().any(|d| {
                    (d.source.as_ref(), &d.code, d.range)
                        == (published.source.as_ref(), &published.code, published.range)
                }) {
                    add(
                        format!("aplint: Fix {} ({})", finding.code, finding.rule),
                        "quickfix",
                        std::slice::from_ref(finding),
                    );
                }
            }
        }
        if only.is_some_and(|kinds| {
            kinds.iter().any(|k| {
                matches!(
                    k.as_str(),
                    "source" | "source.fixAll" | "source.fixAll.aplint"
                )
            })
        }) {
            add(
                "aplint: Fix all safe issues".into(),
                "source.fixAll.aplint",
                &self.findings,
            );
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_snapshot_follows_unsaved_classes_close_and_watched_renames() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("src/lwc/card")).unwrap();
        std::fs::write(
            root.join("sfdx-project.json"),
            r#"{"packageDirectories":[{"path":"src"}]}"#,
        )
        .unwrap();
        let cfg = crate::config::Config::parse(
            "select=['metadata']\n[metadata]\ncomplete-apex-classes=true\ncomplete-flows=true",
            root,
        )
        .unwrap();
        let mut workspace = Workspace::new(cfg).unwrap();
        workspace.index_editor(root).unwrap();
        let mut server = Server {
            workspace: Some(workspace),
            ..Default::default()
        };
        let url = |name: &str| Url::from_file_path(root.join(name)).unwrap();
        let card = url("src/lwc/card/card.js");
        let service = url("src/Service.cls");
        let profile = url("src/Access.profile-meta.xml");
        let flow = url("src/Caller.flow-meta.xml");
        let child = url("src/Child.flow-meta.xml");
        let open = |uri: &Url, text: &str| {
            Notification::new(
                "textDocument/didOpen".into(),
                json!({"textDocument":{"uri":uri,"version":7,"languageId":"test","text":text}}),
            )
        };
        let close = |uri: &Url| {
            Notification::new(
                "textDocument/didClose".into(),
                json!({"textDocument":{"uri":uri}}),
            )
        };
        let event = |uri: &Url, kind: i32| {
            Notification::new(
                "workspace/didChangeWatchedFiles".into(),
                json!({"changes":[{"uri":uri,"type":kind}]}),
            )
        };
        let check = |messages: &[Notification], uri: &Url, codes: &[&str]| {
            let reply = messages
                .iter()
                .find(|m| m.params["uri"] == uri.as_str())
                .unwrap();
            assert_eq!(reply.params["version"], 7);
            assert_eq!(
                reply.params["diagnostics"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|d| d["code"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                codes
            );
        };
        let import = "import load from '@salesforce/apex/Service.load';";
        check(
            &server.notify(open(&card, import)).unwrap(),
            &card,
            &["MD006"],
        );
        check(&server.notify(open(&profile,"<Profile><classAccesses><apexClass>Service</apexClass></classAccesses></Profile>")).unwrap(),&profile,&["MD001"]);
        check(&server.notify(open(&flow,"<Flow><actionCalls><actionType>apex</actionType><actionName>Service</actionName></actionCalls><subflows><flowName>Child</flowName></subflows></Flow>")).unwrap(),&flow,&["MD004","MD005"]);
        let added = server.notify(open(&service, "class Service {}")).unwrap();
        check(&added, &card, &["MD007"]);
        check(&added, &profile, &[]);
        check(&added, &flow, &["MD005"]);
        let valid = "public class Service { @AuraEnabled public static void load() {} }";
        let edit = Notification::new(
            "textDocument/didChange".into(),
            json!({"textDocument":{"uri":service,"version":8},"contentChanges":[{"text":valid}]}),
        );
        check(&server.notify(edit).unwrap(), &card, &[]);
        assert!(server.notify(event(&service, 3)).unwrap().is_empty());
        check(&server.notify(close(&service)).unwrap(), &card, &["MD006"]);
        std::fs::write(root.join("src/Service.cls"), valid).unwrap();
        check(&server.notify(event(&service, 1)).unwrap(), &card, &[]);
        check(&server.notify(open(&child, "<Flow/>")).unwrap(), &flow, &[]);
        check(&server.notify(close(&child)).unwrap(), &flow, &["MD005"]);
        check(
            &server.notify(open(&service, "class Service {}")).unwrap(),
            &card,
            &["MD007"],
        );
        check(&server.notify(close(&service)).unwrap(), &card, &[]);
        std::fs::rename(root.join("src/Service.cls"), root.join("src/New.cls")).unwrap();
        let rename = Notification::new(
            "workspace/didChangeWatchedFiles".into(),
            json!({"changes":[{"uri":service,"type":3},{"uri":url("src/New.cls"),"type":1}]}),
        );
        check(&server.notify(rename).unwrap(), &card, &["MD006"]);
    }

    #[test]
    fn watched_files_refresh_closed_sources_but_never_replace_open_text() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut workspace =
            Workspace::new(crate::config::Config::parse("select=['AL417']", root).unwrap())
                .unwrap();
        let client = Url::from_file_path(root.join("Client.cls")).unwrap();
        let base = Url::from_file_path(root.join("Base.cls")).unwrap();
        std::fs::write(root.join("Key.cls"), "interface Key {}").unwrap();
        workspace.index_editor(root).unwrap();
        let mut server = Server {
            workspace: Some(workspace),
            ..Server::default()
        };
        let open = |uri: &Url, text: &str| {
            Notification::new(
                "textDocument/didOpen".into(),
                json!({"textDocument":{"uri":uri,"version":3,"languageId":"apex","text":text}}),
            )
        };
        let event = |kind| {
            Notification::new(
                "workspace/didChangeWatchedFiles".into(),
                json!({"changes":[{"uri":base,"type":kind}]}),
            )
        };
        let docs = server
            .notify(open(&client, "class Client { Map<Key,String> values; }"))
            .unwrap();
        assert_eq!(docs[0].params["diagnostics"], json!([]));
        std::fs::write(
            root.join("Base.cls"),
            "abstract class Base implements Key { public Integer hashCode(){return 1;} }",
        )
        .unwrap();
        let added = server.notify(event(1)).unwrap();
        assert_eq!(added[0].params["diagnostics"][0]["code"], "AL417");
        assert_eq!(added[0].params["version"], 3);
        std::fs::remove_file(root.join("Base.cls")).unwrap();
        let removed = server.notify(event(3)).unwrap();
        assert_eq!(removed[0].params["diagnostics"], json!([]));
        server
            .notify(open(
                &base,
                "abstract class Base implements Key { public Integer hashCode(){return 1;} }",
            ))
            .unwrap();
        assert!(server.notify(event(2)).unwrap().is_empty());
    }
}
