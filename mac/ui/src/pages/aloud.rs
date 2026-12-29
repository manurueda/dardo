//! Whether they hear what it answers, in which voice of macOS and how fast.

use dardo_app::{Settings, View, Wish};
use dardo_language::window::Texts;
use dardo_voice::{Kind, choose, missing, speaking};

use crate::own::{Own, Todo};
use crate::page::{Control, Row, Sign, button, choice, label, line, play, sets, switch};

/// Where macOS has more of them: its own search goes there for "system voice".
const MORE: &str = "x-apple.systempreferences:com.apple.Accessibility-Settings.extension?AX_SPOKEN_VOICE";

/// How fast it speaks: 0.5 is how people do.
const SLOW: f64 = 0.35;
const NORMAL: f64 = 0.5;
const FAST: f64 = 0.55;

/// There is nothing to choose until they want to hear it.
pub fn rows(view: &View, own: &Own, texts: &Texts) -> Vec<Row> {
    let is_on = view.settings.speaks;
    let speaks = switch(is_on, sets(|settings, on| settings.speaks = on));
    let mut rows = vec![line(texts.speaks).signed(Sign::Voice).with(speaks)];
    if is_on {
        rows.extend(voice(view, own, texts));
    }
    rows
}

/// One that speaks the language that they are answered in. Nothing is fetched
/// that they do not press for.
fn voice(view: &View, own: &Own, texts: &Texts) -> Vec<Row> {
    let row = line(texts.voice).close().under();
    let Some(all) = &own.voices else {
        return vec![row];
    };
    let language = view.tongue.texts().writing.code;
    if let Some(menu) = voices(view, own, texts) {
        let sample = play(view.is_sample, |on, own| own.wish(Wish::Sample(on)));
        let row = row.with(sample.named(texts.hear_voice)).with(menu);
        return vec![row, speed(&view.settings, texts)];
    }
    let Some(small) = missing(all, language) else {
        return vec![row.noted(texts.no_voice)];
    };
    let is_it = |id: &Option<String>| id.as_ref() == Some(&small.id);
    if is_it(&own.fetches) {
        return vec![row.noted(texts.fetches_voice)];
    }
    let why = is_it(&own.not_come).then(|| label(texts.voice_not_here).wrapped().close().under());
    let fetch = button(texts.fetch_voice, move |own| own.fetch(small.clone()));
    [Some(row.with(fetch)), why].into_iter().flatten().collect()
}

/// Those of that language, with the one that reads to them. macOS has better ones
/// to download: where none of those is here, the last line leads there. `None`:
/// none speaks it.
fn voices(view: &View, own: &Own, texts: &Texts) -> Option<Control> {
    let (all, language) = (own.voices.as_ref()?, view.tongue.texts().writing.code);
    let reads = choose(all, view.settings.voice.as_deref(), language)?;
    let these = speaking(all, language);
    let is_plain = these.iter().all(|voice| voice.kind < Kind::Better);
    let more = is_plain.then(|| (None, texts.more_voices.to_owned()));
    let these = these.into_iter().map(|voice| (Some(voice.id), voice.name));
    let pick = |id: Option<String>, own: &mut Own| match id {
        Some(id) => they_hear(own, move |settings| settings.voice = Some(id)),
        None => own.todo.push(Todo::Browse(MORE.into())),
    };
    Some(choice(these.chain(more).collect(), &Some(reads.id), pick))
}

fn speed(settings: &Settings, texts: &Texts) -> Row {
    let speeds = [(SLOW, texts.slow), (NORMAL, texts.normal), (FAST, texts.fast)];
    let far = |(speed, _): &(f64, &str)| (speed - settings.rate).abs();
    // By hand they may have written any other.
    let now = speeds.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    let now = now.map_or(NORMAL, |(speed, _)| speed);
    let pick = |speed, own: &mut Own| they_hear(own, move |settings| settings.rate = speed);
    let speeds = speeds.map(|(speed, name)| (speed, name.to_owned())).into();
    line(texts.speed).close().under().with(choice(speeds, &now, pick))
}

/// What they chose, and at once how that sounds.
fn they_hear(own: &mut Own, change: impl FnOnce(&mut Settings) + Send + 'static) {
    own.change(change);
    own.wish(Wish::Sample(true));
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dardo_language::ENGLISH;
    use dardo_voice::Voice;

    use super::*;
    use crate::page::Page;
    use crate::testing::samples::aloud;

    const ALOUD: &str = "Speak out loud";
    const VOICE: &str = "Voice";
    const SPEED: &str = "Speed";
    const HEAR: &str = "Hear the voice";
    const FETCH: &str = "Download the voice of macOS";
    const MORE_VOICES: &str = "More voices in System Settings…";

    fn one(name: &str, language: &str, kind: Kind) -> Voice {
        Voice {
            id: format!("{name} {language}"),
            name: name.into(),
            language: language.into(),
            kind,
        }
    }

    fn with(voices: Vec<Voice>) -> Own {
        Own {
            voices: Some(voices),
            ..Own::default()
        }
    }

    fn of_a_mac() -> Own {
        with(vec![
            one("Flo", "es-ES", Kind::Machine),
            one("Mónica", "es-ES", Kind::Usual),
            one("Paulina", "es-MX", Kind::Usual),
            one("Samantha", "en-US", Kind::Usual),
            one("Alva", "sv-SE", Kind::Small),
        ])
    }

    fn page(view: &View, own: &Own) -> Page {
        Page(rows(view, own, &ENGLISH.window))
    }

    fn spanish() -> View {
        aloud("es-ES")
    }

    /// What they chose, and whether they hear it then.
    fn chosen(own: &mut Own) -> (Settings, bool) {
        let mut wishes = own.wishes();
        let hears = matches!(wishes.pop(), Some(Wish::Sample(true)));
        let mut settings = Settings::default();
        for wish in wishes {
            let Wish::Change(change) = wish else {
                panic!("no change")
            };
            change(&mut settings);
        }
        (settings, hears)
    }

    #[test]
    fn until_they_want_to_hear_it_there_is_one_switch() {
        let (off, mut own) = (page(&View::default(), &of_a_mac()), Own::default());
        assert_eq!(off.words(), [ALOUD]);
        assert!(!off.is_on(ALOUD));
        off.turn(ALOUD, true, &mut own);
        assert!(own.changed(&Settings::default()).speaks);
        assert_eq!(page(&spanish(), &of_a_mac()).words(), [ALOUD, VOICE, SPEED]);
    }

    #[test]
    fn the_voices_are_those_of_the_language_that_they_speak() {
        let page = page(&spanish(), &of_a_mac());
        let all = vec!["Mónica", "Flo", "Paulina", MORE_VOICES];
        assert_eq!(page.options(VOICE), (all, Some("Mónica")));
        let mut own = Own::default();
        page.choose(VOICE, "Paulina", &mut own);
        let (settings, hears) = chosen(&mut own);
        assert_eq!((settings.voice.as_deref(), hears), (Some("Paulina es-MX"), true));
        page.choose(VOICE, MORE_VOICES, &mut own);
        assert!(matches!(&own.todo[..], [Todo::Browse(there)] if there == MORE));
        // Nobody who has a better one has to look for one.
        let better = with(vec![one("Marisol", "es-ES", Kind::Better)]);
        let better = self::page(&spanish(), &better);
        assert_eq!(better.options(VOICE), (vec!["Marisol"], Some("Marisol")));
    }

    #[test]
    fn they_hear_the_voice_and_stop_it() {
        for is_sample in [false, true] {
            let view = View { is_sample, ..spanish() };
            let (page, mut own) = (page(&view, &of_a_mac()), Own::default());
            assert_eq!(page.is_on(HEAR), is_sample);
            page.turn(HEAR, !is_sample, &mut own);
            assert!(matches!(own.wishes()[..], [Wish::Sample(on)] if on != is_sample));
        }
    }

    #[test]
    fn it_speaks_at_one_of_three_speeds() {
        let page = |rate: f64| {
            let settings = Settings {
                rate,
                ..Settings::clone(&spanish().settings)
            };
            let view = View {
                settings: Arc::new(settings),
                ..spanish()
            };
            page(&view, &of_a_mac())
        };
        let mut own = Own::default();
        for (rate, name) in [(0.35, "Slow"), (0.5, "Normal"), (0.55, "Fast")] {
            assert_eq!(page(rate).options(SPEED), (vec!["Slow", "Normal", "Fast"], Some(name)));
            page(0.9).choose(SPEED, name, &mut own);
            let (settings, hears) = chosen(&mut own);
            assert_eq!((settings.rate, hears), (rate, true));
        }
        assert_eq!(page(0.9).options(SPEED).1, Some("Fast"), "somebody wrote it by hand");
    }

    #[test]
    fn a_voice_that_is_not_here_comes_when_they_press_for_it() {
        let swedish = aloud("sv-SE");
        let mut own = of_a_mac();
        let before = page(&swedish, &own);
        assert_eq!(before.words(), [ALOUD, VOICE]);
        before.press(FETCH, &mut own);
        assert!(matches!(&own.todo[..], [Todo::Fetch(voice)] if voice.name == "Alva"));
        let comes = page(&swedish, &own);
        assert_eq!(comes.words(), [ALOUD, VOICE, "Downloading…"]);
        assert!(!comes.has(FETCH));
        let here = own.voices.clone().unwrap();
        own.fetched(here.clone());
        let not_come = page(&swedish, &own);
        assert!(not_come.has(FETCH) && not_come.words().contains(&"It did not arrive. Try again"));
        own.fetched([here, vec![one("Alva", "sv-SE", Kind::Usual)]].concat());
        assert_eq!(page(&swedish, &own).options(VOICE).1, Some("Alva"));
    }

    #[test]
    fn where_nothing_can_be_heard_it_says_so_or_waits_to_know() {
        let none = page(&spanish(), &with(vec![one("Samantha", "en-US", Kind::Usual)]));
        assert_eq!(none.words(), [ALOUD, VOICE, "None in this language"]);
        assert_eq!(page(&spanish(), &Own::default()).words(), [ALOUD, VOICE]);
    }
}
