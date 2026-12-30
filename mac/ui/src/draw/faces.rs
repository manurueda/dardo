//! What a button looks like.

use dardo_stage::lettering::Weight;
use dardo_stage::upright;
use objc2::rc::Retained;
use objc2_app_kit::NSBezierPath;
use objc2_foundation::{NSEdgeInsets, NSRect, NSSize};

use super::look::{CHOSEN, DISABLED, INK, KNOB, LENS, ON_INK, PALE, PRESSED, SHADOW, Shade, TOUCHED, Theme, lit};
use super::plates::{ROUND, edged};
use super::shapes::{area, blend, capsule, fill, glowing, plate, within};
use super::symbols::{put, symbol};
use super::words::Setting;
use super::{before, invite, keys, listens, marks, minds, phrase, places, row, signs, tile};
use crate::page::{Badge, How, Listen, Mark, Phrase, Place, Sign, Style, Tile, ToPress};

pub const HEIGHT: f64 = 28.0;
/// Of the corners of what lies under a row when it is lit.
const LIT: f64 = 14.0;
const SWITCH: NSSize = NSSize::new(40.0, 24.0);
/// The sign that there are others.
const OTHERS: f64 = 7.0;
/// Between words and what stands next to them.
pub const GAP: f64 = 10.0;
/// Around the lens of a way that holds: at its sides, and over and under it. Its shadow
/// falls there.
const AROUND: [f64; 2] = [2.0, 5.0];
/// The sign of a way, and from there to its words.
const SIGN: f64 = 16.0;
/// The same before small words.
const SMALL: f64 = 14.0;
const NEAR: f64 = 7.0;
/// Where the sign of a page is in its row, how large, and where the words begin.
const PAGE: [f64; 2] = [11.0, 18.0];
const NAMED: f64 = 39.0;
/// The arrow of the way back.
const BACK: f64 = 17.0;
/// Of the corners of what lies under one of a list.
pub const LISTED: f64 = 10.0;
/// To hear something, and to stop it, in a square of so many points.
const PLAY: &str = "M2 1.6L2 10.4C2 11.03 2.69 11.41 3.22 11.08L10.32 6.68C10.83 6.37 10.83 5.63 10.32 5.32\
                    L3.22 0.92C2.69 0.59 2 0.97 2 1.6Z";
const STOP: &str = "R1 1 10 10 2";
const PLAYED: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// Words in a capsule.
    Plain,
    /// The one thing to do on a page.
    Primary,
    /// Small words, on nothing until the pointer comes: for what is seldom
    /// wanted.
    Small,
    /// On a blue key that is as wide as the plates.
    Invites,
    /// Words in a capsule, and a sign that there are others.
    Choice,
    /// The same with keys to press in place of the words. It lies on nothing
    /// until the pointer is there.
    Keys,
    Switch,
    /// A round one with nothing on it but the sign of that.
    Play,
    /// All of a row: its words, and small ones at the right with a mark before
    /// them. It lies on nothing until the pointer or the keyboard is there.
    Row,
    /// The same in small words, for what is seldom wanted.
    Quiet,
    /// A page in the list of them.
    Page,
    /// One of a page's own, in the list beside the one that is open.
    Listed,
    /// The same on a tile, while none is open.
    Tile,
    /// Back from there: an arrow in a ring. The name of the page after it is not drawn, and
    /// goes back too.
    Back,
    /// One of a few side by side. The one that holds lies in a lens.
    Way,
    /// All of a row about something that one can say. One sees its button only
    /// while the pointer or the keyboard is there.
    Phrase,
    /// Where somebody can use Dardo, on a card with a picture.
    Place,
    /// When it listens, on such a card. One of them holds.
    Listen,
    /// Who could think, on a key. `is_small`: one of the others of the table, on a tile.
    Mind {
        is_small: bool,
    },
}

/// What is on it.
#[derive(Default)]
pub struct On {
    pub words: String,
    /// The width of their row, where they go on in the next line. `None`: they are cut.
    pub row: Option<f64>,
    /// Before the words.
    pub sign: Option<Sign>,
    /// In place of the words.
    pub keys: Option<ToPress>,
    pub mark: Option<Mark>,
    pub note: String,
    /// In place of all that.
    pub phrase: Option<Phrase>,
    /// On the key of who could think: their sign, how that one stands, and whether Tab stops there.
    pub badge: Option<Badge>,
    pub how: How,
    pub stops: bool,
    pub tile: Option<Tile>,
    pub place: Option<Place>,
    pub listen: Option<Listen>,
}

/// Where all that is on a row stands.
struct Laid {
    sign: Option<(Sign, NSRect)>,
    /// They have what the others leave.
    words: NSRect,
    mark: Option<(Mark, NSRect)>,
    note: NSRect,
}

impl On {
    /// What its words have of a row that is so wide.
    fn room(&self, row: f64) -> f64 {
        self.lay(area(0.0, 0.0, row, HEIGHT)).words.size.width
    }

    fn lay(&self, room: NSRect) -> Laid {
        let mut words = room;
        let sign = self.sign.map(|sign| {
            words.origin.x += row::IN;
            words.size.width -= row::IN;
            (sign, area(room.min().x, room.min().y, row::SIGN, room.size.height))
        });
        let mut take = |width: f64, gap: f64| {
            words.size.width -= width;
            let taken = area(words.max().x, room.origin.y, width, room.size.height);
            words.size.width -= gap;
            taken
        };
        let width = small().text(&self.note, room.size.width, Theme::default()).size().width;
        let note = match self.mark {
            _ if self.note.is_empty() => take(0.0, 0.0),
            Some(_) => take(width, marks::NEAR),
            None => take(width, GAP),
        };
        let mark = self.mark.map(|mark| (mark, take(marks::SIDE, GAP)));
        Laid {
            sign,
            words,
            mark,
            note,
        }
    }
}

/// How it is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    pub is_on: bool,
    /// The pointer is over it, or it is what Return presses.
    pub is_near: bool,
    pub is_down: bool,
    pub is_enabled: bool,
    pub theme: Theme,
}

impl State {
    /// What is under it, unless it rests.
    pub fn ground(self) -> Option<Shade> {
        match self {
            State { is_down: true, .. } => Some(PRESSED[2]),
            State { is_near: true, .. } => Some(PRESSED[1]),
            _ => None,
        }
    }

    /// What lights up can be read at least as well as before.
    fn lit(self, ink: Shade) -> Shade {
        self.ground().map_or(ink, |_| INK.faded(0.8))
    }
}

impl Face {
    fn setting(self) -> Setting {
        let body = Setting::of(Style::Body);
        match self {
            // Of a page only the chosen one is as heavy as that.
            Face::Plain | Face::Choice | Face::Keys | Face::Way | Face::Page => body.weighing(Weight::Medium),
            Face::Primary => body.weighing(Weight::Medium).inked(ON_INK),
            // Of the last five each has its own, and so has the blue one.
            Face::Invites
            | Face::Row
            | Face::Switch
            | Face::Play
            | Face::Phrase
            | Face::Listed
            | Face::Tile
            | Face::Back
            | Face::Place
            | Face::Listen => body,
            Face::Quiet | Face::Small | Face::Mind { .. } => small(),
        }
    }

    fn setting_of(self, on: &On) -> Setting {
        let setting = self.setting().wrapped(on.row.is_some());
        // With a sign it leads somewhere, and is no line of a list.
        match self == Face::Row && on.sign.is_some() {
            true => setting.weighing(Weight::Medium),
            false => setting,
        }
    }

    /// At both sides of what is on it.
    fn pad(self) -> f64 {
        match self {
            Face::Plain | Face::Primary | Face::Choice => 14.0,
            Face::Row | Face::Quiet => 10.0,
            Face::Phrase => phrase::PAD,
            Face::Page | Face::Way | Face::Small => 8.0,
            Face::Keys => 6.0,
            Face::Invites
            | Face::Switch
            | Face::Play
            | Face::Listed
            | Face::Tile
            | Face::Back
            | Face::Place
            | Face::Listen
            | Face::Mind { .. } => 0.0,
        }
    }

    /// How far it is drawn over the room that it counts with: of what lies on
    /// nothing one sees only what is on it, until the pointer comes.
    pub fn over(self) -> NSEdgeInsets {
        let (high, wide) = match self {
            Face::Row | Face::Quiet => (4.0, self.pad()),
            Face::Phrase => (phrase::OVER, self.pad()),
            // The light around a key, and a little air.
            Face::Keys => (6.0, self.pad()),
            Face::Small => (0.0, self.pad()),
            _ => (0.0, 0.0),
        };
        NSEdgeInsets {
            top: high,
            left: wide,
            bottom: high,
            right: wide,
        }
    }

    /// As in a menu, one of them at most is lit.
    pub fn is_row(self) -> bool {
        matches!(self, Face::Row | Face::Quiet)
    }

    /// Pressing one is choosing it in place of another.
    pub fn is_one_of_several(self) -> bool {
        matches!(self, Face::Page | Face::Listed | Face::Way | Face::Listen)
    }

    /// How large the one before its words is.
    fn sign(self) -> f64 {
        if self == Face::Small { SMALL } else { SIGN }
    }

    /// Of the room that it counts with.
    pub fn size(self, on: &On) -> NSSize {
        let beside = match self {
            Face::Switch => return SWITCH,
            Face::Mind { is_small } => return minds::size(on, is_small),
            Face::Play => return NSSize::new(HEIGHT, HEIGHT),
            Face::Invites => return invite::size(on),
            // It has all of the line.
            Face::Phrase => {
                let high = |phrase: &Phrase| phrase::height(phrase, on.row.unwrap_or_default());
                return NSSize::new(0.0, on.phrase.as_ref().map_or(0.0, high));
            }
            Face::Listed | Face::Tile => return tile::size(self == Face::Tile),
            Face::Place => return places::CARD,
            Face::Listen => return listens::CARD,
            // A ring, and the name that it is as wide as is not its own.
            Face::Back => return NSSize::new(0.0, before::BACK),
            Face::Choice | Face::Keys => GAP + OTHERS,
            Face::Page => NAMED - self.pad(),
            Face::Way => SIGN + NEAR,
            Face::Row | Face::Quiet => on.sign.map_or(0.0, |_| row::IN),

            _ => on.sign.map_or(0.0, |_| self.sign() + NEAR),
        };
        let setting = self.setting_of(on);
        let inside = match (&on.keys, on.row) {
            (Some(keys), _) => NSSize::new(keys::size(keys).width, setting.pitch()),
            (None, Some(row)) => setting.size(&on.words, on.room(row)),
            (None, None) => NSSize::new(setting.width(&on.words), setting.pitch()),
        };
        let around = 2.0 * (self.pad() - self.over().left);
        NSSize::new(beside + inside.width + around, HEIGHT + inside.height - setting.pitch())
    }

    /// Whether its words are cut on a row that is so wide.
    pub fn cuts(self, on: &On, row: f64) -> bool {
        self.setting_of(on)
            .text(&on.words, on.room(row), Theme::default())
            .is_cut()
    }

    /// The room of what the keyboard rings: more than itself for one that has a ring of its own.
    pub fn ringed(self, whole: NSRect) -> NSRect {
        match self {
            Face::Listen => listens::ringed(whole),
            _ => whole,
        }
    }

    /// What the keyboard rings while it is there.
    pub fn outline(self, whole: NSRect) -> Retained<NSBezierPath> {
        match self {
            Face::Keys => plate(whole, LIT),
            Face::Page | Face::Listed => plate(whole, LISTED),
            Face::Tile => plate(whole, ROUND),
            Face::Place => places::outline(whole),
            Face::Listen => listens::outline(whole),
            Face::Invites => invite::outline(whole),
            Face::Back => capsule(ring(whole)),
            Face::Way => capsule(lens(whole)),
            Face::Mind { is_small } => minds::outline(whole, is_small),
            _ => capsule(whole),
        }
    }

    /// Under one of a list: the one that they look at, or have the pointer over.
    fn light(self, whole: NSRect, state: State) {
        let shade = match state {
            State { is_on: true, .. } | State { is_down: true, .. } => CHOSEN,
            State { is_near: true, .. } => TOUCHED,
            _ => return,
        };
        fill(&self.outline(whole), shade);
        if state.is_on && state.theme.is_strong {
            edged(whole, |area| self.outline(area));
        }
    }

    pub fn draw(self, whole: NSRect, on: &On, state: State) {
        let setting = self.setting_of(on);
        let write = |words: &str, ink: Shade, room: NSRect| {
            let ink = if state.is_enabled { ink } else { ink.faded(DISABLED) };
            setting.inked(ink).write(words, room, state.theme);
        };
        let pad = self.pad();
        let inside = area(
            whole.origin.x + pad,
            whole.origin.y,
            whole.size.width - 2.0 * pad,
            whole.size.height,
        );
        // What is left for the words behind the sign, if there is one.
        let behind = |ink: Shade| {
            let Some(sign) = on.sign else { return inside };
            let at = |left: f64, wide: f64| area(inside.min().x + left, whole.min().y, wide, whole.size.height);
            let (side, ink) = (self.sign(), if state.is_enabled { ink } else { ink.faded(DISABLED) });
            signs::draw(sign, at(0.0, side), side, ink);
            at(side + NEAR, inside.size.width - side - NEAR)
        };
        match self {
            Face::Plain | Face::Choice => {
                pill(whole, state.ground().unwrap_or(PRESSED[0]), state.theme);
                let room = if self == Face::Choice {
                    others(inside)
                } else {
                    behind(setting.ink)
                };
                write(&on.words, setting.ink, room);
            }
            Face::Keys => {
                if let Some(shade) = state.ground() {
                    // Around what is on it, and no farther: a line of words
                    // may stand under the row.
                    let high = on.keys.as_ref().map_or(HEIGHT, |keys| keys::size(keys).height);
                    let less = (whole.size.height - high) / 2.0 - 1.0;
                    let lit = area(whole.origin.x, whole.origin.y + less, whole.size.width, high + 2.0);
                    fill(&self.outline(lit), shade);
                }
                let room = others(inside);
                match &on.keys {
                    Some(keys) => keys::draw(keys, room, state.theme),
                    None => write(&on.words, setting.ink, room),
                }
            }
            Face::Primary => {
                let share = match state {
                    State { is_down: true, .. } => 0.72,
                    State { is_near: true, .. } => 0.86,
                    _ => 1.0,
                };
                fill(&capsule(whole), INK.faded(share));
                write(&on.words, setting.ink, behind(setting.ink));
            }
            Face::Invites => invite::draw(whole, on, state),
            Face::Small => {
                if let Some(shade) = state.ground() {
                    fill(&capsule(whole), shade);
                }
                let ink = state.lit(PALE);
                write(&on.words, ink, behind(ink));
            }
            Face::Row | Face::Quiet => {
                if let Some(shade) = state.ground() {
                    fill(&plate(whole, LIT), shade);
                }
                let ink = state.lit(PALE);
                let Laid {
                    sign,
                    words,
                    mark,
                    note,
                } = on.lay(inside);
                if let Some((sign, place)) = sign {
                    signs::draw(sign, place, row::SIGN, INK);
                }
                small().inked(ink).write(&on.note, note, state.theme);
                if let Some((mark, place)) = mark {
                    marks::draw(mark, place);
                }
                let ink = if self == Face::Quiet { ink } else { setting.ink };
                write(&on.words, ink, words);
            }
            Face::Page => {
                self.light(whole, state);
                let (ink, weight) = match state.is_on {
                    true => (INK, Weight::Medium),
                    false => (PALE, Weight::Regular),
                };
                let [left, side] = PAGE;
                if let Some(sign) = on.sign {
                    let place = area(whole.origin.x + left, whole.origin.y, side, whole.size.height);
                    signs::draw(sign, place, side, ink);
                }
                let left = whole.origin.x + NAMED;
                let room = area(left, whole.origin.y, inside.max().x - left, whole.size.height);
                setting.weighing(weight).write(&on.words, room, state.theme);
            }
            Face::Listed => {
                // What is under the open one goes from one to the next: that is a view of its own.
                if !state.is_on {
                    self.light(whole, state);
                }
                if let Some(tile) = &on.tile {
                    tile::draw_name(tile, whole, state);
                }
            }
            Face::Back => {
                let shade = match state {
                    State { is_down: true, .. } => PRESSED[1],
                    State { is_near: true, .. } => CHOSEN,
                    _ => PRESSED[0],
                };
                pill(ring(whole), shade, state.theme);
                signs::draw(Sign::Back, ring(whole), BACK, INK);
            }
            Face::Tile => {
                if let Some(tile) = &on.tile {
                    tile::draw(tile, whole, state);
                }
            }
            Face::Place => {
                if let Some(place) = &on.place {
                    places::draw(place, whole, state);
                }
            }
            Face::Listen => {
                if let Some(listen) = &on.listen {
                    listens::draw(listen, whole, state);
                }
            }
            Face::Way => {
                if state.is_on {
                    glowing(SHADOW, 3.0, 1.0, || fill(&self.outline(whole), LENS));
                    if state.theme.is_strong {
                        edged(lens(whole), capsule);
                    }
                }
                let is_clear = state.is_on || state.is_near || state.is_down;
                let ink = if is_clear { INK } else { INK.faded(0.78) };
                let wide = setting.width(&on.words).min(inside.size.width - SIGN - NEAR);
                let left = inside.mid().x - (SIGN + NEAR + wide) / 2.0;
                let at = |left: f64, wide: f64| area(left, whole.origin.y, wide, whole.size.height);
                if let Some(sign) = on.sign {
                    signs::draw(sign, at(left, SIGN), SIGN, ink);
                }
                write(&on.words, ink, at(left + SIGN + NEAR, wide));
            }
            Face::Switch => switch(whole, state),
            Face::Mind { is_small } => minds::draw(on, whole, is_small, state),
            Face::Play => {
                pill(whole, state.ground().unwrap_or(PRESSED[0]), state.theme);
                let sign = signs::placed(if state.is_on { STOP } else { PLAY }, whole, PLAYED, PLAYED);
                upright(whole, || fill(&sign, INK));
            }
            Face::Phrase => {
                if let Some(phrase) = &on.phrase {
                    phrase::draw(phrase, whole, state);
                }
            }
        }
    }
}

/// What words lie on that one can press.
pub fn pill(whole: NSRect, shade: Shade, theme: Theme) {
    fill(&capsule(whole), shade);
    if theme.is_strong {
        edged(whole, capsule);
    }
}

fn lens(whole: NSRect) -> NSRect {
    let NSRect { origin, size } = whole;
    let [wide, high] = AROUND;
    area(
        origin.x + wide,
        origin.y + high,
        size.width - 2.0 * wide,
        size.height - 2.0 * high,
    )
}

/// At the beginning of its room.
fn ring(whole: NSRect) -> NSRect {
    let NSRect { origin, size } = whole;
    area(origin.x, origin.y, size.height, size.height)
}

/// The sign that there are others, and what is left of the room before it.
fn others(room: NSRect) -> NSRect {
    let NSRect { origin, size } = room;
    if let Some(others) = symbol("chevron.up.chevron.down", 9.5) {
        put(
            &others,
            PALE,
            area(room.max().x - OTHERS, origin.y, OTHERS, size.height),
        );
    }
    area(origin.x, origin.y, size.width - GAP - OTHERS, size.height)
}

fn small() -> Setting {
    Setting::of(Style::Label)
}

fn switch(whole: NSRect, state: State) {
    let track = within(whole, 1.0);
    match state.is_on {
        true => blend(&capsule(track), &lit()[..3], 0.0),
        false => fill(&capsule(track), PRESSED[1]),
    }
    if state.theme.is_strong {
        edged(track, capsule);
    }
    // It gets longer under the finger.
    let height = track.size.height - 4.0;
    let long = height + if state.is_down { 8.0 } else { 5.0 };
    let left = match state.is_on {
        true => track.max().x - 2.0 - long,
        false => track.origin.x + 2.0,
    };
    let knob = area(left, track.origin.y + 2.0, long, height);
    glowing(SHADOW, 3.0, 1.0, || fill(&capsule(knob), KNOB));
}
