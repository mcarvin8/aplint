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

For each skipped inline XPath rule, `aplint migrate` reports its name, class, language
and XML line and column on stderr. An XPath-only ruleset fails without creating an
output file. A ruleset containing both built-in references and XPath definitions
can still produce a valid configuration. Review
warnings and copy supported [method call expressions](configuration.md#custom-apex-xpath-rules)
into `[[xpath]]` tables manually. Keep running the original checks until you have
verified equivalent coverage. See the [XPath compatibility audit](xpath-audit.md).

## Check the result

Run `aplint rules --config aplint.toml` to inspect the selected rules and `aplint check force-app --config aplint.toml --format json` to check the resulting findings and severities. Review [known differences](compatibility.md) before enabling a CI gate. See [configuration](configuration.md) for manual adjustments.

[Back to the documentation index](../README.md#documentation)
