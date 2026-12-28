//! A text for a page. Each has editors of its own, and some of them mix up two lines when the break is inside of a piece
//! of the text. Behind the windows there is more: a page of Chrome takes one letter from an event there, and drops
//! whatever holds more.

use std::borrow::Cow;

use dardo_lines::keys::has_line_break;
use dardo_protocol::NotDone;
use dardo_system::{Handle, Process};

use super::Runner;
use crate::boxes::{breaks_in, is_of_chrome, takes_letters};
use crate::brake::Ticket;
use crate::chords;
use crate::echo::app_of;
use crate::field::{comes, is_in_page, selected, stays_before, wait_for};
use crate::order::{Action, Done, Refusal};
use crate::plan::{Break, Event, Input, Route, To, typed};

const NO_FIELD: &str = "no field has the keys there, so nothing was typed; click into the field first";

impl Runner {
    /// Behind the windows, into a page of Chrome or of an app that is made with it. `None`: that app has no such page.
    pub(super) fn type_by_letter(
        &mut self,
        text: &str,
        app: Process,
        ticket: &Ticket,
    ) -> Result<Option<Done>, Refusal> {
        let clicked = self.clicked_in(app.pid);
        let mut known = self.with_keys(app.pid).into_iter().chain(clicked.clone());
        if !known.any(|element| is_of_chrome(&element) && is_in_page(&element)) {
            return Ok(None);
        }
        let mut there = None;
        // What was clicked has the keys a moment later.
        comes(ticket, || {
            there = self
                .with_keys(app.pid)
                .and_then(|element| Some((element.facts()?, element)));
            there.take_if(|(facts, element)| !takes_letters(element, facts));
            let is_it = |element: &Handle| clicked.as_ref().is_none_or(|clicked| clicked.is(&**element));
            there.as_ref().is_some_and(|(_, element)| is_it(element))
        });
        let Some((facts, field)) = there else {
            let refused = Refusal::saying(NotDone::NotInBackground, NO_FIELD);
            return Err(refused.unless_stopped(ticket));
        };
        let breaks = breaks_in(&field, &facts);
        let letters = |text: &str| typed(text, breaks, true, &self.held);
        let all = letters(text);
        chords::check(&all, &self.held, true)?;
        let route = Route::all(To::Process(app.pid));
        let is_read = facts.hides().is_none();
        let Some(had) = is_read.then(|| field.value()).flatten() else {
            return self.send(&all, route, None, ticket).map(Some);
        };
        let over = field.text("AXSelectedText").unwrap_or_default();
        // In a field of another kind it goes along with the letters.
        let caret = (breaks == Break::WithShift).then(|| selected(&field)).flatten();
        let first = text.chars().next().map_or(0, char::len_utf8);
        let done = match caret {
            Some((start, _)) if first < text.len() => {
                let (first, rest) = (letters(&text[..first]), letters(&text[first..]));
                let done = self.send(&first, route, None, ticket)?;
                let rest = match stays_before(&field, &had, start, ticket) {
                    false => rest,
                    // So the whole text goes there, and then the letter behind it.
                    true => [all, self.plan(&Action::Press(vec!["forwarddelete"]))].concat(),
                };
                self.send(&rest, route, None, ticket)?;
                done
            }
            _ => self.send(&all, route, None, ticket)?,
        };
        wait_for(&field, &had, &over, text, ticket);
        Ok(Some(done))
    }

    /// The same events, or those of a text with its lines apart when a box of a page has the keys.
    pub(super) fn lines_apart<'a>(&self, events: &'a [Event], keys: To, ticket: &Ticket) -> Cow<'a, [Event]> {
        let of_text = |event: &'a Event| match &event.input {
            Input::Text(text) => Some(&**text),
            _ => None,
        };
        let text: Option<String> = events.iter().map(of_text).collect();
        let Some(text) = text.filter(|text| has_line_break(text)) else {
            return events.into();
        };
        let Some(app) = app_of(&*self.desk, keys) else {
            return events.into();
        };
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
            Some((facts, field)) if is_in_page(&field) && breaks_in(&field, &facts) == Break::WithShift => {
                typed(&text, Break::WithShift, false, &self.held).into()
            }
            _ => events.into(),
        }
    }

    /// Of an app that does not say it, as Safari behind the windows, what was clicked last.
    fn with_keys(&self, app: i32) -> Option<Handle> {
        let focused = self.desk.elements(app).focused();
        focused.or_else(|| self.clicked_in(app))
    }

    fn clicked_in(&self, app: i32) -> Option<Handle> {
        self.field.clone().filter(|field| field.pid() == app)
    }
}
