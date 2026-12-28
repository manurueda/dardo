//! A text for a page. Each has editors of its own, and two of them lose a line when the break is inside of a piece of the
//! text. Behind the windows it is more than that: there macOS does not write for a page, which then takes one letter from
//! an event and drops whatever holds more.

use std::borrow::Cow;

use dardo_lines::keys::has_line_break;
use dardo_protocol::NotDone;
use dardo_system::{Handle, Process};

use super::Runner;
use crate::boxes::{breaks_in, takes_letters};
use crate::brake::Ticket;
use crate::chords;
use crate::echo::app_of;
use crate::field::{comes, is_in_page, selected, stays_before};
use crate::order::{Action, Done, Refusal};
use crate::plan::{Break, Event, Input, Route, To, typed};

const NO_FIELD: &str = "no field has the keys there, so nothing was typed; click into the field first";

impl Runner {
    /// Behind the windows. `None`: no page has the keys of that app.
    pub(super) fn type_in_page(&mut self, text: &str, app: Process, ticket: &Ticket) -> Result<Option<Done>, Refusal> {
        let root = self.desk.elements(app.pid);
        let clicked = self.field.clone().filter(|field| field.pid() == app.pid);
        // An app that does not say what has its keys leaves them to that.
        let with_keys = || root.focused().or_else(|| clicked.clone());
        if !with_keys()
            .into_iter()
            .chain(clicked.clone())
            .any(|element| is_in_page(&element))
        {
            return Ok(None);
        }
        let mut there = None;
        // It gets them a moment after the click.
        comes(ticket, || {
            there = with_keys().and_then(|element| Some((element.facts()?, element)));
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
        // In a field of another kind it goes along with the letters.
        let may_stay = breaks == Break::WithShift && facts.hides().is_none();
        let caret = may_stay.then(|| selected(&field)).flatten();
        let (first, rest) = text.split_at(text.chars().next().map_or(0, char::len_utf8));
        let (Some((start, _)), false) = (caret, rest.is_empty()) else {
            return self.send(&all, route, None, ticket).map(Some);
        };
        let (first, rest) = (letters(first), letters(rest));
        let had = field.value();
        let done = self.send(&first, route, None, ticket)?;
        let rest = match stays_before(&field, had.as_deref(), start, ticket) {
            false => rest,
            // So the whole text goes there, and then the letter behind it.
            true => [all, self.plan(&Action::Press(vec!["forwarddelete"]))].concat(),
        };
        self.send(&rest, route, None, ticket)?;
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
        let root = self.desk.elements(app);
        let mut there = None;
        // As above.
        comes(ticket, || {
            there = root.focused().and_then(|element| Some((element.facts()?, element)));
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
}
