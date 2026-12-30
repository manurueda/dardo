//! Pictures of the windows, without a window on the user's screen, and with
//! made-up data. What is behind a window shines through its picture. Those
//! that end in "1x" are as on a display with one pixel for each point, and what
//! stands before "light" or "dark" is the language.
//!
//! `cargo run -p dardo-ui --example shots -- <folder> [en,es] [general,minds]`: in all languages, or in these. All windows,
//! or those whose name begins so.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::sync::Arc;

    use dardo_app::{Before, Missing, Settings, Update, View};
    use dardo_kernel::config::SpokenShortcut;
    use dardo_knows::{Fields, Wrong};
    use dardo_language::{Written, texts};
    use dardo_protocol::brain::{RepeatState, Tokens};
    use dardo_protocol::{Label, Mode};
    use dardo_ui::testing::host::Display;
    use dardo_ui::testing::{
        Act, At, OffScreen, Own, Refused, Shown, Which, Whole, Window, Windows, choosing, in_the_menu_bar, samples,
    };
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSAccessibility, NSEvent, NSEventModifierFlags, NSEventType, NSView};
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    let folder = PathBuf::from(std::env::args().nth(1).expect("the folder for the pictures"));
    let mtm = MainThreadMarker::new().expect("a program begins on its main thread");
    let act: Act = Rc::new(|_| {});
    let empty = RefCell::new(vec![]);
    let save = |name: String, window: OffScreen| {
        for (dark, light) in [(false, "light"), (true, "dark")] {
            for (pixels, at) in [(2.0, ""), (1.0, "-1x")] {
                window.is_dark(dark);
                window.has_pixels(pixels);
                let file = format!("{name}-{light}{at}.png");
                if !window.save(&folder.join(&file)) {
                    empty.borrow_mut().push(file);
                }
            }
        }
    };

    let screen = NSRect::new(NSPoint::ZERO, NSSize::new(1512.0, 945.0));
    let display = Display {
        frame: screen,
        visible: screen,
        notch: None,
    };
    let codes = std::env::args().nth(2);
    let is_asked = |language: &Written| {
        let codes = codes.as_deref();
        codes.is_none_or(|codes| codes.split(',').any(|code| code == language.code()))
    };
    let names = std::env::args().nth(3);
    let is_wanted = |name: &str| {
        let names = names.as_deref();
        names.is_none_or(|names| names.split(',').any(|begins| name.starts_with(begins)))
    };
    // `lit`: so many rows down is the one under the pointer.
    let shoot_under_the_menu_bar = |name: &str, shown: Shown, view: &View, own: &mut Own, lit: usize| {
        if !is_wanted(name) {
            return;
        }
        for language in Written::all().filter(is_asked) {
            let view = samples::shown_in(language, view);
            own.clock.language = view.shown_in;
            let windows = Windows::new(act.clone(), Rc::new(|| {}), mtm);
            windows.show(shown.content(&view, own), true);
            let glass = windows.under_the_menu_bar(shown);
            let panel = OffScreen::instead_of(glass.open(None, display), mtm);
            (0..lit).for_each(|_| glass.step(1));
            save(format!("{name}-{}", language.code()), panel);
        }
    };
    let shoot_box = |name: &str, view: &View, own: &mut Own, lit: usize| {
        shoot_under_the_menu_bar(&format!("box-{name}"), Shown::Box, view, own, lit);
    };
    let mut own = samples::own();
    let mut taken = samples::own();
    taken.keyboard.dictates = true;
    let mut records = samples::own();
    records.is_recording = true;
    let mut refused = samples::own();
    refused.is_recording = true;
    refused.pressed("cmd+space".parse().expect("a shortcut"), &Settings::default());
    let asks = View {
        doing: Some(Label::Asking),
        ..samples::working()
    };
    // As much as a day can take.
    let used = Tokens {
        input: 888_000_000,
        output: 888_000,
        microdollars: 8_888_000_000,
        ..Tokens::default()
    };
    let used = View {
        tokens: Some((used, samples::NOW)),
        ..samples::ready()
    };
    let listening = samples::worked(samples::ready());
    // How much of their plan is used, and over the tokens.
    let both = samples::worked(samples::used_up(17));
    let paid = |view: View| samples::paid_by("ana@example.com", view);
    let long = samples::paid_by("ana.fernandez.design@mail.studio.example.com", both.clone());
    // As it was drawn with something wrong, and where nobody knows what it would cost.
    let wrong = samples::worked(View {
        used: both.used,
        ..samples::broken()
    });
    let (tokens, at) = both.tokens.expect("they worked");
    let no_price = View {
        tokens: Some((Tokens { unpriced: 1, ..tokens }, at)),
        ..both.clone()
    };
    let of_both_ends = |percent: u32| paid(samples::worked(samples::used_up(percent)));
    let nothing_yet = View {
        orders: Arc::default(),
        ..samples::ready()
    };
    let with_keys = |keys: &str| View {
        settings: samples::with_keys(keys).settings,
        ..asks.clone()
    };
    let (program, sign_in) = (Some(Missing::Program), Some(Missing::SignIn));
    for (name, view, lit) in [
        ("listening", listening.clone(), 0),
        ("nothing-yet", nothing_yet, 0),
        ("muted", samples::muted(), 0),
        ("holds", samples::holds(), 0),
        ("on-a-call", samples::on_a_call(), 0),
        ("lid", samples::shut(), 0),
        ("broken", samples::broken(), 0),
        ("loading", samples::loading(), 0),
        ("no-internet", samples::without_internet(), 0),
        ("used-most", used, 0),
        ("limits", samples::used_up(94), 0),
        ("account", paid(both.clone()), 0),
        ("account-long", long, 0),
        ("account-no-tokens", paid(samples::used_up(17)), 0),
        ("account-alone", paid(samples::ready()), 0),
        ("account-no-limit", paid(listening), 0),
        ("account-no-price", paid(no_price), 0),
        ("account-wrong", paid(wrong), 0),
        ("account-one-percent", of_both_ends(1), 0),
        ("account-hundred-percent", of_both_ends(100), 0),
        ("account-key-lit", paid(both.clone()), 2),
        ("working", samples::working(), 3),
        ("asks", asks.clone(), 0),
        ("starting", View::default(), 0),
        ("records-voice", samples::recorded(), 0),
        ("keys-two", with_keys("cmd+k"), 0),
        ("keys-three", with_keys("option+cmd+k"), 0),
        ("keys-most", with_keys("control+option+shift+cmd+space"), 0),
        ("no-claude", samples::without_claude(program, false), 0),
        (
            "no-program",
            samples::lacking("claude-code", program, false, samples::ready()),
            0,
        ),
        (
            "signed-out",
            samples::lacking("chatgpt", sign_in, false, samples::ready()),
            0,
        ),
        ("installed", samples::installed(), 0),
        ("allowing", samples::allowing(), 0),
        ("refused", samples::refused(), 0),
        ("blind", samples::blind(), 0),
        ("stale", samples::stale(), 0),
    ] {
        shoot_box(name, &view, &mut own, lit);
    }
    for (name, own) in [
        ("keys", &mut records),
        ("keys-refused", &mut refused),
        ("keys-taken", &mut taken),
    ] {
        shoot_box(name, &samples::ready(), own, 0);
    }

    // The blue key with the pointer over it, and while it is pressed.
    for (name, is_down) in [("box-key-near", false), ("box-key-down", true)] {
        for language in Written::all().filter(is_asked).filter(|_| is_wanted(name)) {
            let view = samples::shown_in(language, &paid(both.clone()));
            own.clock.language = view.shown_in;
            let windows = Windows::new(act.clone(), Rc::new(|| {}), mtm);
            windows.show(Shown::Box.content(&view, &own), true);
            let panel = OffScreen::instead_of(windows.menu_box.open(None, display), mtm);
            let key = blue_key(&panel.window.contentView().expect("a window has one")).expect("it is there");
            let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                NSEventType::MouseMoved, NSPoint::ZERO, NSEventModifierFlags(0), 0.0, 0, None, 0, 0, 0.0,
            );
            key.mouseEntered(&event.expect("an event"));
            key.highlight(is_down);
            save(format!("{name}-{}", language.code()), panel);
        }
    }

    // What goes on by itself: one thing, three of them, and what there is to change of the second.
    let mut looks = samples::own();
    looks.repeat = Some("r_2".into());
    for (name, count, own) in [
        ("one", 1, &mut own),
        ("three", 3, &mut samples::own()),
        ("three-open", 3, &mut looks),
    ] {
        let view = samples::repeating(count);
        shoot_under_the_menu_bar(&format!("repeats-{name}"), Shown::Repeats, &view, own, 0);
    }

    // The piece of the menu bar.
    let stays_behind = |settings: &mut Settings| settings.mode = Mode::Background;
    let is_at_it = |mut view: View| {
        Arc::make_mut(&mut view.repeats)[0].state = RepeatState::Busy;
        view
    };
    for (name, view) in [
        ("alone", samples::ready()),
        ("5", samples::used_up(5)),
        ("94", samples::used_up(94)),
        ("100", samples::used_up(100)),
        ("repeats-1", samples::repeating(1)),
        ("repeats-3", samples::repeating(3)),
        ("repeats-now", is_at_it(samples::repeating(1))),
        ("repeats-wait", samples::waiting()),
        ("behind", samples::behind()),
        ("behind-working", samples::with(samples::working(), stays_behind)),
        ("behind-muted", samples::with(samples::muted(), stays_behind)),
        ("behind-repeats", samples::with(samples::repeating(1), stays_behind)),
    ] {
        let name = format!("icon-{name}");
        if is_wanted(&name) {
            let (button, size) = in_the_menu_bar(&view, &own, mtm);
            save(name, OffScreen::new(&button, size, mtm));
        }
    }

    /// The first row that can be tried.
    fn tried(view: &NSView, title: &str) -> Option<Retained<NSView>> {
        let name = view.accessibilityLabel();
        if name.is_some_and(|name| name.to_string().ends_with(title)) {
            return Some(view.into());
        }
        view.subviews().iter().find_map(|view| tried(&view, title))
    }
    let shoot = |name: &str, window: Window, view: &View, mut own: Own| {
        if !is_wanted(name) {
            return;
        }
        for language in Written::all().filter(is_asked) {
            let view = samples::shown_in(language, view);
            own.clock.language = view.shown_in;
            let windows = Windows::new(act.clone(), Rc::new(|| {}), mtm);
            let frame = windows.turn_to(window);
            windows.show(Shown::Window(window).content(&view, &own), true);
            // A field that has the keyboard there would lose its light here.
            frame.window.makeFirstResponder(None);
            let window = OffScreen::instead_of(&frame.window, mtm);
            let page = window.window.contentView().expect("a window has one");
            if let Some(row) = tried(&page, language.texts().learn.try_it) {
                // It looks as it does under the pointer.
                window.window.makeFirstResponder(Some(&row));
            }
            let texts = &language.texts().window;
            let writes = [("knows-writes", texts.card_text), ("knows-new", texts.card_name)];
            for (_, part) in writes.iter().filter(|(picture, _)| *picture == name) {
                // The keyboard is there.
                let field = tried(&page, part).expect("there is such a field");
                window.window.makeFirstResponder(Some(&field));
            }
            let ends = [
                ("general-limits", language.texts().limits.shows),
                ("knows-end", "El de al lado de la ría"),
            ];
            let end = ends.iter().find(|(picture, _)| *picture == name);
            if let Some(row) = end.and_then(|(_, last)| tried(&page, last)) {
                // Down to the end of the page.
                page.layoutSubtreeIfNeeded();
                let (at, size) = (row.bounds().origin, row.bounds().size);
                let around = NSSize::new(size.width, size.height + 200.0);
                row.scrollRectToVisible(NSRect::new(NSPoint::new(at.x, at.y - 100.0), around));
            }
            save(format!("{name}-{}", language.code()), window);
        }
    };
    let ready = samples::ready();
    let with = |change: fn(&mut Settings)| samples::with(samples::ready(), change);
    let release = samples::release;

    let looks_for = |say: &str| Own {
        say: say.into(),
        ..samples::own()
    };
    let opens = |topic: usize| Own {
        topic: Some(topic),
        tried: ["Go to the Budget tab", "Ve a la pestaña de Presupuesto"].into(),
        ..samples::own()
    };
    shoot("say", Window::Say, &ready, samples::own());
    // The apps, the payments and Dardo itself.
    shoot("say-open", Window::Say, &ready, opens(1));
    shoot("say-payments", Window::Say, &ready, opens(9));
    shoot("say-last", Window::Say, &ready, opens(12));
    shoot("say-holds", Window::Say, &samples::holds(), samples::own());
    shoot("say-holds-open", Window::Say, &samples::holds(), opens(0));
    shoot("say-found", Window::Say, &ready, looks_for("tab"));
    shoot("say-none", Window::Say, &ready, looks_for("xyz"));
    // The day after the last version.
    let mut later = samples::own();
    later.clock.now += 6.0 * 86_400.0;
    shoot("news", Window::News, &ready, later);

    let cards = [
        [
            "Nóminas",
            "los sueldos",
            "https://drive.example/nominas",
            "La hoja de cada mes",
        ],
        ["Marta", "Martita, mi socia", "", "Mi socia. Por WhatsApp, de tú"],
        [
            "Web del taller",
            "la web",
            "~/obras/taller",
            "La lleva Claude Code, en su pestaña",
        ],
        ["Theo", "la gestoría", "", "El gestor. Por correo, de usted"],
        ["Nora", "mi hermana", "", "Mi hermana. Por WhatsApp"],
        [
            "Avisar de un fallo",
            "reporta esto",
            "",
            "A Claude Code, en la pestaña del taller",
        ],
        ["Ada", "la diseñadora", "", "Diseña la web. Por Slack y en inglés"],
        [
            "Tarjeta azul",
            "la azul, la del trabajo",
            "",
            "La del estudio. Acaba en 4417",
        ],
        ["Mi dirección", "mi casa", "", "Calle del Olmo 14, 28000 Madrid"],
        ["Grace", "", "", "La abogada. Por correo"],
        ["La terminal", "", "Ghostty", ""],
        ["El piso de Lisboa", "", "", "Hasta el 2 de septiembre"],
        ["La mudanza", "", "", "La empresa de los camiones"],
        ["El curso", "", "", "Los jueves a las siete"],
        ["El hotel de Bilbao", "", "", "El de al lado de la ría"],
    ];
    let knowing = |asleep: usize| {
        let mut view = samples::with_cards(&cards[..11 + asleep], asleep);
        let known = Arc::make_mut(&mut view.known);
        known.book.sentences = vec!["Viajo en tren".into(), "Quiero respuestas cortas".into()];
        samples::with(view, |settings| {
            settings.words = ["Siobhan", "Kubernetes", "Zaragoza"].map(String::from).into();
            settings.shortcuts = vec![SpokenShortcut {
                says: "buenos días".into(),
                means: "abre Gmail, Calendar y Notas".into(),
            }];
        })
    };
    let (few, many) = (knowing(0), knowing(4));
    let looks_at = |which: Which| {
        let mut own = samples::own();
        own.knows.look_at(Some(which));
        own
    };
    let finds = |what: &str| {
        let mut own = samples::own();
        own.knows.search = what.into();
        own
    };
    let writes = |which: Which, write: fn(&mut Fields)| {
        let mut own = looks_at(which.clone());
        let there = Whole::of(&which, &few).expect("it is there");
        let fields = there.fields(texts(None));
        own.knows.write(&which, (&there, &fields), write);
        own
    };
    let marta = || Which::Card("Marta".into());
    let mut asks = looks_at(marta());
    asks.knows.asks = true;
    let secret = |fields: &mut Fields| fields.text = "Su contraseña es nube-7431".into();
    let mut wrong = writes(marta(), secret);
    wrong.knows.wrong = Some(Refused::Card(Wrong::Secret));
    let long = |fields: &mut Fields| {
        fields.text = "Mi socia desde 2019. Por WhatsApp y de tú, y si es por el trabajo del estudio, por correo\n\
            Los viernes no trabaja"
            .into();
    };
    let new = |fields: &mut Fields| fields.name = "Presupuesto".into();
    let off = samples::with(few.clone(), |settings| settings.memory = false);
    let off = View {
        known: Arc::default(),
        ..off
    };
    for (name, view, own) in [
        ("knows", &few, samples::own()),
        ("knows-many", &many, samples::own()),
        ("knows-end", &many, samples::own()),
        ("knows-none", &ready, samples::own()),
        ("knows-off", &off, samples::own()),
        ("knows-found", &few, finds("whatsapp")),
        ("knows-nothing", &few, finds("Lola")),
        ("knows-marta", &few, looks_at(marta())),
        ("knows-folder", &many, looks_at(Which::Card("Web del taller".into()))),
        ("knows-asleep", &many, looks_at(Which::Card("La mudanza".into()))),
        ("knows-order", &few, looks_at(Which::Shortcut("buenos días".into()))),
        ("knows-me", &few, looks_at(Which::Me)),
        ("knows-words", &few, looks_at(Which::Words)),
        ("knows-writes", &few, writes(marta(), long)),
        ("knows-asks", &few, asks),
        ("knows-wrong", &few, wrong),
        ("knows-new", &few, looks_at(Which::New)),
        ("knows-new-writes", &few, writes(Which::New, new)),
    ] {
        shoot(name, Window::Knows, view, own);
    }

    for (name, view) in [
        ("general", ready.clone()),
        ("general-behind", samples::behind()),
        ("general-limits", samples::used_up(94)),
        ("general-up-to-date", samples::with_news(Update::UpToDate)),
        ("general-updating", samples::with_news(Update::Coming(release()))),
        ("general-out", samples::with_news(Update::Out(release()))),
        ("general-no-answer", samples::with_news(Update::NoAnswer)),
    ] {
        shoot(name, Window::General, &view, samples::own());
    }
    // Somebody else is to think, and what is missing for that comes under the keys.
    for (name, view, own) in choosing::states() {
        shoot(&format!("minds-{name}"), Window::General, &view, own);
    }

    let holds = |keys: &str| samples::with(samples::with_keys(keys), |settings| settings.hold_to_talk(true));
    for (name, view) in [
        ("voice", ready.clone()),
        ("voice-held", samples::holds()),
        ("voice-held-keys", holds("control+option+space")),
        ("voice-held-many-keys", holds("control+option+shift+cmd+space")),
        ("voice-aloud", samples::aloud("es-ES")),
        ("voice-none", samples::aloud("sv-SE")),
    ] {
        shoot(name, Window::Voice, &view, samples::own());
    }

    for (name, view) in [
        ("before-counts-down", ready.clone()),
        ("before-asks", with(|settings| settings.act(Before::Asks))),
        ("before-at-once", with(|settings| settings.act(Before::AtOnce))),
        ("before-pays", with(|settings| settings.pays = true)),
    ] {
        shoot(name, Window::BeforeItActs, &view, samples::own());
    }
    shoot("privacy", Window::Privacy, &ready, samples::own());
    shoot(
        "privacy-records-voice",
        Window::Privacy,
        &samples::recorded(),
        samples::own(),
    );

    let reads = || Own {
        sees_sent: true,
        ..samples::own()
    };
    for (name, view, own) in [
        ("privacy-usage", samples::with_usage(false), samples::own()),
        (
            "privacy-programs",
            with(|settings| settings.programs_ask = true),
            samples::own(),
        ),
        ("privacy-usage-on", samples::told(), samples::own()),
        ("sent-example", samples::with_usage(false), reads()),
        ("sent", samples::told(), reads()),
    ] {
        shoot(name, Window::Privacy, &view, own);
    }

    // As if the last one had opened the settings, of which there is a picture by now.
    let mut opened = samples::busy(200);
    let settings = folder.join("general-en-light.png");
    Arc::make_mut(&mut opened.orders)[0].did[0].seen = settings.to_str().map(String::from);
    let looks_at = |view: &View, place: usize| Own {
        order: view.orders.get(place).map(|order| order.at),
        ..samples::own()
    };
    let asks = Own {
        forgets: true,
        ..samples::own()
    };
    for (name, view, own) in [
        ("history", &samples::busy(200), samples::own()),
        ("history-asks", &ready, asks),
        ("history-none", &samples::new(), samples::own()),
        ("history-one", &opened, looks_at(&opened, 0)),
        // Its words are long.
        ("history-failed", &ready, looks_at(&ready, 2)),
    ] {
        shoot(name, Window::History, view, own);
    }

    let without_claude = samples::without_claude;
    // Nobody thinks yet, and they press a key.
    let new = without_claude(program, false);
    let wants = |name: &str| samples::wants(name, &new);
    let mut installs = wants("Claude Code");
    samples::general(&new, &installs).press("Install Claude Code", &mut installs);
    let at_the_key = Own {
        at: Some(At::Key),
        ..samples::own()
    };
    let around_people = samples::with(samples::new_here(), |settings| settings.use_it(true));
    for (name, view, own) in [
        ("nobody", new.clone(), samples::own()),
        ("wants-claude", new.clone(), wants("Claude Code")),
        ("wants-chatgpt", new.clone(), wants("ChatGPT")),
        ("wants-gemini", new.clone(), wants("Gemini")),
        ("wants-others", new.clone(), wants("Others")),
        ("claude-comes", without_claude(program, true), installs),
        ("claude-offline", samples::offline(), wants("Claude Code")),
        ("signed-out", without_claude(sign_in, false), wants("Claude Code")),
        (
            "signed-out-later",
            samples::lacking("claude-code", sign_in, false, samples::ready()),
            samples::own(),
        ),
        ("where", samples::new_here(), samples::own()),
        ("key", samples::new_here(), at_the_key),
        ("asks", samples::installed(), samples::own()),
        ("asks-around", around_people, samples::own()),
        ("allowing", samples::allowing(), samples::own()),
        ("refused", samples::refused(), samples::own()),
        ("stale", samples::stale(), samples::own()),
        ("done", samples::ready(), samples::own()),
    ] {
        shoot(&format!("first-{name}"), Window::FirstSteps, &view, own);
    }
    let empty = empty.borrow();
    assert!(empty.is_empty(), "there is nothing to see in {empty:#?}");
}

/// The widest button of the box.
#[cfg(target_os = "macos")]
fn blue_key(view: &objc2_app_kit::NSView) -> Option<objc2::rc::Retained<objc2_app_kit::NSButton>> {
    let is_wide = view.frame().size.width == 340.0;
    let own = view.downcast_ref::<objc2_app_kit::NSButton>().filter(|_| is_wide);
    own.map(Into::into)
        .or_else(|| view.subviews().iter().find_map(|view| blue_key(&view)))
}
