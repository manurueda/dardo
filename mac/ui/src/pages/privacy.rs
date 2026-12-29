//! What it keeps on this Mac and for how long, and what goes out of it.

use dardo_app::{View, Wish};
use dardo_language::texts;
use dardo_language::window::Texts;

use super::{apart, sent, with_a_note};
use crate::own::Own;
use crate::page::{Control, Page, Row, Sign, button, label, line, sets, switch};
use crate::shown::Window;

/// Or in its place what went to those who make Dardo.
pub fn page(view: &View, own: &Own) -> Page {
    if own.sees_sent {
        return sent::page(view, own);
    }
    let all = texts(view.shown_in);
    let texts = &all.window;
    let keeps = switch(view.settings.record, sets(|settings, on| settings.record = on));
    let keeps = line(texts.keep).wrapped().signed(Sign::History).with(keeps);
    let read = button(texts.read, |own| own.open(Window::FirstSteps));
    let sent = line(texts.what_is_sent).signed(Sign::Shield);
    // Who that is changes with who thinks.
    let who = view
        .sharing
        .as_ref()
        .map(|sharing| sharing.in_short(&view.settings, all));
    let mut rows = vec![keeps.hinted(texts.pictures)];
    rows.extend(recordings(view, texts));
    rows.extend(with_a_note(sent.with(read.named(texts.read_what_is_sent)), who));
    rows.extend(usage(view, texts));
    Page(rows)
}

/// The way back from what was sent, at the other end of its title.
pub fn beside(view: &View, own: &Own) -> Option<Control> {
    let back = || button(texts(view.shown_in).window.back, |own| own.sees_sent = false);
    own.sees_sent.then(back)
}

/// Whether those who make Dardo may know how it is used, and what they were told so far. Where
/// nobody can tell them, there is nothing to say of that.
fn usage(view: &View, texts: &Texts) -> Vec<Row> {
    let tells = view.usage.map(|is_on| {
        let tells = switch(is_on, |on, own: &mut Own| own.wish(Wish::Usage(on)));
        line(texts.usage).signed(Sign::Chart).with(tells)
    });
    let sent = (tells.is_some() || !view.sent.is_empty()).then(|| {
        let see = button(texts.see, |own| own.sees_sent = true).named(texts.see_what_was_sent);
        line(texts.was_sent).signed(Sign::List).with(see)
    });
    apart(tells.into_iter().chain(sent).collect())
}

/// What there is of them is said as long as there is any, also when the switch
/// is off.
fn recordings(view: &View, texts: &Texts) -> Vec<Row> {
    let settings = &view.settings;
    let records = switch(settings.records_voice, sets(|settings, on| settings.records_voice = on));
    let records = line(texts.record).signed(Sign::Record).with(records);
    if view.recorded.is_zero() {
        return vec![records];
    }
    let much = texts.recorded(view.recorded.as_secs() / 60);
    let delete = button(texts.delete, |own| own.wish(Wish::DeleteRecordings)).named(texts.delete_recorded);
    vec![records, label(much).close().under().with(delete)]
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use dardo_app::Settings;
    use dardo_app::usage::{Sent, example};

    use super::*;
    use crate::own::Todo;
    use crate::page::Gap;
    use crate::testing::samples::{ready, with_usage};

    const KEEP: &str = "Keep what I ask, what came of it and small pictures, for 14 days";
    const RECORD: &str = "Record my voice, for 7 days";
    const WHO: &str = "Dardo sends the words it hears and pictures of your screen to Anthropic.";

    fn shown() -> Page {
        page(&ready(), &Own::default())
    }

    #[test]
    fn nothing_is_kept_until_they_want_it() {
        let (page, usual, mut own) = (shown(), Settings::default(), Own::default());
        assert_eq!(page.words(), [KEEP, RECORD, "What is sent", WHO]);
        assert!(!page.is_on(KEEP) && !page.is_on(RECORD));
        page.turn(KEEP, true, &mut own);
        page.turn(RECORD, true, &mut own);
        let expected = Settings {
            record: true,
            records_voice: true,
            ..usual.clone()
        };
        assert_eq!(own.changed(&usual), expected);
    }

    #[test]
    fn what_is_recorded_can_be_deleted_also_when_the_switch_is_off() {
        for (seconds, says) in [
            (4, "Less than a minute recorded"),
            (60, "1 minute recorded"),
            (14 * 60 + 59, "14 minutes recorded"),
        ] {
            let view = View {
                recorded: Duration::from_secs(seconds),
                ..ready()
            };
            let (page, mut own) = (page(&view, &Own::default()), Own::default());
            assert!(page.words().contains(&says), "{:?}", page.words());
            page.press("Delete what is recorded", &mut own);
            assert!(matches!(own.wishes()[..], [Wish::DeleteRecordings]));
        }
    }

    const USAGE: &str = "Send anonymous usage data";
    const WAS_SENT: &str = "The data that was sent";

    #[test]
    fn whether_it_may_tell_how_it_is_used_is_a_switch() {
        for is_on in [false, true] {
            let (page, mut own) = (page(&with_usage(is_on), &Own::default()), Own::default());
            assert_eq!(page.words(), [KEEP, RECORD, "What is sent", WHO, USAGE, WAS_SENT]);
            assert_eq!(page.0[4].gap, Gap::Wide, "on a plate of its own");
            assert_eq!(page.is_on(USAGE), is_on);
            page.turn(USAGE, !is_on, &mut own);
            assert!(matches!(own.wishes()[..], [Wish::Usage(on)] if on != is_on));
        }
    }

    #[test]
    fn where_nobody_can_be_told_they_still_read_what_went_before() {
        let arrived = Some(true);
        let sent = vec![Sent { arrived, ..example() }].into();
        let view = View { sent, ..ready() };
        let page = page(&view, &Own::default());
        assert_eq!(page.words(), [KEEP, RECORD, "What is sent", WHO, WAS_SENT]);
        assert_eq!(page.0[4].gap, Gap::Wide);
    }

    #[test]
    fn what_was_sent_is_in_its_place_until_they_go_back() {
        let (view, mut own) = (with_usage(true), Own::default());
        assert!(beside(&view, &own).is_none());
        page(&view, &own).press("See the data that was sent", &mut own);
        assert!(own.sees_sent && !page(&view, &own).words().contains(&KEEP));
        let head = Page::from([line("").with(beside(&view, &own).unwrap())]);
        head.press("Back", &mut own);
        assert_eq!(page(&view, &own).words()[0], KEEP);
        own.sees_sent = true;
        own.open(Window::Privacy);
        assert!(!own.sees_sent, "they open the settings");
    }

    #[test]
    fn what_is_sent_can_be_read_again() {
        let mut own = Own::default();
        shown().press("Read what is sent", &mut own);
        assert!(matches!(own.todo[..], [Todo::Open(Window::FirstSteps)]));
    }
}
