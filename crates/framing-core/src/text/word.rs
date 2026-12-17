//! Blink 的切词与字符归一规则。

use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_script::{Script, UnicodeScript};

const WORD_DELIMITERS: [char; 2] = [' ', '\t'];

/// 零宽空格：归一后的零宽字符，不查字形也不参与整形。
pub(crate) const ZERO_WIDTH: char = '\u{200B}';

const CJK_SYMBOL_CHARS: [u32; 103] = [
    0x2C7, 0x2CA, 0x2CB, 0x2D9, 0x2020, 0x2021, 0x2030, 0x203B, 0x203C, 0x2042, 0x2047, 0x2048,
    0x2049, 0x2051, 0x20DD, 0x20DE, 0x2100, 0x2103, 0x2105, 0x2109, 0x210A, 0x2113, 0x2116, 0x2121,
    0x212B, 0x213B, 0x2150, 0x2151, 0x2152, 0x217F, 0x2189, 0x2307, 0x23F0, 0x23F3, 0x2312, 0x23CE,
    0x2423, 0x25A0, 0x25A1, 0x25A2, 0x25AA, 0x25AB, 0x25B1, 0x25B2, 0x25B3, 0x25B6, 0x25B7, 0x25BC,
    0x25BD, 0x25C0, 0x25C1, 0x25C6, 0x25C7, 0x25C9, 0x25CB, 0x25CC, 0x25EF, 0x2605, 0x2606, 0x260E,
    0x2616, 0x2617, 0x261D, 0x2640, 0x2642, 0x267F, 0x2693, 0x26A0, 0x26A1, 0x26BD, 0x26BE, 0x26CE,
    0x26D4, 0x26EA, 0x26F5, 0x26F9, 0x26FA, 0x26FD, 0x2705, 0x2708, 0x2713, 0x271A, 0x2728, 0x273F,
    0x2740, 0x274C, 0x274E, 0x27B0, 0x27BF, 0x2B1A, 0x2B1B, 0x2B1C, 0x2B50, 0x2B55, 0xFE10, 0xFE11,
    0xFE12, 0xFE19, 0xFF1D, 0x1F100, 0x1F004, 0x1F0CF, 0x1F18E,
];

const CJK_SYMBOL_RANGES: [(u32, u32); 71] = [
    (0x2695, 0x2696),
    (0x2E80, 0x2FDF),
    (0x31C0, 0x31EF),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xF900, 0xFAFF),
    (0x20000, 0x2FFFF),
    (0x2156, 0x215A),
    (0x2160, 0x216B),
    (0x2170, 0x217B),
    (0x231A, 0x231B),
    (0x23E9, 0x23EC),
    (0x23BE, 0x23CC),
    (0x2460, 0x2492),
    (0x249C, 0x24FF),
    (0x25CE, 0x25D3),
    (0x25E2, 0x25E6),
    (0x25FD, 0x25FE),
    (0x2600, 0x2603),
    (0x2660, 0x266F),
    (0x2614, 0x2615),
    (0x2648, 0x2653),
    (0x26AA, 0x26AB),
    (0x26C4, 0x26C5),
    (0x26F2, 0x26F3),
    (0x2753, 0x2757),
    (0x2763, 0x2764),
    (0x2672, 0x267D),
    (0x2776, 0x277F),
    (0x2795, 0x2797),
    (0x270A, 0x270D),
    (0x2FF0, 0x302D),
    (0x3031, 0x312F),
    (0x3190, 0x31BF),
    (0x3200, 0x33FF),
    (0x4DC0, 0x4DFF),
    (0xF860, 0xF862),
    (0xFE30, 0xFE6F),
    (0xFF00, 0xFF0C),
    (0xFF0E, 0xFF1A),
    (0xFF1F, 0xFFEF),
    (0x16FE0, 0x16FFF),
    (0x17000, 0x187FF),
    (0x18800, 0x18AFF),
    (0x1B000, 0x1B0FF),
    (0x1B100, 0x1B12F),
    (0x1B170, 0x1B2FF),
    (0x1F110, 0x1F129),
    (0x1F130, 0x1F149),
    (0x1F150, 0x1F169),
    (0x1F170, 0x1F189),
    (0x1F191, 0x1F19A),
    (0x1F1E6, 0x1F1FF),
    (0x1F200, 0x1F6FF),
    (0x1F3FB, 0x1F3FF),
    (0x1F6DC, 0x1F6DF),
    (0x1F7E0, 0x1F7EB),
    (0x1F7F0, 0x1F7F0),
    (0x1F900, 0x1F90F),
    (0x1F910, 0x1F918),
    (0x1F919, 0x1F97F),
    (0x1F980, 0x1F9BF),
    (0x1F9C0, 0x1F9FF),
    (0x1FA70, 0x1FA7C),
    (0x1FA80, 0x1FA88),
    (0x1FA90, 0x1FABD),
    (0x1FABF, 0x1FAC5),
    (0x1FACE, 0x1FACF),
    (0x1FAD0, 0x1FADB),
    (0x1FAE0, 0x1FAE8),
    (0x1FAF0, 0x1FAF8),
];

const EMOJI_COMPONENT_RANGES: [(u32, u32); 10] = [
    (0x23, 0x23),
    (0x2A, 0x2A),
    (0x30, 0x39),
    (0x200D, 0x200D),
    (0x20E3, 0x20E3),
    (0xFE0F, 0xFE0F),
    (0x1F1E6, 0x1F1FF),
    (0x1F3FB, 0x1F3FF),
    (0x1F9B0, 0x1F9B3),
    (0xE0020, 0xE007F),
];

const EXTENDED_PICTOGRAPHIC_RANGES: [(u32, u32); 78] = [
    (0x00A9, 0x00A9),
    (0x00AE, 0x00AE),
    (0x203C, 0x203C),
    (0x2049, 0x2049),
    (0x2122, 0x2122),
    (0x2139, 0x2139),
    (0x2194, 0x2199),
    (0x21A9, 0x21AA),
    (0x231A, 0x231B),
    (0x2328, 0x2328),
    (0x2388, 0x2388),
    (0x23CF, 0x23CF),
    (0x23E9, 0x23F3),
    (0x23F8, 0x23FA),
    (0x24C2, 0x24C2),
    (0x25AA, 0x25AB),
    (0x25B6, 0x25B6),
    (0x25C0, 0x25C0),
    (0x25FB, 0x25FE),
    (0x2600, 0x2605),
    (0x2607, 0x2612),
    (0x2614, 0x2685),
    (0x2690, 0x2705),
    (0x2708, 0x2712),
    (0x2714, 0x2714),
    (0x2716, 0x2716),
    (0x271D, 0x271D),
    (0x2721, 0x2721),
    (0x2728, 0x2728),
    (0x2733, 0x2734),
    (0x2744, 0x2744),
    (0x2747, 0x2747),
    (0x274C, 0x274C),
    (0x274E, 0x274E),
    (0x2753, 0x2755),
    (0x2757, 0x2757),
    (0x2763, 0x2764),
    (0x2795, 0x2797),
    (0x27A1, 0x27A1),
    (0x27B0, 0x27B0),
    (0x27BF, 0x27BF),
    (0x2934, 0x2935),
    (0x2B05, 0x2B07),
    (0x2B1B, 0x2B1C),
    (0x2B50, 0x2B50),
    (0x2B55, 0x2B55),
    (0x3030, 0x3030),
    (0x303D, 0x303D),
    (0x3297, 0x3297),
    (0x3299, 0x3299),
    (0x1F000, 0x1F0FF),
    (0x1F10D, 0x1F10F),
    (0x1F12F, 0x1F12F),
    (0x1F16C, 0x1F171),
    (0x1F17E, 0x1F17F),
    (0x1F18E, 0x1F18E),
    (0x1F191, 0x1F19A),
    (0x1F1AD, 0x1F1E5),
    (0x1F201, 0x1F20F),
    (0x1F21A, 0x1F21A),
    (0x1F22F, 0x1F22F),
    (0x1F232, 0x1F23A),
    (0x1F23C, 0x1F23F),
    (0x1F249, 0x1F3FA),
    (0x1F400, 0x1F53D),
    (0x1F546, 0x1F64F),
    (0x1F680, 0x1F6FF),
    (0x1F774, 0x1F77F),
    (0x1F7D5, 0x1F7FF),
    (0x1F80C, 0x1F80F),
    (0x1F848, 0x1F84F),
    (0x1F85A, 0x1F85F),
    (0x1F888, 0x1F88F),
    (0x1F8AE, 0x1F8FF),
    (0x1F90C, 0x1F93A),
    (0x1F93C, 0x1F945),
    (0x1F947, 0x1FAFF),
    (0x1FC00, 0x1FFFD),
];

fn in_ranges(cp: u32, ranges: &[(u32, u32)]) -> bool {
    ranges.iter().any(|&(lo, hi)| lo <= cp && cp <= hi)
}

fn is_cjk_symbol(cp: u32) -> bool {
    cp >= 0x2C7 && (CJK_SYMBOL_CHARS.contains(&cp) || in_ranges(cp, &CJK_SYMBOL_RANGES))
}

fn is_mark_or_modifier(ch: char) -> bool {
    matches!(
        get_general_category(ch),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
            | GeneralCategory::ModifierLetter
            | GeneralCategory::ModifierSymbol
    )
}

fn is_common_or_inherited(ch: char) -> bool {
    matches!(
        ch.script(),
        Script::Common | Script::Inherited | Script::Unknown
    )
}

fn is_delimiter(ch: char) -> bool {
    WORD_DELIMITERS.contains(&ch)
}

/// 整段文本的码位范围：全部小于 256 的 8 位串，还是含更高码位的宽串。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextEncoding {
    EightBit,
    Wide,
}

fn word_end(chars: &[char], start: usize, encoding: TextEncoding) -> usize {
    let n = chars.len();
    let Some(&first_char) = chars.get(start) else {
        return n;
    };
    if start + 1 == n || is_delimiter(first_char) {
        return start + 1;
    }
    if encoding == TextEncoding::EightBit {
        let mut end = start + 1;
        while end < n && !is_delimiter(chars[end]) {
            end += 1;
        }
        return end;
    }
    let first = u32::from(first_char);
    if !is_cjk_symbol(first) {
        let mut end = start;
        while end < n {
            let ch = chars[end];
            let cp = u32::from(ch);
            if is_delimiter(ch) || (is_cjk_symbol(cp) && !is_mark_or_modifier(ch)) {
                return end;
            }
            end += 1;
        }
        return n;
    }
    let mut has_any_script = !is_common_or_inherited(first_char);
    let mut end = start + 1;
    while end < n {
        let ch = chars[end];
        let cp = u32::from(ch);
        if is_mark_or_modifier(ch)
            || cp == 0x200D
            || in_ranges(cp, &EMOJI_COMPONENT_RANGES)
            || in_ranges(cp, &EXTENDED_PICTOGRAPHIC_RANGES)
        {
            end += 1;
            continue;
        }
        if is_cjk_symbol(cp) {
            if is_common_or_inherited(ch) {
                end += 1;
                continue;
            }
            if !has_any_script {
                has_any_script = true;
                end += 1;
                continue;
            }
        }
        return end;
    }
    n
}

/// 按 Blink 的规则把一段原文切成词，返回每个词的 `[起, 止)`（按码位计）。
pub(crate) fn word_ranges(chars: &[char]) -> Vec<(usize, usize)> {
    let encoding = if chars.iter().all(|&ch| u32::from(ch) < 256) {
        TextEncoding::EightBit
    } else {
        TextEncoding::Wide
    };
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let end = word_end(chars, start, encoding);
        out.push((start, end));
        start = end;
    }
    out
}

/// 归一一个词里的字符：控制空白与不换行空格变普通空格，零宽类字符变 U+200B。
pub(crate) fn normalize_space(word: &[char]) -> Vec<char> {
    word.iter()
        .map(|&ch| {
            let cp = u32::from(ch);
            if cp == 0x09 || (0x0A..=0x0D).contains(&cp) || cp == 0xA0 {
                ' '
            } else if cp == 0x00AD
                || cp == 0x200B
                || cp == 0xFEFF
                || cp == 0xFFFC
                || (0x200E..=0x200F).contains(&cp)
                || (0x202A..=0x202E).contains(&cp)
            {
                ZERO_WIDTH
            } else {
                ch
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{
        TextEncoding, ZERO_WIDTH, is_cjk_symbol, is_common_or_inherited, is_delimiter,
        is_mark_or_modifier, normalize_space, word_end, word_ranges,
    };

    fn sample_char() -> impl Strategy<Value = char> {
        prop_oneof![
            Just('a'),
            Just('Z'),
            Just(' '),
            Just('\t'),
            Just('\n'),
            Just('\u{00A0}'),
            Just('\u{200B}'),
            Just('评'),
            Just('价'),
            Just('、'),
            Just('é'),
            Just('κ'),
            Just('\u{0301}'),
            Just('\u{1F600}'),
            Just('\u{200D}'),
            Just('\u{FE0F}'),
        ]
    }

    #[test]
    fn word_end_covers_each_branch() {
        assert_eq!(word_end(&[], 0, TextEncoding::EightBit), 0);
        assert_eq!(word_end(&['a'], 0, TextEncoding::EightBit), 1);
        assert!(is_delimiter(' '));
        assert!(is_delimiter('\t'));
        assert!(!is_delimiter('a'));
        assert_eq!(word_ranges(&[]), Vec::new());
        assert_eq!(
            word_ranges(&"ab cd".chars().collect::<Vec<_>>()),
            vec![(0, 2), (2, 3), (3, 5)]
        );
        let non_cjk = "é评".chars().collect::<Vec<_>>();
        assert_eq!(word_ranges(&non_cjk), vec![(0, 1), (1, 2)]);
        let cjk_common_start = "、评价".chars().collect::<Vec<_>>();
        assert_eq!(word_ranges(&cjk_common_start), vec![(0, 2), (2, 3)]);
        let cjk_tail_common = "评价、A".chars().collect::<Vec<_>>();
        assert_eq!(word_ranges(&cjk_tail_common), vec![(0, 1), (1, 3), (3, 4)]);
        let cjk_marks = "评\u{0301}\u{200D}\u{1F600}\u{1F3FB}价"
            .chars()
            .collect::<Vec<_>>();
        assert_eq!(word_ranges(&cjk_marks), vec![(0, 5), (5, 6)]);
        let cjk_symbol_latin = "、A".chars().collect::<Vec<_>>();
        assert_eq!(word_ranges(&cjk_symbol_latin), vec![(0, 1), (1, 2)]);
        assert!(is_cjk_symbol(0x2C7));
        assert!(is_cjk_symbol(0x4E00));
        assert!(!is_cjk_symbol('A' as u32));
        assert!(is_common_or_inherited('!'));
        assert!(is_mark_or_modifier('\u{0301}'));
        assert!(is_mark_or_modifier('\u{02B0}'));
    }

    #[test]
    fn normalize_space_maps_controls_and_zero_width_characters() {
        let input: Vec<char> = "\t\n\u{000B}\u{000C}\r\u{00A0}\u{00AD}\u{200B}\u{200E}\u{200F}\u{202A}\u{202E}\u{FEFF}\u{FFFC}Ab"
            .chars()
            .collect();
        let normalized = normalize_space(&input);
        assert_eq!(normalized.len(), input.len());
        for ch in &normalized[..6] {
            assert_eq!(*ch, ' ');
        }
        for ch in &normalized[6..14] {
            assert_eq!(*ch, ZERO_WIDTH);
        }
        assert_eq!(&normalized[14..], &['A', 'b']);
    }

    proptest! {
        #[test]
        fn word_ranges_tile_the_original(chars in prop::collection::vec(sample_char(), 0..40)) {
            let ranges = word_ranges(&chars);
            let mut cursor = 0usize;
            for (start, end) in &ranges {
                prop_assert_eq!(*start, cursor);
                prop_assert!(*start < *end);
                prop_assert!(*end <= chars.len());
                cursor = *end;
            }
            prop_assert_eq!(cursor, chars.len());
            let reconstructed: String = ranges.iter().flat_map(|&(s, e)| chars[s..e].iter()).collect();
            let original: String = chars.iter().collect();
            prop_assert_eq!(reconstructed, original);
        }

        #[test]
        fn normalize_space_preserves_length(chars in prop::collection::vec(sample_char(), 0..40)) {
            let normalized = normalize_space(&chars);
            prop_assert_eq!(normalized.len(), chars.len());
            for (&before, &after) in chars.iter().zip(&normalized) {
                let cp = u32::from(before);
                if cp == 0x09 || (0x0A..=0x0D).contains(&cp) || cp == 0xA0 {
                    prop_assert_eq!(after, ' ');
                } else if cp == 0x00AD
                    || cp == 0x200B
                    || cp == 0xFEFF
                    || cp == 0xFFFC
                    || (0x200E..=0x200F).contains(&cp)
                    || (0x202A..=0x202E).contains(&cp)
                {
                    prop_assert_eq!(after, ZERO_WIDTH);
                } else {
                    prop_assert_eq!(after, before);
                }
            }
        }
    }
}
