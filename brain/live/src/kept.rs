//! What holds for all that they ask for, as the model is told it: what they want remembered, what goes on by itself for
//! them, whether they want to be asked anything, and where it works.

use std::mem::replace;

use dardo_kernel::model::Space;
use dardo_text::text::prefix;

use crate::desk::Works;
use crate::picture::note;

/// All that they had wanted remembered is gone.
const NOTHING: &str = "Nothing is left of what the user had told you to remember: go by none of it any more.";
/// And all that went on by itself has ended.
const NOTHING_GOES_ON: &str = "Nothing goes on by itself any more.";
/// The instructions say what these mean.
const NO_QUESTIONS: &str = "[no questions]";
const QUESTIONS_AGAIN: &str = "[questions again]";
const BEHIND: &str = "[Dardo note] Background is on: you work behind the windows of the user, who goes on with theirs, \
                      and nothing that you open comes to the front.";
const IN_FRONT: &str = "[Dardo note] Background is off: what you open comes to the front again.";

/// Of an app, which can be called anything.
const MAX_NAME: usize = 60;

/// "And add milk to it" was typed into what the user had in front, for the model was still in the note of before.
fn starts_in(app: &str) -> String {
    format!(
        "[Dardo note] The user has {:?} in front of them. Keys and text go there until you open or click in another app: \
         write open \"NAME\" first for any other, also for the one where you were before.",
        prefix(app, MAX_NAME)
    )
}

/// What the model at hand was told of it last.
///
/// It is told with the next message, and not before the conversation starts: a kept
/// process of the model would have to begin again for each change.
#[derive(Debug, Default)]
pub struct Kept {
    /// `None`: nothing.
    remembered: Option<String>,
    goes_on: Option<String>,
    no_questions: bool,
    works: Works,
    /// How to draw a picture.
    pictures: bool,
    /// Where the canvas may be.
    areas: Option<String>,
}

impl Kept {
    /// The `news` for the model, after what holds now when it has not read that:
    /// what is `remembered`, what `goes_on` by itself, and whether they want `no_questions`.
    /// `remembers_nothing`: it has just started.
    pub fn before(
        &mut self,
        news: String,
        remembered: Option<String>,
        goes_on: Option<String>,
        no_questions: bool,
        works: Works,
        remembers_nothing: bool,
    ) -> String {
        if remembers_nothing {
            *self = Self::default();
        }
        let changed = self.remembered != remembered;
        let note = changed.then(|| format!("[Dardo note] {}", remembered.as_deref().unwrap_or(NOTHING)));
        let changed = self.goes_on != goes_on;
        let goes = changed.then(|| match &goes_on {
            Some(all) => format!("[Dardo note] This goes on by itself: {all}"),
            None => format!("[Dardo note] {NOTHING_GOES_ON}"),
        });
        let asks = if no_questions { NO_QUESTIONS } else { QUESTIONS_AGAIN };
        let asks = (self.no_questions != no_questions).then(|| asks.to_owned());
        let [turns, place] = where_it_works(&self.works, &works);
        *self = Self {
            remembered,
            goes_on,
            no_questions,
            works,
            pictures: self.pictures,
            areas: self.areas.take(),
        };
        let news = Some(news).filter(|news| !news.is_empty());
        [note, goes, asks, turns, place, news]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// How to draw a picture, when they ask for one now and the model has not read it. Told after [`Kept::before`].
    pub fn picture(&mut self, is_asked_for: bool, space: Space) -> Option<String> {
        let is_new = is_asked_for && !replace(&mut self.pictures, is_asked_for);
        is_new.then(|| note(space))
    }

    /// Where the canvas may be, unless the model has read just that.
    pub fn areas(&mut self, now: Option<String>) -> Option<String> {
        let is_new = now.is_some() && now != self.areas;
        self.areas = now.or(self.areas.take());
        is_new.then(|| self.areas.clone()).flatten()
    }
}

fn where_it_works(before: &Works, now: &Works) -> [Option<String>; 2] {
    let turns = match (before, now) {
        (Works::InFront, Works::Behind(..)) => Some(BEHIND.into()),
        (Works::Behind(..), Works::InFront) => Some(IN_FRONT.into()),
        _ => None,
    };
    let place = match now {
        Works::Behind(Some(app), _) if before != now => Some(starts_in(app)),
        _ => None,
    };
    [turns, place]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_hears_what_goes_on_by_itself_and_when_nothing_does() {
        let mut kept = Kept::default();
        let mut told =
            |now: Option<&str>| kept.before(String::new(), None, now.map(String::from), false, Works::InFront, false);
        assert_eq!(told(None), "");
        assert_eq!(told(Some("r_1")), "[Dardo note] This goes on by itself: r_1");
        assert_eq!(told(Some("r_1")), "");
        assert_eq!(told(None), format!("[Dardo note] {NOTHING_GOES_ON}"));
    }

    #[test]
    fn it_reads_how_to_draw_a_picture_once_and_only_when_one_is_asked_for() {
        let mut kept = Kept::default();
        let mut told = |is_asked_for, remembers_nothing| {
            let news = kept.before("news".into(), None, None, false, Works::InFront, remembers_nothing);
            assert_eq!(news, "news");
            kept.picture(is_asked_for, Space::Pixels).is_some()
        };
        assert!(!told(false, true), "nobody pays for it who wants none");
        assert!(told(true, false) && !told(true, false) && !told(false, false));
        assert!(!told(false, true) && told(true, false), "another model has not read it");
    }

    #[test]
    fn a_model_is_told_once_and_again_when_it_is_another() {
        let mut kept = Kept::default();
        let mut told = |now: Option<&str>, remembers_nothing| {
            kept.before(
                "open it".into(),
                now.map(String::from),
                None,
                false,
                Works::InFront,
                remembers_nothing,
            )
        };
        assert_eq!(told(None, true), "open it", "not a letter when there is nothing");
        assert_eq!(told(Some("- a"), false), "[Dardo note] - a\n\nopen it");
        assert_eq!(told(Some("- a"), false), "open it");
        assert_eq!(told(Some("- a\n- b"), false), "[Dardo note] - a\n- b\n\nopen it");
        assert_eq!(told(Some("- a\n- b"), true), "[Dardo note] - a\n- b\n\nopen it");
        assert_eq!(told(None, false), format!("[Dardo note] {NOTHING}\n\nopen it"));
        assert_eq!(told(None, false), "open it");
        assert_eq!(told(Some("- a"), true), "[Dardo note] - a\n\nopen it");
        assert_eq!(told(None, true), "open it", "that one never heard of any");
        assert_eq!(
            Kept::default().before(String::new(), Some("- a".into()), None, false, Works::InFront, true),
            "[Dardo note] - a"
        );
    }

    /// The last line went to an app behind theirs, and what they ask next begins in the one that they see.
    #[test]
    fn it_knows_where_the_next_keys_go_behind_their_windows() {
        let mut kept = Kept::default();
        let mut told = |works, starts| kept.before("add milk".into(), None, None, false, works, starts);
        let behind = |app: Option<&str>| Works::Behind(app.map(String::from), 0);
        let mail = format!("{}\n\nadd milk", starts_in("Mail"));
        assert_eq!(
            told(Works::InFront, true),
            "add milk",
            "in front of them, unless it hears otherwise"
        );
        assert_eq!(told(behind(Some("Mail")), false), format!("{BEHIND}\n\n{mail}"));
        assert_eq!(told(behind(Some("Mail")), false), "add milk");
        assert_eq!(told(behind(None), false), "add milk", "where its own last line went");
        assert_eq!(told(behind(Some("Mail")), false), mail);
        // It has done all of it in one reply, and was asked nothing meanwhile.
        assert_eq!(told(Works::Behind(Some("Mail".into()), 1), false), mail);
        assert_eq!(told(behind(Some("Mail")), true), format!("{BEHIND}\n\n{mail}"));
        assert_eq!(told(Works::InFront, false), format!("{IN_FRONT}\n\nadd milk"));
        let long = starts_in(&"Mail\n".repeat(40));
        assert!(!long.contains('\n') && long.len() < 300, "{long}");
    }

    /// They can switch it while a model works that was told the other.
    #[test]
    fn it_knows_whether_they_want_questions() {
        let mut kept = Kept::default();
        let mut told =
            |no_questions, starts| kept.before("open it".into(), None, None, no_questions, Works::InFront, starts);
        assert_eq!(told(false, true), "open it", "it may ask unless it hears otherwise");
        assert_eq!(told(true, false), "[no questions]\n\nopen it");
        assert_eq!(told(true, false), "open it");
        assert_eq!(
            told(true, true),
            "[no questions]\n\nopen it",
            "this one has just started"
        );
        assert_eq!(told(false, false), "[questions again]\n\nopen it");
        assert_eq!(told(false, false), "open it");
        assert_eq!(told(true, false), "[no questions]\n\nopen it");
        assert_eq!(told(false, true), "open it", "that one never heard of it");
        let both = Kept::default().before(
            "open it".into(),
            Some("- a".into()),
            Some("r_1".into()),
            true,
            Works::InFront,
            true,
        );
        assert_eq!(
            both,
            "[Dardo note] - a\n\n[Dardo note] This goes on by itself: r_1\n\n[no questions]\n\nopen it"
        );
    }
}
