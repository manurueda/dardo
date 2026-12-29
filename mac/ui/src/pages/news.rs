//! What every version brought to say or to press, the newest one first.

use dardo_app::View;
use dardo_language::news::Version;
use dardo_language::texts;

use super::say::line_of;
use crate::own::Own;
use crate::page::{Page, Plate, Row, label};
use crate::shown::Body;

/// So many versions one sees at first.
const LAST: usize = 12;

pub fn body(view: &View, own: &Own) -> Body {
    Body::Plate(Plate {
        page: page(view, own),
        of: String::new(),
    })
}

fn page(view: &View, own: &Own) -> Page {
    let texts = &texts(view.shown_in).news;
    let (last, older) = texts.versions.split_at(LAST.min(texts.versions.len()));
    let all = |versions: &'static [Version]| versions.iter().flat_map(move |version| lines(version, view, own));
    let mut rows: Vec<Row> = all(last).collect();
    if own.older {
        rows.extend(all(older));
    } else if !older.is_empty() {
        rows.push(label(texts.older).loose().opens(|own| own.older = true));
    }
    Page(rows)
}

/// Its number and its day stand beside the first of them.
fn lines(version: &'static Version, view: &View, own: &Own) -> Vec<Row> {
    let all = texts(view.shown_in);
    let when = version.date.seen_from(own.clock.today());
    let line = |(place, thing)| {
        let line = Row::from(line_of(thing, view, own));
        match place {
            0 => line.apart().dated(all.news.head(&all.writing, version.number, when)),
            _ => line.dated(""),
        }
    };
    version.new.iter().enumerate().map(line).collect()
}

#[cfg(test)]
mod tests {
    use dardo_app::Wish;
    use dardo_language::Written;
    use dardo_language::news::Date;

    use super::super::say::tests::{in_language, in_spanish, lines as told};
    use super::*;
    use crate::clock::Clock;
    use crate::page::First;

    /// 24 December 2026, at noon in Greenwich.
    const EVE: f64 = 1_798_113_600.0;
    const DAY: f64 = 86_400.0;

    fn heads(page: &Page) -> Vec<&str> {
        let heads = page.0.iter().filter_map(|row| row.dated.as_deref());
        heads.filter(|head| !head.is_empty()).collect()
    }

    #[test]
    fn the_last_versions_are_open_and_the_older_ones_come_when_asked_for() {
        for language in Written::all() {
            let (view, texts) = (in_language(language), language.texts());
            let mut own = Own::default();
            // Long after them, when each has its year.
            own.clock.now = EVE + 1000.0 * DAY;
            let head = |version: &Version| {
                let when = version.date.seen_from(own.clock.today());
                texts.news.head(&texts.writing, version.number, when)
            };
            let all: Vec<_> = texts.news.versions.iter().map(head).collect();
            let first = page(&view, &own);
            assert_eq!(heads(&first), all[..LAST]);
            assert_eq!(first.words(), [texts.news.older]);
            first.open(texts.news.older, &mut own);
            assert_eq!(heads(&page(&view, &own)), all);
        }
    }

    #[test]
    fn a_version_says_when_it_came_where_the_user_is() {
        let thing = Written::ENGLISH.texts().learn.groups[0].things;
        let came: &'static Version = Box::leak(Box::new(Version {
            number: "0.4.76",
            date: Date {
                year: 2026,
                month: 12,
                day: 24,
            },
            new: &thing[..2],
        }));
        let head = |now: f64, offset: fn(f64) -> f64| {
            let mut own = Own::default();
            own.clock = Clock {
                now,
                offset,
                ..own.clock
            };
            let rows = lines(came, &in_spanish(), &own);
            assert_eq!(rows[1].dated.as_deref(), Some(""), "once for all that it brought");
            rows[0].dated.clone().unwrap()
        };
        assert_eq!(head(EVE, |_| 0.0), "0.4.76, hoy");
        assert_eq!(head(EVE, |_| 14.0 * 3600.0), "0.4.76, ayer", "it is the next day there");
        assert_eq!(head(EVE + 2.0 * DAY, |_| 0.0), "0.4.76, 24 de diciembre");
    }

    #[test]
    fn what_is_new_can_be_tried() {
        let mut own = Own {
            older: true,
            ..Own::default()
        };
        let page = page(&in_language(Written::ENGLISH), &own);
        let lines = told(&page);
        assert!(lines.iter().all(|line| line.first == First::Ring));
        let list = lines.iter().find(|line| line.says == "“Put milk on my list”").unwrap();
        let (_, press) = list.tries.as_ref().expect("it can be tried");
        press.run((), &mut own);
        assert!(matches!(&own.wishes()[..], [Wish::Ask(words)] if words == "Put milk on my list"));
        let rests = lines
            .iter()
            .find(|line| line.told.starts_with("Rest the pointer"))
            .unwrap();
        assert!(rests.says.is_empty() && rests.is_only_read());
    }
}
