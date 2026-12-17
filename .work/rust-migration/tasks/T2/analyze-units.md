# Rust migration plan: yiyin (TypeScript/JavaScript)

2 packages, 75 source files (5919 lines), 0 test files, 16 UI files, grouped into 42 units.

| Ready | Caution | Blocked | Keep in source language |
| ---: | ---: | ---: | ---: |
| 11 | 16 | 2 | 13 |

## Start here

Best first ports: safe to port (readiness) and worth porting (loops and string work, tests, size).

| # | Unit | Lines | Priority | Readiness | Tests | Bridge | Main risks |
| ---: | --- | ---: | ---: | ---: | ---: | --- | --- |
| 1 | `electron/src/` | 250 | 46 | 70 | 0 | napi-rs | Dynamic typing (2); JSON round-trips (5) |
| 2 | `electron/src/modules/exiftool/` | 215 | 45 | 70 | 0 | napi-rs | Regex features the `regex` crate lacks (1); Date parsing (1); Insertion-ordered maps and object keys (1) |
| 3 | `common/utils/` | 164 | 44 | 49 | 0 | napi-rs | String offsets and slicing (2); Dynamic typing (18); Callback-shaped APIs (8) |
| 4 | `web/util/` | 288 | 41 | 49 | 0 | napi-rs | String offsets and slicing (8); Async and promises (8); Dynamic typing (5) |
| 5 | `electron/src/utils/` | 117 | 35 | 45 | 0 | napi-rs | Date parsing (9); String offsets and slicing (4); Regexes built at runtime (1) |
| 6 | `electron/src/modules/logger/esm/src/` | 296 | 31 | 38 | 0 | napi-rs | Date parsing (9); String offsets and slicing (4); Regex features the `regex` crate lacks (1) |
| 7 | `electron/src/modules/logger/cjs/src/` | 324 | 27 | 32 | 0 | napi-rs | Date parsing (9); String offsets and slicing (4); Regex features the `regex` crate lacks (1) |

### `electron/src/`

250 lines in 3 files, wave 2, priority 46, readiness 70, bridge **napi-rs**.

- 1 npm dependency not in the crate table: check it by hand.
- Import cycle with web/modules/temp-field/, web/modules/text-tool/, electron/src/modules/queue/, scripts/legacy-batch/, electron/src/utils/, electron/src/modules/exiftool/, electron/src/router/, electron/main/, electron/src/common/, electron/src/modules/image-tool/, common/const/: port them together.
- Imports `common/const/`, `common/utils/`, `electron/src/modules/image-tool/`, `electron/src/utils/`: port them first, or port them together.
- No tests found: write characterization tests against the original code first.
- Dynamic typing x2: `electron/src/interface.ts:47`, `electron/src/interface.ts:49`
- JSON round-trips x5: `electron/src/config.ts:92`, `electron/src/config.ts:114`, `electron/src/config.ts:178`

### `electron/src/modules/exiftool/`

215 lines in 2 files, wave 2, priority 45, readiness 70, bridge **napi-rs**.

- 2 npm dependencies not in the crate table: check them by hand.
- Import cycle with web/modules/temp-field/, web/modules/text-tool/, electron/src/modules/queue/, scripts/legacy-batch/, electron/src/utils/, electron/src/router/, electron/main/, electron/src/common/, electron/src/modules/image-tool/, electron/src/, common/const/: port them together.
- Imports `electron/src/`, `electron/src/utils/`: port them first, or port them together.
- No tests found: write characterization tests against the original code first.
- Regex features the `regex` crate lacks x1: `electron/src/modules/exiftool/index.ts:74`
- Date parsing x1: `electron/src/modules/exiftool/index.ts:121`
- Insertion-ordered maps and object keys x1: `electron/src/modules/exiftool/index.ts:57`
- Number semantics x1: `electron/src/modules/exiftool/index.ts:195`

### `common/utils/`

164 lines in 6 files, wave 0, priority 44, readiness 49, bridge **napi-rs**.

- normalize: `origin` is decoded inside (JSON.parse(JSON.stringify(origin || {})), common/utils/object.ts:5): generated strings may miss cases that depend on the decoded content. Record real payloads with `--inputs`.
- cpObj: `obj` is decoded inside (JSON.parse(JSON.stringify(obj)), common/utils/object.ts:36): generated strings may miss cases that depend on the decoded content. Record real payloads with `--inputs`.
- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Status caution: listed under start here only because fewer than three units are ready. Read its risks before you pick it.
- String offsets and slicing x2: `common/utils/temp.ts:13`, `common/utils/temp.ts:37`
- Dynamic typing x18: `common/utils/base.ts:1`, `common/utils/base.ts:5`, `common/utils/base.ts:13`
- Callback-shaped APIs x8: `common/utils/base.ts:1`, `common/utils/base.ts:13`, `common/utils/base.ts:22`
- Async and promises x4: `common/utils/base.ts:25`, `common/utils/base.ts:34`, `common/utils/base.ts:39`
- Insertion-ordered maps and object keys x2: `common/utils/object.ts:7`, `common/utils/object.ts:9`
- JSON round-trips x4: `common/utils/object.ts:5`, `common/utils/object.ts:36`
- Exceptions x1: `common/utils/base.ts:2`
- Number semantics x1: `common/utils/calc.ts:4`

### `web/util/`

288 lines in 3 files, wave 1, priority 41, readiness 49, bridge **napi-rs**.

- Imports `common/utils/`: port it first, or port them together.
- No tests found: write characterization tests against the original code first.
- Status caution: listed under start here only because fewer than three units are ready. Read its risks before you pick it.
- String offsets and slicing x8: `web/util/md5.ts:12`, `web/util/md5.ts:20`, `web/util/md5.ts:21`
- Async and promises x8: `web/util/util.ts:56`, `web/util/util.ts:64`, `web/util/util.ts:102`
- Dynamic typing x5: `web/util/util.ts:96`, `web/util/util.ts:99`, `web/util/util.ts:103`
- Callback-shaped APIs x2: `web/util/model-map.ts:3`, `web/util/util.ts:143`
- Number semantics x34: `web/util/md5.ts:3`, `web/util/md5.ts:4`, `web/util/md5.ts:10`

### `electron/src/utils/`

117 lines in 4 files, wave 2, priority 35, readiness 45, bridge **napi-rs**.

- Import cycle with web/modules/temp-field/, web/modules/text-tool/, electron/src/modules/queue/, scripts/legacy-batch/, electron/src/modules/exiftool/, electron/src/router/, electron/main/, electron/src/common/, electron/src/modules/image-tool/, electron/src/, common/const/: port them together.
- Imports `common/utils/`, `electron/src/`: port them first, or port them together.
- No tests found: write characterization tests against the original code first.
- Status caution: listed under start here only because fewer than three units are ready. Read its risks before you pick it.
- Date parsing x9: `electron/src/utils/date.ts:9`, `electron/src/utils/date.ts:15`, `electron/src/utils/date.ts:16`
- String offsets and slicing x4: `electron/src/utils/date.ts:25`, `electron/src/utils/date.ts:28`, `electron/src/utils/date.ts:33`
- Regexes built at runtime x1: `electron/src/utils/date.ts:33`
- Intl and locale-aware strings x1: `electron/src/utils/date.ts:11`
- Insertion-ordered maps and object keys x2: `electron/src/utils/common.ts:38`, `electron/src/utils/date.ts:31`
- Async and promises x2: `electron/src/utils/common.ts:65`, `electron/src/utils/common.ts:71`
- Dynamic typing x1: `electron/src/utils/md5.ts:3`
- Clock and random numbers x1: `electron/src/utils/date.ts:8`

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
| 1 | `electron/preload/` | ready | 43 | 85 | napi-rs | Dynamic typing (6); Insertion-ordered maps and object keys (1) |
| 1 | `scripts/` | ready | 72 | 82 | napi-rs | String offsets and slicing (1); Async and promises (3) |
| 1 | `common/modules/exif-format/` | caution | 119 | 81 | napi-rs | String offsets and slicing (1); Dynamic typing (5) |
| 1 | `web/util/` | caution | 288 | 49 | napi-rs | String offsets and slicing (8); Async and promises (8) |
| 2 | `electron/src/common/` | ready | 16 | 94 | napi-rs | - |
| 2 | `common/const/` | caution | 157 | 89 | napi-rs | - |
| 2 | `web/modules/image-tool/` | caution | 152 | 87 | napi-rs | Async and promises (3); Dynamic typing (2) |
| 2 | `web/modules/temp-field/` | caution | 81 | 84 | napi-rs | Async and promises (4); Dynamic typing (2) |
| 2 | `electron/src/modules/queue/` | caution | 102 | 78 | napi-rs | Async and promises (10); Dynamic typing (2) |
| 2 | `web/modules/text-tool/` | caution | 330 | 75 | napi-rs | Dynamic typing (4); Async and promises (4) |
| 2 | `electron/src/router/` | ready | 164 | 71 | napi-rs | Async and promises (23); Dynamic typing (5) |
| 2 | `electron/src/` | ready | 250 | 70 | napi-rs | Dynamic typing (2); JSON round-trips (5) |
| 2 | `electron/src/modules/exiftool/` | ready | 215 | 70 | napi-rs | Regex features the `regex` crate lacks (1); Date parsing (1) |
| 2 | `electron/main/` | caution | 239 | 67 | napi-rs | Date parsing (1); Async and promises (22) |
| 2 | `electron/src/modules/image-tool/` | caution | 605 | 45 | napi-rs | Async and promises (35); Dynamic typing (1) |
| 2 | `electron/src/utils/` | caution | 117 | 45 | napi-rs | Date parsing (9); String offsets and slicing (4) |
| 2 | `scripts/legacy-batch/` | blocked | 705 | 24 | napi-rs | String offsets and slicing (1); Dynamic code (eval, code built at runtime, computed import) (1) |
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
| 3 | `web/main/` | keep | 173 | 65 | keep | Async and promises (17); Dynamic typing (3) |
| 3 | `web/main/components/actions/` | keep | 313 | 60 | keep | Regex features the `regex` crate lacks (1); State outside the arguments (globals, environment) (26) |
| 3 | `web/store/` | blocked | 131 | 49 | napi-rs | Async and promises (11); State outside the arguments (globals, environment) (4) |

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
| `electron` | 6 | ? | unknown |  |
| `@modules/logger` | 3 | ? | unknown |  |
| `@ffmpeg-installer/ffmpeg` | 1 | ? | unknown |  |
| `@ggchivalrous/db-ui` | 1 | ? | unknown |  |
| `adm-zip` | 1 | ? | unknown |  |
| `exif-parser` | 1 | ? | unknown |  |
| `mime` | 1 | ? | unknown |  |
| `octokit` | 1 | ? | unknown |  |
| `tar` | 1 | ? | unknown |  |
| `fluent-ffmpeg` | 1 | ffmpeg-next | partial | Binds the C libraries. For pure Rust, remade-ffmpeg covers a subset of codecs (and has an ffmpeg-compatible CLI): check its codec table. |
| `sharp` | 2 | image | good |  |
| `axios` | 1 | reqwest | good |  |

## Blocked

- `scripts/legacy-batch/`: Uses dynamic code (eval, code built at runtime or computed imports).
- `web/store/`: `svelte` has no Rust equivalent.

## Risk guide

- **String offsets and slicing** (High): Rust slices strings at UTF-8 byte offsets that fall on character boundaries. Convert offsets from the source's indexing units as needed and test with non-ASCII text.
- **Regex features the `regex` crate lacks** (High): Lookaround, backreferences and the `y` flag are not in the `regex` crate. Use `fancy-regex` for those patterns, or rewrite them, and test them on non-ASCII text: `\w`, `\b` and case-insensitive matching differ between engines even where a pattern compiles. JS `/i` without `u` never matches a non-ASCII letter to an ASCII one, Rust `(?i)` does (`ſ` matches `s`, the Kelvin sign `K` matches `k`): write `(?i-u)` or compare with `eq_ignore_ascii_case`.
- **Regexes built at runtime** (High): Patterns come from data or config, in the original language's regex syntax. Rust regex syntax differs, so user-visible behavior can change. Pin it with tests on real patterns.
- **Dynamic code (eval, code built at runtime, computed import)** (High): eval, code built and run at runtime, and computed imports have no Rust equivalent. Keep this part in the original language or replace it with an explicit registry.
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
- **URL and encoding APIs** (Medium): `new URL` and `URLSearchParams` follow the WHATWG URL standard: the `url` crate does too (`host` with a default port dropped, IDNA to Punycode, `query_pairs` for `searchParams`). `atob` validates its input before decoding, `TextDecoder` replaces bad UTF-8 and drops a leading BOM, `btoa` takes Latin-1: port each exactly, and record malformed inputs.
- **State outside the arguments (globals, environment)** (Medium): A function that reads or changes a module, package or global variable, or reads the environment, does not depend on its arguments alone: a port owns a second copy of the variable (other code of the source module no longer sees its changes) and a recording holds this machine's value. `bridge` keeps such an export in the source language; port it together with the state, or pass the state in as a parameter.
