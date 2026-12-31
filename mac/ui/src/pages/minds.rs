//! Who thinks for Dardo, each on a key. Another one thinks at a press, and what is missing for that comes under the keys,
//! one thing at a time: a sign-in, a key or an address.

use dardo_app::{Thinks, View, by_host, by_host_on_a_line};
use dardo_kernel::config::is_loopback_url;
use dardo_language::{Texts, texts};
use dardo_providers::{At, Is, Offer, Pick, Provider, Trouble, all, find, near};

use crate::choosing::{Choosing, Seat, Stage, Whom, brings, is_closed, lacks, taken, waits_for_them};
use crate::own::{Own, Todo};
use crate::page::{
    Badge, Control, How, Logo, Mark, Mind, Row, Service, Sign, bare, button, choice, field, line, minds, pale, primary,
    search,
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
    let asked = asked(view, own);
    let mut rows = vec![keys(view, own, asked.as_ref())];
    if let Some(choosing) = &asked {
        rows.extend(under(view, own, choosing));
    }
    rows
}

/// For the key that they pressed. Or whoever thought for them cannot any more: then it is as if they had pressed that one.
fn asked(view: &View, own: &Own) -> Option<Choosing> {
    if own.choosing.is_some() {
        return own.choosing.clone();
    }
    let has_agreed = view.settings.agreed.is_some();
    let now = view.thinker.as_ref().filter(|now| has_agreed && !now.can)?;
    lacks(view, now.provider)?;
    let seat = Seat::of_who(now);
    let whom = Whom {
        pick: as_now(now),
        lacks: true,
        asks: true,
    };
    let mut choosing = Choosing::of(seat, Some(whom));
    if goes_on(view).any(|who| who.id == now.provider.id) {
        choosing.stage = Stage::Comes(taken(view));
    }
    Some(choosing)
}

/// It is asked once more, as it is.
fn as_now(now: &Thinks) -> Pick {
    Pick {
        model: now.model.clone(),
        address: now.address.clone(),
        ..Pick::of(now.provider)
    }
}

fn keys(view: &View, own: &Own, asked: Option<&Choosing>) -> Row {
    let says = &texts(view.shown_in).who_thinks;
    let other = other(view, asked);
    let key = |seat: Seat| {
        let (badge, name) = match seat {
            Seat::Claude => (Badge::Service(Service::Claude), "Claude Code"),
            Seat::ChatGpt => (ON_CHATGPT, "ChatGPT"),
            Seat::Gemini => (Badge::Service(Service::Gemini), "Gemini"),
            Seat::ThisMac => (Badge::Sign(Sign::Laptop), says.this_mac),
            Seat::Server => (Badge::Sign(Sign::Server), says.your_server),
            Seat::Others => other.map_or((Badge::Sign(Sign::Others), says.others), |other| {
                (badge(other), other.name)
            }),
        };
        Mind {
            badge,
            name: name.into(),
            how: how(seat, view, own, asked),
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
fn other(view: &View, asked: Option<&Choosing>) -> Option<&'static Provider> {
    let choosing = asked.filter(|choosing| choosing.seat == Seat::Others);
    let wanted = choosing
        .and_then(|choosing| choosing.pick.as_ref())
        .map(|pick| pick.provider);
    let now = view.thinker.as_ref().filter(|now| Seat::of_who(now) == Seat::Others);
    wanted.or(now.map(|now| now.provider))
}

fn how(seat: Seat, view: &View, own: &Own, asked: Option<&Choosing>) -> How {
    if let Some(choosing) = asked.filter(|choosing| choosing.seat == seat) {
        let did_not_come = |pick: &Pick| brings(view, pick.provider).is_some_and(|one| one.trouble.is_some());
        return match choosing.stage {
            Stage::Comes(_) if choosing.pick.as_ref().is_some_and(did_not_come) => How::Pressed,
            Stage::Comes(_) | Stage::Tried(_) => How::Tried,
            Stage::Asks | Stage::Failed(_) => How::Pressed,
        };
    }
    if own.choosing.is_none() && goes_on(view).any(|who| Seat::of(who, who.id != SERVER) == seat) {
        return How::Tried;
    }
    match &view.thinker {
        Some(now) if now.can && Seat::of_who(now) == seat => How::Lit,
        _ => How::Rests,
    }
}

/// Who is asked for a word, and what comes for somebody. They may have been elsewhere meanwhile.
fn goes_on(view: &View) -> impl Iterator<Item = &'static Provider> {
    let asked = view.taken.iter().filter(|taken| taken.end.is_none());
    let come = view.brings.iter().filter(|one| one.trouble.is_none());
    asked.map(|taken| taken.provider).chain(come.map(|one| one.provider))
}

/// Who thinks when that key is pressed. `None`: they look for somebody first.
fn whom(seat: Seat, view: &View) -> Option<Whom> {
    let of = |id: &str| find(id).map(Pick::of);
    let now = view.thinker.as_ref().filter(|now| Seat::of_who(now) == seat);
    let pick = match (seat, now) {
        (Seat::Others, _) => None,
        (_, Some(now)) => Some(as_now(now)),
        (Seat::Claude, None) => of(CLAUDE),
        (Seat::ChatGpt, None) => of(CHATGPT),
        (Seat::Gemini, None) => of(GEMINI),
        (Seat::ThisMac, None) => here(&view.offers).map(Pick::of),
        (Seat::Server, None) => of(SERVER),
    }?;
    Some(Whom {
        // Whoever thinks has all of it, whatever was seen before.
        lacks: !now.is_some_and(|now| now.can) && waits_for_them(view, pick.provider),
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
            let stays = offer.provider.id != SERVER && !offer.provider.passes_on;
            sees && stays && is_loopback_url(&found.address)
        }
        _ => false,
    };
    let ready = offers.iter().find(is_ready).map(|offer| offer.provider);
    ready.or_else(|| find(OLLAMA))
}

/// The one thing that is asked now.
fn under(view: &View, own: &Own, choosing: &Choosing) -> Vec<Row> {
    let all = texts(view.shown_in);
    let (says, taken) = (&all.who_thinks, taken(view));
    let Some(pick) = &choosing.pick else {
        return others(view, &choosing.find);
    };
    let trouble = match &choosing.stage {
        Stage::Tried(_) => return vec![],
        Stage::Failed(trouble) => Some(trouble.clone()),
        Stage::Asks | Stage::Comes(_) => lacks(view, pick.provider),
    };
    let unopened = own.unopened.as_deref();
    let is_theirs = view.thinker.as_ref().is_some_and(|now| now.address == pick.address);
    let on = On {
        choosing,
        taken,
        unopened,
        is_about_it: is_theirs || matches!(choosing.stage, Stage::Failed(_)),
    };
    let Some(trouble) = trouble else {
        return match choosing.stage {
            Stage::Comes(_) => vec![],
            _ => on.address(pick, None, all),
        };
    };
    let brings = brings(view, pick.provider);
    let why = brings.and_then(|one| one.trouble.as_deref());
    let is_claude = pick.provider.id == CLAUDE;
    match &trouble {
        Trouble::NoProgram(_) if is_claude => {
            let row = asks(why.unwrap_or(says.needs_claude));
            // It is on its way, and there is nothing to press.
            let comes = brings.map(|one| one.trouble.is_none());
            if comes.unwrap_or(choosing.stage != Stage::Asks) {
                return vec![row.marked(Mark::Runs, all)];
            }
            let install = on.button(true, all.first_steps.install, Own::bring);
            vec![row.with(install.named(all.first_steps.install_claude))]
        }
        Trouble::NoProgram(program) => on.leads(
            asks(says.needs_codex),
            program.page,
            primary(says.get_it, browses(program.page)),
            all,
        ),
        Trouble::NoSignIn(_) => {
            let plan = says.with_plan(pick.provider.thinker());
            // It stays while they are in their browser: they may have closed that page.
            let sign_in = on.button(true, all.first_steps.sign_in, Own::bring);
            vec![asks(why.unwrap_or(&plan)).with(sign_in)]
        }
        Trouble::Away { .. } if pick.provider.id == OLLAMA && is_new(view, pick) => on.leads(
            asks(says.needs_ollama),
            GET_OLLAMA,
            primary(says.get_it, browses(GET_OLLAMA)),
            all,
        ),
        Trouble::NoKey { .. } | Trouble::IsNoKey | Trouble::BadKey { .. } => on.key(pick, &trouble, all),
        Trouble::NoAddress { .. } | Trouble::BadAddress { .. } => on.address(pick, Some(&trouble), all),
        // Whatever it is called, it may be somewhere else.
        Trouble::Away { .. } if choosing.seat == Seat::Server => on.address(pick, Some(&trouble), all),
        // They have just written it, and one letter may be wrong.
        Trouble::Unreached { .. } if !pick.address.is_empty() => on.address(pick, Some(&trouble), all),
        // A page of the web, or another program: it answers, and has no models to take one of.
        Trouble::WhichModel { models, .. } if models.is_empty() && choosing.seat == Seat::Server => {
            on.address(pick, Some(&trouble), all)
        }
        Trouble::WhichModel { models, .. } if !models.is_empty() => {
            let first = (String::new(), says.choose_one.to_owned());
            let models = models.iter().map(|model| (model.clone(), model.clone()));
            let menu = choice(
                [first].into_iter().chain(models).collect(),
                &String::new(),
                on.does(Own::give_model),
            );
            vec![asks(says.which_model).with(menu.named(says.which_model))]
        }
        // Nothing to give: it says itself what can be done.
        _ => {
            let again = on.button(false, all.menu_box.try_again, Own::try_it);
            vec![line(by_host(&trouble.told(all), &pick.address)).wrapped().with(again)]
        }
    }
}

/// They want it for the first time, and it is nowhere on this Mac.
fn is_new(view: &View, pick: &Pick) -> bool {
    let thinks = |now: &Thinks| now.provider.id == pick.provider.id;
    !view.thinker.as_ref().is_some_and(thinks) && !is_closed(view, pick.provider)
}

fn asks(words: &str) -> Row {
    line(words).wrapped().roomy()
}

/// What the controls under the keys do. They may see them without having pressed a key.
struct On<'a> {
    choosing: &'a Choosing,
    /// So many they have taken.
    taken: u32,
    /// The page of the web that no browser opened.
    unopened: Option<&'a str>,
    /// What is wrong with an address is so of the one in the field, and not of the one before.
    is_about_it: bool,
}

/// Nothing says that it is open: they see it.
fn browses(page: &'static str) -> impl Fn(&mut Own) + 'static {
    move |own| own.todo.push(Todo::Browse(page.into()))
}

impl On<'_> {
    fn does<T: 'static>(&self, does: fn(&mut Own, T, u32)) -> impl Fn(T, &mut Own) + 'static {
        let (shown, taken) = (self.choosing.clone(), self.taken);
        move |given, own| {
            own.choosing.get_or_insert_with(|| shown.clone());
            does(own, given, taken);
        }
    }

    fn button(&self, is_primary: bool, title: &str, does: fn(&mut Own, u32)) -> Control {
        let (shown, taken) = (self.choosing.clone(), self.taken);
        let press = move |own: &mut Own| {
            own.choosing.get_or_insert_with(|| shown.clone());
            does(own, taken);
        };
        if is_primary {
            primary(title, press)
        } else {
            button(title, press)
        }
    }

    /// `button` opens this page of the web. When no browser does, they read where it is.
    fn leads(&self, row: Row, page: &str, button: Control, all: &Texts) -> Vec<Row> {
        let is_shut = self.unopened == Some(page);
        let there = page.trim_start_matches("https://");
        let why = is_shut.then(|| all.who_thinks.no_browser(there));
        super::with_a_note(row.with(button), why)
    }

    fn key(&self, pick: &Pick, trouble: &Trouble, all: &Texts) -> Vec<Row> {
        let (says, taken) = (&all.who_thinks, self.taken);
        let name = match pick.provider.key {
            Some(key) if !pick.provider.is_their_own() => key.of,
            // Most of those share one key, which has the name of nobody.
            _ => &by_host_on_a_line(pick.provider.name, &pick.address),
        };
        let is_wrong = pick.key.is_empty() && !matches!(trouble, Trouble::NoKey { .. });
        let hint = if is_wrong {
            says.wrong_key.to_owned()
        } else {
            says.paste_key(name)
        };
        let entered = move |own: &mut Own| own.enter(|pick| &pick.key, taken);
        let field = field(&pick.key, hint, self.does(Own::give_key), entered).secret();
        let row = bare(field.wrong(is_wrong).asked().named(says.paste_key(name))).roomy();
        match pick.provider.key.and_then(|key| key.page) {
            Some(page) => self.leads(row, page, button(says.make_key, browses(page)), all),
            None => vec![row],
        }
    }

    /// `trouble`: `None`, they may change it.
    fn address(&self, pick: &Pick, trouble: Option<&Trouble>, all: &Texts) -> Vec<Row> {
        let (says, taken) = (&all.who_thinks, self.taken);
        // A part of some is only theirs: what one looks like says which.
        let hint = match pick.provider.at {
            At::Theirs(like) => like,
            _ => says.address,
        };
        let why = trouble
            .filter(|_| self.is_about_it && !pick.address.is_empty())
            .map(|trouble| match trouble {
                Trouble::NoAddress { .. } => trouble.told(all),
                _ => says.no_answer.to_owned(),
            });
        let entered = move |own: &mut Own| own.enter(|pick| &pick.address, taken);
        let field = field(&pick.address, hint, self.does(Own::give_address), entered);
        let field = field.wrong(why.is_some()).asked().named(says.address);
        super::with_a_note(bare(field).roomy(), why)
    }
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
        lacks: waits_for_them(view, provider),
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
        CHATGPT | "openai" => ON_CHATGPT,
        GEMINI | "gemini-computer-use" => Badge::Service(Service::Gemini),
        id => Logo::of(id).map_or_else(|| Badge::first_of(provider.name), Badge::Logo),
    }
}

/// Those with this in their name: first the one that is called so, then those that begin with it.
/// Of nothing, the best known ones.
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
    found.sort_by_key(|provider| {
        let is_it = provider.name.to_lowercase() == name;
        (!is_it, !names(provider).iter().any(|known| known.starts_with(&name)))
    });
    if found.is_empty() {
        // A slip of the finger.
        found = near(&name).into_iter().filter_map(find).filter(is_for_them).collect();
    }
    found.truncate(MOST);
    found
}

#[cfg(test)]
mod tests {
    use dardo_app::{Missing, Taken, Wish};
    use dardo_language::ENGLISH;
    use dardo_providers::Where;

    use super::*;
    use crate::page::{Kind, Page};
    use crate::testing::samples::{lacking, ready, with_closed, with_server, with_thinker};

    const WHO: &str = "Who thinks";

    /// What they see, and what they do with it.
    struct They {
        view: View,
        own: Own,
    }

    impl They {
        fn see(view: View) -> They {
            They {
                view,
                own: Own::default(),
            }
        }

        fn page(&self) -> Page {
            Page(rows(&self.view, &self.own))
        }

        /// All that is asked under the keys.
        fn words(&self) -> String {
            self.page().words().join(" ")
        }

        fn press(&mut self, name: &str) -> &mut They {
            self.page().choose(WHO, name, &mut self.own);
            self
        }

        fn how(&self, name: &str) -> How {
            let page = self.page();
            let Kind::Minds { minds, .. } = &page.0[0].controls[0].kind else {
                panic!("the first row has them");
            };
            minds.iter().find(|mind| mind.name == name).expect("such a key").how
        }

        /// What the app does for them, in a word.
        fn does(&mut self) -> Vec<String> {
            let wishes = self.own.wishes().into_iter().map(|wish| match wish {
                Wish::Take(Pick {
                    provider,
                    model,
                    address,
                    key,
                }) => format!("takes {} {model} {address} {key}", provider.id)
                    .trim_end()
                    .into(),
                Wish::Bring(provider) => format!("brings {}", provider.id),
                Wish::Stay => "stays".into(),
                _ => "something else".into(),
            });
            wishes.collect()
        }

        /// Whom they took says this.
        fn hears(&mut self, nth: u32, end: Option<Result<(), Trouble>>) {
            let wanted = self.own.choosing.as_ref().and_then(|choosing| choosing.pick.as_ref());
            let provider = wanted.expect("they want somebody").provider;
            self.view.taken = Some(Taken { nth, provider, end });
            self.own.hear(&self.view.clone());
        }
    }

    #[test]
    fn a_press_asks_for_the_one_thing_that_is_missing_and_whoever_thinks_goes_on() {
        for (name, words, has) in [
            ("ChatGPT", "With your ChatGPT plan", &["Sign in"][..]),
            ("Gemini", "", &["Paste your Gemini key", "Create one"]),
            ("This Mac", "Needs Ollama", &["Get it"]),
            ("Your server", "", &["Address of your server"]),
            ("Others", "", &["Find another", "Others"]),
        ] {
            let mut they = They::see(ready());
            assert_eq!((they.page().0.len(), they.how(name)), (1, How::Rests));
            they.press(name);
            assert_eq!((they.how("Claude Code"), they.how(name)), (How::Lit, How::Pressed));
            assert_eq!(they.words(), words);
            assert!(has.iter().all(|control| they.page().has(control)), "{name}: {has:?}");
            assert!(they.does().is_empty(), "{name}: nobody is asked yet");
            // Once more, and it is all as before.
            they.press(name);
            assert_eq!((they.page().0.len(), they.how(name)), (1, How::Rests));
        }
    }

    #[test]
    fn with_nothing_missing_a_press_is_enough() {
        let mut they = They::see(with_server("ollama", "gemma3:4b", ready()));
        assert_eq!(they.press("This Mac").does(), ["takes ollama"]);
        assert_eq!((they.how("Claude Code"), they.how("This Mac")), (How::Lit, How::Tried));
        assert_eq!(they.page().0.len(), 1, "there is nothing to do");
        they.hears(1, None);
        assert_eq!(they.how("This Mac"), How::Tried);
        they.hears(1, Some(Ok(())));
        assert!(they.own.choosing.is_none());
        let mut they = They::see(with_thinker("ollama", "gemma3:4b", ready()));
        assert_eq!((they.how("Claude Code"), they.how("This Mac")), (How::Rests, How::Lit));
        assert_eq!(
            they.press("This Mac").does(),
            ["takes ollama gemma3:4b"],
            "it is tried again"
        );
    }

    #[test]
    fn a_key_that_they_paste_is_tried_by_itself_and_a_wrong_one_is_asked_for_again() {
        let mut they = They::see(ready());
        they.press("Gemini");
        let field = "Paste your Gemini key";
        for typed in ["a", "an", "an-"] {
            they.page().write(field, typed, &mut they.own);
        }
        assert!(they.does().is_empty(), "they are still typing");
        they.page().enter(field, &mut they.own);
        assert_eq!(they.does(), ["takes gemini   an-"]);
        they.hears(1, Some(Err(find("gemini").unwrap().bad_key())));
        assert_eq!(they.how("Gemini"), How::Pressed);
        let is_wrong = |they: &They| {
            let page = they.page();
            let Kind::Field {
                text,
                hint,
                is_wrong,
                is_secret,
                ..
            } = &page.0[1].controls[0].kind
            else {
                panic!("a field for the key");
            };
            assert!(text.is_empty() && *is_secret);
            (hint.clone(), *is_wrong)
        };
        assert_eq!(is_wrong(&they), ("That key does not work. Paste another".into(), true));
        they.page().enter(field, &mut they.own);
        assert!(they.does().is_empty(), "there is nothing in it");
        they.page().write(field, "an-invented-key", &mut they.own);
        assert_eq!(they.does(), ["takes gemini   an-invented-key"]);
        assert_eq!(they.page().0.len(), 1, "nothing is asked while it is tried");
    }

    #[test]
    fn a_page_of_the_web_opens_where_one_gets_what_is_missing() {
        for (name, button, page) in [
            ("Gemini", "Create one", "https://aistudio.google.com/"),
            ("This Mac", "Get it", "https://ollama.com/download"),
        ] {
            let mut they = They::see(ready());
            they.press(name).page().press(button, &mut they.own);
            assert!(
                matches!(&they.own.todo[..], [Todo::Browse(there)] if there.starts_with(page)),
                "{name}"
            );
        }
        let mut they = They::see(lacking("chatgpt", Some(Missing::Program), false, ready()));
        they.view.thinker = ready().thinker;
        assert_eq!(they.press("ChatGPT").words(), "Needs Codex, from OpenAI");
        they.page().press("Get it", &mut they.own);
        assert!(matches!(&they.own.todo[..], [Todo::Browse(_)]));
        // They have got it, and it is signed in: that one is taken by itself.
        they.view.offers = lacking("chatgpt", None, false, ready()).offers;
        they.own.todo.clear();
        they.own.hear(&they.view.clone());
        assert_eq!(they.does(), ["takes chatgpt"]);
    }

    #[test]
    fn a_page_that_no_browser_opened_is_named_where_they_asked_for_it() {
        let mut they = They::see(ready());
        let page = "https://aistudio.google.com/apikey";
        they.press("Gemini").page().press("Create one", &mut they.own);
        assert_eq!(they.words(), "", "it does not say that it is open");
        they.own.unopened = Some(page.into());
        let words = "Your browser did not open. The page is aistudio.google.com/apikey";
        assert_eq!(they.words(), words);
        assert!(they.page().has("Create one") && they.page().has("Paste your Gemini key"));
        assert_eq!(they.press("This Mac").words(), "Needs Ollama");
        they.own.unopened = Some(GET_OLLAMA.into());
        assert_eq!(
            they.words(),
            "Needs Ollama Your browser did not open. The page is ollama.com/download"
        );
    }

    #[test]
    fn they_sign_in_and_that_one_thinks() {
        let mut they = They::see(ready());
        they.press("ChatGPT").page().press("Sign in", &mut they.own);
        assert_eq!(they.does(), ["brings chatgpt"]);
        assert_eq!(they.how("ChatGPT"), How::Tried);
        they.view.brings = lacking("chatgpt", Some(Missing::SignIn), true, ready()).brings;
        they.own.hear(&they.view.clone());
        assert!(they.page().has("Sign in"), "they may have closed that page");
        // Nobody did.
        they.view.brings[0].trouble = Some("Nobody signed in.".into());
        assert_eq!(
            (they.how("ChatGPT"), they.words()),
            (How::Pressed, "Nobody signed in.".into())
        );
        they.page().press("Sign in", &mut they.own);
        assert_eq!(they.does(), ["brings chatgpt"]);
        // They did, and the app takes that one by itself.
        they.view.brings.clear();
        they.view.offers = lacking("chatgpt", None, false, ready()).offers;
        they.hears(1, None);
        assert!(they.does().is_empty(), "it is taken once");
        assert_eq!((they.how("ChatGPT"), they.page().0.len()), (How::Tried, 1));
        they.hears(1, Some(Ok(())));
        assert!(they.own.choosing.is_none());
    }

    #[test]
    fn what_goes_on_while_they_look_elsewhere_is_there_when_they_come_back() {
        let mut they = They::see(ready());
        they.view.brings = lacking("chatgpt", Some(Missing::SignIn), true, ready()).brings;
        assert_eq!((they.how("ChatGPT"), they.page().0.len()), (How::Tried, 1));
        assert_eq!(they.press("ChatGPT").words(), "With your ChatGPT plan");
        let mut they = They::see(ready());
        they.press("Gemini");
        they.page()
            .write("Paste your Gemini key", "an-invented-key", &mut they.own);
        they.hears(1, None);
        they.own.turn_away();
        assert_eq!((they.how("Gemini"), they.page().0.len()), (How::Tried, 1));
        // Whoever has to think comes: there is nothing more to press.
        let they = They::see(lacking("claude-code", Some(Missing::Program), true, ready()));
        assert_eq!(
            (they.how("Claude Code"), they.words()),
            (How::Tried, "Needs a paid Claude plan".into())
        );
        assert!(!they.page().has("Install Claude Code"));
    }

    #[test]
    fn they_may_want_another_one_before_that_one_has_answered() {
        let mut they = They::see(with_server("ollama", "gemma3:4b", ready()));
        they.press("This Mac");
        they.hears(1, None);
        assert_eq!(they.press("Gemini").does(), ["takes ollama", "stays"]);
        assert_eq!((they.how("This Mac"), they.how("Gemini")), (How::Rests, How::Pressed));
        // An answer from before is for nobody.
        they.press("This Mac");
        they.hears(1, Some(Err(find("gemini").unwrap().bad_key())));
        assert_eq!(they.how("This Mac"), How::Tried);
    }

    #[test]
    fn a_server_of_theirs_needs_its_address_and_then_perhaps_a_model() {
        let mut they = They::see(ready());
        let (field, there) = ("Address of your server", "http://ada.example:8080/v1");
        they.press("Your server").page().write(field, there, &mut they.own);
        assert_eq!(they.does(), [format!("takes openai-compatible  {there}")]);
        they.hears(1, Some(Err(find("openai-compatible").unwrap().away(there))));
        assert_eq!(they.words(), "No answer. Check the address");
        // What they gave is still there, and right again as soon as they change it.
        they.page().write(field, "http://ada.example:8081/v1", &mut they.own);
        assert_eq!((they.words(), they.does()), (String::new(), vec![]));
        they.page().enter(field, &mut they.own);
        let models = ["one", "two"].map(String::from).into();
        they.hears(2, Some(Err(Trouble::WhichModel { of: "x", models })));
        assert_eq!(they.words(), "Which model?");
        assert_eq!(
            they.page().options("Which model?"),
            (vec!["Choose", "one", "two"], Some("Choose"))
        );
        they.does();
        they.page().choose("Which model?", "Choose", &mut they.own);
        assert!(they.does().is_empty(), "that is none");
        they.page().choose("Which model?", "two", &mut they.own);
        assert_eq!(they.does(), ["takes openai-compatible two http://ada.example:8081/v1"]);
        // What answers there may be no such server at all.
        let mut they = They::see(ready());
        they.press("Your server")
            .page()
            .write(field, "https://ada.example", &mut they.own);
        they.does();
        they.hears(
            1,
            Some(Err(Trouble::WhichModel {
                of: "x",
                models: vec![],
            })),
        );
        assert_eq!(they.words(), "No answer. Check the address");
        assert!(they.page().has(field), "to write another one");
        // The one that thinks is away, and they see at once which one that is.
        let mut they = They::see(with_thinker("vllm", "one", ready()));
        let now = they.view.thinker.as_mut().unwrap();
        (now.can, now.is_here, now.address) = (false, false, there.into());
        assert_eq!(they.words(), "No answer. Check the address");
    }

    /// They know it by the host that they typed: the way one speaks to it has a name that says nothing to them.
    #[test]
    fn a_server_of_theirs_has_the_name_of_its_host() {
        let (field, there) = ("Address of your server", "http://studio.example:8080/v1");
        let server = find("openai-compatible").unwrap();
        let hears = |trouble: Trouble| {
            let mut they = They::see(ready());
            they.press("Your server").page().write(field, there, &mut they.own);
            they.does();
            they.hears(1, Some(Err(trouble)));
            they
        };
        let they = hears(server.no_key(Where::Settings("dardo")));
        assert!(they.page().has("Paste your studio.example key"), "{}", they.words());
        let they = hears(Trouble::NoMoney { of: server.name });
        let told = Trouble::NoMoney { of: "studio.example" }.told(ENGLISH);
        assert!(they.words().contains(&told), "{}", they.words());
    }

    /// A part of the address of this one is only theirs.
    #[test]
    fn an_address_with_a_slip_can_be_put_right() {
        let azure = find("azure").unwrap();
        let (field, slip) = ("Address of your server", "https://adda.openai.azure.com/openai/v1");
        let mut they = They::see(ready());
        they.press("Others");
        they.page().write("Find another", azure.name, &mut they.own);
        they.page().choose("Others", azure.name, &mut they.own);
        they.page().write(field, slip, &mut they.own);
        assert_eq!(they.does(), [format!("takes azure  {slip}")]);
        they.hears(1, Some(Err(azure.away(slip))));
        assert_eq!(they.words(), "No answer. Check the address");
        let there = "https://ada.openai.azure.com/openai/v1";
        they.page().write(field, there, &mut they.own);
        they.page().enter(field, &mut they.own);
        assert_eq!(they.does(), [format!("takes azure  {there}")]);
    }

    /// Nobody typed where it is: it is not the address that is wrong.
    #[test]
    fn a_service_that_is_out_of_reach_is_asked_once_more() {
        let mut they = They::see(ready());
        they.press("Gemini")
            .page()
            .write("Paste your Gemini key", "an-invented-key", &mut they.own);
        they.does();
        let away = find("gemini").unwrap().away("");
        they.hears(1, Some(Err(away.clone())));
        assert_eq!(they.words(), away.told(texts(None)));
        they.page().press("Try again", &mut they.own);
        assert_eq!(they.does(), ["takes gemini   an-invented-key"]);
    }

    #[test]
    fn whoever_thinks_already_is_asked_for_nothing() {
        let mut they = They::see(ready());
        they.press("Gemini");
        // They gave the key in a terminal.
        they.view = with_thinker("gemini", "", ready());
        they.own.hear(&they.view.clone());
        assert_eq!((they.how("Gemini"), they.page().0.len()), (How::Lit, 1));
        // A server of theirs may be somewhere else from now on.
        they.view = with_thinker("vllm", "one", ready());
        they.view.thinker.as_mut().unwrap().is_here = false;
        they.press("Your server");
        they.own.hear(&they.view.clone());
        assert!(they.page().has("Address of your server"));
    }

    #[test]
    fn others_are_found_by_their_name() {
        let mut they = They::see(ready());
        they.press("Others");
        let shown = |they: &They| they.page().find_others().unwrap_or_default();
        let known = ["Grok", "OpenRouter", "DeepSeek", "Mistral", "Qwen", "Kimi"];
        assert_eq!(shown(&they), known);
        for (typed, first) in [
            ("groq", "Groq"),
            ("  NVID", "NVIDIA"),
            ("cerebra", "Cerebras"),
            ("xai", "Grok"),
            // And not their clouds and plans.
            ("ollama", "Ollama"),
            ("StepFun", "StepFun"),
        ] {
            they.page().write("Find another", typed, &mut they.own);
            assert_eq!(shown(&they).first().map(String::as_str), Some(first), "{typed}");
        }
        they.page().write("Find another", "xyzxyz", &mut they.own);
        assert_eq!((shown(&they), they.words()), (vec![], "None is called that".into()));
        they.page().write("Find another", "mistral", &mut they.own);
        // Return is enough.
        they.page().enter("Find another", &mut they.own);
        assert_eq!((they.how("Mistral"), they.does()), (How::Pressed, vec![]));
        assert!(they.page().has("Paste your Mistral key"));
        // One that has a key of its own is on that one.
        they.press("Mistral").press("Others");
        they.page().write("Find another", "chatgpt", &mut they.own);
        they.page().enter("Find another", &mut they.own);
        assert_eq!((they.how("ChatGPT"), they.how("Others")), (How::Pressed, How::Rests));
    }

    #[test]
    fn who_has_a_sign_shows_it_and_the_others_their_letter() {
        let of = |id: &str| badge(find(id).unwrap());
        assert!(KNOWN.iter().all(|id| matches!(of(id), Badge::Logo(_))));
        assert_eq!((of("openai"), of("groq")), (ON_CHATGPT, Badge::Letters("G")));
    }

    #[test]
    fn everybody_of_the_table_can_be_wanted_and_says_what_is_missing() {
        for provider in all().filter(|provider| provider.can_talk() && provider.id != SERVER) {
            let mut they = They::see(ready());
            they.press("Others");
            they.page().write("Find another", provider.name, &mut they.own);
            let names = they.page().find_others().unwrap_or_default();
            assert!(
                names.iter().any(|name| name == provider.name),
                "{}: {names:?}",
                provider.id
            );
            they.page().choose("Others", provider.name, &mut they.own);
            let is_taken = !they.does().is_empty();
            assert!(is_taken || they.page().0.len() > 1, "{} asks for nothing", provider.id);
            // Whoever lacks a key comes to where that service makes them.
            if they.page().has("Create one") {
                they.page().press("Create one", &mut they.own);
                let page = provider.key.unwrap().page.unwrap();
                let [Todo::Browse(there)] = &they.own.todo[..] else {
                    panic!("{} opens nothing", provider.id);
                };
                assert!(there == page && page.starts_with("https://"), "{there}");
            }
        }
    }

    #[test]
    fn whoever_thinks_is_on_the_right_key() {
        for (id, is_here, key) in [
            ("claude-code", false, "Claude Code"),
            ("chatgpt", false, "ChatGPT"),
            ("gemini", false, "Gemini"),
            ("mistral", false, "Mistral"),
            ("lmstudio", true, "This Mac"),
            ("openai-compatible", true, "This Mac"),
            ("vllm", false, "Your server"),
        ] {
            let mut view = with_thinker(id, "", ready());
            view.thinker.as_mut().unwrap().is_here = is_here;
            assert_eq!(They::see(view).how(key), How::Lit, "{id}");
        }
    }

    #[test]
    fn whoever_cannot_think_any_more_is_not_lit_and_says_why_at_once() {
        let mut they = They::see(lacking("chatgpt", Some(Missing::SignIn), false, ready()));
        assert_eq!(
            (they.how("ChatGPT"), they.words()),
            (How::Pressed, "With your ChatGPT plan".into())
        );
        they.page().press("Sign in", &mut they.own);
        assert_eq!(
            (they.does(), they.how("ChatGPT")),
            (vec!["brings chatgpt".to_owned()], How::Tried)
        );
        // Somebody new has chosen nobody yet.
        let mut they = They::see(View {
            settings: Default::default(),
            ..lacking("claude-code", Some(Missing::Program), false, ready())
        });
        assert_eq!((they.how("Claude Code"), they.page().0.len()), (How::Rests, 1));
        assert_eq!(they.press("Claude Code").words(), "Needs a paid Claude plan");
    }

    #[test]
    fn whatever_else_is_wrong_is_said_with_what_can_be_done() {
        let mut they = They::see(with_server("ollama", "gemma3:4b", ready()));
        they.press("This Mac").does();
        they.hears(1, Some(Err(Trouble::NoMoney { of: "Ollama" })));
        let why = Trouble::NoMoney { of: "Ollama" }.told(texts(None));
        assert_eq!(they.words(), why);
        they.page().press("Try again", &mut they.own);
        assert_eq!(they.does(), ["takes ollama"]);
    }

    /// What a field asks for, what stands beside it, and `[what]` can be pressed.
    fn under_the_keys(page: &Page) -> Vec<String> {
        let rows = || page.0[1..].iter();
        let controls = rows().flat_map(|row| &row.controls);
        let controls = controls.filter_map(|control| match &control.kind {
            Kind::Field { text, hint, .. } if text.is_empty() => Some(format!("[{hint}: ]")),
            Kind::Field { text, .. } => Some(format!("[{text}]")),
            Kind::Button { title, .. } => Some(format!("[{title}]")),
            Kind::Choice { .. } => Some("[Choose]".into()),
            _ => None,
        });
        let words = rows().flat_map(|row| [&*row.words, &*row.then, &*row.note]);
        let words = words.filter(|words| !words.is_empty()).map(String::from);
        words.chain(controls).collect()
    }

    /// `cargo test -p dardo-ui whatever_is_wrong_with -- --nocapture` says what they read of each.
    #[test]
    fn whatever_is_wrong_with_anybody_there_is_something_to_press() {
        for provider in all().filter(|provider| provider.can_talk()) {
            let of = provider.name;
            let model = provider.start.unwrap_or("a-model").to_owned();
            let gone = Trouble::NoModel {
                of,
                id: provider.id,
                model,
                choose_in: Where::Here,
            };
            let wrong = [
                ("nothing given", None),
                ("a wrong key", Some(provider.bad_key())),
                ("nobody answers", Some(provider.away("http://localhost:9999/v1"))),
                ("over its limit", Some(Trouble::NoMore { of, wait: Some(600) })),
                ("nothing to pay with", Some(Trouble::NoMoney { of })),
                ("its model is gone", Some(gone)),
            ];
            for (state, trouble) in wrong {
                let mut they = They::see(ready());
                if provider.id == SERVER {
                    they.press("Your server");
                } else {
                    they.press("Others");
                    they.page().write("Find another", of, &mut they.own);
                    they.page().choose("Others", of, &mut they.own);
                }
                if let Some(trouble) = trouble {
                    let address = "Address of your server";
                    if they.page().has(address) {
                        they.page().write(address, "http://localhost:9999/v1", &mut they.own);
                    }
                    they.own.try_it(0);
                    they.hears(1, Some(Err(trouble)));
                }
                let read = under_the_keys(&they.page());
                println!("{} | {state} | {}", provider.id, read.join(" "));
                let is_tried = !they.does().is_empty() && state == "nothing given";
                let can_press = read.iter().any(|one| one.starts_with('['));
                assert!(is_tried || can_press, "{of}, {state}: {read:?}");
            }
        }
    }

    /// Nobody has to get what is on this Mac, nor to look for it there.
    #[test]
    fn a_press_opens_an_app_that_is_closed() {
        let ollama = find("ollama").unwrap();
        let mut they = They::see(with_closed("ollama", true, ready()));
        assert_eq!(they.press("This Mac").does(), ["takes ollama"]);
        they.hears(1, None);
        assert_eq!((they.how("This Mac"), they.page().0.len()), (How::Tried, 1));
        // It is open, and says nothing.
        let away = lacks(&they.view, ollama).unwrap();
        they.hears(1, Some(Err(away)));
        let why = "Ollama does not answer at http://localhost:11434/v1. Is it running?";
        assert_eq!((they.how("This Mac"), &*they.words()), (How::Pressed, why));
        they.page().press("Try again", &mut they.own);
        assert_eq!(they.does(), ["takes ollama"]);
        // Among the others it is the same one.
        let mut they = They::see(with_closed("ollama", true, ready()));
        they.press("Others")
            .page()
            .write("Find another", "ollama", &mut they.own);
        they.page().enter("Find another", &mut they.own);
        assert_eq!(they.does(), ["takes ollama"]);
        // It thinks for them, and they have closed it since.
        let mut view = with_closed("ollama", true, with_thinker("ollama", "gemma3:4b", ready()));
        view.thinker.as_mut().unwrap().can = false;
        let mut they = They::see(view);
        assert_eq!((they.how("This Mac"), &*they.words()), (How::Pressed, why));
        they.page().press("Try again", &mut they.own);
        assert_eq!(they.does(), ["takes ollama gemma3:4b"]);
    }

    /// What Homebrew brings is no app: they have it, and start it where they got it.
    #[test]
    fn a_program_of_the_terminal_is_told_with_what_starts_it() {
        let mut they = They::see(with_closed("ollama", false, ready()));
        assert!(they.press("This Mac").does().is_empty());
        let why = "Ollama does not answer at http://localhost:11434/v1. Is it running? To start it, type “ollama serve” in a \
                   terminal.";
        assert_eq!(they.words(), why);
        they.page().press("Try again", &mut they.own);
        assert_eq!(they.does(), ["takes ollama"]);
    }

    /// They typed `ollama rm`, a service took that model away, or their server has another one since. The list of models is
    /// nowhere in the window, so "Try again" has to find one that is there.
    #[test]
    fn whoever_thinks_with_a_model_that_is_gone_gets_one_that_is_there() {
        let gone = |of, id| Trouble::NoModel {
            of,
            id,
            model: "gone".into(),
            choose_in: dardo_providers::Where::Here,
        };
        let there = with_server("ollama", "qwen3-vl:4b", ready());
        for (id, name, view) in [("ollama", "This Mac", there), ("gemini", "Gemini", ready())] {
            let mut they = They::see(with_thinker(id, "gone", view));
            assert_eq!(they.press(name).does(), [format!("takes {id} gone")]);
            they.hears(1, Some(Err(gone(name, id))));
            they.page().press("Try again", &mut they.own);
            assert_eq!(they.does(), [format!("takes {id}")]);
        }
        for address in ["http://ada.example:8080/v1", "http://ada.example:9090/v1"] {
            let mut view = with_thinker("vllm", "gone", ready());
            let now = view.thinker.as_mut().unwrap();
            (now.is_here, now.address) = (false, "http://ada.example:8080/v1".into());
            let mut they = They::see(view);
            they.press("Your server");
            they.page().write("Address of your server", address, &mut they.own);
            they.page().enter("Address of your server", &mut they.own);
            they.does();
            they.hears(1, Some(Err(gone("vLLM", "vllm"))));
            they.page().press("Try again", &mut they.own);
            assert_eq!(they.does(), [format!("takes vllm  {address}")]);
        }
    }

    /// LiteLLM hands on what it gets to whom its owner says, such as OpenAI, with their key: nothing of it stays here.
    #[test]
    fn whoever_presses_this_mac_gets_nobody_who_passes_it_on() {
        let mut they = They::see(with_server("litellm", "gpt-6-luna", ready()));
        assert!(they.press("This Mac").does().is_empty(), "it takes LiteLLM");
        assert_eq!(they.words(), "Needs Ollama");
    }
}
