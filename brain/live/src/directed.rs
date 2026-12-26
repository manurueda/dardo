//! Asks the Director whenever the list has something for it, mostly while they still talk. What it answers is on the list
//! line by line, and nobody waits for an answer that does not come.

use std::convert::Infallible;
use std::rc::Rc;
use std::time::Duration;

use dardo_director::{Director, Front, Lost, Now};
use dardo_kernel::job::unless;
use dardo_list::{Keeper, Line};
use futures_util::stream::LocalBoxStream;
use futures_util::{FutureExt, StreamExt};

use crate::desk::Desk;

/// Once they have finished, nobody waits longer than this for its next line. All their words go to one hand then, as they
/// do without a list, and that one needs about as long for its own first line.
const ANSWERS_WITHIN: Duration = Duration::from_millis(2500);

/// Asks the Director whenever the list has something for it, for as long as the conversation lives.
pub async fn directs(mut director: Box<dyn Director>, keeper: Rc<Keeper>, desk: Rc<dyn Desk>) -> Infallible {
    let _leaves = Leaves(&keeper);
    warms(&mut *director, &keeper).await;
    loop {
        // What waits already goes first: it would only wait longer until it is warm.
        match unless(keeper.question(), keeper.voice()).await {
            Ok(()) => warms(&mut *director, &keeper).await,
            Err(question) => {
                let front = in_front(&*desk);
                let answer = director.hears(Now {
                    front: &front,
                    entries: &question.entries,
                    sentences: &question.sentences,
                    refused: &question.refused,
                    finished: question.finished,
                });
                // They stop everything, or all their words go to one hand: then the rest of it is for nobody.
                let _ = unless(keeper.needs_no_answer(), passes_on(answer, &keeper)).await;
            }
        }
    }
}

/// A question may come soon. One that comes before this is over waits for it. But an answer that was dropped has to end
/// first, which can take a minute: once they have finished they wait no longer for that than for a line.
async fn warms(director: &mut dyn Director, keeper: &Keeper) {
    let mut warm = director.warm();
    while unless(keeper.silent_for(ANSWERS_WITHIN), &mut warm).await.is_err() {
        if keeper.question().now_or_never().is_some() {
            keeper.lost();
        }
    }
}

/// To the list: each line as soon as it is there, and then how the answer ended.
async fn passes_on(mut answer: LocalBoxStream<'_, Result<Line, Lost>>, keeper: &Keeper) {
    loop {
        match unless(keeper.silent_for(ANSWERS_WITHIN), answer.next()).await {
            Ok(Some(Ok(line))) => keeper.tells(line),
            Ok(None) => return keeper.answered(),
            Ok(Some(Err(_))) | Err(()) => return keeper.lost(),
        }
    }
}

/// What the user has in front of them. Nothing else of their screen is told.
fn in_front(desk: &dyn Desk) -> Front {
    Front {
        app: desk.front_app().unwrap_or_default(),
        // The desk cannot say yet whether what they type goes into a text.
        writes: false,
    }
}

/// The conversation can end in the middle of an answer. The list outlives it, and would wait for that for good.
struct Leaves<'a>(&'a Keeper);

impl Drop for Leaves<'_> {
    fn drop(&mut self) {
        self.0.lost();
    }
}
