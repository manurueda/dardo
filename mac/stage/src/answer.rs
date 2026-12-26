//! A written answer: the small part of Markdown that its card shows.

#[cfg(target_os = "macos")]
mod this_mac;

use dardo_system::tidy_after;

use crate::stress::{joined, picked, weigh};

/// A piece of it, one under the other. Their words can have [`runs`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Block {
    Heading(String),
    Paragraph(String),
    Bullet(String),
    Numbered(u32, String),
    /// As it is, line breaks too.
    Code(String),
    Rule,
}

/// Words that look the same.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
}

pub(crate) fn blocks(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut lines = text.lines();
    let mut paragraph: Vec<&str> = Vec::new();
    while let Some(raw) = lines.next() {
        let line = raw.trim();
        let block = if line.starts_with("```") {
            let code: Vec<&str> = lines
                .by_ref()
                .take_while(|line| !line.trim().starts_with("```"))
                .collect();
            Some(Block::Code(code.join("\n")))
        } else {
            block(line)
        };
        if block.is_none() && !line.is_empty() {
            paragraph.push(line);
            continue;
        }
        end(&mut paragraph, &mut blocks);
        blocks.extend(block);
    }
    end(&mut paragraph, &mut blocks);
    blocks
}

fn end(paragraph: &mut Vec<&str>, blocks: &mut Vec<Block>) {
    if !paragraph.is_empty() {
        blocks.push(Block::Paragraph(paragraph.join(" ")));
        paragraph.clear();
    }
}

/// `None`: the line is part of a paragraph.
fn block(line: &str) -> Option<Block> {
    if matches!(line, "---" | "***") {
        return Some(Block::Rule);
    }
    let (sign, words) = line.split_once(char::is_whitespace)?;
    let words = words.trim_start().to_owned();
    let number = sign.strip_suffix(['.', ')']).filter(|number| number.len() <= 3);
    match sign {
        "#" | "##" | "###" => Some(Block::Heading(words)),
        "-" | "*" | "•" => Some(Block::Bullet(words)),
        _ => Some(Block::Numbered(number?.parse().ok()?, words)),
    }
}

/// Its words as one writes them without Markdown: to copy and to read aloud.
/// Its lists keep their signs.
pub fn plain(text: &str) -> String {
    let mut is_code = false;
    let written = |line: &str| {
        let is_edge = line.trim().starts_with("```");
        is_code ^= is_edge;
        if is_edge || is_code {
            return (!is_edge).then(|| line.to_owned());
        }
        let words = match block(line.trim()) {
            Some(Block::Heading(words)) => words,
            _ => line.to_owned(),
        };
        Some(runs(&words).into_iter().map(|run| run.text).collect())
    };
    let lines = || text.trim().lines().filter_map(written).collect::<Vec<String>>();
    // Where the app thinks nobody else throws away what the system leaves.
    tidy_after(|| lines().join("\n"))
}

/// The model wrote it, so a link is only its words: nothing on the card opens
/// a page. And of what is bold there, that stays which stands out.
pub(crate) fn runs(text: &str) -> Vec<Run> {
    let runs = marked(text);
    let words: Vec<char> = runs.iter().flat_map(|run| run.text.chars()).collect();
    let bold = joined(&runs, |run| run.bold);
    weigh(&runs, 0, &picked(&words, bold))
}

/// Foundation reads the signs in it. When it cannot, and where there is none, all of it is one run.
fn marked(text: &str) -> Vec<Run> {
    #[cfg(target_os = "macos")]
    if let Some(runs) = this_mac::marked(text) {
        return runs;
    }
    vec![Run {
        text: text.to_owned(),
        ..Run::default()
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_answer_is_one_paragraph() {
        let text = "The **Search** box is at the top.";
        assert_eq!(blocks(text), [Block::Paragraph(text.into())]);
        assert_eq!(blocks(" \n\n"), []);
    }

    #[test]
    fn a_long_one_keeps_its_structure() {
        let text = "## Export a PDF\r\nOpen the file first.\nIt must be saved.\n\n1. Choose File > Export.\n\
                    2) Pick `PDF`.\n- Quality: Best\n* Pages: All\n• Copies: 1\n```\ncmd+shift+e\n  # not a heading\n\
                    ```\n---\n#hashtag\n1.5 pages";
        let expected = [
            Block::Heading("Export a PDF".into()),
            Block::Paragraph("Open the file first. It must be saved.".into()),
            Block::Numbered(1, "Choose File > Export.".into()),
            Block::Numbered(2, "Pick `PDF`.".into()),
            Block::Bullet("Quality: Best".into()),
            Block::Bullet("Pages: All".into()),
            Block::Bullet("Copies: 1".into()),
            Block::Code("cmd+shift+e\n  # not a heading".into()),
            Block::Rule,
            Block::Paragraph("#hashtag 1.5 pages".into()),
        ];
        assert_eq!(blocks(text), expected);
    }

    #[test]
    fn code_that_nobody_closed_is_still_code() {
        assert_eq!(
            blocks("Run\n```sh\nls"),
            [Block::Paragraph("Run".into()), Block::Code("ls".into())]
        );
    }
}
