//! CSS font 字符串解析、字面选择与缺字回退。

use std::sync::Arc;

use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_script::{Script, UnicodeScript};

use super::book::{Face, FontBook, WeightRequest};
use crate::text::shape;

/// 重设一个字形前进宽度用的有效字号（像素）。
///
/// 有效字号 = `floor(float32(字号) × 100f32) / 100f32`，每一步都在 float32 里完成。
#[expect(
    clippy::cast_possible_truncation,
    reason = "按 Blink 的做法先把解析出的 f64 字号转成 f32 再取有效字号"
)]
pub(crate) fn effective_size(text: &str) -> f32 {
    let raw = text.parse::<f64>().unwrap_or(0.0) as f32;
    let scaled = (raw * 100.0_f32).floor();
    scaled / 100.0_f32
}

/// 解析后的 CSS font 字符串。
#[derive(Debug, Clone, PartialEq)]
pub struct CssFont {
    /// 是否带 `bold ` 前缀。
    pub bold: bool,
    /// 是否带 `italic ` 前缀。
    pub italic: bool,
    /// 有效字号（像素，已按 float32 规则向零截到两位小数）。
    pub size: f32,
    /// 字体族列表，按出现顺序保留；未知族名由后续选择阶段跳过。
    pub families: Vec<String>,
}

fn split_size(rest: &str) -> Option<(&str, &str)> {
    let bytes = rest.as_bytes();
    let mut cursor = 0usize;
    while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor += 1;
    }
    if cursor == 0 {
        return None;
    }
    if bytes.get(cursor) == Some(&b'.') {
        cursor += 1;
        let digits_start = cursor;
        while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
            cursor += 1;
        }
        if cursor == digits_start {
            return None;
        }
    }
    let number = rest.get(..cursor)?;
    let after = rest.get(cursor..cursor + 3)?;
    if after != "px " {
        return None;
    }
    Some((number, rest.get(cursor + 3..)?))
}

/// 解析 CSS font 字符串 `[bold ][italic ][<数字>px ][<族名>(, <族名>)*]`。
///
/// ```
/// use framing_core::font::parse_font;
/// let css = parse_font("bold italic 15.014999999999999px PingFang SC, Menlo");
/// assert!(css.bold);
/// assert!(css.italic);
/// assert_eq!(css.size, 15.01);
/// assert_eq!(css.families, vec!["PingFang SC".to_string(), "Menlo".to_string()]);
/// ```
pub fn parse_font(font_str: &str) -> CssFont {
    let (bold, after_bold) = match font_str.strip_prefix("bold ") {
        Some(stripped) => (true, stripped),
        None => (false, font_str),
    };
    let (italic, after_italic) = match after_bold.strip_prefix("italic ") {
        Some(stripped) => (true, stripped),
        None => (false, after_bold),
    };
    let mut rest = after_italic;
    let size = if let Some((number, remainder)) = split_size(rest) {
        let size = effective_size(number);
        rest = remainder;
        size
    } else {
        0.0
    };
    let families = rest
        .split(',')
        .map(|family| family.trim().to_string())
        .collect();
    CssFont {
        bold,
        italic,
        size,
        families,
    }
}

/// 16.16 定点数的比例：`int(size × 65536f32)`（float32 乘法后向零截断）。
#[expect(
    clippy::cast_possible_truncation,
    reason = "有效字号乘 65536 后按规格向零截断成定点整数"
)]
pub(crate) fn hb_scale(size: f32) -> i64 {
    (size * 65536.0_f32) as i64
}

/// 请求的粗斜样式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Style {
    pub(crate) bold: bool,
    pub(crate) italic: bool,
}

/// 字体族列表里的一个候选字面。
#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    pub(crate) face: Arc<Face>,
    pub(crate) synthetic_bold: bool,
}

/// 一个切好的整形运行：同字面、同文字系统、同合成方式。
#[derive(Debug, Clone)]
pub(crate) struct Run {
    pub(crate) face: Arc<Face>,
    pub(crate) text: String,
    pub(crate) synthetic_bold: bool,
    pub(crate) skew: bool,
}

#[derive(Debug, Clone)]
struct ResolvedChar {
    face: Arc<Face>,
    synthetic_bold: bool,
    skew: bool,
}

/// 按族列表逐个选字面；族名不在内置字体簿里时再向系统字体索引要该族的字面
/// （宿主只内置 PingFang SC，用户装的其它字体族靠这一步生效）。
pub(crate) fn candidates(book: &FontBook, css: &CssFont, style: Style) -> Vec<Candidate> {
    css.families
        .iter()
        .filter_map(|family| {
            let request = if style.bold {
                WeightRequest::Bold
            } else {
                WeightRequest::Regular
            };
            if let Some((face, synthetic_bold)) = book.select_face(family, request) {
                return Some(Candidate {
                    face,
                    synthetic_bold,
                });
            }
            let postscript =
                book.system_fonts()
                    .postscript_in_family(family, style.bold, style.italic)?;
            let face = book.fallback_face(&postscript, family)?;
            let synthetic_bold = style.bold && face.weight < 600;
            Some(Candidate {
                face,
                synthetic_bold,
            })
        })
        .collect()
}

fn is_common_or_inherited(script: Script) -> bool {
    matches!(script, Script::Common | Script::Inherited | Script::Unknown)
}

/// 解析每个字符的文字系统；通用、继承与未知并入前一个，词首并入后面第一个。
fn resolve_scripts(chars: &[char]) -> Vec<Option<Script>> {
    let raw: Vec<Option<Script>> = chars
        .iter()
        .map(|&ch| {
            let script = ch.script();
            (!is_common_or_inherited(script)).then_some(script)
        })
        .collect();
    let mut resolved = vec![None; chars.len()];
    let mut last: Option<Script> = None;
    for i in 0..raw.len() {
        if let Some(script) = raw[i] {
            last = Some(script);
            resolved[i] = Some(script);
        } else if last.is_some() {
            resolved[i] = last;
        } else {
            resolved[i] = raw[i + 1..].iter().flatten().next().copied();
        }
    }
    resolved
}

const ZERO_WIDTH: char = '\u{200B}';

/// 字素簇的记号：通用类别 Mn、Mc、Me。
fn is_cluster_mark(ch: char) -> bool {
    matches!(
        get_general_category(ch),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    )
}

/// 按 Blink/HarfBuzz 使用的简化规则切字素簇：一个基字加紧跟其后的记号。
fn cluster_ranges(word: &[char]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = 0usize;
    while start < word.len() {
        let mut end = start + 1;
        while end < word.len() && is_cluster_mark(word[end]) {
            end += 1;
        }
        ranges.push((start, end));
        start = end;
    }
    ranges
}

/// 簇的整形文本（去掉归一后的零宽字符）。
fn cluster_text(word: &[char], start: usize, end: usize) -> String {
    word[start..end]
        .iter()
        .copied()
        .filter(|&ch| ch != ZERO_WIDTH)
        .collect()
}

fn assign_cluster(
    resolved: &mut [Option<ResolvedChar>],
    start: usize,
    end: usize,
    value: &ResolvedChar,
) {
    for slot in &mut resolved[start..end] {
        *slot = Some(value.clone());
    }
}

fn resolved_for_candidate(candidate: &Candidate, style: Style) -> ResolvedChar {
    ResolvedChar {
        face: Arc::clone(&candidate.face),
        synthetic_bold: candidate.synthetic_bold,
        skew: style.italic && !candidate.face.italic_trait,
    }
}

/// `fallback_font` 返回的字体粗斜特征（符号特征位）。
#[derive(Debug, Clone, Copy)]
struct FallbackTraits {
    bold: bool,
    italic: bool,
}

fn resolved_for_system_face(
    face: Arc<Face>,
    name: &str,
    fallback_traits: FallbackTraits,
    fallback_name: &str,
    style: Style,
) -> ResolvedChar {
    let is_emoji = face.family.contains("Apple Color Emoji");
    let same_as_fallback = name == fallback_name;
    let face_bold =
        face.bold_trait || face.weight >= 600 || (same_as_fallback && fallback_traits.bold);
    let face_italic = face.italic_trait || (same_as_fallback && fallback_traits.italic);
    ResolvedChar {
        face,
        synthetic_bold: style.bold && !face_bold && !is_emoji,
        skew: style.italic && !face_italic,
    }
}

/// 从当前簇及之后未分配的簇里选提示字符：第一个有确定文字系统的字符，都没有就取第一个字符。
///
/// 按 Blink 的做法先选出提示字符，再看它是不是 `'\0'` 或已经问过；问过就返回 `None`
/// 放弃这一轮，不跳到后面的字符。
fn choose_hint(
    word: &[char],
    clusters: &[(usize, usize)],
    pending: &[usize],
    asked: &[char],
) -> Option<char> {
    let mut first = None;
    let mut hint = None;
    for &cluster_index in pending {
        let (start, end) = clusters[cluster_index];
        for &ch in &word[start..end] {
            if first.is_none() {
                first = Some(ch);
            }
            if !is_common_or_inherited(ch.script()) {
                hint = Some(ch);
                break;
            }
        }
        if hint.is_some() {
            break;
        }
    }
    let chosen = hint.or(first)?;
    (chosen != '\0' && !asked.contains(&chosen)).then_some(chosen)
}

fn resolve_fallback_queue(
    book: &FontBook,
    word: &[char],
    clusters: &[(usize, usize)],
    mut pending: Vec<usize>,
    resolved: &mut [Option<ResolvedChar>],
    candidates_list: &[Candidate],
    style: Style,
) {
    let base = &candidates_list[0];
    let mut asked: Vec<char> = Vec::new();
    while !pending.is_empty() {
        let Some(hint) = choose_hint(word, clusters, &pending, &asked) else {
            break;
        };
        asked.push(hint);
        let hint_text = hint.to_string();
        let Some(fallback) = book
            .system_fonts()
            .fallback(&base.face.postscript_name, &hint_text)
        else {
            continue;
        };
        let variant = book.system_fonts().in_family(
            &fallback.family,
            style.bold,
            style.italic,
            base.face.weight_trait,
            &hint_text,
        );
        let chosen_name = variant.as_deref().unwrap_or(&fallback.postscript_name);
        let Some(face) = book.fallback_face(chosen_name, &fallback.family) else {
            continue;
        };
        let resolved_face = resolved_for_system_face(
            face,
            chosen_name,
            FallbackTraits {
                bold: fallback.bold,
                italic: fallback.italic,
            },
            &fallback.postscript_name,
            style,
        );
        let mut remaining = Vec::new();
        for cluster_index in pending {
            let (start, end) = clusters[cluster_index];
            let text = cluster_text(word, start, end);
            if shape::renders(&resolved_face.face, &text) {
                assign_cluster(resolved, start, end, &resolved_face);
            } else {
                remaining.push(cluster_index);
            }
        }
        pending = remaining;
    }
    if pending.is_empty() {
        return;
    }
    // 没有任何系统字面能画时，先试 Times New Roman（`font_in_family` 传空文本不做覆盖检查）；
    // 它仍画不了的簇按 Blink FontFallbackIterator 的最后一步退回队列首个候选字面并用其 .notdef。
    let last_resort = book
        .system_fonts()
        .in_family(
            "Times New Roman",
            style.bold,
            style.italic,
            base.face.weight_trait,
            "",
        )
        .and_then(|name| {
            let face = book.fallback_face(&name, "Times New Roman")?;
            Some((name, face))
        });
    for cluster_index in pending {
        let (start, end) = clusters[cluster_index];
        let text = cluster_text(word, start, end);
        let chosen = last_resort
            .as_ref()
            .and_then(|(name, face)| {
                if shape::renders_last_resort(face, &text) {
                    Some(resolved_for_system_face(
                        Arc::clone(face),
                        name,
                        FallbackTraits {
                            bold: false,
                            italic: false,
                        },
                        "",
                        style,
                    ))
                } else {
                    None
                }
            })
            .unwrap_or_else(|| resolved_for_candidate(&candidates_list[0], style));
        assign_cluster(resolved, start, end, &chosen);
    }
}

#[derive(Debug)]
struct RunDraft {
    face: Arc<Face>,
    text: String,
    synthetic_bold: bool,
    skew: bool,
    script: Option<Script>,
}

fn same_run(run: &RunDraft, resolved: &ResolvedChar, script: Option<Script>) -> bool {
    let same_face = Arc::ptr_eq(&run.face, &resolved.face);
    let same_script = run.script == script;
    let same_bold = run.synthetic_bold == resolved.synthetic_bold;
    let same_skew = run.skew == resolved.skew;
    same_face & same_script & same_bold & same_skew
}

/// 把归一后的一个词切成运行：按字素簇分配字面，相邻字符的字面、文字系统、合成方式都相同才合并。
pub(crate) fn split_runs(
    book: &FontBook,
    word: &[char],
    candidates_list: &[Candidate],
    style: Style,
) -> Vec<Run> {
    let scripts = resolve_scripts(word);
    let clusters = cluster_ranges(word);
    let mut resolved: Vec<Option<ResolvedChar>> = vec![None; word.len()];
    let mut pending = Vec::new();
    for (cluster_index, &(start, end)) in clusters.iter().enumerate() {
        let text = cluster_text(word, start, end);
        if text.is_empty() {
            continue;
        }
        let mut chosen = None;
        for candidate in candidates_list {
            if shape::renders(&candidate.face, &text) {
                chosen = Some(resolved_for_candidate(candidate, style));
                break;
            }
        }
        if let Some(resolved_char) = chosen {
            assign_cluster(&mut resolved, start, end, &resolved_char);
        } else if !candidates_list.is_empty() {
            pending.push(cluster_index);
        }
    }
    if !pending.is_empty() {
        resolve_fallback_queue(
            book,
            word,
            &clusters,
            pending,
            &mut resolved,
            candidates_list,
            style,
        );
    }
    let mut runs: Vec<RunDraft> = Vec::new();
    for (index, &ch) in word.iter().enumerate() {
        if ch == ZERO_WIDTH {
            continue;
        }
        let Some(resolved_char) = resolved.get(index).and_then(Option::as_ref) else {
            continue;
        };
        let resolved = resolved_char;
        let script = scripts.get(index).copied().flatten();
        let extended = match runs.last_mut() {
            Some(last) if same_run(last, resolved, script) => {
                last.text.push(ch);
                true
            }
            _ => false,
        };
        if !extended {
            runs.push(RunDraft {
                face: Arc::clone(&resolved.face),
                text: ch.to_string(),
                synthetic_bold: resolved.synthetic_bold,
                skew: resolved.skew,
                script,
            });
        }
    }
    runs.into_iter()
        .map(|run| Run {
            face: run.face,
            text: run.text,
            synthetic_bold: run.synthetic_bold,
            skew: run.skew,
        })
        .collect()
}

#[cfg(test)]
#[path = "resolve_tests.rs"]
mod tests;
