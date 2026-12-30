//! What it keeps on this Mac and for how long, what goes out of it, and who may see or ask it.

use dardo_app::{Settings, View, Wish};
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
    let mut others = vec![in_screenshots(&view.settings, texts)];
    others.extend(programs(view, texts));
    rows.extend(apart(others));
    Page(rows)
}

/// From what was sent to the settings.
pub fn back(view: &View, own: &Own) -> Option<Control> {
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

/// What the model sees of it does not change with this.
fn in_screenshots(settings: &Settings, texts: &Texts) -> Row {
    let is_there = switch(
        settings.in_screenshots,
        sets(|settings, on| settings.in_screenshots = on),
    );
    line(texts.in_screenshots).signed(Sign::Screen).with(is_there)
}

/// Claude Code is one of them, and hears of Dardo here.
fn programs(view: &View, texts: &Texts) -> Vec<Row> {
    let settings = &view.settings;
    let may = switch(settings.programs_ask, sets(|settings, on| settings.programs_ask = on));
    let mut rows = vec![line(texts.programs).signed(Sign::Plug).with(may)];
    if settings.programs_ask {
        let claude = line("Claude Code").close().under();
        let add = || button(texts.add, |own| own.wish(Wish::AddToClaude)).named(texts.add_to_claude);
        rows.push(match view.added_to_claude {
            true => claude.noted(texts.added),
            false => claude.with(add()),
        });
    }
    rows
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

    use dardo_app::usage::{Sent, example};

    use super::*;
    use crate::own::Todo;
    use crate::page::Gap;
    use crate::testing::samples::{ready, with, with_usage};

    const KEEP: &str = "Keep what I ask, what came of it and small pictures, for 14 days";
    const RECORD: &str = "Record my voice, for 7 days";
    const WHO: &str = "Dardo sends the words it hears and pictures of your screen to Anthropic.";
    const IN_SCREENSHOTS: &str = "Show Dardo in screenshots and recordings";
    const PROGRAMS: &str = "Let other programs use Dardo";
    const ADD: &str = "Add to Claude Code";

    fn shown() -> Page {
        page(&ready(), &Own::default())
    }

    #[test]
    fn nothing_is_kept_until_they_want_it() {
        let (page, usual, mut own) = (shown(), Settings::default(), Own::default());
        let words = [KEEP, RECORD, "What is sent", WHO, IN_SCREENSHOTS, PROGRAMS];
        assert_eq!(page.words(), words);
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
            let words = [
                KEEP,
                RECORD,
                "What is sent",
                WHO,
                USAGE,
                WAS_SENT,
                IN_SCREENSHOTS,
                PROGRAMS,
            ];
            assert_eq!(page.words(), words);
            for first in [4, 6] {
                assert_eq!(page.0[first].gap, Gap::Wide, "{first}: on a plate of its own");
            }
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
        let words = [KEEP, RECORD, "What is sent", WHO, WAS_SENT, IN_SCREENSHOTS, PROGRAMS];
        assert_eq!(page.words(), words);
        assert_eq!([4, 5].map(|row| page.0[row].gap), [Gap::Wide; 2]);
    }

    #[test]
    fn what_was_sent_is_in_its_place_until_they_go_back() {
        let (view, mut own) = (with_usage(true), Own::default());
        assert!(back(&view, &own).is_none());
        page(&view, &own).press("See the data that was sent", &mut own);
        assert!(own.sees_sent && !page(&view, &own).words().contains(&KEEP));
        let head = Page::from([line("").with(back(&view, &own).unwrap())]);
        head.press("Back", &mut own);
        assert_eq!(page(&view, &own).words()[0], KEEP);
        own.sees_sent = true;
        own.open(Window::Privacy);
        assert!(!own.sees_sent, "they open the settings");
    }

    #[test]
    fn who_sees_it_and_who_asks_it_are_switches_of_their_own() {
        let (page, usual, mut own) = (shown(), Settings::default(), Own::default());
        assert!(page.is_on(IN_SCREENSHOTS), "until they do not");
        page.turn(IN_SCREENSHOTS, !usual.in_screenshots, &mut own);
        page.turn(PROGRAMS, !usual.programs_ask, &mut own);
        let expected = Settings {
            in_screenshots: !usual.in_screenshots,
            programs_ask: !usual.programs_ask,
            ..usual.clone()
        };
        assert_eq!(own.changed(&usual), expected);
    }

    #[test]
    fn claude_code_hears_of_it_once_other_programs_may_ask() {
        let shown = |programs_ask, added_to_claude| {
            let view = View {
                added_to_claude,
                ..with(ready(), |settings| settings.programs_ask = programs_ask)
            };
            page(&view, &Own::default())
        };
        let off = shown(false, false);
        assert!(!off.is_on(PROGRAMS) && !off.has(ADD));
        let (on, mut own) = (shown(true, false), Own::default());
        assert!(on.is_on(PROGRAMS));
        on.press(ADD, &mut own);
        assert!(matches!(own.wishes()[..], [Wish::AddToClaude]));
        let added = shown(true, true);
        assert!(added.words().contains(&"Added") && !added.has(ADD));
        assert!(!shown(false, true).words().contains(&"Added"));
    }

    #[test]
    fn what_is_sent_can_be_read_again() {
        let mut own = Own::default();
        shown().press("Read what is sent", &mut own);
        assert!(matches!(own.todo[..], [Todo::Open(Window::FirstSteps)]));
    }
}
