//! The user chooses another model while this one is there.

use std::rc::Rc;

use dardo_kernel::{Conversation, Frame, ModelError, StreamTiming};
use futures_util::future::LocalBoxFuture;
use futures_util::stream::LocalBoxStream;
use tokio::sync::watch::{self, Receiver, Sender};

use super::*;
use crate::user::Request;

/// Goes on with whoever was chosen last, as the one of the program does.
struct Follows {
    model: Rc<ScriptedModel>,
    chosen: Receiver<Rc<ScriptedModel>>,
}

impl Conversation for Follows {
    fn name(&self) -> &str {
        self.model.name.get()
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        self.model.ready()
    }

    fn renew(&mut self) -> bool {
        let is_another = self.chosen.has_changed().unwrap();
        self.model = self.chosen.borrow_and_update().clone();
        is_another
    }

    fn changed(&self) -> LocalBoxFuture<'static, ()> {
        let mut chosen = self.chosen.clone();
        Box::pin(async move { chosen.changed().await.unwrap() })
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        self.model.ask(text, images, timing)
    }
}

/// A mind with the first one, and what chooses another.
fn follows(world: &World, first: &Rc<ScriptedModel>) -> (Mind, Sender<Rc<ScriptedModel>>) {
    let (choose, chosen) = watch::channel(first.clone());
    let model = Follows {
        model: first.clone(),
        chosen,
    };
    let tools = world.tools(unbounded_channel().0);
    let thinking = Thinking::new(world.desk.clone());
    let mind = Mind::new(
        Box::new(model),
        tools,
        world.eyes(),
        world.online.clone(),
        thinking,
        STEPS,
    );
    (mind, choose)
}

async fn asks(mind: &mut Mind, words: &str, goes_on: bool) {
    let request = Request {
        words: words.into(),
        goes_on,
        interrupted: None,
    };
    mind.history.tell(format!("[the user said] {words}"));
    mind.carry_out(None, Some(&request), true, &SetOnce::new_with(Some(())))
        .await;
}

#[tokio::test(start_paused = true)]
async fn whoever_they_choose_while_nothing_goes_on_stands_ready_for_the_next_order() {
    let world = World::new();
    let [first, second] = ["DONE One.", "DONE Two."].map(|reply| ScriptedModel::new([reply]));
    let (mut mind, choose) = follows(&world, &first);
    let chooses = async {
        sleep(Duration::from_millis(100)).await;
        assert_eq!((first.readied.get(), second.readied.get()), (1, 0));
        choose.send_replace(second.clone());
        sleep(Duration::from_millis(1)).await;
        assert_eq!(
            (first.readied.get(), second.readied.get()),
            (1, 1),
            "nobody has asked it anything yet"
        );
    };
    let _ = join(timeout(Duration::from_secs(1), mind.rest(false)), chooses).await;
    asks(&mut mind, "press accept", false).await;
    assert_eq!((first.turns(), second.turns()), (0, 1));
    assert_eq!(world.desk.news.take(), [says("Two.")]);
}

/// No step of an order is thought by another one than the step before it.
#[tokio::test(start_paused = true)]
async fn what_is_under_way_ends_with_the_one_that_it_began_with() {
    let world = World::new();
    world.desk.takes.set(Duration::from_secs(1));
    let first = ScriptedModel::new(["press tab\n", "DONE One.", "DONE And that."]);
    let second = ScriptedModel::new(["DONE Two."]);
    let (mut mind, choose) = follows(&world, &first);
    let chooses = async {
        sleep(Duration::from_millis(500)).await;
        assert_eq!(first.turns(), 1, "it is at the first step");
        choose.send_replace(second.clone());
    };
    join(asks(&mut mind, "fill it in", false), chooses).await;
    assert_eq!((first.turns(), second.turns()), (2, 0));
    // What they add to it is about the same.
    asks(&mut mind, "and that too", true).await;
    assert_eq!((first.turns(), second.turns()), (3, 0));
    asks(&mut mind, "press accept", false).await;
    assert_eq!((first.turns(), second.turns()), (3, 1));
}
