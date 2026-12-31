//! Whether money can go out a second time for the same thing. With "Payments" on, the next payment goes by itself: but not
//! once more for what is paid as far as anybody knows, when a model presses twice or they say it all again.

use dardo_lines::Element;
use dardo_protocol::Payment;

use crate::dictated::words;
use crate::shop::is_the_same_shop;
use crate::spoken::plain;
use crate::still::is_still;
use crate::sum::pays_for;
use crate::total::is_worth;

/// What was pressed to pay before, for this or for something else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Earlier {
    /// If anybody knows it, and it was no text.
    pub button: Option<Element>,
    /// What they were told that goes out by it.
    pub payment: Payment,
    pub came: Came,
    pub wanted: Wanted,
}

/// What came of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Came {
    /// It was refused, as the model has read, and that can be wrong. Or it was a text that told somebody to pay.
    Nothing,
    /// Nobody knows.
    Unknown,
    /// It is paid, as the model has read.
    Paid,
}

/// What they want now, beside what that one was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// Something else, as far as their words say.
    Else,
    /// More of it: "pay the two bills", and "pay the rest" after that.
    More,
    /// Nearly the same words. "Pay the gas bill" after "pay the water bill" can be another one, and "get me the ticket" after
    /// "buy the ticket" is none.
    Alike,
    /// The same once more: "try again".
    Again,
    /// Their very words once more. So it is the same also where the page has another name for who gets it.
    Same,
}

impl Earlier {
    /// `now`, which goes out by `on`, can be the same. In one request only another sum says that it is not: "Buy now" and
    /// "Complete booking" can be two steps, and a shop sends them to another page to pay. Where they say it all once more
    /// the sum does not say it either: a ticket costs more an hour later.
    pub(crate) fn may_be(&self, on: Option<&Element>, now: &Payment) -> bool {
        let sums = self.payment.amount.as_deref().zip(now.amount.as_deref());
        let is_as_much = sums.map(|(then, now)| is_worth(then, now));
        let costs_else = is_as_much == Some(false);
        match (self.wanted, self.came) {
            _ if self.wanted != Wanted::Same && self.names_another(on, now) => false,
            // Whoever sells it, and whatever it costs there.
            (Wanted::Again | Wanted::Same, _) => true,
            (Wanted::Alike, _) => !costs_else || !self.is_for_another(on, now),
            (Wanted::More, _) | (_, Came::Unknown) => !costs_else,
            (Wanted::Else, _) => {
                (is_as_much == Some(true) || self.is_called(on) && !costs_else) && !self.is_for_another(on, now)
            }
        }
    }

    fn is_called(&self, on: Option<&Element>) -> bool {
        self.button
            .as_ref()
            .zip(on)
            .is_some_and(|(then, now)| is_still(then, now))
    }

    /// Each of the two says itself who gets it: "Pay €20 to Ana" and "Pay €20 to Theo".
    fn names_another(&self, on: Option<&Element>, now: &Payment) -> bool {
        let named = |on: Option<&Element>, payment: &Payment| {
            let (name, who) = (plain(on?.name()), plain(payment.to.as_deref()?));
            name.contains(&who).then_some(who)
        };
        let share_one = |one: &str, other: &str| words(one).any(|word| words(other).any(|it| it == word));
        let both = named(self.button.as_ref(), &self.payment).zip(named(on, now));
        both.is_some_and(|(then, now)| !share_one(&then, &now))
    }

    /// Their shops or their names say that they are for two things.
    fn is_for_another(&self, on: Option<&Element>, now: &Payment) -> bool {
        let what = |on: Option<&Element>| pays_for(on?.name());
        let shops = self.payment.to.as_deref().zip(now.to.as_deref());
        let things = what(self.button.as_ref()).zip(what(on));
        shops.is_some_and(|(then, now)| !is_the_same_shop(Some(now), Some(then)))
            || things.is_some_and(|(then, now)| then != now)
    }
}
