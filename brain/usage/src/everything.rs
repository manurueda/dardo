//! Writes down all that can ever be sent, and compares it with `all-that-is-sent.txt`.
//! Whoever adds something changes that file too, and everybody who reads the change sees it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use dardo_protocol::NotDone;
use dardo_text::Language;
use serde_json::Value;

use crate::consent::Number;
use crate::event::{About, Event, Request};
use crate::letter::Letter;
use crate::lists::{Ended, Kind, Model, System};
use crate::sentence::Sentence;
use crate::version::Version;

const WRITTEN: &str = include_str!("../all-that-is-sent.txt");

/// Each of them with each word of each list in it once. A field that is new does not compile here
/// until somebody has thought of it.
fn letters(number: Number) -> Vec<Letter> {
    let request = |ended, line, language, model| {
        Event::Request(Request {
            ended,
            line,
            first_action: Some(Duration::from_millis(1249)),
            took: Duration::from_millis(3449),
            steps: 3,
            language,
            model,
        })
    };
    let (done, key) = (Ended::Done, Model::Key);
    let mut events = vec![Event::Day, request(done, None, None, key)];
    events.extend(Ended::ALL.iter().map(|ended| request(*ended, None, None, key)));
    events.extend(NotDone::ALL.iter().map(|line| request(done, Some(*line), None, key)));
    let languages = Language::ALL.iter();
    events.extend(languages.map(|language| request(done, None, Some(*language), key)));
    events.extend(Model::ALL.iter().map(|model| request(done, None, None, *model)));
    let abouts = System::ALL.iter().map(|system| About {
        version: Version::of("0.6.1").unwrap(),
        system: *system,
        system_version: Version::of("27.0"),
    });
    let of_all = |about: About| {
        events
            .iter()
            .map(|event| event.letter(&about, number))
            .collect::<Vec<_>>()
    };
    let mut letters: Vec<Letter> = abouts.flat_map(of_all).collect();
    let sentence = Sentence::of("(what they read in the pill, letter for letter)").unwrap();
    letters.push(sentence.letter(number));
    letters
}

/// What stands at each place of a letter.
fn places(value: &Value, place: &str, number: Number, found: &mut BTreeMap<String, BTreeSet<String>>) {
    if let Value::Object(fields) = value {
        for (name, value) in fields {
            let dot = if place.is_empty() { "" } else { "." };
            places(value, &format!("{place}{dot}{name}"), number, found);
        }
        return;
    }
    let shown = match value {
        Value::Number(_) => "(a number)".to_owned(),
        Value::String(text) if *text == number.to_string() => "(a random number)".to_owned(),
        Value::String(text) if Version::of(text).is_some() => "(the numbers of a version)".to_owned(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    found.entry(place.to_owned()).or_default().insert(shown);
}

fn everything() -> String {
    let number = Number::random().unwrap();
    let mut kinds: BTreeMap<String, BTreeMap<String, BTreeSet<String>>> = BTreeMap::new();
    for letter in letters(number) {
        let letter = letter.as_json();
        let kind = letter["event"].as_str().unwrap().to_owned();
        places(letter, "", number, kinds.entry(kind).or_default());
    }
    let all: BTreeSet<&str> = Kind::ALL.iter().map(|kind| kind.word()).collect();
    assert!(
        kinds.keys().eq(all.iter()),
        "one of the kinds is in no letter here: {all:?}"
    );
    let mut text = String::new();
    for (kind, found) in kinds {
        text += &format!("{kind}\n");
        for (place, values) in found.into_iter().filter(|(place, _)| place != "event") {
            let values: Vec<String> = values.into_iter().collect();
            text += &format!("  {place}: {}\n", values.join(" | "));
        }
        text += "\n";
    }
    text
}

#[test]
fn all_that_can_be_sent_is_written_down() {
    let everything = everything();
    let written = WRITTEN.split_once("\n\n").map_or("", |(_, rest)| rest);
    assert!(
        everything.trim_end() == written.trim_end(),
        "what can be sent is not what all-that-is-sent.txt says. It is now:\n{everything}"
    );
}
