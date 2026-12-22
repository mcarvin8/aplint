# Autofix audit for aplint 0.9.0

Start with **AL212 annotation casing** and **AL901 trailing spaces and tabs**. Both have a narrow replacement that can be derived from the current detector. Neither requires choosing a new project policy. This is a proposal for v0.10.0. The decisions below record the original audit. AL103, AL108, AL203 through AL207 and AL902 have since gained guarded fixes. AL901 now also handles repeated blank lines. See [autofix support](autofix.md) for the current implementation.

| Decision | Rules | Meaning |
| --- | ---: | --- |
| First | 2 | Implement the restricted cases below and require the safety tests before enabling writes. |
| Guarded | 9 | Potentially safe subset. Defer until the listed checks exist. |
| Opt-in | 7 | A concrete edit can change behavior. Require an explicit unsafe option and the listed checks. |
| Manual | 84 | Keep diagnostic-only. Missing intent or context prevents a reliable general edit. |

Decisions apply to individual findings. An unsupported case stays diagnostic-only even with unsafe fixes enabled. The inventory covers 68 upstream Apex, 13 AppExchange, 15 Flow and 6 built-in Regex rules. Project-defined Regex checks provide no replacement contract.

## First implementation

1. [AL212](../src/rules/codestyle/annotations_naming_conventions.rs) already resolves a case-insensitive match against the known annotation list. Capture the name node's byte range when the rule reports. Change `@istest(SeeAllData=false)` to `@IsTest(SeeAllData=false)`. Leave unknown names, argument spelling and surrounding trivia alone. The diagnostic points at the annotation, so its start alone cannot identify the name range.
2. [AL901](../src/rules/regex/no_trailing_whitespace.rs) emits offsets for two different problems. For a nonblank line, remove only the trailing run of ASCII spaces and tabs before the line ending or EOF. Preserve CRLF, LF, final newline status and blank lines. Skip protected literal text, parser recovery regions and comment content, including documentation where trailing spaces can affect rendering. A column-one hit for repeated blank lines stays diagnostic-only. Preserve suppression adjacency.
3. Use the same proposed edits for preview and writes. Attach byte ranges to unsuppressed findings from the original buffer. Apply selection, per-file ignores, manifest scope and baseline filtering before editing. Keep the normal lint path free of edit collection. Deduplicate identical edits, skip conflicting edits and apply accepted edits in descending byte order. Refuse stale buffers.
4. Reparse before writing. For these two rules compare the syntax trees allowing only approved casing or whitespace changes. Reject new parse errors, changed literals and unexpected new findings. Re-lint the output and require a second fix pass to be empty. Preserve file permissions and use atomic replacement. Check baseline interactions because a changed line can expose other findings on that line.

Test both candidates with Unicode before the edit, BOM, CRLF, no final newline, malformed input, comments, suppressions and multiple edits per line. Include skipped cases. The [AL901 fixture](../tests/fixtures/rules/AL901.cls) uses a marker in a comment, so add positive cases on plain code. Compare preview and write results byte for byte on disposable corpus copies.

## Evidence from four projects

The table counts diagnostics before eligibility checks. It does **not** predict successful edits. The first two candidates account for 10,473 of 18,998 findings across the nine selected rules. NPSP dominates the sample. The nine rules are a shortlist, not the entire catalog.

| Project and Git revision | AL103 | AL203 | AL204 | AL205 | AL206 | AL207 | AL212 | AL901 total | AL901 trailing only | AL902 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| apex-recipes `a37f4c18d507` | 0 | 0 | 0 | 0 | 0 | 0 | 60 | 0 | 0 | 0 |
| fflib-apex-common `785a4d23ec87` | 17 | 101 | 102 | 11 | 0 | 18 | 73 | 634 | 601 | 972 |
| NebulaLogger `b792ac8d8b4e` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| NPSP `f5072b44781e` | 743 | 1,045 | 1,112 | 48 | 1 | 44 | 2,421 | 8,072 | 7,318 | 3,524 |

Run this from each clean checkout with aplint 0.9.0. Count by code. The trailing-only column is the subset of AL901 with column greater than one.

```sh
aplint check . --isolated --select AL103,AL203,AL204,AL205,AL206,AL207,AL212,AL901,AL902 --format json --exit-zero
```

Every AL203 location also appeared under AL204 when matched by path, line and column. That is 101 overlaps in fflib and 1,045 in NPSP. The [brace rules](../src/rules/codestyle/braces.rs) deliberately share the consequence node. The 2,420 brace diagnostics represent 1,274 distinct starting locations. Test duplicate ranges, nested statements, dangling else, end-of-line comments and suppression of just one rule before shipping a brace fix.

## Rule decisions

Inventory from `aplint rules --isolated --format json`. Each code has a matching expectation in the [rule fixtures](../tests/fixtures/rules/). These exercise detection. Edit safety needs independent before-and-after tests.

### AppExchange

| Code | Rule | Decision | Edit boundary or blocker |
| --- | --- | --- | --- |
| AL001 | AvoidChangeProtectionUnprotected | Manual | Choose which callers may change protected features and which checks enforce that policy. |
| AL002 | AvoidGetInstanceWithTaint | Manual | Derive the allowed setting keys and trust boundary from the controller contract. |
| AL003 | AvoidGlobalInstallUninstallHandlers | Opt-in | Narrow global to public only after reviewing packaging and external handler access. |
| AL004 | AvoidHardcodedCredentialsInFieldDecls | Manual | Replace field secrets with a provisioned credential and rotate the exposed value. |
| AL005 | AvoidHardcodedCredentialsInHttpHeader | Manual | Select a named credential and its authentication scheme before changing the header. |
| AL006 | AvoidHardcodedCredentialsInSetPassword | Manual | Decide how a password is generated, delivered and reset. |
| AL007 | AvoidHardcodedCredentialsInVarAssign | Manual | Identify the secret provider and preserve assignment timing. |
| AL008 | AvoidHardcodedCredentialsInVarDecls | Manual | Choose a secure runtime source and handle retrieval failure. |
| AL009 | AvoidInvalidCrudContentDistribution | Manual | Determine the correct ContentDistribution authorization check for this operation. |
| AL010 | AvoidSecurityEnforcedOldApiVersion | Manual | Check target org support and review all effects of raising the class API version. |
| AL011 | AvoidUnauthorizedApiSessionIdInApex | Manual | Determine whether the integration can avoid exposing the session merge field. |
| AL012 | AvoidUnauthorizedGetSessionIdInApex | Manual | Choose an alternative authentication flow for this session consumer. |
| AL013 | AvoidUnsafePasswordManagementUse | Manual | Define permission checks for the target user and password operation. |

### Best practices

| Code | Rule | Decision | Edit boundary or blocker |
| --- | --- | --- | --- |
| AL101 | ApexUnitTestClassShouldHaveAsserts | Manual | Expected results must come from the behavior under test. A tautology would hide the problem. |
| AL102 | ApexAssertionsShouldIncludeMessage | Manual | Explain the invariant that failed. A generated placeholder adds no useful context. |
| AL103 | ApexUnitTestMethodShouldHaveIsTestAnnotation | Guarded | Replace the testMethod modifier with a leading @IsTest on an eligible static test method. Reject duplicate annotations, conflicting modifiers and attached comments. |
| AL104 | ApexUnitTestShouldNotUseSeeAllDataTrue | Manual | Supply isolated test data before removing SeeAllData access. |
| AL105 | AvoidGlobalModifier | Manual | Narrowing visibility may break package consumers outside the workspace. |
| AL106 | AvoidLogicInTrigger | Manual | Moving trigger logic requires deciding handler boundaries, context and execution order. |
| AL107 | DebugsShouldUseLoggingLevel | Opt-in | Insert a project-selected LoggingLevel only on a resolved one-argument System.debug call. Strict mode also flags explicit DEBUG, so skip those calls. |
| AL108 | UnusedLocalVariable | Guarded | Consider a single unused local without an initializer after confirming scope and references. Skip combined declarations, loop headers, comments and all initializers initially. |
| AL109 | ApexUnitTestClassShouldHaveRunAs | Manual | Choose a representative user and permission scenario for runAs. |
| AL110 | ApexUnitTestClassShouldHaveRunRelevantTestsAnnotation | Manual | Select testFor targets or critical status from deployment policy. |
| AL111 | AvoidFutureAnnotation | Manual | Replacing a future method changes scheduling, transaction boundaries and callers. |
| AL112 | QueueableWithoutFinalizer | Manual | Finalizer behavior depends on error handling, retries and idempotency. |

### Code style

| Code | Rule | Decision | Edit boundary or blocker |
| --- | --- | --- | --- |
| AL201 | ClassNamingConventions | Manual | Class renames affect files, metadata, package APIs and dynamic references. |
| AL202 | MethodNamingConventions | Manual | Method renames can break overrides, interface implementations and remote callers. |
| AL203 | IfStmtsMustUseBraces | Guarded | Wrap the exact if consequence. Deduplicate AL204 edits and preserve nested else binding. |
| AL204 | IfElseStmtsMustUseBraces | Guarded | Wrap each eligible bare branch once. Keep else-if chains intact and check AL203 overlap. |
| AL205 | ForLoopsMustUseBraces | Guarded | Wrap only a complete ordinary or enhanced for body. Preserve the loop header and skip empty statements. |
| AL206 | WhileLoopsMustUseBraces | Guarded | Wrap a complete while body. Preserve the condition and reject bare semicolons and ambiguous comments. |
| AL207 | OneDeclarationPerLine | Guarded | Split simple local declarations in order, repeating the exact type. Exclude fields, modifiers, comments and for initializers. Respect strict mode. |
| AL208 | FieldNamingConventions | Manual | Field names may be public, serialized or referenced by strings. |
| AL209 | FormalParameterNamingConventions | Manual | Parameter names can be part of an exposed binding contract. |
| AL210 | LocalVariableNamingConventions | Guarded | Require a valid replacement for the configured pattern and collision-free resolution of every reference, including query binds. |
| AL211 | PropertyNamingConventions | Manual | Renaming properties requires updating markup, serialization and external consumers. |
| AL212 | AnnotationsNamingConventions | First | Replace only the annotation name with the detector's known canonical spelling. Preserve arguments, comments and layout. |
| AL213 | FieldDeclarationsShouldBeAtStart | Manual | Moving a field can change initialization order and comment ownership. |

### Design

| Code | Rule | Decision | Edit boundary or blocker |
| --- | --- | --- | --- |
| AL301 | AvoidDeeplyNestedIfStmts | Manual | Flattening conditions requires choosing exits while preserving side effects. |
| AL302 | ExcessiveParameterList | Manual | Introducing a parameter object changes method signatures and call sites. |
| AL303 | CyclomaticComplexity | Manual | Pick cohesive extraction boundaries and preserve paths through the method. |
| AL304 | CognitiveComplexity | Manual | Reducing nesting requires understanding the business decisions and early exits. |
| AL305 | StdCyclomaticComplexity | Manual | Simplifying branch structure can change evaluation order and exception behavior. |
| AL306 | AvoidBooleanMethodParameters | Manual | Replace flags with domain-specific methods or types and migrate all callers. |
| AL307 | ExcessivePublicCount | Manual | Decide which public members are part of a supported API. |
| AL308 | TooManyFields | Manual | Group fields by responsibility and preserve object state and serialization. |
| AL309 | NcssCount | Manual | Choose which statements belong together before extracting methods or classes. |
| AL310 | UnusedMethod | Manual | Dynamic, metadata and external callers can be invisible to the index. Never delete solely on this finding. |

### Error prone

| Code | Rule | Decision | Edit boundary or blocker |
| --- | --- | --- | --- |
| AL401 | EmptyCatchBlock | Manual | Choose whether to recover, log or rethrow. Adding a comment can conceal lost failures. |
| AL402 | AvoidHardcodingId | Manual | Choose a stable lookup key and define missing-record behavior. |
| AL403 | AvoidDirectAccessTriggerMap | Manual | Replacing Trigger.new[0] or Trigger.old[0] requires bulk logic for all records and event-specific context. |
| AL404 | EmptyIfStmt | Manual | An empty branch may guard an else or evaluate a side-effecting expression. |
| AL405 | EmptyWhileStmt | Manual | An empty loop may poll state. Termination and intended work are unknown. |
| AL406 | EmptyTryOrFinallyBlock | Manual | Try and finally structure determines exception handling and cleanup. |
| AL407 | MethodWithSameNameAsEnclosingClass | Manual | Decide whether this is a method to rename or an intended constructor. |
| AL408 | OverrideBothEqualsAndHashcode | Manual | Equality and hashing must agree on the domain's identity fields. |
| AL409 | TestMethodsMustBeInTestClasses | Manual | Moving tests changes fixture access, class structure and deployment metadata. |
| AL410 | ApexCSRF | Manual | Choose a safe request lifecycle and user action for state changes. |
| AL411 | AvoidNonExistentAnnotations | Manual | An unknown annotation may be misspelled or unsupported by the current catalog. |
| AL412 | AvoidStatefulDatabaseResult | Opt-in | Add transient only after confirming the batch does not need the field between executions. |
| AL413 | EmptyStatementBlock | Manual | Empty blocks may implement required hooks or mark unfinished behavior. |
| AL414 | InaccessibleAuraEnabledGetter | Manual | Widening getter access can expose data to Lightning clients. |
| AL415 | InvocableClassNoArgConstructor | Manual | An accessible zero-argument constructor must maintain initialization invariants. |
| AL416 | TypeShadowsBuiltInNamespace | Manual | Renaming a shadowing type requires coordinated updates across code and metadata. |
| AL417 | AvoidInterfaceAsMapKey | Manual | Choose a key representation with stable equality and migrate every map consumer. |

### Performance

| Code | Rule | Decision | Edit boundary or blocker |
| --- | --- | --- | --- |
| AL501 | OperationWithLimitsInLoop | Manual | Bulkification changes ordering, result correlation and partial failure handling. |
| AL502 | AvoidDebugStatements | Opt-in | Remove only a standalone debug statement with effect-free arguments. Even then, logging is observable. |
| AL503 | EagerlyLoadedDescribeSObjectResult | Opt-in | Add the matching DEFERRED option only to a supported overload after checking API version and lazy-loading behavior. |
| AL504 | AvoidNonRestrictiveQueries | Manual | A WHERE clause or LIMIT must preserve the intended record set. |
| AL505 | OperationWithHighCostInLoop | Manual | Hoisting a describe call requires invariant inputs and a safe reuse lifetime. |

### Security

| Code | Rule | Decision | Edit boundary or blocker |
| --- | --- | --- | --- |
| AL601 | ApexSOQLInjection | Manual | Identify query structure, bindable values and trusted identifiers before changing dynamic SOQL. |
| AL602 | ApexSharingViolations | Manual | Sharing mode is an authorization decision. Do not infer it from the absence of a keyword. |
| AL603 | ApexInsecureEndpoint | Opt-in | Upgrade a literal HTTP endpoint only for a verified TLS service. Check ports, redirects and authentication. |
| AL604 | ApexSuggestUsingNamedCred | Manual | Named credential provisioning and endpoint mapping happen outside the source file. |
| AL605 | ApexBadCrypto | Manual | Key generation, storage and IV handling must match the encryption protocol. |
| AL606 | ApexDangerousMethods | Manual | Security bypasses and sensitive logging require different remediation and data classification. |
| AL607 | ApexCRUDViolation | Manual | Select the intended CRUD enforcement policy and failure behavior for each operation. |
| AL608 | ApexXSSFromEscapeFalse | Opt-in | Change a literal false escape argument only for a verified addError overload. Review intentional markup and rendering. |
| AL609 | ApexOpenRedirect | Manual | Define allowed redirect destinations and fallback behavior. |
| AL610 | ApexXSSFromURLParam | Manual | Select escaping or type conversion for the actual output context. |

### Flow

| Code | Rule | Decision | Edit boundary or blocker |
| --- | --- | --- | --- |
| AL701 | CyclicSubflow | Manual | Choose which subflow dependency to break and how to preserve its work. |
| AL702 | DbInLoop | Manual | Moving database work out of a loop changes collection handling and faults. |
| AL703 | DefaultCopy | Manual | A meaningful replacement label and API name require updating all Flow references. |
| AL704 | HardcodedId | Manual | Replace org-specific IDs with a lookup or configuration source and handle missing data. |
| AL705 | MissingDescription | Manual | A useful description must explain the element's purpose. |
| AL706 | MissingFaultHandler | Manual | Design the fault path, rollback behavior and user feedback. |
| AL707 | MissingNextValueConnector | Manual | The intended next-value destination cannot be inferred from an absent connector. |
| AL708 | PreventPassingUserDataIntoElementWithSharing | Manual | Validate user-controlled record selection even when the Flow enforces sharing. |
| AL709 | PreventPassingUserDataIntoElementWithoutSharing | Manual | Choose trusted record inputs and authorization checks for privileged execution. |
| AL710 | SameRecordUpdate | Manual | Moving work to before-save changes execution ordering and available operations. |
| AL711 | TriggerCallout | Manual | Moving callouts to another path changes transactions and error handling. |
| AL712 | TriggerEntryCriteria | Manual | Entry criteria encode business conditions that the graph cannot supply. |
| AL713 | TriggerWaitEvent | Manual | Replacing a wait requires choosing timing and resumption semantics. |
| AL714 | UnreachableElement | Manual | An unreachable element may be disconnected by mistake. Restoring and deleting are different repairs. |
| AL715 | UnusedResource | Manual | Prove absence of external, formula and dynamic references before removing a resource. |

### Documentation

| Code | Rule | Decision | Edit boundary or blocker |
| --- | --- | --- | --- |
| AL801 | ApexDoc | Manual | Public API documentation needs human intent, parameter meanings and return semantics. |

### Regex

| Code | Rule | Decision | Edit boundary or blocker |
| --- | --- | --- | --- |
| AL901 | NoTrailingWhitespace | First | Trim trailing ASCII spaces and tabs on nonblank Apex lines only. Defer the separate repeated-blank-line case. |
| AL902 | NoMixedIndentation | Guarded | Require project tab stops and indentation policy. Preserve visual alignment, including mixed prefixes used for alignment. |
| AL903 | AvoidTermsWithImplicitBias | Manual | Choose replacement language in context. A text match may be an API identifier or literal. |
| AL904 | AvoidOldSalesforceApiVersions | Manual | Verify deployment compatibility and behavior changes across API releases before updating XML. |
| AL905 | AvoidGetHeapSizeInLoop | Manual | Moving a heap measurement outside its loop changes the value being observed. |
| AL906 | MinVersionForAbstractVirtualClassesWithPrivateMethod | Manual | Review the companion metadata version and inheritance contract together before changing either. |
