//! The buttons under what did not work. A model writes most of them, so whoever carries out what one stands for reads
//! those words, and the gate only what the user had asked for: a press says yes to nothing, and brings no leave that
//! their own words had not given.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use dardo_gate::may_answer;
use dardo_kernel::redact::redact;
use dardo_live::{MOST_WAYS, Way};
use dardo_protocol::{Origin, Way as Button};
use dardo_providers::Where;
use dardo_speech::{is_cancel, is_mute, is_stop};
use dardo_text::text::{on_one_line, squash};
use dardo_text::unicode::lower_without_marks;

use super::asked::{Asked, Cause, Open};
use super::instant::Instant;
use super::planning::{NOT_TWICE, Wanted};
use super::workplace::Workplace;

/// Under the last two cards.
const MOST: usize = 2 * MOST_WAYS;
/// Of what did not work, for whoever goes on with it, in characters.
const MAX_FAILED: usize = 600;

/// What stands on a button, and what they want who press it.
#[derive(Clone)]
pub struct Offered {
    says: String,
    order: String,
    /// `None`: Dardo does this by itself, and it has nothing to do with what they had asked for.
    failed: Option<Rc<Failed>>,
    /// An earlier card has a button with the same order, and nobody knows which of the two they pressed.
    or: Option<Rc<Failed>>,
}

/// The request that did not work.
struct Failed {
    cause: Cause,
    /// What was pressed to pay for it.
    open: Open,
    /// For whoever goes on.
    what: String,
}

impl Offered {
    pub fn order(&self) -> &str {
        &self.order
    }

    pub fn wanted(&self) -> Wanted {
        let wanted = Wanted::new(self.order.clone(), Origin::Model);
        let Some(failed) = self.failed.as_deref() else {
            return wanted;
        };
        if let Some(earlier) = self.or.as_deref() {
            return earlier.or(failed, &self.says, wanted);
        }
        let Failed { cause, open, what } = failed;
        let hint = match &cause.order {
            Some(_) => format!(
                "The user had asked for {:?}, and that did not work: {what} Under it they pressed {:?}. A model wrote \
                 that button and what it stands for, which is this request, so it gives you no leave for anything that \
                 they had not asked for. {NOT_TWICE}",
                cause.task, self.says
            ),
            None => format!("This did not work a moment ago: {what} They want it once more. {NOT_TWICE}"),
        };
        Wanted {
            cause: Some(cause.clone()),
            hint: Some(hint),
            open: Some(open.clone()),
            ..wanted
        }
    }

    /// The number of the request that did not work.
    pub fn request(&self) -> Option<u64> {
        self.failed.as_ref()?.cause.asked.request()
    }

    /// What the gate hears of it when they say it.
    pub fn in_their_words(&self) -> &str {
        self.failed
            .as_ref()
            .map_or(&self.order, |failed| failed.cause.asked.words())
    }
}

impl Failed {
    /// What they may without a question is the same for both.
    fn is_as(&self, other: &Failed) -> bool {
        let [ours, theirs] = [self, other].map(|it| it.cause.asked.clone().of_request(None));
        ours == theirs && self.cause.task == other.cause.task
    }

    /// They pressed a button under this one or under the `later`. What they gave leave for in the one is none for the
    /// other, so there is none. What was pressed to pay for either of them is known.
    fn or(&self, later: &Failed, says: &str, wanted: Wanted) -> Wanted {
        let mut open = self.open.clone();
        open.takes_up(&later.open);
        let [first, last] = [self, later].map(|it| format!("{:?} ({})", it.cause.task, it.what));
        let hint = format!(
            "They pressed {says:?} under one of two requests that did not work, and nobody knows under which: {first} \
             or {last}. Ask them, unless the screen tells you. {NOT_TWICE}"
        );
        Wanted {
            hint: Some(hint),
            open: Some(open),
            ..wanted
        }
    }
}

/// Those that they can still see, or have just seen, the last ones at the end.
#[derive(Default)]
pub struct Ways {
    offered: RefCell<Vec<Offered>>,
    /// In the open conversation, once the last ones were there.
    since: Cell<Since>,
}

/// What the user has done since then.
#[derive(Clone, Copy, Default, PartialEq)]
enum Since {
    #[default]
    Nothing,
    BegunToTalk,
    Said,
}

impl Ways {
    /// The buttons under what did not work now, the likelier one first. The ones before them stay on their own card.
    /// `failed`: what the next one has to know of it.
    pub fn offers(&self, ways: Vec<Way>, failed: &str, asked: &Asked, place: &Workplace) -> Vec<Button> {
        // Nobody presses for another program, or for what went on by itself.
        let Some(cause) = asked.once_more() else {
            return vec![];
        };
        let what = on_one_line(&redact(failed), MAX_FAILED);
        let open = asked.leaves_open();
        // Whatever they have said since took the cards before this one away.
        if self.since.get() == Since::Said {
            self.are_gone();
        }
        let mut buttons: Vec<Button> = vec![];
        for way in ways {
            let Some((button, cause)) = button(way, &cause, place) else {
                continue;
            };
            // Whoever says it means one of them.
            if buttons.iter().any(|there| sounds_like(&there.says, &button.says)) || buttons.len() >= MOST_WAYS {
                continue;
            }
            let failed = cause.map(|cause| Failed {
                cause,
                open: open.clone(),
                what: what.clone(),
            });
            self.offered.borrow_mut().push(Offered {
                says: button.says.clone(),
                order: button.order.clone(),
                failed: failed.map(Rc::new),
                or: None,
            });
            buttons.push(button);
        }
        let mut offered = self.offered.borrow_mut();
        let old = offered.len().saturating_sub(MOST);
        offered.drain(..old);
        self.since.set(Since::Nothing);
        buttons
    }

    /// The one with this order, when they press it. A model can write the same under two requests.
    pub fn pressed(&self, order: &str) -> Option<Offered> {
        let order = squash(order);
        let offered = self.offered.borrow();
        let mut all = offered.iter().rev().filter(|it| squash(&it.order) == order);
        let last = all.next()?.clone();
        let is_another = |it: &Rc<Failed>| last.failed.as_ref().is_some_and(|last| !last.is_as(it));
        let or = all.filter_map(|it| it.failed.clone()).find(is_another);
        Some(Offered { or, ..last })
    }

    /// The one with these words, when they say or type them.
    pub fn said(&self, words: &str) -> Option<Offered> {
        self.last(|it| sounds_like(&it.says, words))
    }

    fn last(&self, is_it: impl Fn(&Offered) -> bool) -> Option<Offered> {
        self.offered.borrow().iter().rev().find(|it| is_it(it)).cloned()
    }

    /// They begin to talk in the open conversation, and by that the cards go. Only what they say now can be about them.
    pub fn talks(&self) {
        if self.since.replace(Since::BegunToTalk) == Since::Said {
            self.are_gone();
        }
    }

    /// They have said something there.
    pub fn is_said(&self) {
        if self.since.get() == Since::BegunToTalk {
            self.since.set(Since::Said);
        }
    }

    /// They want something else, or have put the cards away.
    pub fn are_gone(&self) {
        self.offered.borrow_mut().clear();
    }
}

/// With the cause of what it does. `None`: it is none for this app, or for this request.
fn button(way: Way, failed: &Cause, place: &Workplace) -> Option<(Button, Option<Cause>)> {
    let texts = place.texts();
    let says = &texts.went_wrong;
    let settings = |says: &str| {
        // Another app shows no settings of Dardo.
        let has_settings = matches!(place.config.choose_in, Where::Settings(_));
        let button = Button {
            says: says.into(),
            order: texts.learn.opens_the_settings().into(),
            icon: Some("settings".into()),
        };
        has_settings.then_some((button, None))
    };
    match way {
        Way::Again => {
            let button = Button {
                says: says.repeat.into(),
                order: failed.title().into(),
                icon: Some("again".into()),
            };
            Some((button, Some(failed.clone())))
        }
        Way::Another => settings(says.another_ai),
        Way::Settings => settings(says.open_settings),
        Way::Written { says, order, icon } => {
            if !may_stand(&says, &order, failed, place) {
                return None;
            }
            let cause = failed.clone().done_so(&order);
            let icon = Some(icon).filter(|icon| !icon.is_empty());
            Some((Button { says, order, icon }, Some(cause)))
        }
    }
}

/// Whether a model may write this on a button. Not what they can say to a question, to stop something or to the card
/// itself, and not what goes further than they had asked for.
fn may_stand(says: &str, order: &str, failed: &Cause, place: &Workplace) -> bool {
    let is_taken = |words: &str| may_answer(words) || is_stop(words) || is_cancel(words) || is_mute(words);
    let is_for_the_card = Instant::read(says, None, false, place).is_some_and(|it| it.is_for_what_stays());
    ![says, order]
        .into_iter()
        .any(|words| is_taken(words) || !failed.asked.allows(words))
        && !is_for_the_card
}

/// Nobody says the capital letters and the marks.
fn sounds_like(button: &str, words: &str) -> bool {
    let plain = |words: &str| {
        let words = lower_without_marks(words);
        squash(&words.replace(|c: char| !c.is_alphanumeric(), " "))
    };
    plain(button) == plain(words)
}

#[cfg(test)]
mod tests {
    use dardo_gate::AskedFor;
    use dardo_language::Written;
    use dardo_text::text::len;
    use serde_json::json;

    use super::*;
    use crate::session::testing::World;

    fn asked(words: &str) -> Rc<Asked> {
        Asked::once(Cause::request(words.into()))
    }

    fn in_another(words: &str) -> Vec<Way> {
        let another = Way::Written {
            says: "Another file".into(),
            order: format!("{words}, in another file"),
            icon: String::new(),
        };
        vec![Way::Again, another]
    }

    #[tokio::test(flavor = "local")]
    async fn each_card_has_its_own_buttons() {
        let world = World::planning(json!({}), [""; 0]).0;
        let ways = &world.place.client.ways;
        let fails = |words: &str| ways.offers(in_another(words), "It is gone.", &asked(words), &world.place);
        let [letter, bill, photo] = ["find the letter", "find the bill", "find the photo"];
        let there = |order: &str| ways.pressed(order).is_some_and(|way| way.order() == order);
        for words in [letter, bill] {
            let icons: Vec<_> = fails(words).into_iter().map(|button| button.icon).collect();
            assert_eq!(icons, [Some("again".into()), None]);
        }
        assert!(there(letter) && there(bill) && there("find the letter, in another file"));
        assert_eq!(
            ways.said("repeat!").unwrap().order(),
            bill,
            "the last one, when two have the same words"
        );
        fails(photo);
        assert!(!there(letter) && there(bill) && there(photo));
        ways.are_gone();
        assert!(ways.said("Repeat").is_none() && !there(photo));
    }

    /// A model can write the same on two cards. Nobody knows under which of them they pressed, so it brings the leave of
    /// neither, and whoever goes on hears of both.
    #[tokio::test(flavor = "local")]
    async fn a_press_that_two_cards_can_mean_brings_no_leave() {
        let world = World::planning(json!({}), [""; 0]).0;
        let ways = &world.place.client.ways;
        let order = "Do the same with another photo";
        let fails = |words: &str| {
            let another = Way::Written {
                says: "Another photo".into(),
                order: order.into(),
                icon: String::new(),
            };
            let buttons = ways.offers(vec![another], "It is gone.", &asked(words), &world.place);
            assert_eq!(buttons.len(), 1, "{words}");
        };
        let [ana, theo] = ["send the photo to Ana", "delete the photo of Theo"];
        fails(ana);
        fails(theo);
        let wanted = ways.pressed(order).unwrap().wanted();
        assert!(wanted.cause.is_none(), "{:?}", wanted.cause);
        let hint = wanted.hint.unwrap();
        assert!(hint.contains(ana) && hint.contains(theo), "{hint}");
        // With what they have said in between the first card has gone.
        ways.are_gone();
        fails(ana);
        ways.talks();
        ways.is_said();
        fails(theo);
        let cause = ways.pressed(order).unwrap().wanted().cause.unwrap();
        assert_eq!(cause.task, theo);
    }

    /// They read what did not work, and nobody there can press for them.
    #[tokio::test(flavor = "local")]
    async fn what_somebody_else_asked_for_has_no_button() {
        let world = World::planning(json!({}), [""; 0]).0;
        for asked in [
            AskedFor::by_a_program("Claude"),
            AskedFor::by_itself(),
            AskedFor::default(),
        ] {
            let cause = Cause {
                task: "find the bill".into(),
                asked,
                ..Cause::default()
            };
            let ways = &world.place.client.ways;
            let buttons = ways.offers(
                in_another("find the bill"),
                "It is gone.",
                &Asked::once(cause),
                &world.place,
            );
            assert!(buttons.is_empty(), "{buttons:?}");
        }
    }

    /// Somebody says them, and something may wait for an answer.
    #[test]
    fn the_words_of_dardo_are_no_answer_in_any_language() {
        for language in Written::all() {
            let says = &language.texts().went_wrong;
            let all = [says.repeat, says.another_ai, says.open_settings];
            for (nth, words) in all.into_iter().enumerate() {
                let is_taken = may_answer(words) || is_stop(words) || is_cancel(words) || is_mute(words);
                assert!(!is_taken && len(words) <= 24, "{words}");
                assert!(!all[..nth].iter().any(|other| sounds_like(other, words)), "{words}");
            }
        }
    }
}
