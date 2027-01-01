//! What there could be to see, made up.

use std::sync::Arc;
use std::time::Duration;

use dardo_app::usage::{Sent, example};
use dardo_app::{
    Brings, Download, Fix, Known, Missing, Notice, Problem, Release, Settings, Sharing, Taken, Talk, Thinks, Update,
    Used, Version, View, Way,
};
use dardo_data::Lack;
use dardo_kernel::config::{Book, Card, SpokenShortcut};
use dardo_kernel::{Account, Config};
use dardo_knows::Last;
use dardo_language::{ENGLISH, Texts, Written, texts};
use dardo_protocol::brain::{
    By, End, Limit, Order, OrderBegan, OrderLine, Repeat, RepeatKind, RepeatState, RepeatUntil, Tokens,
};
use dardo_protocol::{Label, Mode};
use dardo_providers::{
    At, Choice, Found, Is, NoAddress, NoList, Offer, Offered, Provider, SignIn, Trouble, Where, all, find, name_of,
};
use dardo_text::tongue::Tongue;
use dardo_voice::{Input, Kind as VoiceKind, Voice};

use crate::own::Own;
use crate::page::Page;
use crate::pages::general;

/// Tuesday, 22 December 2026, 15:04 in Greenwich.
pub const NOW: f64 = 1_797_951_840.0;

/// They said it, and so it ended.
pub fn order(said: &str, at: f64, ended: End) -> Order {
    Order {
        at,
        said: said.into(),
        by: By::Voice,
        who: None,
        app: None,
        did: vec![],
        ended,
        why: None,
        took_ms: 2400,
    }
}

/// Another program asked for it.
pub fn asked_by(who: &str, order: Order) -> Order {
    Order {
        by: By::Typed,
        who: Some(who.into()),
        ..order
    }
}

/// `how` and `after_ms`: what came of the line, and when.
pub fn did(line: &str, on: Option<&str>, how: &str, after_ms: i64) -> OrderLine {
    OrderLine {
        line: line.into(),
        on: on.map(String::from),
        how: how.into(),
        after_ms,
        ..OrderLine::default()
    }
}

/// Somebody who looks at it now.
pub fn own() -> Own {
    let input = |id: &str, name: &str| Input {
        id: id.into(),
        name: name.into(),
        is_shut: false,
    };
    let mut own = Own {
        microphones: vec![
            input("1", "MacBook Pro Microphone"),
            input("2", "Studio Display Microphone"),
        ],
        ..Own::default()
    };
    let voice = |name: &str, language: &str, kind| Voice {
        id: format!("{name} {language}"),
        name: name.into(),
        language: language.into(),
        kind,
    };
    own.voices = Some(vec![
        voice("Mónica", "es-ES", VoiceKind::Usual),
        voice("Paulina", "es-MX", VoiceKind::Usual),
        voice("Samantha", "en-US", VoiceKind::Usual),
        voice("Alva", "sv-SE", VoiceKind::Small),
    ]);
    own.clock.now = NOW;
    own
}

fn sharing() -> Sharing {
    let config = Config {
        provider: "claude-code:claude-opus-5-6".into(),
        decider: "local".into(),
        stt: "cohere:transcribe-2-nano".into(),
        live_provider: "claude-code:claude-opus-5-6".into(),
        ..Config::default()
    };
    Sharing::of(&config, true)
}

fn over() -> Vec<Order> {
    vec![
        order("What is on my calendar tomorrow?", NOW - 140.0, End::Done),
        order("Put the March invoices in one folder", NOW - 1500.0, End::Done),
        failed(),
        order("Mute the notifications until six", NOW - 90_000.0, End::Done),
        order("Rename the holiday photos", NOW - 700_000.0, End::Done),
    ]
}

/// With words that no line has room for.
fn failed() -> Order {
    let said = "Find the cheapest train to Valencia on Friday morning, one that is there before eleven, \
                and put it in my calendar with the seat next to the window";
    Order {
        app: Some("Safari".into()),
        did: vec![
            did("open \"Safari\"", None, "ok", 840),
            did("press cmd+l", None, "ok", 1210),
            did("type (22 letters)", Some("\"Address and search\""), "ok", 1390),
            did(
                "click @\"Friday, 25 December\"",
                None,
                "could not find \"Friday, 25 December\" on screen",
                6020,
            ),
        ],
        why: Some("the page did not load in 30 seconds".into()),
        took_ms: 36_400,
        ..order(said, NOW - 9000.0, End::Failed)
    }
}

/// So many, and the last one with all there is to say of it.
pub fn busy(orders: usize) -> View {
    let last = Order {
        app: Some("Calendar".into()),
        did: vec![
            did("open \"Calendar\"", None, "ok", 910),
            did("click 712 116", Some("\"New Event\""), "ok", 1550),
            did("type (19 letters)", Some("\"Title\""), "ok", 2030),
            did("click 380 240", Some("\"9:30\""), OrderLine::NOTHING_CHANGED, 3200),
            did("click @\"Add\"", None, "error: target_changed", 3350),
            did("press return", None, "ok", 4100),
        ],
        took_ms: 4300,
        ..order("Book the dentist for Monday at 9:30", NOW - 60.0, End::Done)
    };
    let said = [
        "Put the March invoices in one folder",
        "Find the cheapest train to Valencia on Friday morning",
        "Mute the notifications until six",
        "Rename the holiday photos",
        "Add a reminder to call the dentist",
    ];
    let more = said.into_iter().cycle().enumerate().take(orders.saturating_sub(1));
    let more = more.map(|(place, said)| {
        let ended = if place % 7 == 1 { End::ByEsc } else { End::Done };
        order(said, NOW - 9000.0 * (place + 1) as f64, ended)
    });
    View {
        orders: Arc::new([last].into_iter().chain(more).collect()),
        ..new()
    }
}

/// Somebody who has just installed it, and was asked nothing yet.
pub fn new_here() -> View {
    View {
        settings: Arc::default(),
        asks: true,
        lacks: Lack::ALL.into(),
        ..blind()
    }
}

/// The same, once they have said where they use it.
pub fn installed() -> View {
    with(new_here(), |settings| settings.use_it(false))
}

/// The same, without Claude Code. `None`: it has come.
pub fn without_claude(missing: Option<Missing>, comes: bool) -> View {
    lacking("claude-code", missing, comes, installed())
}

/// This one is to think, and lacks something. `comes`: it is on its way.
pub fn lacking(id: &str, missing: Option<Missing>, comes: bool, view: View) -> View {
    let mut view = with_thinker(id, "", view);
    let is = Is::Plan(match missing {
        Some(Missing::Program) => SignIn::NotInstalled,
        Some(Missing::SignIn) => SignIn::No,
        None => SignIn::Yes,
    });
    for offer in view.offers.iter_mut().filter(|offer| offer.provider.id == id) {
        offer.is = is.clone();
    }
    if let (Some(now), Some(missing)) = (&mut view.thinker, missing) {
        view.problem = Some(Problem {
            notice: Notice::line("Whoever has to think lacks something."),
            fix: Fix::Bring(missing),
        });
        (now.can, now.missing) = (false, Some(missing));
        view.talk = Talk::LiveStarts;
        let brings = comes.then_some(Brings {
            provider: now.provider,
            missing,
            trouble: None,
        });
        view.brings = brings.into_iter().collect();
    }
    view
}

/// It did not come.
pub fn offline() -> View {
    let mut view = without_claude(Some(Missing::Program), true);
    view.brings[0].trouble = Some("This Mac does not reach claude.ai.".into());
    view
}

/// They said yes, and macOS asks them for the second of three.
pub fn allowing() -> View {
    let agreed = Some(["Anthropic".to_owned()].into());
    View {
        asks: false,
        lacks: [Lack::Accessibility, Lack::Screen].into(),
        asked: Some((Lack::Accessibility, Way::Asks)),
        ..with(installed(), |settings| settings.agreed = agreed)
    }
}

/// They did not let it hear them.
pub fn refused() -> View {
    View {
        lacks: Lack::ALL.into(),
        asked: Some((Lack::Microphone, Way::Settings)),
        ..allowing()
    }
}

/// Only a new start sees whether it may look at the screen now.
pub fn stale() -> View {
    View {
        lacks: [Lack::Screen].into(),
        asked: Some((Lack::Screen, Way::Restart)),
        ..allowing()
    }
}

/// Who could think on a Mac with Claude Code and with Codex, where nobody has signed in to that one.
pub fn offers() -> Vec<Offer> {
    let is = |provider: &Provider| match provider.at {
        At::Program(_) if provider.id == "claude-code" => Is::Plan(SignIn::Yes),
        At::Program(_) => Is::Plan(SignIn::No),
        At::Own { address, .. } => Is::Server(Found {
            address: address.into(),
            models: Err(NoList::Nobody),
        }),
        _ => Is::Service {
            key: None,
            address: provider.address().map(String::from).ok_or(NoAddress::IsNone),
        },
    };
    let offer = |provider| Offer {
        provider,
        is: is(provider),
    };
    all().map(offer).collect()
}

/// The same with a server that is there, with this model.
pub fn with_server(id: &str, model: &str, view: View) -> View {
    let mut offers = view.offers;
    for offer in offers.iter_mut().filter(|offer| offer.provider.id == id) {
        offer.is = Is::Server(Found {
            address: offer.provider.address().unwrap_or_default().into(),
            models: Ok(vec![Offered {
                id: model.into(),
                sees: Some(true),
                ..Offered::default()
            }]),
        });
    }
    View { offers, ..view }
}

/// The same with its program on this Mac, where it does not run. `is_app`: it only has to be opened.
pub fn with_closed(id: &str, is_app: bool, view: View) -> View {
    let mut offers = view.offers;
    for offer in offers.iter_mut().filter(|offer| offer.provider.id == id) {
        offer.is = Is::Server(Found {
            address: offer.provider.address().unwrap_or_default().into(),
            models: Err(NoList::Closed { is_app }),
        });
    }
    View { offers, ..view }
}

/// What there is to choose of whoever thinks.
pub fn with_choices(choices: Vec<Choice>, view: View) -> View {
    View {
        choices: Some(choices),
        ..view
    }
}

/// A model that asks for the first of these efforts by itself.
pub fn choice_of(id: &str, efforts: &[&str]) -> Choice {
    Choice {
        id: id.into(),
        name: name_of(id),
        efforts: efforts.iter().copied().map(String::from).collect(),
        effort: efforts.first().copied().map(String::from),
        recommended: false,
    }
}

/// As a plan of Claude has them.
pub fn of_claude() -> Vec<Choice> {
    let efforts = ["low", "medium", "high", "xhigh", "max"];
    let one = |(id, name): (&str, &str)| Choice {
        name: name.into(),
        recommended: name == "Sonnet 5.6",
        ..choice_of(id, &efforts)
    };
    let ids = [
        ("claude-sonnet-5-6", "Sonnet 5.6"),
        ("claude-opus-5-6", "Opus 5.6"),
        ("claude-haiku-5-5", "Haiku 5.5"),
    ];
    ids.map(one).into()
}

/// Somebody else thinks.
pub fn with_thinker(id: &str, model: &str, view: View) -> View {
    let provider = find(id).expect("somebody of the table");
    let thinker = Some(Thinks {
        provider,
        model: model.into(),
        effort: None,
        address: String::new(),
        is_here: provider.is_their_own(),
        can: true,
        missing: None,
    });
    View { thinker, ..view }
}

pub fn general(view: &View, own: &Own) -> Page {
    general::page(view, own)
}

/// They have pressed the key of this one, and nothing else yet.
pub fn wants(name: &str, view: &View) -> Own {
    let mut own = own();
    let who = texts(view.shown_in).who_thinks.who;
    general::page(view, &own).choose(who, name, &mut own);
    own
}

/// Whom they wanted has answered, and it does not do.
pub fn refused_by(trouble: Trouble, view: &View, mut own: Own) -> Own {
    let taken = Taken {
        nth: 1,
        provider: find("gemini").expect("somebody of the table"),
        end: Some(Err(trouble)),
    };
    own.hear(&View {
        taken: Some(taken),
        ..view.clone()
    });
    own
}

/// Nothing goes on, and nothing did.
pub fn new() -> View {
    View {
        version: "1.2.3",
        settings: Arc::new(Settings {
            agreed: Some(["Anthropic".into()].into()),
            ..Settings::default()
        }),
        sharing: Some(sharing()),
        doing: Some(Label::Listening),
        talk: Talk::LiveStarts,
        offers: offers(),
        choices: Some(of_claude()),
        ..with_thinker("claude-code", "claude-sonnet-5-6", View::default())
    }
}

/// It hears them, and waits for what they say.
pub fn ready() -> View {
    View {
        orders: Arc::new(over()),
        talk: Talk::Live {
            with: "Claude".into(),
            fps: Some(1.0),
        },
        ..new()
    }
}

/// It hears them, and nothing comes of it yet.
pub fn without_internet() -> View {
    View {
        is_offline: true,
        ..ready()
    }
}

/// One that is newer than this program will be for long.
pub fn release() -> Release {
    let page = "https://github.com/manurueda/dardo/releases/tag/v9.0.1";
    Release {
        version: Version::read("9.0.1").expect("a version"),
        page: page.parse().expect("an address"),
    }
}

/// Somebody has looked for a newer one, and this came of it.
pub fn with_news(update: Update) -> View {
    View {
        update: Some(update),
        ..ready()
    }
}

/// All of it as it is, but with other settings.
pub fn with(mut view: View, change: impl FnOnce(&mut Settings)) -> View {
    change(Arc::make_mut(&mut view.settings));
    view
}

/// Who hears what it answers, on a computer in that language.
pub fn aloud(language: &str) -> View {
    View {
        tongue: Tongue::first_of(&[language.into()]),
        ..with(ready(), |settings| settings.speaks = true)
    }
}

/// Who mutes it with keys of their own.
pub fn with_keys(keys: &str) -> View {
    with(ready(), |settings| {
        settings.talk = Some(keys.parse().expect("a shortcut"));
    })
}

/// Their own words, the last one at the end.
pub fn with_words(words: &[&str]) -> View {
    with(ready(), |settings| {
        settings.words = words.iter().map(|word| word.to_string()).collect();
    })
}

/// What they say, and what it stands for, the last one at the end.
pub fn with_shortcuts(shortcuts: &[(&str, &str)]) -> View {
    let shortcuts = shortcuts.iter().map(|&(says, means)| SpokenShortcut {
        says: says.into(),
        means: means.into(),
    });
    with(ready(), |settings| settings.shortcuts = shortcuts.collect())
}

/// Those who make Dardo can be told how it is used, and may know it or not.
pub fn with_usage(is_on: bool) -> View {
    View {
        usage: Some(is_on),
        ..ready()
    }
}

/// They said yes, and all of that went out but one.
pub fn told() -> View {
    let sent = |ago: u64, arrived| {
        let at = NOW as u64 - ago;
        Sent {
            at,
            arrived,
            ..example()
        }
    };
    let all = vec![sent(90_000, Some(true)), sent(120, Some(false)), sent(60, Some(true))];
    View {
        sent: all.into(),
        ..with_usage(true)
    }
}

/// What they call by a name: each with its other names, what it opens and how it is. They named the first one a minute ago
/// and each of the others some hours before that, and the last ones, so many, nobody has needed for long.
pub fn with_cards(cards: &[[&str; 4]], asleep: usize) -> View {
    let cards = cards.iter().map(|&[name, also, opens, text]| Card {
        name: name.into(),
        also: also
            .split(", ")
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect(),
        opens: (!opens.is_empty()).then(|| opens.into()),
        until: None,
        text: text.into(),
    });
    let cards: Vec<Card> = cards.collect();
    let awake = cards.len() - asleep;
    let last = cards.iter().enumerate().map(|(place, card)| {
        let days = if place < awake {
            place as f64 * 0.21
        } else {
            100.0 + place as f64
        };
        let at = (NOW - 60.0 - days * 86_400.0) as u64;
        let last = Last {
            kept: at - 86_400,
            used: Some(at),
        };
        (card.name.clone(), last)
    });
    let known = Known {
        last: last.collect(),
        asleep: cards[awake..].iter().map(|card| card.name.clone()).collect(),
        book: Book {
            sentences: vec![],
            cards,
        },
    };
    let known = Arc::new(known);
    View { known, ..ready() }
}

/// The models have read and written something today.
pub fn worked(view: View) -> View {
    let tokens = Tokens {
        input: 1_234_000,
        cached: 1_100_000,
        output: 34_000,
        microdollars: 986_000,
        unpriced: 0,
    };
    View {
        tokens: Some((tokens, NOW)),
        ..view
    }
}

/// Somebody who wants to know what the speech model makes of what they say.
pub fn recorded() -> View {
    View {
        recorded: Duration::from_secs(14 * 60 + 20),
        ..worked(with(ready(), |settings| settings.records_voice = true))
    }
}

/// All of it as it is, with whose account pays for the model.
pub fn paid_by(address: &str, view: View) -> View {
    let account = Account::new(address, "");
    View { account, ..view }
}

/// So many percent of the week that their plan has, and they want to see it. It begins
/// anew on Monday at seven.
pub fn used_up(percent: u32) -> View {
    used_until(percent, NOW + 5.0 * 86_400.0 + 57_360.0)
}

/// In the morning, at half past nine.
pub const THURSDAY: f64 = NOW + 152_760.0;

pub fn used_until(percent: u32, until: f64) -> View {
    let limit = Limit {
        hours: 168,
        percent,
        until,
    };
    View {
        used: Used::So(limit),
        ..with(ready(), |settings| settings.shows_limits = true)
    }
}

/// So many things go on by themselves, three at most.
pub fn repeating(count: usize) -> View {
    let one = |id: &str, kind, what: &str, app: Option<&str>, [left, every]: [u32; 2]| Repeat {
        id: id.into(),
        what: what.into(),
        short: None,
        kind,
        every: 60 * every,
        next: NOW + 60.0 * f64::from(left),
        state: RepeatState::Waits,
        until: None,
        app: app.map(String::from),
        seen: None,
        thing: None,
    };
    let look = Repeat {
        until: Some(RepeatUntil::Is("Ada has written".into())),
        ..one(
            "r_1",
            RepeatKind::Looks,
            "See whether Ada has written",
            Some("Messages"),
            [4, 10],
        )
    };
    let all = [
        look,
        one("r_2", RepeatKind::Tells, "Get up and walk a little", None, [12, 60]),
        one(
            "r_3",
            RepeatKind::Does,
            "Reload the page with the tickets",
            Some("Safari"),
            [48, 60],
        ),
    ];
    View {
        repeats: Arc::new(all.into_iter().take(count).collect()),
        ..ready()
    }
}

/// They wait for a film to come in. Nobody knows when it is here.
pub fn waiting() -> View {
    let film = Repeat {
        id: "r_1".into(),
        what: "I tell you when the film is here".into(),
        short: None,
        kind: RepeatKind::Watches,
        every: 600,
        next: NOW + 300.0,
        state: RepeatState::Waits,
        until: Some(RepeatUntil::Is("The film is here".into())),
        app: Some("Safari".into()),
        seen: None,
        thing: Some("a file".into()),
    };
    View {
        repeats: Arc::new(vec![film]),
        ..ready()
    }
}

/// They turned that off.
pub fn muted() -> View {
    View {
        talk: Talk::Off,
        ..with(ready(), |settings| settings.live = false)
    }
}

/// It hears them only while they hold the keys to talk.
pub fn holds() -> View {
    View {
        talk: Talk::Off,
        ..with(ready(), |settings| settings.hold_to_talk(true))
    }
}

/// They talk to somebody else.
pub fn on_a_call() -> View {
    View {
        talk: Talk::Waits("Zoom uses the microphone".into()),
        ..ready()
    }
}

/// The lid is closed over the microphone of this Mac.
pub fn shut() -> View {
    let lid = ENGLISH.notices.lid;
    View {
        doing: Some(Label::Paused),
        talk: Talk::LiveStarts,
        live_waits: Some(Notice::new(lid.short, lid.full)),
        is_shut: true,
        ..ready()
    }
}

/// It cannot hear them before it has what it hears with.
pub fn loading() -> View {
    View {
        download: Some(Download {
            spec: "cohere:transcribe-2-nano".into(),
            share: Ok(0.62),
            is_over: false,
        }),
        ..new()
    }
}

/// The same did not come, and is fetched again only if they want it.
pub fn without_model() -> View {
    let says = &ENGLISH.notices;
    let why = says.speech_model_stopped.full(says.speech_model_was_another);
    View {
        live_waits: Some(Notice::new(says.speech_model_stopped.short, &*why)),
        download: Some(Download {
            spec: "cohere:transcribe-2-nano".into(),
            share: Err(why),
            is_over: true,
        }),
        ..new()
    }
}

pub fn working() -> View {
    let began = OrderBegan {
        at: NOW - 4.0,
        said: "Tell Ana that I am late".into(),
        who: None,
    };
    View {
        doing: Some(Label::Working),
        goes_on: Some(began),
        ..ready()
    }
}

/// It works behind their windows.
pub fn behind() -> View {
    with(ready(), |settings| settings.mode = Mode::Background)
}

/// The same in another language, with what the app has put into words.
pub fn shown_in(language: Written, view: &View) -> View {
    let mut view = View {
        shown_in: Some(language),
        ..view.clone()
    };
    if let Some(problem) = view.problem.as_mut().filter(|problem| problem.fix == Fix::Models) {
        problem.notice = without_a_key(language.texts());
    }
    view
}

/// What the app says of somebody who is to think and has no key.
fn without_a_key(texts: &Texts) -> Notice {
    let who = find("openrouter").expect("somebody of the table");
    let why = who.no_key(Where::Settings("dardo")).told(texts);
    Notice::new(&texts.notices.not_ready(who.name), why)
}

pub fn broken() -> View {
    View {
        problem: Some(Problem {
            notice: without_a_key(ENGLISH),
            fix: Fix::Models,
        }),
        talk: Talk::LiveStarts,
        ..ready()
    }
}

pub fn blind() -> View {
    View {
        problem: Some(Problem {
            notice: Notice::new("Allow Screen Recording", Lack::Screen.fix()),
            fix: Fix::Allow(Lack::Screen),
        }),
        lacks: [Lack::Screen].into(),
        ..new()
    }
}
