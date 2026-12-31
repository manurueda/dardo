//! Each window with all that can be in it.

use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use dardo_app::{Download, Fix, Missing, Notice, Problem, Settings, Talk, Update, View};
use dardo_data::Lack;
use dardo_knows::Wrong;
use dardo_language::Written;
use dardo_protocol::Label;
use dardo_protocol::brain::Tokens;
use dardo_ui::testing::{At, Own, Refused, Shown, Which, Window, Windows, samples};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSAccessibility, NSButton, NSControl, NSPopUpButton, NSScreen, NSStackView, NSTextView, NSView, NSWindow,
};
use objc2_foundation::{NSPoint, NSString};

use super::look;
use super::stage::Mac;

type Case = (Window, View);

/// Of the window with the list, and the one with the first steps.
const ALL: [Window; 9] = [
    Window::General,
    Window::Voice,
    Window::BeforeItActs,
    Window::Privacy,
    Window::Knows,
    Window::History,
    Window::Say,
    Window::News,
    Window::FirstSteps,
];

/// Those that have only our words. The user's are cut when they are long.
fn ours() -> Vec<Case> {
    let steps = [
        samples::new_here(),
        samples::installed(),
        samples::allowing(),
        samples::refused(),
        samples::stale(),
        samples::ready(),
    ];
    let steps = steps.map(|view| (Window::FirstSteps, view));
    let learn = [Window::Say, Window::News].map(|window| (window, samples::ready()));
    let shortcuts = samples::with_shortcuts(&[("agenda", "abre Calendar"), ("mail", "open Gmail")]);
    let knows = [samples::ready(), shortcuts].map(|view| (Window::Knows, view));
    let news = [
        Update::UpToDate,
        Update::Coming(samples::release()),
        Update::Out(samples::release()),
        Update::NoAnswer,
    ];
    let news = news.map(|update| (Window::General, samples::with_news(update)));
    let programs = samples::with(samples::ready(), |settings| settings.programs_ask = true);
    let pays = samples::with(samples::ready(), |settings| settings.pays = true);
    let many_keys = samples::with_keys("control+option+shift+cmd+space");
    let settings = [
        (Window::Voice, samples::aloud("es-ES")),
        (Window::Voice, samples::aloud("sv-SE")),
        (Window::Voice, many_keys),
        (Window::BeforeItActs, pays),
        (Window::Privacy, programs),
        (Window::Privacy, samples::ready()),
        (Window::Privacy, samples::recorded()),
        (Window::Privacy, samples::with_usage(false)),
    ];
    let lists = learn.into_iter().chain(knows);
    lists.chain(news).chain(settings).chain(steps).collect()
}

/// In every language that there is.
fn in_all_languages(cases: Vec<Case>) -> Vec<Case> {
    let written = Written::all().flat_map(|language| {
        let shown_in = Some(language);
        cases.iter().map(move |(window, view)| {
            let view = view.clone();
            (*window, View { shown_in, ..view })
        })
    });
    written.collect()
}

/// Lays it out, and tells of all that one can see in it.
pub fn each_seen(window: &NSWindow, tell: &mut dyn FnMut(&NSView)) {
    let page = window.contentView().expect("a window has one");
    page.layoutSubtreeIfNeeded();
    look::each(&page, &mut |view| {
        if !view.isHiddenOrHasHiddenAncestor() {
            tell(view);
        }
    });
}

/// Lays out one after the other, and collects what is wrong with each.
fn wrong(cases: Vec<Case>, own: &Own, is_wrong: fn(&NSWindow, &NSView) -> bool, mtm: MainThreadMarker) -> Vec<String> {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let mut all = vec![];
    for (shown, view) in cases {
        let window = &windows.frame(shown).window;
        windows.show(Shown::Window(shown).content(&view, own), true);
        each_seen(window, &mut |view| {
            if is_wrong(window, view) {
                all.push(format!("{shown:?}: {view:?} {:?}", view.accessibilityLabel()));
            }
        });
    }
    all
}

pub fn is_cut(_: &NSWindow, view: &NSView) -> bool {
    // Words that are cut can be read whole under the pointer. A row says more
    // of itself there.
    if view.toolTip().is_some() && view.downcast_ref::<NSStackView>().is_none() {
        return true;
    }
    let button = view.downcast_ref::<NSButton>();
    let is_text = view
        .accessibilityRole()
        .is_some_and(|role| role.to_string() == "AXStaticText");
    let [needs, has] = [view.intrinsicContentSize(), view.frame().size];
    // The next line has to be in sight too.
    if (is_text || button.is_some()) && needs.height > has.height + 0.5 {
        return true;
    }
    // One in a list of many has its own words, of the user or of a Mac.
    let is_ours = button.is_some_and(|button| button.downcast_ref::<NSPopUpButton>().is_none());
    is_ours && needs.width > has.width + 0.5
}

pub fn nothing_is_cut_off(mtm: MainThreadMarker) {
    let mut reads = samples::own();
    reads.sees_sent = true;
    let sent = [samples::with_usage(true), samples::told()].map(|view| (Window::Privacy, view));
    let mut learns = samples::own();
    learns.at = Some(At::Key);
    let key = vec![(Window::FirstSteps, samples::new_here())];
    for (cases, own) in [(ours(), samples::own()), (sent.into(), reads), (key, learns)] {
        let cut = wrong(in_all_languages(cases), &own, is_cut, mtm);
        assert!(cut.is_empty(), "{cut:#?}");
    }
}

/// What they asked for is theirs, and cut when it is long.
pub fn nothing_of_ours_is_cut_off_in_the_box(mtm: MainThreadMarker) {
    // As much as a day can take.
    let used = Tokens {
        input: 888_000_000,
        output: 888_000,
        microdollars: 8_888_000_000,
        ..Tokens::default()
    };
    let asks = View {
        doing: Some(Label::Asking),
        tokens: Some((used, samples::NOW)),
        ..samples::paid_by("ana.fernandez@example.com", samples::used_up(100))
    };
    let with_keys = |keys: &str| View {
        settings: samples::with_keys(keys).settings,
        ..asks.clone()
    };
    let own = samples::own();
    let mut records = samples::own();
    records.is_recording = true;
    let (program, sign_in) = (Some(Missing::Program), Some(Missing::SignIn));
    let cases = [
        (asks.clone(), &own),
        (asks.clone(), &records),
        (samples::on_a_call(), &own),
        (samples::shut(), &own),
        (samples::loading(), &own),
        (samples::without_model(), &own),
        (samples::without_internet(), &own),
        (samples::recorded(), &own),
        (samples::broken(), &own),
        (samples::without_claude(program, false), &own),
        (samples::without_claude(sign_in, false), &own),
        (samples::installed(), &own),
        (samples::allowing(), &own),
        (samples::refused(), &own),
        (samples::stale(), &own),
        (with_keys("cmd+k"), &own),
        (with_keys("option+space"), &own),
        (with_keys("control+option+shift+cmd+space"), &own),
    ];
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let window = windows.menu_box.open(None, Mac::default().display);
    for (view, own) in cases {
        let view = View {
            orders: Arc::default(),
            ..view
        };
        windows.show(Shown::Box.content(&view, own), true);
        each_seen(window, &mut |part| {
            let why = || (view.status(), &view.settings.talk, part.accessibilityLabel());
            assert!(!is_cut(window, part), "{part:?} {:?}", why());
        });
    }
}

/// All that the box can say when something is wrong or waits, or when they have
/// to do something first.
fn says_what_is_wrong(language: Written) -> Vec<(View, Own)> {
    let texts = language.texts();
    let says = &texts.notices;
    let fails = [
        says.cannot_be_stopped,
        says.settings_file,
        says.model,
        says.stopped,
        &says.not_ready("Claude Code"),
    ]
    .map(|short| (short.to_owned(), Fix::Again));
    let some_apps = (says.some_apps_only.short.to_owned(), Fix::OpenSettings);
    let needs_a_key = (says.not_ready("OpenRouter"), Fix::Models);
    let fails = fails.into_iter().chain([some_apps, needs_a_key]);
    let fails = fails.map(|(short, fix)| View {
        problem: Some(Problem {
            notice: Notice::new(&short, ""),
            fix,
        }),
        // Whoever is heard sees that it listens, whatever else went wrong.
        talk: Talk::Off,
        ..samples::ready()
    });
    let waits = [
        says.no_microphone.short,
        says.waits_for_microphone.short,
        says.waits_for_speech_model.short,
        says.live_stopped,
        says.nobody_runs_live.short,
        says.keeps_voice,
    ]
    .map(|short| View {
        live_waits: Some(Notice::new(short, "")),
        ..samples::ready()
    });
    let calls = [says.a_call, says.another_app, "Microsoft Teams"].map(|who| View {
        talk: Talk::Waits(says.on_a_call(who)),
        ..samples::ready()
    });
    let (program, sign_in) = (Some(Missing::Program), Some(Missing::SignIn));
    let nobody = samples::without_claude(program, false);
    let stopped = says.speech_model_stopped;
    let stopped = View {
        live_waits: Some(Notice::new(stopped.short, stopped.full(""))),
        download: Some(Download {
            spec: String::new(),
            share: Err(stopped.full("")),
            is_over: true,
        }),
        ..samples::ready()
    };
    let plans = [
        ("claude-code", program, false),
        ("claude-code", program, true),
        ("claude-code", sign_in, false),
        ("chatgpt", sign_in, false),
    ];
    let plans = plans.map(|(id, missing, comes)| samples::lacking(id, missing, comes, samples::ready()));
    let lacks = Lack::ALL.map(|lack| View {
        lacks: [lack].into(),
        asked: None,
        ..samples::allowing()
    });
    let steps = [
        samples::installed(),
        samples::allowing(),
        samples::refused(),
        samples::stale(),
        samples::shut(),
        samples::recorded(),
    ];
    let views = fails
        .chain(waits)
        .chain(calls)
        .chain([nobody, stopped])
        .chain(plans)
        .chain(lacks)
        .chain(steps);
    let mut all: Vec<_> = views.map(|view| (view, samples::own())).collect();

    let mut own = samples::own();
    own.microphones.truncate(1);
    own.microphones[0].is_shut = true;
    all.push((samples::shut(), own));
    let mut own = samples::own();
    own.keyboard.dictates = true;
    all.push((samples::ready(), own));
    let mut own = samples::own();
    let theirs = samples::with_keys("control+option+cmd+space");
    own.keyboard.taken = theirs.settings.talk.clone().into_iter().collect();
    all.push((theirs, own));
    let keys = ["cmd", "option+esc", "k", "shift+cmd+space", "cmd+space", "shift+cmd+3"];
    all.extend(keys.map(|keys| {
        let mut own = samples::own();
        own.record(true);
        own.pressed(keys.parse().expect("keys"), &Settings::default());
        assert!(own.refusal.is_some(), "{keys}");
        (samples::ready(), own)
    }));
    all.into_iter()
        .map(|(view, mut own)| {
            own.clock.language = Some(language);
            let shown_in = Some(language);
            (View { shown_in, ..view }, own)
        })
        .collect()
}

/// One line each, with the button that puts it right beside it, in every language.
pub fn what_is_wrong_is_one_line_of_the_box(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let window = windows.menu_box.open(None, Mac::default().display);
    let said = |(view, own): &(View, Own)| {
        windows.show(Shown::Box.content(view, own), true);
        let page = window.contentView().expect("a window has one");
        page.layoutSubtreeIfNeeded();
        let says = |part: Retained<NSView>| {
            let is_button = part.downcast_ref::<NSButton>().is_some();
            let words = look::words(&part).filter(|words| !words.is_empty() && !is_button)?;
            Some((words, part))
        };
        look::all(&page).into_iter().filter_map(says).collect::<Vec<_>>()
    };
    let one = said(&(samples::ready(), samples::own()));
    let high = |name: &str| {
        let (_, part) = one.iter().find(|(words, _)| words == name).expect(name);
        part.frame().size.height
    };
    let (line, small) = (high("Listening"), high("v1.2.3"));
    let words = |case: &(View, Own)| said(case).into_iter().map(|(words, _)| words);
    let english = says_what_is_wrong(Written::of("en").expect("it is there"));
    let english: Vec<HashSet<String>> = english.iter().map(|case| words(case).collect()).collect();
    let mut longer = BTreeSet::new();
    for language in Written::all() {
        for (case, english) in says_what_is_wrong(language).iter().zip(&english) {
            for (words, part) in said(case) {
                // Until a language has a new text, it says that in English.
                let is_theirs = language.code() == "en" || !english.contains(&words);
                let is_small = words == language.texts().menu_box.records;
                let high = if is_small { small } else { line };
                let is_longer = part.frame().size.height > high + 0.5;
                if is_theirs && (is_longer || part.toolTip().is_some()) {
                    longer.insert(format!("{}: {words}", language.code()));
                }
            }
        }
    }
    assert!(longer.is_empty(), "{longer:#?}");
}

/// The sign before a name is only seen, and so is how small it is.
pub fn voice_over_names_the_settings_and_how_to_quit(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let window = windows.menu_box.open(None, Mac::default().display);
    for (code, names) in [
        ("en", ["See options", "Quit Dardo"]),
        ("es", ["Ver opciones", "Salir de Dardo"]),
    ] {
        let view = View {
            shown_in: Written::of(code),
            ..samples::ready()
        };
        windows.show(Shown::Box.content(&view, &samples::own()), true);
        let page = window.contentView().expect("a window has one");
        for name in names {
            let button = look::named::<NSButton>(&page, name);
            let part = button.cell().expect("a button has one");
            let role = part.accessibilityRole().map(|role| role.to_string());
            assert_eq!(role.as_deref(), Some("AXButton"), "{name}");
            assert_eq!(unsaid(&button), None, "{name}");
        }
    }
}

/// Whose plan it is, then the counts and the bar as one sentence, and today the same. No number is heard twice, and
/// "Claude" only once.
pub fn what_was_used_is_heard_in_sentences(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let window = windows.menu_box.open(None, Mac::default().display);
    let used = samples::worked(samples::used_up(17));
    let usage = "Claude usage: 17% of this week, until Monday 07:00";
    let today = "1.2M in, 34k out, about $0.99";
    let more = "1.1M of what it read came from the cache.\nAt API prices. Your plan covers it.";
    let who = "ana@example.com";
    for (view, begins) in [
        (samples::paid_by(who, used.clone()), ["Claude", who]),
        (used, ["", "Claude"]),
    ] {
        windows.show(Shown::Box.content(&view, &samples::own()), true);
        let page = window.contentView().expect("a window has one");
        page.layoutSubtreeIfNeeded();
        let mut heard = vec![];
        look::each(&page, &mut |view| {
            if view.isAccessibilityElement() && view.downcast_ref::<NSControl>().is_none() {
                let name = view.accessibilityLabel().map(|name| name.to_string());
                let help = view.accessibilityHelp().map(|help| help.to_string());
                let says = look::words(view).or(name).unwrap_or_default();
                heard.extend((!says.is_empty()).then(|| (says, help.unwrap_or_default())));
            }
        });
        let [sign, whose] = begins;
        let says = [
            ("Listening", ""),
            (sign, ""),
            (whose, ""),
            (usage, ""),
            ("Today", ""),
            (today, more),
            ("v1.2.3", ""),
        ];
        let says = says.into_iter().filter(|(words, _)| !words.is_empty());
        let says: Vec<_> = says.map(|(words, help)| (words.to_owned(), help.to_owned())).collect();
        assert_eq!(heard, says);
    }
}

/// In every language there is room for what one can change of what goes on by itself, and the name of a line is whole.
pub fn nothing_of_ours_is_cut_off_where_something_repeats(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let own = samples::own();
    let mut wrong = vec![];
    for language in Written::all() {
        let view = View {
            shown_in: Some(language),
            ..samples::repeating(1)
        };
        windows.show(Shown::Repeats.content(&view, &own), true);
        let glass = windows.under_the_menu_bar(Shown::Repeats);
        let window = glass.open(None, Mac::default().display);
        let mut is_wrong = |what: String| wrong.push(format!("{}: {what}", language.code()));
        each_seen(window, &mut |part| {
            if is_cut(window, part) {
                is_wrong(format!("{:?} is cut", part.accessibilityLabel()));
            }
        });
        let page = window.contentView().expect("a window has one");
        let texts = &language.texts().repeats;
        let high = |words: &str| look::saying(&page, words).frame().size.height;
        if high(texts.until) != high(texts.every) {
            is_wrong(format!("{:?} goes on in a second line", texts.until));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What VoiceOver does not say of it, if it stops there.
pub fn unsaid(view: &NSView) -> Option<&'static str> {
    // What one writes in lies over the field, and only the field is found.
    if view.downcast_ref::<NSTextView>().is_some() {
        return None;
    }
    // Of AppKit's own controls it finds the cell, and macOS says that it has the
    // name of the view.
    let cell = view.downcast_ref::<NSControl>().and_then(|control| control.cell());
    let cell = cell.as_deref().map(ProtocolObject::<dyn NSAccessibility>::from_ref);
    let parts = [Some(ProtocolObject::from_ref(view)), cell];
    let part = parts.into_iter().flatten().find(|part| part.isAccessibilityElement())?;
    let role = part.accessibilityRole().map(|role| role.to_string());
    let has_name = view.accessibilityLabel().is_some_and(|name| !name.is_empty());
    let value = part.accessibilityValue();
    let words = value.as_ref().and_then(|value| value.downcast_ref::<NSString>());
    // As long as nothing is chosen, its name is all that one sees.
    let has_none = |menu: &NSPopUpButton| menu.indexOfSelectedItem() < 0;
    let is_only_a_name = view.downcast_ref::<NSPopUpButton>().is_some_and(has_none);
    match role.as_deref() {
        None | Some("" | "AXUnknown") => Some("what it is"),
        Some("AXStaticText") => words.is_none_or(|words| words.is_empty()).then_some("any words"),
        // It only holds the others. And macOS itself says what a bar to scroll with
        // is: there is one where somebody uses a mouse.
        Some("AXScrollArea" | "AXScrollBar") => None,
        _ if !has_name => Some("its name"),
        _ if is_only_a_name => None,
        Some("AXCheckBox" | "AXPopUpButton" | "AXTextField" | "AXIncrementor" | "AXRadioButton") if value.is_none() => {
            Some("its value")
        }
        _ => None,
    }
}

/// On every page, however things are and whatever it asks.
pub fn voice_over_has_something_to_say_wherever_it_stops(mtm: MainThreadMarker) {
    let mut asks = samples::own();
    asks.forgets = true;
    asks.is_recording = true;
    asks.sees_sent = true;
    asks.knows.look_at(Some(Which::New));
    asks.knows.wrong = Some(Refused::Card(Wrong::Missing));
    // One of what one can say.
    asks.topic = Some(4);
    asks.at = Some(At::Key);
    let views = [
        samples::ready(),
        samples::recorded(),
        samples::told(),
        samples::paid_by("ana@example.com", samples::ready()),
        samples::with_words(&["STAGE"]),
        samples::with_shortcuts(&[("mail", "open Gmail")]),
        samples::muted(),
        samples::holds(),
        samples::on_a_call(),
        samples::shut(),
        samples::loading(),
        samples::working(),
        samples::broken(),
        samples::blind(),
        samples::without_internet(),
        samples::new(),
        samples::without_claude(Some(Missing::Program), true),
        samples::without_claude(Some(Missing::SignIn), false),
        samples::new_here(),
        samples::installed(),
        samples::allowing(),
        samples::refused(),
        samples::stale(),
    ];
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let menu = (Shown::Box, windows.menu_box.open(None, Mac::default().display));
    let others = ALL.map(|window| (Shown::Window(window), &*windows.frame(window).window));
    let pages: Vec<_> = [menu].into_iter().chain(others).collect();
    let mut all = BTreeSet::new();
    for own in [samples::own(), asks] {
        for (view, &(shown, window)) in views.iter().flat_map(|view| pages.iter().map(move |page| (view, page))) {
            windows.show(shown.content(view, &own), true);
            each_seen(window, &mut |part| {
                let what = unsaid(part).map(|what| format!("{shown:?} while {:?}: {part:?} not {what}", view.status()));
                all.extend(what);
            });
        }
    }
    assert!(all.is_empty(), "{all:#?}");
}

/// The agent takes the words of a dialog for what each of its buttons does.
pub fn none_of_them_calls_itself_a_question(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let all = ALL.map(|window| &*windows.frame(window).window);
    let menu = windows.menu_box.open(None, Mac::default().display);
    for window in all.into_iter().chain([menu]) {
        let kind = window.accessibilitySubrole().map(|kind| kind.to_string());
        assert_eq!(kind.as_deref(), Some("AXStandardWindow"), "{}", window.title());
    }
}

pub fn a_window_is_as_high_as_its_page(mtm: MainThreadMarker) {
    let windows = Windows::new(Rc::new(|_| {}), Rc::new(|| {}), mtm);
    let window = &windows.frame(Window::FirstSteps).window;
    let show = |view: &View| {
        let content = Shown::Window(Window::FirstSteps).content(view, &samples::own());
        windows.show(content, true);
        window.frame()
    };
    // One of them has a button more.
    let (less, more) = (samples::ready(), samples::installed());
    let usual = show(&less);
    let taller = show(&more);
    assert!(taller.size.height > usual.size.height);
    assert_eq!(taller.max().y, usual.max().y, "its upper edge stays there");

    show(&less);
    let screen = NSScreen::screens(mtm)
        .firstObject()
        .expect("a Mac with a screen")
        .visibleFrame();
    window.setFrameOrigin(NSPoint::new(100.0, screen.min().y + 5.0));
    assert_eq!(
        show(&more).min().y,
        screen.min().y,
        "it goes up when there is none below"
    );
}
