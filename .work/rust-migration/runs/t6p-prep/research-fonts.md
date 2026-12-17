# 纯 Rust 字体来源与缺字回退调研(T6P 前置)

日期:2026-12-17。调研环境:macOS 27.3(darwin 27.3.0, arm64),系统语言 `AppleLanguages = (zh-Hans-CN)`(本机实测 `defaults read -g AppleLanguages`)。本报告所有"本机实测"均来自只读探针:`/tmp/t6p-font-probe/` 下的 `ttcprobe.py`(纯 stdlib struct 解析 PingFang.ttc)、`probe.swift`(CoreText 级联列表 / CTFontCreateForString / traits)、`traits.swift`、`famid.py`、`namerecords.py`,以及 crates.io registry 源码(`/Volumes/UNITEK/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`,下称 REG)与 `cargo info` 查询。判定"纯 Rust"按任务口径:依赖树中无 `*-sys`、无 `cc` 构建脚本、无 `bindgen`(直接 `#[link(name="...framework")]` 外部函数声明同样视为调用了系统框架,按非纯处理)。

---

## 1. fontdb

**版本与许可证**。最新版本 0.24.0,许可证 MIT,MSRV 1.71(cargo info 实测;源码 REG/fontdb-0.23.0 与 RazrFalcon/fontdb 仓库)。本机缓存里有 0.16.2 与 0.23.0;0.24.0 与 0.23.0 的关键差异是 PR [#92「Inline a minimal subset of ttf-parser」](https://github.com/RazrFalcon/fontdb/pull/92)(2026-07-17 合入):0.24 起 fontdb **不再依赖 ttf-parser**(已核对 tag v0.24.0 的 Cargo.toml,[dependencies] 下无 ttf-parser),改为内联子集。

**macOS 扫描目录**(REG/fontdb-0.23.0/src/lib.rs:424-451,`Database::load_system_fonts` 的 `#[cfg(target_os = "macos")]` 分支,按序):
1. `/Library/Fonts`
2. `/System/Library/Fonts`
3. `/System/Library/AssetsV2` 下所有以 `com_apple_MobileAsset_Font` **为前缀**的目录(第 430-444 行:`read_dir("/System/Library/AssetsV2")`,前缀匹配后整目录递归扫描——因此同时覆盖 Font6/Font7/Font8 等任何编号);
4. `/Network/Library/Fonts`
5. `$HOME/Library/Fonts`

**是否包含 AssetsV2:是**。支持自 fontdb 0.13.1(2023-04-23,CHANGELOG:"Improve downloadable fonts detection on macOS. @messense")引入,对应 PR [#52「Handle downloadable fonts on macOS better」](https://github.com/RazrFalcon/fontdb/pull/52)(2023-04-05 合入)。本机缓存的 0.16.2(src/lib.rs:367)与 0.23.0 都已包含。`load_fonts_dir_impl` 只挑扩展名 `ttf/ttc/otf/otc`(含大写)并递归子目录(lib.rs:373-385),AssetData 下的 `PingFang.ttc`、`*.otf`、`*.ttf` 都能被扫到。

**重要缺口**:fontdb 不扫另外两处按需字体目录(本机实测存在):
- `/System/Library/PrivateFrameworks/FontServices.framework/Versions/A/Resources/Fonts/ApplicationSupport/`(56 个字体文件,如 AlFirat.ttc、华文黑体.ttf);
- `/System/Library/PrivateFrameworks/FontServices.framework/Versions/A/Resources/Fonts/Subsets/`(176 个,如 AkayaKannada.ttf、Apple LiGothic Medium.ttf);
- 另有 `/System/Library/PrivateFrameworks/FontServices.framework/Versions/A/Resources/Reserved/PingFangUI.ttc`(PingFang 的 UI 变体)。
纯 Rust 扫描方案需要把这三处加进自己的目录清单(fontdb 可用 `load_fonts_dir` 手工补扫)。

**TTC 处理**:`load_font_source` / `load_fonts_from_file` 先用 `ttf_parser::fonts_in_collection(data)` 拿字面数,再对 `0..n` 逐个 `parse_face_info` → **每个字面各成一条 `FaceInfo`,共享同一 `Source`(文件路径/内存),`FaceInfo::index` 记录字面序号**(lib.rs:203-229、233-252)。PingFang.ttc 本机实测 24 个字面 → 会产生 24 条 FaceInfo。

**FaceInfo 字段来源**(lib.rs:1034-1055、1057-1184):
- `families: Vec<(String, Language)>`:先收集 name 表 **ID 16(Typographic Family)** 的全部 Unicode 记录(含多语言,如 PingFang SC 有 en "PingFang SC"、zh-TW "蘋方-簡"、zh-Hans "苹方-简",`is_unicode()` + MacRoman 兜底);为空则回退 **ID 1(Font Family)**;English_UnitedStates 那条挪到首位(lib.rs:1062-1079)。
- `post_script_name`:name 表 **ID 6**(lib.rs:1085-1091)。
- `style`:OS/2 `fsSelection`(经 ttf-parser `os2::Table::style()`:Italic/Oblique 位)→ 再用 `post` 表 `italicAngle`(偏移 4,非零判 Italic)补正(lib.rs:1145-1164、1167-1184)。
- `weight`:OS/2 **`usWeightClass`**(lib.rs:1161-1164)。
- `stretch`:OS/2 **`usWidthClass`**(同处)。
- `monospaced`:`post` 表偏移 12 的 `isFixedPitch`(lib.rs:1177-1178)。

**本机对 PingFang.ttc 的实测**(ttcprobe.py):24 字面 = 6 字重(Ultralight/Thin/Light/Regular/Medium/Semibold,usWeightClass 100/200/300/400/500/600)× 4 区域(HK/MO/TC/SC);全部 OTTO(CFF)且 **`fsSelection` 只有 Regular 置 0x0040,其余字重 0x0000,`macStyle` 全 0**——即这些 CJK 字体文件里没有任何 BOLD 标志位,粗体判定只能靠 `usWeightClass`(或 CoreText trait)。表清单:`BASE, CFF , GPOS, GSUB, OS/2, VORG, cidg, cmap, head, hhea, hmtx, maxp, meta, name, post, trak, vhea, vmtx`——用户列的 22 张表中 PingFang 只有 `trak`,没有 `kern/kerx/morx/mort/ankr/feat/prop/bsln/lcar`(这些 AAT 表在 Hiragino 等字体上才有;`Face::table(Tag)` 对缺失表返回 `None`,天然兼容)。

**原始表字节**:fontdb 本身不存储表字节,但提供 `Database::with_face_data(id, |data: &[u8], index: u32| ...)`(lib.rs:721-727,`Source::File` 时对文件 mmap)拿到整个字体文件的字节与字面序号;随后 `ttf_parser::Face::parse(data, index)` → `face.raw_face().table(Tag) -> Option<&[u8]>` 即可取任意一张表的原始字节。该 API 确认存在于 ttf-parser 0.25.1(REG/ttf-parser-0.25.1/src/lib.rs:891-901,`pub fn table(&self, tag: Tag) -> Option<&'a [u8]>`;`Face::raw_face()` 在 lib.rs:1377)。**版本兼容**:fontdb 0.23.x 依赖 ttf-parser "0.25"(Cargo.toml:47-48),与 yiyin 现有 `ttf-parser 0.25.1` 同版本,二者共享同一依赖、无重复;若用 fontdb 0.24+ 则 ttf-parser 被内联(私有),自己再显式依赖 ttf-parser 0.25 即可,互不冲突。ttf-parser 0.25.1 许可证 MIT OR Apache-2.0,纯 Rust(cargo info)。

**query 匹配规则**(lib.rs:661-679、1210-1342):
- 字族匹配是**精确字符串相等**:`face.families.iter().any(|family| family.0 == name)`——**区分大小写**("pingfang sc" 匹配不到 "PingFang SC"),也不匹配 PostScript 名(PostScript 名只能遍历 `faces()` 自查);families 列表里含各语言变体,所以中文家族名 "苹方-简" 也能匹配上。
- 找到候选后 `find_best_match` 按实现 CSS Fonts Level 3「font-style matching」步骤 4a→4b→4c:先 stretch(先窄后宽),再 style(italic→oblique→normal 等偏好序),最后 weight——**CSS 规则**:请求 ≤500 时先向细找再向粗找,>500 先向粗找;400..450 区间先试 500、450..500 先试 400(注释明说规范未定义、取 450 截断)。**与 CSS 的差别**:fontdb 不读 cmap、没有任何码位/语言感知,query 无法回答"这个字面盖不盖这个字";通用族(SansSerif 等)只是可配置的字符串(`set_sans_serif_family`,macOS 缺省 fantasy = Papyrus,lib.rs:184-188)。

来源:fontdb GitHub(https://github.com/RazrFalcon/fontdb)、docs.rs/fontdb、CHANGELOG.md、上述 PR 链接、本机源码行号。

---

## 2. CoreText 的缺省回退级联

**有没有资源文件:本机没有查到任何级联数据资源文件**。`/System/Library/Frameworks/CoreText.framework/Versions/A/Resources/` 只有本地化字符串(loctable、lproj、Info.plist、version.plist),无 `DefaultCTFontCascadeList*`;`/System/Library/PrivateFrameworks/FontServices.framework/Versions/A/Resources/` 只有 Fonts(见上)、Info.plist、Reserved、TypographyPanel.bundle。CoreText 框架二进制不在盘上(macOS 的系统框架在 dyld 共享缓存里,`ls` 该路径无文件),无法用 strings 直接检查;公开检索也没有找到对级联表存储格式(binary plist 或自定义格式)的逆向描述。**结论:级联数据编译进 dyld 共享缓存内的 CoreText/FontServices 代码里,公开层面只能通过 API 观察其行为,没有可解析的数据文件。**

**官方对行为的描述**(Apple 文档 JSON 端点,developer.apple.com/tutorials/data/documentation/coretext/…):
- `CTFontCopyDefaultCascadeListForLanguages(_ font:_ languagePrefList:)`(macOS 10.8+):"Retrieves an ordered list of font substitution preferences";参数 languagePrefList 是"ordered array of CFStrings of ISO language codes";返回"An ordered list of CTFontDescriptors for font fallback according to the given language preferences";讨论原文:"When the original font used for text layout and rendering does not support a certain Unicode character … the system follows this list to pick a fallback font that includes the character. **The font alternatives in the cascade list match the original font's style, weight, and width.**"
- `CTFontCreateForString(_ currentFont:_ string:_ range:)`(macOS 10.5+):返回"The best substitute font from the cascade list of the current font that can encode the specified string range";"If the current font can encode the string range, the function retains and returns the font"。
- **`CTFontCreateForStringWithLanguage(_:_:_:_:)`**(macOS 10.9+ 同样可用,比无语言版多一个 `language` 参数):"The current font itself can be returned if it covers the string provided. **If the caller does not specify the language parameter, the function uses the current system language.** The format of the language identifier should conform to UTS #35."——这句话明确了语言影响的官方语义。

**本机实测级联序**(probe.swift,`CTFontCopyDefaultCascadeListForLanguages(Helvetica, langs)`):无语言参数(取系统偏好,zh-Hans)与显式 `["zh-Hans"]` 结果相同,共 **39 个描述符**,序列:`LucidaGrande, .AppleSymbolsFB, PingFangSC, PingFangTC, PingFangTC, PingFangSC, PingFangHK, PingFangSC, PingFangMO, PingFangSC(注:CJK 桶有重复交错条目), HiraginoSans-W3, HiraginoSansGB-W3, AppleSDGothicNeo, GeezaPro, NotoNastaliqUrdu, NotoSansMyanmar, NotoSansZawgyi, Thonburi, KohinoorDevanagari, Kailasa, KohinoorBangla, KohinoorGujarati, MuktaMahee, NotoSansKannada, KhmerSangamMN, LaoSangamMN, MalayalamSangamMN, NotoSansOriya, SinhalaSangamMN, TamilSangamMN, KohinoorTelugu, NotoSansArmenian, EuphemiaUCAS, Menlo, AppleSymbols, STIXTwoMath, Galvji, KefaIII, AppleColorEmoji`。语言重排实测:
- `zh-Hant` → PingFangTC 系提到最前;
- `ja` → `HiraginoSans-W3` + `HiraginoSansGB-W3` 提到全部 PingFang 之前;
- `ko` → `AppleSDGothicNeo` 提到最前。
即:**同一个码位选简体 PingFang SC 还是日文 Hiragino,完全由这个排序决定;排序是"按语言把对应字体桶提前",不是删换列表**。基线字体的字重也影响级联:以 Menlo 为基线时 43 项、全部换成 Bold/Semibold 变体(Courier New Bold、Helvetica-Bold、PingFang-*-Semibold、HiraginoSans-W6…),与官方"cascade 匹配原字体 style/weight/width"的描述一致。以 Helvetica Neue 为基线时 41 项,列表里还出现了 Helvetica 本体。

**用户语言偏好对 CJK 的选择**:实测机器 `AppleLanguages=(zh-Hans-CN)` 时 `CTFontCreateForString(Helvetica, "ア")` 返回 **PingFangSC-Regular**(而非 Hiragino)——无语言 API 用的是系统语言,与 `CTFontCreateForStringWithLanguage` 文档句一致;若 AppleLanguages 以 ja 开头,级联重排后假名/汉字将先撞 Hiragino(级联重排实测已证)。这解释了"同一个 Unicode 码位简体/日文字形不同"的问题必须带语言输入。`.GlobalPreferences.plist` 里的 `AppleLanguages`(本机 `defaults read -g AppleLanguages` = `(zh-Hans-CN)`)就是该偏好的存储位置。

**按需字体元数据**(plutil 实测):每个资产目录 `<hex>.asset/` 含 `Info.plist` + `AssetData/<字体文件>` + `META-INF/`。PingFang 资产的 Info.plist 里 `MobileAssetProperties` 携带:全部 24 个字面的 `FontInfo4`(`PostScriptFontName`、`PostScriptFontNameAliases`、`FontFamilyName`、`FontStyleName`、`LocalizedFamilyNames` 多语言、`FontDesignLanguages`、`PlatformDelivery = [macOS-download, iOS-download, catalog]`)、`FontCompatibilityVersions=[5]`、`Prerequisite=[CJK, ja, ko, zh-Hans, zh-Hant]`(即触发下载的条件)、`PingFangCompatibility=1`、`__InstallWithOS=true`。目录级清单 `com_apple_MobileAsset_Font8.xml` 是下载目录(zip 资产、`__BaseURL`/`__RelativePath`、`FontDesignLanguages` 等)。**纯 Rust 可以不碰字体文件就从这些 plist 拿到"名字→文件→字重"的映射**。

**其他公开资料**:
- Raph Levien《Font fallback deep dive》(2019,https://raphlinus.github.io/rust/skribo/text/2019/04/04/font-fallback.html):"The best way to find fallback fonts on macOS is CTFontCopyDefaultCascadeListForLanguages";指出该 API "accepts a locale, so it will order the CJK fonts with the preferred language first";并指出码位不足以选字面,"the locale must be an input as well";浏览器在 Linux 上"hardcode the names of common CJK fonts"。
- Firefox:`gfxMacPlatformFontList` 现为 `CoreTextFontList` 子类,macOS 全局回退就是 `CTFontCreateForString(默认字体 LucidaGrande, 单字符)`(CoreTextFontList.cpp:1315-1416,回退结果若家族为 LastResort 则丢弃,并用 `HasCharacter(aCh)` 复核);另维护 `StandardFonts-macos.inc` 基础字体表(含 PingFang SC/TC/HK、Hiragino Sans、Heiti SC 等)。
- Qt:Cocoa 平台插件按家族枚举 + `availableMembersOfFontFamily` 匹配(QFontDatabase cocoa 后端);其缺字回退同样依赖 CoreText(未逐行核证,列为未查到细节)。
- Wine:1.4.1 起 macOS 上用 CoreText 枚举字体(release notes:"gdi32: On Mac OS X, find fonts using Core Text rather than FontConfig");其缺字回退走 Windows FontLink 语义的自家表(Wine bug 16325),没有使用系统级联。
- Ghostty 讨论 [#14674](https://github.com/ghostty-org/ghostty/discussions/14674):macOS CJK 回退的实践坑——只有部分区段走了 CoreText 语言感知路径,全角标点(U+FF0C)、CJK 符号(U+3000-303F)、扩展 A(U+3400-4DBF)走通用路径时会被**等宽分数**选中 BIZ UDMincho 这类 Apple 可选下载字体,并"污染"后续同会话的汉字选择;解法是把 `U+3000-303F, U+3400-4DBF, U+4E00-9FFF, U+F900-FAFF, U+FF00-FFEF` 显式映射到 PingFang SC。对自研级联的直接教训:**CJK 标点/全角区段必须显式纳入语言感知路径,且选择要全局一致,不能按首字吸附**。
- LibreOffice/Mono/Theatre.js:没有查到对 macOS 级联存储格式的专门逆向资料(LibreOffice 用自家回退表 + CoreText 渲染;Theatre.js 无相关文章,检索无结果)。

---

## 3. Chromium 112 的 macOS 缺字回退逻辑

源文件(112.0.5615.49,经 chromium.googlesource.com `?format=TEXT` 取回并解码到 /tmp/t6p-font-probe/):
`third_party/blink/renderer/platform/fonts/mac/font_cache_mac.mm`(324 行)与 `font_matcher_mac.mm`(334 行)。

**关键事实:112 的 `findFontLike` 调用传的语言是 `nil`**。SPI 声明在文件头(第 56-66 行,"Forward declare Mac SPIs. Request for public API: rdar://13803570"):

```objc
@interface NSFont (WebKitSPI)
+ (NSFont*)findFontLike:(NSFont*)font forString:(NSString*)string withRange:(NSRange)range inLanguage:(id)useNil;
+ (NSFont*)findFontLike:(NSFont*)font forCharacter:(UniChar)uc inLanguage:(id)useNil;
@end
```

`FontCache::PlatformFallbackFontForCharacter`(第 118-240 行)实测调用(第 150-154 行):`[NSFont findFontLike:ns_font forString:string withRange:NSMakeRange(0, len) inLanguage:nil]`;失败且单 UTF-16 单元时再试 `findFontLike:forCharacter:inLanguage:nil`(157-159)。也就是说 **112 上语言参数并没有从 `LayoutLocale`/`lang` 属性传进来——实际生效的语言 = 系统语言**(SPI 内部行为,与 `CTFontCreateForStringWithLanguage` 文档"未指定语言则用系统语言"一致)。用户此前实测"公开接口与它 445 组里 440 组一致、结果不依赖基准字体"与本文件的行为吻合:Chromium 也只把它当"拿一个系统替身字族"的黑盒。若需要 `lang` 属性驱动,应走 `CTFontCreateForStringWithLanguage`(等价公开 API,带 UTS#35 语言标签)。

**emoji 捷径**(123-128):`FontFallbackPriority::kEmojiEmoji` 直接取家族 "Apple Color Emoji"(常量 `kColorEmojiFontMac`,第 70 行)。

**拿到替身后的变体匹配**(163-211,注释明说"One way this does better than the original AppKit request is that it takes synthetic bold and oblique into account"):
1. `traits = traitsOfFont(基线ns_font)`,若基线是合成粗体加 `NSBoldFontMask`、合成斜体加 `NSFontItalicTrait`;`weight = weightOfFont(基线)`(AppKit 整数刻度)、`size = pointSize`;基线为 nil(自定义字体)时改用 `font_description` 的 style/`ToAppKitFontWeight(weight)`/ComputedPixelSize。
2. 若替身的 traits/weight 与期望不一致(或基线为 nil),用 `fontWithFamily:[替身 familyName] traits:weight:size:` 重取变体;
3. 复核:变体不能反而退化(trait/weight 与替身相同则弃),且 `[[best_variation coveredCharacterSet] longCharacterIsMember:character]`——**用 AppKit 字符集覆盖校验兜住"换变体后不盖这个字"的情况**(注释也承认这有取到不覆盖字体的风险)。
4. `screenFont/printerFont` 规整(213-214)。

**合成粗斜体**(222-231):`synthetic_bold = IsAppKitFontWeightBold(期望weight) && !IsAppKitFontWeightBold(替身weight) && 替身不是 Apple Color Emoji`;`synthetic_italic = 期望有 Italic trait && 替身没有`。`IsAppKitFontWeightBold` 定义在第 114-116 行:**`app_kit_font_weight >= 7`**。

**常规路径 `CreateFontPlatformData`**(262-322)+ `font_matcher_mac.mm`:
- 家族匹配 `MatchNSFontFamily`:`-apple-system` 走 `NSFont systemFontOfSize:size weight:ToFontWeight(weight)`(font_matcher_mac.mm:166-173);否则先用 `[fontManager availableMembersOfFontFamily:]`(大小写不敏感,10.15 起有的家族如 Hiragino Kaku Gothic ProN 只在这里可见,注释引 crbug.com/1000542),失败再按 **PostScript 名**遍历 `availableFonts`(194-223);家族内按 `BetterChoice` 选字面:trait 违规序(NSPoster→NSSmallCaps→NSItalic→NSCompressed→NSCondensed→NSExpanded→NSNarrow)→ **权重差最小;等距时偏向离 medium(=6)更远的**(91-101);请求粗体但实际 <7 则记 synthetic_bold(278)。
- `ToAppKitFontWeight`(font_matcher_mac.mm:312-332):CSS 100..900 → AppKit `{2,3,4,5,6,8,9,10,12}`;≤50 或 ≥950 → 5。**AppKit 字重刻度是 0..15**(本机 `weightOfFont:` 实测值为 2..10 的整数;用户记的"0 到 14"不准——AppKit 历史刻度为 0-15,且 Apple 现行 NSFontWeight 已改为 -1.0..1.0 的 CGFloat,Chromium 112 用的仍是整数 `weightOfFont:`)。CSS→AppKit→"粗体?" 的链:600→8≥7 ⇒ 粗体;500→6<7 ⇒ 非粗体;即 **Chromium 视 usWeightClass≥600 为粗体**。
- `ToFontWeight`(104-117):CSS → `NSFontWeight` 常量表(UltraLight/Thin/Light/Regular/Medium/Semibold/Bold/Heavy/Black),仅用于系统字体。

**照着实现的伪代码**(纯 Rust 语义):

```
struct FallbackRequest { text: &str, base_family: Option<FamilyId>, weight: u16, style, size, lang: Option<LangId> }

fn fallback_for_char(ch: char, req) -> FaceHandle:
    if is_emoji_presentation(ch): return face_of_family("Apple Color Emoji", req)   # Chromium 捷径
    fam = system_pick_family(ch, lang = req.lang.or(user_primary_language))          # 纯 Rust:查自建级联表(§9 路线)
    cand = best_face_in_family(fam, req.weight, req.style)                            # CSS 4a-4c 或 AppKit BetterChoice
    if !covers(cand, ch):                                                             # Chromium 的 coveredCharacterSet 复核
        cand = best_face_in_family(fam, 400, Normal)                                  # 退回常规体再试
    if cand.weight >= 600 && cand.weight_actual < 600: synthetic_bold = true          # AppKit ≥7 ≙ CSS ≥600
    if req.style.italic && cand.style != Italic:      synthetic_italic = true
    return cand
```

与 Chromium 的对应关系:`system_pick_family` ≙ `findFontLike`(黑盒,无语言传参);`best_face_in_family` ≙ `fontWithFamily:traits:weight:size:` 的 `BetterChoice`;`covers` ≙ `coveredCharacterSet longCharacterIsMember`;合成粗斜条件逐字对应。

---

## 4. 现成纯 Rust 缺字回退实现逐个核实

| 库 | 版本/许可证 | 是否纯 Rust(macOS) | 回退机制与语言感知 |
|---|---|---|---|
| **fontdb** | 0.24.0(0.23.0 亦可用),MIT | 是(log/memmap2/slotmap/tinyvec/ttf-parser,无 -sys/cc/bindgen) | **没有回退机制**(README 非目标一节明说 "A font fallback mechanism… it doesn't implement one");只有 `query` 的 CSS 家族/权重匹配(§1),无 cmap 覆盖、无语言。可当存储+匹配层。 |
| **swash** | 0.2.11(cargo info;本机缓存 0.2.10),Apache-2.0 OR MIT | 是(skrifa/zeno 系) | **`swash::fallback` 不存在**:逐个检查 v0.1.0-0.1.19 与 v0.2.x 的 `src/lib.rs`,`pub mod fallback` 均为 0 命中,源码树无 fallback 模块;README:80 只说它"可以被上层用来做 sophisticated font fallback"。swash 是整形/缩放/渲染库,不提供回退。 |
| **cosmic-text** | 0.19.0,MIT OR Apache-2.0,依赖 fontdb 0.23 + rustybuzz + swash | 是 | **有完整回退**:`FontFallbackIter`(src/font/fallback/mod.rs:289-486)按序:请求的 default family → 按 script+locale 的 `script_fallback` → `common_fallback` → 任意非 `forbidden_fallback` 字体。macOS 平台表(src/font/fallback/macos.rs):common = `.SF NS, Menlo, Apple Color Emoji, Geneva, Arial Unicode MS`;forbidden = `.LastResort`;**Han 按语言**:ja→`Hiragino Sans`、ko→`Apple SD Gothic Neo`、zh-HK→`PingFang HK`、zh-TW→`PingFang TC`、其余 zh→`PingFang SC`(`han_unification`,第 45-58 行;Han/Hiragana/Katakana/Hangul 都走它)。locale 来自 `sys-locale` crate(Cargo.toml:187;mac 实现直接 `#[link(name="CoreFoundation")]` 调 `CFLocaleCopyPreferredLanguages`,见 §5——想全纯可换成 plist 直读)。覆盖检查靠整形后检测缺字形(shape.rs `shape_fallback`),迭代器本身除等宽路径外不查 cmap。**语言感知粒度 = script+locale 串,与 AppleLanguages 的 CJK 重排语义同构,可直接借鉴。** |
| **fontique**(parley/Linebender) | 0.14.0,Apache-2.0 OR MIT | **否**:fontique/Cargo.toml `target.'cfg(target_vendor = "apple")'` 依赖 `objc2-core-text`(features CTFont/CTFontDescriptor/CTFontCollection)+ objc2-foundation/core-foundation | macOS 后端 `backend/coretext.rs`:`CTFontCollection::from_available_fonts` 枚举 + 自带目录扫描兜底(还注明 SFNS.ttf 被 CTFontCollection 藏起来,第 130 行);回退 `fallback(key)` 用 `create_fallback_font_for_text(script.sample(), locale)`(第 68-74 行)——**即用脚本样本字符串让 CoreText 反查字体**,系统级联语义。对"能否替代三件事"没有一项可用的纯实现,但其 `fallback.rs` 的 `FallbackMap`(script+locale → 家族表)数据模型与 `scan.rs` 的扫描管线值得抄。 |
| **font-kit** | 0.14.3,MIT OR Apache-2.0 | **否**:macOS 源 `src/sources/core_text.rs:55` 用 `core_text::font_collection::create_for_all_families()`(CoreText 枚举),loader 也是 CoreText | 只做枚举/匹配,无缺字回退。不适合本项目。 |
| **familyfalls** | **不存在**:cargo info 报 `could not find 'familyfalls' in registry` | — | 没查到;检索建议的最接近物是 fschutt/rust-fontconfig(纯 Rust fontconfig 数据/回退配置,面向 Linux 语义,macOS 无 fontconfig,不适用)。 |
| **plist** | 1.10.5,MIT | 是 | 见 §5。 |
| **sys-locale** | 0.3.2,Apache-2.0 | **否**(macOS 侧):src/apple.rs `#[link(name = "CoreFoundation", kind = "framework")]` 直调 `CFLocaleCopyPreferredLanguages` | 只能当参考;语言偏好要纯 Rust 读取请看 §5。 |

**语言覆盖问题小结**:现成纯 Rust 方案里,唯一内建"同一码位简/日字形不同要按语言选"的是 **cosmic-text 的平台回退表 + locale 串**(且它就是给 macOS 硬编码的 Apple 字体名);fontique 的数据模型相同但 macOS 实现走 CoreText;没有一个现成 crate 复刻了 Apple 的完整 39 项级联序。

---

## 5. 纯 Rust 读 plist 与用户语言偏好

- **plist crate**(1.10.5,MIT,crates.io;docs.rs/plist):支持 **binary plist(bplist00)与 XML 两种编码的自动识别读取**——`plist::Value::from_file(path)` / `plist::from_bytes::<Value>(bytes)`,序列化有 `to_writer_binary` 等;`Value`/`Dictionary`/`Data`/`Date`/`Integer` 类型齐全,serde 是可选 feature,纯 Rust(无 -sys)。
- **AppleLanguages 位置**:`~/Library/Preferences/.GlobalPreferences.plist`(本机 `defaults read -g AppleLanguages` = `(zh-Hans-CN)`,该文件是二进制 plist)。纯 Rust 读法:`plist::Value::from_file(homedir()/Library/Preferences/.GlobalPreferences.plist)` → 取 `AppleLanguages` 数组按序转 String。**这就是"不经过 CoreFoundation 读首选语言顺序"的做法**;CFLocaleCopyPreferredLanguages(sys-locale 的做法)本质也是读同一偏好。
- 注意点(如实标注,属行为差异风险):CFPreferences 有缓存、ByHost 变体(`~/Library/Preferences/ByHost/`)与企业托管覆盖(managed preferences)语义;普通桌面场景直读全局 plist 与系统行为一致,沙箱应用读自己的容器另说。euid 无需特殊权限。

---

## 6. 字重三套刻度对照

**kCTFontWeightTrait ↔ usWeightClass**(Firefox `CoreTextWeightToCSSWeight`,CoreTextFontList.cpp:770-800,注释自述"the table here is empirically determined by looking at what Core Text returns for the various system fonts";与本机 traits.swift 实测完全吻合):

| usWeightClass(CSS) | kCTFontWeightTrait | 本机实测佐证 |
|---|---|---|
| 100 Ultralight | −0.8 | PingFangSC-Ultralight = −0.8 |
| 200 Thin | −0.6 | PingFangSC-Thin = −0.6 |
| 300 Light | −0.4 | PingFangSC-Light = −0.4 |
| 400 Regular | 0.0 | PingFangSC-Regular / Helvetica = 0 |
| 500 Medium | 0.23 | PingFangSC-Medium = 0.23 |
| 600 Semibold | 0.3 | PingFangSC-Semibold = 0.3 |
| 700 Bold | 0.4 | Helvetica-Bold、HiraginoSans-W6 = 0.4 |
| 800 Heavy | 0.56 | AvenirNext-Heavy = 0.56 |
| 900 Black | 0.62 | Firefox 注释:"Core Text seems to return 0.62 for faces with both usWeightClass=800 and 900" |
| (越界) | −1.0 ↔ 1、1.0 ↔ 1000 | Firefox 表首尾 |

反向(已知 trait 求 CSS 权重)即该表查最近档;纯 Rust 直接内置这张表即可,**没有公开的连续公式**(Apple 未文档化分段映射;Skia 的 `trait*300+400` 是近似,不采信)。

**kCTFontBoldTrait(symbolic trait bit 1)置位阈值**:本机实测 PingFangSC-Semibold(trait 0.3)与 Helvetica-Bold(0.4)`symbolic=0x80000002` 已置位,Medium(0.23)未置位 ⇒ 阈值落在 (0.23, 0.3],即 **usWeightClass ≥ 600 置 BOLD 位,500 不置**。注意 PingFang 的 OS/2 `fsSelection`/`head.macStyle` 均无 BOLD 位(§1 实测),所以判定必须走权重而非标志位。

**AppKit 整数刻度(weightOfFont:,0..15)与 usWeightClass**:
- Chromium 112 请求侧映射(`ToAppKitFontWeight`):100→2、200→3、300→4、400→5、500→6、600→8、700→9、800→10、900→12(700 起 ≥7);粗体阈值 ≥7 ⇒ **CSS ≥600 判粗体**。
- 本机字体侧实测(`NSFontManager.weight(of:)`):PingFang Ultralight=2、Thin=3、Light=3(与 Thin 同档!)、Regular=5、Medium=6、Semibold=8;Helvetica=5、Helvetica-Bold=9、Helvetica-Light=3;AvenirNext Medium=6、DemiBold=8、Bold=9、Heavy=10;HiraginoSans-W3=4、W6=8;TimesNewRomanPS-BoldMT=9。可见 AppKit 刻度是 Apple 为每个字体登记的属性,与 Chromium 的请求映射大体吻合但不逐档相等(如 Light 档 3 vs 表 4)。自研时建议:**只用 usWeightClass 单一刻度做匹配与粗体判定(≥600)**,AppKit 刻度仅用于对照验证。

---

## 7. Apple 按需字体(PingFang 一类)

- **稳定位置**:`/System/Library/AssetsV2/com_apple_MobileAsset_Font<N>/<hex40>.asset/AssetData/<FontName>.ttc`。本机:Font8 目录 57 个 .asset,`PingFang.ttc` 在 `com_apple_MobileAsset_Font8/86ba2c91f017a3749571a82f2c6d890ac7ffb2fb.asset/AssetData/PingFang.ttc`,78,222,888 字节,`file` 识别 "OpenType font collection data, 2.0, 24 fonts"。
- **编号随系统变**:luaotfload issue [#208](https://github.com/latex3/luaotfload/issues/208) 实录 Big Sur = Font6、Monterey = Font7、当前(macOS 27) = Font8;`<hex>.asset` 随机段在删除重装后会变;编号前缀匹配(如 fontdb 的做法)是正确姿势。fontdb 0.13.1+ 已经覆盖这些目录(§1)。
- **fontdb 之外的缺口**:FontServices 的 `ApplicationSupport`(56)与 `Subsets`(176)两目录(§1),是老式/子集按需字体的落点,自研扫描必须补上;另有 `Reserved/PingFangUI.ttc`。
- **直接读文件的已知坑**:
  1. 权限:文件属主 `_nsurlsessiond:wheel`、mode 644,普通进程可读(本机 python/探针直接读成功);
  2. 格式:TTC v2.0、24 字面、OTTO(CFF,CID-keyed,`cidg` 私有表)——ttf-parser 可解析其 name/OS2/cmap 等(本机 ttcprobe.py 全量成功);字形数据在 `CFF `,`glyf/loca` 不存在;
  3. 字面数 24(6 字重 × 4 区域),PostScript 名与 Info.plist 的 `PostScriptFontName` 一一对应,并有 `PostScriptFontNameAliases`(如 `PingFang-SC-Regular`);
  4. 按名激活陷阱:走 `CTFontCreateWithName(PS名)` 会触发 fontd 激活(用户实测 ~2 秒);**纯 Rust 直接 mmap/读取文件完全不经过 fontd,无此延迟**;
  5. 稳定性:hash 目录名与 Font<N> 编号都可能在系统更新/重装后变化——每次启动扫描而非缓存绝对路径,`Info.plist`/`AssetData` 结构两层遍历即可;`PlatformDelivery` 含 "catalog" 表示该资产也进字体目录索引。
- **没查到**:Apple 对 `com_apple_MobileAsset_Font*` 加载机制的公开文档(无官方说明;只有上述社区实录)。

---

## 8. 对比表

| 方案 | 机制 | 纯 Rust(macOS)? | 许可证 | 能替代三件事里的哪几件 |
|---|---|---|---|---|
| fontdb 0.23/0.24 | 扫目录(含 AssetsV2)+ TTC 逐字面 + name/OS2/post 元数据 + CSS 匹配 | 是 | MIT | ①按名/字重找字面 + 字面元数据(②原始表字节经 `with_face_data`+ttf-parser 达成;③回退没有) |
| ttf-parser 0.25.1 | 字体解析(原表字节、cmap、name) | 是 | MIT OR Apache-2.0 | ②全部(任意表原始字节);为 ①/③ 提供 cmap 覆盖 |
| 自研目录扫描(fontdb + 手工补 FontServices 3 目录) | 同上 + 补漏 | 是 | 自有 | ①②;③ 的一部分(候选集) |
| swash 0.2.x | 整形/缩放/渲染(无 fallback 模块) | 是 | Apache-2.0 OR MIT | 均不能(yiyin 已用 rustybuzz 整形,非必需) |
| cosmic-text 0.19 | 排版栈,内建回退迭代器 + macOS 硬编码表 | 是 | MIT OR Apache-2.0 | ③ 的简化版(语言感知 Han 表 + common 列表),不带 Apple 39 项完整序 |
| fontique 0.14 | 枚举+回退(数据模型好) | 否(objc2-core-text) | Apache-2.0 OR MIT | 均不能直接用;可抄 `FallbackMap`/scan 管线 |
| font-kit 0.14.3 | CoreText 枚举 | 否(core-text crate) | MIT OR Apache-2.0 | 均不能 |
| plist 1.10.5 | plist 读写(bin+XML) | 是 | MIT | 辅助:AppleLanguages、AssetsV2 元数据 |
| sys-locale 0.3.2 | CFLocale 直调 | 否(CoreFoundation 直链) | Apache-2.0 | 辅助(换 plist 直读即纯) |
| familyfalls | 不存在 | — | — | — |
| Rust + CoreText(现状) | objc2-core-text | 否(待移除) | — | 现状三件事全包,是要被替换的对象 |

---

## 9. 可行路线评估:「纯 Rust 字体来源 + 缺字回退」

### 路线 A(推荐):fontdb(+补扫)+ ttf-parser 覆盖索引 + 自建「macOS 级联表」逐字回退

**构成**:
1. **字体来源**:fontdb `load_system_fonts()` 扫五处(含 AssetsV2 前缀通配),再用 `load_fonts_dir` 手工补扫 FontServices 的 `ApplicationSupport/`、`Subsets/`、`Reserved/` 三处(§1 实测缺口)。PingFang.ttc 24 字面自动各成 FaceInfo;按 PostScript 名/家族名查字面用 `faces()` 遍历自建索引(fontdb 的 `query` 是大小写敏感精确匹配且不认 PS 名,自己建 `ps_name → ID`、`family → [ID]` 哈希更稳)。
2. **原始表**:ttf-parser 0.25.1 `Face::raw_face().table(Tag)` 取 22 张表的原始字节(`with_face_data` 提供文件字节;与 fontdb 0.23 共享同一 ttf-parser 版本)。缺失表(如 PingFang 的 kern/morx)返回 `None`,按需容错。
3. **覆盖索引**:启动后台一次性对每条 FaceInfo 读 `cmap`,建 `码位 → [ID]`(或按 script 分桶的 Bloom/位图),供回退判定"谁盖这个字"。78 MB 的 PingFang cmap 在 24 字面上重复扫描可控(按需惰性,只对回退候选做)。
4. **级联表(回退的核心)**:静态内置一份「macOS 默认级联」近似数据——直接以本机探针导出的 39 项序列为基础,套 cosmic-text 的三段模型:`script_fallback(script, locale)`(Han = `han_unification`:ja→Hiragino Sans、ko→Apple SD Gothic Neo、zh-TW/HK→PingFang TC/HK、默认→PingFang SC;阿拉伯→Geeza Pro;天城文→Kohinoor Devanagari 等,与探针序列一致)+ `common_fallback`(LucidaGrande → .AppleSymbolsFB → Menlo → Apple Symbols → STIX Two Math → Apple Color Emoji → LastResort 兜底)+ CJK 标点/全角/扩展 A 区段显式并入 Han 路径(Ghostty #14674 教训)。语言输入:plist 直读 `AppleLanguages`(§5),取首个 BCP-47;`lang` 属性可覆盖。
5. **字面匹配**:在级联命中的家族内用 CSS 权重算法(fontdb `find_best_match` 同款,§1)选变体;`usWeightClass ≥ 600` 判粗体、不够 600 时记合成粗体(≙Chromium AppKit ≥7);斜体同理。emoji 直接特判 "Apple Color Emoji"(Chromium 同款捷径)。
6. **激活与性能**:全程不触 fontd,消灭 2 秒激活等待;78 MB TTC 只 mmap 读表,内存可控。

**依据**:三件事分别有实证——①② 由 fontdb/ttf-parser 源码与本机 PingFang 实测支撑;③ 的语言语义有官方文档(级联"按语言排序"、`CTFontCreateForStringWithLanguage` "未指定语言用系统语言")+ 本机级联重排实测 + cosmic-text 已用同一模型上线的先例;字重三表均有 Firefox 源码注释与本机双探针交叉验证。

**风险**:(a)自建级联是**近似**:Apple 级联里 CJK 桶的重复交错条目、未下载字体的占位行为、`.AppleSymbolsFB` 等隐藏字体的内部语义没有完全逆向,长尾 script(如 Myanmar Zawgyi、Urdu Nastaliq)的排序可能差一位;(b)macOS 大版本升级可能改 Font<N> 编号、增删级联字体(Galvji/KefaIII 就是新加入的),表会漂移;(c)极少数字体家族名含本地化别名,精确匹配要同时索引 name ID1/16/21 与 PS 别名(AssetsV2 的 `PostScriptFontNameAliases` 提供了别名表)。

**验证方法(关键)**:写一个对照 harness(仿 /tmp/t6p-font-probe/probe.swift):
- 语料:按 script 分桶的字符集——CJK 统一表意(含简繁异体字对如 中/漢/转/国)、假名、谚文、CJK 标点(，。「」・〜)、全角形式、扩展 A、阿拉伯、天城文、泰文、藏文、缅文、数学符号、emoji;
- 基准:同一语料跑 `CTFontCreateForString` / `CTFontCreateForStringWithLanguage(× {zh-Hans, zh-Hant, ja, ko, en})`,记录家族/PS 名;同语料跑自研级联;
- 指标:家族级一致率。用户已有锚点:无语言公开接口 vs SPI = 440/445;目标首版 ≥95%(zh-Hans 系统语言场景),语言矩阵分桶报偏差,不一致项人工归类(级联序 vs 字面变体 vs 权重)后迭代表数据;
- 回归:每次 macOS 升级后重跑探针 diff 级联序,增量更新内置表;`AppleLanguages` 改成 ja/ko 各跑一轮。

### 路线 B(备选/混合):本机导出级联 → 代码生成静态表

用 `CTFontCopyDefaultCascadeListForLanguages` 在开发机上对 {无语言, zh-Hans, zh-Hant, ja, ko, …} 各导出一次完整序列,写代码生成器固化成 Rust 常量表(带语言重排函数)。比路线 A 手抄更忠实,开发期一次 CoreText 依赖(构建工具,不进产品)。**风险**:表是快照,绑定某台机器/某个 macOS 版本,跨版本漂移需重新导出;未下载字体的描述符行为(是否仍然列出)需在干净机器上复核。建议作为路线 A 的**表生成器**使用,两者合并:生成器产表 + cosmic-text 式的三段运行时模型 + `usWeightClass` 匹配。

**不推荐**:cosmic-text 整栈替换(会连排版一起换,超出本任务范围且其级联仍是简化表);fontique/font-kit(非纯);继续 objc2-core-text(与硬性原则冲突)。

---

## 10. 没查到 / 待验证清单

1. CoreText 级联数据的存储格式与生成规则:盘上无资源文件,框架在 dyld 共享缓存,公开无逆向资料——没查到。
2. Theatre.js 关于字体回退的文章:没查到。
3. LibreOffice / Mono 对 macOS 级联的具体复刻:没查到专门实现。
4. Qt Cocoa 缺字回退的逐行实现(qcocoafontdatabase.mm 抓取未成功):未核证,只有家族枚举行为的间接证据。
5. 未安装 PingFang 的干净机器上,级联列表是否仍列出其描述符(影响"缺字体时回退到哪里"):待验证。
6. `kCTFontWeightTrait` 的连续公式(非分段表):Apple 未公开,没查到;分段表已由 Firefox 注释 + 本机实测双源确认。
7. Chromium 112 之前版本是否曾向 `findFontLike` 传过真实语言(main 分支抓取失败,未核证):112 实测为 `nil`。
