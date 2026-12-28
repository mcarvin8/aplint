use aplint::{Workspace, config::Config, diagnostic::Severity, rules};
use std::{fs, path::Path, process::Command};

fn convert(filename: &str, source: &str) -> (Config, String) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(filename), source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(dir.path())
        .args(["migrate", filename])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let config = Config::parse(std::str::from_utf8(&out.stdout).unwrap(), Path::new(".")).unwrap();
    (config, String::from_utf8(out.stderr).unwrap())
}

#[test]
fn pmd_inline_rules_are_identified_without_changing_builtin_selection() {
    let (config, warnings) = convert(
        "mixed.xml",
        r#"<ruleset xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">
  <rule ref="category/apex/errorprone.xml/EmptyCatchBlock"/>
  <rule name="NoDebug" language="apex" class="net.sourceforge.pmd.lang.rule.xpath.XPathRule">
    <properties><property name="xpath"><value><![CDATA[//MethodCallExpression]]></value></property></properties>
  </rule>
  <rule name="Old" language="xml" class="net.sourceforge.pmd.lang.rule.XPathRule"/>
  <rule name="Older" class="net.sourceforge.pmd.lang.apex.rule.ApexXPathRule"/>
  <rule name="Other" class="example.XPathRule"/>
  <rule/>
</ruleset>"#,
    );
    assert_eq!(config.select, ["EmptyCatchBlock"]);
    assert_eq!(warnings.lines().count(), 5);
    for (name, class, language, position) in [
        ("NoDebug", "rule.xpath.XPathRule", "apex", "3:3"),
        ("Old", "rule.XPathRule", "xml", "6:3"),
        ("Older", "apex.rule.ApexXPathRule", "unspecified", "7:3"),
    ] {
        let expected = format!(
            r#"skipped unsupported PMD XPath rule "{name}" ("net.sourceforge.pmd.lang.{class}", language "{language}") at {position}."#
        );
        assert!(warnings.contains(&expected), "{warnings}");
    }
    assert!(
        warnings
            .contains(r#"PMD inline rule "Other" ("example.XPathRule", language "unspecified")"#)
    );
    assert!(
        warnings.contains(r#"PMD inline rule "<unnamed>" ("<missing>", language "unspecified")"#)
    );
    assert!(!warnings.contains("MethodCallExpression"));
}

#[test]
fn xpath_only_ruleset_reports_every_location_without_creating_output() {
    let dir = tempfile::tempdir().unwrap();
    let rule = r#"<rule name="Same" class="net.sourceforge.pmd.lang.rule.xpath.XPathRule">
        <properties><property name="xpath" value="//Method"/></properties></rule>"#;
    fs::write(
        dir.path().join("rules.xml"),
        format!("<ruleset>{rule}{rule}</ruleset>"),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .current_dir(dir.path())
        .args(["migrate", "rules.xml", "--output", "aplint.toml"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(!dir.path().join("aplint.toml").exists());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(
        stderr.matches(r#"PMD XPath rule "Same""#).count(),
        2,
        "{stderr}"
    );
    assert!(stderr.contains("no supported"), "{stderr}");
}

const XPATH: &str = "net.sourceforge.pmd.lang.rule.xpath.XPathRule";

fn xpath_rule(name: &str, properties: &str) -> String {
    format!(
        r#"<rule name="{name}" class="{XPATH}" language="apex" message="Check &amp; review">
      <properties>{properties}</properties>
    </rule>"#
    )
}

#[test]
fn xpath_only_ruleset_round_trips_xml_values_priorities_and_findings() {
    let mut xml = String::from(r#"<ruleset xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">"#);
    let levels = [
        Severity::Info,
        Severity::Error,
        Severity::Error,
        Severity::Warning,
        Severity::Info,
        Severity::Info,
    ];
    for i in 0..levels.len() {
        let mut rule = xpath_rule(
            &format!("Call{i}"),
            r#"<property name="xpath" value="//MethodCallExpression[@MethodName = &quot;debug&quot;]"/>"#,
        );
        if i > 0 {
            rule = rule.replace("</rule>", &format!("<priority> {i} </priority></rule>"));
        }
        xml.push_str(&rule);
    }
    xml.push_str("</ruleset>");
    let (cfg, warnings) = convert("calls.xml", &xml);
    assert!(warnings.is_empty(), "{warnings}");
    let ws = Workspace::new(cfg).unwrap();
    assert!(ws.rules().is_empty());
    let hits = ws.linter().lint(
        "Test.cls",
        "class Test { void f(){ System.debug(1); System.schedule(); } }",
    );
    assert_eq!(hits.len(), levels.len());
    for (i, (hit, level)) in hits.iter().zip(levels).enumerate() {
        assert_eq!(hit.rule, format!("Call{i}"));
        assert_eq!(hit.severity, level);
        assert_eq!(hit.message, "Check & review");
        assert_eq!(hit.category, "xpath");
    }
}

#[test]
fn mixed_xpath_migration_preserves_valid_rules_and_skips_unsafe_conversions() {
    let prop = r#"<property name="xpath"><value>
        <![CDATA[//MethodCallExpression]]><!-- split -->[lower-case(@FullMethodName) = 'system.debug']
    </value></property>"#;
    let good = xpath_rule("DebugCall", prop);
    let mut xml =
        String::from(r#"<ruleset><rule ref="category/apex/errorprone.xml/EmptyCatchBlock"/>"#);
    xml.push_str(
        &good
            .replace(
                "<rule ",
                r#"<rule since="1.0" externalInfoUrl="https://example.org/" "#,
            )
            .replace(
                "</rule>",
                "<description>Test</description><example>Example</example></rule>",
            ),
    );
    let invalid = [
        (
            "debugcall",
            xpath_rule("debugcall", prop),
            "duplicate rule name",
        ),
        (
            "EmptyCatchBlock",
            xpath_rule("EmptyCatchBlock", prop),
            "reserved",
        ),
        (
            "Other",
            xpath_rule("Other", prop).replace("apex", "xml"),
            "requires language apex",
        ),
        (
            "Template",
            xpath_rule("Template", prop).replace("Check", "{1}"),
            "unsupported PMD message placeholder",
        ),
        (
            "Version",
            xpath_rule("Version", prop).replace("<rule ", r#"<rule minimumLanguageVersion="56" "#),
            "unsupported rule attribute",
        ),
        (
            "Invalid",
            xpath_rule("Invalid", prop).replace("MethodCallExpression", "Method"),
            "invalid XPath",
        ),
        (
            "NoValue",
            xpath_rule("NoValue", r#"<property name="xpath"/>"#),
            "missing xpath value",
        ),
        (
            "Extra",
            xpath_rule(
                "Extra",
                &format!(r#"{prop}<property name="version" value="2.0"/>"#),
            ),
            "unsupported property version",
        ),
        (
            "Binding",
            xpath_rule("Binding", r#"<property name="limit" value="1"/>"#),
            "unsupported property limit",
        ),
        (
            "Double",
            xpath_rule(
                "Double",
                &prop.replace("name=", r#"value="//MethodCallExpression" name="#),
            ),
            "duplicate xpath value",
        ),
        (
            "BadLevel",
            xpath_rule("BadLevel", prop).replace("</rule>", "<priority>6</priority></rule>"),
            "invalid PMD priority",
        ),
        (
            "Nested",
            xpath_rule("Nested", prop).replace("</value>", "<ignored/></value>"),
            "nested xpath markup",
        ),
        (
            "Typed",
            xpath_rule("Typed", prop).replace("<property ", r#"<property type="String" "#),
            "unsupported property attribute",
        ),
        (
            "Repeated",
            xpath_rule("Repeated", &format!("{prop}{prop}")),
            "duplicate xpath property",
        ),
        (
            "RepeatedKey",
            xpath_rule(
                "RepeatedKey",
                &format!(
                    r#"{prop}<property name="x" type="String" value="a"/><property name="x" type="String" value="b"/>"#
                ),
            ),
            "duplicate property x",
        ),
        (
            "Escaped",
            xpath_rule(
                "Escaped",
                &format!(r#"{prop}<property name="x" type="List[String]" value="a\,b"/>"#),
            ),
            "escaped list unsupported",
        ),
        (
            "UnknownType",
            xpath_rule(
                "UnknownType",
                &format!(r#"{prop}<property name="x" type="Double" value="1"/>"#),
            ),
            "unsupported property type",
        ),
        ("Empty", xpath_rule("Empty", ""), "missing xpath property"),
    ];
    for (_, rule, _) in &invalid {
        xml.push_str(rule);
    }
    xml.push_str("</ruleset>");
    let (cfg, warnings) = convert("mixed.xml", &xml);
    assert_eq!(warnings.lines().count(), invalid.len(), "{warnings}");
    for (name, _, why) in invalid {
        assert!(
            warnings
                .lines()
                .any(|line| line.contains(&format!("rule {name:?}")) && line.contains(why)),
            "{name} {warnings}"
        );
    }
    assert_eq!(cfg.select, ["DebugCall", "EmptyCatchBlock"]);
    let ws = Workspace::new(cfg).unwrap();
    let hits = ws.linter().lint(
        "Test.cls",
        "class Test { void f(){ try { System.DeBuG(1); other.debug(); } catch(Exception e){} } }",
    );
    assert_eq!(
        hits.iter().map(|d| d.rule.as_ref()).collect::<Vec<_>>(),
        ["DebugCall", "EmptyCatchBlock"]
    );
}

#[test]
fn pmd_category_exclusions_properties_and_priority() {
    let (config, warnings) = convert(
        "ruleset.xml",
        r#"<ruleset xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">
      <description>our policy</description>
      <exclude-pattern>generated/.*</exclude-pattern>
      <rule ref="category/apex/design.xml">
        <exclude name="UnusedMethod"/><exclude name="Typo"/>
      </rule>
      <rule ref="category/apex/design.xml/CyclomaticComplexity" message="custom">
        <priority>2</priority>
        <properties>
          <property name="methodReportLevel" value="12"/>
          <property name="classReportLevel"><value>48</value></property>
          <property name="bad" value="1"/>
        </properties>
      </rule>
      <rule ref="category/apex/documentation.xml/ApexDoc">
        <priority>4</priority>
        <properties><property name="reportPrivate" value="true"/></properties>
      </rule>
      <rule ref="category/apex/codestyle.xml/FieldNamingConventions">
        <properties><property name="constantPattern" value="[A-Z]+"/></properties>
      </rule>
      <rule ref="sfca/rulesets/AppExchange_apex.xml"/>
      <rule ref="custom.xml/MyRule"/>
    </ruleset>"#,
    );
    for expected in [
        "message",
        "exclude-pattern",
        "Typo",
        "CyclomaticComplexity.bad",
        "custom.xml/MyRule",
    ] {
        assert!(warnings.contains(expected), "{warnings}");
    }
    assert!(!config.select.iter().any(|s| s == "UnusedMethod"));
    assert!(config.select.iter().any(|s| s == "CognitiveComplexity"));
    assert_eq!(config.options.cyclomatic_complexity.method_report_level, 12);
    assert_eq!(config.options.cyclomatic_complexity.class_report_level, 48);
    assert!(config.options.apex_doc.report_private);
    assert!(
        config
            .options
            .field_naming_conventions
            .constant_pattern
            .matches("ABC")
    );
    assert!(
        !config
            .options
            .field_naming_conventions
            .constant_pattern
            .matches("A1")
    );
    assert_eq!(
        config.options.severity["CyclomaticComplexity"],
        Severity::Error
    );
    assert_eq!(config.options.severity["ApexDoc"], Severity::Info);
    assert_eq!(
        config
            .selected_rules(&[], &[])
            .unwrap()
            .iter()
            .filter(|r| r.meta().category == rules::Category::AppExchange)
            .count(),
        13
    );
}

#[test]
fn pmd_export_round_trip() {
    let out = Command::new(env!("CARGO_BIN_EXE_aplint"))
        .args(["rules", "--isolated", "--format", "pmd-ruleset"])
        .output()
        .unwrap();
    let (cfg, warnings) = convert("rules.XML", std::str::from_utf8(&out.stdout).unwrap());
    assert!(warnings.is_empty());
    let expected: Vec<_> = rules::all()
        .iter()
        .filter(|r| r.meta().pmd_ref().is_some())
        .map(|r| r.meta().name)
        .collect();
    assert_eq!(
        cfg.selected_rules(&[], &[])
            .unwrap()
            .iter()
            .map(|r| r.meta().name)
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn code_analyzer_reuses_anchored_rule_settings() {
    let (config, _) = convert(
        "code-analyzer.yml",
        r#"rules:
  pmd:
    EmptyCatchBlock: &high {severity: High}
    ApexDoc: *high
"#,
    );
    assert_eq!(config.options.severity["EmptyCatchBlock"], Severity::Error);
    assert_eq!(config.options.severity["ApexDoc"], Severity::Error);
}

#[test]
fn code_analyzer_overrides_and_bounded_suppressions() {
    let (config, warnings) = convert(
        "code-analyzer.yml",
        r#"
engines:
  flow: {disable_engine: true}
  regex: {disable_engine: false}
  eslint: {disable_engine: true}
  pmd: {custom_rulesets: [my.xml], custom_rules: {}}
ignores:
  files: ['**/generated/**']
rules:
  pmd:
    EmptyCatchBlock: {severity: Critical, tags: [Security]}
    ApexDoc: {severity: Low}
    AvoidDebugStatements: {disabled: true}
    Unknown: {severity: 1}
    NoTrailingWhitespace: {disabled: true}
  regex:
    NoTrailingWhitespace: {severity: 3, disabled: false}
  flow:
    MissingFaultPath: {severity: 5}
  eslint: {}
suppressions:
  'force-app/':
    - {rule_selector: 'pmd:EmptyCatchBlock', max_suppressed_violations: null, reason: Legacy}
    - {rule_selector: 'pmd:ApexDoc', max_suppressed_violations: 3}
    - {rule_selector: 'pmd:UnusedMethod'}
"#,
    );
    for expected in [
        "custom_rulesets",
        "eslint",
        "Unknown",
        "pmd:NoTrailingWhitespace",
        "tags",
        "pmd:ApexDoc",
        "UnusedMethod",
    ] {
        assert!(warnings.contains(expected), "{warnings}");
    }
    assert!(config.is_excluded(Path::new("src/generated/F.cls")));
    assert_eq!(
        config.ignored_codes(Path::new("force-app/X.cls")),
        ["AL401"]
    );
    assert_eq!(config.options.severity["EmptyCatchBlock"], Severity::Error);
    assert_eq!(config.options.severity["ApexDoc"], Severity::Info);
    assert_eq!(
        config.options.severity["NoTrailingWhitespace"],
        Severity::Warning
    );
    assert_eq!(
        config.options.severity["MissingFaultHandler"],
        Severity::Info
    );
    let selected = config.selected_rules(&[], &[]).unwrap();
    assert!(
        !selected
            .iter()
            .any(|r| r.meta().is_flow() || r.meta().name == "AvoidDebugStatements")
    );
    assert!(
        selected
            .iter()
            .any(|r| r.meta().name == "NoTrailingWhitespace")
    );
}

#[test]
fn migration_distinguishes_engine_specific_rules_and_null_defaults() {
    let (config, warnings) = convert(
        "code-analyzer.yml",
        r#"
config_root: null
log_folder: logs
engines:
  flow: {disable_engine: true}
  pmd:
    custom_rules:
      NotRegex: {regex: '/TODO/g', description: PMD plugin}
"#,
    );
    let lines: Vec<_> = warnings.lines().collect();
    assert!(lines.contains(&"aplint: skipped unsupported engines.pmd.custom_rules"));
    assert!(lines.contains(&"aplint: skipped unsupported log_folder"));
    assert!(!warnings.contains("config_root"));
    assert!(Workspace::new(config).unwrap().custom_rules().is_empty());
}

#[test]
fn custom_regex_rules_and_disabled_pmd() {
    let (cfg, warnings) = convert(
        "code-analyzer.yaml",
        r#"
engines:
  pmd: {disable_engine: true}
  regex:
    custom_rules:
      Todo:
        regex: '/^todo/gim'
        file_extensions: ['.js', '.cls']
        tags: [Recommended]
        description: Old
        violation_message: Resolve this
        severity: 2
      Marker: {regex: '/XYZ/g', description: Marker, severity: High}
      BadRegex: {regex: '/(?=a)/g', description: Unsupported}
      Guarded: {regex: '/a/g', regex_ignore: '/b/g', description: Skip}
      BadExtension: {regex: '/a/g', description: Skip, file_extensions: ['.*']}
      MissingGlobal: {regex: '/a/i', description: Skip}
      Sticky: {regex: '/a/gy', description: Skip}
rules:
  regex:
    Todo: {severity: Info}
    NoTrailingWhitespace: {severity: Low}
    UnknownRule: {severity: 1}
  pmd:
    Todo: {disabled: true}
"#,
    );
    assert!(
        !warnings
            .lines()
            .any(|line| line.ends_with("unsupported engines"))
    );
    assert!(warnings.contains("tags for Todo"));
    assert!(warnings.contains("regex:UnknownRule"));
    assert!(warnings.contains("pmd:Todo"));
    assert_eq!(cfg.options.severity["NoTrailingWhitespace"], Severity::Info);
    for name in [
        "BadRegex",
        "Guarded",
        "BadExtension",
        "MissingGlobal",
        "Sticky",
    ] {
        assert!(warnings.contains(name), "{warnings}");
    }
    let ws = Workspace::new(cfg).unwrap();
    assert!(!ws.rules().iter().any(|r| r.meta().is_apex()));
    assert!(ws.rules().iter().any(|r| r.meta().is_flow()));
    assert_eq!(ws.custom_rules().len(), 2);
    let hits = ws.linter().lint("a.js", "first\nTODO\nxyz\nXYZ");
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].message, "Resolve this");
    assert_eq!(hits[0].severity, Severity::Info);
    assert_eq!(hits[1].severity, Severity::Error);
    assert_eq!(ws.linter().lint("a.md", "TODO\nXYZ").len(), 1);
}

#[test]
fn output_is_validated_and_never_clobbered() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("aplint.toml");
    let run = |file: &str, body: &str| {
        fs::write(dir.path().join(file), body).unwrap();
        Command::new(env!("CARGO_BIN_EXE_aplint"))
            .current_dir(dir.path())
            .args(["migrate", file, "--output", "aplint.toml"])
            .output()
            .unwrap()
    };
    for (file, body) in [
        ("bad.xml", "<ruleset>"),
        ("bad.xml", "<project/>"),
        ("bad.xml", "<ruleset><rule ref='other.xml'/></ruleset>"),
        ("bad.yml", "rules: ["),
        ("bad.yaml", "engines: {eslint: {}}"),
        ("bad.yml", "ignores: {files: ['[']}"),
        ("bad.txt", ""),
    ] {
        assert!(!run(file, body).status.success(), "{body}");
        assert!(!path.exists());
    }
    let result = run("good.yml", "rules: {pmd: {EmptyCatchBlock: {severity: 1}}}");
    assert!(result.status.success() && result.stdout.is_empty());
    let original = fs::read(&path).unwrap();
    assert!(Config::load(&path).is_ok());
    assert!(
        !run("other.yml", "engines: {regex: {disable_engine: true}}")
            .status
            .success()
    );
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn compound_xpath_migrates_only_when_every_predicate_is_supported() {
    let property = r#"<property name="xpath"><value>//MethodCallExpression[
        starts-with(lower-case(@FullMethodName), 'system.assert')
        and not(@MethodName = 'assertEquals')
    ][@InputParametersSize &lt; 2]</value></property>"#;
    let good = xpath_rule("NeedMessage", property);
    let unsupported = xpath_rule(
        "Scoped",
        &property.replace("</value>", "[ancestor::UserTrigger]</value>"),
    );
    let (cfg, warnings) = convert(
        "policy.xml",
        &format!("<ruleset>{good}{unsupported}</ruleset>"),
    );
    assert_eq!(cfg.select, ["NeedMessage"]);
    assert_eq!(warnings.lines().count(), 1);
    assert!(warnings.contains("invalid XPath for Scoped"), "{warnings}");
    let ws = Workspace::new(cfg).unwrap();
    let hits = ws.linter().lint(
        "C.cls",
        "class C { void f(){
        System.assert(true);
        System.assert(true, 'message');
        System.assertEquals(1, 2);
    }}",
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 2);
}

#[test]
fn migration_preserves_enclosing_class_exclusions_and_class_findings() {
    let class = xpath_rule(
        "TestVisibility",
        r#"<property name="xpath"
        value="//UserClass[ModifierNode/Annotation[@Name='IsTest']][ModifierNode[@Public=true()]]"/>"#,
    );
    let calls = xpath_rule(
        "ProductionOnly",
        r#"<property name="xpath"><value><![CDATA[
        //MethodCallExpression[not(ancestor::UserClass[ModifierNode/Annotation[lower-case(@Name)='istest']])]
    ]]></value></property>"#,
    );
    let (cfg, warnings) = convert("policy.xml", &format!("<ruleset>{class}{calls}</ruleset>"));
    assert!(warnings.is_empty(), "{warnings}");
    let ws = Workspace::new(cfg).unwrap();
    let linter = ws.linter();
    for (src, expected) in [
        (
            "@isTest public class A {void f(){log();}}",
            "TestVisibility",
        ),
        ("public class A {void f(){log();}}", "ProductionOnly"),
    ] {
        let hits = linter.lint("A.cls", src);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule, expected);
    }
}

#[test]
fn binds_inline_properties_without_rewriting_xpath() {
    let sharing =
        r#"<property name="xpath" value="//UserClass[ModifierNode[$report or @Test=false()]]"/>"#;
    let rule = |name: &str, value: &str| {
        xpath_rule(
            name,
            &format!(
                r#"{sharing}<property name="report" type="Boolean" description="Include tests" value="{value}"/>"#
            ),
        )
    };
    let calls = xpath_rule(
        "Calls",
        r#"
        <property name="names" type="List[String]" value="debug, log"/>
        <property name="min" type="Integer"><value>1</value></property>
        <property name="prefix" type="String" value="l"/>
        <property name="xpath" value="//MethodCallExpression[@MethodName=$names and starts-with(@MethodName,$prefix) and @InputParametersSize >= $min]"/>"#,
    );
    let xml = format!(
        "<ruleset>{}{}{calls}</ruleset>",
        rule("Include", "true"),
        rule("Exclude", "false")
    );
    let (cfg, warnings) = convert("rules.xml", &xml);
    assert!(warnings.is_empty(), "{warnings}");
    let ws = Workspace::new(cfg).unwrap();
    let hits = ws.linter().lint(
        "C.cls",
        "@isTest class C {void f(){log(1);log();debug(1);listen(1);}}",
    );
    assert_eq!(
        hits.iter().map(|d| &*d.rule).collect::<Vec<_>>(),
        ["Include", "Calls"]
    );
}

#[test]
fn xpath_templates_follow_pmd_node_and_property_formatting() {
    let template = "Check ''{0}'' {0} '{0}' ${prefix} ${names} ${min} ${enabled}";
    let rule = xpath_rule(
        "Naming",
        r#"
        <property name="prefix" type="String" value="A{0}"/>
        <property name="names" type="List[String]" value="One,Two"/>
        <property name="min" type="Integer" value="2"/>
        <property name="enabled" type="Boolean" value="false"/>
        <property name="xpath" value="//UserClass"/>"#,
    )
    .replace("Check &amp; review", template);
    let (cfg, warnings) = convert("rules.xml", &format!("<ruleset>{rule}</ruleset>"));
    assert!(warnings.is_empty(), "{warnings}");
    let ws = Workspace::new(cfg).unwrap();
    let hits = ws.linter().lint("A.cls", "class A {class B {}}");
    assert_eq!(hits.len(), 2);
    for (hit, name) in hits.iter().zip(["A", "B"]) {
        assert_eq!(
            hit.message,
            format!("Check '{name}' {name} {{0}} A{{0}} [One, Two] 2 false")
        );
    }
}
