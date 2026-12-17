# Rust migration plan: yiyin (TypeScript/JavaScript)

2 packages, 70 source files (5031 lines), 0 test files, 16 UI files, grouped into 41 units.

| Ready | Caution | Blocked | Keep in source language |
| ---: | ---: | ---: | ---: |
| 12 | 15 | 1 | 13 |

## Start here

Best first ports: safe to port (readiness) and worth porting (loops and string work, tests, size).

| # | Unit | Lines | Priority | Readiness | Tests | Bridge | Main risks |
| ---: | --- | ---: | ---: | ---: | ---: | --- | --- |
| 1 | `electron/src/` | 250 | 46 | 70 | 0 | napi-rs | Dynamic typing (2); JSON round-trips (5) |
| 2 | `electron/src/modules/exiftool/` | 215 | 45 | 70 | 0 | napi-rs | Regex features the `regex` crate lacks (1); Date parsing (1); Insertion-ordered maps and object keys (1) |
| 3 | `web/util/` | 280 | 42 | 52 | 0 | napi-rs | String offsets and slicing (8); Async and promises (4); Dynamic typing (3) |

### `electron/src/`

250 lines in 3 files, wave 2, priority 46, readiness 70, bridge **napi-rs**.

- 1 npm dependency not in the crate table: check it by hand.
- Import cycle with web/modules/temp-field/, web/modules/text-tool/, electron/src/modules/queue/, electron/src/utils/, electron/src/modules/exiftool/, electron/src/router/, electron/main/, electron/src/common/, electron/src/modules/image-tool/, common/const/: port them together.
- Imports `common/const/`, `common/utils/`, `electron/src/modules/image-tool/`, `electron/src/utils/`: port them first, or port them together.
- No tests found: write characterization tests against the original code first.
- Dynamic typing x2: `electron/src/interface.ts:47`, `electron/src/interface.ts:49`
- JSON round-trips x5: `electron/src/config.ts:92`, `electron/src/config.ts:114`, `electron/src/config.ts:178`

### `electron/src/modules/exiftool/`

215 lines in 2 files, wave 2, priority 45, readiness 70, bridge **napi-rs**.

- 2 npm dependencies not in the crate table: check them by hand.
- Import cycle with web/modules/temp-field/, web/modules/text-tool/, electron/src/modules/queue/, electron/src/utils/, electron/src/router/, electron/main/, electron/src/common/, electron/src/modules/image-tool/, electron/src/, common/const/: port them together.
- Imports `electron/src/`, `electron/src/utils/`: port them first, or port them together.
- No tests found: write characterization tests against the original code first.
- Regex features the `regex` crate lacks x1: `electron/src/modules/exiftool/index.ts:74`
- Date parsing x1: `electron/src/modules/exiftool/index.ts:121`
- Insertion-ordered maps and object keys x1: `electron/src/modules/exiftool/index.ts:57`
- Number semantics x1: `electron/src/modules/exiftool/index.ts:195`

### `web/util/`

280 lines in 3 files, wave 1, priority 42, readiness 52, bridge **napi-rs**.

- Imports `common/utils/`: port it first, or port them together.
- No tests found: write characterization tests against the original code first.
- String offsets and slicing x8: `web/util/md5.ts:12`, `web/util/md5.ts:20`, `web/util/md5.ts:21`
- Async and promises x4: `web/util/util.ts:56`, `web/util/util.ts:64`, `web/util/util.ts:99`
- Dynamic typing x3: `web/util/util.ts:96`, `web/util/util.ts:100`, `web/util/util.ts:118`
- Callback-shaped APIs x2: `web/util/model-map.ts:3`, `web/util/util.ts:130`
- Number semantics x34: `web/util/md5.ts:3`, `web/util/md5.ts:4`, `web/util/md5.ts:10`

## Order by package

Packages come after the workspace packages they use. Inside a package, port by wave: a unit's imports are in earlier waves.

### 1. yiyin (`.`, node, 0 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `web/components/action-item/` | keep | 4 | 94 | keep | - |
| 0 | `dev.js` | ready | 21 | 93 | napi-rs | String offsets and slicing (1); Async and promises (1) |
| 0 | `electron/` | ready | 38 | 93 | napi-rs | - |
| 0 | `web/components/font-dialog/` | keep | 62 | 88 | keep | Async and promises (2); State outside the arguments (globals, environment) (1) |
| 0 | `electron/src/modules/router/` | caution | 52 | 81 | napi-rs | Dynamic typing (5); Insertion-ordered maps and object keys (2) |
| 0 | `release.js` | ready | 103 | 72 | napi-rs | String offsets and slicing (1); Async and promises (8) |
| 0 | `common/utils/` | caution | 164 | 49 | napi-rs | String offsets and slicing (2); Dynamic typing (18) |
| 1 | `electron/preload/` | ready | 37 | 87 | napi-rs | Dynamic typing (6); Insertion-ordered maps and object keys (1) |
| 1 | `scripts/` | ready | 72 | 82 | napi-rs | String offsets and slicing (1); Async and promises (3) |
| 1 | `common/modules/exif-format/` | caution | 119 | 81 | napi-rs | String offsets and slicing (1); Dynamic typing (5) |
| 1 | `web/util/` | ready | 280 | 52 | napi-rs | String offsets and slicing (8); Async and promises (4) |
| 2 | `electron/src/common/` | ready | 14 | 95 | napi-rs | - |
| 2 | `web/modules/image-tool/` | caution | 125 | 91 | napi-rs | Async and promises (3) |
| 2 | `common/const/` | caution | 157 | 89 | napi-rs | - |
| 2 | `web/modules/temp-field/` | caution | 81 | 84 | napi-rs | Async and promises (4); Dynamic typing (2) |
| 2 | `electron/src/modules/queue/` | caution | 102 | 78 | napi-rs | Async and promises (10); Dynamic typing (2) |
| 2 | `web/modules/text-tool/` | caution | 316 | 76 | napi-rs | Async and promises (4); Dynamic typing (3) |
| 2 | `electron/main/` | caution | 208 | 71 | napi-rs | Date parsing (1); Async and promises (19) |
| 2 | `electron/src/router/` | ready | 164 | 71 | napi-rs | Async and promises (23); Dynamic typing (5) |
| 2 | `electron/src/` | ready | 250 | 70 | napi-rs | Dynamic typing (2); JSON round-trips (5) |
| 2 | `electron/src/modules/exiftool/` | ready | 215 | 70 | napi-rs | Regex features the `regex` crate lacks (1); Date parsing (1) |
| 2 | `electron/src/modules/image-tool/` | caution | 530 | 48 | napi-rs | Async and promises (35); Dynamic typing (1) |
| 2 | `electron/src/utils/` | caution | 117 | 47 | napi-rs | Date parsing (9); String offsets and slicing (4) |
| 3 | `web/main/components/` | ready | 5 | 98 | napi-rs | - |
| 3 | `web/main/components/footer/` | keep | 2 | 98 | keep | - |
| 3 | `web/components/font-setting/` | keep | 14 | 94 | keep | - |
| 3 | `web/main/components/header/` | keep | 16 | 94 | keep | - |
| 3 | `web/main/components/static-dialog/` | keep | 8 | 94 | keep | - |
| 3 | `web/components/field-select/` | keep | 15 | 92 | keep | State outside the arguments (globals, environment) (1) |
| 3 | `web/components/` | ready | 5 | 91 | napi-rs | - |
| 3 | `web/main/components/param-dialog/` | keep | 90 | 79 | keep | String offsets and slicing (2); Async and promises (4) |
| 3 | `web/main/components/param-setting/` | keep | 137 | 79 | keep | State outside the arguments (globals, environment) (4); Async and promises (2) |
| 3 | `web/components/font-select/` | keep | 68 | 77 | keep | State outside the arguments (globals, environment) (4); Insertion-ordered maps and object keys (2) |
| 3 | `web/main/components/temp-setting/` | keep | 165 | 74 | keep | String offsets and slicing (2); State outside the arguments (globals, environment) (3) |
| 3 | `web/main/` | keep | 158 | 70 | keep | Async and promises (14); State outside the arguments (globals, environment) (3) |
| 3 | `web/main/components/actions/` | keep | 313 | 60 | keep | Regex features the `regex` crate lacks (1); State outside the arguments (globals, environment) (26) |
| 3 | `web/store/` | blocked | 126 | 52 | napi-rs | Async and promises (10); State outside the arguments (globals, environment) (3) |

### 2. @db/logger (`electron/src/modules/logger`, node, 0 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `electron/src/modules/logger/esm/src/` | caution | 296 | 38 | napi-rs | Date parsing (9); String offsets and slicing (4) |
| 0 | `electron/src/modules/logger/cjs/src/` | caution | 324 | 32 | napi-rs | Date parsing (9); String offsets and slicing (4) |
| 1 | `electron/src/modules/logger/esm/` | caution | 24 | 95 | napi-rs | Async and promises (3); Exceptions (1) |
| 1 | `electron/src/modules/logger/cjs/` | caution | 34 | 90 | napi-rs | Async and promises (3); Reflection and prototypes (3) |

## npm dependencies

| Package | Units | Rust | Fit | Note |
| --- | ---: | --- | --- | --- |
| `svelte` | 1 | - | none | The Svelte compiler is JS only. Keep it in JS. |
| `electron` | 5 | ? | unknown |  |
| `@modules/logger` | 3 | ? | unknown |  |
| `@ffmpeg-installer/ffmpeg` | 1 | ? | unknown |  |
| `@ggchivalrous/db-ui` | 1 | ? | unknown |  |
| `adm-zip` | 1 | ? | unknown |  |
| `exif-parser` | 1 | ? | unknown |  |
| `mime` | 1 | ? | unknown |  |
| `octokit` | 1 | ? | unknown |  |
| `tar` | 1 | ? | unknown |  |
| `fluent-ffmpeg` | 1 | ffmpeg-next | partial | Binds the C libraries. For pure Rust, remade-ffmpeg covers a subset of codecs (and has an ffmpeg-compatible CLI): check its codec table. |
| `axios` | 1 | reqwest | good |  |
| `sharp` | 1 | image | good |  |

## Blocked

- `web/store/`: `svelte` has no Rust equivalent.

## Risk guide

- **String offsets and slicing** (High): Rust slices strings at UTF-8 byte offsets that fall on character boundaries. Convert offsets from the source's indexing units as needed and test with non-ASCII text.
- **Regex features the `regex` crate lacks** (High): Lookaround, backreferences and the `y` flag are not in the `regex` crate. Use `fancy-regex` for those patterns, or rewrite them, and test them on non-ASCII text: `\w`, `\b` and case-insensitive matching differ between engines even where a pattern compiles. JS `/i` without `u` never matches a non-ASCII letter to an ASCII one, Rust `(?i)` does (`ſ` matches `s`, the Kelvin sign `K` matches `k`): write `(?i-u)` or compare with `eq_ignore_ascii_case`.
- **Regexes built at runtime** (High): Patterns come from data or config, in the original language's regex syntax. Rust regex syntax differs, so user-visible behavior can change. Pin it with tests on real patterns.
- **Dynamic typing** (Medium): Values whose shape is checked at runtime need an explicit Rust enum or `serde_json::Value`.
- **Insertion-ordered maps and object keys** (Medium): JS Map, Set and object keys keep insertion order. `HashMap` does not: use `indexmap` wherever order reaches output. With serde_json's `preserve_order`, `Map::remove` swaps the last key into the hole: use `shift_remove` for JS `delete`. Sort with `js::sort` when a comparator can return NaN: the order then depends on V8's algorithm.
- **Exceptions** (Low): Represent source exceptions with `Result`. Preserve the original exception type and message when errors cross the bridge.
- **Async and promises** (Medium): Promises become futures. Bridge with napi-rs `async fn` or `wasm-bindgen-futures`, or keep the async shell in JS and port the sync core.
- **Class inheritance** (Medium): Class hierarchies become traits plus composition; `instanceof` checks become enums.
- **Reflection and prototypes** (Medium): Proxy, Reflect, Symbol and prototype tricks need a redesign, not a translation.
- **Callback-shaped APIs** (Medium): Function-typed parameters and methods cross the bridge on every call. Keep boundaries coarse: pass data in, get data out.
- **Number semantics** (Low): JS numbers are f64; bitwise ops truncate to i32; parseInt is lenient. Pick Rust integer types deliberately. Printing differs: `${n}` gives `1e+21`, `1e-7` and `0` for -0 where Rust's `{}` does not, so use `js::number_to_string`. `Math.round` rounds halves up (-2.5 gives -2), Rust's `round` away from zero: use `js::math_round`. `toFixed` rounds exact halves up ((2.5).toFixed(0) is "3"), Rust's `{:.0}` to even.
- **JSON round-trips** (Low): JSON.stringify key order and number formatting must match `serde_json` output if the result is user-visible.
- **Clock and random numbers** (Low): Results that depend on the time or on random numbers differ on every run, so a plain recording cannot pin them down. Record with `record --pin-clock` (TS/JS with the napi bridge, Python): `Date.now()`, `new Date()` and `Math.random` (`time.time`, `datetime.now` and `random`) then return fixed values during record, diff and gate, and the port reads the same ones from `src/port/pinned.rs` (`now_ms()`, `random()`, a documented mulberry32). Or pass the time and the seed in as parameters.
- **Intl and locale-aware strings** (High): `Intl.Segmenter`, `Intl.Collator`, `normalize` and the `toLocale*` methods run on the engine's ICU data. ICU4X (`icu_segmenter`, `icu_collator`, `icu_normalizer`) covers them, but engines still differ at the edges: V8 splits a katakana compound such as "ドラゴンクエスト" with its CJK dictionary where ICU4X keeps it whole. Record CJK, Thai and accented inputs, and list a difference you accept in `known-diffs.jsonl`.
- **Date parsing** (High): `Date.parse` and `new Date(string)` accept implementation-defined formats: V8 takes `Wed, 25 Nov 2026 10:00:00 GMT`, `May 1, 21` and `Wed Sep 1 2021 08:43:51 (Coordinated Universal Time)`, rolls `2026-02-30` over to 2 March, and reads a date-time without a zone in local time. No crate parses the same set. Port the formats the data really holds, and test them with a generator of date strings, not only the recorded cases: dates inside other encodings rarely come out of `record` or `fuzz`.
- **State outside the arguments (globals, environment)** (Medium): A function that reads or changes a module, package or global variable, or reads the environment, does not depend on its arguments alone: a port owns a second copy of the variable (other code of the source module no longer sees its changes) and a recording holds this machine's value. `bridge` keeps such an export in the source language; port it together with the state, or pass the state in as a parameter.

## Whole app

Shape: **server**.

| Entry point | Kind | Found from |
| --- | --- | --- |
| `electron/src/router/image.ts` | server | `.listen(` at electron/src/router/image.ts:48 |
| `electron/src/router/open.ts` | server | `.listen(` at electron/src/router/open.ts:11 |
| `electron/src/router/query.ts` | server | `.listen(` at electron/src/router/query.ts:13 |

### Every dependency

| Dependency | Declared | Used by | Rust | Fit | Note |
| --- | --- | --- | --- | --- | --- |
| `svelte` | no | 1 | - | none | The Svelte compiler is JS only. Keep it in JS. |
| `@ggchivalrous/db-ui` | no | 13 | ? | unknown |  |
| `electron` | no | 5 | ? | unknown |  |
| `@modules/logger` | no | 3 | ? | unknown |  |
| `@ffmpeg-installer/ffmpeg` | yes | 1 | ? | unknown |  |
| `@web/assets` | no | 1 | ? | unknown |  |
| `adm-zip` | no | 1 | ? | unknown |  |
| `exif-parser` | no | 1 | ? | unknown |  |
| `mime` | no | 1 | ? | unknown |  |
| `octokit` | yes | 1 | ? | unknown |  |
| `tar` | no | 1 | ? | unknown |  |
| `fluent-ffmpeg` | yes | 1 | ffmpeg-next | partial | Binds the C libraries. For pure Rust, remade-ffmpeg covers a subset of codecs (and has an ffmpeg-compatible CLI): check its codec table. |
| `axios` | no | 1 | reqwest | good |  |
| `sharp` | yes | 1 | image | good |  |

### Pieces, in port order

- wave 0: `common/utils/` (164 lines)
- wave 0: `dev.js` (21 lines)
- wave 0: `electron/` (38 lines)
- wave 0: `electron/src/modules/logger/cjs/src/` (324 lines)
- wave 0: `electron/src/modules/logger/esm/src/` (296 lines)
- wave 0: `electron/src/modules/router/` (52 lines)
- wave 0: `release.js` (103 lines)
- wave 1: `common/modules/exif-format/` (119 lines)
- wave 1: `electron/preload/` (37 lines)
- wave 1: `electron/src/modules/logger/cjs/` (34 lines)
- wave 1: `electron/src/modules/logger/esm/` (24 lines)
- wave 1: `scripts/` (72 lines)
- wave 1: `web/util/` (280 lines)
- wave 2: `common/const/`, `electron/main/`, `electron/src/`, `electron/src/common/`, `electron/src/modules/exiftool/`, `electron/src/modules/image-tool/`, `electron/src/modules/queue/`, `electron/src/router/`, `electron/src/utils/`, `web/modules/temp-field/`, `web/modules/text-tool/`, tangled: one piece (2154 lines)
- wave 2: `web/modules/image-tool/` (125 lines)
- wave 3: `web/components/` (5 lines)
- wave 3: `web/main/components/` (5 lines)
- wave 3: `web/store/` (126 lines)

### Decisions for the user

**D1** (shape): The app is a server, entered through electron/src/router/image.ts, electron/src/router/open.ts, electron/src/router/query.ts. Port every entry point, in that shape?

> Yes: an axum front door (`app front-door`) takes the server over first

**D2** (desktop shell): This is an Electron app. Its main process is Node code that can move to Rust; its windows are web pages. Port the main-process logic and keep the web UI?

> Yes: port the main process piece by piece and keep the renderer as it is. Whether the UI later moves to Tauri (the same web UI on a Rust backend) is a separate choice, made once the logic is Rust

**D3** (keep web/components/action-item/): web/components/action-item/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D4** (keep web/components/field-select/): web/components/field-select/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D5** (keep web/components/font-dialog/): web/components/font-dialog/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D6** (keep web/components/font-select/): web/components/font-select/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D7** (keep web/components/font-setting/): web/components/font-setting/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D8** (keep web/main/): web/main/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D9** (keep web/main/components/actions/): web/main/components/actions/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D10** (keep web/main/components/footer/): web/main/components/footer/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D11** (keep web/main/components/header/): web/main/components/header/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D12** (keep web/main/components/param-dialog/): web/main/components/param-dialog/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D13** (keep web/main/components/param-setting/): web/main/components/param-setting/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D14** (keep web/main/components/static-dialog/): web/main/components/static-dialog/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D15** (keep web/main/components/temp-setting/): web/main/components/temp-setting/ stays in the source language (UI code: keep in the original language). What replaces it in the Rust app, or does it stay outside?

> Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust

**D16** (blocked web/store/): web/store/ is blocked: `svelte` has no Rust equivalent. Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D17** (dependency svelte): No crate does what svelte does (used by 1 unit; The Svelte compiler is JS only. Keep it in JS). Reimplement what the app uses, or drop the feature?

> Reimplement only the part the app uses, proved by its recorded cases

**D18** (dependency @ggchivalrous/db-ui): Which crate replaces @ggchivalrous/db-ui (used by 13 units)?

> Research it against primary sources into rust/research/@ggchivalrous-db-ui.md before porting what uses it

**D19** (dependency electron): Which crate replaces electron (used by 5 units)?

> Research it against primary sources into rust/research/electron.md before porting what uses it

**D20** (dependency @modules/logger): Which crate replaces @modules/logger (used by 3 units)?

> Research it against primary sources into rust/research/@modules-logger.md before porting what uses it

**D21** (dependency @ffmpeg-installer/ffmpeg): Which crate replaces @ffmpeg-installer/ffmpeg (used by 1 unit)?

> Research it against primary sources into rust/research/@ffmpeg-installer-ffmpeg.md before porting what uses it

**D22** (dependency @web/assets): Which crate replaces @web/assets (used by 1 unit)?

> Research it against primary sources into rust/research/@web-assets.md before porting what uses it

**D23** (dependency adm-zip): Which crate replaces adm-zip (used by 1 unit)?

> Research it against primary sources into rust/research/adm-zip.md before porting what uses it

**D24** (dependency exif-parser): Which crate replaces exif-parser (used by 1 unit)?

> Research it against primary sources into rust/research/exif-parser.md before porting what uses it

**D25** (dependency mime): Which crate replaces mime (used by 1 unit)?

> Research it against primary sources into rust/research/mime.md before porting what uses it

**D26** (dependency octokit): Which crate replaces octokit (used by 1 unit)?

> Research it against primary sources into rust/research/octokit.md before porting what uses it

**D27** (dependency tar): Which crate replaces tar (used by 1 unit)?

> Research it against primary sources into rust/research/tar.md before porting what uses it

**D28** (dependency fluent-ffmpeg): fluent-ffmpeg maps to ffmpeg-next only in part (used by 1 unit; Binds the C libraries. For pure Rust, remade-ffmpeg covers a subset of codecs (and has an ffmpeg-compatible CLI): check its codec table). Use it?

> Use ffmpeg-next, and record cases for the behavior it does not cover

**D29** (tangled units): common/const/, electron/main/, electron/src/, electron/src/common/, electron/src/modules/exiftool/, electron/src/modules/image-tool/, electron/src/modules/queue/, electron/src/router/, electron/src/utils/, web/modules/temp-field/, web/modules/text-tool/ import each other (2154 lines). Port them as one piece?

> Yes: one piece in wave 2, no glue between its parts

