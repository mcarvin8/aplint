//! CPU-only benchmarks: parsing and linting in memory, no filesystem I/O.
//! Fixtures are generated deterministically, so nothing is checked in.

use aplint::{Linter, parse, rules};
use criterion::{BenchmarkId, Criterion, Throughput, black_box, criterion_group, criterion_main};

/// Method counts per generated class. The larger case should cost about 2x
/// the smaller one; a bigger ratio means some rule does work that grows
/// faster than the input.
const SIZES: [usize; 2] = [50, 100];

/// A class with `methods` methods covering the constructs rules look at:
/// loops, SOQL, DML, try/catch, nested ifs, string concatenation, tests.
fn generate_class(methods: usize) -> String {
    let mut s = String::from("public with sharing class Generated {\n");
    s.push_str("    private static final String BASE = 'SELECT Id, Name FROM Account';\n");
    for i in 0..methods {
        s.push_str(&format!(
            r#"
    public static List<Account> method{i}(List<Account> accounts, String filter{i}, Integer limitValue) {{
        List<Account> result = new List<Account>();
        Map<Id, Contact> contacts = new Map<Id, Contact>([SELECT Id, AccountId FROM Contact WHERE AccountId IN :accounts]);
        for (Account a : accounts) {{
            if (a.Name != null && a.Name.startsWith('A')) {{
                if (contacts.containsKey(a.Id)) {{
                    result.add(a);
                }} else if (limitValue > {i}) {{
                    a.Description = 'value ' + {i};
                }}
            }}
        }}
        try {{
            update result;
        }} catch (DmlException e) {{
            Logger.error('failed', e);
        }}
        String q = BASE + ' WHERE Name = \'' + String.escapeSingleQuotes(filter{i}) + '\' LIMIT ' + limitValue;
        System.debug(LoggingLevel.FINE, q);
        return Database.query(q);
    }}
"#
        ));
    }
    s.push_str(
        r#"
    @IsTest
    static void generatedTest() {
        Assert.areEqual(0, Generated.method0(new List<Account>(), 'x', 1).size(), 'empty in, empty out');
    }
}
"#,
    );
    s
}

/// A flow with `elements` groups of the elements flow rules look at: record
/// updates, loops, decisions with rules, and variables with string values.
/// `connected` links them into one triggered path from the start element
/// (decision -> loop -> update -> loop -> next decision), so the rules that
/// crawl the flow's connectors have the whole flow to walk; otherwise
/// nothing is reachable.
fn generate_flow(elements: usize, connected: bool) -> String {
    let link = |tag: &str, target: String| {
        if connected {
            format!(
                "\n        <{tag}>\n            <targetReference>{target}</targetReference>\n        </{tag}>"
            )
        } else {
            String::new()
        }
    };
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<Flow xmlns=\"http://soap.sforce.com/2006/04/metadata\">
",
    );
    for i in 0..elements {
        let next = i + 1;
        let default = link("defaultConnector", format!("Check_{next}"));
        let no_more = link("noMoreValuesConnector", format!("Check_{next}"));
        let back = link("connector", format!("Loop_{i}"));
        s.push_str(&format!(
            r#"    <decisions>
        <name>Check_{i}</name>
        <label>Copy {i} of Check</label>{default}
        <rules>
            <name>Yes_{i}</name>
            <conditions>
                <leftValueReference>var_{i}</leftValueReference>
                <operator>EqualTo</operator>
                <rightValue>
                    <stringValue>001000000000{i:03}</stringValue>
                </rightValue>
            </conditions>
            <connector>
                <targetReference>Loop_{i}</targetReference>
            </connector>
        </rules>
    </decisions>
    <loops>
        <name>Loop_{i}</name>
        <description>Loop {i}</description>
        <nextValueConnector>
            <targetReference>Update_{i}</targetReference>
        </nextValueConnector>{no_more}
    </loops>
    <recordUpdates>
        <name>Update_{i}</name>
        <inputReference>var_{i}</inputReference>{back}
    </recordUpdates>
    <variables>
        <name>var_{i}</name>
        <dataType>String</dataType>
        <value>
            <stringValue>value {i}</stringValue>
        </value>
    </variables>
"#
        ));
    }
    s.push_str("    <label>Generated</label>\n");
    if connected {
        s.push_str(concat!(
            "    <start>\n",
            "        <connector>\n",
            "            <targetReference>Check_0</targetReference>\n",
            "        </connector>\n",
            "        <object>Account</object>\n",
            "        <recordTriggerType>Update</recordTriggerType>\n",
            "        <triggerType>RecordAfterSave</triggerType>\n",
            "    </start>\n",
        ));
    } else {
        s.push_str(concat!(
            "    <start>\n",
            "        <recordTriggerType>Update</recordTriggerType>\n",
            "    </start>\n",
        ));
    }
    s.push_str("</Flow>\n");
    s
}

fn bench_xpath(c: &mut Criterion) {
    let src = generate_class(50);
    let mut group = c.benchmark_group("xpath");
    for count in [0, 1, 10] {
        let mut toml = String::from("select = ['AL401']\n");
        if count > 0 {
            toml = String::from("select = ['AL401', 'xpath']\n");
        }
        for i in 0..count {
            let name = if i == 0 {
                "system.debug".to_owned()
            } else {
                format!("service.call{i}")
            };
            toml.push_str(&format!(
                r#"
[[xpath]]
name = "Call{i}"
expression = "//MethodCallExpression[lower-case(@FullMethodName) = '{name}']"
message = "Check call"
"#
            ));
        }
        let config = aplint::config::Config::parse(&toml, std::path::Path::new(".")).unwrap();
        let workspace = aplint::Workspace::new(config).unwrap();
        let linter = workspace.linter();
        group.bench_function(BenchmarkId::from_parameter(count), |b| {
            b.iter(|| linter.lint("Generated.cls", black_box(&src)))
        });
    }
    group.finish();
}

fn bench_parse(c: &mut Criterion) {
    let mut g = c.benchmark_group("parse");
    for n in SIZES {
        let src = generate_class(n);
        g.throughput(Throughput::Bytes(src.len() as u64));
        g.bench_with_input(BenchmarkId::from_parameter(n), &src, |b, src| {
            b.iter(|| parse(black_box(src)))
        });
    }
    g.finish();
}

fn bench_aura(c: &mut Criterion) {
    let path = "aura/Card/CardController.js";
    let src = "({ fire: function(component) {
        $A.getEvt('c:Ready').fire();
        $A.util.addClass(component, 'ready');
        $A.error('invalid');
        document.querySelector('div');
        window.top.location;
        Array.prototype.map.call(items, fn);
    } })";
    for (name, locker) in [("aura/default", false), ("aura/locker", true)] {
        let selected = rules::all()
            .into_iter()
            .filter(|rule| {
                let category = rule.meta().category;
                category == rules::Category::Aura || (locker && category == rules::Category::Locker)
            })
            .collect();
        let linter = Linter::new(selected);
        assert_eq!(linter.lint(path, src).len(), if locker { 4 } else { 3 });
        c.bench_function(name, |b| b.iter(|| linter.lint(path, black_box(src))));
    }
}

fn bench_lwc(c: &mut Criterion) {
    let imports = rules::all()
        .into_iter()
        .filter(|rule| {
            let code = rule.meta().code;
            code.starts_with("LP") && !matches!(code, "LP001" | "LP028")
        })
        .collect();
    let linter = Linter::new(imports);
    let path = "lwc/panel/panel.js";
    let src = "import { api, LightningElement } from 'lwc';
import id from '@salesforce/site/Id';
import 'wire-service';
export default class Panel extends LightningElement { @api value; }";
    assert_eq!(linter.lint(path, src).len(), 2);
    c.bench_function("lwc/imports", |b| {
        b.iter(|| linter.lint(path, black_box(src)))
    });
    let all = Linter::new(rules::all());
    let module = format!(
        "{src}\nfunction render(process) {{ document.querySelector('x').innerHTML = process.env; }}"
    );
    assert_eq!(all.lint(path, &module).len(), 4);
    c.bench_function("lwc/expressions", |b| {
        b.iter(|| all.lint(path, black_box(&module)))
    });
    let wire = "import { getRecord as load } from 'lightning/uiRecordApi';
import { api, wire, LightningElement } from 'lwc';
export default class Panel extends LightningElement {
    @api recordId;
    @wire(load, { recordId: '$recordId' }) record;
    refresh() { load(); }
}";
    let hits = all.lint(path, wire);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].code, "LW017");
    c.bench_function("lwc/wire", |b| b.iter(|| all.lint(path, black_box(wire))));

    let typed = "import { api, wire, LightningElement } from 'lwc';
import type { Account } from './types';
import find from '@salesforce/apex/Accounts.find';
export default class Panel extends LightningElement {
    @api recordId!: string;
    @wire(find, { id: '$recordId' }) record?: Account;
    refresh(): void { find('Acme'); }
}";
    let ts_path = "lwc/panel/panel.ts";
    let hits = all.lint(ts_path, typed);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].code, "LT004");
    c.bench_function("lwc/typescript", |b| {
        b.iter(|| all.lint(ts_path, black_box(typed)))
    });

    let lifecycle = "import { api, LightningElement } from 'lwc';
export default class Panel extends LightningElement {
    @api label;
    static observedAttributes = ['title'];
    constructor() { super(); this.title = 'panel'; }
    update() {
        this.label = this.template.firstChild;
        setTimeout(() => this.dispatchEvent(new Event('change')), 0);
    }
}";
    let dynamic = "import { refreshGraphQL } from 'lightning/uiGraphQLApi';
// eslint-disable-next-line no-console
console.log(import(name /* invalid */));
import('forcegen/widget');";
    for (group, source, expected) in [
        (
            "lwc/lifecycle",
            lifecycle,
            &["LW003", "LW005", "LW006", "LW007", "LW016", "LW019"][..],
        ),
        (
            "lwc/dynamic",
            dynamic,
            &["LP007", "LP009", "LP029", "LP032", "LW002", "LW002"][..],
        ),
    ] {
        let findings = all.lint(path, source);
        let mut codes: Vec<&str> = findings.iter().map(|d| d.code.as_ref()).collect();
        codes.sort_unstable();
        assert_eq!(codes, expected);
        c.bench_function(group, |b| b.iter(|| all.lint(path, black_box(source))));
    }
}

fn bench_lint(c: &mut Criterion) {
    let linter = Linter::new(rules::all());
    let mut g = c.benchmark_group("lint_all_rules");
    for n in SIZES {
        let src = generate_class(n);
        g.throughput(Throughput::Bytes(src.len() as u64));
        g.bench_with_input(BenchmarkId::from_parameter(n), &src, |b, src| {
            b.iter(|| linter.lint("Generated.cls", black_box(src)))
        });
    }
    g.finish();
}

/// Each category on its own, to see which one a regression comes from.
fn bench_categories(c: &mut Criterion) {
    let src = generate_class(SIZES[0]);
    let mut g = c.benchmark_group("lint_category");
    // Flow rules have their own bench.
    for cat in rules::Category::ALL
        .into_iter()
        .filter(|c| *c != rules::Category::Flow)
    {
        let rules: Vec<_> = rules::all()
            .into_iter()
            .filter(|r| r.meta().category == cat)
            .collect();
        let linter = Linter::new(rules);
        g.bench_function(cat.as_str(), |b| {
            b.iter(|| linter.lint("Generated.cls", black_box(&src)))
        });
    }
    g.finish();
}

/// Flow rules, on generated flows.
fn bench_flow(c: &mut Criterion) {
    let linter = Linter::new(rules::all());
    // Unconnected elements, and the same elements on one connected path that
    // the crawl-based rules (DbInLoop, UnreachableElement, ...) walk.
    for (group, connected) in [("lint_flow", false), ("lint_flow_crawl", true)] {
        let mut g = c.benchmark_group(group);
        for n in SIZES {
            let src = generate_flow(n, connected);
            g.throughput(Throughput::Bytes(src.len() as u64));
            g.bench_with_input(BenchmarkId::from_parameter(n), &src, |b, src| {
                b.iter(|| linter.lint("Generated.flow-meta.xml", black_box(src)))
            });
        }
        g.finish();
    }
}

#[cfg(feature = "bench-internals")]
fn bench_editor(c: &mut Criterion) {
    use lsp_server::{Message, Notification, Request};
    use serde_json::json;

    let root = std::env::current_dir().unwrap();
    let uri = lsp_types::Url::from_file_path(root.join("Generated.cls")).unwrap();
    let mut send = aplint::benchmark_session();
    send(Message::Request(Request::new(
        0.into(),
        "initialize".into(),
        json!({
            "rootUri":lsp_types::Url::from_directory_path(&root).unwrap(),
            "capabilities":{"workspace":{"workspaceEdit":{"documentChanges":true}}}
        }),
    )));
    let text = generate_class(5).replace("@IsTest", "@istest");
    let open = Message::Notification(Notification::new(
        "textDocument/didOpen".into(),
        json!({"textDocument":{"uri":uri,"languageId":"apex","version":1,"text":text}}),
    ));
    let fix = Message::Request(Request::new(
        1.into(),
        "textDocument/codeAction".into(),
        json!({
            "textDocument":{"uri":uri},
            "range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},
            "context":{"diagnostics":[],"only":["source.fixAll.aplint"]}
        }),
    ));
    let Message::Notification(reply) = send(open.clone()) else {
        panic!()
    };
    assert!(!reply.params["diagnostics"].as_array().unwrap().is_empty());
    let Message::Response(reply) = send(fix.clone()) else {
        panic!()
    };
    assert_eq!(
        reply.result.unwrap()[0]["edit"]["documentChanges"][0]["textDocument"]["version"],
        1
    );
    c.bench_function("editor/open", |b| b.iter(|| send(open.clone())));
    c.bench_function("editor/fix_all", |b| b.iter(|| send(fix.clone())));
}

#[cfg(not(feature = "bench-internals"))]
fn bench_editor(_: &mut Criterion) {}

criterion_group!(
    benches,
    bench_editor,
    bench_parse,
    bench_xpath,
    bench_lint,
    bench_categories,
    bench_aura,
    bench_lwc,
    bench_flow
);
criterion_main!(benches);
