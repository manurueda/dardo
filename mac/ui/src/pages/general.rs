//! What is about all of it: who thinks, how it looks, and in which language.

use dardo_app::{Settings, Used, View};
use dardo_language::window::Texts;
use dardo_language::{Written, texts};
use dardo_protocol::Mode;
use dardo_stage::TextSize;
use dardo_text::unicode::lower_without_marks;
use dardo_voice::login_item::State;

use super::{apart, minds, model, with_a_note};
use crate::own::{Login, Own, Todo, Trouble};
use crate::page::{Page, Row, Sign, choice, line, sets, switch};

pub fn page(view: &View, own: &Own) -> Page {
    let settings = &view.settings;
    let texts = &texts(view.shown_in).window;
    let mut does = behind(settings, texts);
    does.extend([text_size(settings, texts), language(settings, texts)]);
    does.extend(at_login(&own.login, texts));
    let mut shows = vec![arrow(settings, texts), list_in_corner(view)];
    shows.extend(limits(view));
    let mut thinks = minds::rows(view, own);
    thinks.extend(model::row(view, own));
    let all = [thinks, apart(does), apart(shows)];
    Page(all.into_iter().flatten().collect())
}

/// On, they keep their mouse: Dardo works behind their windows. What that means stands below it only then.
fn behind(settings: &Settings, texts: &Texts) -> Vec<Row> {
    let is_on = settings.mode == Mode::Background;
    let is_behind = switch(is_on, sets(stay_behind));
    let how = is_on.then(|| texts.stays_behind.to_owned());
    with_a_note(line(texts.works_behind).signed(Sign::Behind).with(is_behind), how)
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

    use super::*;
    use crate::testing::samples::{ready, used_up};

    const MODEL: &str = "Model and effort";
    const BEHIND: &str = "Let me use my Mac while it works";
    const HOW: &str = "It works behind your windows and tells you when it is done.";
    const SIZE: &str = "Text size of answers";
    const LANGUAGE: &str = "Language";
    const LOGIN: &str = "Open at login";
    const ARROW: &str = "Show the arrow beside my mouse";
    const LIST: &str = "Show my list in the corner";
    const LIMITS: &str = "Show my Claude usage in the menu bar";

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
            [MODEL, BEHIND, SIZE, LANGUAGE, LOGIN, ARROW, LIST, LIMITS]
        );
    }

    #[test]
    fn a_control_changes_its_own_setting_and_no_other() {
        let (mut own, usual) = (Own::default(), Settings::default());
        let page = shown(&own);
        page.turn(ARROW, !usual.companion, &mut own);
        page.turn(LIST, !usual.list_in_corner, &mut own);
        page.turn(LIMITS, !usual.shows_limits, &mut own);
        page.choose(SIZE, "Large", &mut own);
        page.choose(LANGUAGE, "Español", &mut own);
        let expected = Settings {
            companion: !usual.companion,
            list_in_corner: !usual.list_in_corner,
            shows_limits: !usual.shows_limits,
            text_size: TextSize::Large,
            shown_in: Some("es".into()),
            ..usual.clone()
        };
        assert_eq!(own.changed(&usual), expected);
        let usual = shown(&Own::default());
        for name in [ARROW, LIST] {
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
