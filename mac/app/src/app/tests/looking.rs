//! They look at the steps of what Dardo does. On the way there their hand stops it, and it goes on once they have looked.

use dardo_hands::Stops;
use dardo_stage::Waits;

use super::yielding::pass;
use super::*;

const STOP: &str = "computer.input.nack";
const GO_ON: &str = "input.go_on";

impl World {
    /// It is at the second step of a long request.
    async fn at_a_list(self) -> World {
        self.label("Working").await;
        let steps = ["Find the invoice", "Write it to Ana"];
        self.say("plan.updated", json!({"steps": steps, "done": 1})).await;
        self.brain().heard();
        self
    }

    /// They move the pointer, and the brain says that it has stopped.
    async fn moves(&self) {
        self.mac.moves_the_pointer();
        settle().await;
        self.label("Paused").await;
    }

    /// Whether the pointer is on the bar or on its list, from now on and for so long.
    async fn over(&self, is_on: bool, ms: u64) {
        self.touch(Touch::Over(is_on.then_some(Waits::Steps))).await;
        pass(self, ms).await;
    }

    /// What the brain heard since the last time.
    fn was_told(&self) -> Vec<&'static str> {
        self.brain().heard().iter().map(ClientEvent::kind).collect()
    }

    fn heeds(&self) -> Stops {
        self.mac.guard().stops.get()
    }
}

/// Also while Live listens, as it does unless they have turned that off.
#[tokio::test(flavor = "local", start_paused = true)]
async fn it_goes_on_by_itself_once_they_have_looked_at_its_steps() {
    for world in [World::ready().await, World::hearing().await] {
        let world = world.at_a_list().await;
        world.moves().await;
        assert_eq!((world.was_told(), world.heeds()), (vec![STOP], Stops::AllButMotion));
        pass(&world, 300).await;
        world.over(true, 3000).await;
        world.over(false, 500).await;
        assert_eq!(world.was_told(), [""; 0], "their hand is still on its way");
        pass(&world, 300).await;
        assert_eq!((world.was_told(), world.heeds()), (vec![GO_ON], Stops::Nothing));
        world.label("Thinking").await;
        pass(&world, 5000).await;
        assert_eq!(world.was_told(), [""; 0], "once for each stop");
    }
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_waits_until_the_pointer_lies_still() {
    let world = World::ready().await.at_a_list().await;
    world.moves().await;
    world.over(true, 1000).await;
    world.over(false, 0).await;
    world.brain().heard();
    for x in 0..10 {
        world.mac.desk.point(Point::new(f64::from(x), 90.0));
        pass(&world, 300).await;
    }
    assert_eq!(world.was_told(), [""; 0]);
    pass(&world, 800).await;
    assert_eq!(world.was_told(), [GO_ON]);
}

#[tokio::test(flavor = "local", start_paused = true)]
async fn it_stays_stopped_when_they_do_anything_else() {
    let does = [
        "nothing",
        "comes late",
        "clicks",
        "presses Esc",
        "types something",
        "is asked something",
        "reads that it rests",
    ];
    for what in does {
        let world = World::ready().await.at_a_list().await;
        world.moves().await;
        pass(&world, if what == "comes late" { 1100 } else { 200 }).await;
        world.over(true, 2000).await;
        world.brain().heard();
        match what {
            "clicks" => {
                world.mac.touch(Takeover::Interrupt);
                settle().await;
                assert_eq!(world.was_told(), [""; 0], "it has stopped already");
            }
            "presses Esc" => world.escape(None).await,
            "types something" => world.wish(Wish::Ask("What time is it?".into())).await,
            "is asked something" => {
                let asks = json!({"confirm_id": "1", "summary": "Send it?", "countdown_s": 60.0});
                world.say("confirm.request", asks).await;
            }
            "reads that it rests" => world.label("Listening").await,
            _ => {}
        }
        world.over(false, 9000).await;
        let went_on = world.was_told().contains(&GO_ON);
        assert_eq!(went_on, what == "nothing", "who {what}");
        assert_ne!(world.heeds(), Stops::AllButMotion, "who {what}");
    }
}

/// The click stops it when the button goes down, and the bar hears of the press when it comes up.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_press_on_the_bar_lets_it_go_on_at_once() {
    for touch in [Touch::OpenPlan, Touch::DismissPlan] {
        let world = World::ready().await.at_a_list().await;
        world.over(true, 2000).await;
        world.mac.touch(Takeover::Interrupt);
        settle().await;
        world.label("Paused").await;
        world.touch(touch).await;
        assert_eq!(world.was_told(), [STOP, GO_ON]);
    }
}

/// A hand that comes to rest somewhere else wants the Mac.
#[tokio::test(flavor = "local", start_paused = true)]
async fn whoever_does_not_go_to_the_bar_has_the_mac() {
    let world = World::ready().await.at_a_list().await;
    world.moves().await;
    pass(&world, 1200).await;
    assert_eq!((world.was_told(), world.heeds()), (vec![STOP], Stops::Nothing));
}

/// A press on the bar is no stop, and Esc is one, however soon it comes after that or before it.
#[tokio::test(flavor = "local", start_paused = true)]
async fn esc_stops_it_also_within_a_second_of_a_press_on_the_bar() {
    let world = World::ready().await.at_a_list().await;
    world.over(true, 2000).await;
    world.mac.touch(Takeover::Interrupt);
    settle().await;
    world.label("Paused").await;
    world.touch(Touch::OpenPlan).await;
    assert_eq!(world.was_told(), [STOP, GO_ON]);
    world.label("Working").await;
    pass(&world, 500).await;
    world.escape(Some(Takeover::Interrupt)).await;
    world.label("Paused").await;
    pass(&world, 5000).await;
    assert_eq!(world.was_told(), [STOP], "half a second after the press");

    let world = World::ready().await.at_a_list().await;
    world.over(true, 2000).await;
    world.escape(Some(Takeover::Interrupt)).await;
    world.label("Paused").await;
    pass(&world, 500).await;
    world.touch(Touch::OpenPlan).await;
    pass(&world, 5000).await;
    assert_eq!(world.was_told(), [STOP], "half a second before it");
}
