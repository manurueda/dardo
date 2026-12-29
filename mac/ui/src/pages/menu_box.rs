//! The panel that opens from the menu bar: how things are now, what is wrong if
//! anything is, the settings, and what was used. What is over is in the history.

use dardo_app::{Fix, Notice, Problem, Status, Talk, View, Wish};
use dardo_language::{Texts, texts};
use dardo_protocol::brain::End;

use super::account::paid_by;
use super::first_steps::{self, Step};
use super::how::how;
use super::limits::used_now;
use super::mute_keys::{self, keys, trouble};
use super::order::{line_of, line_of_open};
use super::tokens::used_today;
use super::{apart, history};
use crate::clock::Day;
use crate::own::{Own, Todo};
use crate::page::{Light, Look, Mark, Page, Row, Sign, button, choice, label, line, pale, primary, sets, switch};
use crate::shown::Window;

pub fn page(view: &View, own: &Own) -> Page {
    let texts = texts(view.shown_in);
    let wrong = what_is_wrong(view, own, texts);
    let last = match last_order(view, own) {
        None if wrong.is_none() => first_words(view, texts),

        last => last,
    };
    let used = used_now(view, own).into_iter().chain(used_today(view, own));
    let used = used.chain(paid_by(view));
    let all = [
        vec![head(view, own, wrong.as_ref(), texts)],
        wrong.into_iter().collect(),
        apart(last.into_iter().collect()),
        apart(vec![settings(texts)]),
        apart(used.collect()),
        foot(view, texts),
    ];
    Page(all.into_iter().flatten().collect())
}

/// How it is, and what mutes it: a tap of the keys does the same as the
/// switch. Who holds them to talk has nothing to switch.
fn head(view: &View, own: &Own, wrong: Option<&Row>, texts: &Texts) -> Row {
    let settings = &view.settings;
    // In Live it may hear them, and there is still something for them to press.
    let waits = view.status() == Status::Listening && wrong.is_some_and(|row| !row.controls.is_empty());
    let says = match own.is_recording {
        true => texts.menu_box.press_the_keys.into(),
        false if waits => texts.menu_box.needs_you.into(),
        false => how(view),
    };
    let light = if waits { Light::Waits } else { light(view) };
    let row = line(says).marked(Mark::Dart(light), texts).loose();
    let row = row.with(keys(settings, own, texts));
    let row = match settings.holds_to_talk {
        true => row,
        false => {
            let live = switch(settings.live, |on, own| own.wish(Wish::Live(on)));
            row.with(live.named(texts.menu_box.live))
        }
    };
    row.hinted(mute_keys::how(settings, own, &texts.keys))
}

fn light(view: &View) -> Light {
    match view.status() {
        Status::Listening | Status::Thinking | Status::Working => Light::Bright,
        Status::NeedsYou | Status::Asking => Light::Waits,
        Status::Broken => Light::Failed,
        Status::Offline => Light::Offline,
        // It waits for the keys, and nothing is off.
        Status::Ready if view.settings.holds_to_talk => Light::Usual,
        Status::Ready | Status::Starting | Status::Paused => Light::Off,
    }
}

/// One thing at a time and in one line, with the button that puts it right if
/// it does not go on by itself. The rest of it is under the pointer.
fn what_is_wrong(view: &View, own: &Own, texts: &Texts) -> Option<Row> {
    let keys = trouble(&view.settings, own, &texts.keys);
    // They press them now.
    if own.is_recording && keys.is_some() {
        return keys;
    }
    let problem = view.problem.as_ref().map(|problem| wrong(problem, texts));
    if view.is_broken() {
        return problem;
    }
    if let Some((what, step)) = first_steps::next(view) {
        return Some(missing(&what, step, texts));
    }

    let waits = view.live_waits.as_ref().map(|why| match view.is_shut {
        true => shut(why, own, texts),
        false => in_a_line(why),
    });
    let another_app = match &view.talk {
        Talk::Waits(why) => Some(line(why)),
        _ => None,
    };
    problem.or(waits).or(another_app).or(keys)
}

fn in_a_line(notice: &Notice) -> Row {
    line(&*notice.short).hinted(&*notice.full)
}

fn wrong(problem: &Problem, texts: &Texts) -> Row {
    let Problem { notice, fix } = problem;
    match fix {
        Fix::OpenSettings => {
            let allow = primary(texts.first_steps.allow, |own| own.wish(Wish::OpenSystemSettings));
            line(texts.menu_box.some_apps).with(allow).hinted(&*notice.full)
        }
        // The row of who could think is there, with what that one lacks.
        Fix::Models => {
            let choose = primary(texts.who_thinks.choose_one, |own| own.open(Window::General));
            in_a_line(notice).with(choose)
        }
        _ => in_a_line(notice).with(primary(texts.menu_box.try_again, |own| own.wish(Wish::Again))),
    }
}

fn missing(what: &str, step: Step, texts: &Texts) -> Row {
    let row = line(what);
    let way_on = match step {
        Step::Wait => return row.marked(Mark::Runs, texts),
        // They agree only to what they can read, and that is there.
        Step::Agree => primary(texts.menu_box.read, |own| own.open(Window::FirstSteps)),
        // So is the row of who could think.
        Step::Choose => primary(texts.who_thinks.choose_one, |own| own.open(Window::FirstSteps)),
        _ => primary(step.title(&texts.first_steps), move |own| step.go(own)),
    };
    let name = format!("{}, {what}", way_on.name);
    row.with(way_on.named(name))
}

/// The microphone of this Mac hears nobody. Another one does, and they can take
/// it right here.
fn shut(why: &Notice, own: &Own, texts: &Texts) -> Row {
    let says = &texts.menu_box;
    let others = own.microphones.iter().filter(|one| !one.is_shut);
    let others: Vec<_> = others.map(|one| (Some(one.id.clone()), one.name.clone())).collect();
    if others.is_empty() {
        return line(says.lid_alone).hinted(&*why.full);
    }
    let change = choice(others, &None, sets(|settings, id| settings.microphone = id));
    line(says.lid)
        .with(change.named(says.change_microphone))
        .hinted(&*why.full)
}

/// What goes on, or what they asked for last and did not work. All the rest is
/// in the history. `None`: there is nothing to say.
fn last_order(view: &View, own: &Own) -> Option<Row> {
    let reads = view.shown_in;
    let (at, row) = match &view.goes_on {
        Some(order) => (order.at, line_of_open(order, reads)),
        None => {
            let last = view.orders.iter().find(|order| order.who.is_none())?;
            let is_news = last.ended == End::Failed && own.clock.day(last.at) == Day::Today;
            (last.at, is_news.then(|| line_of(last, own.clock.time(last.at), reads))?)
        }
    };
    Some(row.opens(move |own| history::open_at(at, own)))
}

/// Before they ask for anything, if they would be heard.
fn first_words(view: &View, texts: &Texts) -> Option<Row> {
    let is_new = view.orders.is_empty() && !view.settings.is_muted();
    is_new.then(|| pale(texts.menu_box.say_something))
}

fn settings(texts: &Texts) -> Row {
    let row = line(texts.menu_box.settings).signed(Sign::Gear);
    row.opens(|own| own.open(Window::Settings))
}

/// Nobody has to look in the settings whether they are recorded: it is their
/// voice, and that of whoever is near them. That has a line of its own, for
/// beside the button there is no room for it in most languages.
fn foot(view: &View, all: &Texts) -> Vec<Row> {
    let texts = &all.menu_box;
    let quit = button(texts.quit, |own| own.todo.push(Todo::Quit));
    let quit = quit.signed(Sign::Power).looks(Look::Quiet).named(all.menu.quit);
    let version = label(format!("v{}", view.version)).with(quit).loose();
    if !view.settings.records_voice || !view.hears() {
        return vec![version];
    }
    let records = label(texts.records).marked(Mark::Runs, all).wrapped().loose();
    vec![records, version]
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dardo_app::{Missing, Settings, Way};
    use dardo_data::Lack;
    use dardo_language::Written;
    use dardo_protocol::Label;
    use dardo_protocol::brain::{Order, OrderBegan, Tokens};

    use super::*;
    use crate::page::{Gap, Ground, Service};
    use crate::testing::samples::{
        self, NOW, allowing, blind, holds, installed, lacking, new, on_a_call, order, own, ready, refused, stale,
        without_claude, without_internet, working,
    };

    fn doing(label: Label) -> View {
        View {
            doing: Some(label),
            talk: Talk::LiveStarts,
            ..View::default()
        }
    }

    fn with(settings: Settings) -> View {
        View {
            settings: Arc::new(settings),
            ..ready()
        }
    }

    fn muted() -> View {
        View {
            talk: Talk::Off,
            ..with(Settings {
                live: false,
                ..Settings::default()
            })
        }
    }

    fn broken(fix: Fix) -> View {
        View {
            problem: Some(Problem {
                notice: Notice::new("It does not work", "It does not work, and this is why."),
                fix,
            }),
            ..doing(Label::Listening)
        }
    }

    fn shown(view: &View) -> Page {
        page(view, &own())
    }

    /// What stands between how it is and the settings.
    fn wrong(view: &View) -> Vec<Row> {
        let rows = shown(view).0.into_iter().skip(1);
        rows.take_while(|row| row.words != "Settings").collect()
    }

    #[test]
    fn there_is_only_this() {
        let with = |tokens| View { tokens, ..ready() };
        let page = shown(&with(None));
        assert_eq!(page.words(), ["Listening", "Settings", "v1.2.3"]);
        for name in ["Mute and unmute", "Live", "Quit Dardo"] {
            assert!(page.has(name), "{name}");
        }
        let used = Tokens {
            input: 1_234_000,
            cached: 1_100_000,
            output: 34_000,
            microdollars: 986_000,
            unpriced: 0,
        };
        let used = shown(&with(Some((used, NOW))));
        let tokens = ["Tokens today", "1.2M in, 34k out, about $0.99"];
        assert_eq!(used.words()[1..], [&["Settings"], &tokens[..], &["v1.2.3"]].concat());
    }

    /// Under all that says what was used, or alone on its plate.
    #[test]
    fn whose_account_pays_has_the_last_line_of_the_plate() {
        let who = "ana.fernandez.design@studio.example.com";
        let tokens = samples::recorded().tokens;
        let limits = samples::used_up(17);
        let both = View {
            tokens,
            ..limits.clone()
        };
        for (view, over) in [
            (both, vec!["Claude", "Tokens today"]),
            (View { tokens, ..ready() }, vec!["Tokens today"]),
            (limits, vec!["Claude"]),
            (ready(), vec![]),
        ] {
            let without = shown(&view).0.len();
            let rows = shown(&samples::paid_by(who, view)).0;
            assert_eq!(rows.len(), without + 1);
            let end = rows.iter().position(|row| row.words == who).expect("whose it is");
            let first = end - over.len();
            assert_eq!(rows[first..end].iter().map(|row| &*row.words).collect::<Vec<_>>(), over);
            let gaps: Vec<_> = rows[first..=end].iter().map(|row| row.gap).collect();
            assert!(gaps[0] == Gap::Wide && gaps[1..].iter().all(|gap| *gap == Gap::Usual));
            assert_eq!(rows[end + 1].ground, Ground::Window, "the plate ends there");
            // Its sign, all of it that fits, and nothing else to read, to press or to hear.
            let only = Row {
                service: Some(Service::Claude),
                words: who.into(),
                gap: rows[end].gap,
                is_cut: true,
                is_private: true,
                ..Row::default()
            };
            assert!(rows[end] == only);
        }
    }

    #[test]
    fn nobody_is_there_until_it_is_known_who_pays() {
        let is_there = |view: &View| shown(view).0.iter().any(|row| row.service.is_some() || row.is_private);
        assert!(!is_there(&samples::recorded()));
        assert!(
            !is_there(&samples::paid_by("", samples::recorded())),
            "a key has no address"
        );
        assert!(is_there(&samples::paid_by("ana@example.com", samples::recorded())));
    }

    #[test]
    fn who_reads_spanish_reads_all_of_it_in_spanish() {
        let shown_in = Written::of("es");
        let mut own = own();
        own.clock.language = shown_in;
        let view = |view: View| View { shown_in, ..view };
        let page_of = |view: &View| page(view, &own);
        let new = page_of(&view(new()));
        assert_eq!(new.words(), ["Arrancando", "Di «abre Notas»", "Ajustes", "v1.2.3"]);
        for name in ["Silenciar y volver a oír", "Escuchar", "Salir de Dardo"] {
            assert!(new.has(name), "{name}");
        }
        let asks = page_of(&view(installed()));
        assert!(asks.has("Leer, Qué se envía"), "{:?}", asks.words());
        let blind = page_of(&view(blind()));
        assert!(blind.has("Permitir, Ver tu pantalla"), "{:?}", blind.words());
    }

    #[test]
    fn it_begins_with_how_things_are() {
        for (view, light, words) in [
            (ready(), Light::Bright, "Listening"),
            (muted(), Light::Off, "Muted"),
            (holds(), Light::Usual, "Hold to talk"),
            (on_a_call(), Light::Off, "Can't hear you"),
            (doing(Label::Thinking), Light::Bright, "Thinking"),
            (doing(Label::Working), Light::Bright, "Working"),
            (doing(Label::Asking), Light::Waits, "Waiting for you"),
            (broken(Fix::Again), Light::Failed, "Not working"),
            (broken(Fix::OpenSettings), Light::Waits, "Needs you"),
            (samples::shut(), Light::Off, "Can't hear you"),
            (doing(Label::Listening), Light::Off, "Starting"),
            (View::default(), Light::Off, "Starting"),
            (without_internet(), Light::Offline, "No internet"),
        ] {
            let first = &shown(&view).0[0];
            assert_eq!((&*first.words, first.mark), (words, Some(Mark::Dart(light))));
        }
    }

    #[test]
    fn it_never_says_that_it_listens_over_a_button_for_them() {
        let mut taken = own();
        taken.keyboard.dictates = true;
        let (program, sign_in) = (Some(Missing::Program), Some(Missing::SignIn));
        for (view, own) in [
            (without_claude(program, false), own()),
            (lacking("claude-code", program, false, ready()), own()),
            (lacking("claude-code", sign_in, false, ready()), own()),
            (lacking("chatgpt", sign_in, false, ready()), own()),
            (installed(), own()),
            (blind(), own()),
            (broken(Fix::Models), own()),
            (broken(Fix::Again), own()),
            // With these it goes on, and hears them.
            (broken(Fix::OpenSettings), own()),
            (ready(), taken),
        ] {
            let hears = View {
                talk: ready().talk,
                doing: Some(Label::Listening),
                ..view.clone()
            };
            for view in [view, hears] {
                let page = page(&view, &own);
                assert!(!page.0[1].controls.is_empty(), "{:?}", page.words());
                assert_ne!(page.words()[0], "Listening", "{:?}", page.words());
                assert_ne!(page.0[0].mark, Some(Mark::Dart(Light::Bright)), "{:?}", page.words());
            }
        }
        // That goes on by itself, and asks nothing of them.
        let comes = shown(&lacking("claude-code", program, true, ready()));
        assert!(comes.0[1].controls.is_empty());
    }

    #[test]
    fn live_is_as_they_left_it_whatever_goes_on() {
        assert!(shown(&ready()).is_on("Live") && !shown(&muted()).is_on("Live"));
        assert!(shown(&on_a_call()).is_on("Live"), "nobody muted it");
        let holds_the_keys = |view: View| View {
            talk: Talk::Held,
            ..view
        };
        assert!(shown(&holds_the_keys(ready())).is_on("Live"));
        assert!(!shown(&holds_the_keys(muted())).is_on("Live"));
        let mut own = own();
        shown(&ready()).turn("Live", true, &mut own);
        shown(&ready()).turn("Live", false, &mut own);
        assert!(matches!(own.wishes()[..], [Wish::Live(true), Wish::Live(false)]));
    }

    #[test]
    fn who_holds_the_keys_to_talk_has_nothing_to_switch() {
        let page = shown(&holds());
        assert!(!page.has("Live") && !page.has("Mute and unmute") && page.has("Hold to talk"));
        assert_eq!(page.0[0].tip, "Press Control twice and hold to talk.");
        let talks = View {
            talk: Talk::Held,
            ..holds()
        };
        assert_eq!(shown(&talks).words()[0], "Listening");
        assert!(!shown(&talks).has("Live"));
        assert!(wrong(&holds()).is_empty(), "they want it so");
    }

    #[test]
    fn while_it_waits_for_other_keys_it_says_so_in_place_of_how_it_is() {
        let mut own = own();
        let tip = |own: &Own| page(&ready(), own).0[0].tip.clone();
        assert!(tip(&own).starts_with("Press Control twice to mute"));
        page(&ready(), &own).choose("Mute and unmute", "Other keys…", &mut own);
        let waits = page(&ready(), &own);
        assert_eq!((waits.words()[0], &*tip(&own)), ("Press the keys", ""));
        own.pressed("cmd+space".parse().unwrap(), &Settings::default());
        for view in [ready(), broken(Fix::Again)] {
            assert_eq!(page(&view, &own).words()[1..3], ["macOS uses ⌘Space", "Settings"]);
        }

        waits.press("Cancel", &mut own);
        assert_eq!(page(&ready(), &own).words()[0], "Listening");
        own.keyboard.dictates = true;
        assert_eq!(page(&ready(), &own).words()[1], "These keys are taken");
    }

    #[test]
    fn it_leads_to_the_settings_and_to_the_end() {
        let mut own = own();
        shown(&ready()).open("Settings", &mut own);
        shown(&ready()).press("Quit Dardo", &mut own);
        assert!(matches!(own.todo[..], [Todo::Open(Window::Settings), Todo::Quit]));
    }

    /// The words of the row that opens the history, with what is beside them.
    fn told(view: &View) -> Option<(String, String, Option<Mark>)> {
        let mut rows = shown(view).0.into_iter();
        let row = rows.find(|row| row.press.is_some() && row.sign.is_none())?;
        Some((row.words, row.note, row.mark))
    }

    fn after(orders: impl Into<Arc<Vec<Order>>>) -> View {
        View {
            orders: orders.into(),
            ..ready()
        }
    }

    fn ago(seconds: f64, said: &str, ended: End) -> Order {
        order(said, NOW - seconds, ended)
    }

    #[test]
    fn what_they_asked_for_last_is_there_if_it_did_not_work() {
        let failed = || ago(600.0, "find a train", End::Failed);
        let of_a_program = samples::asked_by("Claude Code", ago(60.0, "(895 letters)", End::Failed));
        for orders in [vec![failed()], vec![of_a_program.clone(), failed()]] {
            let it = ("find a train".to_owned(), "14:54".to_owned(), Some(Mark::Failed));
            assert_eq!(told(&after(orders)), Some(it));
        }
        for (orders, why) in [
            (vec![ago(60.0, "next tab", End::Done), failed()], "they went on"),
            (vec![ago(60.0, "next tab", End::ByEsc)], "they stopped it"),
            (vec![ago(90_000.0, "find a train", End::Failed)], "that was yesterday"),
            (vec![of_a_program], "it is not theirs"),
        ] {
            assert_eq!(told(&after(orders)), None, "{why}");
        }
    }

    #[test]
    fn what_goes_on_is_there_or_who_asked_for_it() {
        for (who, words) in [(None, "tidy up"), (Some("Claude Code".to_owned()), "Claude Code")] {
            let goes_on = OrderBegan {
                at: NOW,
                said: "tidy\nup".into(),
                who,
            };
            let view = View {
                goes_on: Some(goes_on),
                ..after(vec![ago(60.0, "find a train", End::Failed)])
            };
            assert_eq!(told(&view), Some((words.into(), String::new(), Some(Mark::Runs))));
        }
    }

    #[test]
    fn a_click_opens_the_history_there() {
        let mut own = own();
        own.search = "photos".into();
        let failed = after(vec![ago(600.0, "find a train", End::Failed)]);
        shown(&failed).open("find a train", &mut own);
        assert_eq!((own.order, &*own.search), (Some(failed.orders[0].at), ""));
        assert!(matches!(own.todo[..], [Todo::Open(Window::History)]));
        // The history has it once it is over.
        let view = working();
        let began = view.goes_on.clone().unwrap();
        shown(&view).open(&began.said, &mut own);
        assert_eq!(own.order, Some(began.at));
    }

    #[test]
    fn before_they_ask_for_anything_it_says_what_they_can_say() {
        let rows = shown(&new()).0;
        assert_eq!(&*rows[1].words, "Say “open Notes”");
        assert!(rows[1].press.is_none(), "nothing is behind it");
        let is_new = |view: View| View {
            orders: Arc::default(),
            ..view
        };
        for (view, why) in [(muted(), "they are muted"), (samples::shut(), "nobody hears them")] {
            assert!(!shown(&is_new(view)).words().contains(&"Say “open Notes”"), "{why}");
        }
    }

    #[test]
    fn what_is_missing_comes_with_the_button_that_brings_it() {
        let agreed = |view: View| View { asks: false, ..view };
        let (program, sign_in) = (Some(Missing::Program), Some(Missing::SignIn));
        type Does = fn(&Todo) -> bool;
        let claude: Does = |todo| matches!(todo, Todo::Wish(Wish::Bring(who)) if who.id == "claude-code");
        let chatgpt: Does = |todo| matches!(todo, Todo::Wish(Wish::Bring(who)) if who.id == "chatgpt");
        let allows: Does = |todo| matches!(todo, Todo::Wish(Wish::Agree(true) | Wish::Allow));
        let settings: Does = |todo| matches!(todo, Todo::Wish(Wish::OpenSystemSettings));
        let restarts: Does = |todo| matches!(todo, Todo::Restart);
        let reads: Does = |todo| matches!(todo, Todo::Open(Window::FirstSteps));
        let lacks = |id: &str, missing, comes| lacking(id, missing, comes, ready());
        for (view, what_for, button, does) in [
            (without_claude(program, false), "Who thinks", "Choose", reads),
            (
                lacks("claude-code", program, false),
                "Claude Code is missing",
                "Install",
                claude,
            ),
            (
                lacks("claude-code", sign_in, true),
                "Signed out of Claude",
                "Sign in",
                claude,
            ),
            (
                lacks("chatgpt", sign_in, false),
                "Signed out of ChatGPT",
                "Sign in",
                chatgpt,
            ),
            (installed(), "What is sent", "Read", reads),
            (agreed(installed()), "Hear you", "Allow", allows),
            (blind(), "See your screen", "Allow", allows),
            (refused(), "Hear you", "Allow", settings),
            (stale(), "See your screen", "Restart Dardo", restarts),
        ] {
            let mut own = own();
            let [row] = &wrong(&view)[..] else {
                panic!("{what_for}: one thing at a time");
            };
            assert_eq!(row.words, what_for);
            shown(&view).press(&format!("{button}, {what_for}"), &mut own);
            assert!(
                !own.todo.is_empty() && own.todo.iter().all(does),
                "{what_for}, {button}"
            );
        }
    }

    #[test]
    fn while_macos_asks_or_claude_code_comes_there_is_nothing_to_press() {
        let comes = lacking("claude-code", Some(Missing::Program), true, ready());
        assert!(matches!(allowing().asked, Some((Lack::Accessibility, Way::Asks))));
        for (view, what_for) in [
            (comes, "Installing Claude Code"),
            (allowing(), "Click and type for you"),
        ] {
            let [row] = &wrong(&view)[..] else {
                panic!("{what_for}: one thing at a time");
            };
            assert_eq!((&*row.words, row.mark), (what_for, Some(Mark::Runs)));
            assert!(row.controls.is_empty());
        }
    }

    #[test]
    fn a_problem_comes_with_what_puts_it_right() {
        let mut own = own();
        let page = shown(&broken(Fix::Again));
        assert_eq!(page.words()[1], "It does not work");
        assert_eq!(page.0[1].tip, "It does not work, and this is why.");
        page.press("Try again", &mut own);
        assert!(matches!(own.wishes()[..], [Wish::Again]));
        // What that one lacks is asked for there, and there are others.
        shown(&broken(Fix::Models)).press("Choose", &mut own);
        assert!(matches!(
            std::mem::take(&mut own.todo)[..],
            [Todo::Open(Window::General)]
        ));
        let some_apps = shown(&broken(Fix::OpenSettings));
        assert_eq!(some_apps.words()[1], "Some apps are not allowed");
        some_apps.press("Allow", &mut own);
        assert!(matches!(own.wishes()[..], [Wish::OpenSystemSettings]));
    }

    #[test]
    fn it_says_why_it_cannot_hear_them_and_that_is_all() {
        let waits = View {
            live_waits: Some(Notice::new("Live waits", "The microphone is gone.")),
            ..doing(Label::Listening)
        };
        for (view, why) in [(&waits, "Live waits"), (&on_a_call(), "Zoom uses the microphone")] {
            assert_eq!(shown(view).words()[..2], ["Can't hear you", why]);
            let [row] = &wrong(view)[..] else {
                panic!("it goes on by itself");
            };
            assert!(row.controls.is_empty());
        }
        let mut own = own();
        own.keyboard.dictates = true;
        let problem = broken(Fix::Again).problem;
        let all = page(&View { problem, ..waits }, &own);
        assert_eq!(
            all.words()[1..3],
            ["It does not work", "Settings"],
            "one thing at a time"
        );
    }

    #[test]
    fn behind_a_closed_lid_they_take_another_microphone() {
        let (view, name) = (samples::shut(), "Change microphone");
        let mut own = own();
        own.microphones[0].is_shut = true;
        let there = page(&view, &own);
        assert_eq!(there.words()[1], "The lid is closed");
        assert!(there.0[1].tip.starts_with("With the lid closed"));
        assert_eq!(there.options(name), (vec!["Studio Display Microphone"], None));
        there.choose(name, "Studio Display Microphone", &mut own);
        assert_eq!(own.changed(&view.settings).microphone.as_deref(), Some("2"));
        own.microphones.truncate(1);
        let alone = page(&view, &own);
        assert_eq!(alone.words()[1], "Open the lid or connect a microphone");
        assert!(!alone.has(name), "there is none to take");
    }

    #[test]
    fn it_says_that_it_records_them_for_as_long_as_it_does() {
        let says = |view: &View, records_voice| {
            let view = samples::with(view.clone(), |settings| settings.records_voice = records_voice);
            let mut runs = shown(&view).0.into_iter().filter(|row| row.mark == Some(Mark::Runs));
            runs.next().map(|row| row.words)
        };
        assert_eq!(says(&ready(), true).as_deref(), Some("Recording your voice"));
        for (view, on) in [(ready(), false), (muted(), true), (on_a_call(), true)] {
            assert_eq!(says(&view, on), None, "{:?}", view.talk);
        }
    }
}
