//! A conversation in the shapes the services want it.

use std::borrow::Cow;
use std::rc::Rc;

use dardo_kernel::{Frame, Message, Role};

/// The instructions: every system message.
pub fn system(messages: &[Message]) -> String {
    joined(
        messages
            .iter()
            .filter(|m| m.role == Role::System)
            .map(|m| m.content.as_str()),
    )
}

/// What was said, for a service that takes the instructions apart.
pub fn said(messages: &[Message]) -> impl Iterator<Item = &Message> {
    messages.iter().filter(|m| m.role != Role::System)
}

/// Each message as `write` makes it from its role, its text and its images.
pub fn written<'a, M>(
    messages: impl IntoIterator<Item = &'a Message>,
    write: impl Fn(Role, &'a str, &'a [Rc<Frame>]) -> M,
) -> Vec<M> {
    let messages = messages.into_iter();
    messages.map(|m| write(m.role, &m.content, &m.images)).collect()
}

/// The images of all of them, the oldest first.
pub fn images(messages: &[Message]) -> impl Iterator<Item = &Rc<Frame>> {
    messages.iter().flat_map(|m| &m.images)
}

/// The same messages with so many images at most: the oldest are left out.
pub fn with_at_most(messages: &[Message], most: usize) -> Cow<'_, [Message]> {
    let all: Vec<_> = images(messages).collect();
    if all.len() <= most {
        return messages.into();
    }
    // Not by their places: the planner sends what it cut out of an older screenshot behind the
    // newest, and a model that got only that would take it for the whole screen. When both are
    // of one moment, the part has no number.
    let mut oldest: Vec<usize> = (0..all.len()).collect();
    oldest.sort_by(|&a, &b| all[a].t.total_cmp(&all[b].t).then(all[a].seq.cmp(&all[b].seq)));
    let left_out = &oldest[..all.len() - most];
    let mut at = 0..all.len();
    let with_fewer = messages.iter().map(|message| {
        let mut message = message.clone();
        message
            .images
            .retain(|_| at.next().is_some_and(|at| !left_out.contains(&at)));
        message
    });
    with_fewer.collect()
}

/// Messages as text, each under its role, for a program that takes one user
/// message at a time and keeps nothing between requests.
pub fn transcript<'a>(messages: impl IntoIterator<Item = &'a Message>) -> String {
    joined(
        messages
            .into_iter()
            .map(|m| format!("[{}]\n{}", m.role.as_str(), m.content)),
    )
}

fn joined(parts: impl Iterator<Item = impl AsRef<str>>) -> String {
    let mut out = String::new();
    for part in parts.filter(|p| !p.as_ref().is_empty()) {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(part.as_ref());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::frame;
    use Role::*;

    #[test]
    fn every_message_of_the_system_is_an_instruction_and_none_was_said() {
        let messages =
            [(System, "a"), (User, "b"), (System, ""), (System, "c")].map(|(role, text)| Message::new(role, text));
        assert_eq!(system(&messages), "a\n\nc");
        let said: Vec<&str> = said(&messages).map(|m| m.content.as_str()).collect();
        assert_eq!(said, ["b"]);
    }

    #[test]
    fn each_message_goes_with_its_own_images() {
        let [one, two, three] = [(); 3].map(|()| frame(1, 1));
        let messages = [
            Message::new(User, "a").showing(std::slice::from_ref(&one)),
            Message::new(Assistant, "b"),
            Message::new(User, "c").showing(&[two.clone(), three.clone()]),
        ];
        let written = written(&messages, |role, text, images| {
            format!("{} {text} {}", role.as_str(), images.len())
        });
        assert_eq!(written, ["user a 1", "assistant b 0", "user c 2"]);
        let all: Vec<_> = images(&messages).collect();
        let is_same = |(image, other)| Rc::ptr_eq(image, other);
        assert!(all.len() == 3 && all.into_iter().zip([&one, &two, &three]).all(is_same));
    }

    /// Each is as wide as its number, and came at that second.
    #[test]
    fn the_oldest_images_are_left_out_and_every_message_stays() {
        let at = |t: f64, seq: u64, width: u32| {
            let mut frame = Frame::new(vec![], width, 1, t);
            frame.seq = seq;
            Rc::new(frame)
        };
        let [one, two, three] = [1, 2, 3].map(|n| at(n.into(), n.into(), n));
        let talk = [
            Message::new(User, "a").showing(std::slice::from_ref(&one)),
            Message::new(Assistant, "b"),
            Message::new(User, "c").showing(&[two, three.clone()]),
        ];
        // As the planner sends it: the screen, and what was cut out of it.
        let looks_closer = [Message::new(User, "a").showing(&[three, at(3.0, 0, 9)])];
        // The same screen, sent twice.
        let twice = [Message::new(User, "a").showing(&[one.clone(), one])];
        for (messages, most, left) in [
            (&talk[..], 9, vec![vec![1], vec![], vec![2, 3]]),
            (&talk, 2, vec![vec![], vec![], vec![2, 3]]),
            (&talk, 1, vec![vec![], vec![], vec![3]]),
            (&looks_closer, 1, vec![vec![3]]),
            (&twice, 1, vec![vec![1]]),
        ] {
            let fewer = with_at_most(messages, most);
            let widths = |message: &Message| message.images.iter().map(|image| image.width).collect::<Vec<_>>();
            assert_eq!(fewer.iter().map(widths).collect::<Vec<_>>(), left, "{most}");
            let words = |messages: &[Message]| messages.iter().map(|m| m.content.clone()).collect::<Vec<_>>();
            assert_eq!(words(&fewer), words(messages));
        }
    }
}
