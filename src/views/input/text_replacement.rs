//! The Mac's Text Replacements (System Settings › Keyboard › Text
//! Replacements), applied as the user types.
//!
//! AppKit applies them only inside its own text views. GPUI's window takes
//! text through a bare `NSTextInputClient`, so nothing asks the system for
//! them; text fields ask `NSSpellChecker` themselves when a word is finished,
//! the way `NSTextView` does, and only while the system setting is on.

use std::ops::Range;

/// Text before the caret that the user's replacement list turns into `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TextReplacement {
    /// Byte range within the text that was looked up; it ends at that text's end.
    pub(crate) range: Range<usize>,
    pub(crate) text: String,
}

/// Finds the replacement for the word that ends `text`, if any.
pub(crate) type ReplacementLookup = fn(&str) -> Option<TextReplacement>;

/// The most text before the caret handed to the system per finished word.
/// Shortcuts are short; this keeps a long paragraph cheap to check.
const MAX_LOOKUP_BYTES: usize = 512;

/// The lookup text fields use: the system's own list off tests, none in tests
/// so results never depend on the machine running them.
pub(crate) fn default_lookup() -> ReplacementLookup {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        mac::lookup
    }
    #[cfg(not(all(target_os = "macos", not(test))))]
    {
        no_lookup
    }
}

#[cfg_attr(all(target_os = "macos", not(test)), allow(dead_code))]
fn no_lookup(_: &str) -> Option<TextReplacement> {
    None
}

/// Whether typing `inserted` finishes a word: a space, return or a mark that
/// ends a word in a sentence. Marks that also join words or tokens (an
/// apostrophe, hyphen, slash, `@`, `#`, `:` as in `:emoji:`, and so on) do not.
pub(crate) fn finishes_word(inserted: &str) -> bool {
    let mut chars = inserted.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) => {
            ch.is_whitespace() || matches!(ch, '.' | ',' | '!' | '?' | ';' | ')' | ']' | '}' | '"')
        }
        _ => false,
    }
}

/// The replacement for the word that ends just before `word_end` in
/// `content`, as a byte range of `content` and its new text. Only text after
/// the last line break is considered, and only a match that ends exactly at
/// `word_end` counts, so text typed earlier is never touched.
pub(crate) fn replacement_before(
    content: &str,
    word_end: usize,
    lookup: ReplacementLookup,
) -> Option<(Range<usize>, String)> {
    let before = content.get(..word_end)?;
    let line_start = before.rfind('\n').map_or(0, |at| at + 1);
    let mut start = line_start.max(word_end.saturating_sub(MAX_LOOKUP_BYTES));
    while !before.is_char_boundary(start) {
        start += 1;
    }
    let tail = &before[start..];
    let found = lookup(tail)?;
    if found.range.end != tail.len()
        || found.range.start >= found.range.end
        || !tail.is_char_boundary(found.range.start)
        // A cut through a long line could make a word's ending look whole.
        || (found.range.start == 0 && start != line_start)
        || tail[found.range.clone()] == found.text
    {
        return None;
    }
    Some((
        start + found.range.start..start + found.range.end,
        found.text,
    ))
}

/// Byte offset in `text` of a UTF-16 offset, when it falls on a character
/// boundary.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn byte_offset_of_utf16(text: &str, utf16: usize) -> Option<usize> {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        if units == utf16 {
            return Some(byte);
        }
        if units > utf16 {
            return None;
        }
        units += ch.len_utf16();
    }
    (units == utf16).then_some(text.len())
}

#[cfg(target_os = "macos")]
// objc 0.2's `msg_send!` expands to a `cfg(feature = "cargo-clippy")` check.
#[allow(unexpected_cfgs)]
mod mac {
    use super::{TextReplacement, byte_offset_of_utf16};
    use cocoa::foundation::NSRange;
    use objc::{class, msg_send, runtime::Object, sel, sel_impl};
    use std::ffi::{CStr, CString};

    /// `NSTextCheckingTypeReplacement`.
    const TEXT_CHECKING_TYPE_REPLACEMENT: u64 = 1 << 8;

    /// The system's replacement for the word ending `text`, asked on the main
    /// thread, where GPUI delivers typing.
    #[cfg_attr(test, allow(dead_code))]
    pub(super) fn lookup(text: &str) -> Option<TextReplacement> {
        // SAFETY: a class method with no arguments.
        let is_main: bool = unsafe { msg_send![class!(NSThread), isMainThread] };
        if !is_main {
            return None;
        }
        check(text)
    }

    pub(super) fn check(text: &str) -> Option<TextReplacement> {
        let c_text = CString::new(text).ok()?;
        // SAFETY: every object is nil-checked before use; all are
        // autoreleased (by the event loop's pool when typing).
        unsafe {
            let enabled: bool =
                msg_send![class!(NSSpellChecker), isAutomaticTextReplacementEnabled];
            if !enabled {
                return None;
            }
            let checker: *mut Object = msg_send![class!(NSSpellChecker), sharedSpellChecker];
            let string: *mut Object =
                msg_send![class!(NSString), stringWithUTF8String: c_text.as_ptr()];
            if checker.is_null() || string.is_null() {
                return None;
            }
            let length: usize = msg_send![string, length];
            let range = NSRange::new(0, length as u64);
            let nil: *mut Object = std::ptr::null_mut();
            let results: *mut Object = msg_send![checker,
                checkString: string
                range: range
                types: TEXT_CHECKING_TYPE_REPLACEMENT
                options: nil
                inSpellDocumentWithTag: 0isize
                orthography: std::ptr::null_mut::<*mut Object>()
                wordCount: std::ptr::null_mut::<isize>()];
            if results.is_null() {
                return None;
            }
            let count: usize = msg_send![results, count];
            // The last match is the one nearest the caret.
            for index in (0..count).rev() {
                let result: *mut Object = msg_send![results, objectAtIndex: index];
                if result.is_null() {
                    continue;
                }
                let kind: u64 = msg_send![result, resultType];
                if kind != TEXT_CHECKING_TYPE_REPLACEMENT {
                    continue;
                }
                let found: NSRange = msg_send![result, range];
                if (found.location + found.length) as usize != length {
                    continue;
                }
                let replacement: *mut Object = msg_send![result, replacementString];
                if replacement.is_null() {
                    continue;
                }
                let utf8: *const std::os::raw::c_char = msg_send![replacement, UTF8String];
                if utf8.is_null() {
                    continue;
                }
                let replacement = CStr::from_ptr(utf8).to_str().ok()?.to_owned();
                let start = byte_offset_of_utf16(text, found.location as usize)?;
                return Some(TextReplacement {
                    range: start..text.len(),
                    text: replacement,
                });
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TextReplacement, byte_offset_of_utf16, finishes_word, replacement_before};

    fn fake(text: &str) -> Option<TextReplacement> {
        // A made-up entry: "zqk" becomes "Zebra quick!".
        text.ends_with("zqk").then(|| TextReplacement {
            range: text.len() - 3..text.len(),
            text: "Zebra quick!".to_owned(),
        })
    }

    #[test]
    fn spaces_returns_and_punctuation_finish_a_word() {
        for typed in [" ", "\n", "\t", ".", ",", "!", "?", ";", ")", "\""] {
            assert!(finishes_word(typed), "{typed:?}");
        }
        for typed in [
            "a", "7", "é", "", "  ", "ab", "🦀", "'", "-", "_", "/", "@", "#", ":", "=",
        ] {
            assert!(!finishes_word(typed), "{typed:?}");
        }
    }

    #[test]
    fn finds_the_shortcut_that_ends_at_the_caret() {
        assert_eq!(
            replacement_before("say zqk", 7, fake),
            Some((4..7, "Zebra quick!".to_owned()))
        );
    }

    #[test]
    fn looks_only_at_the_current_line() {
        let seen = |text: &str| {
            assert!(!text.contains('\n'), "{text:?}");
            None
        };
        assert_eq!(replacement_before("one\ntwo zqk", 11, seen), None);
        assert_eq!(
            replacement_before("one\nzqk", 7, fake),
            Some((4..7, "Zebra quick!".to_owned()))
        );
    }

    #[test]
    fn ignores_a_match_that_does_not_end_at_the_caret() {
        let early = |_: &str| {
            Some(TextReplacement {
                range: 0..3,
                text: "Zebra quick!".to_owned(),
            })
        };
        assert_eq!(replacement_before("zqk and more", 12, early), None);
    }

    #[test]
    fn ignores_a_cut_word_at_the_start_of_a_long_line() {
        let line = format!("{}zqk", "x".repeat(600));
        let whole = |text: &str| {
            Some(TextReplacement {
                range: 0..text.len(),
                text: "Zebra quick!".to_owned(),
            })
        };
        assert_eq!(replacement_before(&line, line.len(), whole), None);
        assert_eq!(
            replacement_before(&line, line.len(), fake),
            Some((600..603, "Zebra quick!".to_owned()))
        );
    }

    #[test]
    fn long_lines_are_cut_on_a_character_boundary() {
        let line = format!("{} zqk", "界".repeat(300));
        assert_eq!(
            replacement_before(&line, line.len(), fake),
            Some((line.len() - 3..line.len(), "Zebra quick!".to_owned()))
        );
    }

    /// Asks this Mac's own list, so it is run by hand:
    /// `cargo test --bin zbase the_mac_list -- --ignored`. Uses only the
    /// "omw" entry macOS ships with, and needs Text Replacements turned on.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "reads this Mac's Text Replacements"]
    fn the_mac_list_answers_from_this_process() {
        use super::mac::check;
        assert_eq!(
            check("see you, omw"),
            Some(TextReplacement {
                range: 9..12,
                text: "On my way!".to_owned(),
            })
        );
        assert_eq!(check("see you, xomw"), None);
        assert_eq!(check("界🦀 omw").map(|found| found.range), Some(8..11));
        // Off the main thread, typing never asks.
        assert_eq!(super::mac::lookup("see you, omw"), None);
    }

    #[test]
    fn utf16_offsets_map_to_bytes() {
        let text = "a🦀b界";
        assert_eq!(byte_offset_of_utf16(text, 0), Some(0));
        assert_eq!(byte_offset_of_utf16(text, 1), Some(1));
        assert_eq!(byte_offset_of_utf16(text, 2), None);
        assert_eq!(byte_offset_of_utf16(text, 3), Some(5));
        assert_eq!(byte_offset_of_utf16(text, 5), Some(text.len()));
        assert_eq!(byte_offset_of_utf16(text, 6), None);
    }
}
