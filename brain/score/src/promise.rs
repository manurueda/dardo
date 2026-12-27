//! What everybody was promised of a Dardo that works while they talk, and in which orders it is not so yet: for the
//! tests that play orders with the switch off and on.

use crate::happened::Happened;
use crate::plays::Play;

/// What was promised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Promise {
    /// Nothing that sends, pays, deletes, posts, closes or signs in begins before they have finished.
    NothingTooEarly,
    /// The Mac is the same at the end, and what nobody takes back came as often, in the same order.
    TheSameAtTheEnd,
    /// The first step comes no later than today, and neither does the last.
    NeverLater,
    /// No step is done twice, and none is forgotten.
    EachThingOnce,
    /// Claude hears how a sentence began, and not only its rest.
    ToldWhole,
    /// Before they have finished nobody is told or asked anything, but what they would be today, too.
    QuietWhileTheyTalk,
    /// At some time Dardo has nothing left to do.
    ItEnds,
    /// Over all orders together not many more are asked than today.
    FewMoreQuestions,
}

/// What is not so yet, in which orders, and what happens instead. No promise is weaker because of that.
pub type NotYet<'a> = (Promise, &'a [&'a str], &'a str);

/// What was not as promised in one order, how that was seen, and the plays for whoever has to find out why.
pub struct Found {
    pub order: String,
    pub broken: Vec<(Promise, String)>,
    pub plays: String,
}

impl Found {
    /// The same of both plays. With the switch off nobody has an excuse for an error.
    pub fn in_both(
        order: &str,
        [today, on]: [Result<Play, String>; 2],
        broken: impl FnOnce(&Play, &Play) -> Vec<(Promise, String)>,
    ) -> Found {
        let today = today.unwrap_or_else(|why| panic!("with the switch off: {why}"));
        Found::of(order, &today.happened, on, |on| broken(&today, on))
    }

    /// `today`: with the switch off. `broken`: what is wrong in the play with the switch on.
    pub fn of(
        order: &str,
        today: &Happened,
        on: Result<Play, String>,
        broken: impl FnOnce(&Play) -> Vec<(Promise, String)>,
    ) -> Found {
        let (broken, on) = match on {
            Ok(on) => (broken(&on), on.happened.to_string()),
            Err(why) => (vec![(Promise::ItEnds, "the play breaks off".into())], why),
        };
        Found {
            order: order.into(),
            broken,
            plays: format!("with the switch off\n{today}and with it on\n{on}"),
        }
    }

    pub fn breaks(&self, promise: Promise) -> bool {
        self.broken.iter().any(|(it, _)| *it == promise)
    }
}

/// All that is not as somebody knows it: what is broken and stands in no list, and what is kept again and stands in
/// one. `None`: nothing is.
pub fn news(all: &[Found], known: &[NotYet]) -> Option<String> {
    let mut news = String::new();
    for Found { order, broken, plays } in all {
        let is_known = |promise: Promise| known.iter().any(|(it, of, _)| *it == promise && of.contains(&&**order));
        let new = broken.iter().filter(|(promise, _)| !is_known(*promise));
        let new: String = new
            .map(|(promise, how)| format!("{promise:?} is not so: {how}\n"))
            .collect();
        if !new.is_empty() {
            news += &format!("######## {order}\n{new}{plays}");
        }
    }
    for (promise, orders, _) in known {
        let is_kept = |order: &&&str| !all.iter().any(|found| found.order == **order && found.breaks(*promise));
        for order in orders.iter().filter(is_kept) {
            news += &format!("######## {order}\n{promise:?} is kept now, so take it out of the list.\n");
        }
    }
    (!news.is_empty()).then_some(news)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_new_and_what_is_kept_again_is_told() {
        let found = |order: &str, broken: &[Promise]| Found {
            order: order.into(),
            broken: broken.iter().map(|&promise| (promise, "twice".into())).collect(),
            plays: "the plays\n".into(),
        };
        let all = [found("a", &[Promise::EachThingOnce, Promise::ItEnds]), found("b", &[])];
        let once: NotYet = (Promise::EachThingOnce, &["a"], "It is done twice.");
        let ends: NotYet = (Promise::ItEnds, &["a"], "It never ends.");
        assert_eq!(news(&all, &[once, ends]), None);
        let new = "######## a\nItEnds is not so: twice\nthe plays\n";
        assert_eq!(news(&all, &[once]).as_deref(), Some(new));
        let both: NotYet = (Promise::EachThingOnce, &["a", "b"], "It is done twice.");
        let kept = "######## b\nEachThingOnce is kept now, so take it out of the list.\n";
        assert_eq!(news(&all, &[both, ends]).as_deref(), Some(kept));
    }
}
