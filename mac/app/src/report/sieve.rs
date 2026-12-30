//! What everybody may read of a text that has to do with them. Dardo writes a name in quotes. A model that tells what
//! went wrong is asked to write none, and one of which it did not think has a capital, or stands where their things are:
//! in what they said, in what was written, on what was clicked. A secret in small words of its own nobody finds here, so
//! they read the page before they send it.

use std::collections::BTreeSet;
use std::iter::zip;
use std::sync::LazyLock;

use dardo_data::without;
use dardo_kernel::redact::redact;
use dardo_language::writing::without_quotes;
use dardo_protocol::brain::Order;
use dardo_text::pattern::{Pattern, group};
use dardo_text::text::squash;
use dardo_text::unicode::lower_without_marks;

/// In the place of a name, and of a text that was written.
pub(super) const HIDDEN: &str = "\"…\"";
/// So many words in a row are what they said, and not only what one has to say of it.
const IN_A_ROW: usize = 5;

/// In the marks of a line, of a program or of what a model writes. Those of a language: [`without_quotes`].
pub(super) static QUOTED: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::plain(r#""(?:[^"\\]|\\.)*(?:"|$)|`[^`]*(?:`|$)"#));
/// What [`without`] puts in the place of a text that was written.
static COUNT: LazyLock<Pattern> = LazyLock::new(|| Pattern::plain(r"\(\d+ letters?\)"));
/// Of a page, of somebody's mail, or of a file, which can have spaces in it.
static ADDRESS: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::plain(
        r"[^\s]+(?:://|@)[^\s]+|(?<!\w)~?/[^\s:]+(?:(?: [^\s:/.,;]+){1,4}/[^\s:]*)*|(?:[\w-]+\.)+[A-Za-z]\w+(?:/[^\s]*)?",
    )
});
/// Several names that stood side by side.
static SIDE_BY_SIDE: LazyLock<Pattern> = LazyLock::new(|| Pattern::plain("\"…\"(?: \"…\")+"));

/// Names and other words with a capital that are nobody's: of apps and companies that everybody knows, of what macOS
/// shows, of keys, of languages, and of buttons that every app has.
const PUBLIC: &str = "\
i ok dardo live ask me count down at once mac macos windows linux iphone ipad ios apple intel siri finder spotlight dock \
launchpad trash bluetooth wi-fi wifi icloud airdrop system settings preferences general privacy security accessibility \
screen recording microphone notifications desktop downloads documents claude code anthropic openai chatgpt codex gemini \
google gpt opus sonnet haiku ollama mcp safari chrome firefox edge github gitlab slack teams zoom notion figma excel word \
powerpoint outlook office microsoft gmail sheets slides docs drive calendar mail messages notes reminders photos music \
maps contacts facetime preview terminal iterm ghostty warp xcode cursor vscode vs whatsapp telegram instagram youtube \
tiktok linkedin twitter facebook discord spotify return enter esc escape tab space shift control command cmd option alt \
delete backspace english spanish french german italian portuguese dutch polish greek arabic japanese korean chinese \
vietnamese yes no save send cancel close open done next back search reply forward archive share play pause stop start \
record submit continue allow deny accept decline add apply attach download upload select all more show hide mute join \
leave post publish sign log in out up off on inbox drafts sent spam junk file edit view window help insert format copy \
paste undo redo new print pdf csv url html json http https api ui ssh usb ai id";

/// With these a sentence begins, in the English that a model is asked for.
const FIRST: &str = "\
a an the it its this that these those there here they he she we you what when while where why how who which each every all \
both some any many most more one two three once twice again also only even still already instead then now later first last \
after before if although though because since as by for from in into of off on out over to up with without and but or so \
not nothing nobody never none did does do could would should had has have was were is are asked clicked typed pressed \
opened closed sent wrote kept keeps stopped waited took pasted copied moved deleted left lost said told failed click type \
press write fill find make put tell show read answer create remove add change turn set switch take give run start check \
look go translate summarize book buy order pay download upload install update get select choose schedule remind call post \
publish draw rename sort use let keep bring begin compare log move drag scroll attach import export convert list message \
button page text name";

/// What is counted before one of these tells nothing of theirs.
const UNITS: &str = "\
s sec second seconds min minute minutes h hour hours ms % percent times time x px pixels points steps step letters letter \
characters lines line words clicks questions requests commands tabs windows apps files pages rows tries";

static PUBLIC_ONES: LazyLock<BTreeSet<&str>> = LazyLock::new(|| PUBLIC.split(' ').collect());
static FIRST_ONES: LazyLock<BTreeSet<&str>> = LazyLock::new(|| FIRST.split(' ').collect());
static UNIT_ONES: LazyLock<BTreeSet<&str>> = LazyLock::new(|| UNITS.split(' ').collect());

#[derive(Debug, Clone, Default)]
pub(super) struct Sieve {
    /// As they are: what was written into apps, and what they told Dardo to keep.
    texts: Vec<String>,
    /// Words with a capital that stand where their things are.
    names: BTreeSet<String>,
    /// The apps of this Mac, and like the next two word by word.
    apps: Vec<Vec<String>>,
    /// What was written, and what they said.
    written: Vec<Vec<String>>,
    said: Vec<Vec<String>>,
}

/// A word, with what stands before it.
struct Word<'a> {
    before: &'a str,
    word: &'a str,
    /// Without "'s", in small letters without marks.
    small: String,
    begins: bool,
}

impl Sieve {
    /// `written`: into apps. `told`: for Dardo to keep. `apps`: the names of those on this Mac.
    pub fn new(written: impl Iterator<Item = String>, told: &[String], apps: &[String]) -> Sieve {
        let (written, apps): (Vec<String>, Vec<_>) = (written.collect(), apps.iter().map(|app| small(app)).collect());
        // "Claude Code" may be among their words.
        let is_known = |text: &String| {
            let words = small(text);
            apps.contains(&words) || words.iter().all(|word| is_public(word))
        };
        let told = told.iter().filter(|text| !is_known(text));
        // Whoever repeats a sentence may go on behind it.
        let texts = written
            .iter()
            .chain(told)
            .map(|text| text.trim_end_matches('.').to_owned());
        Sieve {
            texts: texts.collect(),
            written: written.iter().map(|text| small(text)).collect(),
            apps,
            ..Sieve::default()
        }
    }

    /// What stands in it may stand in what a model tells of it, too.
    pub fn knows(&mut self, order: &Order) {
        self.hears(&order.said);
        for line in &order.did {
            for text in [Some(&line.line), line.wrote.as_ref(), line.on.as_ref()]
                .into_iter()
                .flatten()
            {
                QUOTED.replace(text, |quoted| {
                    let label = Word::all(group(quoted, 0).trim_matches(['"', '`']));
                    // Many begin with one that is no name: "Send message".
                    let is_alone = label.get(1).is_none_or(Word::has_capital);
                    let names = label
                        .into_iter()
                        .enumerate()
                        .filter(|(at, word)| word.has_capital() && (*at > 0 || is_alone));
                    self.names.extend(names.map(|(_, word)| word.small));
                    String::new()
                });
            }
        }
    }

    /// They said this.
    pub fn hears(&mut self, said: &str) {
        let words = Word::all(said);
        let inside = words.iter().filter(|word| !word.begins);
        let (names, others): (Vec<&Word>, Vec<&Word>) = inside.partition(|word| word.has_capital());
        // In German every noun has one.
        if names.len() < 2 || names.len() * 4 <= names.len() + others.len() {
            self.names.extend(names.into_iter().map(|word| word.small.clone()));
        }
        self.said.push(words.into_iter().map(|word| word.small).collect());
    }

    /// One of this Mac has this name.
    pub fn is_app(&self, name: &str) -> bool {
        self.apps.contains(&small(name))
    }

    /// `None`: it has something of theirs in it.
    pub fn app(&self, name: &str) -> Option<String> {
        let name = self.of_dardo(name);
        (!name.is_empty() && !name.contains(HIDDEN)).then_some(name)
    }

    /// What Dardo itself says of something: without the names in quotes, the texts that were written and the addresses.
    pub fn of_dardo(&self, words: &str) -> String {
        hide(&without(words, self.texts.clone()))
    }

    /// What a model says of it, in any language: without what else looks like a name or a number, nor a part of what was
    /// written.
    pub fn of_a_model(&self, words: &str) -> String {
        self.by_word(&self.of_dardo(words), |all| in_a_row(all, &self.written))
    }

    /// The same in English, where a word with other letters is one of theirs.
    pub fn in_english(&self, words: &str) -> String {
        let is_other = |word: &Word| !word.word.replace('’', "'").is_ascii();
        self.by_word(&self.of_dardo(words), |all| {
            let theirs = zip(all, in_a_row(all, &self.written));
            theirs.map(|(word, is_written)| is_written || is_other(word)).collect()
        })
    }

    /// The same of what they had asked for: nor as they said it.
    pub fn of_what_they_asked(&self, words: &str) -> String {
        self.by_word(&self.in_english(words), |all| in_a_row(all, &self.said))
    }

    /// `theirs`: which of them are, whatever they look like.
    fn by_word(&self, words: &str, theirs: impl Fn(&[Word]) -> Vec<bool>) -> String {
        let all = Word::all(words);
        let end = all.iter().map(|word| word.before.len() + word.word.len());
        let end = &words[end.sum()..];
        let (mut hidden, apps) = (theirs(&all), self.apps_in(&all));
        for (at, word) in all.iter().enumerate() {
            let (last, next) = (at.checked_sub(1).map(|at| &all[at]), all.get(at + 1));
            let behind = next.map_or(end, |next| next.before);
            hidden[at] |= !apps[at] && (self.is_name(word) || word.is_a_number_of_theirs(last, behind, next));
        }
        // "Ada did not get it, though it wrote to Ada."
        let inside = zip(&all, &hidden).filter(|(word, is_hidden)| **is_hidden && word.has_capital());
        let names: BTreeSet<&str> = inside.map(|(word, _)| &*word.small).collect();
        for (word, is_hidden) in zip(&all, &mut hidden) {
            *is_hidden |= word.has_capital() && names.contains(&*word.small);
        }
        // "Ada Lovelace did not get it."
        for at in 1..all.len() {
            let [first, second] = [&all[at - 1], &all[at]];
            let is_one_name = second.before == " " && first.has_capital() && second.has_capital();
            let is_word = FIRST_ONES.contains(&*first.small) || is_public(&first.small);
            hidden[at - 1] |= first.begins && hidden[at] && is_one_name && !is_word && !apps[at - 1];
        }
        let mut told = String::with_capacity(words.len());
        for (word, is_hidden) in zip(&all, hidden) {
            told += word.before;
            match is_hidden {
                true => told += &format!("{HIDDEN}{}", word.its()),
                false => told += word.word,
            }
        }
        told += end;
        SIDE_BY_SIDE.replace(&told, |_| HIDDEN.into())
    }

    fn is_name(&self, word: &Word) -> bool {
        if !word.has_capital() || is_public(&word.small) {
            return false;
        }
        let is_first = || FIRST_ONES.contains(&*word.small);
        !word.begins || !is_first() && (self.names.contains(&word.small) || !word.its().is_empty())
    }

    /// Which of these words are the name of an app, all of it.
    fn apps_in(&self, words: &[Word]) -> Vec<bool> {
        let mut found = vec![false; words.len()];
        for app in self.apps.iter().filter(|app| !app.is_empty()) {
            for (at, these) in words.windows(app.len()).enumerate() {
                let is_it = zip(these, app).all(|(word, name)| word.small == *name);
                if is_it && these[0].has_capital() {
                    found[at..at + app.len()].fill(true);
                }
            }
        }
        found
    }
}

/// "I'm", "Wi-Fi" and "Chrome-based" too.
fn is_public(word: &str) -> bool {
    let is_one = |word: &str| PUBLIC_ONES.contains(word);
    let is_i = word.split(['\'', '’']).next() == Some("i");
    is_one(word) || is_i || word.contains('-') && word.split('-').any(is_one)
}

impl<'a> Word<'a> {
    fn all(text: &'a str) -> Vec<Word<'a>> {
        let mut all: Vec<Word> = vec![];
        let (mut from, mut at) = (0, 0);
        while let Some(start) = text[at..].find(char::is_alphanumeric).map(|start| at + start) {
            let end = Word::end(text, start);
            let (before, word) = (&text[from..start], &text[start..end]);
            // The mark of what is hidden ends no sentence.
            let between = before.replace(HIDDEN, "");
            let begins = all.is_empty() && from == 0 && before.trim().is_empty()
                || between.contains(['.', '!', '?', ':', ';', '…', '。', '¿', '¡', '(', '\n']);
            all.push(Word {
                before,
                word,
                small: lower_without_marks(without_its(word)),
                begins,
            });
            (from, at) = (end, end);
        }
        all
    }

    /// "Ada's", "Wi-Fi", "0.75" and "9:41" are one word each.
    fn end(text: &str, start: usize) -> usize {
        let mut signs = text[start..].char_indices().peekable();
        let mut last = ' ';
        while let Some((at, sign)) = signs.next() {
            let next = signs.peek().map_or(' ', |(_, next)| *next);
            let joins = match sign {
                '\'' | '’' | '-' | '_' => next.is_alphanumeric(),
                '.' | ',' | ':' | '/' => last.is_ascii_digit() && next.is_ascii_digit(),
                _ => sign.is_alphanumeric(),
            };
            if !joins {
                return start + at;
            }
            last = sign;
        }
        text.len()
    }

    /// "'s", if it ends so.
    fn its(&self) -> &str {
        &self.word[without_its(self.word).len()..]
    }

    fn has_capital(&self) -> bool {
        self.word.chars().any(char::is_uppercase)
    }

    /// Not "HTTP 503", "Dardo 0.5.9", "for 21 seconds", "3 times", "800 x 400" nor "risk 0.75". `behind`: what stands
    /// between it and the next one.
    fn is_a_number_of_theirs(&self, last: Option<&Word>, behind: &str, next: Option<&Word>) -> bool {
        let digits = self.word.chars().filter(|sign| sign.is_numeric()).count();
        let is_money = |text: &str| text.contains(['€', '$', '£', '¥']);
        let is_an_amount = is_money(self.before) || is_money(behind);
        let is_counted = next.is_some_and(|next| UNIT_ONES.contains(&*next.small)) || behind.starts_with('%');
        let is_known = last.is_some_and(|last| ["http", "dardo", "macos", "version", "x"].contains(&&*last.small));
        digits > 0 && (digits > 1 || is_an_amount) && !is_counted && !is_known && !self.word.starts_with("0.")
    }
}

fn without_its(word: &str) -> &str {
    let its = ["'s", "’s", "'S", "’S"]
        .into_iter()
        .find_map(|its| word.strip_suffix(its));
    its.unwrap_or(word)
}

/// The words of it, in small letters without marks.
pub(super) fn small(text: &str) -> Vec<String> {
    Word::all(text).into_iter().map(|word| word.small).collect()
}

/// Which of these words stand so in one of `texts`, with others beside them that do.
fn in_a_row(words: &[Word], texts: &[Vec<String>]) -> Vec<bool> {
    let mut found = vec![false; words.len()];
    for (at, these) in words.windows(IN_A_ROW).enumerate() {
        let is_so = |those: &[String]| zip(these, those).all(|(this, that)| this.small == *that);
        if texts.iter().any(|text| text.windows(IN_A_ROW).any(is_so)) {
            found[at..at + IN_A_ROW].fill(true);
        }
    }
    found
}

/// With "…" in the place of all that stands in quotes there: a name, or a text.
pub(crate) fn without_names(words: &str) -> String {
    without_quotes(&QUOTED.replace(words, |_| HIDDEN.into()), HIDDEN)
}

/// Without the names in quotes, the texts that were written and the addresses in it.
fn hide(words: &str) -> String {
    let words = without_names(&squash(&redact(words)));
    // In between: quotes can be around one, and an address can have one in it.
    let words = COUNT.replace(&words, |_| HIDDEN.into());
    ADDRESS.replace(&words, |_| HIDDEN.into())
}
