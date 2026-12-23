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
        let reply = match message {
            Message::Request(req) => Message::Response(server.request(req, &load)),
            Message::Notification(note) if note.method == "exit" => {
                return Ok(u8::from(!server.shutdown));
            }
            Message::Notification(note) if !server.shutdown => match server.notify(note) {
                Ok(Some(reply)) => Message::Notification(reply),
                Ok(None) => continue,
                Err(err) => Message::Notification(Notification::new(
                    "window/logMessage".into(),
                    json!({"type":2,"message":err.to_string()}),
                )),
            },
            _ => continue,
        };
        reply.write(&mut output)?;
        io::Write::flush(&mut output)?;
    }
    Ok(u8::from(!server.shutdown))
}

/// Exercise the editor handlers in memory without filesystem discovery or stdio.
#[cfg(feature = "bench-internals")]
pub fn benchmark_session(workspace: Workspace) -> impl FnMut(Message) -> Message {
    let mut server = Server {
        workspace: Some(workspace),
        versioned_edits: true,
        ..Server::default()
    };
    move |message| match message {
        Message::Notification(note) => Message::Notification(server.notify(note).unwrap().unwrap()),
        Message::Request(req) => Message::Response(server.request(req, |_| unreachable!())),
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

    fn notify(&mut self, note: Notification) -> Result<Option<Notification>> {
        let Some(workspace) = &self.workspace else {
            return Ok(None);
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
                    return Ok(None);
                };
                if item.version <= doc.version {
                    return Ok(None);
                }
                let Some(last) = change.content_changes.into_iter().last() else {
                    return Ok(None);
                };
                anyhow::ensure!(
                    last.range.is_none(),
                    "aplint requires full document synchronization"
                );
                (item.uri, item.version, last.text)
            }
            "textDocument/didClose" => {
                let item = serde_json::from_value::<DidCloseTextDocumentParams>(note.params)?
                    .text_document;
                self.documents.remove(&item.uri);
                return Ok(Some(publish(json!({"uri":item.uri,"diagnostics":[]}))));
            }
            _ => return Ok(None),
        };
        let Ok(path) = uri.to_file_path() else {
            return Ok(None);
        };
        let findings = workspace.lint_buffer(&path, &text);
        let lines: Vec<_> = text.split('\n').collect();
        let diagnostics: Vec<_> = findings.iter().map(|d| diagnostic(d, &lines)).collect();
        let notification = publish(json!({"uri":uri,"version":version,"diagnostics":diagnostics}));
        self.documents.insert(
            uri,
            Document {
                path,
                text,
                version,
                findings,
                diagnostics,
            },
        );
        Ok(Some(notification))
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
