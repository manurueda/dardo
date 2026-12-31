//! Dardo never hears itself. While it speaks, and until the last of it is no longer in the air, nobody is given what
//! the microphone hears: they get the noise of the room.
//!
//! When somebody speaks over it, it holds its breath. Its own voice ends with that and theirs goes on, so whatever is
//! heard then is them, with every loudspeaker and at any loudness. Then it is silent for good, and what they said is
//! given from its beginning, with Dardo's own voice taken out of that. Where not enough of it goes, nothing is given:
//! "don't send it" without its beginning is "send it".

mod echo;
mod pitch;
mod room;
#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;

use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

use dardo_protocol::media::RATE;

use self::echo::{ALL, EARLY, Echo, HOP, LEAD, PIECE, SPEECH, Tones};
use self::pitch::has_voice;
use self::room::{Room, UNHEARD};
use crate::chunks::{CHUNK, Samples};
use crate::mouth::{Mouth, REACH};

const fn ms(time: i64) -> i64 {
    time * RATE as i64 / 1000
}

/// So much of what is heard is looked at for somebody else, and so much once there is somebody.
const LOOKED: i64 = ms(2_000);
const PHRASE: i64 = ms(3_000);
/// Before it speaks: how loud the room is.
const ROOM: i64 = ms(1_000);
/// Its own voice is recognized in so much of what is heard, and in no less than the second.
const VOICE: i64 = ms(1_500);
const ENOUGH: i64 = ms(500);
/// The guess of how late it is stands out so much among all others when it is right.
const SURE: f32 = 11.0;
/// How often somebody is looked for, and how late its own voice is.
const OFTEN: i64 = ms(80);
const AGAIN: i64 = ms(500);
/// They may have been speaking for so long when that is seen. All before was its own voice alone, and how that sounds
/// here is known from no fewer moments than these.
const NEW: i64 = ms(260);
const FEWEST: usize = 64;
/// The room sounds on after the last of it, and gets quieter by so many decibels in a second.
const TAIL: i64 = ms(60);
const FADES: f32 = 60.0;
/// A television takes longer than the Mac knows of.
const SPARE: i64 = ms(300);
/// So long it holds its breath.
const BREATH: i64 = ms(400);
/// Whoever pauses for less goes on talking.
const PAUSE: i64 = ms(700);
/// Before the first sound that stands out: a word can begin softly.
const BEFORE: i64 = ms(100);

/// In decibels. No voice is quieter than this, or closer to the noise of the room, or to what was there before.
const FAINTEST: f32 = -48.0;
const ABOVE_ROOM: f32 = 12.0;
const ABOVE_BEFORE: f32 = 6.0;
/// Of its own voice so much stays, until that was measured.
const STAYS: f32 = -12.0;
/// So far above that somebody may be speaking, and so far somebody is, be the word as short as it may.
const MAY: f32 = 3.0;
const DOES: f32 = 7.0;
/// What they said is given when it is so far above what stays of its own voice.
const CLEAR: f32 = 3.0;

/// Levels are taken for three moments at a time, 24 ms.
const GROUP: usize = 3;
/// From one to the next a room fades by so much, longer than its last moments explain.
const FADE: f32 = 1.4;
/// Its own voice where it is at most so much quieter than its loudest.
const AUDIBLE: f32 = 15.0;
/// So many guesses say how much stays. What was learned from stays less, by so much.
const GUESSES: usize = 8;
const RISES: f32 = 4.0;
const LEARNED: f32 = 8.0;
/// So many of the last ones have to stand out.
const LAST: usize = 7;
const OF_LAST: usize = 5;
/// They pause for so many within a phrase.
const GAP: usize = 21;

/// What is given for a piece of sound.
#[derive(Debug, Clone, PartialEq)]
pub enum Goes {
    /// It goes on as it came.
    On(Samples),
    /// Dardo speaks: the noise of the room.
    Nothing(Samples),
    /// Dardo has finished: all they said since then.
    After(Vec<i16>),
    /// They speak over it, and it is silent. All they said until now, or nothing if that was too short or is not clear.
    Over(Vec<i16>),
}

enum State {
    /// Nothing of its voice is in the air.
    Open,
    Speaks,
    /// They speak since they spoke over it, and have paused for `quiet` now.
    Over {
        quiet: i64,
        is_given: bool,
    },
}

pub struct Ear {
    mouth: Arc<Mouth>,
    /// So much of it was read.
    place: usize,
    /// So often it had moved by then.
    moved: usize,
    echo: Echo,
    room: Room,
    state: State,
    /// So many samples were heard. All places are on this clock.
    now: i64,
    /// The last of them.
    heard: Vec<f32>,
    /// What was said meanwhile, from the place `own_from` on.
    own: Vec<f32>,
    own_from: i64,
    /// For so long the speaker took nothing.
    dry: i64,
    /// Of its voice: the loudest sample, the first sound and the last.
    peak: f32,
    begin: i64,
    end: i64,
    /// How much later it is heard, once that is known. And what it was the last time, on a speaker that says the same of
    /// itself.
    late: Option<i64>,
    was: Option<(i64, i64)>,
    sought: i64,
    /// What is louder than this is no noise.
    quiet: f32,
    /// How loud its own voice is in the microphone, and how much of it stays.
    loud: f32,
    stays: f32,
    guesses: Vec<(i64, f32)>,
    least: f32,
    /// It held its breath for nothing: so much more is asked for.
    doubt: f32,
    looked: i64,
    /// It holds its breath, and whether that was a voice for sure. And until when its own was alone.
    held: Option<bool>,
    since: i64,
}

impl Ear {
    pub fn new(mouth: Arc<Mouth>) -> Ear {
        Ear {
            moved: mouth.moved(),
            mouth,
            place: 0,
            echo: Echo::new(),
            room: Room::new(),
            state: State::Open,
            now: 0,
            heard: Vec::new(),
            own: Vec::new(),
            own_from: 0,
            dry: 0,
            peak: 0.0,
            begin: 0,
            end: 0,
            late: None,
            was: None,
            sought: 0,
            quiet: FAINTEST,
            loud: UNHEARD,
            stays: STAYS,
            guesses: Vec::new(),
            least: 0.0,
            doubt: 0.0,
            looked: 0,
            held: None,
            since: 0,
        }
    }

    /// The microphone closes: what nobody was given yet, although nothing of its voice is in it.
    pub fn ends(&mut self) -> Vec<i16> {
        let gone = self.gone();
        if !matches!(self.state, State::Speaks) || self.held.is_some() || !self.is_somebody(gone) {
            return Vec::new();
        }
        whole(&self.heard_in(gone, self.now))
    }

    /// `samples`: what the microphone heard next.
    pub fn turn(&mut self, samples: Samples, now: Instant) -> Goes {
        let length = samples.len() as i64;
        self.now += length;
        self.heard
            .extend(samples.iter().map(|sample| f32::from(*sample) / 32_768.0));
        let speaks = self.follow(length, now);
        let moved = self.mouth.moved();
        if std::mem::replace(&mut self.moved, moved) != moved {
            self.moves();
        }
        match self.state {
            State::Speaks => return self.speaks(length),
            // In every other state too: as soon as it speaks, nothing is given.
            _ if speaks => {
                self.begins();
                return self.nothing(length);
            }
            _ => {}
        }
        forget(&mut self.heard, ROOM);
        self.mouth.wait(self.room.hears(&samples));
        let State::Over { quiet, is_given } = &mut self.state else {
            return Goes::On(samples);
        };
        let is_given = *is_given;
        *quiet = if self.room.is_voice() { 0 } else { *quiet + length };
        if *quiet >= PAUSE {
            self.state = State::Open;
        }
        if is_given {
            Goes::On(samples)
        } else {
            self.nothing(length)
        }
    }

    /// Reads what was said meanwhile. Whether its voice is in the air.
    fn follow(&mut self, length: i64, now: Instant) -> bool {
        let (said, ago) = self.mouth.since(&mut self.place, now);
        if said.is_empty() {
            self.dry += length;
            return false;
        }
        // The speaker takes its sound in slices, some time before or after ours. Once it runs, only their count is right.
        if self.own.is_empty() || self.dry > 5 * CHUNK as i64 {
            let ago = ago.as_millis() as i64;
            let from = self.now - said.len() as i64 - if ago > 100 { ms(ago) } else { 0 };
            let gap = from - self.own_from - self.own.len() as i64;
            if self.own.is_empty() || gap > REACH as i64 {
                self.own.clear();
                self.own_from = from;
            } else {
                self.own.resize(self.own.len() + gap.max(0) as usize, 0.0);
            }
            self.late = None;
        }
        self.dry = 0;
        let from = self.own_from + self.own.len() as i64;
        self.own.extend_from_slice(&said);
        let was_long = self.own.len();
        forget(&mut self.own, PHRASE + REACH as i64);
        self.own_from += (was_long - self.own.len()) as i64;
        let speaks = matches!(self.state, State::Speaks);
        let before = if speaks { self.peak } else { 0.0 };
        self.peak = said.iter().fold(before, |peak, sample| peak.max(sample.abs()));
        let sounds = |sample: &f32| sample.abs() > f32::max(1e-4, 0.01 * self.peak);
        let Some(first) = said.iter().position(sounds) else {
            return false;
        };
        if !speaks {
            self.begin = from + first as i64;
        }
        self.end = from + said.iter().rposition(sounds).unwrap_or(first) as i64 + 1;
        // Or it had finished long before the microphone opened.
        self.now <= self.gone()
    }

    fn begins(&mut self) {
        let mut before = self.levels(self.begin - ROOM, self.begin);
        before.sort_by(f32::total_cmp);
        let loudest = before.last().copied().unwrap_or(UNHEARD);
        self.quiet = FAINTEST
            .max(part(&before, 0.3) + ABOVE_ROOM)
            .max(loudest + ABOVE_BEFORE);
        self.learns();
        self.state = State::Speaks;
    }

    /// Its voice comes out of something else in the middle. Whoever speaks now may be itself, as when it begins.
    fn moves(&mut self) {
        self.was = None;
        if matches!(self.state, State::Speaks) {
            self.breathes();
            self.begin = self.now;
            self.learns();
        }
    }

    /// Nobody knows yet how its voice sounds in the microphone.
    fn learns(&mut self) {
        (self.late, self.held, self.looked) = (None, None, 0);
        (self.loud, self.stays, self.doubt) = (UNHEARD, STAYS, 0.0);
        self.guesses.clear();
        self.least = 0.0;
    }

    /// From then on nothing of its voice is in the air, if it says nothing more.
    fn gone(&self) -> i64 {
        let way = self.mouth.way() as i64;
        let late = match (self.late, self.was) {
            (Some(late), _) => late,
            (None, Some((same, late))) if same == way => late + ms(50),
            _ => way + SPARE,
        };
        self.end + late + TAIL
    }

    fn speaks(&mut self, length: i64) -> Goes {
        forget(&mut self.heard, ROOM + PHRASE);
        self.looked += length;
        let looks = self.looked >= OFTEN;
        if looks {
            self.looked = 0;
        }
        if (looks || self.held.is_some()) && self.recognizes() && self.held.is_some() {
            // It was its own voice, which came later than anybody knew.
            self.breathes();
        }
        let gone = self.gone();
        if self.now <= gone {
            if looks && self.held.is_none() {
                self.held = self.suspects();
                self.since = self.now - NEW;
                self.mouth.hold(self.held.is_some());
            }
            return self.nothing(length);
        }
        if self.is_somebody(gone) {
            return self.gives(gone);
        }
        let silent = self.now - gone;
        match self.held {
            Some(true) if silent > BREATH => {
                self.state = State::Open;
                return Goes::Over(Vec::new());
            }
            Some(false) if silent > BREATH => {
                self.breathes();
                self.doubt += 3.0;
            }
            None if !self.mouth.has_more() && (self.is_quiet_for(length) || silent > PAUSE) => {
                self.state = State::Open;
                return Goes::After(whole(&self.heard_in(self.now - length, self.now)));
            }
            _ => {}
        }
        self.nothing(length)
    }

    /// It goes on with what it was saying.
    fn breathes(&mut self) {
        self.held = None;
        self.mouth.hold(false);
    }

    /// Looks for its own voice in what is heard. Whether it is only now known how late that is.
    fn recognizes(&mut self) -> bool {
        let from = self.begin.max(self.now - VOICE);
        // Once that is known it hardly changes.
        let is_fresh = self.late.is_some() && self.held.is_none() && self.now - self.sought < AGAIN;
        if is_fresh || self.now - from < ENOUGH || self.is_quiet_since(from) {
            return false;
        }
        self.sought = self.now;
        let most = REACH as i64;
        let (own, heard) = (self.own_in(from - most, self.now), self.heard_in(from, self.now));
        let (late, sure) = self.echo.lateness(&own, &heard, most as usize);
        if sure < SURE {
            return false;
        }
        let was = self.late.replace(late as i64);
        self.was = Some((self.mouth.way() as i64, late as i64));
        was.is_none()
    }

    /// Whether somebody seems to speak while it does, and if so, whether that is sure.
    fn suspects(&mut self) -> Option<bool> {
        if self.now - self.begin < ENOUGH || self.is_quiet_since(self.now - ms(170)) {
            return None;
        }
        let quiet = self.quiet;
        let stand_out = |levels: &[f32], bound: &dyn Fn(usize) -> f32| {
            let first = levels.len().saturating_sub(LAST);
            (first..levels.len()).filter(|at| levels[*at] > bound(*at)).count() >= OF_LAST
        };
        let recent = |sound: &[f32]| has_voice(&sound[sound.len().saturating_sub(ms(250) as usize)..]);
        let Some(late) = self.late else {
            let heard = self.heard_in((self.begin - ms(100)).max(self.now - LOOKED), self.now);
            let levels = groups(&self.echo.tones(&heard, SPEECH));
            self.loud = highest(&levels);
            return (stand_out(&levels, &|_| quiet) && recent(&heard)).then_some(true);
        };
        let from = (self.begin + late).max(self.now - LOOKED);
        let alone = (self.now - NEW - from).max(0) as usize / HOP;
        if alone < FEWEST {
            return None;
        }
        let Apart {
            others,
            levels,
            known,
            loud,
        } = self.apart(from, late, SPEECH, alone);
        self.loud = loud;
        let stay = |these: Range<usize>| {
            these
                .filter(|at| known[*at] > loud - AUDIBLE)
                .map(|at| levels[at] - known[at])
                .collect::<Vec<_>>()
        };
        // How much stays of what it has not learned from, once that was its own voice for sure.
        let mut stays: Vec<f32> = self
            .guesses
            .iter()
            .filter(|(at, _)| *at < self.now - NEW)
            .map(|(_, stays)| *stays)
            .collect();
        let is_known = stays.len() >= GUESSES;
        if !is_known {
            stays = stay(0..alone / GROUP);
        }
        stays.sort_by(f32::total_cmp);
        self.stays = part(&stays, 0.9) + if is_known { 0.0 } else { LEARNED };
        if is_known {
            // If it rises, that is more likely somebody else.
            self.least = self.least.min(self.stays);
            self.stays = self.stays.min(self.least + RISES);
        }
        let fresh = stay(levels.len() - OFTEN as usize / HOP / GROUP..levels.len());
        self.guesses.extend(fresh.into_iter().map(|stays| (self.now, stays)));
        let base = self.stays + self.doubt;
        if !stand_out(&levels, &|at| quiet.max(known[at] + base + MAY)) {
            return None;
        }
        let sound = self.echo.sound(&others, (self.now - from) as usize);
        recent(&sound).then(|| is_known && stand_out(&levels, &|at| quiet.max(known[at] + base + DOES)))
    }

    /// Nothing of its voice is in the air since `gone`: whether there is one all the same.
    fn is_somebody(&mut self, gone: i64) -> bool {
        let from = gone.max(self.now - ms(500));
        let heard = self.heard_in(from, self.now);
        let levels = self.echo.tones(&heard, SPEECH).levels(SPEECH);
        if self.loud == UNHEARD {
            self.loud = highest(&self.levels(self.begin.max(gone - LOOKED), gone));
        }
        let since = |at: usize| (from - gone + TAIL + (at * HOP + PIECE / 2) as i64) as f32 / RATE as f32;
        let bound = |at: usize| self.quiet.max(self.loud + 3.0 - FADES * since(at));
        let loud = levels
            .iter()
            .enumerate()
            .filter(|(at, level)| **level > bound(*at))
            .count();
        loud >= 10 && has_voice(&heard)
    }

    /// They speak: all they said until now.
    fn gives(&mut self, gone: i64) -> Goes {
        let from = (self.begin - ms(300)).max(self.now - PHRASE);
        let mut sound = self.heard_in(from, self.now);
        let (levels, known) = match self.late {
            Some(late) => {
                let moments = |from: i64| (self.since - from).max(0) as usize / HOP;
                let is_enough = moments(from.max(self.begin + late)) >= FEWEST;
                let apart = self.apart(from, late, ALL, if is_enough { moments(from) } else { usize::MAX });
                sound = self.echo.sound(&apart.others, sound.len());
                (apart.levels, apart.known)
            }
            None => {
                let levels = groups(&self.echo.tones(&sound, SPEECH));
                let nothing = vec![f32::NEG_INFINITY; levels.len()];
                (levels, nothing)
            }
        };
        let above = |at: usize| levels[at] - known[at] - self.stays;
        // Its own voice stands out as well now and then, but never for long.
        let all = 0..levels.len();
        let is_them: Vec<bool> = around(all.clone().map(|at| levels[at] > self.quiet && above(at) > MAY), 3);
        // Back to where they began.
        let mut first = levels.len();
        for at in all.clone().rev().filter(|at| is_them[*at]) {
            if first < levels.len() && first - at > GAP {
                break;
            }
            first = at;
        }
        let mut clear: Vec<f32> = (first..levels.len())
            .filter(|at| known[*at] > FAINTEST)
            .map(above)
            .collect();
        clear.sort_by(f32::total_cmp);
        let is_clear = clear.is_empty() || part(&clear, 0.3) > CLEAR;
        let start = from + (first * GROUP * HOP) as i64;
        if self.late.is_some() {
            // While they pause, what stays of its own voice would be heard.
            let goes_on = around(is_them.into_iter(), 1);
            hush(&mut sound, &goes_on, self.now.min(gone) - from);
        }
        let is_after = self.held.is_none() && !self.mouth.has_more() && start >= gone - TAIL;
        if is_after {
            self.state = State::Open;
            return Goes::After(whole(
                &sound[((start - BEFORE).max(gone - TAIL) - from).max(0) as usize..],
            ));
        }
        let sound = &sound[(start - BEFORE - from).max(0) as usize..];
        self.mouth.hold(true);
        self.mouth.wait(true);
        self.state = State::Over {
            quiet: 0,
            is_given: is_clear,
        };
        Goes::Over(if is_clear { whole(sound) } else { Vec::new() })
    }

    fn nothing(&mut self, length: i64) -> Goes {
        Goes::Nothing(self.room.noise(length as usize))
    }

    /// Tells what was heard since `from` apart. Its own voice was `alone` in the first moments.
    fn apart(&self, from: i64, late: i64, tones: Range<usize>, alone: usize) -> Apart {
        let moved = (late - EARLY as i64).max(0);
        let own = self.own_in(from - moved - LEAD as i64, self.now - moved);
        let (others, known) = self.echo.others(&own, &self.heard_in(from, self.now), tones, alone);
        let mut known = fading(groups(&known));
        let loud = highest(&known);
        known.iter_mut().for_each(|level| *level = level.max(loud - AUDIBLE));
        Apart {
            levels: groups(&others),
            others,
            known,
            loud,
        }
    }

    fn levels(&self, from: i64, to: i64) -> Vec<f32> {
        groups(&self.echo.tones(&self.heard_in(from, to), SPEECH))
    }

    /// Also in the lowest tones, which stay longest in a room and are no voice to anybody but the brain.
    fn is_quiet_for(&self, length: i64) -> bool {
        let last = self.heard_in(self.now - length, self.now);
        self.is_quiet_since(self.now - length) && !last.chunks(CHUNK / 2).any(|some| self.room.is_loud(some))
    }

    fn is_quiet_since(&self, from: i64) -> bool {
        let from = from.min(self.now - PIECE as i64);
        self.echo
            .tones(&self.heard_in(from, self.now), SPEECH)
            .levels(SPEECH)
            .iter()
            .all(|level| *level < self.quiet)
    }

    fn heard_in(&self, from: i64, to: i64) -> Vec<f32> {
        cut(&self.heard, self.now - self.heard.len() as i64, from, to)
    }

    fn own_in(&self, from: i64, to: i64) -> Vec<f32> {
        cut(&self.own, self.own_from, from, to)
    }
}

/// Its own voice, and whatever else was heard.
struct Apart {
    others: Tones,
    /// How loud that is, 24 ms at a time. And its own voice, which counts as no quieter than a part of the loudest.
    levels: Vec<f32>,
    known: Vec<f32>,
    loud: f32,
}

impl Drop for Ear {
    fn drop(&mut self) {
        self.mouth.hold(false);
        self.mouth.wait(false);
    }
}

/// `sound`, which begins at the place `at`, between two places: silence where there is none of it.
fn cut(sound: &[f32], at: i64, from: i64, to: i64) -> Vec<f32> {
    let mut part = vec![0.0; (to - from).max(0) as usize];
    let first = from.max(at);
    let last = to.min(at + sound.len() as i64);
    if first < last {
        let sound = &sound[(first - at) as usize..(last - at) as usize];
        part[(first - from) as usize..][..sound.len()].copy_from_slice(sound);
    }
    part
}

/// Keeps the last `length`, or up to twice as much.
fn forget(sound: &mut Vec<f32>, length: i64) {
    let length = length as usize;
    if sound.len() > 2 * length {
        sound.drain(..sound.len() - length);
    }
}

/// Whether at least `most` of the two before, of the two after and of itself are so.
fn around(these: impl Iterator<Item = bool>, most: usize) -> Vec<bool> {
    let these: Vec<bool> = these.collect();
    let near = |at: usize| &these[at.saturating_sub(2)..(at + 3).min(these.len())];
    (0..these.len())
        .map(|at| near(at).iter().filter(|is| **is).count() >= most)
        .collect()
}

/// Leaves of the first `length` samples only the groups that go on.
fn hush(sound: &mut [f32], goes_on: &[bool], length: i64) {
    let mut gain = 0.0_f32;
    for (at, sample) in sound.iter_mut().take(length.max(0) as usize).enumerate() {
        let goal = if goes_on.get(at / (GROUP * HOP)).is_none_or(|is| *is) {
            1.0
        } else {
            0.0
        };
        gain += (goal - gain).clamp(-1.0 / HOP as f32, 1.0 / HOP as f32);
        *sample *= gain;
    }
}

fn whole(sound: &[f32]) -> Vec<i16> {
    sound.iter().map(|sample| (sample * 32_768.0).round() as i16).collect()
}

/// How loud a voice would be, 24 ms at a time.
fn groups(tones: &Tones) -> Vec<f32> {
    tones
        .levels(SPEECH)
        .chunks_exact(GROUP)
        .map(|some| some.iter().sum::<f32>() / GROUP as f32)
        .collect()
}

/// No quieter than a room lets it be.
fn fading(mut levels: Vec<f32>) -> Vec<f32> {
    let mut last = f32::NEG_INFINITY;
    for level in &mut levels {
        last = level.max(last - FADE);
        *level = last;
    }
    levels
}

/// The one of `sorted` that is above such a part of them.
fn part(sorted: &[f32], part: f32) -> f32 {
    let at = (part * sorted.len() as f32) as usize;
    sorted.get(at).or(sorted.last()).copied().unwrap_or(UNHEARD)
}

fn highest(levels: &[f32]) -> f32 {
    let mut sorted = levels.to_vec();
    sorted.sort_by(f32::total_cmp);
    part(&sorted, 0.95)
}
