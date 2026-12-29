//! A pen draws in one window, and is lifted wherever it stops.

use super::*;

/// 200 points to the right.
fn line() -> Vec<Point> {
    (0..=200).map(|x| INSIDE.moved(f64::from(x), 0.0)).collect()
}

fn dots(at: &[Point]) -> Action {
    Action::Trace(at.iter().map(|at| vec![*at]).collect())
}

/// Where the button went up.
fn lifted(sent: &[(Input, To)]) -> Vec<Point> {
    let up = |(input, _): &(Input, To)| match input {
        Input::Up { at, .. } => Some(*at),
        _ => None,
    };
    sent.iter().filter_map(up).collect()
}

/// The last place where it drew.
fn drawn(sent: &[(Input, To)]) -> Point {
    let place = |(input, _): &(Input, To)| match input {
        Input::Draw(_, at) => Some(*at),
        _ => None,
    };
    sent.iter().rev().find_map(place).expect("it drew something")
}

#[test]
fn it_draws_in_front_and_behind_the_windows() {
    for (mode, to) in [(Mode::Drive, To::System), (Mode::Background, To::Process(NOTES))] {
        let mut world = world();
        let strokes = Action::Trace(vec![line(), vec![INSIDE]]);
        assert!(world.act(strokes, &everywhere(mode)).is_ok(), "{mode:?}");
        let sent = world.sent.sent();
        assert!(sent.iter().all(|(_, sent_to)| *sent_to == to), "{mode:?}");
        assert_eq!(lifted(&sent), [INSIDE.moved(200.0, 0.0), INSIDE], "{mode:?}");
        assert!(world.runner.held().is_empty());
    }
}

#[test]
fn whatever_stops_a_click_stops_it_where_it_is() {
    let mut world = world();
    let brake = world.brake.clone();
    world.sent.after(8, move || brake.pull());
    let stopped = world.act(Action::Trace(vec![line(), line()]), &everywhere(Mode::Drive));
    assert_eq!(stopped, Err("interrupted"));
    let sent = world.sent.sent();
    let at = drawn(&sent);
    assert!(at.x > INSIDE.x && at.x < INSIDE.x + 100.0);
    // A way back would be one more line.
    assert_eq!(lifted(&sent), [at]);
    let back = |(input, _): &(Input, To)| matches!(input, Input::Drag(_, to) if *to != at);
    assert!(!sent.iter().any(back));
    assert!(world.runner.held().is_empty());
}

#[test]
fn a_window_that_comes_over_it_gets_none_of_it() {
    for mode in [Mode::Drive, Mode::Background] {
        let mut world = world();
        let desk = world.desk.clone();
        world.sent.after(8, move || desk.open_window(CHATS, CHAT, WINDOW));
        let left = world.act(Action::Trace(vec![line()]), &everywhere(mode));
        match mode {
            // It goes on behind it.
            Mode::Background => assert!(left.is_ok()),
            _ => {
                assert_eq!(left, Err("target_changed"));
                let sent = world.sent.sent();
                assert_eq!(lifted(&sent), [drawn(&sent)]);
            }
        }
        assert!(world.runner.held().is_empty());
    }
    // Nor does one that comes before the first dot, or between two of them.
    let ups = |sent: &[(Input, To)]| lifted(sent).len();
    for (events, dotted) in [(1, 0), (5, 1)] {
        let mut world = world();
        let desk = world.desk.clone();
        world.sent.after(events, move || desk.open_window(CHATS, CHAT, WINDOW));
        let there = INSIDE.moved(10.0, 0.0);
        let left = world.act(dots(&[INSIDE, there]), &everywhere(Mode::Drive));
        assert_eq!((left, ups(&world.sent.sent())), (Err("target_changed"), dotted));
    }
}

#[test]
fn it_never_leaves_its_window() {
    // One of them begins or ends elsewhere: nothing of it is drawn.
    let mut world = world();
    world.desk.open_window(CHATS, CHAT, Rect::new(0.0, 0.0, 90.0, 90.0));
    for scope in [everywhere(Mode::Drive), only_notes(Mode::Drive)] {
        let away = Action::Trace(vec![line(), vec![INSIDE, OUTSIDE]]);
        assert_eq!(world.act(away, &scope), Err("off_target_window"));
        assert_eq!(world.act(dots(&[INSIDE, OUTSIDE]), &scope), Err("off_target_window"));
        assert!(world.sent.sent().is_empty());
    }
    // It goes there on its way and comes back: it stops at the edge.
    let around = |from: Point, to: Point| {
        let steps = from.distance(to).ceil();
        (0..=steps as u32).map(move |step| from.toward(to, f64::from(step) / steps))
    };
    let out = Point::new(INSIDE.x, 20.0);
    let there = around(INSIDE, out).chain(around(out, INSIDE)).collect();
    let left = world.act(Action::Trace(vec![there]), &everywhere(Mode::Drive));
    assert_eq!(left, Err("target_changed"));
    let at = drawn(&world.sent.sent());
    assert!((100.0..130.0).contains(&at.y), "{at:?}");
}

/// What the clicks of a painting take: the way of the pointer from one to the next, and little else.
#[test]
fn a_dot_after_another_takes_as_long_as_the_way_to_it() {
    let mut world = world();
    let far = |n: u32| INSIDE.moved(f64::from(n % 2) * 300.0, f64::from(n));
    let places: Vec<_> = (0..20).map(far).collect();
    let start = Instant::now();
    assert!(world.act(dots(&places), &everywhere(Mode::Drive)).is_ok());
    let each = start.elapsed() / 20;
    assert!(each < Duration::from_millis(120), "{each:?}");
}
