//! What is about all of it: how it hears, how it looks, and in which language.

use dardo_app::{Settings, Used, View, Wish};
use dardo_language::window::Texts;
use dardo_language::{Written, texts};
use dardo_protocol::Mode;
use dardo_stage::TextSize;
use dardo_text::unicode::lower_without_marks;
use dardo_voice::login_item::State;

use super::{aloud, apart, minds, with_a_note};
use crate::own::{Login, Own, Todo, Trouble};
use crate::page::{Page, Row, Sign, bare, button, choice, heading, line, sets, switch, ways};

pub fn page(view: &View, own: &Own) -> Page {
    let settings = &view.settings;
    let texts = &texts(view.shown_in).window;
    let mut hears = when_it_listens(settings, texts);
    hears.push(microphone(settings, own, texts));
    hears.push(numbers(settings, texts));
    hears.extend(aloud::rows(view, own, texts));
    let mut does = behind(settings, texts);
    does.extend([text_size(settings, texts), language(settings, texts)]);
    let mut shows = vec![
        arrow(settings, texts),
        list_in_corner(view),
        in_screenshots(settings, texts),
    ];
    shows.extend(limits(view));
    let all = [
        minds::rows(view, own),
        hears,
        apart(does),
        at_login(&own.login, texts),
        programs(view, texts),
        apart(shows),
    ];
    Page(all.into_iter().flatten().collect())
}

fn when_it_listens(settings: &Settings, texts: &Texts) -> Vec<Row> {
    let all = vec![
        (false, Sign::Microphone, texts.all_the_time),
        (true, Sign::Press, texts.while_i_hold),
    ];
    let ways = ways(all, &settings.holds_to_talk, sets(Settings::hold_to_talk));
    vec![heading(texts.when_it_listens), bare(ways.named(texts.when_it_listens))]
}

fn microphone(settings: &Settings, own: &Own, texts: &Texts) -> Row {
    let here = own
        .microphones
        .iter()
        .map(|one| (Some(one.id.clone()), one.name.clone()));
    let usual = (None, texts.system_default.to_owned());
    let mut options: Vec<_> = [usual].into_iter().chain(here).collect();
    if !options.iter().any(|(id, _)| *id == settings.microphone) {
        options.push((settings.microphone.clone(), texts.not_connected.to_owned()));
    }
    let choose = sets(|settings, id| settings.microphone = id);
    let choice = choice(options, &settings.microphone, choose);
    line(texts.microphone).signed(Sign::Microphone).with(choice)
}

/// On, they keep their mouse: Dardo works behind their windows. What that means stands below it only then.
fn behind(settings: &Settings, texts: &Texts) -> Vec<Row> {
    let is_on = settings.mode == Mode::Background;
    let is_behind = switch(is_on, sets(stay_behind));
    let how = is_on.then(|| texts.stays_behind.to_owned());
    with_a_note(line(texts.works_behind).signed(Sign::Behind).with(is_behind), how)
}

/// Nobody has to teach it these.
fn numbers(settings: &Settings, texts: &Texts) -> Row {
    let are_heard = switch(settings.numbers, sets(|settings, on| settings.numbers = on));
    let row = line(texts.numbers).noted(texts.that_tab).signed(Sign::Tabs);
    row.with(are_heard)
}

/// Otherwise it uses their mouse and keyboard, and they have just said so.
fn stay_behind(settings: &mut Settings, on: bool) {
    settings.mode = if on { Mode::Background } else { Mode::Drive };
    settings.drive |= !on;
}

fn text_size(settings: &Settings, texts: &Texts) -> Row {
    let sizes = [
        (TextSize::Standard, texts.standard),
        (TextSize::Large, texts.large),
        (TextSize::ExtraLarge, texts.extra_large),
    ];
    let sizes = sizes.map(|(size, name)| (size, name.to_owned())).into();
    let choose = sets(|settings, size| settings.text_size = size);
    let choice = choice(sizes, &settings.text_size, choose);
    line(texts.text_size).signed(Sign::Size).with(choice)
}

fn at_login(Login { state, trouble }: &Login, texts: &Texts) -> Vec<Row> {
    // Only an app in its bundle can.
    if *state == State::Unavailable {
        return vec![];
    }
    let opens = switch(*state != State::Off, |on, own| own.todo.push(Todo::OpenAtLogin(on)));
    let is_waiting = *state == State::NeedsApproval;
    let approve = is_waiting.then(|| texts.approve_login.to_owned());
    let refused = trouble.as_ref().map(|Trouble { wanted, why }| match wanted {
        true => texts.at_login_stays_off(why),
        false => texts.at_login_stays_on(why),
    });
    with_a_note(
        line(texts.at_login).signed(Sign::Login).with(opens),
        refused.or(approve),
    )
}

/// Claude Code is one of them, and hears of Dardo here.
fn programs(view: &View, texts: &Texts) -> Vec<Row> {
    let settings = &view.settings;
    let may = switch(settings.programs_ask, sets(|settings, on| settings.programs_ask = on));
    let mut rows = vec![line(texts.programs).signed(Sign::Plug).with(may)];
    if settings.programs_ask {
        let claude = line("Claude Code").close().under();
        let add = || button(texts.add, |own| own.wish(Wish::AddToClaude)).named(texts.add_to_claude);
        rows.push(match view.added_to_claude {
            true => claude.noted(texts.added),
            false => claude.with(add()),
        });
    }
    rows
}

/// Off, it still comes with all that it has to tell.
fn arrow(settings: &Settings, texts: &Texts) -> Row {
    let stays = switch(settings.companion, sets(|settings, on| settings.companion = on));
    line(texts.arrow).signed(Sign::Arrow).with(stays)
}

/// Off, it still comes when something on it changes.
fn list_in_corner(view: &View) -> Row {
    let stays = switch(
        view.settings.list_in_corner,
        sets(|settings, on| settings.list_in_corner = on),
    );
    line(texts(view.shown_in).list.in_corner).signed(Sign::List).with(stays)
}

/// What the model sees of it does not change with this.
fn in_screenshots(settings: &Settings, texts: &Texts) -> Row {
    let is_there = switch(
        settings.in_screenshots,
        sets(|settings, on| settings.in_screenshots = on),
    );
    line(texts.in_screenshots).signed(Sign::Screen).with(is_there)
}

/// There is little room in the menu bar: it stands there only for who wants it.
fn limits(view: &View) -> Vec<Row> {
    let texts = &texts(view.shown_in).limits;
    let is_there = switch(
        view.settings.shows_limits,
        sets(|settings, on| settings.shows_limits = on),
    );
    let why_not = (view.used == Used::NoPlan).then(|| texts.no_plan.to_owned());
    with_a_note(line(texts.shows).signed(Sign::Gauge).with(is_there), why_not)
}

/// Of the windows and the cards. What it answers is in the language that they speak.
fn language(settings: &Settings, texts: &Texts) -> Row {
    let mut all: Vec<_> = Written::all().collect();
    // Čeština stands among those with a C.
    all.sort_by_cached_key(|language| lower_without_marks(language.name()));
    let written = all
        .iter()
        .map(|language| (Some(language.code().to_owned()), language.name().to_owned()));
    let usual = (None, texts.as_this_mac.to_owned());
    let options: Vec<_> = [usual].into_iter().chain(written).collect();
    let choose = sets(|settings, code| settings.shown_in = code);
    let choice = choice(options, &settings.shown_in, choose);
    line(texts.language).signed(Sign::Globe).with(choice)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dardo_voice::Input;

    use super::*;
    use crate::testing::samples::{holds, ready, used_up};

    const WHEN: &str = "When it listens";
    const MICROPHONE: &str = "Microphone";
    const ALOUD: &str = "Speak out loud";
    const NUMBERS: &str = "“One”, “two”, “three” …";
    const BEHIND: &str = "Let me use my Mac while it works";
    const HOW: &str = "It works behind your windows and tells you when it is done.";
    const SIZE: &str = "Text size of answers";
    const LOGIN: &str = "Open at login";
    const PROGRAMS: &str = "Let other programs use Dardo";
    const ADD: &str = "Add to Claude Code";
    const ARROW: &str = "Show the arrow beside my mouse";
    const LIST: &str = "Show my list in the corner";
    const IN_SCREENSHOTS: &str = "Show Dardo in screenshots and recordings";
    const LIMITS: &str = "Show my Claude usage in the menu bar";
    const LANGUAGE: &str = "Language";

    fn with(settings: Settings) -> View {
        View {
            settings: Arc::new(settings),
            ..View::default()
        }
    }

    fn shown(own: &Own) -> Page {
        page(&ready(), own)
    }

    #[test]
    fn there_is_only_this() {
        assert_eq!(
            shown(&Own::default()).words(),
            [
                WHEN,
                MICROPHONE,
                NUMBERS,
                "That tab of the terminal",
                ALOUD,
                BEHIND,
                SIZE,
                LANGUAGE,
                LOGIN,
                PROGRAMS,
                ARROW,
                LIST,
                IN_SCREENSHOTS,
                LIMITS
            ]
        );
    }

    #[test]
    fn it_listens_all_the_time_or_while_they_hold_the_keys() {
        let muted = Settings {
            live: false,
            ..Settings::default()
        };
        for (before, way, live, holds_to_talk) in [
            (Settings::default(), "While I hold the keys", false, true),
            (muted, "While I hold the keys", false, true),
            (Settings::clone(&holds().settings), "All the time", true, false),
        ] {
            let (page, mut own) = (page(&with(before.clone()), &Own::default()), Own::default());
            let (ways, chosen) = page.options(WHEN);
            assert_eq!(ways, ["All the time", "While I hold the keys"]);
            assert_ne!(chosen, Some(way));
            page.choose(WHEN, way, &mut own);
            let expected = Settings {
                live,
                holds_to_talk,
                ..before.clone()
            };
            assert_eq!(own.changed(&before), expected);
        }
    }

    #[test]
    fn a_control_changes_its_own_setting_and_no_other() {
        let mut own = Own {
            microphones: vec![Input {
                id: "2".into(),
                name: "AirPods".into(),
                is_shut: false,
            }],
            ..Own::default()
        };
        let usual = Settings::default();
        let page = shown(&own);
        page.turn(NUMBERS, !usual.numbers, &mut own);
        page.turn(ARROW, !usual.companion, &mut own);
        page.turn(LIST, !usual.list_in_corner, &mut own);
        page.turn(IN_SCREENSHOTS, !usual.in_screenshots, &mut own);
        page.turn(LIMITS, !usual.shows_limits, &mut own);
        page.turn(PROGRAMS, !usual.programs_ask, &mut own);
        page.choose(MICROPHONE, "AirPods", &mut own);
        page.choose(SIZE, "Large", &mut own);
        page.choose(LANGUAGE, "Español", &mut own);
        let expected = Settings {
            numbers: !usual.numbers,
            companion: !usual.companion,
            list_in_corner: !usual.list_in_corner,
            in_screenshots: !usual.in_screenshots,
            shows_limits: !usual.shows_limits,
            programs_ask: !usual.programs_ask,
            microphone: Some("2".into()),
            text_size: TextSize::Large,
            shown_in: Some("es".into()),
            ..usual.clone()
        };
        assert_eq!(own.changed(&usual), expected);
        let usual = shown(&Own::default());
        for name in [NUMBERS, ARROW, LIST, IN_SCREENSHOTS] {
            assert!(usual.is_on(name), "{name}: until they do not");
        }
        assert!(!usual.is_on(LIMITS), "not until they want it");
    }

    #[test]
    fn it_works_behind_their_windows_or_with_their_mouse() {
        let page = |settings: &Settings| page(&with(settings.clone()), &Own::default());
        let (mut own, drives) = (Own::default(), Settings::default());
        assert!(!page(&drives).is_on(BEHIND));
        page(&drives).turn(BEHIND, true, &mut own);
        let behind = Settings {
            drive: false,
            ..own.changed(&drives)
        };
        assert_eq!(behind.mode, Mode::Background);
        assert!(page(&behind).is_on(BEHIND));
        page(&behind).turn(BEHIND, false, &mut own);
        let drives = own.changed(&behind);
        assert_eq!((drives.mode, drives.drive), (Mode::Drive, true), "nothing is asked");
    }

    #[test]
    fn what_that_means_stands_below_it_while_it_is_on() {
        let page = |mode| {
            let settings = Settings {
                mode,
                ..Settings::default()
            };
            page(&with(settings), &Own::default())
        };
        assert!(!page(Mode::Drive).words().contains(&HOW));
        assert_eq!(note(&page(Mode::Background), BEHIND), HOW);
    }

    #[test]
    fn it_says_why_there_is_no_number() {
        let words = |used| {
            let view = View { used, ..used_up(94) };
            page(&view, &Own::default()).words().join(", ")
        };
        assert!(words(Used::NoPlan).ends_with(&format!("{LIMITS}, Only with a Claude plan")));
        assert!(words(Used::Unknown).ends_with(LIMITS));
    }

    #[test]
    fn a_language_has_the_name_that_its_people_give_it() {
        let options = |shown_in: Option<Written>| {
            let settings = Settings {
                shown_in: shown_in.map(|language| language.code().to_owned()),
                ..Settings::default()
            };
            let view = View {
                shown_in,
                ..with(settings)
            };
            let page = page(&view, &Own::default());
            let name = if shown_in.is_some() { "Idioma" } else { LANGUAGE };
            let (options, chosen) = page.options(name);
            let own = |words: Vec<&str>| words.into_iter().map(str::to_owned).collect::<Vec<_>>();
            (own(options), chosen.map(str::to_owned))
        };
        let (names, chosen) = options(None);
        assert_eq!(chosen.as_deref(), Some("As this Mac"));
        assert_eq!(names[0], "As this Mac");
        assert!(
            ["English", "Español"]
                .iter()
                .all(|own| names.iter().any(|name| name == own))
        );
        assert_eq!(names.len(), 1 + Written::all().count());
        assert!(names[1..].is_sorted_by_key(|name| lower_without_marks(name)));
        let (names, chosen) = options(Written::of("es"));
        assert_eq!(names[0], "El de este Mac");
        assert_eq!(chosen.as_deref(), Some("Español"));
    }

    #[test]
    fn claude_code_hears_of_it_once_other_programs_may_ask() {
        let shown = |programs_ask, added_to_claude| {
            let settings = Settings {
                programs_ask,
                ..Settings::default()
            };
            let view = View {
                added_to_claude,
                ..with(settings)
            };
            page(&view, &Own::default())
        };
        let off = shown(false, false);
        assert!(!off.is_on(PROGRAMS) && !off.has(ADD));
        let (on, mut own) = (shown(true, false), Own::default());
        assert!(on.is_on(PROGRAMS));
        on.press(ADD, &mut own);
        assert!(matches!(own.wishes()[..], [Wish::AddToClaude]));
        let added = shown(true, true);
        assert!(added.words().contains(&"Added") && !added.has(ADD));
        assert!(!shown(false, true).words().contains(&"Added"));
    }

    #[test]
    fn answers_come_in_three_sizes() {
        let sizes = vec!["Standard", "Large", "Extra large"];
        let options = |page: &Page| {
            let (options, chosen) = page.options(SIZE);
            assert_eq!(options, sizes);
            chosen.map(str::to_owned)
        };
        assert_eq!(options(&shown(&Own::default())).as_deref(), Some("Standard"));
        let large = Settings {
            text_size: TextSize::ExtraLarge,
            ..Settings::default()
        };
        assert_eq!(
            options(&page(&with(large), &Own::default())).as_deref(),
            Some("Extra large")
        );
    }

    #[test]
    fn a_microphone_that_is_gone_stays_the_one() {
        let settings = Settings {
            microphone: Some("2".into()),
            ..Settings::default()
        };
        let page = page(&with(settings), &Own::default());
        assert_eq!(
            page.options(MICROPHONE),
            (
                vec!["System default", "One that is not connected"],
                Some("One that is not connected")
            )
        );
    }

    /// What is said under the row with this name.
    fn note<'a>(page: &'a Page, name: &str) -> &'a str {
        let place = page.0.iter().position(|row| row.words == name).unwrap();
        let below = &page.0[place + 1];
        assert!(below.is_under, "{}", below.words);
        &below.words
    }

    #[test]
    fn it_opens_at_login_when_macos_lets_it() {
        let with = |state| {
            let login = Login { state, trouble: None };
            shown(&Own {
                login,
                ..Own::default()
            })
        };
        let mut own = Own::default();
        assert!(!with(State::Off).is_on(LOGIN));
        with(State::Off).turn(LOGIN, true, &mut own);
        assert!(matches!(own.todo[..], [Todo::OpenAtLogin(true)]));
        assert!(with(State::On).is_on(LOGIN));
        // The user has to approve it in the System Settings, and can take it back here.
        let waits = with(State::NeedsApproval);
        assert!(waits.is_on(LOGIN));
        assert_eq!(
            note(&waits, LOGIN),
            "Approve it in System Settings > General > Login Items & Extensions"
        );
        assert!(!with(State::Unavailable).has(LOGIN));
    }

    #[test]
    fn it_says_why_macos_did_not_let_it() {
        for (wanted, state, says) in [
            (true, State::Off, "Could not turn it on: not allowed"),
            (false, State::On, "Could not turn it off: not allowed"),
        ] {
            let trouble = Some(Trouble {
                wanted,
                why: "not allowed".into(),
            });
            let page = shown(&Own {
                login: Login { state, trouble },
                ..Own::default()
            });
            assert_eq!((page.is_on(LOGIN), note(&page, LOGIN)), (!wanted, says));
        }
    }
}
