//! The list of a session. Only here somebody reads whether Dardo works while they talk: everybody else asks whether
//! there is a list.

use std::rc::Rc;

use dardo_gate::early::of_words;
use dardo_kernel::noted::NoNotes;
use dardo_lines::LineId;
use dardo_list::{Helpers, Keeper, NoScouts};
use dardo_live::Listed;
use dardo_undo::{Became, Stays, Taken, TakesBack, Thing};
use futures_util::future::{LocalBoxFuture, ready};

use super::workplace::Workplace;

/// The one list of this session. `None`: Dardo begins when they are silent, as it always does for an app that is not of
/// this program.
pub fn of_session(place: &Workplace) -> Option<Listed> {
    let config = &place.config;
    (config.works_while_talking && place.terms.ours).then(|| {
        let keeper = Keeper::new(Helpers::default(), Rc::new(NoScouts), Rc::new(NoNotes), of_words);
        keeper.knows(config.words.list());
        Listed {
            keeper,
            back: Rc::new(NoWayBack),
            sentences: Rc::default(),
        }
    })
}

/// Until the app is asked to put something back: all of it stays as it is, and nobody may believe anything else.
struct NoWayBack;

impl TakesBack for NoWayBack {
    fn take_back<'a>(&'a self, lines: &'a [LineId]) -> LocalBoxFuture<'a, Vec<Taken>> {
        let stays = |line: &LineId| Taken {
            lines: vec![*line],
            what: Thing::Other,
            became: Became::Stuck(Stays::DidNotWork),
        };
        Box::pin(ready(lines.iter().map(stays).collect()))
    }
}

#[cfg(test)]
mod tests {
    use dardo_kernel::Config;
    use dardo_kernel::testing::ScriptedModel;
    use serde_json::json;

    use super::*;
    use crate::session::live::testing::{config, while_they_talk};
    use crate::session::testing::World;

    fn ours(config: Config) -> World {
        World::with(json!({}), ScriptedModel::new([""; 0]), config)
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn only_the_app_of_this_program_has_a_list_and_only_where_they_want_that() {
        for (world, has_one) in [
            (ours(config()), false),
            (World::from_outside(json!({}), while_they_talk()), false),
            (ours(while_they_talk()), true),
        ] {
            let list = of_session(&world.place);
            assert_eq!(list.is_some(), has_one);
            let is_new = |list: Listed| !list.keeper.is_open() && list.sentences.get() == 0;
            assert!(list.is_none_or(is_new));
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn nobody_believes_that_something_went_back() {
        let world = ours(while_they_talk());
        let list = of_session(&world.place).unwrap();
        let taken = list.back.take_back(&[7, 6]).await;
        let of: Vec<_> = taken.iter().flat_map(|taken| &taken.lines).collect();
        assert_eq!(of, [&7, &6], "it says so of every line");
        assert!(taken.iter().all(|taken| matches!(taken.became, Became::Stuck(_))));
    }
}
