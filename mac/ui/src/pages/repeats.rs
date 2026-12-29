//! What goes on by itself for the user: beside the dart in the menu bar, and in the glass that opens from there.

use dardo_app::{View, Wish};
use dardo_language::repeats::Texts;
use dardo_language::texts;
use dardo_protocol::brain::{Repeat, RepeatChange, RepeatKind, RepeatState, RepeatTo, RepeatUntil};

use crate::clock::Clock;
use crate::own::Own;
use crate::page::{Beside, Control, Look, Page, Round, Row, button, line, often};

/// So many rings have a place in the menu bar.
const RINGS: usize = 4;
/// "Until 22:00", for who has said no other time.
const EVENING: u32 = 22;

/// What stands beside the dart. `clock`: asked only when something goes on.
pub fn beside_the_dart(view: &View, clock: impl FnOnce() -> Clock) -> Option<Beside> {
    let first = view.repeats.first()?;
    let (clock, texts) = (clock(), &texts(view.shown_in).repeats);
    let says = match (when(first, &clock), view.repeats.len()) {
        (When::Now, _) => now(first, texts).to_owned(),
        (When::Once, _) => does(first, texts).to_owned(),
        (When::In(time), 1) => texts.says(does(first, texts), &texts.in_time(&time)),
        (When::Soon, 1) => texts.says(does(first, texts), texts.soon),
        // There is no room for what each of them does.
        (When::In(time), _) => time,
        (When::Soon, _) => texts.soon.to_owned(),
    };
    let means = view.repeats.iter().map(|one| match one.thing {
        Some(_) => one.what.clone(),
        None => texts.each(&clock.every(one.every), &one.what),
    });
    Some(Beside {
        rounds: view
            .repeats
            .iter()
            .take(RINGS)
            .rev()
            .map(|one| round(one, &clock))
            .collect(),
        says,
        means: means.collect::<Vec<_>>().join("\n"),
    })
}

/// The glass: what there is to change of the one that goes on, or of the one of them that they look at.
pub fn page(view: &View, own: &Own) -> Page {
    let texts = &texts(view.shown_in).repeats;
    let is_alone = view.repeats.len() == 1;
    let rows = view.repeats.iter().flat_map(|one| {
        let is_looked_at = is_alone || own.repeat.as_ref() == Some(&one.id);
        let ways = is_looked_at.then(|| ways(one, own, texts));
        [head(one, is_alone, is_looked_at, own, texts)]
            .into_iter()
            .chain(ways.into_iter().flatten())
    });
    Page(rows.collect())
}

/// What it is and when it comes.
fn head(one: &Repeat, is_alone: bool, is_looked_at: bool, own: &Own, texts: &Texts) -> Row {
    let when = match when(one, &own.clock) {
        When::Now => now(one, texts).to_owned(),
        When::Soon => texts.soon.to_owned(),
        When::Once => does(one, texts).to_owned(),
        When::In(time) => texts.in_time(&time),
    };
    let row = line(&one.what).in_a_ring(round(one, &own.clock)).noted(when);
    if is_alone {
        return row.loose();
    }
    let id = (!is_looked_at).then(|| one.id.clone());
    row.opens(move |own| own.repeat.clone_from(&id))
}

/// How often, until when, and now or no more. What ends by itself they can only stop.
fn ways(one: &Repeat, own: &Own, texts: &Texts) -> Vec<Row> {
    let change = |to: RepeatTo| {
        let change = RepeatChange { id: one.id.clone(), to };
        move |own: &mut Own| own.wish(Wish::Repeat(change.clone()))
    };
    let stop = button(texts.stop, change(RepeatTo::Stop));
    if one.thing.is_some() {
        return vec![line("").with(stop)];
    }
    let id = one.id.clone();
    let every = often(one.every, own.clock.language, move |every, own| {
        let to = RepeatTo::Every(every);
        own.wish(Wish::Repeat(RepeatChange { id: id.clone(), to }));
    });
    let until = ends(one, &own.clock, texts).into_iter().map(|(words, until, is_so)| {
        let one = button(words, change(RepeatTo::Until(until)));
        if is_so { one.looks(Look::Primary) } else { one }
    });
    let buttons: [Control; 2] = [button(texts.at_once, change(RepeatTo::Now)), stop];
    vec![
        line(texts.every).with(every),
        until.fold(line(texts.until), Row::with),
        buttons.into_iter().fold(line(""), Row::with),
    ]
}

/// When it can end, and whether it does then. `None`: only when they stop it.
fn ends(one: &Repeat, clock: &Clock, texts: &Texts) -> Vec<(String, Option<RepeatUntil>, bool)> {
    let until = &one.until;
    // What they said it is to look for, the brain knows.
    let is_so = (one.kind == RepeatKind::Looks).then(|| {
        let is_so = matches!(until, Some(RepeatUntil::Is(_)));
        (texts.it_is_so.to_owned(), Some(RepeatUntil::Is(String::new())), is_so)
    });
    let times = match until {
        Some(RepeatUntil::Times(left)) => Some((format!("×{left}"), until.clone(), true)),
        _ => None,
    };
    let at = match until {
        Some(RepeatUntil::At(at)) => (clock.time(*at), until.clone(), true),
        _ => {
            let at = clock.next(EVENING);
            (clock.time(at), Some(RepeatUntil::At(at)), false)
        }
    };
    let never = (texts.they_stop_it.to_owned(), None, until.is_none());
    is_so.into_iter().chain(times).chain([at, never]).collect()
}

enum When {
    Now,
    /// Its time has come, and something is in the way.
    Soon,
    /// When the thing is over that they wait for. Nobody knows when that is.
    Once,
    In(String),
}

fn when(one: &Repeat, clock: &Clock) -> When {
    match one.state {
        RepeatState::Busy => When::Now,
        _ if one.thing.is_some() => When::Once,
        RepeatState::Held => When::Soon,
        RepeatState::Waits => When::In(clock.left(one.next, one.every)),
    }
}

/// What Dardo does there, in a word or two.
fn does<'a>(one: &'a Repeat, texts: &Texts) -> &'a str {
    one.short.as_deref().unwrap_or(match one.kind {
        RepeatKind::Watches if one.thing.is_some() => texts.watches,
        RepeatKind::Looks | RepeatKind::Watches => texts.looks,
        RepeatKind::Does => texts.does,
        RepeatKind::Tells => texts.tells,
    })
}

/// While it does that. What it tells them takes no time.
fn now(one: &Repeat, texts: &Texts) -> &'static str {
    match one.kind {
        RepeatKind::Looks | RepeatKind::Watches => texts.looking,
        RepeatKind::Does | RepeatKind::Tells => texts.doing,
    }
}

fn round(one: &Repeat, clock: &Clock) -> Round {
    let is_its_turn = one.state == RepeatState::Busy;
    let mut round = Round::at(clock.now, one.next, one.every, is_its_turn).of(one.app.clone());
    if one.thing.is_some() {
        round.filled = 0;
    }
    round
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dardo_language::Written;

    use super::*;
    use crate::testing::samples::{NOW, own, repeating, waiting};

    const FILM: &str = "I tell you when the film is here";

    fn beside(view: &View) -> Beside {
        beside_the_dart(view, || own().clock).unwrap()
    }

    /// The first of them, changed.
    fn with(change: impl FnOnce(&mut Repeat)) -> View {
        let mut view = repeating(1);
        change(&mut Arc::make_mut(&mut view.repeats)[0]);
        view
    }

    fn changes(own: &mut Own) -> Vec<RepeatTo> {
        let wishes = own.wishes().into_iter().map(|wish| match wish {
            Wish::Repeat(change) => change.to,
            _ => panic!("it changes nothing else"),
        });
        wishes.collect()
    }

    #[test]
    fn the_menu_bar_says_what_it_does_and_when() {
        assert_eq!(
            beside_the_dart(&repeating(0), || panic!("nobody has to know the time")),
            None
        );
        let view = repeating(1);
        let shown = beside(&view);
        assert_eq!(
            (&*shown.says, &*shown.means),
            ("Looking in 4 min", "Every 10 min: See whether Ada has written")
        );
        assert_eq!(
            (shown.rounds[0].app.as_deref(), shown.rounds[0].filled),
            (Some("Messages"), 36)
        );
        let says = |change: fn(&mut Repeat)| beside(&with(change)).says;
        assert_eq!(says(|one| one.short = Some("Reading".into())), "Reading in 4 min");
        assert_eq!(says(|one| one.state = RepeatState::Held), "Looking soon");
        assert_eq!(says(|one| one.state = RepeatState::Busy), "Looking now");
        assert!(
            beside(&with(|one| one.state = RepeatState::Busy)).rounds[0]
                .turns
                .is_some()
        );
        let spanish = View {
            shown_in: Written::of("es"),
            ..view
        };
        assert_eq!(beside(&spanish).says, "Miro en 4 min");
    }

    /// Nobody knows when that is: it says no time, and its ring stays as it is.
    #[test]
    fn what_ends_by_itself_has_no_time() {
        let mut view = waiting();
        let shown = beside(&view);
        assert_eq!((&*shown.says, &*shown.means), ("Waiting", FILM));
        let still = Round {
            app: Some("Safari".into()),
            filled: 0,
            turns: None,
        };
        assert_eq!(shown.rounds, [still]);
        let mut says = |state| {
            Arc::make_mut(&mut view.repeats)[0].state = state;
            beside(&view).says
        };
        assert_eq!(says(RepeatState::Held), "Waiting");
        // It has ended, and somebody looks how.
        assert_eq!(says(RepeatState::Busy), "Looking now");
    }

    #[test]
    fn beside_one_with_a_time_that_time_is_said() {
        let mut view = repeating(1);
        Arc::make_mut(&mut view.repeats).extend(waiting().repeats.iter().cloned());
        let shown = beside(&view);
        assert_eq!((&*shown.says, shown.rounds.len()), ("4 min", 2));
        assert_eq!(shown.means.lines().last(), Some(FILM));
    }

    #[test]
    fn of_what_ends_by_itself_there_is_only_to_stop_it() {
        let (page, mut own) = (page(&waiting(), &own()), own());
        assert_eq!(page.words(), [FILM, "Waiting"]);
        assert!(!page.has("Now") && !page.has("Every"));
        page.press("Stop", &mut own);
        assert_eq!(changes(&mut own), [RepeatTo::Stop]);
    }

    #[test]
    fn of_several_it_shows_their_rings_and_when_the_first_one_comes() {
        let shown = beside(&repeating(3));
        assert_eq!(shown.says, "4 min");
        let apps: Vec<Option<&str>> = shown.rounds.iter().map(|one| one.app.as_deref()).collect();
        assert_eq!(
            apps,
            [Some("Safari"), None, Some("Messages")],
            "the first one stands beside the words"
        );
        assert_eq!(shown.means.lines().count(), 3);
    }

    #[test]
    fn the_glass_changes_the_one_that_goes_on() {
        let (page, mut own) = (page(&repeating(1), &own()), own());
        assert_eq!(
            page.words(),
            ["See whether Ada has written", "in 4 min", "Every", "Until"]
        );
        assert_eq!(page.seconds("Every").short(), "10 min");
        page.set("Every", 300, &mut own);
        for name in ["it happens", "22:00", "I stop it", "Now", "Stop"] {
            page.press(name, &mut own);
        }
        let tonight = own.clock.next(EVENING);
        let expected = [
            RepeatTo::Every(300),
            RepeatTo::Until(Some(RepeatUntil::Is(String::new()))),
            RepeatTo::Until(Some(RepeatUntil::At(tonight))),
            RepeatTo::Until(None),
            RepeatTo::Now,
            RepeatTo::Stop,
        ];
        assert_eq!(changes(&mut own), expected);
    }

    #[test]
    fn one_sees_when_it_ends() {
        let chosen = |until: Option<RepeatUntil>, kind: RepeatKind| {
            let view = with(|one| (one.until, one.kind) = (until, kind));
            let all = ends(&view.repeats[0], &own().clock, &texts(None).repeats);
            let words = |all: &[(String, Option<RepeatUntil>, bool)], only: bool| {
                let named = all.iter().filter(|(_, _, is_so)| *is_so || !only);
                named.map(|(words, _, _)| words.clone()).collect::<Vec<_>>()
            };
            (words(&all, false).join(" "), words(&all, true).join(" "))
        };
        let says = |all: &str, one: &str| (all.to_owned(), one.to_owned());
        let is = Some(RepeatUntil::Is("Ada has written".into()));
        assert_eq!(
            chosen(is, RepeatKind::Looks),
            says("it happens 22:00 I stop it", "it happens")
        );
        assert_eq!(chosen(None, RepeatKind::Tells), says("22:00 I stop it", "I stop it"));
        let in_an_hour = Some(RepeatUntil::At(NOW + 3600.0));
        assert_eq!(chosen(in_an_hour, RepeatKind::Does), says("16:04 I stop it", "16:04"));
        assert_eq!(
            chosen(Some(RepeatUntil::Times(3)), RepeatKind::Tells),
            says("×3 22:00 I stop it", "×3")
        );
    }

    #[test]
    fn a_click_on_one_of_several_opens_what_can_be_changed_of_it() {
        let (view, mut own) = (repeating(3), own());
        let shown = page(&view, &own);
        assert!(!shown.has("Stop") && shown.0.len() == 3);
        shown.open("Get up and walk a little", &mut own);
        let shown = page(&view, &own);
        assert_eq!(shown.0.len(), 6);
        shown.press("Stop", &mut own);
        assert_eq!(changes(&mut own), [RepeatTo::Stop]);
        shown.open("Get up and walk a little", &mut own);
        assert_eq!(page(&view, &own).0.len(), 3);
    }
}
