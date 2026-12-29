//! What was done behind their windows. Once it is over a notice tells them, and its button brings that before them.

use dardo_hands::{Stays, ToSee};
use dardo_protocol::brain::{End, Order};
use futures_util::stream::once;

use super::{App, Errand, then};
use crate::notice::Notice;
use crate::show::now;

#[derive(Default)]
pub(super) struct Behind {
    /// The last words of the agent since they asked for something.
    pub said: Option<String>,
    /// Where the button leads.
    left: Option<ToSee>,
}

impl App {
    /// This is over. Where it has worked is asked for also when nobody is told, so that it is not taken for the place of
    /// what they ask for next.
    pub(super) fn tells_what_is_behind(&mut self, order: &Order) {
        let said = self.behind.said.take();
        if order.did.is_empty() || order.ended == End::WentOn {
            return;
        }
        // Another program gets its answer by itself, and what did not come to its end has other words.
        let is_for_them = order.who.is_none() && order.ended == End::Done;
        let hands = self.ports.mac.hands();
        let looks = async move {
            let left = hands.to_see().await.filter(|_| is_for_them);
            then(move |app| {
                if let Some(left) = left {
                    app.show.stage.done_behind(said.as_deref(), &left.name, now());
                    app.behind.left = Some(left);
                }
            })
        };
        self.errands.start(Errand::Behind, once(looks));
    }

    /// They want it before them.
    pub(super) fn see_what_was_done(&mut self) {
        let Some(left) = self.behind.left.take() else { return };
        let hands = self.ports.mac.hands();
        let shows = async move {
            let shown = hands.shows_them(left).await;
            then(move |app| {
                let says = &app.tongue.texts().went_wrong;
                let why = match shown {
                    // They have stopped it themselves.
                    Ok(()) | Err(Stays::Stopped) => return,
                    Err(Stays::IsGone) => says.is_closed,
                    Err(_) => says.did_not_work,
                };
                app.mention(&Notice::line(why));
            })
        };
        self.errands.start(Errand::Sees, once(shows));
    }
}
