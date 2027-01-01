//! A text for what has the keys. Each page has editors of its own, and some of them mix up two
//! lines when the break is inside of a piece of the text. Behind the windows there is more: a page
//! of Chrome takes one letter from an event there, and drops whatever holds more. So does what
//! takes no text anywhere, such as a calculator.

use std::borrow::Cow;

use dardo_lines::keys::{Key, has_line_break};
use dardo_protocol::NotDone;
use dardo_system::{Handle, Process};
use dardo_text::unicode::is_from_right;

use super::Runner;
use super::act::NOT_SHOWN;
use crate::boxes::{box_of, breaks_in, is_draft, is_of_chrome, reads_keys, takes_letters};
use crate::brake::Ticket;
use crate::chords;
use crate::echo::{self, app_of};
use crate::field::{Shown, comes, has_chosen, is_in_page, selected, shown, stays_before, tells, wait_for};
use crate::order::{Action, Done, Refusal};
use crate::plan::{Break, Event, Held, Input, Route, To, key_by_key, plan, typed};
use crate::view::DEEP;

const FINDER: &str = "com.apple.finder";
/// So often as long a field gets to take the keys, one that a shortcut has just opened.
pub(super) const OPENS: usize = 3;

const NO_FIELD: &str = "no field of that page has the keys, so nothing was typed; click into one first";
const OTHER_FIELD: &str = "something else in that page has the keys, so nothing was typed; click into this field first";
const MIXED_UP: &str = "the field has mixed up this text";
const LOST_CARET: &str = "this editor does not know behind the windows where its caret is, so nothing was done; it takes \
    a text there only while it is empty";
const MAY_SEND: &str = "a new line may send or run what is typed there, so nothing was typed; type each line by itself, and \
                        press what begins the next one";

impl Runner {
    /// Behind the windows, into a page of Chrome or of an app that is made with it. `None`: that app has no such page.
    pub(super) fn type_by_letter(
        &mut self,
        text: &str,
        app: Process,
        ticket: &Ticket,
    ) -> Result<Option<Done>, Refusal> {
        let text = &*text.replace("\r\n", "\n");
        let clicked = self.clicked_in(app.pid);
        let with_keys = self.with_keys(app.pid);
        // While nothing has them, Chrome names all that is in its window.
        let is_nothing = |all: &Handle| is_of_chrome(all) && all.facts().is_some_and(|facts| !facts.takes_text());
        let is_nowhere = with_keys.as_ref().is_some_and(is_nothing);
        let mut known = with_keys.into_iter().chain(clicked.clone());
        let is_of_it = known.any(|element| is_of_chrome(&element) && is_in_page(&element));
        if !is_of_it && !is_nowhere && !self.desk.elements(app.pid).is_electron() {
            return Ok(None);
        }
        let is_it = |element: &Handle| clicked.as_ref().is_none_or(|clicked| clicked.is(&**element));
        let mut there = None;
        for _ in 0..OPENS {
            // What was clicked has the keys a moment later.
            let has_them = || {
                there = self
                    .with_keys(app.pid)
                    .and_then(|element| Some((element.facts()?, element)));
                there.take_if(|(facts, element)| !takes_letters(element, facts));
                there.as_ref().is_some_and(|(_, element)| is_it(element))
            };
            if comes(ticket, has_them) || there.is_some() {
                break;
            }
        }
        let Some((facts, field)) = there else {
            let refused = Refusal::saying(NotDone::NotInBackground, NO_FIELD);
            return Err(refused.unless_stopped(ticket));
        };
        let breaks = match breaks_in(&field, &facts) {
            Some(breaks) => breaks,
            None if has_line_break(text) => return Err(Refusal::saying(NotDone::NotInBackground, MAY_SEND)),
            None => Break::Return,
        };
        let letters = |text: &str| typed(text, breaks, true, &self.held);
        let all = letters(text);
        chords::check(&all, &self.held, true)?;
        let route = Route::all(To::Process(app.pid));
        let is_read = facts.hides().is_none();
        let Some(had) = is_read.then(|| field.value()).flatten() else {
            return self.send(&all, route, None, ticket).map(Some);
        };
        let over = field.text("AXSelectedText").unwrap_or_default();
        let is_blank = |text: &str| echo::letters(text).next().is_none();
        let is_empty = is_blank(&had) && had.matches('\n').count() < 2;
        let is_deaf = self.is_deaf(&field, app);
        let goes_on = self.begun.take().is_some_and(|begun| begun.is(&*field)) && is_blank(&over);
        if is_deaf && !is_empty && !goes_on {
            return Err(Refusal::saying(NotDone::NotInBackground, LOST_CARET));
        }
        // In a field of another kind it goes along with the letters.
        let caret = (breaks == Break::WithShift).then(|| selected(&field)).flatten();
        let is_letter = |event: &Event| matches!(event.input, Input::Letter(_));
        let first = all.iter().take_while(|event| !is_letter(event)).count().max(1);
        // Half of a sign is a letter, too, but the field tells nothing of it. So the arrow goes out unseen, and only
        // where the caret is known to stay. In a box that holds something it would go over the next letter.
        let is_half = text.starts_with(|sign: char| sign.len_utf16() > 1);
        let knows = !is_half || is_deaf && is_empty;
        // A suggestion that the page marks is no field, and the letters go to the box all the same.
        let has_keys = |runner: &Runner| {
            let is_field = |keys: Handle| keys.facts().is_some_and(|facts| takes_letters(&keys, &facts));
            !runner.with_keys(app.pid).is_some_and(is_field) || runner.is_with(&field, app.pid)
        };
        let mut stays = false;
        let done = match caret {
            Some((start, _)) if knows && first < all.len() => {
                let (first, rest) = all.split_at(first);
                self.send(first, route, None, ticket)?;
                stays = is_half || stays_before(&field, &had, start, || has_keys(self), ticket);
                if stays {
                    let over = match text.starts_with(is_from_right) {
                        true => "left",
                        false => "right",
                    };
                    // With a key that is held it would select the letter.
                    let over = plan(&Action::Press(vec![over]), &Held::default(), self.pointer());
                    self.send(&over, route, None, ticket)?;
                }
                self.send(rest, route, None, ticket)?
            }
            _ => self.send(&all, route, None, ticket)?,
        };
        let not_seen = |what| {
            let refused = Refusal::saying(NotDone::NotSeen, what);
            Err(refused.unless_stopped(ticket).since(done.at))
        };
        // Letters and digits say nothing of the sign of a tag that went elsewhere.
        let wanted: String = echo::letters(&had).chain(echo::letters(text)).collect();
        let in_draft = |holds: &str| match wanted.strip_prefix(&*echo::letters(holds).collect::<String>()) {
            Some("") => Shown::All,
            Some(left) => Shown::Part(left.len()),
            None => Shown::Other,
        };
        let now = |holds: &str| match facts.is_list() {
            true if has_chosen(text, holds) => Shown::All,
            true => Shown::Other,
            false => match shown(&had, &over, text, holds) {
                Shown::All if is_deaf || self.is_deaf(&field, app) => in_draft(holds),
                there => there,
            },
        };
        let shows_all = breaks != Break::Return;
        let shown = wait_for(&field, &had, now, shows_all, || has_keys(self), done.at, ticket);
        // They can have gone to another window since it was begun.
        let is_deaf = is_deaf || self.is_deaf(&field, app);
        if is_deaf && matches!(shown, Some((_, Shown::All))) {
            self.begun = Some(field.clone());
        }
        match shown {
            // An editor like that can lose its caret again.
            Some((_, there)) if (stays || is_deaf) && there != Shown::All => not_seen(MIXED_UP),
            Some((at, _)) => Ok(Some(Done { at, ..done })),
            // An editor of code draws its text elsewhere, and a page can take the keys to another field.
            None if breaks == Break::Return || !has_keys(self) => Ok(Some(done)),
            None => not_seen(NOT_SHOWN),
        }
    }

    /// Of keys behind the windows: whether they would delete something else than what the page shows.
    pub(super) fn check_delete(&self, keys: &[Key], app: Process) -> Result<(), Refusal> {
        let is_delete = keys.iter().any(|key| matches!(*key, "delete" | "forwarddelete"));
        match is_delete && self.with_keys(app.pid).is_some_and(|field| self.is_deaf(&field, app)) {
            true => Err(Refusal::saying(NotDone::NotInBackground, LOST_CARET)),
            false => Ok(()),
        }
    }

    /// Whether that is Draft in a page that has not the user's keys: only with them it hears of its caret in every browser.
    fn is_deaf(&self, field: &Handle, app: Process) -> bool {
        is_draft(field) && app_of(&*self.desk, To::System) != Some(app.pid)
    }

    /// Of a field that a line names: a page of Chrome can keep the keys where they were.
    pub(super) fn gets_letters(&self, field: &Handle, app: Process, ticket: &Ticket) -> Result<(), Refusal> {
        if !is_of_chrome(field) || tells(field, ticket, || self.is_with(field, app.pid)) {
            return Ok(());
        }
        Err(Refusal::saying(NotDone::NotInBackground, OTHER_FIELD).unless_stopped(ticket))
    }

    /// Whether the keys are with it, with what it is in, or with a part of it.
    pub(super) fn is_with(&self, field: &Handle, app: i32) -> bool {
        let is_in = |inner: &Handle, outer: &Handle| {
            let mut around = inner.clone().outwards().take(DEEP);
            around.any(|(around, _)| around.is(&**outer))
        };
        self.with_keys(app)
            .is_some_and(|keys| is_in(&keys, field) || is_in(field, &keys))
    }

    /// The same events, or those of a text as what has the keys takes it: with its lines apart in a
    /// box of a page, and key by key where no text goes in.
    pub(super) fn as_taken<'a>(&self, events: &'a [Event], keys: To, ticket: &Ticket) -> Cow<'a, [Event]> {
        let of_text = |event: &'a Event| match &event.input {
            Input::Text(text) => Some(&**text),
            _ => None,
        };
        let text: Option<String> = events.iter().map(of_text).collect();
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            return events.into();
        };
        let Some(app) = app_of(&*self.desk, keys) else {
            return events.into();
        };
        if !has_line_break(&text) {
            return match self.is_read_by_key(&text, app) {
                true => key_by_key(&text, &self.held).into(),
                false => events.into(),
            };
        }
        let mut there = None;
        // As above.
        comes(ticket, || {
            there = self
                .with_keys(app)
                .and_then(|element| Some((element.facts()?, element)));
            there.take_if(|(facts, _)| !facts.takes_text());
            there.is_some()
        });
        match there {
            Some((facts, field)) if is_in_page(&field) && breaks_in(&field, &facts) == Some(Break::WithShift) => {
                typed(&text, Break::WithShift, false, &self.held).into()
            }
            _ => events.into(),
        }
    }

    /// Whether what has the keys of this app looks at each of them, and no text goes in there.
    fn is_read_by_key(&self, text: &str, app: i32) -> bool {
        let takes_text = |field: Handle| field.facts().is_some_and(|facts| facts.takes_text());
        // It was given the keys, whatever its app says.
        if self.clicked_in(app).is_some_and(takes_text) {
            return false;
        }
        let clicked = || self.desk.elements(app).at(self.clicked?);
        let missed = || clicked().is_some_and(takes_text);
        // The Finder goes to the file of that name. A `/` or a `~` asks there for a folder.
        let is_name = || {
            let bundle = self.desk.running(app).and_then(|app| app.bundle);
            bundle.as_deref() == Some(FINDER) && !text.contains(['/', '~'])
        };
        self.with_keys(app)
            .is_some_and(|element| reads_keys(&element, text, is_name, missed))
    }

    /// Of an app that does not say it, as Safari behind the windows, what was clicked last.
    pub(super) fn with_keys(&self, app: i32) -> Option<Handle> {
        let focused = self.desk.elements(app).focused();
        let focused = focused.map(|focused| box_of(&focused).unwrap_or(focused));
        focused.or_else(|| self.clicked_in(app))
    }

    fn clicked_in(&self, app: i32) -> Option<Handle> {
        self.field.clone().filter(|field| field.pid() == app)
    }
}
