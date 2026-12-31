//! Which voice of this Mac reads what: one that speaks its language, and
//! otherwise none.

use std::cmp::Reverse;
use std::collections::BTreeSet;

/// What to read, and how.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reading {
    /// Empty: only so that the voice is there at once for what comes.
    pub text: String,
    /// What they are answered in, such as `es`. A text that is in another
    /// language for sure is read in that one.
    pub language: String,
    /// The `id` of the voice that they like best. `None`: whichever is best
    /// for the language.
    pub voice: Option<String>,
    /// From 0 to 1, and 0.5 is how people speak.
    pub rate: f64,
}

/// One of macOS, for every app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    pub id: String,
    /// Without its language.
    pub name: String,
    /// With its country, such as `en-US`.
    pub language: String,
    pub kind: Kind,
}

/// The later one sounds more like a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The small one that a Mac has of every language. When it speaks for an
    /// app, macOS fetches the usual one of that name, a few megabytes. And
    /// once that is there, whoever asks for the small one gets a voice that
    /// speaks only English.
    Small,
    /// It speaks like the machines of long ago.
    Machine,
    Usual,
    /// Somebody has chosen to have it.
    Better,
    Best,
}

impl Kind {
    /// `quality`: from 1 to 3, as macOS has it.
    pub fn of(id: &str, quality: isize) -> Kind {
        match quality {
            3 => Kind::Best,
            2 => Kind::Better,
            _ if id.contains(".super-compact.") => Kind::Small,
            _ if id.contains(".eloquence.") || id.contains(".synthesis.") => Kind::Machine,
            _ => Kind::Usual,
        }
    }
}

/// Those that speak a language such as `es` or `pt-BR`, the best one first and
/// each name once. No small one: nothing is fetched unless somebody says so.
pub fn speaking(all: &[Voice], language: &str) -> Vec<Voice> {
    fitting(all.iter().filter(|voice| voice.kind != Kind::Small), language)
}

/// The one whose usual voice macOS would fetch, where no other speaks the
/// language.
pub fn missing(all: &[Voice], language: &str) -> Option<Voice> {
    let is_silent = speaking(all, language).is_empty();
    let small = fitting(all.iter(), language).into_iter().next();
    small.filter(|_| is_silent)
}

/// The one that reads it. `chosen`: the `id` of the one that they like best. It
/// speaks no other language, but another one may have its name there.
pub fn choose(all: &[Voice], chosen: Option<&str>, language: &str) -> Option<Voice> {
    let mut these = speaking(all, language);
    let liked = all.iter().find(|voice| Some(&*voice.id) == chosen);
    let is_liked = |voice: &Voice| liked.is_some_and(|liked| liked.name == voice.name);
    let at = these.iter().position(is_liked).unwrap_or(0);
    (at < these.len()).then(|| these.swap_remove(at))
}

/// Whether these have all that it needs to read that. They may have fetched some since somebody looked.
pub fn suffice(all: &[Voice], chosen: Option<&str>, language: &str) -> bool {
    let has_chosen = chosen.is_none_or(|chosen| all.iter().any(|voice| voice.id == chosen));
    has_chosen && choose(all, chosen, language).is_some()
}

fn fitting<'a>(all: impl Iterator<Item = &'a Voice>, language: &str) -> Vec<Voice> {
    let mut these: Vec<(u8, &Voice)> = all.filter_map(|voice| Some((fits(language, voice)?, voice))).collect();
    these.sort_by_key(|&(fit, voice)| (Reverse((fit, voice.kind)), &voice.name));
    let mut names = BTreeSet::new();
    these.retain(|&(_, voice)| names.insert(&voice.name));
    these.into_iter().map(|(_, voice)| voice.clone()).collect()
}

/// How well it does for this language: 2 from the same country, 1 from the
/// usual one. `None`: it speaks another language.
fn fits(language: &str, voice: &Voice) -> Option<u8> {
    let (voice, wanted) = (parts(&voice.language), parts(language));
    (voice.0 == wanted.0).then(|| match () {
        () if voice.1 == wanted.1 => 2,
        () if voice == parts(&voice.0) => 1,
        () => 0,
    })
}

/// Language and country, as macOS has them for its voices. Without one, it is
/// the country that most of its voices are from.
fn parts(code: &str) -> (String, String) {
    let code = match code {
        "en" => "en-US",
        "es-419" => "es-MX",
        "nb" | "no" => "nb-NO",
        "pt" => "pt-BR",
        "zh" | "zh-Hans" => "zh-CN",
        "zh-Hant" => "zh-TW",
        code => code,
    };
    let (language, country) = code.split_once(['-', '_']).unwrap_or((code, code));
    (language.to_lowercase(), country.to_uppercase())
}

/// macOS takes one of these for the other.
const ALIKE: [&[&str]; 6] = [
    &["nb", "nn", "no", "da", "sv"],
    &["cs", "sk"],
    &["hr", "sl", "sr", "bs"],
    &["id", "ms"],
    &["hi", "mr", "ne"],
    &["ru", "uk", "bg", "kk"],
];
/// A text of fewer bytes tells too little.
const LEAST: usize = 24;
const SURE: f64 = 0.9;

/// The language that a text is read in. `guess`: what macOS takes it for, and
/// how sure that is, from 0 to 1. `theirs`: what they are answered in, which
/// it nearly always is.
pub fn language_of<'a>(text: &str, guess: Option<(&'a str, f64)>, theirs: &'a str) -> &'a str {
    let is_another = |guess: &str| {
        let both = [theirs, guess].map(|code| code.split(['-', '_']).next().unwrap_or(code));
        both[0] != both[1] && !ALIKE.iter().any(|some| both.iter().all(|one| some.contains(one)))
    };
    let sure = guess.filter(|(guess, sure)| text.len() >= LEAST && *sure >= SURE && is_another(guess));
    sure.map_or(theirs, |(guess, _)| guess)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(kind: &str, language: &str, name: &str) -> Voice {
        let id = format!("com.apple.{kind}.{language}.{name}");
        let quality = match kind {
            "voice.premium" => 3,
            "voice.enhanced" => 2,
            _ => 1,
        };
        Voice {
            kind: Kind::of(&id, quality),
            id,
            name: name.into(),
            language: language.into(),
        }
    }

    /// As a Mac has them.
    fn all() -> Vec<Voice> {
        let all = [
            ("voice.compact", "ca-ES", "Montse"),
            ("eloquence", "en-GB", "Flo"),
            ("voice.compact", "en-GB", "Daniel"),
            ("eloquence", "en-US", "Flo"),
            ("speech.synthesis.voice", "en-US", "Fred"),
            ("voice.compact", "en-US", "Samantha"),
            ("eloquence", "es-ES", "Flo"),
            ("eloquence", "es-ES", "Eddy"),
            ("voice.super-compact", "es-ES", "Mónica"),
            ("voice.compact", "es-ES", "Mónica"),
            ("eloquence", "es-MX", "Flo"),
            ("voice.compact", "es-MX", "Paulina"),
            ("voice.compact", "nb-NO", "Nora"),
            ("voice.compact", "pt-BR", "Luciana"),
            ("voice.compact", "pt-PT", "Joana"),
            ("voice.super-compact", "sv-SE", "Alva"),
            ("voice.compact", "zh-CN", "Tingting"),
            ("voice.compact", "zh-TW", "Meijia"),
        ];
        all.map(|(kind, language, name)| voice(kind, language, name)).into()
    }

    fn names(all: &[Voice], language: &str) -> Vec<String> {
        let these = speaking(all, language).into_iter();
        these.map(|voice| voice.name).collect()
    }

    #[test]
    fn those_of_a_language_come_with_the_best_one_first_and_each_name_once() {
        assert_eq!(names(&all(), "es"), ["Mónica", "Eddy", "Flo", "Paulina"]);
        assert_eq!(names(&all(), "es-419"), ["Paulina", "Flo", "Mónica", "Eddy"]);
        assert_eq!(names(&all(), "en"), ["Samantha", "Flo", "Fred", "Daniel"]);
        assert_eq!(names(&all(), "fr"), [""; 0]);
    }

    #[test]
    fn one_that_they_have_chosen_to_have_goes_first() {
        let mut all = all();
        all.push(voice("voice.enhanced", "es-ES", "Marisol"));
        assert_eq!(names(&all, "es")[..2], ["Marisol", "Mónica"]);
        all.push(voice("voice.premium", "es-ES", "Mónica"));
        assert_eq!(names(&all, "es")[..2], ["Mónica", "Marisol"]);
        assert_eq!(speaking(&all, "es")[0].kind, Kind::Best);
    }

    #[test]
    fn the_small_one_never_speaks_and_the_usual_one_can_be_fetched() {
        let mut all = all();
        assert_eq!(speaking(&all, "es")[0].id, "com.apple.voice.compact.es-ES.Mónica");
        assert_eq!((names(&all, "sv"), choose(&all, None, "sv")), (vec![], None));
        let missing = |all: &[Voice], language| missing(all, language).map(|voice| voice.name);
        assert_eq!(missing(&all, "sv").as_deref(), Some("Alva"));
        assert_eq!((missing(&all, "es"), missing(&all, "fr")), (None, None));
        all.push(voice("voice.compact", "sv-SE", "Alva"));
        assert_eq!((names(&all, "sv"), missing(&all, "sv")), (vec!["Alva".into()], None));
    }

    #[test]
    fn a_language_without_a_country_is_read_as_it_is_spoken_there() {
        let reads = |language| choose(&all(), None, language).map(|voice| voice.name);
        for (language, name) in [
            ("es", "Mónica"),
            ("es-MX", "Paulina"),
            ("en-GB", "Daniel"),
            ("en-AU", "Samantha"),
            ("pt-BR", "Luciana"),
            ("pt-PT", "Joana"),
            ("no", "Nora"),
            ("nb", "Nora"),
            ("zh-Hans", "Tingting"),
            ("zh-Hant", "Meijia"),
        ] {
            assert_eq!(reads(language).as_deref(), Some(name), "{language}");
        }
        assert_eq!(reads("fr"), None, "rather nothing than the wrong one");
    }

    #[test]
    fn the_one_that_they_chose_reads_what_it_speaks() {
        let reads = |chosen: &str, language| {
            let voice = choose(&all(), Some(&format!("com.apple.{chosen}")), language);
            voice.map_or(String::new(), |voice| format!("{} {}", voice.name, voice.language))
        };
        for (chosen, language, read) in [
            ("voice.compact.es-MX.Paulina", "es", "Paulina es-MX"),
            ("voice.compact.es-MX.Paulina", "en", "Samantha en-US"),
            ("voice.compact.es-MX.Paulina", "fr", ""),
            // The same one speaks both.
            ("eloquence.es-ES.Flo", "en", "Flo en-US"),
            ("voice.compact.es-ES.Nobody", "es", "Mónica es-ES"),
        ] {
            assert_eq!(reads(chosen, language), read, "{chosen}, {language}");
        }
    }

    /// They fetch one, and want to hear it at once.
    #[test]
    fn those_of_a_moment_ago_do_not_suffice_for_one_fetched_since() {
        let (before, best) = (all(), voice("voice.premium", "es-ES", "Mónica"));
        let after = [&before[..], std::slice::from_ref(&best)].concat();
        assert!(suffice(&before, None, "es"));
        assert!(!suffice(&before, Some(&best.id), "es"), "another one would speak");
        assert!(suffice(&after, Some(&best.id), "es"));
        assert!(!suffice(&before, None, "sv"), "nobody speaks it but a small one");
        assert!(suffice(
            &[&before[..], &[voice("voice.compact", "sv-SE", "Alva")]].concat(),
            None,
            "sv"
        ));
    }

    #[test]
    fn a_text_is_read_in_its_own_language_once_that_is_sure() {
        const LONG: &str = "The train leaves at half past nine.";
        for (text, guess, theirs, read) in [
            (LONG, Some(("en", 1.0)), "es", "en"),
            (LONG, Some(("en", 0.8)), "es", "es"),
            (LONG, None, "es", "es"),
            // As they have it: with their country.
            (LONG, Some(("en", 1.0)), "en-GB", "en-GB"),
            ("Done.", Some(("en", 1.0)), "es", "es"),
            // Nobody wants a voice of Denmark to read them Norwegian.
            (LONG, Some(("da", 1.0)), "no", "no"),
            (LONG, Some(("hr", 1.0)), "sl", "sl"),
            (LONG, Some(("en", 1.0)), "sl", "en"),
            ("我已经把消息发给安娜了。", Some(("zh-Hans", 1.0)), "es", "zh-Hans"),
        ] {
            assert_eq!(language_of(text, guess, theirs), read, "{text}: {guess:?}, {theirs}");
        }
    }
}
