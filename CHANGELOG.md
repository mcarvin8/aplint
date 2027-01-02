# Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.15.0](https://github.com/mcarvin8/aplint/compare/v0.14.1...v0.15.0) - 2027-01-02

### ⛰️ Features


- Prototype opt-in Apex graph checks across project files ([#159](https://github.com/mcarvin8/aplint/pull/159)) - ([4626471](https://github.com/mcarvin8/aplint/commit/4626471694653bd276768dca78b11876fb9ede0e))


## [0.14.1](https://github.com/mcarvin8/aplint/compare/v0.14.0...v0.14.1) - 2027-01-01

### ⛰️ Features


- Refresh metadata diagnostics in LSP project mode ([#156](https://github.com/mcarvin8/aplint/pull/156)) - ([df5b101](https://github.com/mcarvin8/aplint/commit/df5b1010056c278a72e0ab32230380bcf90db194))
- Check declared dependencies between local metadata packages ([#153](https://github.com/mcarvin8/aplint/pull/153)) - ([b4b4eec](https://github.com/mcarvin8/aplint/commit/b4b4eec160f783f2cc854e9db3315a12fc70ca84))
- Resolve parent relationships in LWC schema imports ([#151](https://github.com/mcarvin8/aplint/pull/151)) - ([1785f89](https://github.com/mcarvin8/aplint/commit/1785f8959a3a0d772789cde719995f0c797bab90))

### 📚 Documentation


- Audit native Salesforce Graph Engine feasibility ([#155](https://github.com/mcarvin8/aplint/pull/155)) - ([bbe6531](https://github.com/mcarvin8/aplint/commit/bbe6531bdc9acf083faac1da03fc9fe3daf9465b))

### ⚡ Performance


- Reuse cached metadata diagnostics for unchanged references ([#150](https://github.com/mcarvin8/aplint/pull/150)) - ([7f9746c](https://github.com/mcarvin8/aplint/commit/7f9746ca5e2429a1a512bd3e561535b2d9947e0c))


## [0.14.0](https://github.com/mcarvin8/aplint/compare/v0.13.3...v0.14.0) - 2026-12-31

### ⛰️ Features


- *(metadata)* Validate LWC schema imports for custom objects and fields ([#146](https://github.com/mcarvin8/aplint/pull/146)) - ([d07c781](https://github.com/mcarvin8/aplint/commit/d07c781e7937a8e2c6057924875ab5ce57a82b13))
- *(metadata)* Validate LWC Apex imports and method exposure ([#145](https://github.com/mcarvin8/aplint/pull/145)) - ([5ece22f](https://github.com/mcarvin8/aplint/commit/5ece22f51358558c82387679abce7e1d7713f2c0))
- *(metadata)* Validate Flow Apex action and subflow references ([#144](https://github.com/mcarvin8/aplint/pull/144)) - ([dfe2169](https://github.com/mcarvin8/aplint/commit/dfe21695e04b45c5a2f293fd1cec6ecd158536ce))
- *(metadata)* Check custom object and field references in permissions ([#143](https://github.com/mcarvin8/aplint/pull/143)) - ([dffac44](https://github.com/mcarvin8/aplint/commit/dffac44241cf6a08c13579a298f26398890c38a0))
- *(metadata)* Flag missing Apex classes in permission sets and profiles ([#142](https://github.com/mcarvin8/aplint/pull/142)) - ([b3e82d0](https://github.com/mcarvin8/aplint/commit/b3e82d0280206478c776d0606706dbc533958e75))
- *(metadata)* Index Salesforce declarations across project packages ([#141](https://github.com/mcarvin8/aplint/pull/141)) - ([d270fa0](https://github.com/mcarvin8/aplint/commit/d270fa0dbbec33ef2098fed20ec83259196ac955))

### 🐛 Bug Fixes


- *(metadata)* Report only enabled checks and clarify inventory requirements ([#148](https://github.com/mcarvin8/aplint/pull/148)) - ([e0bb26f](https://github.com/mcarvin8/aplint/commit/e0bb26f4b158a4a715d57819a8411a6aa5079b53))

### 📚 Documentation


- Audit Salesforce metadata validation across five projects ([#139](https://github.com/mcarvin8/aplint/pull/139)) - ([a0b4bfb](https://github.com/mcarvin8/aplint/commit/a0b4bfb577a22d4d2c82be4f36b8383fda1f48ec))

### ⚙️ Miscellaneous Tasks


- Publish metadata benchmarks on GitHub Pages ([#149](https://github.com/mcarvin8/aplint/pull/149)) - ([d0c9da5](https://github.com/mcarvin8/aplint/commit/d0c9da5641c56302ea2a3d9f7dd22931c544fb5a))
- Benchmark metadata validation and verify reference detection ([#147](https://github.com/mcarvin8/aplint/pull/147)) - ([8340a65](https://github.com/mcarvin8/aplint/commit/8340a65343bc2a91319d603848433cccb290a7fc))


## [0.13.3](https://github.com/mcarvin8/aplint/compare/v0.13.2...v0.13.3) - 2026-12-31

### ⛰️ Features


- Scan all six CPD languages in one command ([#137](https://github.com/mcarvin8/aplint/pull/137)) - ([2698c6d](https://github.com/mcarvin8/aplint/commit/2698c6ded61782ccea3eb1824e6d7add3cacda0f))
- Detect duplicate XML in Salesforce metadata ([#136](https://github.com/mcarvin8/aplint/pull/136)) - ([a4cf913](https://github.com/mcarvin8/aplint/commit/a4cf91366bbc80f90acbf9580b9cf5a286f2bea7))
- Detect duplicate Visualforce code in pages and components ([#135](https://github.com/mcarvin8/aplint/pull/135)) - ([977f97b](https://github.com/mcarvin8/aplint/commit/977f97b38834ec2b7c07f6121ae9ec7869543b75))
- Detect duplicate HTML in LWC templates and Aura components ([#134](https://github.com/mcarvin8/aplint/pull/134)) - ([3a4304e](https://github.com/mcarvin8/aplint/commit/3a4304e7990a1490db3932ee5d2a458222c0fa16))
- Detect duplicate JavaScript and TypeScript with aplint cpd ([#133](https://github.com/mcarvin8/aplint/pull/133)) - ([3681d57](https://github.com/mcarvin8/aplint/commit/3681d57325d8af954fe9feecc214715e9e29a2f7))

### 📚 Documentation


- Fix logo link for external sites - ([2b92000](https://github.com/mcarvin8/aplint/commit/2b920004289acdd89ec4b0d34ef26fa8baad0517))

### ⚙️ Miscellaneous Tasks


- Benchmark all six CPD languages against PMD ([#138](https://github.com/mcarvin8/aplint/pull/138)) - ([e08f827](https://github.com/mcarvin8/aplint/commit/e08f82707906f1e563f0bf494f6ef09d06361ae4))
- Benchmark Apex CPD performance and parity against PMD ([#131](https://github.com/mcarvin8/aplint/pull/131)) - ([66fddf7](https://github.com/mcarvin8/aplint/commit/66fddf726c9c19d14696e59f46f10eaf9f79422a))


## [0.13.2](https://github.com/mcarvin8/aplint/compare/v0.13.1...v0.13.2) - 2026-12-30

### ⛰️ Features


- Detect duplicate Apex code with aplint cpd ([#129](https://github.com/mcarvin8/aplint/pull/129)) - ([5bd3ed2](https://github.com/mcarvin8/aplint/commit/5bd3ed291541ab998804a2d36c1c0da78189f2a0))

### 📚 Documentation


- Add project logo from vs code repo - ([c1831e1](https://github.com/mcarvin8/aplint/commit/c1831e16d15d499059217098e570610da65c2d55))


## [0.13.1](https://github.com/mcarvin8/aplint/compare/v0.13.0...v0.13.1) - 2026-12-30

### ⛰️ Features


- *(lwc)* Discover and lint TypeScript bundle modules ([#123](https://github.com/mcarvin8/aplint/pull/123)) - ([305febc](https://github.com/mcarvin8/aplint/commit/305febc0dccef1595599862943ac360ec5d58c7e))

### 🐛 Bug Fixes


- *(lwc)* Match Lightning plugin behavior on TypeScript expressions ([#124](https://github.com/mcarvin8/aplint/pull/124)) - ([06e192c](https://github.com/mcarvin8/aplint/commit/06e192cee33866a5cb1da426c974d7503c1a0b7a))

### 📚 Documentation


- Add npm badge - ([556c3c6](https://github.com/mcarvin8/aplint/commit/556c3c6c27f358b6948a98aeb8e852c963e9682c))

### ⚡ Performance


- *(lwc)* Benchmark TypeScript bundles against Lightning ESLint rules ([#125](https://github.com/mcarvin8/aplint/pull/125)) - ([cd74f5c](https://github.com/mcarvin8/aplint/commit/cd74f5c12a3b38aa6568e57ecd4223344f92df10))

### 🧪 Testing


- *(lwc)* Audit TypeScript rule coverage and native parsing ([#122](https://github.com/mcarvin8/aplint/pull/122)) - ([0aa9772](https://github.com/mcarvin8/aplint/commit/0aa97721bde6c3bfe444b08c7e3b5b6733d0b285))

### ⚙️ Miscellaneous Tasks


- *(pages)* Publish LWC TypeScript benchmarks for supported releases ([#127](https://github.com/mcarvin8/aplint/pull/127)) - ([07580f6](https://github.com/mcarvin8/aplint/commit/07580f6509b8704750211dc1c73059c3a15ae3d2))


## [0.13.0](https://github.com/mcarvin8/aplint/compare/v0.12.0...v0.13.0) - 2026-12-30

### ⛰️ Features


- *(aura)* Add opt-in Lightning Locker checks ([#117](https://github.com/mcarvin8/aplint/pull/117)) - ([e3e14af](https://github.com/mcarvin8/aplint/commit/e3e14af332699076d4131cd19769f7ef3538725d))
- *(aura)* Validate global Aura API members and service calls ([#116](https://github.com/mcarvin8/aplint/pull/116)) - ([c1d62bf](https://github.com/mcarvin8/aplint/commit/c1d62bf020eb6e3ca173115d09dc0f268801f173))
- *(aura)* Flag deprecated error, component and event APIs ([#115](https://github.com/mcarvin8/aplint/pull/115)) - ([9d56237](https://github.com/mcarvin8/aplint/commit/9d56237480398b15fa0c24670a20071e19f1adf3))
- *(aura)* Discover bundle scripts and check event markup prefixes ([#113](https://github.com/mcarvin8/aplint/pull/113)) - ([5e4c7f5](https://github.com/mcarvin8/aplint/commit/5e4c7f5fcb96fe23b944a51cdbd2cac243908be1))

### ⚡ Performance


- *(aura)* Compare parity and CLI performance with Salesforce ESLint ([#118](https://github.com/mcarvin8/aplint/pull/118)) - ([f98a2aa](https://github.com/mcarvin8/aplint/commit/f98a2aa4bc8d126ee9790f4be1a15eda143ce5dc))


## [0.12.0](https://github.com/mcarvin8/aplint/compare/v0.11.0...v0.12.0) - 2026-12-29

### ⛰️ Features


- *(lwc)* Flag deprecated component APIs and available module upgrades ([#111](https://github.com/mcarvin8/aplint/pull/111)) - ([9573ec4](https://github.com/mcarvin8/aplint/commit/9573ec474b2d3b7a92538563aa3421002309ef0f))
- *(lwc)* Check public property writes and constructor attribute assignments ([#110](https://github.com/mcarvin8/aplint/pull/110)) - ([8c29632](https://github.com/mcarvin8/aplint/commit/8c29632e1d0e70d66b2bdb5e5ccaf5afabcc10c9))
- *(lwc)* Check browser timers, template children and event constructors ([#109](https://github.com/mcarvin8/aplint/pull/109)) - ([cd7088f](https://github.com/mcarvin8/aplint/commit/cd7088f8274746c98244d3fc788ac710db7f6df0))
- *(lwc)* Validate dynamic imports and inline ESLint directives ([#108](https://github.com/mcarvin8/aplint/pull/108)) - ([a290bb1](https://github.com/mcarvin8/aplint/commit/a290bb1895ccb530bf8020aee29131227eb40cd1))
- *(lwc)* Check restricted imports, re-exports and deprecated modules ([#107](https://github.com/mcarvin8/aplint/pull/107)) - ([61075dc](https://github.com/mcarvin8/aplint/commit/61075dc785e33c876090da8939983d2cb0b62639))

### 🧪 Testing


- *(lwc)* Verify all 48 rules and benchmark component and import checks ([#112](https://github.com/mcarvin8/aplint/pull/112)) - ([a13fc3e](https://github.com/mcarvin8/aplint/commit/a13fc3ebbfd1c8f1de04a8c0eee9fa6665c71e56))

### ⚙️ Miscellaneous Tasks


- Benchmark LWC JavaScript against the Salesforce Code Analyzer ESLint engine ([#105](https://github.com/mcarvin8/aplint/pull/105)) - ([fea94f1](https://github.com/mcarvin8/aplint/commit/fea94f1c8e901cf2d651ed3420277392798621c1))


## [0.11.0](https://github.com/mcarvin8/aplint/compare/v0.10.5...v0.11.0) - 2026-12-29

### ⛰️ Features


- Validate imperative Apex calls in LWC JavaScript ([#102](https://github.com/mcarvin8/aplint/pull/102)) - ([78ef28f](https://github.com/mcarvin8/aplint/commit/78ef28fabb77628747f36ec4de04236507cc63b7))
- Validate LWC wire adapters and GraphQL callbacks ([#101](https://github.com/mcarvin8/aplint/pull/101)) - ([a137533](https://github.com/mcarvin8/aplint/commit/a13753371e4b8f0bcb8fa715b0910890b697733f))
- Validate LWC @api and @track decorators ([#100](https://github.com/mcarvin8/aplint/pull/100)) - ([d3783e9](https://github.com/mcarvin8/aplint/commit/d3783e9c25786b189d98dd8d387e489bd8b41efa))
- Check LWC globals, document queries and HTML access ([#99](https://github.com/mcarvin8/aplint/pull/99)) - ([372377a](https://github.com/mcarvin8/aplint/commit/372377a71e8b0ba4facd76f7573fa39509bc7fac))
- Check Aura interop imports in LWC JavaScript ([#98](https://github.com/mcarvin8/aplint/pull/98)) - ([2b27e8b](https://github.com/mcarvin8/aplint/commit/2b27e8b0dce4dd494bde8d3eef7a6ca7d0da3384))
- Lint JavaScript imports in Lightning Web Component bundles ([#97](https://github.com/mcarvin8/aplint/pull/97)) - ([4cde4d3](https://github.com/mcarvin8/aplint/commit/4cde4d33ee96102ad66047988c2e8bd67a6e18fb))

### 📚 Documentation


- Add GitHub Marketplace badge and aplint Action quick start ([#95](https://github.com/mcarvin8/aplint/pull/95)) - ([cee08d9](https://github.com/mcarvin8/aplint/commit/cee08d9d096101218401b46ff2619009f09163e4))

### ⚙️ Miscellaneous Tasks


- Verify LWC diagnostic parity against pinned ESLint plugins ([#104](https://github.com/mcarvin8/aplint/pull/104)) - ([547bbd3](https://github.com/mcarvin8/aplint/commit/547bbd3f9f4a3b7cc0e7042b2cf21093e44ba626))


## [0.10.5](https://github.com/mcarvin8/aplint/compare/v0.10.4...v0.10.5) - 2026-12-28

### ⛰️ Features


- Support XPath checks on inline SOQL and Apex string literals ([#93](https://github.com/mcarvin8/aplint/pull/93)) - ([58c9059](https://github.com/mcarvin8/aplint/commit/58c90594f8d545beed291d6c05da2c0b22686f2d))
- Migrate and render PMD XPath diagnostic messages ([#92](https://github.com/mcarvin8/aplint/pull/92)) - ([cafef11](https://github.com/mcarvin8/aplint/commit/cafef11b85f8cce01f3d43d1ee181fb1fde411ba))
- Support XPath pattern matching and Apex trigger and annotation findings ([#91](https://github.com/mcarvin8/aplint/pull/91)) - ([779efa1](https://github.com/mcarvin8/aplint/commit/779efa14d606f62ad500ed332fe0c332e5e8fec0))
- Bind typed Apex XPath properties and migrate inline PMD defaults ([#90](https://github.com/mcarvin8/aplint/pull/90)) - ([f440a04](https://github.com/mcarvin8/aplint/commit/f440a04ecc88987e4100853e902eb61e9236989a))
- Support Apex XPath method and statement findings and sibling navigation ([#89](https://github.com/mcarvin8/aplint/pull/89)) - ([b6adf97](https://github.com/mcarvin8/aplint/commit/b6adf9777c323b1e0f4726a00495f10888ed0709))
- Support Apex class and ancestor predicates in XPath rules ([#88](https://github.com/mcarvin8/aplint/pull/88)) - ([da2af5e](https://github.com/mcarvin8/aplint/commit/da2af5e6fb609c758d407eb63b6a99b6876868fa))
- Expand XPath method call rules with string, boolean and count predicates ([#87](https://github.com/mcarvin8/aplint/pull/87)) - ([887283a](https://github.com/mcarvin8/aplint/commit/887283a1de1aba6f8bad29bc8218f0ecc8fc9bb7))
- Migrate supported PMD Apex XPath rules to aplint.toml ([#86](https://github.com/mcarvin8/aplint/pull/86)) - ([2a9f214](https://github.com/mcarvin8/aplint/commit/2a9f214949f6ceca5d9c36b5a656e27e9d57d75d))
- Support custom XPath method call rules for Apex ([#85](https://github.com/mcarvin8/aplint/pull/85)) - ([c93d110](https://github.com/mcarvin8/aplint/commit/c93d110b672f216c179f3fcdda46d52df39a412b))

### 🐛 Bug Fixes


- Identify skipped inline XPath rules during PMD migration ([#84](https://github.com/mcarvin8/aplint/pull/84)) - ([182aca6](https://github.com/mcarvin8/aplint/commit/182aca64cc5e705f05982b97e73797ac0cce5e7c))

### 📚 Documentation


- Audit custom PMD Apex XPath rules and migration gaps ([#82](https://github.com/mcarvin8/aplint/pull/82)) - ([dd9903c](https://github.com/mcarvin8/aplint/commit/dd9903c196ba6d9e1a8c439a49474dbf9d6e7871))

### ⚙️ Miscellaneous Tasks


- Verify XPath parity and release readiness ([#94](https://github.com/mcarvin8/aplint/pull/94)) - ([d50acc9](https://github.com/mcarvin8/aplint/commit/d50acc90670427a96e56139b2fa936a07748767e))


## [0.10.4](https://github.com/mcarvin8/aplint/compare/v0.10.3...v0.10.4) - 2026-12-23

### ⛰️ Features


- *(cli)* Cache unchanged findings across repeated checks ([#79](https://github.com/mcarvin8/aplint/pull/79)) - ([6a7f354](https://github.com/mcarvin8/aplint/commit/6a7f354f6ddd32b2e1ec405456b2c4eb377e8fac))

### 📚 Documentation


- Audit LWC and Aura rules for native analysis ([#80](https://github.com/mcarvin8/aplint/pull/80)) - ([c982db3](https://github.com/mcarvin8/aplint/commit/c982db337764244fe9ecb7ec48d81ee9ebc0bc6e))


## [0.10.3](https://github.com/mcarvin8/aplint/compare/v0.10.2...v0.10.3) - 2026-12-23

### ⛰️ Features


- *(lsp)* Add opt-in project analysis for Apex and Flow ([#76](https://github.com/mcarvin8/aplint/pull/76)) - ([14ff93f](https://github.com/mcarvin8/aplint/commit/14ff93f1ad5c8593126962f1ef3799c778ebcbc3))

### ⚙️ Miscellaneous Tasks


- *(bench)* Measure LSP latency and resident memory ([#74](https://github.com/mcarvin8/aplint/pull/74)) - ([4c81094](https://github.com/mcarvin8/aplint/commit/4c810949e4074b6932826db2bb14cdb4a880f198))


## [0.10.2](https://github.com/mcarvin8/aplint/compare/v0.10.1...v0.10.2) - 2026-12-22

### 🐛 Bug Fixes


- Replace unmaintained YAML dependency in Code Analyzer migration ([#73](https://github.com/mcarvin8/aplint/pull/73)) - ([6108d6e](https://github.com/mcarvin8/aplint/commit/6108d6e941ddb801151401f4da3c1a5797ec3e9e))

### 📚 Documentation


- Link the published VS Code extension and mark the roadmap milestone complete ([#70](https://github.com/mcarvin8/aplint/pull/70)) - ([111a8e3](https://github.com/mcarvin8/aplint/commit/111a8e3aee1c9fea243c399066d56d3c2efd443f))


## [0.10.1](https://github.com/mcarvin8/aplint/compare/v0.10.0...v0.10.1) - 2026-12-22

### ⛰️ Features


- Add a stdio language server with live diagnostics and safe code actions ([#67](https://github.com/mcarvin8/aplint/pull/67)) - ([4be835e](https://github.com/mcarvin8/aplint/commit/4be835e4cfac9242a92475b6f769105cadae62c3))


## [0.10.0](https://github.com/mcarvin8/aplint/compare/v0.9.1...v0.10.0) - 2026-12-22

### ⛰️ Features


- Remove standalone unused Apex locals without initializers for AL108 ([#66](https://github.com/mcarvin8/aplint/pull/66)) - ([b6382ec](https://github.com/mcarvin8/aplint/commit/b6382ec6a153527d0eaf5842f186b771f03f50f4))
- Fix repeated blank lines and configurable mixed indentation ([#65](https://github.com/mcarvin8/aplint/pull/65)) - ([116072d](https://github.com/mcarvin8/aplint/commit/116072d7dbc809120171363ebf72e99ccb220f3d))
- Migrate legacy Apex test methods and split local declarations ([#64](https://github.com/mcarvin8/aplint/pull/64)) - ([6f7fcc5](https://github.com/mcarvin8/aplint/commit/6f7fcc50536a7a83a1fe70a5023bb3890f485bed))
- Add guarded Apex brace fixes for AL203 through AL206 ([#62](https://github.com/mcarvin8/aplint/pull/62)) - ([29a0021](https://github.com/mcarvin8/aplint/commit/29a00218330819f38baa60a6698717c54ba905dd))


## [0.9.1](https://github.com/mcarvin8/aplint/compare/v0.9.0...v0.9.1) - 2026-12-21

### ⛰️ Features


- Preview and apply safe Apex fixes for AL212 and AL901 ([#60](https://github.com/mcarvin8/aplint/pull/60)) - ([a2fa769](https://github.com/mcarvin8/aplint/commit/a2fa7698e18e88b3f8ead6564b540d3c3a3f8ddc))

### 📚 Documentation


- Streamline the README and move detailed guidance into docs ([#59](https://github.com/mcarvin8/aplint/pull/59)) - ([479080b](https://github.com/mcarvin8/aplint/commit/479080b9cdb63366ee946befa001c4ff4da4a308))
- Audit autofix safety for all 102 built-in rules ([#57](https://github.com/mcarvin8/aplint/pull/57)) - ([336951d](https://github.com/mcarvin8/aplint/commit/336951d4e08262cbfe6339380dcd3eca802fd3bf))

### ⚙️ Miscellaneous Tasks


- Update crate description - ([d8b2fa3](https://github.com/mcarvin8/aplint/commit/d8b2fa39a392b23430e4cb086ab4a4bf274a7a3b))


## [0.9.0](https://github.com/mcarvin8/aplint/compare/v0.8.0...v0.9.0) - 2026-12-21

### ⛰️ Features


- *(regex)* [**breaking**] Support custom rules in aplint.toml ([#54](https://github.com/mcarvin8/aplint/pull/54)) - ([a93e830](https://github.com/mcarvin8/aplint/commit/a93e83022055b1f4ba8f7e288763051037db045e))
- Migrate PMD and Salesforce Code Analyzer settings to aplint.toml ([#56](https://github.com/mcarvin8/aplint/pull/56)) - ([22dfc97](https://github.com/mcarvin8/aplint/commit/22dfc9712de2ed3d6b1c181b5f66317ec30b578b))
- Baseline existing findings for CI ([#55](https://github.com/mcarvin8/aplint/pull/55)) - ([61ba3d4](https://github.com/mcarvin8/aplint/commit/61ba3d4116b45d2ccdda0e5b2dd3abb8709c690e))
- Support per-rule severity overrides in aplint.toml ([#52](https://github.com/mcarvin8/aplint/pull/52)) - ([e19cf1e](https://github.com/mcarvin8/aplint/commit/e19cf1ed69e3daa5faba606a126f6bcd31039598))


## [0.8.0](https://github.com/mcarvin8/aplint/compare/v0.7.1...v0.8.0) - 2026-12-18

### ⛰️ Features


- Add 13 Salesforce AppExchange Apex rules ([#47](https://github.com/mcarvin8/aplint/pull/47)) - ([1bf5120](https://github.com/mcarvin8/aplint/commit/1bf5120b50764afd944687187d9f69b60fe95343))

### 📚 Documentation


- Add node.js section - ([3087c62](https://github.com/mcarvin8/aplint/commit/3087c62fbff9859dfc547b069e3456a339d48e34))
- Mark npm backlog item done - ([f079c7f](https://github.com/mcarvin8/aplint/commit/f079c7fb5bb899288a8ff44c9b4860ba6b00032f))

### ⚙️ Miscellaneous Tasks


- Compare AppExchange Apex findings and performance with Salesforce PMD ([#48](https://github.com/mcarvin8/aplint/pull/48)) - ([145be16](https://github.com/mcarvin8/aplint/commit/145be16ec7a0c305b1f3f42c73ce32043b6da578))


## [0.7.1](https://github.com/mcarvin8/aplint/compare/v0.7.0...v0.7.1) - 2026-12-17

### ⛰️ Features


- Expose a reusable CLI entry point for Rust hosts ([#39](https://github.com/mcarvin8/aplint/pull/39)) - ([43e056c](https://github.com/mcarvin8/aplint/commit/43e056cbca5afe2827581400359ea3648d7145b7))
- Expose workspace linting through the public Rust API ([#37](https://github.com/mcarvin8/aplint/pull/37)) - ([54acee0](https://github.com/mcarvin8/aplint/commit/54acee0718a2d4333ad61e15db087022e40ad5e0))


## [0.7.0](https://github.com/mcarvin8/aplint/compare/v0.6.2...v0.7.0) - 2026-12-16

### ⛰️ Features


- Port Salesforce Code Analyzer's built-in Regex rules ([#34](https://github.com/mcarvin8/aplint/pull/34)) - ([fda43f1](https://github.com/mcarvin8/aplint/commit/fda43f186e13f5eb9bf457121272232f48b65a6d))

### ⚙️ Miscellaneous Tasks


- Run only comparisons affected by script changes ([#36](https://github.com/mcarvin8/aplint/pull/36)) - ([6d12f4d](https://github.com/mcarvin8/aplint/commit/6d12f4d7648527015ae253a4317d21c087bd7418))


## [0.6.2](https://github.com/mcarvin8/aplint/compare/v0.6.1...v0.6.2) - 2026-12-16

### ⛰️ Features


- Add UnusedMethod and AvoidInterfaceAsMapKey ([#33](https://github.com/mcarvin8/aplint/pull/33)) - ([dcd1ec9](https://github.com/mcarvin8/aplint/commit/dcd1ec90204bd2bc3311630056965c30bed63229))

### 📚 Documentation


- Point the README at the site and drop stale numbers ([#32](https://github.com/mcarvin8/aplint/pull/32)) - ([44f1856](https://github.com/mcarvin8/aplint/commit/44f1856d29f4f53df6d868e9df6b8e9201a36f96))

### ⚙️ Miscellaneous Tasks


- Publish release benchmarks to GitHub Pages ([#30](https://github.com/mcarvin8/aplint/pull/30)) - ([80f65a4](https://github.com/mcarvin8/aplint/commit/80f65a49c74a27aaaa069c31f202c55def417d9d))


## [0.6.1](https://github.com/mcarvin8/aplint/compare/v0.6.0...v0.6.1) - 2026-12-15

### ⛰️ Features


- *(flow)* Follow subflows in the dataflow rules ([#29](https://github.com/mcarvin8/aplint/pull/29)) - ([bc8e8af](https://github.com/mcarvin8/aplint/commit/bc8e8af77da171a37cf9bfb2373b0eaa363ff126))
- *(flow)* Add PreventPassingUserData and SameRecordUpdate rules ([#27](https://github.com/mcarvin8/aplint/pull/27)) - ([cc96681](https://github.com/mcarvin8/aplint/commit/cc966818fcf3da4140bb502ee839176ebcabdd1b))


## [0.6.0](https://github.com/mcarvin8/aplint/compare/v0.5.0...v0.6.0) - 2026-12-15

### ⛰️ Features


- Add ApexDoc and OperationWithHighCostInLoop rules ([#25](https://github.com/mcarvin8/aplint/pull/25)) - ([0e72b0c](https://github.com/mcarvin8/aplint/commit/0e72b0cf12b144ad840c39b4c188bc0c8f3b3c7d))


## [0.5.0](https://github.com/mcarvin8/aplint/compare/v0.4.1...v0.5.0) - 2026-12-15

### ⛰️ Features


- *(bestpractices)* Add four PMD bestpractices rules ([#23](https://github.com/mcarvin8/aplint/pull/23)) - ([80f13f7](https://github.com/mcarvin8/aplint/commit/80f13f7244edb9b3bc75b0de80b2f183ddfb9186))
- *(codestyle)* Add naming-convention rules and FieldDeclarationsShouldBeAtStart ([#21](https://github.com/mcarvin8/aplint/pull/21)) - ([af59233](https://github.com/mcarvin8/aplint/commit/af592336bbaf5e58801162e93c4b82a2d0e2e1fe))
- *(design)* Add AvoidBooleanMethodParameters, ExcessivePublicCount, TooManyFields, NcssCount ([#24](https://github.com/mcarvin8/aplint/pull/24)) - ([a521f48](https://github.com/mcarvin8/aplint/commit/a521f482f340deaa73851d332eaf7554fb812ee7))
- *(errorprone)* Add six PMD errorprone rules ([#22](https://github.com/mcarvin8/aplint/pull/22)) - ([79faac1](https://github.com/mcarvin8/aplint/commit/79faac131cfcbe70874b050d86bca08d057df039))
- *(security)* Add ApexXSSFromEscapeFalse, ApexOpenRedirect, ApexXSSFromURLParam ([#19](https://github.com/mcarvin8/aplint/pull/19)) - ([7b64e5c](https://github.com/mcarvin8/aplint/commit/7b64e5c7e543365c377ec52405b859212027bbef))


## [0.4.1](https://github.com/mcarvin8/aplint/compare/v0.4.0...v0.4.1) - 2026-12-15

### ⛰️ Features


- *(flow)* Add CyclicSubflow (AL701) ([#16](https://github.com/mcarvin8/aplint/pull/16)) - ([8c51895](https://github.com/mcarvin8/aplint/commit/8c518950629efd4c6dc17159b4f7d53dce74bab7))

### ⚙️ Miscellaneous Tasks


- Compare flow rules with Code Analyzer's Flow Scanner ([#18](https://github.com/mcarvin8/aplint/pull/18)) - ([b3f3a3e](https://github.com/mcarvin8/aplint/commit/b3f3a3eece5c5e86940c3f33bca73a7eb34b844d))


## [0.4.0](https://github.com/mcarvin8/aplint/compare/v0.3.0...v0.4.0) - 2026-12-14

### ⛰️ Features


- *(flow)* Add DbInLoop, TriggerCallout, TriggerWaitEvent, UnreachableElement, UnusedResource ([#14](https://github.com/mcarvin8/aplint/pull/14)) - ([35b5e42](https://github.com/mcarvin8/aplint/commit/35b5e42910d824da5b7e225cd9bd9720265ef878))
- *(flow)* Add flow linting with six Code Analyzer Flow Scanner rules ([#12](https://github.com/mcarvin8/aplint/pull/12)) - ([508892e](https://github.com/mcarvin8/aplint/commit/508892e228aa315324b17d9812e179a6a8e5bcc2))

### 📚 Documentation


- Compare performance with PMD and Code Analyzer's Flow Scanner ([#15](https://github.com/mcarvin8/aplint/pull/15)) - ([a959b1c](https://github.com/mcarvin8/aplint/commit/a959b1cf65e39a6c43832061f202a9a8eab906a6))


## [0.3.0](https://github.com/mcarvin8/aplint/compare/v0.2.0...v0.3.0) - 2026-12-14

### ⛰️ Features


- *(design)* Add StdCyclomaticComplexity rule (AL305) ([#10](https://github.com/mcarvin8/aplint/pull/10)) - ([d099e4a](https://github.com/mcarvin8/aplint/commit/d099e4aff6199336b8f47cfd5e87341fb0672d7d))
- *(design)* Add CognitiveComplexity rule (AL304) ([#9](https://github.com/mcarvin8/aplint/pull/9)) - ([a201e96](https://github.com/mcarvin8/aplint/commit/a201e96a6304b9c6d42949f6c1c1bab38fae5718))
- *(security)* Add ApexCRUDViolation rule (AL607) ([#7](https://github.com/mcarvin8/aplint/pull/7)) - ([2ab8304](https://github.com/mcarvin8/aplint/commit/2ab8304cb1d23712b260e8c808bfe2413ad5f6c5))
- Scope a run to a package.xml manifest with --manifest ([#11](https://github.com/mcarvin8/aplint/pull/11)) - ([cead68b](https://github.com/mcarvin8/aplint/commit/cead68b88991d0acfac2746fbd55ecfe5dfcf32d))
- Add SARIF output ([#5](https://github.com/mcarvin8/aplint/pull/5)) - ([bf78be9](https://github.com/mcarvin8/aplint/commit/bf78be9f54d8b7031fb3d70a8023c8b1b08f2274))
- Add aplint.toml config file ([#3](https://github.com/mcarvin8/aplint/pull/3)) - ([16f0f79](https://github.com/mcarvin8/aplint/commit/16f0f7992b2c391327e23f5f0400c72b07b103dc))

### 🐛 Bug Fixes


- *(security)* Match PMD in AL601 and AL605; kill surviving mutants ([#8](https://github.com/mcarvin8/aplint/pull/8)) - ([d1dccbf](https://github.com/mcarvin8/aplint/commit/d1dccbf2f95dd1ab4dd4e928615e98048b2de370))

### 🧪 Testing


- Kill surviving mutants ([#6](https://github.com/mcarvin8/aplint/pull/6)) - ([85ab639](https://github.com/mcarvin8/aplint/commit/85ab639fc0c6c1a54863b685aed194ba857bd41f))


## [0.2.0](https://github.com/mcarvin8/aplint/compare/v0.1.0...v0.2.0) - 2026-12-14

### ⛰️ Features


- Flag System.Assert calls in AL102 - ([9500a95](https://github.com/mcarvin8/aplint/commit/9500a95bf8857fb6ae4f2c5d36d44fdc582d988a))

### 🐛 Bug Fixes


- Match PMD in AL105, AL202, AL501 and AL503 - ([9403a51](https://github.com/mcarvin8/aplint/commit/9403a51e0fdf9315601d3e560f8bbe63ebd21c98))
- Flag for-loop initializers in AL207 - ([c217f80](https://github.com/mcarvin8/aplint/commit/c217f807f10ceff23db4d77fd9c5afebc5878fda))
- Match PMD in AL301 and AL408 - ([e4f8eca](https://github.com/mcarvin8/aplint/commit/e4f8eca7b31c848a92412f4875a8f9c5efbc3018))
- Match PMD in AL601 and AL602 - ([5af3e63](https://github.com/mcarvin8/aplint/commit/5af3e635cb532ef0a42e7792f2246ec6ce119a9b))
- Match PMD for AvoidNonRestrictiveQueries and CyclomaticComplexity - ([c8b62f1](https://github.com/mcarvin8/aplint/commit/c8b62f17b36b96e3cf73e72186e23104cae88049))
- Match PMD for assertion-message and brace rules - ([5f02485](https://github.com/mcarvin8/aplint/commit/5f02485c063ff21d475fc4d3a923705aa7b24b36))
- [**breaking**] Move ApexCSRF to errorprone as AL410 - ([1063a6d](https://github.com/mcarvin8/aplint/commit/1063a6d3d374a4b5fe2791a8dbbf780e57e0d940))

### ⚡ Performance


- Avoid redundant work in AL102 and AL303 - ([593264c](https://github.com/mcarvin8/aplint/commit/593264c56b3fb4389aa188c718ec9c81fbb2069b))

