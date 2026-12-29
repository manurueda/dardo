//! Who thinks for Dardo, each on a key. Another one thinks at a press, and what is missing for that comes under the keys,
//! one thing at a time: a sign-in, a key or an address.

use dardo_app::{Thinks, View, Wish};
use dardo_kernel::config::is_loopback_url;
use dardo_language::{Texts, texts};
use dardo_providers::{Is, Offer, Pick, Provider, Trouble, all, find, near};

use crate::choosing::{Choosing, Seat, Stage, Whom, lacks, taken};
use crate::own::{Own, Todo};
use crate::page::{
    Badge, How, Mind, Row, Service, Sign, bare, button, choice, field, line, minds, pale, primary, search,
};

/// Its own sign, which only says which service that is. The other way to say it: `Badge::Letters("GPT")`.
const ON_CHATGPT: Badge = Badge::Service(Service::ChatGpt);

const CLAUDE: &str = "claude-code";
const CHATGPT: &str = "chatgpt";
const GEMINI: &str = "gemini";
const OLLAMA: &str = "ollama";
/// A server of theirs, whatever it is called.
const SERVER: &str = "openai-compatible";
/// The others that one sees before one looks for somebody.
const KNOWN: [&str; 6] = ["xai", "openrouter", "deepseek", "mistral", "alibaba", "moonshot"];
/// So many are shown of those that have the name.
const MOST: usize = 12;
const GET_OLLAMA: &str = "https://ollama.com/download";

impl Seat {
    pub const ALL: [Seat; 6] = [
        Seat::Claude,
        Seat::ChatGpt,
        Seat::Gemini,
        Seat::ThisMac,
        Seat::Server,
        Seat::Others,
    ];

    /// `is_here`: a server of theirs that is on this Mac.
    fn of(provider: &Provider, is_here: bool) -> Seat {
        match provider.id {
            CLAUDE => Seat::Claude,
            CHATGPT => Seat::ChatGpt,
            GEMINI | "gemini-computer-use" => Seat::Gemini,
            _ if !provider.is_their_own() => Seat::Others,
            _ if is_here => Seat::ThisMac,
            _ => Seat::Server,
        }
    }

    fn of_who(now: &Thinks) -> Seat {
        Seat::of(now.provider, now.is_here)
    }
}

/// The keys, and under them what is asked now.
pub fn rows(view: &View, own: &Own) -> Vec<Row> {
    let mut rows = vec![keys(view, own)];
    if let Some(choosing) = &own.choosing {
        rows.extend(under(view, choosing));
    }
    rows
}

fn keys(view: &View, own: &Own) -> Row {
    let says = &texts(view.shown_in).who_thinks;
    let other = other(view, own);
    let key = |seat: Seat| {
        let (badge, name) = match seat {
            Seat::Claude => (Badge::Service(Service::Claude), "Claude Code"),
            Seat::ChatGpt => (ON_CHATGPT, "ChatGPT"),
            Seat::Gemini => (Badge::Service(Service::Gemini), "Gemini"),
            Seat::ThisMac => (Badge::Sign(Sign::Mac), says.this_mac),
            Seat::Server => (Badge::Sign(Sign::Server), says.your_server),
            Seat::Others => other.map_or((Badge::Sign(Sign::Others), says.others), |other| {
                (Badge::first_of(other.name), other.name)
            }),
        };
        Mind {
            badge,
            name: name.into(),
            how: how(seat, view, own),
        }
    };
    let whom = Seat::ALL.map(|seat| whom(seat, view));
    let taken = taken(view);
    let press = move |place: usize, own: &mut Own| {
        if let (Some(seat), Some(whom)) = (Seat::ALL.get(place), whom.get(place)) {
            own.press_key(*seat, whom.clone(), taken);
        }
    };
    bare(minds(Seat::ALL.map(key).into(), false, press).named(says.who))
}

/// Of the others the one that they want, or else the one that thinks.
fn other(view: &View, own: &Own) -> Option<&'static Provider> {
    let choosing = own.choosing.as_ref().filter(|choosing| choosing.seat == Seat::Others);
    let wanted = choosing
        .and_then(|choosing| choosing.pick.as_ref())
        .map(|pick| pick.provider);
    let now = view.thinker.as_ref().filter(|now| Seat::of_who(now) == Seat::Others);
    wanted.or(now.map(|now| now.provider))
}

fn how(seat: Seat, view: &View, own: &Own) -> How {
    if let Some(choosing) = own.choosing.as_ref().filter(|choosing| choosing.seat == seat) {
        return match choosing.stage {
            Stage::Tried(_) => How::Tried,
            Stage::Asks | Stage::Failed(_) => How::Pressed,
        };
    }
    // They were elsewhere meanwhile.
    let asked = view
        .taken
        .as_ref()
        .filter(|taken| own.choosing.is_none() && taken.end.is_none());
    if asked.is_some_and(|asked| Seat::of(asked.provider, asked.provider.id != SERVER) == seat) {
        return How::Tried;
    }
    match &view.thinker {
        Some(now) if now.can && Seat::of_who(now) == seat => How::Lit,
        _ => How::Rests,
    }
}

/// Who thinks when that key is pressed. `None`: they look for somebody first.
fn whom(seat: Seat, view: &View) -> Option<Whom> {
    let of = |id: &str| find(id).map(Pick::of);
    let now = view.thinker.as_ref().filter(|now| Seat::of_who(now) == seat);
    let pick = match (seat, now) {
        (Seat::Others, _) => None,
        // It is asked once more, as it is.
        (_, Some(now)) => Some(Pick {
            model: now.model.clone(),
            address: now.address.clone(),
            ..Pick::of(now.provider)
        }),
        (Seat::Claude, None) => of(CLAUDE),
        (Seat::ChatGpt, None) => of(CHATGPT),
        (Seat::Gemini, None) => of(GEMINI),
        (Seat::ThisMac, None) => here(&view.offers).map(Pick::of),
        (Seat::Server, None) => of(SERVER),
    }?;
    Some(Whom {
        lacks: lacks(view, pick.provider).is_some(),
        // Nobody else knows where it is, and one changes it here.
        asks: seat == Seat::Server,
        pick,
    })
}

/// Whichever server on this Mac has a model that sees. The table begins with the best known one, which is also the one to
/// get.
fn here(offers: &[Offer]) -> Option<&'static Provider> {
    let is_ready = |offer: &&Offer| match &offer.is {
        Is::Server(found) => {
            let sees = !found.that_see(offer.provider).is_empty();
            sees && offer.provider.id != SERVER && is_loopback_url(&found.address)
        }
        _ => false,
    };
    let ready = offers.iter().find(is_ready).map(|offer| offer.provider);
    ready.or_else(|| find(OLLAMA))
}

/// The one thing that is asked now.
fn under(view: &View, choosing: &Choosing) -> Vec<Row> {
    let all = texts(view.shown_in);
    let (says, taken) = (&all.who_thinks, taken(view));
    let Some(pick) = &choosing.pick else {
        return others(view, &choosing.find);
    };
    let trouble = match &choosing.stage {
        Stage::Tried(_) => return vec![],
        Stage::Failed(trouble) => Some(trouble.clone()),
        Stage::Asks => lacks(view, pick.provider),
    };
    let Some(trouble) = trouble else {
        return address(pick, None, all, taken);
    };
    let is_claude = pick.provider.id == CLAUDE;
    let browse = |page: &'static str| move |own: &mut Own| own.todo.push(Todo::Browse(page.into()));
    match &trouble {
        Trouble::NoProgram(_) if is_claude => {
            let install = primary(all.first_steps.install, |own| own.wish(Wish::Claude));
            vec![asks(says.needs_claude).with(install.named(all.first_steps.install_claude))]
        }
        Trouble::NoProgram(program) => {
            vec![asks(says.needs_codex).with(primary(says.get_it, browse(program.page)))]
        }
        Trouble::NoSignIn(_) => {
            let name = pick.provider.thinker();
            let sign_in = primary(all.first_steps.sign_in, |own| own.wish(Wish::Claude));
            vec![asks(&says.with_plan(name)).with(sign_in)]
        }
        Trouble::Away { .. } if pick.provider.id == OLLAMA && choosing.seat == Seat::ThisMac => {
            vec![asks(says.needs_ollama).with(primary(says.get_it, browse(GET_OLLAMA)))]
        }
        Trouble::NoKey { .. } | Trouble::IsNoKey | Trouble::BadKey { .. } => {
            vec![key(pick, &trouble, all, taken)]
        }
        Trouble::NoAddress { .. } | Trouble::BadAddress { .. } => address(pick, Some(&trouble), all, taken),
        Trouble::Away { .. } if pick.provider.id == SERVER => address(pick, Some(&trouble), all, taken),
        Trouble::WhichModel { models, .. } => {
            let models = models.iter().map(|model| (model.clone(), model.clone())).collect();
            let choose = move |model, own: &mut Own| own.give_model(model, taken);
            vec![asks(says.which_model).with(choice(models, &String::new(), choose))]
        }
        // Nothing to give: it says itself what can be done.
        _ => {
            let again = button(all.menu_box.try_again, move |own| own.try_it(taken));
            vec![line(trouble.told(all)).wrapped().with(again)]
        }
    }
}

fn asks(words: &str) -> Row {
    line(words).roomy()
}

fn key(pick: &Pick, trouble: &Trouble, all: &Texts, taken: u32) -> Row {
    let says = &all.who_thinks;
    let name = pick.provider.key.map_or(pick.provider.name, |key| key.of);
    let is_wrong = pick.key.is_empty() && !matches!(trouble, Trouble::NoKey { .. });
    let hint = if is_wrong {
        says.wrong_key.to_owned()
    } else {
        says.paste_key(name)
    };
    let typed = move |key, own: &mut Own| own.give_key(key, taken);
    let entered = move |own: &mut Own| own.enter(|pick| &pick.key, taken);
    let field = field(&pick.key, hint, typed, entered).secret().wrong(is_wrong).asked();
    let row = bare(field.named(says.paste_key(name))).roomy();
    match pick.provider.key.and_then(|key| key.page) {
        Some(page) => row.with(button(says.make_key, move |own| {
            own.todo.push(Todo::Browse(page.into()))
        })),
        None => row,
    }
}

/// `trouble`: `None`, they may change it.
fn address(pick: &Pick, trouble: Option<&Trouble>, all: &Texts, taken: u32) -> Vec<Row> {
    let says = &all.who_thinks;
    // A part of some is only theirs: what one looks like says which.
    let hint = match trouble {
        Some(Trouble::NoAddress { such_as, .. }) if pick.provider.id != SERVER => *such_as,
        _ => says.address,
    };
    let why = trouble
        .filter(|_| !pick.address.is_empty())
        .map(|trouble| match trouble {
            Trouble::NoAddress { .. } => trouble.told(all),
            _ => says.no_answer.to_owned(),
        });
    let typed = move |address, own: &mut Own| own.give_address(address, taken);
    let entered = move |own: &mut Own| own.enter(|pick| &pick.address, taken);
    let field = field(&pick.address, hint, typed, entered).wrong(why.is_some()).asked();
    super::with_a_note(bare(field.named(says.address)).roomy(), why)
}

fn others(view: &View, name: &str) -> Vec<Row> {
    let says = &texts(view.shown_in).who_thinks;
    let taken = taken(view);
    let found = found(name);
    let tile = |provider: &&'static Provider| Mind {
        badge: badge(provider),
        name: provider.name.into(),
        how: How::Rests,
    };
    let tiles: Vec<Mind> = found.iter().map(tile).collect();
    let whom: Vec<(Seat, Whom)> = found.iter().map(|provider| wanted(provider, view)).collect();
    let press = move |place: usize, own: &mut Own| {
        if let Some((seat, whom)) = whom.get(place) {
            own.choose(*seat, whom.clone(), taken);
        }
    };
    let first = press.clone();
    let field = search(name, says.find_another, |name, own| own.look_for(name));
    // Return takes the first one of those that they looked for.
    let field = if name.trim().is_empty() {
        field
    } else {
        field.enters(move |own| first(0, own))
    };
    let under = match tiles.is_empty() {
        true => pale(says.none_found),
        false => bare(minds(tiles, true, press).named(says.others)),
    };
    vec![bare(field.asked().named(says.find_another)).roomy(), under.close()]
}

/// One that has a key in the row is on that one.
fn wanted(provider: &'static Provider, view: &View) -> (Seat, Whom) {
    let whom = Whom {
        pick: Pick::of(provider),
        lacks: lacks(view, provider).is_some(),
        asks: false,
    };
    let seat = if provider.is_their_own() {
        Seat::Others
    } else {
        Seat::of(provider, false)
    };
    (seat, whom)
}

fn badge(provider: &'static Provider) -> Badge {
    match provider.id {
        CLAUDE => Badge::Service(Service::Claude),
        CHATGPT => ON_CHATGPT,
        GEMINI => Badge::Service(Service::Gemini),
        _ => Badge::first_of(provider.name),
    }
}

/// Those with this in their name, first those that begin with it. Of nothing, the best known ones.
fn found(name: &str) -> Vec<&'static Provider> {
    let name = name.trim().to_lowercase();
    if name.is_empty() {
        return KNOWN.iter().filter_map(|id| find(id)).collect();
    }
    let is_for_them = |provider: &&Provider| provider.id != SERVER && provider.can_talk();
    let names = |provider: &Provider| {
        let names = [provider.name, provider.company, provider.id].into_iter();
        names
            .chain(provider.also.iter().copied())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let has = |provider: &&Provider| names(provider).iter().any(|known| known.contains(&name));
    let mut found: Vec<_> = all().filter(is_for_them).filter(has).collect();
    found.sort_by_key(|provider| !names(provider).iter().any(|known| known.starts_with(&name)));
    if found.is_empty() {
        // A slip of the finger.
        found = near(&name).into_iter().filter_map(find).filter(is_for_them).collect();
    }
    found.truncate(MOST);
    found
}
