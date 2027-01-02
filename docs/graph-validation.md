# Apex graph preview validation

This comparison covers the [three opt-in checks](rules.md#apex-graph-preview) using
Salesforce CLI Code Analyzer 5.17.0 and SFGE 0.26.0 with Java 21. It measures reported
operations. It cannot establish equivalent entry points, path coverage or security.

## Reproduce

Build aplint and install Salesforce CLI with the Code Analyzer plugin and Java.
Run from the repository root. Use `target/release/aplint.exe` on Windows.

```sh
cargo build --release
python scripts/compare_graph.py --aplint target/release/aplint
python scripts/compare_graph.py --aplint target/release/aplint --project apex-recipes
```

Repeat `--project` for `fflib-apex-common`, `NebulaLogger` or `NPSP`. The
[driver](../scripts/compare_graph.py) fetches exact commits. Use `--out` to change
the default `target/graph-comparison` directory. Each project retains raw JSON and logs.
Time includes CLI startup. Run times on a busy workstation are unsuitable as benchmarks.
The driver exits unsuccessfully on a control mismatch, engine error, reported timeout
or zero entry points. Review corpus differences in the JSON summary.

Match by rule, case-insensitive terminal class file stem and one-based line, preserving
duplicates. GE001 uses the declaration. For GE002 and GE003 aplint highlights the caller,
so the driver reads the final operation from its trace. SFGE supplies a primary location.
Overloaded methods and same-named files can collide. Inspect raw paths before drawing
conclusions about an entry point or a particular caller.

## Results

| Input | Matched | aplint only | SFGE only | Scope |
| --- | ---: | ---: | ---: | --- |
| [Controls](../tests/fixtures/graph) | 5 | 0 | 0 | Four classes and interfaces |
| Apex Recipes `bb65610` | 1 | 0 | 0 | Repository |
| fflib-apex-common `785a4d2` | 2 | 0 | 0 | Repository, partial |
| NebulaLogger `b792ac8` | 1 | 0 | 0 | Logger engine sample, partial |
| NPSP `f5072b4` | 0 | 5 | 0 | Five source directories, zero SFGE entry points |

The controls cover an unused interface, direct and indirect writes in loops, a write
through a typed parameter, and two calls to a schema helper. Bulk updates after a loop,
implemented interfaces and mutually exclusive lookups stay clear. The released 0.15.0
CLI missed the typed parameter. Resolving declared parameters and block-local receivers
closed that gap. The caller in `Entry.withWorker` differs from SFGE's `Entry.viaInstance`
entry point. Both paths end at `Worker.persist`.

Qualifying nested types fixed two missed declarations, `TestFactory.FieldDefaults` and
`fflib_ApplicationTest.IContactService`. The fflib run used `sfge:Performance` filtered
to the three checks and logged 14 timeout warnings. The driver now requests only these
three rules. NebulaLogger's full core failed during SFGE graph loading. Its isolated
`logger-engine` sample logged two timeout warnings. Both tools flagged
`LoggerSObjectHandler` in that sample. Excluding other packages can hide subtypes.

The NPSP repository includes templated Apex outside the package. The full `force-app`
run was stopped after more than five minutes building the SFGE graph. The sample
isolates `adapter`, `domain`, `instrumentation`, `selector` and `service` under
`force-app/main`. SFGE found no entry points. aplint starts at every indexed non-test
method. Five loops reach the same lazy query in `ContactAdapter.accountsByIds` at line
281. A null guard caches the result. These are possible calls, not proof of five repeated
queries. Keep the checks opt-in while assessing caching, dispatch and entry points.
