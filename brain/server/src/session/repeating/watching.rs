//! One that waits until something is over: which of all that is at work on the computer they mean, and what they hear of its
//! end. The app follows it and says what happens there, so nobody looks before there is something to see.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::time::Duration;

use dardo_data::Moment;
use dardo_ends::named::{Known, known};
use dardo_ends::pick::{Meant, Said, can_be_in, meant};
use dardo_language::Texts;
use dardo_lines::repeating::Every;
use dardo_protocol::ends::{AtWork, RepeatSign, Sign, WorkKind, Works};
use dardo_repeat::{On, Repeat, Wish};
use dardo_text::text::on_one_line;
use tokio::time::Instant;

use super::{NOT_OURS, now, sends};
use crate::session::workplace::Workplace;

/// So many of them are easy to read. They can also say a name that is not there.
const SHOWN: usize = 5;
/// Of a name, in letters: the title of a tab can be a whole sentence.
const LONG: usize = 40;
/// So long a number of theirs is one of that list.
const COUNTS: Duration = Duration::from_secs(300);
/// For the model.
const NEVER_ENDS: &str = "that never ends by itself, as a server. They have read that, and are asked what to wait for: \
                          reply SILENT. Once they say it, write every … look … until … for it";
const GONE: &str = "that one is at work no more: it has ended since they were asked. Tell them so";
/// The Mac says nothing of it, so somebody has to see it. A wait for what is not there would never end.
const WHEN_SEEN: &str = "when you see it at work on the screen, write every 600 look … until … for it, never more \
                         often: each look costs them some of their plan. When you do not, tell them so, and begin nothing";

/// A busy app has not said all in time. That is no "nothing is at work".
const UNKNOWN: &str = "nothing goes on: an app did not say in time what is at work in it, so nobody knows \
                       whether it is. They have read that, and that they can ask again: reply SILENT";
/// The same of this whole computer, and nobody has told them.
const NOT_SAID: &str = "nothing goes on: this computer did not say in time what is at work, so nobody knows \
                        whether it is. Tell them so, and that they can ask again in a moment";
/// What they read when they were asked which one, as the app finds each, in the order of the numbers.
#[derive(Default)]
pub struct Which(RefCell<Option<(Instant, Vec<String>)>>);

impl Which {
    /// The one of that number. `None`: it is no number of such a list.
    fn thing(&self, said: &str) -> Option<String> {
        let shown = self.0.borrow();
        let (_, things) = shown.as_ref().filter(|(at, _)| at.elapsed() < COUNTS)?;
        let number: usize = said.trim().parse().ok()?;
        things.get(number.checked_sub(1)?).cloned()
    }
}

/// What a line asks for, with the thing that it waits for, and what the model hears of that after "r_1 goes on by itself
/// from now on". It hears no name: they read these themselves.
pub async fn wish(place: &Workplace, mut every: Every) -> Result<(Wish, String), String> {
    let words = every.of.as_deref().unwrap_or_default();
    let Works { all, silent } = match place.terms.can("ends") {
        true => place.client.at_work(words).await.ok_or(NOT_SAID)?,
        false => Works::default(),
    };
    let said = Said {
        kind: every.work,
        name: every.of.as_deref(),
        app: every.app.as_deref(),
    };
    let mean = match place.which.thing(words) {
        Some(thing) => all.iter().find(|one| one.thing == thing).ok_or_else(|| GONE.into()),
        None => match meant(&all, said) {
            Meant::One(one) => Ok(one),
            Meant::Several(some) => return Err(asks(place, &some)),
            Meant::None => Err(nothing(&all)),
        },
    };
    let one = match (mean, can_be_in(&silent, said)) {
        (Err(_), Some(app)) => return Err(unknown(place, app)),
        // They gave it no name, and in the same app there can be another.
        (Ok(one), Some(app)) if said.name.is_none() && one.app.as_deref() == Some(app) => {
            return Err(unknown(place, app));
        }
        (mean, _) => mean?,
    };
    let name = short(place.texts(), one);
    if one.endless {
        place.client.says(place.texts().repeats.endless(&name));
        return Err(NEVER_ENDS.into());
    }
    // Its own name, and not "the terminal".
    every.app = one.app.clone().or(every.app);
    let (what, is) = they_read(place.texts(), one, &all, &name);
    every.is = Some(is);
    let mut wish = Wish::of(every, Moment::next);
    wish.what = what;
    wish.on = Some(On {
        thing: one.thing.clone(),
        name,
    });
    Ok((wish, format!(": it waits for {}", described(one))))
}

/// What they read while it waits, and what is so once it went well. The second one a model gets, too, so it has no name
/// in it. The first one has, when nobody can call it otherwise or there are more of the kind.
fn they_read(texts: &Texts, one: &AtWork, all: &[AtWork], name: &str) -> (String, String) {
    let says = &texts.repeats;
    let sort = |one: &AtWork| (one.kind == WorkKind::Download, known(&one.name));
    let is_only = all.iter().filter(|other| sort(other) == sort(one)).count() == 1;
    match sort(one) {
        (true, _) if is_only => (says.waits_download.into(), says.over_download.into()),
        // They have just said which, and at its end it has a name.
        (true, _) if one.name.is_empty() => (says.waits_download.into(), says.is_over.into()),
        (_, Some(Known::Tests)) if is_only => (says.waits_tests.into(), says.over_tests.into()),
        (_, Some(Known::Agent(agent))) if is_only => (says.waits(agent), says.over(agent)),
        _ => (says.waits(name), says.is_over.into()),
    }
}

/// The same, with what is done then, as the app shows it in its list.
pub fn shown(texts: &Texts, wish: &Wish) -> Option<String> {
    let then = wish.then.as_ref().filter(|_| wish.on.is_some())?;
    Some(texts.repeats.and_then(then, &wish.what))
}

/// They read which app does not say what is at work. The answer is for the model.
fn unknown(place: &Workplace, app: &str) -> String {
    place.client.says(place.texts().repeats.unknown(app));
    UNKNOWN.into()
}

/// For the model, when nothing at work is what the line says.
fn nothing(all: &[AtWork]) -> String {
    let others: BTreeSet<String> = all.iter().filter(|one| !one.endless).map(described).collect();
    let others: Vec<String> = others.into_iter().collect();
    match &*others.join(" or ") {
        "" => format!("nothing goes on: this computer knows of nothing at work. Only {WHEN_SEEN}"),
        others => format!(
            "nothing goes on yet: at work is only {others}. If they mean that, say so in the line: watch download, watch \
             command or in \"APP\". If not, only {WHEN_SEEN}"
        ),
    }
}

/// "a download in Safari": so the model can see that it is another thing than they mean.
fn described(one: &AtWork) -> String {
    let what = match one.kind {
        WorkKind::Download => "a download",
        WorkKind::Command => "a command",
        WorkKind::Other => "something",
    };
    match &one.app {
        Some(app) => format!("{what} in {app}"),
        None => what.into(),
    }
}

/// They read which ones there are, and say it. The answer is for the model.
fn asks(place: &Workplace, some: &[&AtWork]) -> String {
    let shown = &some[..some.len().min(SHOWN)];
    let lines = (1..)
        .zip(shown)
        .map(|(n, one): (usize, _)| format!("{n}. {}", short(place.texts(), one)));
    let lines: Vec<String> = [place.texts().repeats.which.to_owned()]
        .into_iter()
        .chain(lines)
        .collect();
    place.client.says(lines.join("\n"));
    let things = shown.iter().map(|one| one.thing.clone()).collect();
    place.which.0.replace(Some((Instant::now(), things)));
    format!(
        "nothing goes on yet: it can be any of {}, and they read a list of {} with numbers and are asked which one: reply \
         SILENT. Once they say it, write the line again with that number or name: of \"2\"",
        some.len(),
        shown.len()
    )
}

/// Its name. What has none yet comes into an app, and so much of it is there:
/// "Google Chrome (45 MB)".
fn short(texts: &Texts, one: &AtWork) -> String {
    let size = one.size.map(|size| size_of(texts, size));
    let line = match (&one.app, size) {
        _ if !one.name.is_empty() => one.name.clone(),
        (Some(app), Some(size)) => format!("{app} ({size})"),
        (app, size) => app.clone().or(size).unwrap_or_default(),
    };
    on_one_line(&line, LONG)
}

/// "45 MB", "1.2 GB".
fn size_of(texts: &Texts, bytes: u64) -> String {
    let millions = bytes as f64 / 1e6;
    match millions < 999.5 {
        true => format!("{} MB", texts.writing.number(millions.max(1.0), 0)),
        false => format!("{} GB", texts.writing.number(millions / 1e3, 1)),
    }
}

/// What the app says of the thing that one of them waits for.
pub fn hears(place: &Workplace, sign: &RepeatSign) -> Result<(), String> {
    if !place.terms.ours {
        return Err(NOT_OURS.into());
    }
    let sign = &RepeatSign {
        name: sign.name.as_deref().map(|name| on_one_line(name, LONG)),
        ..sign.clone()
    };
    let told = place.services.repeats().change(|all| all.hears(sign, now()));
    if let Some(one) = told {
        let (says, app) = (&place.texts().repeats, one.wish.app.as_deref());
        let stuck = match sign.sign {
            Sign::Silent => says.silent(app.unwrap_or(name(&one))),
            _ => says.still(name(&one)),
        };
        sends(place, &one, &stuck, false, true);
    }
    Ok(())
}

fn name(one: &Repeat) -> &str {
    one.wish.on.as_ref().map_or(&one.wish.what, |on| &on.name)
}

/// What they read once it is so: "Ada has written", "The download is done". What nobody calls otherwise has its name there.
pub fn is_so(texts: &Texts, wish: &Wish) -> String {
    let says = &texts.repeats;
    match (&wish.is, &wish.on) {
        (Some(is), Some(on)) if *is == says.is_over => says.ended(&on.name),
        (Some(is), _) => is.clone(),
        (None, _) => says.is_over.into(),
    }
}

/// What they read of its end, as far as the app can say how it went, and whether that is not what they wait for. `None`: it
/// has said nothing.
pub fn ending(texts: &Texts, one: &Repeat) -> Option<(String, bool)> {
    let (says, name) = (&texts.repeats, name(one));
    Some(match one.said()?.sign {
        Sign::Badly => (says.failed(name), true),
        Sign::Stopped => (says.cut_short(name), true),
        Sign::Rests => (says.rests(name), false),
        Sign::Well => (is_so(texts, &one.wish), false),
        Sign::Over | Sign::Moves | Sign::Still | Sign::Silent | Sign::Lost => (says.ended(name), false),
    })
}

#[cfg(test)]
mod tests;
