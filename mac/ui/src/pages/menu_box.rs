//! The panel that opens from the menu bar: how things are now, what is wrong if
//! anything is, the settings, and what was used. What is over is in the history.

use dardo_app::{Fix, Notice, Problem, Status, Talk, View, Wish};
use dardo_language::{Texts, texts};
use dardo_protocol::brain::End;

use super::account::paid_by;
use super::first_steps::{self, Step};
use super::how::how;
use super::mute_keys::{self, keys, trouble};
use super::order::{line_of, line_of_open};
use super::tokens::used_today;
use super::{apart, history};
use crate::clock::Day;
use crate::own::{Own, Todo};
use crate::page::{Light, Look, Mark, Page, Row, Sign, bare, button, choice, label, line, pale, primary, sets, switch};
use crate::shown::Window;

pub fn page(view: &View, own: &Own) -> Page {
    let texts = texts(view.shown_in);
    let wrong = what_is_wrong(view, own, texts);
    let last = match last_order(view, own) {
        None if wrong.is_none() => first_words(view, texts),

        last => last,
    };
    let used = paid_by(view, own).into_iter().chain(used_today(view, own));
    let all = [
        vec![head(view, own, wrong.as_ref(), texts)],
        wrong.into_iter().collect(),
        apart(last.into_iter().collect()),
        apart(used.collect()),
        vec![settings(texts)],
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

    let stopped = view.download.as_ref().filter(|download| download.is_over);
    let stopped = stopped.and_then(|download| download.share.as_ref().err());
    let waits = view.live_waits.as_ref().map(|why| match view.is_shut {
        true => shut(why, own, texts),
        false if stopped == Some(&why.full) => try_again(why, texts),
        false => in_a_line(why),
    });
    // Nothing waits for it there, and any other model writes down what they say.
    let is_deaf = view.settings.holds_to_talk && !view.speech.iter().any(|model| model.is_here);
    let stopped = stopped.filter(|_| is_deaf).map(|why| {
        let notice = Notice::new(texts.notices.speech_model_stopped.short, why);
        try_again(&notice, texts)
    });
    let another_app = match &view.talk {
        Talk::Waits(why) => Some(line(why)),
        _ => None,
    };
    problem.or(waits).or(stopped).or(another_app).or(keys)
}

fn in_a_line(notice: &Notice) -> Row {
    line(&*notice.short).hinted(&*notice.full)
}

fn try_again(notice: &Notice, texts: &Texts) -> Row {
    in_a_line(notice).with(primary(texts.menu_box.try_again, |own| own.wish(Wish::Again)))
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
        _ => try_again(notice, texts),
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

/// It invites them to look: a line like the ones over it is not seen.
fn settings(texts: &Texts) -> Row {
    let see = button(texts.menu_box.see_options, |own| own.open(Window::Settings));
    bare(see.signed(Sign::Gear).looks(Look::Invites)).loose()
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

    use dardo_app::{Missing, Settings, SpeechModel, Way};
    use dardo_data::Lack;
    use dardo_language::Written;
    use dardo_protocol::Label;
    use dardo_protocol::brain::{Order, OrderBegan};

    use super::*;
    use crate::page::{Gap, Ground, Kind, Service, Tally};
    use crate::testing::samples::{
        self, NOW, allowing, blind, holds, installed, lacking, new, on_a_call, order, own, ready, refused, stale,
        without_claude, without_internet, worked, working,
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

    fn tally_of(row: &Row) -> Option<&Tally> {
        row.controls.iter().find_map(|control| match &control.kind {
            Kind::Tally(tally) => Some(tally),
            _ => None,
        })
    }

    /// What stands between how it is and what was used, or the key to the settings.
    fn wrong(view: &View) -> Vec<Row> {
        let rows = shown(view).0.into_iter().skip(1);
        let is_the_key = |row: &Row| row.controls.iter().any(|control| control.name == "See options");
        rows.take_while(|row| tally_of(row).is_none() && !is_the_key(row))
            .collect()
    }

    #[test]
    fn there_is_only_this() {
        let page = shown(&ready());
        assert_eq!(page.words(), ["Listening", "v1.2.3"]);
        for name in ["Mute and unmute", "Live", "See options", "Quit Dardo"] {
            assert!(page.has(name), "{name}");
        }
    }

    /// Of what nobody knows there is nothing, and no hole.
    #[test]
    fn what_was_used_is_on_one_plate() {
        let who = "ana.fernandez.design@studio.example.com";
        let of = samples::paid_by;
        let limit = || samples::used_up(17);
        let plan = ["17%", "Renews", "Monday at 07:00"];
        let today = ["Today", "1.2M", "IN", "34k", "OUT", "$0.99"];
        for (view, says) in [
            (of(who, worked(limit())), vec![&[who][..], &plan, &today]),
            (worked(limit()), vec![&["Claude"], &plan, &today]),
            (of(who, worked(ready())), vec![&[who], &today]),
            (worked(ready()), vec![&today]),
            (of(who, limit()), vec![&[who], &plan]),
            (limit(), vec![&["Claude"], &plan]),
            (of(who, ready()), vec![&[who]]),
            (ready(), vec![]),
        ] {
            let page = shown(&view);
            let says = says.concat();
            let words = page.words();
            assert_eq!(words[1..words.len() - 1], says);
            let plate: Vec<&Row> = page.0.iter().filter(|row| tally_of(row).is_some()).collect();
            assert_eq!(plate.is_empty(), says.is_empty());
            let gaps: Vec<Gap> = plate.iter().map(|row| row.gap).collect();
            let as_one = [Gap::Wide, Gap::Usual];
            assert_eq!(gaps, as_one[..gaps.len()], "{says:?}");
            // Under it is the key, and under that how one ends it.
            let after = &page.0[1 + plate.len()..];
            assert_eq!(after.len(), 2, "{says:?}");
            assert!(after.iter().all(|row| row.ground == Ground::Window));
            assert_eq!(after[0].controls[0].name, "See options");
        }
    }

    /// What there is no room for is under the pointer, and is what one hears.
    #[test]
    fn whoever_waits_or_hears_it_has_all_of_it_in_words() {
        let page = shown(&samples::paid_by("ana@example.com", worked(samples::used_up(17))));
        let all: Vec<(&Row, &Tally)> = page.0.iter().filter_map(|row| Some((row, tally_of(row)?))).collect();
        let [(plan, of_the_plan), (today, of_today)] = all[..] else {
            panic!("two lines")
        };
        let usage = "Claude usage: 17% of this week, until Monday 07:00";
        assert_eq!(
            (&*plan.tip, &*of_the_plan.heard, &*of_the_plan.more),
            (usage, usage, "")
        );
        let (used, more) = (
            "1.2M in, 34k out, about $0.99",
            "1.1M of what it read came from the cache.\nAt API prices. Your plan covers it.",
        );
        assert_eq!((&*of_today.heard, &*of_today.more), (used, more));
        assert_eq!(today.tip, format!("{used}\n{more}"));
    }

    /// Nothing else is for the user alone, and the name of the service is for everybody.
    #[test]
    fn only_the_address_is_private() {
        let private = |view: &View| {
            let page = shown(view);
            let all = page.0.iter().filter_map(tally_of).filter(|tally| tally.is_private);
            all.map(|tally| (tally.service, tally.of.clone())).collect::<Vec<_>>()
        };
        let both = samples::recorded();
        assert_eq!(private(&both), []);
        assert_eq!(private(&samples::used_up(17)), []);
        assert_eq!(private(&samples::paid_by("", both.clone())), [], "a key has no address");
        let ana = "ana@example.com";
        assert_eq!(
            private(&samples::paid_by(ana, both)),
            [(Some(Service::Claude), ana.to_owned())]
        );
    }

    #[test]
    fn who_reads_spanish_reads_all_of_it_in_spanish() {
        let shown_in = Written::of("es");
        let mut own = own();
        own.clock.language = shown_in;
        let view = |view: View| View { shown_in, ..view };
        let page_of = |view: &View| page(view, &own);
        let new = page_of(&view(new()));
        assert_eq!(new.words(), ["Arrancando", "Di «abre Notas»", "v1.2.3"]);
        for name in ["Silenciar y volver a oír", "Escuchar", "Ver opciones", "Salir de Dardo"] {
            assert!(new.has(name), "{name}");
        }
        let used = page_of(&view(worked(samples::used_until(17, samples::THURSDAY))));
        let says = [
            "Claude",
            "17 %",
            "Se renueva",
            "El jueves a las 9:30",
            "Hoy",
            "1,2M",
            "IN",
            "34k",
            "OUT",
            "0,99 $",
        ];
        assert_eq!(used.words()[1..11], says);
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
        assert_eq!(page.0[0].tip, "Hold Control to talk.");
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
            let page = page(&view, &own);
            assert_eq!((page.words()[1], page.words().len()), ("macOS uses ⌘Space", 3));
        }

        waits.press("Cancel", &mut own);
        assert_eq!(page(&ready(), &own).words()[0], "Listening");
        own.keyboard.dictates = true;
        assert_eq!(page(&ready(), &own).words()[1], "These keys are taken");
    }

    #[test]
    fn it_leads_to_the_settings_and_to_the_end() {
        let mut own = own();
        shown(&ready()).press("See options", &mut own);
        shown(&ready()).press("Quit Dardo", &mut own);
        assert!(matches!(own.todo[..], [Todo::Open(Window::Settings), Todo::Quit]));
    }

    /// The words of the row that opens the history, with what is beside them.
    fn told(view: &View) -> Option<(String, String, Option<Mark>)> {
        let mut rows = shown(view).0.into_iter();
        let row = rows.find(|row| row.press.is_some())?;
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
        assert_eq!(all.words()[1], "It does not work");
        assert_eq!(all.words().len(), 3, "one thing at a time, and then the foot");
    }

    /// A try costs them as much as the model is large, so it is for them to say.
    #[test]
    fn a_model_that_is_fetched_no_more_comes_with_the_button_for_it() {
        let stopped = samples::without_model();
        let holds = View {
            download: stopped.download.clone(),
            ..holds()
        };
        for view in [&stopped, &holds] {
            let (mut own, page) = (own(), shown(view));
            assert_eq!(page.words()[1], "No speech model");
            assert!(page.0[1].tip.starts_with("The speech model did not come: "));
            page.press("Try again", &mut own);
            assert!(matches!(own.wishes()[..], [Wish::Again]));
        }
        let other = SpeechModel {
            spec: "parakeet:v3".into(),
            is_here: true,
            hears: vec![],
        };
        let hears = View {
            speech: vec![other],
            ..holds
        };
        let muted = View {
            download: stopped.download,
            ..muted()
        };
        for (view, why) in [(hears, "another one hears them"), (muted, "they need none")] {
            assert!(wrong(&view).is_empty(), "{why}");
        }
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
