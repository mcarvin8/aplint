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
fn generate_flow(elements: usize) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<Flow xmlns=\"http://soap.sforce.com/2006/04/metadata\">
",
    );
    for i in 0..elements {
        let next = i + 1;
        s.push_str(&format!(
            r#"    <decisions>
        <name>Check_{i}</name>
        <label>Copy {i} of Check</label>
        <defaultConnector>
            <targetReference>Check_{next}</targetReference>
        </defaultConnector>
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
        </nextValueConnector>
        <noMoreValuesConnector>
            <targetReference>Check_{next}</targetReference>
        </noMoreValuesConnector>
    </loops>
    <recordUpdates>
        <name>Update_{i}</name>
        <inputReference>var_{i}</inputReference>
        <connector>
            <targetReference>Loop_{i}</targetReference>
        </connector>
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
    s.push_str(
        "    <label>Generated</label>
    <start>
        <connector>
            <targetReference>Check_0</targetReference>
        </connector>
        <object>Account</object>
        <recordTriggerType>Update</recordTriggerType>
        <triggerType>RecordAfterSave</triggerType>
    </start>
</Flow>
",
    );
    s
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
    let mut g = c.benchmark_group("lint_flow");
    for n in SIZES {
        let src = generate_flow(n);
        g.throughput(Throughput::Bytes(src.len() as u64));
        g.bench_with_input(BenchmarkId::from_parameter(n), &src, |b, src| {
            b.iter(|| linter.lint("Generated.flow-meta.xml", black_box(src)))
        });
    }
    g.finish();
}

criterion_group!(
    benches,
    bench_parse,
    bench_lint,
    bench_categories,
    bench_flow
);
criterion_main!(benches);
