//! How much of the user's plan with Claude is used, in words.

use dardo_app::{Used, View};
use dardo_language::limits::Texts;
use dardo_language::texts;
use dardo_protocol::brain::Limit;

use crate::clock::Clock;
use crate::own::Own;
use crate::page::{Count, Plan, Tally};

/// Of the week.
const WEEK: u32 = 7 * 24;

/// What stands beside the icon, and what that means. `clock`: asked only when there is
/// something.
pub fn beside_the_icon(view: &View, clock: impl FnOnce() -> Clock) -> Option<(String, String)> {
    let Used::So(limit) = view.used else { return None };
    let texts = &texts(view.shown_in).limits;
    let percent = texts.percent(&limit.percent.to_string());
    Some((percent, in_words(&limit, texts, &clock())))
}

/// In the panel, of whoever's plan it is. The words have no room there: they are for the pointer, and for who hears it.
pub fn used_now(view: &View, own: &Own) -> Option<Tally> {
    let Used::So(limit) = view.used else { return None };
    let texts = &texts(view.shown_in).limits;
    let percent = Count {
        number: texts.percent(&limit.percent.to_string()),
        of: "",
    };
    let plan = Plan {
        percent: limit.percent,
        renews: texts.renews,
        at: own.clock.at(limit.until),
    };
    Some(Tally {
        counts: vec![percent],
        plan: Some(plan),
        heard: in_words(&limit, texts, &own.clock),
        ..Tally::default()
    })
}

/// "Claude usage: 94% of this week, until Monday 07:00".
fn in_words(limit: &Limit, texts: &Texts, clock: &Clock) -> String {
    let (percent, until) = (limit.percent.to_string(), clock.until(limit.until));
    match limit.hours {
        WEEK => texts.of_the_week(&percent, &until),
        hours => texts.of_hours(hours.into(), &percent, &until),
    }
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::*;
    use crate::testing::samples::{NOW, THURSDAY, own, ready, used_until, used_up};

    /// Beside the icon and for the pointer there, and in the panel and for the pointer
    /// there.
    fn shown(view: &View) -> [String; 5] {
        let mut own = own();
        own.clock.language = view.shown_in;
        let (beside, words) = beside_the_icon(view, || own.clock).unwrap();
        let Tally {
            counts, plan, heard, ..
        } = used_now(view, &own).unwrap();
        let [Count { number, of: "" }] = &counts[..] else {
            panic!("only how much: {counts:?}")
        };
        let Plan { percent, renews, at } = plan.unwrap();
        assert_eq!(
            view.used,
            Used::So(Limit {
                percent,
                ..limit_of(view)
            })
        );
        [beside, words, number.clone(), format!("{renews}, {at}"), heard]
    }

    fn limit_of(view: &View) -> Limit {
        let Used::So(limit) = view.used else { panic!("no limit") };
        limit
    }

    #[test]
    fn it_says_which_limit_it_is_and_when_that_begins_anew() {
        // It is Tuesday, 15:04.
        let words = "Claude usage: 94% of this week, until Monday 07:00";
        assert_eq!(
            shown(&used_up(94)),
            ["94%", words, "94%", "Renews, Monday at 07:00", words]
        );
        let limit = Limit {
            hours: 5,
            percent: 61,
            until: NOW + 7200.0,
        };
        let hours = View {
            used: Used::So(limit),
            ..ready()
        };
        let words = "Claude usage: 61% of these 5 hours, until 17:04";
        assert_eq!(shown(&hours), ["61%", words, "61%", "Renews, At 17:04", words]);
    }

    #[test]
    fn it_is_in_the_language_of_the_windows() {
        let view = View {
            shown_in: Written::of("es"),
            ..used_until(94, THURSDAY)
        };
        let words = "Uso de Claude: 94 % de esta semana, hasta el jueves a las 9:30";
        assert_eq!(
            shown(&view),
            ["94 %", words, "94 %", "Se renueva, El jueves a las 9:30", words]
        );
    }

    #[test]
    fn nothing_is_said_of_what_nobody_knows() {
        for used in [Used::Unknown, Used::NoPlan] {
            let view = View { used, ..ready() };
            let beside = beside_the_icon(&view, || panic!("nobody has to know what time it is"));
            assert!(beside.is_none() && used_now(&view, &own()).is_none());
        }
    }
}
