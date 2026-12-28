# Configuration migration

Preview a [PMD ruleset](https://docs.pmd-code.org/latest/pmd_userdocs_making_rulesets.html) or [Salesforce Code Analyzer configuration](https://developer.salesforce.com/docs/platform/salesforce-code-analyzer/guide/config-custom) as TOML. Use one input at a time.

```sh
aplint migrate ruleset.xml
aplint migrate code-analyzer.yml --output aplint.toml
aplint rules --config aplint.toml
```

The command validates the generated TOML and sends warnings to stderr. Without `--output`, it prints TOML to stdout. With `--output` (or `-o`), it creates a new file and refuses to overwrite an existing one. If you already have an `aplint.toml`, write to a separate path and merge the settings you want. Migration fails if no supported settings remain.

- **PMD XML** produces an explicit `select` list from individual Apex rule references, Apex categories and `sfca/rulesets/AppExchange_apex.xml`. Category exclusions apply to that reference. Supported properties and explicit priorities become rule options. External rulesets, custom Java rules and PMD file filter expressions require manual review.
- **Code Analyzer YAML** applies overrides to aplint's default rule set. Review the resulting selection because aplint enables all rules by default. The importer handles disabled PMD, Flow and Regex engines, disabled rules, severity overrides and `ignores.files`. Single-rule suppressions with an explicit `max_suppressed_violations: null` become per-file ignores. Capped suppressions, tags and other engines are skipped. Check paths relative to the new config directory.
- **Custom Regex rules** under `engines.regex.custom_rules` can use JavaScript `/pattern/g` with optional `i`, `m`, `s` and `u` flags. File extensions become globs. The violation message defaults to the description. Check Unicode and extension case behavior after conversion. Rules with `regex_ignore`, unsupported flags or patterns that fail Rust validation are skipped.

The importer groups five input levels into three aplint severities.

| PMD priority or Code Analyzer level | Code Analyzer name | aplint |
|---|---|---|
| 1, 2 | Critical, High | `error` |
| 3 | Moderate | `warning` |
| 4, 5 | Low, Info | `info` |

## Custom PMD XPath rules

The importer converts supported inline Apex XPath definitions to
[`[[xpath]]` tables](configuration.md#custom-apex-xpath-rules) and selects each by
name. Rulesets containing only supported XPath rules work without built-in checks.
For example, this rule inside a PMD ruleset flags calls to `System.debug`.

```xml
<rule name="NoDebug" language="apex" message="Use the project logger."
      class="net.sourceforge.pmd.lang.rule.xpath.XPathRule">
  <priority>2</priority>
  <properties>
    <property name="xpath">
      <value><![CDATA[//MethodCallExpression[lower-case(@FullMethodName) = 'system.debug']]]></value>
    </property>
  </properties>
</rule>
```

The resulting configuration includes the following settings.

```toml
select = ["NoDebug"]

[[xpath]]
name = "NoDebug"
expression = "//MethodCallExpression[lower-case(@FullMethodName) = 'system.debug']"
message = "Use the project logger."
severity = "error"
```

- The class and language must match the example. Supply one `xpath` property
  using a `value` attribute or a nested `<value>` element. CDATA is supported.
- Inline `String`, `Integer`, `Boolean` and `List[String]` property declarations
  become [typed XPath properties](configuration.md#typed-xpath-properties).
  For example, `<property name="minimum" type="Integer" value="2" description="Minimum"/>`
  binds `$minimum` to the integer 2. Use comma-separated lists without escapes.
  External ruleset overrides and local XPath variable declarations are unsupported.
- The name must be a valid custom rule ID. When names collide ignoring case,
  the first valid definition wins. Supply a single-line message.
  Migration enables [PMD message formatting](configuration.md#xpath-diagnostic-messages)
  for apostrophes, `{0}` and `${property}`, preserving the template in TOML.
- Priorities use the mapping above. An omitted priority becomes `info`, matching
  PMD 7.23.0's default priority 5. Handwritten TOML still defaults to `warning`.
- Legacy classes, other languages, unsupported properties, version restrictions,
  unsupported message templates and expressions cause the entire rule to be skipped.
  The warning gives the rule name, class, language, XML location and reason.
  Review warnings even when migration succeeds. If nothing is supported, migration
  fails without creating an output file.

Keep checking skipped rules separately. See the [XPath audit](xpath-audit.md)
for the comparison procedure and coverage limits.

## Check the result

Run `aplint rules --config aplint.toml` to inspect the selected rules and `aplint check force-app --config aplint.toml --format json` to check the resulting findings and severities. Review [known differences](compatibility.md) before enabling a CI gate. See [configuration](configuration.md) for manual adjustments.

[Back to the documentation index](../README.md#documentation)
