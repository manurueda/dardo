//! Where one sentence ends and the next begins, in what a speech model wrote
//! down.

use crate::tongue::Tongue;

/// What ends a sentence, wherever it is written.
pub const ENDS: [char; 9] = ['.', '!', '?', '…', '。', '！', '？', '．', '؟'];

/// Chinese and Japanese signs and their marks: nothing stands between two words
/// of them.
pub fn needs_no_space(c: char) -> bool {
    matches!(
        c,
        '\u{3000}'..='\u{30FF}'
            | '\u{31F0}'..='\u{31FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF00}'..='\u{FFEF}'
            | '\u{20000}'..='\u{3FFFF}'
    )
}

/// The sentences of `text`, in their order. Between two there is only white
/// space, and nothing is left out.
pub fn sentences(text: &str, _tongue: Tongue) -> Vec<&str> {
    let (mut all, mut from) = (vec![], 0);
    for (at, _) in text.match_indices(' ') {
        let next = text[at..].trim_start().chars().next();
        if text[..at].ends_with(ENDS) && next.is_some_and(|c| !c.is_lowercase()) {
            all.push(text[from..at].trim());
            from = at;
        }
    }
    all.push(text[from..].trim());
    all.retain(|sentence| !sentence.is_empty());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_where_a_sentence_ends() {
        let cut = |text| sentences(text, Tongue::UNKNOWN);
        assert_eq!(
            cut("Open the mail. Find the bill from May. "),
            ["Open the mail.", "Find the bill from May."]
        );
        assert_eq!(cut("Move it 3.5 points up"), ["Move it 3.5 points up"]);
        assert_eq!(cut(" "), Vec::<&str>::new());
    }

    #[test]
    fn chinese_and_japanese_signs_need_no_space() {
        assert!("開いて、メール。邮件？".chars().all(needs_no_space));
        assert!(!"Mail é ж 메일 بريد . ?".chars().any(needs_no_space));
    }
}
