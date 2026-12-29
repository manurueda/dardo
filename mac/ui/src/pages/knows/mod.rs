//! All that they told Dardo to remember: how they like things, the words that it hears wrong, a card for each person, folder
//! or thing that they call by a name, and what they say in place of an order.

mod keep;
mod state;
#[cfg(test)]
mod tests;

use dardo_app::View;
use dardo_instant::{named, why_taken};
use dardo_kernel::config::Card;
use dardo_kernel::redact::is_never_kept;
use dardo_knows::{Fields, Wrong, fits};
use dardo_language::{Date, ENGLISH, Texts, texts};
use dardo_text::unicode::lower_without_marks;

use self::keep::Keeper;
pub use self::state::{Knows, Refused, Which, Whole};
use crate::clock::Day;
use crate::own::Own;
use crate::page::{
    Cards, Control, Do, Front, Ground, Lines, Mark, Page, Row, Sign, Style, Tile, Under, bare, button, head, label,
    line, part, search, writes,
};
use crate::shown::Body;

/// One of them, as the tiles need it.
struct Item {
    which: Which,
    tile: Tile,
    /// All that is written on it, for whoever looks for something.
    holds: String,
    /// When they last had it in mind, in seconds since 1970. `None`: it stays in front.
    at: Option<f64>,
    is_asleep: bool,
}

pub fn body(view: &View, own: &Own) -> Body {
    let all = texts(view.shown_in);
    let items = found(view, own);
    let late = items.iter().position(|item| item.is_asleep);
    let open = own.knows.open.as_ref().and_then(|which| {
        let at = items.iter().position(|item| item.which == *which);
        Some((at, card(which, view, own)?))
    });
    let none = nothing_more(&items, view, own);
    let is_written = own.knows.open.as_ref().is_some_and(|which| is_written(which, own));
    let is_private = own.knows.open.as_ref().is_some_and(|which| holds_a_secret(which, view));
    let (whiches, tiles): (Vec<Which>, Vec<Tile>) = items.into_iter().map(|item| (item.which, item.tile)).unzip();
    Body::Cards(Cards {
        name: all.window.knows,
        tiles,
        late: late.map(|at| (at, all.window.not_used_lately)),
        press: Do::new(move |place: usize, own: &mut Own| {
            if let Some(which) = whiches.get(place) {
                own.knows.look_at(Some(which.clone()));
            }
        }),
        open,
        is_written,
        is_private,
        none,
    })
}

/// At the other end of the title, while none is open.
pub fn beside(view: &View, own: &Own) -> Vec<Control> {
    let texts = &texts(view.shown_in).window;
    if own.knows.open.is_some() {
        return vec![];
    }
    let typed = |text, own: &mut Own| own.knows.search = text;
    let find = search(&own.knows.search, texts.search, typed).named(texts.search_knows);
    let has_any = !view.known.book.cards.is_empty() || !view.settings.shortcuts.is_empty();
    let new = button(texts.new_card, |own| own.knows.look_at(Some(Which::New)));
    let find = (has_any || !own.knows.search.is_empty()).then_some(find);
    find.into_iter().chain(view.settings.memory.then_some(new)).collect()
}

/// From the one that is open to all of them.
pub fn back(view: &View, own: &Own) -> Option<Control> {
    let texts = &texts(view.shown_in).window;
    own.knows
        .open
        .is_some()
        .then(|| button(texts.back, |own| own.knows.look_at(None)))
}

/// What Esc does before it goes back: what they write on the one that is open goes, or what it asks, or what they look for.
pub fn leave(own: &Own) -> Option<Do<()>> {
    let knows = &own.knows;
    match &knows.open {
        Some(which) if is_written(which, own) || knows.wrong.is_some() => {
            let which = which.clone();
            Some(Do::new(move |(), own: &mut Own| leaves(&which, own)))
        }
        Some(_) if knows.asks => Some(Do::new(|(), own: &mut Own| own.knows.asks = false)),
        None if !knows.search.is_empty() => Some(Do::new(|(), own: &mut Own| own.knows.search.clear())),
        _ => None,
    }
}

/// What they wrote goes, and with it a new one of which there is nothing else.
fn leaves(which: &Which, own: &mut Own) {
    own.knows.drop_draft(which);
    if *which == Which::New {
        own.knows.look_at(None);
    }
}

fn is_written(which: &Which, own: &Own) -> bool {
    own.knows.draft(which).is_some_and(|draft| draft.kept.is_none())
}

/// A file of theirs can have one that Dardo itself keeps for nobody: that is for their eyes alone.
fn holds_a_secret(which: &Which, view: &View) -> bool {
    match Whole::of(which, view) {
        Some(Whole::Card(card)) => card.holds_a_secret(),
        Some(Whole::Sentences(lines)) => lines.iter().any(|line| is_never_kept(line)),
        _ => false,
    }
}

/// They ask for all of it, or for what it knows by this name. When nothing is called so, the page
/// says that.
pub fn show(name: Option<&str>, view: &View, own: &mut Own) {
    let which = name.and_then(|name| called(name, view));
    let is_missing = which.is_none();
    own.knows.look_at(which);
    own.knows.search = name.filter(|_| is_missing).unwrap_or_default().into();
}

/// A card goes by how its name sounds, too.
fn called(name: &str, view: &View) -> Option<Which> {
    let card = fits(&view.known.book, name)
        .first()
        .map(|card| Which::Card(card.name.clone()));
    let fold = |text: &str| lower_without_marks(text.trim());
    let is_it = |title: &str| fold(title) == fold(name);
    let texts = [ENGLISH, texts(view.shown_in)].map(|texts| &texts.window);
    let fixed = || match () {
        () if texts.iter().any(|texts| is_it(texts.about_me)) => Some(Which::Me),
        () if texts.iter().any(|texts| is_it(texts.my_words)) => Some(Which::Words),
        () => None,
    };
    let order = || view.settings.shortcuts.iter().find(|one| is_it(&one.says));
    card.or_else(fixed)
        .or_else(|| order().map(|one| Which::Shortcut(one.says.clone())))
}

/// Those with what they look for: the two that always are there, then by when they last had them in mind, and at the end the
/// ones that nobody has needed for long.
fn found(view: &View, own: &Own) -> Vec<Item> {
    let fold = |text: &str| lower_without_marks(text.trim());
    let looked_for = fold(&own.knows.search);
    let mut items = items(view);
    items.retain(|item| fold(&item.holds).contains(&looked_for));
    items.sort_by(|one, other| {
        let last = |item: &Item| item.at.unwrap_or(f64::INFINITY);
        one.is_asleep
            .cmp(&other.is_asleep)
            .then(last(other).total_cmp(&last(one)))
    });
    items
}

fn items(view: &View) -> Vec<Item> {
    let all = texts(view.shown_in);
    let texts = &all.window;
    let fixed = |which: Which, (sign, name): (Sign, &str), says: String, hint: &str| Item {
        which,
        holds: format!("{name} {says}"),
        tile: Tile {
            front: Front::Sign(sign),
            name: name.into(),
            under: Under::About(if says.is_empty() { hint.into() } else { says }),
        },
        at: None,
        is_asleep: false,
    };
    let sentences = view.known.book.sentences.iter().filter(|line| !is_never_kept(line));
    let sentences = sentences.map(String::as_str).collect::<Vec<_>>().join(". ");
    let me = fixed(Which::Me, (Sign::Me, texts.about_me), sentences, texts.like_about_me);
    let words = view.settings.words.join(", ");
    let words = fixed(Which::Words, (Sign::Size, texts.my_words), words, texts.like_my_words);
    let cards = view.known.book.cards.iter().map(|card| card_item(card, view));
    let shortcuts = view.settings.shortcuts.iter().map(|one| {
        let which = Which::Shortcut(one.says.clone());
        let Fields { name, text, .. } = Whole::Shortcut(one.clone()).fields(all);
        Item {
            which,
            holds: format!("{name} {text}"),
            tile: Tile {
                front: Front::Sign(Sign::Shortcuts),
                name,
                under: Under::About(text),
            },
            at: Some(said_at(&one.says, view).unwrap_or_default()),
            is_asleep: false,
        }
    });
    // Without a memory nothing goes in there.
    let has_me = view.settings.memory || !view.known.book.sentences.is_empty();
    let fixed = has_me.then_some(me).into_iter().chain([words]);
    fixed.chain(cards).chain(shortcuts).collect()
}

fn card_item(card: &Card, view: &View) -> Item {
    let opens = card.opens.clone().unwrap_or_default();
    let text = card
        .text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join(". ");
    let under = match (card.holds_a_secret(), text.is_empty()) {
        (true, _) => String::new(),
        (false, true) => opens.clone(),
        (false, false) => text,
    };
    let last = view.known.last.get(&card.name).map(|last| last.at() as f64);
    Item {
        which: Which::Card(card.name.clone()),
        holds: format!("{} {} {} {opens}", card.name, card.text, card.also.join(" ")),
        tile: Tile {
            front: front(&card.name, &opens),
            name: card.name.clone(),
            under: Under::About(under),
        },
        at: Some(last.unwrap_or_default()),
        is_asleep: view.known.asleep.contains(&card.name),
    }
}

/// What it opens says more than a letter. An app is a word like any other.
fn front(name: &str, opens: &str) -> Front {
    let is_folder = opens.starts_with(['/', '~']);
    let is_page = opens.contains("://") || !opens.contains(' ') && opens.contains('.') && !opens.ends_with(".app");
    match (is_folder, is_page) {
        (true, _) => Front::Sign(Sign::Folder),
        (false, true) => Front::Sign(Sign::Globe),
        (false, false) => {
            let first = name.chars().find(|letter| letter.is_alphanumeric());
            Front::Letter(first.map_or("?".into(), |letter| letter.to_uppercase().collect()))
        }
    }
}

/// When they last said this one, in the history that they still have.
fn said_at(says: &str, view: &View) -> Option<f64> {
    let shortcuts = &view.settings.shortcuts;
    let is_it = |said: &str| named(said, shortcuts).is_some_and(|one| one.says == says);
    view.orders
        .iter()
        .filter(|order| is_it(&order.said))
        .map(|order| order.at)
        .reduce(f64::max)
}

/// Where more of them would be: what to say to have one, or that there is none like that.
fn nothing_more(items: &[Item], view: &View, own: &Own) -> Option<[String; 2]> {
    let all = texts(view.shown_in);
    let texts = &all.window;
    let looked_for = own.knows.search.trim();
    if !looked_for.is_empty() {
        let what = all.writing.quoted(looked_for);
        return items.is_empty().then(|| [texts.knows_nothing(&what), String::new()]);
    }
    if !view.settings.memory {
        return Some([texts.memory_is_off.into(), String::new()]);
    }
    let has_more = items.iter().any(|item| item.at.is_some());
    (!has_more).then(|| [all.writing.quoted(texts.like_remember), texts.comes_here.into()])
}

/// The one that is open. `None`: there is none like that any more.
fn card(which: &Which, view: &View, own: &Own) -> Option<Page> {
    let all = texts(view.shown_in);
    let texts = &all.window;
    let draft = own.knows.draft(which);
    let there = Whole::of(which, view).or(draft.map(|draft| draft.was.clone()))?;
    let stands = there.fields(all);
    let fields = draft.map_or(&stands, |draft| &draft.fields).clone();
    let keeper = Keeper::new(which.clone(), there.clone(), stands.clone(), view);
    let write = |text: &str, hint: &str, looks: (Style, Lines), to: fn(&mut Fields) -> &mut String| {
        let (writer, entered) = (keeper.clone(), keeper.clone());
        let typed = move |text: String, own: &mut Own| writer.write(own, |fields| *to(fields) = text);
        writes(text, hint, looks, typed, move |own| entered.keep(own))
    };
    let one = (Style::Body, Lines::One);
    let mut rows = match which {
        Which::Me | Which::Words => {
            let (name, hint, lines) = match which {
                Which::Me => (texts.about_me, texts.like_about_me, Lines::Each),
                _ => (texts.my_words, texts.like_my_words, Lines::Several),
            };
            let text = write(&fields.text, hint, (Style::Body, lines), |fields| &mut fields.text);
            let name = Row {
                ground: Ground::Plate,
                ..head(name)
            };
            vec![name, bare(text.named(hint)).close()]
        }
        Which::Card(_) | Which::Shortcut(_) | Which::New => {
            let name = write(&fields.name, texts.card_name, (Style::Head, Lines::One), |fields| {
                &mut fields.name
            });
            let text = write(&fields.text, texts.card_text, (Style::Body, Lines::Several), |fields| {
                &mut fields.text
            });
            vec![
                bare(name.named(texts.card_name)),
                bare(text.named(texts.card_text)).close(),
            ]
        }
    };
    if let Whole::Card(_) | Whole::New = there {
        let also = write(&fields.also, texts.like_card_also, one, |fields| &mut fields.also);
        rows.push(part(texts.card_also, also));
        if there == Whole::New || !(stands.opens.is_empty() && fields.opens.is_empty()) {
            let opens = write(&fields.opens, texts.like_card_opens, one, |fields| &mut fields.opens);
            rows.push(part(texts.card_opens, opens));
        }
        if !(stands.until.is_empty() && fields.until.is_empty()) {
            let until = write(&fields.until, "", one, |fields| &mut fields.until);
            rows.push(part(texts.card_until, until));
        }
    }
    rows.extend(foot(keeper, &there, view, own).map(Row::at_the_foot));
    Some(Page(rows))
}

/// Under the card: what can be done with it, and what it asks.
fn foot(keeper: Keeper, there: &Whole, view: &View, own: &Own) -> Option<Row> {
    let all = texts(view.shown_in);
    let texts = &all.window;
    let which = keeper.which.clone();
    let leaves = move |own: &mut Own| leaves(&which, own);
    if let Some(wrong) = &own.knows.wrong {
        let why = label(what_is_wrong(wrong, own, all)).marked(Mark::Failed, all);
        return Some(why.with(button(texts.leave_card, leaves)));
    }
    if is_written(&keeper.which, own) {
        let keep = button(texts.keep_card, move |own| keeper.keep(own));
        return Some(bare(button(texts.cancel, leaves)).with(keep));
    }
    let name = match there {
        Whole::Card(card) => card.name.clone(),
        Whole::Shortcut(_) => keeper.fields.name.clone(),
        Whole::Sentences(_) | Whole::Words(_) | Whole::New => return None,
    };
    let asks = texts.deletes_card(&name);
    if own.knows.asks {
        let delete = button(texts.delete, move |own| keeper.delete(own)).named(&asks);
        let stays = button(texts.cancel, |own| own.knows.asks = false);
        return Some(line(asks).cut().with(stays).with(delete));
    }
    let delete = button(texts.delete, |own| own.knows.asks = true).named(&asks);
    let used = used(there, view, own).map_or(bare(delete.clone()), |used| label(used).with(delete));
    Some(used)
}

/// When they last named it in something that they wanted. `None`: nobody knows of any time.
fn used(there: &Whole, view: &View, own: &Own) -> Option<String> {
    let texts = &texts(view.shown_in).window;
    let (at, is_asleep) = match there {
        Whole::Card(card) => {
            let used = view.known.last.get(&card.name)?.used?;
            (used as f64, view.known.asleep.contains(&card.name))
        }
        Whole::Shortcut(one) => (said_at(&one.says, view)?, false),
        Whole::Sentences(_) | Whole::Words(_) | Whole::New => return None,
    };
    let clock = &own.clock;
    Some(match clock.day(at) {
        _ if is_asleep => texts.not_used_since(&clock.long_date(at)),
        Day::Today => clock.used_today(at),
        Day::Yesterday => texts.used_yesterday.into(),
        Day::Earlier => texts.used_on(&clock.long_date(at)),
    })
}

fn what_is_wrong(wrong: &Refused, own: &Own, all: &Texts) -> String {
    let texts = &all.window;
    match wrong {
        Refused::Order(says) => why_taken(says, all),
        Refused::Card(Wrong::Missing) => texts.card_lacks.into(),
        Refused::Card(Wrong::Secret) => texts.no_secrets.into(),
        Refused::Card(Wrong::Taken(name)) => texts.card_taken(name),
        Refused::Card(Wrong::Day) => {
            let year = own.clock.this_day().year + 1;
            let day = Date { year, month: 1, day: 2 };
            texts.card_day(&day.to_string())
        }
        Refused::Card(Wrong::TooLong) => texts.card_long.into(),
        Refused::Card(Wrong::TooMany) => texts.cards_full.into(),
    }
}
