//! What went to those who make Dardo lately, the last one first: what each is about, and under it
//! all of it as it went. Until there is one, what one looks like.

use dardo_app::View;
use dardo_app::usage::lists::{Ended, Kind};
use dardo_app::usage::{Sent, example};
use dardo_language::window::Texts;
use dardo_language::{self, texts};

use crate::clock::Day;
use crate::own::Own;
use crate::page::{Mark, Page, Row, heading, letter, line};

pub fn page(view: &View, own: &Own) -> Page {
    let all = texts(view.shown_in);
    if view.sent.is_empty() {
        let (texts, example) = (&all.window, example());
        let about = line(about(&example, texts));
        return Page::from([heading(texts.for_example), about, letter(example.letter.to_string())]);
    }
    let rows = view.sent.iter().rev().flat_map(|sent| one(sent, own, all));
    Page(rows.collect())
}

fn one(sent: &Sent, own: &Own, all: &dardo_language::Texts) -> [Row; 2] {
    let at = sent.at as f64;
    let when = match own.clock.day(at) {
        Day::Today => own.clock.time(at),
        _ => own.clock.day_name(at),
    };
    let row = line(about(sent, &all.window)).noted(when);
    let row = match sent.arrived {
        Some(true) => row.marked(Mark::Done, all),
        Some(false) => row.marked(Mark::Failed, all),
        // It is on its way, or Dardo ended before it knew.
        None => row,
    };
    [row, letter(sent.letter.to_string())]
}

fn about(sent: &Sent, texts: &Texts) -> &'static str {
    match sent.about() {
        (Some(Kind::Day), _) => texts.was_there,
        (Some(Kind::Sentence), _) => texts.from_them,
        (Some(Kind::Request) | None, ended) => match ended {
            Some(Ended::Done) => texts.got_done,
            Some(Ended::Asked) => texts.had_a_question,
            Some(Ended::Stopped) => texts.was_stopped,
            Some(Ended::Failed) | None => texts.failed,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::samples::{self, NOW};

    #[test]
    fn who_has_sent_nothing_sees_what_one_looks_like() {
        let page = page(&samples::with_usage(false), &samples::own());
        assert_eq!(page.words(), ["An example", "Something you asked for, done"]);
        let letters: Vec<String> = page.0.iter().filter_map(|row| row.letter.clone()).collect();
        assert_eq!(letters, [example().letter.to_string()]);
        assert!(page.0.iter().all(|row| row.mark.is_none() && row.note.is_empty()));
    }

    #[test]
    fn each_says_what_it_is_about_and_is_there_letter_for_letter() {
        let sent = |ago: u64, arrived, event: &str, ended: &str| {
            let mut letter = example().letter;
            letter["event"] = event.into();
            letter["properties"]["ended"] = ended.into();
            let at = NOW as u64 - ago;
            Sent { at, letter, arrived }
        };
        let mut theirs = sent(60, None, "sentence", "");
        theirs.letter["properties"]["words"] = "The «no» \"button\" is small".into();
        let all = vec![
            sent(200_000, Some(true), "day", ""),
            sent(90_000, Some(true), "request", "done"),
            sent(240, Some(true), "request", "asked"),
            sent(180, Some(true), "request", "stopped"),
            sent(120, Some(false), "request", "failed"),
            theirs.clone(),
        ];
        let view = View {
            sent: all.into(),
            ..samples::with_usage(true)
        };
        let page = page(&view, &samples::own());
        let rows = page.0.chunks(2).map(|rows| {
            let about = &rows[0];
            (&*about.words, &*about.note, about.mark)
        });
        assert_eq!(
            rows.collect::<Vec<_>>(),
            [
                ("What you wrote to Dardo", "15:03", None),
                ("Something you asked for, not done", "15:02", Some(Mark::Failed)),
                ("Something you asked for, stopped", "15:01", Some(Mark::Done)),
                ("Something you asked for, with a question", "15:00", Some(Mark::Done)),
                ("Something you asked for, done", "Yesterday", Some(Mark::Done)),
                ("Dardo was open", "Dec 20", Some(Mark::Done)),
            ]
        );
        assert_eq!(page.0[1].letter, Some(theirs.letter.to_string()));
    }
}
