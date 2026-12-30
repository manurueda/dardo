//! A row on the screen.

use dardo_stage::lettering::Weight;
use dardo_stage::spoken;
use objc2::rc::Retained;
use objc2::{DowncastTarget, MainThreadMarker};
use objc2_app_kit::{
    NSAccessibility, NSButton, NSLayoutAttribute, NSStackView, NSTextField, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSEdgeInsets, NSSize, NSString};

use super::button::Button;
use super::control::{ControlView, hug, resist, stretches};
use super::drawn::Drawn;
use super::faces::{Face, GAP, HEIGHT, On};
use super::ground::Place;
use super::lesson::LessonView;
use super::letter::letter;
use super::lines::Lines;
use super::look::INK;
use super::make::OUT;
use super::photo::photo;
use super::private::keep_private;
use super::still::StillView;
use super::target::{Act, Target};
use super::words::{Label, Setting};
use super::{keys, marks, round, services, signs};
use crate::page::{Control, Do, Gap, Ground, Kind, Look, Mark, Row, Service, Sign, Style};

/// The names of what one writes stand in a column that is so wide.
const COLUMN: f64 = 118.0;
/// Over and under a sentence, so that one of a single line is as high as any
/// other row.
const LIFT: f64 = 4.0;
/// So high is one that asks for something.
const ROOMY: f64 = 40.0;
/// So much is over a question, which is nearer to the top of its window than to what one chooses.
const QUESTION: f64 = 3.5;
/// Of the sign before the words.
pub const SIGN: f64 = 18.0;
/// So much farther in the words begin that stand after one, or under those.
pub const IN: f64 = SIGN + GAP;

/// The column with when something came, and what is over its words: they stand beside larger ones.
const DATED: f64 = 192.0;
const DATED_AIR: f64 = 2.5;

/// The room of a row, and what of it stays free at both ends.
#[derive(Clone, Copy)]
pub struct Room {
    pub width: f64,
    pub pad: f64,
}

pub struct RowView {
    row: Row,
    /// The room between what stays free at both ends.
    inside: f64,
    view: Retained<NSView>,
    words: Said,
    /// What goes on after the keys among them.
    then: Option<Retained<Label>>,
    note: Retained<Label>,
    mark: Option<Retained<Drawn>>,
    round: Option<Retained<Drawn>>,
    dated: Option<Retained<Label>>,
    controls: Vec<ControlView>,
    /// Of one with several controls.
    lines: Option<Lines>,
}

enum Said {
    Words(Retained<Label>),
    /// All of the row can be pressed, and then tells this one.
    Button(Retained<Button>, Retained<Target>),
}

impl RowView {
    pub fn new(row: Row, room: Room, act: &Act, mtm: MainThreadMarker) -> RowView {
        let room = room_of(&row, room);
        let line = line(&row, room, mtm);
        // On a button it is drawn with the words.
        let sign = row.sign.filter(|_| row.press.is_none());
        let is_in = sign.is_some() || row.service.is_some() || row.round.is_some() || row.is_under;
        let further = if is_in { IN } else { 0.0 };
        let further = further + if row.dated.is_some() { DATED } else { 0.0 };
        let inside = room.width - 2.0 * room.pad - further;
        // Without words a field takes the line, and all others stand at its right edge.
        let widest = (row.controls.iter().position(stretches)).filter(|_| row.words.is_empty() || row.is_part);
        let after_a_name = if row.is_part { OUT - COLUMN } else { 0.0 };
        let alone = widest.filter(|_| row.controls.len() == 1);
        let alone = alone.map(|_| inside + after_a_name);
        let controls = row.controls.iter().enumerate().map(|(place, control)| {
            let room = (widest == Some(place)).then_some(inside - HEIGHT - GAP);
            ControlView::new(control.clone(), alone.or(room), act, mtm)
        });
        let controls: Vec<ControlView> = controls.collect();
        let place = place_of(&row);
        let mark = row.mark.filter(|_| row.press.is_none());
        let mark = mark.map(|mark| marks::make(mark, place == MarkPlace::Begins, mtm));
        let words = said(&row, inside, act, mtm);
        if row.is_private {
            keep_private(words.view());
        }
        let note = Label::note(!row.is_cut, inside, mtm);
        let dated = row.dated.as_ref().map(|_| {
            let setting = Setting::of(Style::Label).wrapped(true);
            let when = Label::new(setting, DATED_AIR, DATED - GAP, mtm);
            when.widthAnchor().constraintEqualToConstant(DATED).setActive(true);
            line.addArrangedSubview(&when);
            line.setCustomSpacing_afterView(0.0, &when);
            when
        });
        if let Some(sign) = sign {
            let sign = signed(sign, mtm);
            line.addArrangedSubview(&sign);
            line.setCustomSpacing_afterView(IN - SIGN, &sign);
        }
        if let Some(service) = row.service {
            let sign = served_by(service, mtm);
            line.addArrangedSubview(&sign);
            line.setCustomSpacing_afterView(IN - SIGN, &sign);
        }
        let round = (row.round.as_ref()).map(|_| Drawn::upright(NSSize::new(round::SIDE, round::SIDE), mtm));
        if let Some(round) = &round {
            line.addArrangedSubview(round);
            line.setCustomSpacing_afterView(IN - round::SIDE, round);
        }
        let marked = |here: MarkPlace| {
            if let Some(mark) = mark.as_ref().filter(|_| place == here) {
                line.addArrangedSubview(mark);
                line.setCustomSpacing_afterView(beside_the_mark(&row), mark);
            }
        };
        marked(MarkPlace::Begins);
        if widest.is_none() && !row.leads && !row.splits {
            hug(words.view(), 1.0);
            resist(words.view(), 250.0);
            line.addArrangedSubview(words.view());
        }
        if row.is_part {
            line.addArrangedSubview(words.view());
            line.setCustomSpacing_afterView(0.0, words.view());
            let column = words.view().widthAnchor().constraintEqualToConstant(COLUMN);
            column.setActive(true);
        }
        let then = row.keys.as_ref().map(|(keys, heard)| {
            // What is after them has the room that is left, and is cut first.
            hug(words.view(), 251.0);
            resist(words.view(), 750.0);
            let then = Label::new(setting(&row), air(&row), inside, mtm);
            hug(&then, 1.0);
            resist(&then, 250.0);
            let keys = keys::among(keys, heard, mtm);
            hug(&keys, 251.0);
            line.addArrangedSubview(&keys);
            line.addArrangedSubview(&then);
            line.setCustomSpacing_afterView(keys::GAP, words.view());
            line.setCustomSpacing_afterView(keys::GAP, &keys);
            then
        });
        if let Some(path) = &row.picture {
            let picture = photo(path, row.heard, mtm);
            let height = picture
                .as_ref()
                .map_or(0.0, |picture| picture.intrinsicContentSize().height);
            line.heightAnchor().constraintEqualToConstant(height).setActive(true);
            if let Some(picture) = picture {
                hug(&picture, 251.0);
                line.addArrangedSubview(&picture);
                // It has all of the line if it needs that.
                line.setCustomSpacing_afterView(0.0, &picture);
            }
        }
        if let Some(written) = &row.letter {
            let letter = letter(written, inside, mtm);
            let height = letter.intrinsicContentSize().height;
            line.heightAnchor().constraintEqualToConstant(height).setActive(true);
            hug(&letter, 251.0);
            line.addArrangedSubview(&letter);
            line.setCustomSpacing_afterView(0.0, &letter);
        }
        marked(MarkPlace::BeforeTheNote);
        line.addArrangedSubview(&note);
        let rest = || {
            let rest = NSView::new(mtm);
            hug(&rest, 1.0);
            line.addArrangedSubview(&rest);
            // Words that need all of the line have it.
            line.setCustomSpacing_afterView(0.0, &rest);
        };
        if row.ground == Ground::Window && !row.words.is_empty() && !row.controls.is_empty() {
            hug(words.view(), 251.0);
            rest();
        }
        for (place, control) in controls.iter().enumerate() {
            hug(&control.view, if widest == Some(place) { 1.0 } else { 251.0 });
            line.addArrangedSubview(&control.view);
            if row.splits && place == 0 {
                rest();
            }
        }
        if row.leads {
            rest();
        }
        marked(MarkPlace::Ends);
        let lines = has_lines(&row).then(|| {
            let of_the_same = row.clone();
            let as_wide = move |line: Retained<NSStackView>| {
                let width = line.widthAnchor().constraintEqualToConstant(room.width);
                width.setActive(true);
                line
            };
            let more = move || as_wide(self::line(&of_the_same, room, mtm));
            Lines::new(as_wide(line.clone()), controls.len(), more, mtm)
        });
        let view = lines.as_ref().map_or(line, |lines| lines.all.clone());
        let made = RowView {
            row,
            inside,
            view: view.into_super(),
            words,
            then,
            note,
            mark,
            round,
            dated,
            controls,
            lines,
        };
        made.set(&made.row);
        made
    }

    pub fn update(&mut self, row: Row, is_news: bool) {
        for (view, control) in self.controls.iter_mut().zip(&row.controls) {
            view.update(control.clone(), is_news);
        }
        // After them: the words have what they leave.
        if row != self.row {
            self.set(&row);
        }
        if let (Said::Button(_, target), Some(press)) = (&self.words, &row.press) {
            target.does(pressed(press.clone()));
        }
        self.row = row;
    }

    fn set(&self, row: &Row) {
        let tip = (!row.tip.is_empty()).then(|| NSString::from_str(&row.tip));
        self.view.setToolTip(tip.as_deref());
        // VoiceOver has no pointer to rest there.
        self.note.setAccessibilityHelp(tip.as_deref());
        for control in &self.controls {
            control.view.setAccessibilityHelp(tip.as_deref());
        }
        if let Some(then) = &self.then {
            then.say(&row.then);
        }
        if let (Some(dated), Some(when)) = (&self.dated, &row.dated) {
            dated.say(when);
        }
        let note = match &self.words {
            Said::Words(words) => {
                words.say(&row.words);
                &*row.note
            }
            Said::Button(button, _) => {
                self.put_on(button, row);
                button.setAccessibilityHelp(tip.as_deref());
                ""
            }
        };
        self.note.say(note);
        self.note.setHidden(note.is_empty());
        if let (Some(lines), Said::Words(words)) = (&self.lines, &self.words) {
            lines.lay(self.inside, words.width(), &self.controls);
        }
        if let (Said::Words(words), false) = (&self.words, row.is_cut) {
            let [wide, note] = shared(self.room(row), [words.width(), self.note.width()]);
            words.fit(wide);
            self.note.fit(note);
        }
        if let (Some(view), Some(mark)) = (&self.mark, row.mark) {
            marks::show(view, mark, row.heard);
        }
        if let (Some(view), Some(round)) = (&self.round, row.round.clone()) {
            view.show(Box::new(move |area| round::draw(&round, area)));
        }
    }

    /// What the mark and the controls leave of the line, in whole points: with a hair less
    /// than they were measured for, its words would need a line more.
    fn room(&self, row: &Row) -> f64 {
        let mark = self.mark.as_ref();
        let mark = mark.map(|mark| mark.intrinsicContentSize().width + beside_the_mark(row));
        let are_beside = !self.lines.as_ref().is_some_and(Lines::are_below);
        let controls = self.controls.iter().filter(|_| are_beside);
        let controls = controls.map(|control| control.width() + GAP);
        (self.inside - controls.chain(mark).sum::<f64>()).floor()
    }

    /// All that there is to say of a row that is one button.
    fn put_on(&self, button: &Button, row: &Row) {
        let Row {
            sign,
            words,
            mark,
            heard,
            note,
            ..
        } = row;
        let room = self.room(row);
        let on = On {
            words: words.clone(),
            row: (!row.is_cut).then_some(room),
            sign: *sign,
            mark: *mark,
            note: note.clone(),
            ..On::default()
        };
        // What is cut can be read whole under the pointer.
        let all = face(row.style).cuts(&on, room);
        let all = all.then(|| NSString::from_str(&spoken(words)));
        button.setToolTip(all.as_deref());
        let heard = [words.as_str(), heard, note.as_str()];
        let heard = heard.into_iter().filter(|part| !part.is_empty());
        let heard = spoken(&heard.collect::<Vec<_>>().join(", "));
        button.setAccessibilityLabel(Some(&NSString::from_str(&heard)));
        button.show(on);
    }

    /// It can have the same views: a field keeps its text and the keyboard.
    pub fn is_like(&self, row: &Row) -> bool {
        let shape = |row: &Row| {
            let is_whole = row.press.is_some();
            (
                (row.ground, row.style, row.gap == Gap::None),
                (row.wraps, row.is_cut, row.leads, row.is_roomy, row.is_part, row.is_foot),
                (row.sign, row.service, row.round.is_some(), row.is_under, row.is_private),
                // Which one it is changes nothing, but for the room of a dart.
                row.mark.filter(|_| !is_whole).map(|mark| matches!(mark, Mark::Dart(_))),
                (row.words.is_empty(), row.dated.is_some(), row.splits),
                is_whole,
                row.controls.len(),
            )
        };
        shape(&self.row) == shape(row)
            && (&self.row.keys, &self.row.picture, &self.row.letter) == (&row.keys, &row.picture, &row.letter)
            && (self.controls.iter().zip(&row.controls)).all(|(view, control)| view.is_like(control))
    }

    /// What one can press in it.
    pub fn buttons(&self) -> Vec<Retained<NSButton>> {
        let words = match &self.words {
            Said::Button(button, _) => Some(button.clone().into_super()),
            Said::Words(_) => None,
        };
        let controls = self.controls.iter();
        let controls = controls.filter_map(|control| control.view.clone().downcast::<NSButton>().ok());
        let controls = controls.filter(|control| control.isEnabled());
        words.into_iter().chain(controls).collect()
    }

    /// They pressed something, and it asks for what they write in it.
    pub fn is_asked(&self) -> bool {
        let is = |control: &Control| matches!(control.kind, Kind::Field { is_asked: true, .. });
        self.row.controls.iter().any(is)
    }

    /// What one writes in, if there is such a place in it.
    pub fn field(&self) -> Option<Retained<NSTextField>> {
        self.controls.iter().find_map(ControlView::field)
    }

    pub fn still(&self) -> Option<Retained<StillView>> {
        self.one()
    }

    pub fn lesson(&self) -> Option<Retained<LessonView>> {
        self.one()
    }

    /// The control that is such a view.
    fn one<T: DowncastTarget>(&self) -> Option<Retained<T>> {
        let mut views = self.controls.iter().map(|control| control.view.clone());
        views.find_map(|view| view.downcast().ok())
    }

    pub fn place(&self) -> Place {
        Place::of(&self.row)
    }

    pub fn view(&self) -> &NSView {
        &self.view
    }
}

impl Said {
    fn view(&self) -> &NSView {
        match self {
            Said::Words(words) => words,
            Said::Button(button, _) => button,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarkPlace {
    Begins,
    BeforeTheNote,
    Ends,
}

/// It says how what the row is about has ended. On the window itself it goes
/// with the words. Not every line of a list has one, and their notes line up
/// all the same.
fn place_of(row: &Row) -> MarkPlace {
    match (row.ground, row.gap) {
        (Ground::Window | Ground::Head, _) => MarkPlace::Begins,
        (Ground::Plate, Gap::None) => MarkPlace::BeforeTheNote,
        (Ground::Plate, _) => MarkPlace::Ends,
    }
}

/// Its controls go below its words when there is no room for them beside these.
fn has_lines(row: &Row) -> bool {
    let is_plain = row.press.is_none() && row.mark.is_none() && !row.leads && row.ground == Ground::Plate;
    is_plain && !row.words.is_empty() && row.controls.len() > 1 && !row.controls.iter().any(stretches)
}

/// The one thing to do on a page: it stands in the corner of the window.
fn is_way_on(row: &Row) -> bool {
    let is_primary = |control: &Control| {
        matches!(
            control.kind,
            Kind::Button {
                look: Look::Primary,
                ..
            }
        )
    };
    row.ground == Ground::Window && row.words.is_empty() && row.controls.iter().any(is_primary)
}

/// The name of a page and what stands at the other end of it, where the plates end.
fn is_head(row: &Row) -> bool {
    row.style == Style::Head && !row.controls.is_empty()
}

/// From the mark to what stands beside it.
fn beside_the_mark(row: &Row) -> f64 {
    match (row.mark, place_of(row)) {
        (Some(Mark::Dart(_)), _) | (_, MarkPlace::Ends) => GAP,
        _ => marks::NEAR,
    }
}

/// What of a line its words have, and what its note. What is short stays on it, and the
/// other goes on in the next one.
fn shared(room: f64, [words, note]: [f64; 2]) -> [f64; 2] {
    if note == 0.0 {
        return [room, 0.0];
    }
    let room = room - GAP;
    let half = (room / 2.0).floor();
    [words.min((room - note).max(half)), note.min((room - words).max(half))]
}

/// It is said of the row above it, or of the plate below, and only as high as its words.
fn is_small(row: &Row) -> bool {
    row.style == Style::Label && (row.gap == Gap::None || row.ground == Ground::Head)
}

/// Over the words of a row and under them. More than one line has as much as one.
fn air(row: &Row) -> f64 {
    match row.wraps || is_small(row) {
        true => 0.0,
        false => (HEIGHT - setting(row).pitch()) / 2.0,
    }
}

fn signed(sign: Sign, mtm: MainThreadMarker) -> Retained<Drawn> {
    let view = Drawn::new(NSSize::new(SIGN, SIGN), 0.0, mtm);
    view.show(Box::new(move |area| signs::draw(sign, area, SIGN, INK)));
    // The words say what it says.
    view.setAccessibilityElement(false);
    hug(&view, 251.0);
    view
}

/// The words beside it do not name the service.
fn served_by(service: Service, mtm: MainThreadMarker) -> Retained<Drawn> {
    let view = Drawn::upright(NSSize::new(SIGN, SIGN), mtm);
    view.show(Box::new(move |area| services::draw(service, area, INK)));
    view.setAccessibilityElement(true);
    view.setAccessibilityLabel(Some(&NSString::from_str(service.name())));
    hug(&view, 251.0);
    view
}

/// It begins where the words of a page do, or a little before, and is as high as it needs.
fn is_all_of_it(control: &Control) -> bool {
    matches!(control.kind, Kind::Phrase(_) | Kind::Still(_))
}

/// A field on the window itself is as wide as the plates.
fn room_of(row: &Row, room: Room) -> Room {
    let is_wide = |control: &Control| stretches(control) && !is_all_of_it(control);
    let is_field = row.ground == Ground::Window && row.words.is_empty() && row.controls.iter().any(is_wide);
    let writes = |control: &Control| matches!(control.kind, Kind::Writes { .. });
    let pad = match row.words.is_empty() && row.controls.iter().any(writes) {
        // The words in it begin where all others do.
        true => room.pad - OUT,
        false if is_field => 0.0,
        false => room.pad,
    };
    Room { pad, ..room }
}

fn line(row: &Row, room: Room, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let line = NSStackView::new(mtm);
    line.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    line.setSpacing(GAP);
    let is_question = row.style == Style::Title && row.is_roomy;
    // What stands beside a sentence is in the middle of it.
    line.setAlignment(
        match row.wraps && row.controls.is_empty() && !row.is_roomy || row.dated.is_some() || is_question {
            true => NSLayoutAttribute::Top,
            false => NSLayoutAttribute::CenterY,
        },
    );
    let lift = match row.style {
        Style::Body if row.wraps => LIFT,
        _ if is_question => QUESTION,
        _ => 0.0,
    };
    line.setEdgeInsets(NSEdgeInsets {
        top: lift,
        left: match row.splits {
            true => 0.0,
            false => room.pad + if row.is_under { IN } else { 0.0 },
        },
        bottom: lift,
        right: match is_way_on(row) || is_head(row) || row.is_foot {
            true => 0.0,
            false if row.is_part => room.pad - OUT,
            false => room.pad,
        },
    });
    let is_drawn = row.picture.is_some() || row.letter.is_some();
    // What is asked is as high without its button, while it comes.
    if (!row.wraps || row.is_roomy) && !is_small(row) && !row.controls.iter().any(is_all_of_it) && !is_drawn {
        let high = if row.is_roomy { ROOMY } else { HEIGHT };
        let height = line.heightAnchor().constraintGreaterThanOrEqualToConstant(high);
        height.setActive(true);
    }
    line
}

fn said(row: &Row, room: f64, act: &Act, mtm: MainThreadMarker) -> Said {
    let Some(press) = row.press.clone() else {
        return Said::Words(Label::new(setting(row), air(row), room, mtm));
    };
    let target = Target::new(pressed(press), act.clone(), mtm);
    Said::Button(Button::new(face(row.style), &target, mtm), target)
}

/// The words beside the dart say how it is, and weigh more than the rest.
fn setting(row: &Row) -> Setting {
    let setting = Setting::of(row.style).wrapped(!row.is_cut);
    match row.mark {
        Some(Mark::Dart(_)) => setting.weighing(Weight::Medium),
        None if row.round.is_some() => setting.weighing(Weight::Medium),
        _ => setting,
    }
}

/// Of a row that is one button.
fn face(style: Style) -> Face {
    if style == Style::Label { Face::Quiet } else { Face::Row }
}

fn pressed(press: Do<()>) -> Kind {
    Kind::Button {
        title: String::new(),
        sign: None,
        look: Look::Plain,
        press,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_short_stays_on_its_line_beside_what_is_long() {
        // The words of a row and its note, with 10 between them.
        for (needs, have) in [
            ([90.0, 0.0], [210.0, 0.0]),
            ([90.0, 70.0], [90.0, 70.0]),
            ([300.0, 40.0], [160.0, 40.0]),
            ([30.0, 400.0], [30.0, 170.0]),
            ([300.0, 400.0], [100.0, 100.0]),
        ] {
            assert_eq!(shared(210.0, needs), have, "{needs:?}");
        }
    }
}
