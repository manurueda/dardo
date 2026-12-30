//! How somebody goes on after what did not work. Each way is a button under what is the matter.

use dardo_kernel::ModelError;
use dardo_kernel::model::Helps;
use dardo_planner::Obstacle;
use dardo_text::text::{len, squash};

/// Whoever has to choose from more than that reads a list.
pub const MOST_WAYS: usize = 2;
/// Of what stands on the button, in characters: the protocol takes no more.
const SAYS: usize = 40;
/// Of the order behind it. One that is cut off would be another one.
const ORDER: usize = 500;
/// The picture of the same once more, and the word for it alone.
const AGAIN: &str = "again";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// The same once more, in its own words: it may work now.
    Again,
    /// They take another one to think, in the settings of Dardo.
    Another,
    /// They put right there what is missing.
    Settings,
    /// As the model wrote it. `icon`: what the picture before the words is of, if it said so.
    Written { says: String, order: String, icon: String },
}

impl Way {
    /// `or file: Another file: Put it in another budget`, or `or again` alone. `None`: it is no way to go on, but
    /// something that was tried.
    pub fn read(text: &str) -> Option<Way> {
        let text = squash(text);
        let (or, way) = text.split_at_checked(2)?;
        if !or.eq_ignore_ascii_case("or") || way.starts_with(char::is_alphanumeric) {
            return None;
        }
        let (icon, words) = parted(way).unwrap_or((way.trim(), ""));
        let icon = icon.to_lowercase();
        // "Or the mail from Ana: nothing there."
        if icon.contains(' ') {
            return None;
        }
        match parted(words) {
            Some((says, order)) => {
                let fits = (1..=SAYS).contains(&len(says)) && (1..=ORDER).contains(&len(order));
                let (says, order) = (says.to_owned(), order.to_owned());
                fits.then_some(Way::Written { says, order, icon })
            }
            None => (icon == AGAIN).then_some(Way::Again),
        }
    }

    /// Of one that needs whoever thinks.
    pub fn order(&self) -> Option<&str> {
        match self {
            Way::Written { order, .. } => Some(order),
            Way::Again | Way::Another | Way::Settings => None,
        }
    }

    /// The model did not answer.
    pub fn after(problem: &ModelError) -> Vec<Way> {
        let ways = problem.helps().iter().map(|helps| match helps {
            Helps::Again => Way::Again,
            Helps::Another => Way::Another,
            Helps::Settings => Way::Settings,
        });
        ways.collect()
    }

    /// What it wrote did not get through, again and again.
    pub fn around(obstacle: Obstacle) -> Vec<Way> {
        match obstacle {
            // It does not write as Dardo reads.
            Obstacle::NoCommand => vec![Way::Another],
            _ => vec![Way::Again],
        }
    }
}

/// At the first colon that has something behind it. One in the middle of a time parts nothing.
fn parted(text: &str) -> Option<(&str, &str)> {
    let (at, colon) = text.char_indices().find(|&(at, c)| match c {
        ':' => text[at + 1..].starts_with(' '),
        c => c == '：',
    })?;
    Some((text[..at].trim(), text[at + colon.len_utf8()..].trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(says: &str, order: &str, icon: &str) -> Option<Way> {
        let (says, order, icon) = (says.into(), order.into(), icon.into());
        Some(Way::Written { says, order, icon })
    }

    #[test]
    fn a_way_is_a_button_with_its_order() {
        for (text, way) in [
            (
                "or file: Another file: Put the total in another budget",
                written("Another file", "Put the total in another budget", "file"),
            ),
            // Whatever that is, it is a word for the picture.
            (
                "Or Sheet:  A new one:\nMake a new budget",
                written("A new one", "Make a new budget", "sheet"),
            ),
            (
                "or: Without the photo: Send it without the photo",
                written("Without the photo", "Send it without the photo", ""),
            ),
            (
                "or app: At 17:30: Call Ana at 17:30",
                written("At 17:30", "Call Ana at 17:30", "app"),
            ),
            (
                "or file：別のファイル：別のファイルに書いて",
                written("別のファイル", "別のファイルに書いて", "file"),
            ),
            ("or again", Some(Way::Again)),
            ("OR AGAIN", Some(Way::Again)),
            ("or again: Repeat", Some(Way::Again)),
            // These were tried.
            ("Looked in Downloads: not there", None),
            ("Or the mail from Ana: only April", None),
            ("Order page: it does not load", None),
            ("or", None),
            ("", None),
            // And these are half of one.
            ("or file: Another file", None),
            ("or file: Another file: ", None),
            ("or file", None),
        ] {
            assert_eq!(Way::read(text), way, "{text}");
        }
    }

    /// Half a request is another one.
    #[test]
    fn what_has_no_room_is_no_button() {
        let (says, order) = ("é".repeat(SAYS), "é".repeat(ORDER));
        assert_eq!(Way::read(&format!("or: {says}: {order}")), written(&says, &order, ""));
        assert_eq!(Way::read(&format!("or: {says}é: {order}")), None);
        assert_eq!(Way::read(&format!("or: {says}: {order}é")), None);
    }

    #[test]
    fn who_writes_nothing_that_can_be_read_makes_room_for_another() {
        assert_eq!(Way::around(Obstacle::NoCommand), [Way::Another]);
        assert_eq!(Way::around(Obstacle::NeverComes), [Way::Again]);
    }
}
