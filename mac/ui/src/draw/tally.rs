//! A row of the plate with what was used: the sign and whose it is, the counts at the other end, and the bar of a plan.

use std::cell::RefCell;

use dardo_stage::lettering::{BODY, Letters, SMALL};
use dardo_stage::upright;
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSAccessibility, NSAccessibilityStaticTextRole, NSView};
use objc2_foundation::{NSRect, NSSize, NSString};

use super::drawn::Drawn;
use super::look::{INK, LINE, Theme, lit};
use super::mirror::seen;
use super::plates::edged;
use super::private::for_all_eyes;
use super::row::SIGN;
use super::services;
use super::shapes::{area, blend, capsule, fill};
use super::words::{Label, Setting};
use crate::page::{Count, Plan, Service, Style, Tally};

/// Over the row and under it, besides what every row of a plate has.
const LIFT: f64 = 1.0;
/// The line with the sign, and any other.
const LINES: [f64; 2] = [30.0, 27.0];
/// How high the bar is, and what is free over it and under it.
const BAR: f64 = 5.0;
const AROUND: [f64; 2] = [3.0, 6.0];
/// From the sign to the words, from a number to its word, and from there to the next one.
const AFTER_THE_SIGN: f64 = 9.0;
const TO_ITS_WORD: f64 = 4.0;
const APART: f64 = 13.0;
const ENDLESS: f64 = 1e4;

pub struct Ivars {
    width: f64,
    tally: RefCell<Tally>,
    sign: Option<Retained<Drawn>>,
    of: Retained<Label>,
    /// All the rest is a drawing, and one sentence for who hears it.
    rest: Retained<Drawn>,
}

define_class!(
    // SAFETY: a view that places what is in it.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct TallyView;

    impl TallyView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(intrinsicContentSize))]
        fn size(&self) -> NSSize {
            let Ivars { width, tally, .. } = self.ivars();
            NSSize::new(*width, height(&tally.borrow()))
        }
    }
);

impl TallyView {
    pub fn new(service: Option<Service>, width: f64, mtm: MainThreadMarker) -> Retained<TallyView> {
        let sign = service.map(|service| served_by(service, mtm));
        let of = Label::new(
            Setting::of(if service.is_some() { Style::Body } else { Style::Pale }),
            0.0,
            width,
            mtm,
        );
        let rest = Drawn::new(NSSize::ZERO, 0.0, mtm);
        // SAFETY: a constant of AppKit.
        rest.setAccessibilityRole(Some(unsafe { NSAccessibilityStaticTextRole }));
        let tally = RefCell::default();
        let ivars = Ivars {
            width,
            tally,
            sign,
            of,
            rest,
        };
        let view = TallyView::alloc(mtm).set_ivars(ivars);
        // SAFETY: `init` of an NSView.
        let view: Retained<TallyView> = unsafe { msg_send![super(view), init] };
        let Ivars { sign, of, rest, .. } = view.ivars();
        if let Some(sign) = sign {
            view.addSubview(sign);
        }
        view.addSubview(of);
        view.addSubview(rest);
        view
    }

    pub fn show(&self, tally: &Tally) {
        let Ivars { sign, of, rest, .. } = self.ivars();
        of.say(&tally.of);
        for_all_eyes(of, !tally.is_private);
        if let Some(sign) = sign {
            // Without an address the words are the name of the service.
            sign.setAccessibilityElement(tally.is_private);
        }
        rest.setAccessibilityElement(!tally.heard.is_empty());
        // SAFETY: words are what a text has.
        unsafe { rest.setAccessibilityValue(Some(&NSString::from_str(&tally.heard))) };
        let more = (!tally.more.is_empty()).then(|| NSString::from_str(&tally.more));
        rest.setAccessibilityHelp(more.as_deref());
        let drawn = tally.clone();
        rest.show(Box::new(move |whole| draw(&drawn, whole)));
        self.ivars().tally.replace(tally.clone());
        self.invalidateIntrinsicContentSize();
        self.place();
    }

    /// The words have what the counts leave.
    pub fn place(&self) {
        let Ivars {
            width: all,
            tally,
            sign,
            of,
            rest,
        } = self.ivars();
        let tally = tally.borrow();
        let whole = area(0.0, LIFT, *all, height(&tally) - 2.0 * LIFT);
        rest.setFrame(whole);
        let line = line(&tally, whole);
        let mut from = 0.0;
        if let Some(sign) = sign {
            sign.setFrame(seen(self, *all, area(0.0, line.mid().y - SIGN / 2.0, SIGN, SIGN)));
            from = SIGN + AFTER_THE_SIGN;
        }
        let counts: f64 = tally.counts.iter().map(|count| width(count) + APART).sum();
        let wide = of.width().min(all - from - counts);
        of.setFrame(seen(self, *all, area(from, line.min().y, wide, line.size.height)));
    }
}

fn height(tally: &Tally) -> f64 {
    let [first, other] = LINES;
    let line = if tally.service.is_some() { first } else { other };
    let bar = tally.plan.as_ref().map(|_| AROUND[0] + BAR + AROUND[1] + other);
    2.0 * LIFT + line + bar.unwrap_or_default()
}

/// The one with the counts.
fn line(tally: &Tally, whole: NSRect) -> NSRect {
    let high = if tally.service.is_some() { LINES[0] } else { LINES[1] };
    area(whole.min().x, whole.min().y, whole.size.width, high)
}

fn draw(tally: &Tally, whole: NSRect) {
    let theme = Theme::now();
    let line = line(tally, whole);
    let mut end = line.max().x;
    for count in tally.counts.iter().rev() {
        let wide = width(count);
        draw_count(count, area(end - wide, line.min().y, wide, line.size.height), theme);
        end -= wide + APART;
    }
    let Some(Plan { percent, renews, at }) = &tally.plan else {
        return;
    };
    let bar = area(line.min().x, line.max().y + AROUND[0], line.size.width, BAR);
    fill(&capsule(bar), LINE);
    if theme.is_strong {
        edged(bar, capsule);
    }
    let used = area(bar.min().x, bar.min().y, used(*percent, bar.size.width), BAR);
    if *percent > 0 {
        blend(&capsule(used), &lit()[..2], 0.0);
    }
    let under = area(line.min().x, bar.max().y + AROUND[1], line.size.width, LINES[1]);
    Setting::of(Style::Pale).write(renews, under, theme);
    let words = Setting::of(Style::Body);
    let from = under.max().x - exactly(words, at);
    words.write(at, area(from, under.min().y, ENDLESS, under.size.height), theme);
}

/// A number and its word are read from the left everywhere.
fn draw_count(count: &Count, place: NSRect, theme: Theme) {
    upright(place, || {
        let write = |setting: Setting, words: &str, from: f64, lower: f64| {
            let room = area(from, place.min().y + lower, ENDLESS, place.size.height);
            setting.write(words, room, theme);
        };
        write(number(), &count.number, place.min().x, 0.0);
        // Both stand on one line.
        let base = |letters: Letters| letters.base() - letters.pitch / 2.0;
        let from = place.max().x - exactly(word(), count.of);
        write(word(), count.of, from, base(BODY) - base(SMALL));
    });
}

/// An address beside it does not name the service.
fn served_by(service: Service, mtm: MainThreadMarker) -> Retained<Drawn> {
    let view = Drawn::upright(NSSize::new(SIGN, SIGN), mtm);
    view.show(Box::new(move |area| services::draw(service, area, INK)));
    view.setAccessibilityLabel(Some(&NSString::from_str(service.name())));
    view
}

/// One percent is still seen, and more than a hundred is all of it.
fn used(percent: u32, width: f64) -> f64 {
    (width * f64::from(percent.min(100)) / 100.0).max(BAR)
}

fn number() -> Setting {
    Setting::of(Style::Body)
}

fn word() -> Setting {
    Setting::of(Style::Label)
}

fn width(count: &Count) -> f64 {
    let word = if count.of.is_empty() {
        0.0
    } else {
        TO_ITS_WORD + exactly(word(), count.of)
    };
    exactly(number(), &count.number) + word
}

/// On one line, with nothing beside the letters.
fn exactly(setting: Setting, words: &str) -> f64 {
    if words.is_empty() {
        0.0
    } else {
        setting.text(words, ENDLESS, Theme::default()).size().width
    }
}

#[cfg(test)]
mod tests {
    use dardo_app::{Used, View};
    use dardo_language::Written;
    use dardo_protocol::brain::{Limit, Tokens};

    use super::*;
    use crate::page::Kind;
    use crate::pages::menu_box::page;
    use crate::testing::samples;

    #[test]
    fn one_percent_is_seen_and_a_hundred_is_all() {
        let bar = [0, 1, 2, 17, 50, 99, 100, 140].map(|percent| used(percent, 300.0));
        assert_eq!(bar, [5.0, 5.0, 6.0, 51.0, 150.0, 297.0, 300.0, 300.0]);
    }

    /// How wide each of its lines is when nothing of it is cut.
    fn needs(tally: &Tally) -> [f64; 2] {
        let sign = tally.service.map_or(0.0, |_| SIGN + AFTER_THE_SIGN);
        let counts: f64 = tally.counts.iter().map(|count| APART + width(count)).sum();
        let words = exactly(Setting::of(Style::Body), &tally.of).ceil() + 1.0;
        let under = tally.plan.as_ref().map_or(0.0, |plan| {
            let [renews, at] = [plan.renews, &plan.at].map(|words| exactly(Setting::of(Style::Body), words));
            renews + APART + at
        });
        [sign + words + counts, under]
    }

    /// In every language, on every day and by both clocks, on the busiest day there is. An address may be cut.
    #[test]
    fn there_is_room_for_all_that_is_ours() {
        /// Of the box, between the sides of its plates.
        const ROOM: f64 = 308.0;
        let much = Tokens {
            input: 888_000_000,
            output: 888_000,
            microdollars: 8_888_000_000,
            ..Tokens::default()
        };
        let mut cut = vec![];
        for language in Written::all() {
            for (day, is_twelve_hours) in (0..8).flat_map(|day| [(day, false), (day, true)]) {
                let mut own = samples::own();
                own.clock.language = Some(language);
                own.clock.is_twelve_hours = is_twelve_hours;
                // At eight minutes to eleven in the evening: no hour is wider.
                let until = samples::NOW + f64::from(day) * 86_400.0 + 28_080.0;
                let limit = Limit {
                    hours: 168,
                    percent: 100,
                    until,
                };
                let view = View {
                    shown_in: Some(language),
                    used: Used::So(limit),
                    tokens: Some((much, samples::NOW)),
                    ..samples::ready()
                };
                for row in page(&view, &own).0 {
                    for control in &row.controls {
                        let Kind::Tally(tally) = &control.kind else { continue };
                        if needs(tally).iter().any(|wide| *wide > ROOM) {
                            cut.push(format!("{}: {tally:?} needs {:.0?}", language.code(), needs(tally)));
                        }
                    }
                }
            }
        }
        assert!(cut.is_empty(), "{cut:#?}");
    }

    #[test]
    fn it_is_as_high_as_it_was_drawn() {
        let plan = Plan {
            percent: 17,
            renews: "Renews",
            at: "Monday at 07:00".into(),
        };
        let of_a_plan = |plan| Tally {
            service: Some(Service::Claude),
            plan,
            ..Tally::default()
        };
        assert_eq!(height(&of_a_plan(Some(plan))), 73.0);
        assert_eq!(height(&of_a_plan(None)), 32.0);
        assert_eq!(height(&Tally::default()), 29.0);
    }
}
