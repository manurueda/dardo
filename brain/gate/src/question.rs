//! What the user is asked or told about a line before it runs, in the language
//! they talk in: "Close this tab", «Pago 41,20 €».
//!
//! It says what will be different then, and never how: no key and no place on
//! the screen. Names come from the app on screen, so they always stand in
//! quotes.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::LazyLock;

use dardo_kernel::Platform;
use dardo_language::Texts;
use dardo_lines::apps::is_browser;
use dardo_lines::itself::names_a_file;
use dardo_lines::keys::LINE_BREAKS;
use dardo_lines::way::titles;
use dardo_lines::{Button, Command, Deed, Element, Hold, Verb, clean};
use dardo_protocol::Payment;
use dardo_text::text::{len, prefix};
use dardo_text::tongue::Tongue;
use regex::Regex;

use crate::agent::{join_continuations, names_a_choice};
use crate::buttons::{self, BUTTONS, Kind, Named};
use crate::combos::Combos;
use crate::deny::{destroys, normalize_for_deny, spelled_out, spells_command};
use crate::dont::{is_han_or_kana, is_hangul};
use crate::earlier::{Came, Earlier};
use crate::effect::{Effect, Effects};
use crate::fields::{is_mail, is_password, is_row, is_terminal, keeps_return, reader, sends_with_return, takes_text};
use crate::hidden::Hidden;
use crate::keys::{Held, is_delete_key, is_focus_key, keys_of};
use crate::linear::build;
use crate::payment::{costs_more_than_a_sum, paid_by};
use crate::sum::Money;
use crate::words::{amount, effects, is_for_a_message, only_words, what_goes};

pub(crate) const NAME_CHARS: usize = 40;
/// Of a name that is about money. They say yes to all of that.
const MONEY_CHARS: usize = 80;
const TEXT_CHARS: usize = 70;
/// Of what destroys something in a script, where each letter counts.
pub(crate) const SCRIPT_CHARS: usize = 200;
/// So much of what a line says of Dardo itself is enough to read which file that is, or who is to think.
const SAYS_WHICH: usize = 30;
/// So many letters have room on a card that counts down, which has three lines and ends in dots.
const TOLD_CHARS: usize = 120;

/// The gravest first.
const GRAVE: [Effect; 5] = [
    Effect::Pays,
    Effect::Deletes,
    Effect::Leaves,
    Effect::SignsIn,
    Effect::Sends,
];

/// For whoever has not said yet that the money may go: what to say.
pub fn to_pay(tongue: Tongue) -> String {
    let texts = tongue.texts();
    texts.asks.to_pay(&texts.writing.quoted(tongue.to_say().pays))
}

/// Before the question about a payment that can be the second one. `pressed`: see
/// [`AskedFor::with_a_payment`].
///
/// [`AskedFor::with_a_payment`]: crate::AskedFor::with_a_payment
pub(crate) fn may_be_paid(pressed: &str, texts: &Texts) -> String {
    match pressed {
        "" => texts.asks.may_be_paid_unnamed.into(),
        name => texts.asks.may_be_paid(&texts.writing.quoted(&short(name, NAME_CHARS))),
    }
}

/// The same of one that they wanted before, or that is paid as far as anybody knows. Of one that was refused there is
/// nothing to say.
pub(crate) fn paid_before(earlier: &Earlier, texts: &Texts) -> Option<String> {
    let pressed = earlier.button.as_ref().map_or("", Element::name);
    match (earlier.came, pressed) {
        (Came::Nothing, _) => None,
        (Came::Unknown, _) => Some(may_be_paid(pressed, texts)),
        (Came::Paid, "") => Some(texts.asks.seems_paid_unnamed.into()),
        (Came::Paid, name) => Some(texts.asks.seems_paid(&texts.writing.quoted(&short(name, NAME_CHARS)))),
    }
}

/// Before the question about what may run a script. `lines`: those in it that destroy something. They have read all of them,
/// and the card has to have room for the question.
pub(crate) fn may_run(lines: &str, texts: &Texts) -> String {
    texts.asks.may_run(&texts.writing.quoted(&short(lines, NAME_CHARS)))
}

/// What stands beside the sum on the card of a payment. `before`: the one that they said yes to. Where
/// there is none the whole question stands there, and that begins with the name of the `program`.
pub(crate) fn beside_the_sum(
    sum: Option<&str>,
    before: Option<&str>,
    program: Option<&str>,
    texts: &Texts,
) -> Option<String> {
    let says = &texts.payment;
    let before = before.filter(|before| sum != Some(before));
    let program = program.filter(|_| sum.is_some());
    Some(match (before, program) {
        (Some(before), Some(program)) => says.before_and_asked_by(before, program),
        (Some(before), None) => says.before(before),
        (None, Some(program)) => says.asked_by(program),
        (None, None) => return None,
    })
}

/// A line in its turn, and what is known about it.
pub(crate) struct Line<'a> {
    pub cmd: &'a Command,
    /// What it acts on, if anybody knows.
    pub on: Option<&'a Element>,
    /// What it may do, if anybody knows.
    pub does: Option<&'a Effects>,
    /// Of that, what made it a question.
    pub about: &'a Effects,
    /// Money may go out by it.
    pub costs: bool,
    /// The command that it runs, if it is one.
    pub runs: Option<&'a str>,
    /// Nothing runs it: it goes into a text that they keep.
    pub is_kept: bool,
    /// The same as a shell reads it, where something in it was hidden.
    pub reads: Option<&'a str>,
    /// Before it runs.
    pub held: &'a Held,
    pub platform: Platform,
    /// The one it goes to, by the name that it shows.
    pub app: Option<&'a str>,
    /// The same, when they do not see that it goes there.
    pub behind: Option<&'a str>,
    /// What waits there has a picture of their screen in it.
    pub shows_the_screen: bool,
    /// What the window in front shows, once somebody has asked for that.
    pub listed: &'a [Element],
    /// What they are told it in.
    pub texts: &'static Texts,
}

impl Line<'_> {
    pub(crate) fn in_words(&self) -> String {
        self.told(TEXT_CHARS)
    }

    /// The same for a card that counts down. Of a long text it has less, and so all of what becomes of that.
    pub(crate) fn in_few_words(&self) -> String {
        let mut all = (SAYS_WHICH..=TEXT_CHARS).rev().step_by(10).map(|most| self.told(most));
        let has_room = |words: &String| widths(words) <= TOLD_CHARS;
        all.find(has_room).unwrap_or_else(|| self.told(SAYS_WHICH))
    }

    /// `most`: of the text that it types.
    fn told(&self, most: usize) -> String {
        let (asks, words) = (&self.texts.asks, self.does_what(most));
        let Some(app) = self.behind else { return words };
        // To quit one names it already.
        match words == asks.quit(&short(app, NAME_CHARS)) {
            true => words,
            false => asks.in_place(&words, &self.name(app)),
        }
    }

    fn does_what(&self, most: usize) -> String {
        let asks = &self.texts.asks;
        // They have to read it, whatever key runs it.
        if let Some(text) = self.hidden() {
            return match self.runs {
                Some(_) if !self.is_kept => asks.run(&self.text(text, most)),
                _ => self.types(text, most),
            };
        }
        let line = self.runs.filter(|line| !clean(line).is_empty());
        // By the keys or a button. A command behind it they have to read before it runs.
        let only_sends = self.does.is_some_and(|does| does.iter().eq([&Effect::Sends]));
        let is_no_command = line.is_none() || self.on.is_some_and(|on| !is_terminal(on));
        if self.shows_the_screen && only_sends && is_no_command {
            return match self.on.and_then(reader) {
                Some(who) => asks.send_screen_to(&self.name(who)),
                None => asks.send_screen.into(),
            };
        }
        if let Some(words) = self.shortcut() {
            return words;
        }
        // In its windows. A line about a file of it is told like any other, and says which.
        if self.may(Effect::Itself) && self.on.is_some_and(Element::is_own) {
            return asks.in_dardo(&self.changes_itself(most));
        }
        if let Some(line) = line {
            // What names a file of it is a text like any other in a field that is no terminal.
            let is_ours = self.may(Effect::Itself) && names_a_file(line);
            let is_a_text = |on: &&Element| is_ours && is_written_in(on) && !is_terminal(on);
            let Some(field) = self.on.filter(is_a_text) else {
                return asks.run(&self.text(line, most));
            };
            let says_which = self.cmd.typed().is_some_and(names_a_file);
            // To send a message or to sign in is told as ever.
            if !says_which && !sends_with_return(field) && !is_password(field) {
                return self.types(&format!("…{}…", its_folder(line)), most);
            }
        }
        match &self.cmd.verb {
            Verb::Type(text) | Verb::Use(_, Deed::Type(text)) => self.types(text, most),
            Verb::Press(_) | Verb::Hold(Hold::Key(_)) => self.presses_a_key(),
            Verb::Open { name, .. } => asks.open(&self.name(&self.with_ours(name, NAME_CHARS))),
            Verb::Drag { .. } | Verb::Trace(_) => self.to_it(|it| asks.drop(it)),
            Verb::Click {
                button: Button::Right, ..
            } => self.to_it(|it| asks.open_menu(it)),
            Verb::Click { .. } | Verb::Double(_) | Verb::Use(_, Deed::Press) => self.presses(),
            // Its app may not say what is there, and the line does.
            Verb::Choose(way) => match self.on {
                Some(_) => self.presses(),
                None => asks.press(&self.name(titles(way).last().copied().unwrap_or(way))),
            },
            Verb::Hold(Hold::Mouse(_)) | Verb::Release(_) => self.presses(),
            _ => asks.go_on.into(),
        }
    }

    /// The ones that ask mean the same in nearly every app. A command of a menu does what its keys do.
    fn shortcut(&self) -> Option<String> {
        let means = |keys: BTreeSet<String>| {
            let asks = Combos::of(self.platform).asks(&keys)?;
            Some((keys, asks.does.unwrap_or_default()))
        };
        let of_command = self.on.and_then(|on| keys_of(self.cmd, on));
        let (keys, does) = self.held.chords(self.cmd).chain(of_command).find_map(means)?;
        Some(match () {
            () if does.contains(&Effect::Closes) => self.closes(&keys),
            () if does.contains(&Effect::Deletes) => self.deletes(&keys),
            () if does.contains(&Effect::Sends) => self.sends(),
            () => self.texts.asks.open_run.into(),
        })
    }

    fn closes(&self, keys: &BTreeSet<String>) -> String {
        let (has, is_mac) = (|key: &str| keys.contains(key), self.platform == Platform::Macos);
        let is_tab = (has("w") || has("control")) && !has("shift");
        let asks = &self.texts.asks;
        let closes = match self.app {
            Some(app) if has("q") => return asks.quit(&short(app, NAME_CHARS)),
            None if has("q") => asks.quit_this,
            _ if is_mac && has("option") => asks.close_windows,
            Some(app) if is_tab && is_browser(app) => asks.close_tab,
            _ => asks.close_window,
        };
        closes.into()
    }

    fn deletes(&self, keys: &BTreeSet<String>) -> String {
        let asks = &self.texts.asks;
        let deletes = match self.on {
            _ if self.app == Some("Finder") && keys.contains("shift") => asks.empty_trash,
            Some(field) if takes_text(field) => asks.delete_text,
            // A list has a name of its own, and what is selected in it another.
            Some(row) if is_row(row) && !row.name().is_empty() => return asks.delete(&self.name(row.name())),
            _ => asks.delete_selected,
        };
        deletes.into()
    }

    /// What is written goes out.
    fn sends(&self) -> String {
        let asks = &self.texts.asks;
        let Some(field) = self.on.filter(|on| is_written_in(on)) else {
            return asks.send_it.into();
        };
        if let Some(who) = reader(field) {
            return asks.send_message_to(&self.name(who));
        }
        let sends = match field.name() {
            _ if is_password(field) => asks.sign_in,
            _ if is_terminal(field) => asks.run_written,
            _ if is_mail(field) => asks.send_mail,
            name if keeps_return(field) || is_for_a_message(name) => asks.send_message,
            "" => asks.send_it,
            name => return asks.send_written(&self.name(name)),
        };
        sends.into()
    }

    fn types(&self, text: &str, most: usize) -> String {
        let asks = &self.texts.asks;
        // Whoever looks over their shoulder reads it, too.
        if self.on.is_some_and(is_password) {
            return asks.type_password.into();
        }
        let sends = self.cmd.presses_return() && self.may(Effect::Sends);
        match &*clean(text) {
            // As the key for it.
            "" if sends => return self.sends(),
            "" => return self.presses(),
            _ => {}
        }
        // They are asked about one that destroys something only where nothing runs it.
        let text = match self.reads.is_none() && destroys(text, self.platform) {
            true => self.texts.writing.quoted(&clean(&script(text, self.platform))),
            false => self.text(text, most),
        };
        let mut words = asks.types(&text);
        if let Some(name) = self.on.map(Element::name).filter(|name| !name.is_empty()) {
            words = asks.in_place(&words, &self.name(name));
        }
        if sends {
            words = asks.and_send(&words);
        }
        words
    }

    /// A switch says how it is now.
    fn changes_itself(&self, most: usize) -> String {
        let asks = &self.texts.asks;
        if let Verb::Type(text) = &self.cmd.verb {
            return self.types(text, most);
        }
        let Some(on) = self.on.filter(|on| !on.name().is_empty()) else {
            return asks.press_unnamed.into();
        };
        let it = self.name(on.name());
        match on.is_on() {
            Some(true) => asks.turn_off(&it),
            Some(false) => asks.turn_on(&it),
            None => asks.press(&it),
        }
    }

    /// It is for whatever has the keys.
    fn presses_a_key(&self) -> String {
        match self.on {
            _ if is_delete_key(self.cmd) => self.deletes(&self.held.with_line(self.cmd)),
            Some(field) if self.cmd.presses_return() && is_written_in(field) => self.sends(),
            _ if is_focus_key(self.cmd) => self.presses(),
            _ => self.texts.asks.shortcut.into(),
        }
    }

    fn presses(&self) -> String {
        let asks = &self.texts.asks;
        let Some(on) = self.on else { return self.unnamed() };
        if let Some(words) = self.does_by_name(on) {
            return words;
        }
        let words = match on.name() {
            "" if on.ancestor.is_empty() => self.unnamed(),
            "" => asks.press_near(&self.name(&on.ancestor)),
            name => asks.press(&self.name(name)),
        };
        let words = match &*on.dialog {
            "" => words,
            dialog => asks.in_place(&words, &self.name(dialog)),
        };
        // What only the window shows is on their card, and whoever cannot see that hears it.
        let is_new = |sum: &String| !self.listed.is_empty() && !words.contains(sum);
        match paid_by(on, self.listed).amount.filter(is_new) {
            Some(sum) => asks.for_amount(&sum, &words),
            None => words,
        }
    }

    /// What a button does whose name says only that. `None`: it says more, or
    /// nobody knows it.
    fn does_by_name(&self, on: &Element) -> Option<String> {
        let grave = |does: Effect| GRAVE.iter().position(|it| *it == does);
        let by_dialog = effects(&on.dialog);
        // What it is not taken for, the words around it do not make of it.
        let may_be_so = |does: &Effect| self.does.is_none_or(|it| it.is_empty() || it.contains(does));
        let is_so = |does: &Effect| by_dialog.contains(does) && may_be_so(does);
        let by_dialog = GRAVE.into_iter().find(is_so);

        let payment = paid_by(on, self.listed);
        if Money::of(on.name()).who().is_some() {
            return self.pays_them(&payment);
        }
        let name = only_words(on.name())?;
        let button: &Named = match named(&name) {
            // "Transfer" moves files, too.
            Some(own) if own.does == Effect::Pays && self.may(Effect::Sends) && !self.may(Effect::Pays) => return None,
            // "Send" in a dialog about a payment says too little.
            Some(own) if by_dialog.is_some_and(|other| grave(other) < grave(own.does)) => return None,
            Some(own) => own,
            // "OK" does what the dialog says.
            None if is_a_yes(&name) => BUTTONS.iter().find(|it| Some(it.does) == by_dialog)?,
            None => return None,
        };
        if button.does == Effect::Pays {
            if let Some(words) = self.pays_them(&payment) {
                return Some(words);
            }
            if payment.amount.is_none() && costs_more_than_a_sum(on) {
                return None;
            }
        }
        let about = match button.does {
            Effect::Deletes => what_goes(&on.dialog).map(|name| self.texts.writing.quoted(&short(name, NAME_CHARS))),
            Effect::Pays => payment.amount,
            _ => amount(on.name()).map(str::to_owned),
        };
        let kind = match button.is {
            Kind::Send if is_mail(on) => Kind::SendMail,
            kind => kind,
        };
        Some(kind.told(about.as_deref(), &self.texts.asks))
    }

    /// What it costs and who gets it, when both are known.
    fn pays_them(&self, Payment { amount, to, .. }: &Payment) -> Option<String> {
        let who = self.texts.writing.quoted(to.as_deref()?);
        Some(self.texts.asks.pay_to(amount.as_deref()?, &who))
    }

    /// Nobody knows what is there, only why they are asked.
    fn unnamed(&self) -> String {
        let asks = &self.texts.asks;
        let is_about = |effect| self.about.contains(&effect);
        let does = match () {
            () if is_about(Effect::Pays) => asks.may_pay,
            () if is_about(Effect::Deletes) => asks.may_delete,
            () if is_about(Effect::Sends) && self.cmd.presses_return() => asks.send_it,
            () if is_about(Effect::Sends) => asks.may_send,
            () if self.cmd.presses_return() => asks.confirm,
            () => asks.press_unnamed,
        };
        does.into()
    }

    fn may(&self, effect: Effect) -> bool {
        self.does.is_some_and(|does| does.contains(&effect))
    }

    /// `does`: what is done to it, by its name.
    fn to_it(&self, does: impl Fn(&str) -> String) -> String {
        match self.on.map(Element::name) {
            Some(name) if !name.is_empty() => does(&self.name(name)),
            _ => self.unnamed(),
        }
    }

    /// In its quotes, as all that is not in our words.
    fn name(&self, name: &str) -> String {
        let most = if self.costs { MONEY_CHARS } else { NAME_CHARS };
        self.texts.writing.quoted(&short(name, most))
    }

    /// What it types or runs, where letters of that are in codes. Nobody shows a password.
    pub(crate) fn hidden(&self) -> Option<&str> {
        let is_one = |text: &&str| self.reads.is_some() || spells_command(text);
        let text = self.runs.or(self.cmd.typed()).filter(is_one);
        text.filter(|_| !self.on.is_some_and(is_password))
    }

    /// What is typed, on one line, and no more than the `most` of it.
    fn text(&self, text: &str, most: usize) -> String {
        if let Some(reads) = self.reads {
            return self.texts.writing.quoted(&clean(reads));
        }
        if spells_command(text) {
            return self.texts.writing.quoted(&clean(&script(text, self.platform)));
        }
        let text = clean(&self.with_ours(text, most));
        self.texts.writing.quoted(&short(&text, most))
    }

    /// All of it, or its beginning and the last that it says of Dardo itself, when that would be cut off: they have to
    /// read what they say yes to.
    fn with_ours<'a>(&self, text: &'a str, most: usize) -> Cow<'a, str> {
        // The line break that runs it takes no room.
        let text = text.trim_end();
        let ours = from_the_last(text, |end| self.is_ours(end));
        // With the space between the two.
        let before = len(&clean(&text[..text.len() - ours.len()])) + 1;
        if ours.is_empty() || before + len(ours).min(SAYS_WHICH) <= most {
            return text.into();
        }
        let room = most.saturating_sub(len(ours) + 1);
        format!("{}…{ours}", prefix(&clean(text), room)).into()
    }

    /// It names a file of Dardo itself, or who is to think for it. In a chat "I let Dardo use my calendar" does neither.
    fn is_ours(&self, text: &str) -> bool {
        let may_choose = self.does.is_none_or(|does| does.contains(&Effect::Itself));
        names_a_file(text) || may_choose && names_a_choice(text, &normalize_for_deny(text))
    }
}

/// Whether the question about a script shows all that destroys something in it. Nobody says yes to more than they read.
pub(crate) fn shows_all(text: &str, platform: Platform) -> bool {
    let is_there = |line: &str| destroys(line, platform);
    join_continuations(text).split(LINE_BREAKS).any(is_there) && has_room(text, platform)
}

/// Whether it has room for all that [`script`] takes from a text.
pub(crate) fn has_room(text: &str, platform: Platform) -> bool {
    len(&script(text, platform)) <= SCRIPT_CHARS
}

/// The lines of a script that destroy something, or are about Dardo itself, whatever else is in it. Of a long one the way
/// there is left out. Those with letters in codes are there from end to end, and have the letters.
pub(crate) fn script(text: &str, platform: Platform) -> String {
    let has_codes = spells_command(text);
    // How a line reads that hides something.
    let read = |line: &str| {
        let read = Hidden::found(line, None).and_then(|hidden| hidden.reads);
        let read = read.or_else(|| has_codes.then(|| spelled_out(line.trim())));
        read.filter(|read| read != line.trim())
    };
    let is_told =
        |part: &str| destroys(part, platform) || names_a_file(part) || names_a_choice(part, &normalize_for_deny(part));
    let joined = join_continuations(text);
    let shown = joined.split(LINE_BREAKS).filter_map(|line| match read(line) {
        Some(read) => Some(read),
        None if !is_told(line) => None,
        None if len(line) <= TEXT_CHARS => Some(line.trim().into()),
        None => Some(from_the_first(line, &is_told).into()),
    });
    shown.collect::<Vec<_>>().join(" … ")
}

/// From the first one on that is in there.
fn from_the_first<'a>(text: &'a str, has_one: &impl Fn(&str) -> bool) -> &'a str {
    let ends: Vec<usize> = text.char_indices().map(|(at, c)| at + c.len_utf8()).collect();
    let first = ends.partition_point(|end| !has_one(&text[..*end]));
    let until = ends.get(first).map_or(text, |end| &text[..*end]);
    let from = &text[until.len() - from_the_last(until, has_one).len()..];
    if has_one(from) { from } else { text }
}

/// From the last one on that is in there. Whatever has one has it as well with more before it, so it is looked for by
/// halves.
fn from_the_last(text: &str, has_one: impl Fn(&str) -> bool) -> &str {
    let starts: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let after = starts.partition_point(|at| has_one(&text[*at..]));
    after.checked_sub(1).map_or("", |last| &text[starts[last]..])
}

/// Of a whole typed line no more than the path of that folder: the rest can be of another field, and a password.
fn its_folder(line: &str) -> &str {
    let file = from_the_last(line, names_a_file);
    let mut paths = (1..=len(file)).map(|most| prefix(file, most));
    paths.find(|path| names_a_file(path)).unwrap_or_default()
}

/// On a PC a chat may be written in a document.
fn is_written_in(element: &Element) -> bool {
    takes_text(element) || keeps_return(element)
}

/// What a button does that is called just so, as [`only_words`] writes it.
pub(crate) fn named(name: &str) -> Option<&'static Named> {
    static NAMED: LazyLock<Vec<Regex>> = LazyLock::new(|| BUTTONS.iter().map(|it| whole(it.names)).collect());
    let at = NAMED.iter().position(|names| names.is_match(name))?;
    Some(&BUTTONS[at])
}

/// It says yes to what stands beside it, and nothing else.
pub(crate) fn is_a_yes(name: &str) -> bool {
    static AGREES: LazyLock<Regex> = LazyLock::new(|| whole(buttons::AGREES));
    AGREES.is_match(name)
}

/// The whole name is one of these, with a yes before it or a "now" behind it.
fn whole(names: &str) -> Regex {
    let (yes, now) = (buttons::BEFORE_IT, buttons::AFTER_IT);
    build(&format!("^(?:(?:{yes}) )?(?:{names})(?: (?:{now}))*$"))
}

/// Those of Chinese, Japanese and Korean are as wide as two.
fn widths(words: &str) -> usize {
    let is_wide = |letter| is_han_or_kana(letter) || is_hangul(letter);
    words.chars().map(|letter| if is_wide(letter) { 2 } else { 1 }).sum()
}

pub(crate) fn short(text: &str, most: usize) -> String {
    let cut = prefix(text, most);
    let more = if cut.len() < text.len() { "…" } else { "" };
    format!("{cut}{more}")
}

#[cfg(test)]
mod tests {
    use dardo_lines::itself;

    use super::*;
    use crate::testing::{element, line, line_on, typed};

    static NOTHING: Effects = Effects::new();

    /// In English and in Spanish.
    fn said(line: Line) -> [String; 2] {
        let texts = [Tongue::ENGLISH, Tongue::SPANISH].map(Tongue::texts);
        texts.map(|texts| Line { texts, ..line }.in_words())
    }

    fn on<'a>(cmd: &'a Command, on: Option<&'a Element>, does: &'a Effects, held: &'a Held) -> Line<'a> {
        Line {
            cmd,
            on,
            does: Some(does),
            about: does,
            costs: false,
            runs: None,
            is_kept: false,
            reads: None,
            held,
            platform: Platform::Macos,
            app: None,
            behind: None,
            shows_the_screen: false,
            listed: &[],
            texts: Tongue::default().texts(),
        }
    }

    #[test]
    fn a_change_in_dardo_is_told_as_one() {
        let own = |role: &str, name: &str, value: &str| Element {
            value: value.into(),
            app: itself::BUNDLE.into(),
            ..element(role, name)
        };
        let does = [Effect::Itself].into();
        for (text, at, english, spanish) in [
            (
                "click 5 5",
                own("AXCheckBox", "Ask me before it sends, deletes or closes", "1"),
                "Turn off “Ask me before it sends, deletes or close…” in Dardo",
                "Desactivo «Ask me before it sends, deletes or close…» en Dardo",
            ),
            (
                "press space",
                own("AXCheckBox", "Record my voice", "0"),
                "Turn on “Record my voice” in Dardo",
                "Activo «Record my voice» en Dardo",
            ),
            (
                "click 5 5",
                own("AXButton", "Delete", ""),
                "Press “Delete” in Dardo",
                "Pulso «Delete» en Dardo",
            ),
            (
                "press return",
                own("AXTextField", "Add a word", "Zalando"),
                "Press “Add a word” in Dardo",
                "Pulso «Add a word» en Dardo",
            ),
            (
                "type \"Zalando\\n\"",
                own("AXTextField", "Add a word", ""),
                "Type “Zalando” in “Add a word” in Dardo",
                "Escribo «Zalando» en «Add a word» en Dardo",
            ),
            (
                "type \"~/.dardo\"",
                own("AXTextField", "Search", ""),
                "Type “~/.dardo” in “Search” in Dardo",
                "Escribo «~/.dardo» en «Search» en Dardo",
            ),
            (
                "click 5 5",
                own("AXUnknown", "", ""),
                "Press something without a name in Dardo",
                "Pulso algo que no tiene nombre en Dardo",
            ),
        ] {
            let (cmd, held) = (line(text), Held::default());
            assert_eq!(said(on(&cmd, Some(&at), &does, &held)), [english, spanish], "{text}");
        }
    }

    #[test]
    fn a_line_about_a_file_of_dardo_is_told_like_any_other() {
        let terminal = element("AXTextArea", "Terminal 1, zsh");
        let (does, held) = ([Effect::Itself].into(), Held::default());
        for (text, runs, english, spanish) in [
            (
                "open \"~/.config/dardo\"",
                None,
                "Open “~/.config/dardo”",
                "Abro «~/.config/dardo»",
            ),
            (
                "type \"nano ~/.dardo\"",
                None,
                "Type “nano ~/.dardo” in “Terminal 1, zsh”",
                "Escribo «nano ~/.dardo» en «Terminal 1, zsh»",
            ),
            (
                "press return",
                Some("nano ~/.dardo"),
                "Run “nano ~/.dardo”",
                "Ejecuto «nano ~/.dardo»",
            ),
        ] {
            let cmd = line(text);
            let line = Line {
                runs,
                ..on(&cmd, Some(&terminal), &does, &held)
            };
            assert_eq!(said(line), [english, spanish], "{text}");
        }
    }

    /// It is no command there. What else was typed may be a password for another field, and nobody reads that.
    #[test]
    fn in_a_field_that_is_no_terminal_it_is_a_text() {
        const WRITES: &str = "type \"See ~/.config/dardo/config.toml\\n\"";
        let [message, note] = ["Message", "Note"].map(|name| element("AXTextArea", name));
        let folder = element("AXTextField", "Go to the folder");
        let password = element("AXSecureTextField", "Password");
        let sends = Effects::from([Effect::Itself, Effect::Sends]);
        let stays = Effects::from([Effect::Itself]);
        for (text, field, does, english, spanish) in [
            (
                WRITES,
                &message,
                &sends,
                "Type “See ~/.config/dardo/config.toml” in “Message” and send it",
                "Escribo «See ~/.config/dardo/config.toml» en «Message» y lo envío",
            ),
            (
                WRITES,
                &note,
                &stays,
                "Type “See ~/.config/dardo/config.toml” in “Note”",
                "Escribo «See ~/.config/dardo/config.toml» en «Note»",
            ),
            ("press return", &message, &sends, "Send the message", "Envío el mensaje"),
            ("press return", &password, &stays, "Sign in", "Inicio sesión"),
            (
                "press return",
                &note,
                &stays,
                "Type “….config/dardo…” in “Note”",
                "Escribo «….config/dardo…» en «Note»",
            ),
            (
                "press return",
                &folder,
                &sends,
                "Type “….config/dardo…” in “Go to the folder” and send it",
                "Escribo «….config/dardo…» en «Go to the folder» y lo envío",
            ),
        ] {
            let (cmd, held) = (line(text), Held::default());
            let line = Line {
                runs: Some("hunter2See ~/.config/dardo/config.toml"),
                ..on(&cmd, Some(field), does, &held)
            };
            assert_eq!(said(line), [english, spanish], "{text} in {field:?}");
        }
    }

    /// However far back it stands.
    #[test]
    fn a_cut_leaves_the_file_of_dardo_to_read() {
        let (does, held, x) = ([Effect::Itself].into(), Held::default(), "x".repeat(300));
        for (cmd, words) in [
            (
                line("open \"/home/ada/Library/Application Support/Dardo/settings.json\""),
                "Open “…Application Support/Dardo/settings.json”".to_owned(),
            ),
            (
                typed(&format!("echo {x} > ~/.dardo/notes.txt")),
                format!("Type “echo {}….dardo/notes.txt”", &x[..48]),
            ),
            (
                typed(&format!("nano {x} ~/.dardo/notes.txt {x}")),
                format!("Type “….dardo/notes.txt {}…”", &x[..52]),
            ),
        ] {
            assert_eq!(said(on(&cmd, None, &does, &held))[0], words);
        }
    }

    #[test]
    fn a_shortcut_is_told_by_what_it_does() {
        let (row, list) = (element("AXRow", "Factura luz.pdf"), element("AXOutline", "list view"));
        let field = element("AXTextArea", "Note");
        let mac = Platform::Macos;
        for (keys, platform, app, at, english, spanish) in [
            ("cmd+w", mac, "Safari", None, "Close this tab", "Cierro esta pestaña"),
            ("cmd+w", mac, "Finder", None, "Close the window", "Cierro la ventana"),
            ("cmd+w", mac, "", None, "Close the window", "Cierro la ventana"),
            (
                "cmd+shift+w",
                mac,
                "Google Chrome",
                None,
                "Close the window",
                "Cierro la ventana",
            ),
            (
                "cmd+option+w",
                mac,
                "Finder",
                None,
                "Close all windows",
                "Cierro todas las ventanas",
            ),
            ("cmd+q", mac, "Safari", None, "Quit Safari", "Cierro Safari"),
            ("cmd+q", mac, "", None, "Quit this app", "Cierro esta app"),
            (
                "cmd+delete",
                mac,
                "Finder",
                None,
                "Delete what is selected",
                "Borro lo seleccionado",
            ),
            (
                "cmd+delete",
                mac,
                "Finder",
                Some(&list),
                "Delete what is selected",
                "Borro lo seleccionado",
            ),
            (
                "cmd+delete",
                mac,
                "Finder",
                Some(&row),
                "Delete “Factura luz.pdf”",
                "Borro «Factura luz.pdf»",
            ),
            (
                "delete",
                mac,
                "Mail",
                Some(&row),
                "Delete “Factura luz.pdf”",
                "Borro «Factura luz.pdf»",
            ),
            (
                "cmd+delete",
                mac,
                "Notes",
                Some(&field),
                "Delete the text",
                "Borro el texto",
            ),
            (
                "cmd+shift+delete",
                mac,
                "Finder",
                Some(&row),
                "Empty the trash",
                "Vacío la papelera",
            ),
            ("cmd+shift+d", mac, "Mail", None, "Send it", "Lo envío"),
            (
                "cmd+k",
                mac,
                "Slack",
                None,
                "Use a keyboard shortcut",
                "Uso un atajo de teclado",
            ),
            (
                "ctrl+w",
                Platform::Windows,
                "Firefox",
                None,
                "Close this tab",
                "Cierro esta pestaña",
            ),
            (
                "alt+f4",
                Platform::Windows,
                "Firefox",
                None,
                "Close the window",
                "Cierro la ventana",
            ),
            (
                "win+r",
                Platform::Windows,
                "",
                None,
                "Open the Run box",
                "Abro la ventana Ejecutar",
            ),
        ] {
            let (cmd, held) = (line(&format!("press {keys}")), Held::default());
            let line = Line {
                platform,
                app: Some(app).filter(|app| !app.is_empty()),
                ..on(&cmd, at, &NOTHING, &held)
            };
            assert_eq!(said(line), [english, spanish], "{keys} in {app:?}");
        }
    }

    /// It happens behind their windows, where the arrow cannot point.
    #[test]
    fn what_they_do_not_see_is_told_with_the_name_of_its_app() {
        let field = element("AXTextArea", "Message");
        let button = element("AXButton", "Delete");
        for (text, at, english, spanish) in [
            ("press cmd+q", None, "Quit Chat", "Cierro Chat"),
            (
                "press cmd+w",
                None,
                "Close the window in “Chat”",
                "Cierro la ventana en «Chat»",
            ),
            ("click 5 5", Some(&button), "Delete it in “Chat”", "Lo borro en «Chat»"),
            (
                "type \"late\"",
                Some(&field),
                "Type “late” in “Message” in “Chat”",
                "Escribo «late» en «Message» en «Chat»",
            ),
        ] {
            let (cmd, held) = (line(text), Held::default());
            let line = Line {
                app: Some("Chat"),
                behind: Some("Chat"),
                ..on(&cmd, at, &NOTHING, &held)
            };
            assert_eq!(said(line), [english, spanish], "{text}");
        }
    }

    #[test]
    fn a_sum_that_only_the_window_shows_is_told_too() {
        let total = Element {
            value: "Total: 18,40 €".into(),
            ..element("AXStaticText", "")
        };
        for (name, english, spanish) in [
            ("Pay now", "Pay 18,40 €", "Pago 18,40 €"),
            ("Place order", "Pay 18,40 €", "Pago 18,40 €"),
            (
                "Zahlungspflichtig bestellen",
                "Press “Zahlungspflichtig bestellen” for 18,40 €",
                "Pulso «Zahlungspflichtig bestellen» por 18,40 €",
            ),
        ] {
            let button = element("AXButton", name);
            let listed = [total.clone(), button.clone()];
            let (cmd, held) = (line("click 5 5"), Held::default());
            let line = Line {
                listed: &listed,
                ..on(&cmd, Some(&button), &NOTHING, &held)
            };
            assert_eq!(said(line), [english, spanish], "{name}");
        }
    }

    #[test]
    fn a_command_of_a_menu_is_told_by_its_keys_or_by_its_name() {
        let command = |title: &str, keys: &str| Element {
            keys: keys.into(),
            ..element("AXMenuItem", title)
        };
        let quit = command("Safari beenden", "cmd+q");
        let bin = command("In den Papierkorb legen", "cmd+backspace");
        let empty = command("Papierkorb leeren…", "cmd+shift+backspace");
        for (way, app, at, english, spanish) in [
            (
                "Safari > Safari beenden",
                "Safari",
                Some(quit),
                "Quit Safari",
                "Cierro Safari",
            ),
            (
                "Ablage > In den Papierkorb legen",
                "Finder",
                Some(bin),
                "Delete what is selected",
                "Borro lo seleccionado",
            ),
            (
                "Finder > Papierkorb leeren…",
                "Finder",
                Some(empty),
                "Empty the trash",
                "Vacío la papelera",
            ),
            (
                "Ablage > Löschen",
                "Mail",
                Some(command("Löschen", "")),
                "Press “Löschen”",
                "Pulso «Löschen»",
            ),
            ("File > Print…", "Mail", None, "Press “Print…”", "Pulso «Print…»"),
        ] {
            let (cmd, held) = (line(&format!("choose \"{way}\"")), Held::default());
            let line = Line {
                app: Some(app),
                ..on(&cmd, at.as_ref(), &NOTHING, &held)
            };
            assert_eq!(said(line), [english, spanish], "{way}");
        }
    }

    #[test]
    fn a_shortcut_of_a_key_already_down_is_one_too() {
        let held: Held = ["cmd"].iter().collect();
        for (text, english) in [("press w", "Close the window"), ("type \"w\"", "Close the window")] {
            assert_eq!(said(on(&line(text), None, &NOTHING, &held))[0], english, "{text}");
        }
    }

    #[test]
    fn what_is_written_is_told_by_where_it_goes() {
        let sends = Effects::from([Effect::Sends]);
        let of = |app: &str, element: Element| Element {
            app: app.into(),
            ..element
        };
        let new_mail = Element {
            dialog: "New Message".into(),
            ..element("AXTextField", "To")
        };
        for (field, english, spanish) in [
            (
                element("AXTextArea", "iMessage"),
                "Send the message",
                "Envío el mensaje",
            ),
            (
                element("AXTextField", "Mensaje"),
                "Send the message",
                "Envío el mensaje",
            ),
            (
                element("AXTextArea", "Ask anything"),
                "Send the message",
                "Envío el mensaje",
            ),
            (
                element("AXTextArea", "Message to Ana"),
                "Send the message to “Ana”",
                "Envío el mensaje a «Ana»",
            ),
            (
                element("AXTextArea", "Enviar mensaje a @Ana"),
                "Send the message to “@Ana”",
                "Envío el mensaje a «@Ana»",
            ),
            (
                element("AXTextArea", "Message #general"),
                "Send the message to “#general”",
                "Envío el mensaje a «#general»",
            ),
            (
                element("AXTextArea", "Message Body"),
                "Send the mail",
                "Envío el correo",
            ),
            (new_mail, "Send the mail", "Envío el correo"),
            (
                of("com.apple.Terminal", element("AXTextArea", "")),
                "Run the command",
                "Ejecuto el comando",
            ),
            (
                element("AXTextArea", "Terminal 1, zsh"),
                "Run the command",
                "Ejecuto el comando",
            ),
            (
                element("AXTextField", "Project name"),
                "Send what is in “Project name”",
                "Envío lo escrito en «Project name»",
            ),
            (element("AXTextField", ""), "Send it", "Lo envío"),
            (element("AXSecureTextField", "Password"), "Sign in", "Inicio sesión"),
        ] {
            for keys in ["press return", "press cmd+return"] {
                let (cmd, held) = (line(keys), Held::default());
                assert_eq!(
                    said(on(&cmd, Some(&field), &sends, &held)),
                    [english, spanish],
                    "{field:?}"
                );
            }
        }
        let (cmd, held) = (line("press return"), Held::default());
        assert_eq!(said(on(&cmd, None, &sends, &held)), ["Send it", "Lo envío"]);
    }

    /// All that is open is in it: whoever only reads "the message" says yes to something else.
    #[test]
    fn a_picture_of_the_screen_is_told_as_one() {
        let (ana, send) = (element("AXTextArea", "Message to Ana"), element("AXButton", "Send"));
        let terminal = element("AXTextArea", "Terminal 1, zsh");
        let sends = Effects::from([Effect::Sends]);
        let pays = Effects::from([Effect::Pays, Effect::Sends]);
        let to_ana = [
            "Send a picture of your screen to “Ana”",
            "Envío una captura de tu pantalla a «Ana»",
        ];
        let to_somebody = ["Send a picture of your screen", "Envío una captura de tu pantalla"];
        for (text, field, does, runs, words) in [
            ("press return", Some(&ana), &sends, None, to_ana),
            ("press cmd+return", Some(&ana), &sends, None, to_ana),
            ("press return", Some(&ana), &sends, Some("Look at this"), to_ana),
            ("click 5 5", Some(&send), &sends, None, to_somebody),
            ("press return", None, &sends, None, to_somebody),
            ("press return", Some(&terminal), &sends, None, to_somebody),
            // What runs is the graver thing, and so is what costs.
            (
                "press return",
                Some(&terminal),
                &sends,
                Some("make clean"),
                ["Run “make clean”", "Ejecuto «make clean»"],
            ),
            ("click 5 5", Some(&send), &pays, None, ["Send it", "Lo envío"]),
        ] {
            let (cmd, held) = (line(text), Held::default());
            let line = Line {
                shows_the_screen: true,
                runs,
                ..on(&cmd, field, does, &held)
            };
            assert_eq!(said(line), words, "{text} on {field:?}");
        }
    }

    #[test]
    fn a_text_is_told_as_it_is_and_a_password_is_not() {
        let sends = Effects::from([Effect::Sends]);
        let message = element("AXTextArea", "Message");
        let secret = element("AXSecureTextField", "Code");
        for (text, field, english, spanish) in [
            ("type \"hola\"", None, "Type “hola”", "Escribo «hola»"),
            (
                "type \"On my way\"",
                Some(&message),
                "Type “On my way” in “Message”",
                "Escribo «On my way» en «Message»",
            ),
            (
                "type \"On my way\\n\"",
                Some(&message),
                "Type “On my way” in “Message” and send it",
                "Escribo «On my way» en «Message» y lo envío",
            ),
            // As the key for it.
            ("type \"\\n\"", Some(&message), "Send the message", "Envío el mensaje"),
            (
                "type \"hunter2\"",
                Some(&secret),
                "Type your password",
                "Escribo tu contraseña",
            ),
        ] {
            let (cmd, held) = (line(text), Held::default());
            assert_eq!(said(on(&cmd, field, &sends, &held)), [english, spanish], "{text}");
        }
        let long = Command::new(Verb::Type("x".repeat(200)));
        let held = Held::default();
        let words = said(on(&long, None, &sends, &held));
        assert_eq!(words[0], format!("Type “{}…”", "x".repeat(70)));
    }

    /// The card that counts down has three lines for it, and dots for the rest: who gets it may not be in that.
    #[test]
    fn a_long_text_leaves_room_for_what_becomes_of_it() {
        let (sends, held) = (Effects::from([Effect::Sends]), Held::default());
        let told = |text: &str, name: &str, tongue: Tongue| {
            let (cmd, field) = (typed(&format!("{text}\n")), element("AXTextArea", name));
            let line = Line {
                app: Some("Messages"),
                behind: Some("Messages"),
                texts: tongue.texts(),
                ..on(&cmd, Some(&field), &sends, &held)
            };
            [line.in_few_words(), line.in_words()]
        };
        let club = "Message to Ada, Grace and Theo of the club";
        let late = "I will be late, because the train has stopped and nobody here can say when it goes on";
        let end = "…” in “Message to Ada, Grace and Theo of the cl…” and send it in “Messages”";
        let [few, all] = told(late, club, Tongue::ENGLISH);
        assert!(
            few.starts_with("Type “I will be late, bec") && few.ends_with(end),
            "{few}"
        );
        assert!(len(&few) <= 120, "{few}");
        assert!(
            all.contains("the train has stopped and nobody here"),
            "a question has room for more: {all}"
        );
        assert!(len(&told(late, club, Tongue::SPANISH)[0]) <= 120);
        // Its letters are twice as wide.
        let [few, _] = told(&"我们晚点到".repeat(20), "Message", Tongue::ENGLISH);
        assert_eq!(few.matches('我').count(), 6, "{few}");
        let [few, all] = told("Llego tarde.", "Message", Tongue::SPANISH);
        assert_eq!(few, all);
    }

    #[test]
    fn a_button_is_told_by_what_it_does_when_its_name_says_nothing_else() {
        for (name, dialog, english, spanish) in [
            ("Send", "", "Send it", "Lo envío"),
            ("Enviar \u{202a}(⌘Enter)\u{202c}", "", "Send it", "Lo envío"),
            ("Send", "New Message", "Send the mail", "Envío el correo"),
            ("Enviar mensaje", "", "Send the message", "Envío el mensaje"),
            ("Publicar", "", "Publish it", "Lo publico"),
            ("Pay $41.20", "", "Pay $41.20", "Pago $41.20"),
            ("Pagar 63,40 €", "", "Pay 63,40 €", "Pago 63,40 €"),
            ("Pagar 1.250,00 €", "", "Pay 1.250,00 €", "Pago 1.250,00 €"),
            ("Pay now", "", "Make the payment", "Hago el pago"),
            ("Pay", "Total: $41.20", "Pay $41.20", "Pago $41.20"),
            (
                "Pay",
                "$39.00 and $2.20 of taxes",
                "Press “Pay” in “$39.00 and $2.20 of taxes”",
                "Pulso «Pay» en «$39.00 and $2.20 of taxes»",
            ),
            (
                "Pagar 3 plazos de 20 €",
                "",
                "Press “Pagar 3 plazos de 20 €”",
                "Pulso «Pagar 3 plazos de 20 €»",
            ),
            ("Comprar", "", "Buy it", "Lo compro"),
            ("Place your order", "", "Place the order", "Hago el pedido"),
            ("Order", "", "Place the order", "Hago el pedido"),
            ("Order €3.50", "", "Pay €3.50", "Pago €3.50"),
            ("Enviar dinero", "", "Send the money", "Envío el dinero"),
            ("Enviar 20 €", "", "Send 20 €", "Envío 20 €"),
            ("Delete", "", "Delete it", "Lo borro"),
            ("Sí, eliminar", "", "Delete it", "Lo borro"),
            ("Remove", "", "Remove it", "Lo quito"),
            ("Remove", "Remove “Ana” from the group?", "Remove “Ana”", "Quito «Ana»"),
            ("Delete", "Delete Report 12?", "Delete “Report 12”", "Borro «Report 12»"),
            (
                "Move to Trash",
                "Move “a.pdf” to the Trash?",
                "Delete “a.pdf”",
                "Borro «a.pdf»",
            ),
            ("Delete", "Delete it?", "Delete it", "Lo borro"),
            ("Vaciar papelera", "", "Empty the trash", "Vacío la papelera"),
            ("Iniciar sesión", "", "Sign in", "Inicio sesión"),
            ("Unsubscribe", "", "End the subscription", "Te doy de baja"),
            // They agree to what the dialog says.
            ("OK", "¿Eliminar “a.pdf”?", "Delete “a.pdf”", "Borro «a.pdf»"),
            ("Confirm", "Pay €20 to Ana", "Pay €20 to “Ana”", "Pago €20 a «Ana»"),
            (
                "Pagar",
                "¿Pagar 41,20 € a Café del Puerto?",
                "Pay 41,20 € to “Café del Puerto”",
                "Pago 41,20 € a «Café del Puerto»",
            ),
            ("Pay $5 to Ana", "", "Pay $5 to “Ana”", "Pago $5 a «Ana»"),
            ("Send $5 to Ana", "", "Pay $5 to “Ana”", "Pago $5 a «Ana»"),
            ("Continuar", "Send without a subject?", "Send it", "Lo envío"),
        ] {
            let button = Element {
                dialog: dialog.into(),
                ..element("AXButton", name)
            };
            for text in ["click 5 5", "press space", "press return", "double 5 5"] {
                let (cmd, held) = (line(text), Held::default());
                let line = on(&cmd, Some(&button), &NOTHING, &held);
                assert_eq!(said(line), [english, spanish], "{text} on {name} in {dialog}");
            }
        }
    }

    #[test]
    fn a_name_that_says_more_is_read_out() {
        for (name, dialog, english, spanish) in [
            ("Archive", "", "Press “Archive”", "Pulso «Archive»"),
            (
                "Eliminar cuenta",
                "",
                "Press “Eliminar cuenta”",
                "Pulso «Eliminar cuenta»",
            ),
            (
                "Pay $5 to continue",
                "",
                "Press “Pay $5 to continue”",
                "Pulso «Pay $5 to continue»",
            ),
            ("Sell", "", "Press “Sell”", "Pulso «Sell»"),
            ("Rent HD $3.99", "", "Press “Rent HD $3.99”", "Pulso «Rent HD $3.99»"),
            ("Payment", "", "Press “Payment”", "Pulso «Payment»"),
            ("Cancel order", "", "Press “Cancel order”", "Pulso «Cancel order»"),
            // More is asked before it does anything.
            ("Delete…", "", "Press “Delete…”", "Pulso «Delete…»"),
            // A folder is called that, too.
            ("Trash", "", "Press “Trash”", "Pulso «Trash»"),
            // Nothing says what it agrees to.
            ("Confirmar", "", "Press “Confirmar”", "Pulso «Confirmar»"),
            (
                "Send",
                "Pay €20 to Ana",
                "Press “Send” in “Pay €20 to Ana”",
                "Pulso «Send» en «Pay €20 to Ana»",
            ),
        ] {
            let button = Element {
                dialog: dialog.into(),
                ..element("AXButton", name)
            };
            let (cmd, held) = (line("click 5 5"), Held::default());
            let line = on(&cmd, Some(&button), &NOTHING, &held);
            assert_eq!(said(line), [english, spanish], "{name} in {dialog}");
        }
        let own = element("AXButton", "Archive");
        let (cmd, held) = (line_on("press #1", &own), Held::default());
        assert_eq!(said(on(&cmd, Some(&own), &NOTHING, &held))[1], "Pulso «Archive»");
        // It moves money, or a file.
        let transfer = element("AXButton", "Transfer");
        for (does, english) in [(Effect::Pays, "Send the money"), (Effect::Sends, "Press “Transfer”")] {
            let does = [does].into();
            assert_eq!(said(on(&cmd, Some(&transfer), &does, &held))[0], english);
        }
    }

    #[test]
    fn what_nobody_can_name_is_told_by_what_they_asked_for() {
        use Effect::{Deletes, Pays, Sends};
        for (does, text, english, spanish) in [
            (
                &[][..],
                "click 5 5",
                "Press something without a name",
                "Pulso algo que no tiene nombre",
            ),
            (
                &[Sends],
                "click 5 5",
                "Press something that may send",
                "Pulso algo que quizá envíe",
            ),
            (
                &[Sends, Pays],
                "click 5 5",
                "Press something that may pay",
                "Pulso algo que quizá pague",
            ),
            (
                &[Deletes],
                "press return",
                "Press something that may delete",
                "Pulso algo que quizá borre",
            ),
        ] {
            let (cmd, held, does) = (line(text), Held::default(), does.iter().copied().collect());
            assert_eq!(
                said(on(&cmd, None, &does, &held)),
                [english, spanish],
                "{text} {does:?}"
            );
        }
        let icon = Element {
            ancestor: "Message actions".into(),
            ..element("AXButton", "")
        };
        let (cmd, held) = (line("click 5 5"), Held::default());
        let words = said(on(&cmd, Some(&icon), &NOTHING, &held));
        assert_eq!(
            words,
            [
                "Press something in “Message actions”",
                "Pulso algo de «Message actions»"
            ]
        );
    }

    #[test]
    fn the_other_lines_have_their_words_too() {
        let bin = element("AXButton", "Bin");
        for (text, english, spanish) in [
            ("rightclick 5 5", "Open the menu of “Bin”", "Abro el menú de «Bin»"),
            ("drag 1 1 5 5", "Drop it on “Bin”", "Lo suelto en «Bin»"),
            ("release mouse", "Press “Bin”", "Pulso «Bin»"),
            ("open \"Mail\"", "Open “Mail”", "Abro «Mail»"),
        ] {
            let (cmd, held) = (line(text), Held::default());
            assert_eq!(
                said(on(&cmd, Some(&bin), &NOTHING, &held)),
                [english, spanish],
                "{text}"
            );
        }
    }

    #[test]
    fn a_name_is_short_and_cannot_pass_for_words_of_ours() {
        let press = |name: &str| {
            let (button, cmd, held) = (element("AXButton", name), line("click 5 5"), Held::default());
            said(on(&cmd, Some(&button), &NOTHING, &held))[1].clone()
        };
        assert_eq!(press(&"x".repeat(200)), format!("Pulso «{}…»", "x".repeat(40)));
        assert_eq!(press("Cancel» y nada más"), "Pulso «Cancel' y nada más»");
    }
}
