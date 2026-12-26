//! The corners of JavaScript's text handling that the intel parsers lean on.

/// what JavaScript's `\s` and `String.prototype.trim` take for white space: the tab, vertical tab and form feed, the space, the no-break
/// space, the byte-order mark and the other Unicode spaces, and the four line terminators. (Rust's `char::is_whitespace` has U+0085 and
/// lacks U+FEFF, which is why it will not do.)
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// the characters `.` does not match
pub fn is_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `s.trim()`
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `s.length`: UTF-16 code units, so a character outside the basic plane counts twice
pub fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `s.split(/\r?\n/)`: a lone carriage return does not end a line
pub fn lines(s: &str) -> Vec<&str> {
    s.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_space_is_javascripts_not_rusts() {
        assert!(is_space('\u{feff}') && !is_space('\u{85}'));
        assert!(!'\u{feff}'.is_whitespace() && '\u{85}'.is_whitespace(), "the two differ, which is the point");
        assert_eq!(trim("\u{feff} \u{a0}x\u{2028}"), "x");
        assert_eq!(trim("\u{85}x\u{85}"), "\u{85}x\u{85}", "U+0085 is not white space to JavaScript");
        assert!(!is_space('\u{200b}') && !is_space('\u{180e}'));
    }

    #[test]
    fn lengths_are_utf16_units_and_a_lone_cr_is_no_line_end() {
        assert_eq!([len16("abc"), len16("é"), len16("😀")], [3, 1, 2]);
        assert_eq!(lines("a\r\nb\nc\rd\r\n"), ["a", "b", "c\rd", ""]);
        assert_eq!(lines(""), [""]);
    }
}
