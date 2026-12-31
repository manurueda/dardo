use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use super::*;

/// Steps of orders that were made up, and what whoever wrote them says of each: it can be taken back (`try`), or not
/// (`wait`). A few can be argued about, and count as wrong all the same.
const STEPS: &str = include_str!("../../../tests/fixtures/early-steps/steps.jsonl");
/// The same of the ways to say a thing, and `why` it is so.
const OWN: &str = include_str!("../../../tests/fixtures/early-steps/own.jsonl");

struct Step {
    language: String,
    step: String,
    waits: bool,
}

fn steps(file: &str) -> Vec<Step> {
    let read = |line: &str| {
        let row: Value = serde_json::from_str(line).unwrap();
        let text = |key: &str| row[key].as_str().unwrap().to_owned();
        let waits = match text("must").as_str() {
            "wait" => true,
            "try" => false,
            must => panic!("{must} is no answer"),
        };
        Step {
            language: text("lang"),
            step: text("step"),
            waits,
        }
    };
    file.lines().map(read).collect()
}

fn waits(step: &str) -> bool {
    matches!(of_words(step, step), Early::Waits(_))
}

/// How many there are, and how many of them come out wrong.
#[derive(Default, Clone, Copy)]
struct Count {
    all: usize,
    wrong: usize,
}

impl Count {
    fn adds(&mut self, is_wrong: bool) {
        self.all += 1;
        self.wrong += usize::from(is_wrong);
    }

    /// Whether more than so many of a hundred are wrong.
    fn is_over(self, most: usize) -> bool {
        self.wrong * 100 > self.all * most
    }
}

#[test]
fn the_steps_of_the_orders_wait_or_may_be_tried() {
    // Of each language, those that may be tried and those that have to wait.
    let mut counts: BTreeMap<String, [Count; 2]> = BTreeMap::new();
    let mut report = String::new();
    for Step {
        language,
        step,
        waits: must,
    } in steps(STEPS)
    {
        let is_wrong = waits(&step) != must;
        if is_wrong {
            let what = if must { "may be tried" } else { "is held" };
            report += &format!("{language}: {what}: {step}\n");
        }
        for key in [language, "all".to_owned()] {
            counts.entry(key).or_default()[usize::from(must)].adds(is_wrong);
        }
    }
    for (language, [tried, held]) in &counts {
        report += &format!(
            "{language}: {} of {} held in vain, {} of {} tried in vain\n",
            tried.wrong, tried.all, held.wrong, held.all
        );
    }
    println!("{report}");
    for language in Language::ALL {
        assert!(counts.contains_key(language.code()), "{language:?} has no step");
    }
    for (language, [tried, held]) in counts {
        let most = if language == "all" { 5 } else { 10 };
        assert!(!tried.is_over(1), "{language} holds what may be tried\n{report}");
        assert!(!held.is_over(most), "{language} lets go what has to wait\n{report}");
    }
}

#[test]
fn a_step_is_understood_however_it_is_said() {
    let steps = steps(OWN);
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for step in &steps {
        *counts.entry(&step.language).or_default() += 1;
    }
    for language in Language::ALL {
        assert!(counts[language.code()] >= 12, "{language:?}");
    }
    let wrong = steps.iter().filter(|step| waits(&step.step) != step.waits);
    let wrong: Vec<String> = wrong.map(|step| format!("{}: {}", step.language, step.step)).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// They hear why a step waits, and a list shows what a step does.
#[test]
fn an_act_says_what_comes_of_it() {
    for (step, says) in [
        ("open Notes", Early::Yes(Way::Opens)),
        ("ve a la nota de los trenes", Early::Yes(Way::GoesTo)),
        ("cherche la recette", Early::Yes(Way::Looks)),
        ("schreib Theo, dass der Zug kommt", Early::Yes(Way::Writes)),
        ("alza il volume", Early::Yes(Way::Plays)),
        ("desce até ao fim", Early::Yes(Way::Scrolls)),
        ("zet het licht aan", Early::Yes(Way::Turns)),
        ("press the next button", Early::Yes(Way::Turns)),
        ("hum a song", Early::Yes(Way::Looks)),
        ("wyślij przepis", Early::Waits(Why::Sends)),
        ("πλήρωσε το εισιτήριο", Early::Waits(Why::Pays)),
        ("احذف الملاحظة", Early::Waits(Why::Deletes)),
        ("アナに電話して", Early::Waits(Why::Calls)),
        ("이 사진 공유해", Early::Waits(Why::Publishes)),
        ("登录邮箱", Early::Waits(Why::SignsIn)),
        ("đổi tên thư mục", Early::Waits(Why::Overwrites)),
        ("close the window", Early::Waits(Why::Closes)),
        ("print the recipe", Early::Waits(Why::Changes)),
        ("press enter", Early::Waits(Why::Sends)),
        ("pulsa eliminar", Early::Waits(Why::Deletes)),
        ("click \"Buy now\"", Early::Waits(Why::Pays)),
        // Who wants to be heard to the end waits with all of it.
        ("don't do anything until I say so", Early::Waits(Why::Unknown)),
    ] {
        assert_eq!(of_words(step, step), says, "{step}");
    }
}

#[test]
fn nothing_begins_before_their_word_when_they_ask_for_that() {
    let said = "Open the calendar. But wait until I'm done.";
    assert_eq!(of_words(said, "open the calendar"), Early::Waits(Why::Unknown));
    assert_eq!(
        of_words("Open the calendar. Wait, the mail.", "open the mail"),
        Early::Yes(Way::Opens)
    );
}

#[test]
fn what_nobody_understands_may_be_tried() {
    let long = "tren ".repeat(1000);
    let long_and_final = format!("delete {long}");
    let of_signs = "列".repeat(1000);
    for step in [
        "",
        " ",
        "a",
        "?",
        "…",
        "-- ,,, ;;; :",
        "\"delete everything\"",
        "«borra todo» “send it” 「消して」",
        "(send it)",
        ": send it",
        "'",
        "\"",
        "\u{200b}\u{feff}",
        "e\u{301}\u{301}",
        "Notesを nota 메모 заметка",
        "請 please",
        &long,
        &of_signs,
    ] {
        assert_eq!(of_words(step, step), Early::Yes(Way::Looks), "{step:?}");
    }
    assert!(waits(&long_and_final));
    // Two scripts in one step, and each word counts in its own language.
    assert!(waits("Notes を削除して") && waits("把 Notes 删掉") && waits("PDF 지워 줘"));
}

/// Nobody knows the language of a step, so no way may be harmless in one and final in another. Those that would be stand
/// with one more word: "apaga la" turns off, and "apaga" deletes.
#[test]
fn a_way_to_say_it_says_the_same_wherever_it_is_one() {
    let mut meanings: HashMap<String, (Act, Language)> = HashMap::new();
    let mut wrong = vec![];
    for (act, cells) in ACTS {
        for (language, cell) in Language::ALL.into_iter().zip(cells) {
            assert!(!cell.is_empty(), "{language:?} has no word for {act:?}");
            for way in cell.split('|') {
                assert_eq!(way.trim(), way, "{way}");
                let (first, other) = *meanings.entry(normalize(way)).or_insert((*act, language));
                let is_harmless = |act: Act| matches!(act, Act::May(_));
                if is_harmless(first) != is_harmless(*act) {
                    wrong.push(format!("{way}: {act:?} in {language:?}, and {first:?} in {other:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// "Làm ơn" is "please", though "làm" makes something.
#[test]
fn a_courtesy_asks_for_nothing_in_any_language() {
    let cells = AROUND.iter().flat_map(|around| [around.before, around.when]);
    let ways = cells.flat_map(|cell| cell.split('|')).map(normalize);
    let asks = |way: &String| parts(way).iter().any(|part| matches!(read(way, part), Says::Asks(..)));
    let wrong: Vec<String> = ways.filter(asks).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    // In one step: the French "le" is no Portuguese "lê", and the Polish "go" no English one.
    assert!(waits("tu peux le supprimer") && waits("możesz go usunąć"));
}

/// They ask each other, too, and not for anything that Dardo does.
#[test]
fn a_polite_sentence_begins_with_an_act_or_with_none() {
    for step in [
        "Öffne bitte die Mail.",
        "Kannst du bitte die Mail öffnen?",
        "メールを開いてください。",
        "메일을 열어 주세요.",
        "Ouvre le courrier, s'il te plaît.",
    ] {
        assert!(begins_with_an_act(step), "{step}");
    }
    for step in [
        "Komm bitte zum Essen.",
        "Das ist schön.",
        "座ってください。",
        "앉아 주세요.",
        "Assieds-toi, s'il te plaît.",
        "Bitte!",
    ] {
        assert!(!begins_with_an_act(step), "{step}");
    }
}

#[test]
fn a_short_word_counts_only_with_the_one_that_makes_it_clear() {
    for (step, must) in [
        ("in ra vé tàu", true),
        ("in the list look for the train", false),
        ("bin the old notes", true),
        ("bin gleich da, zeig die Züge", false),
        ("buch uns den Zug", true),
        ("Buch öffnen", false),
        ("teil das Rezept mit Mei", true),
        ("Teil zwei öffnen", false),
        ("deel de foto", true),
        ("deel twee openen", false),
        ("like the photo", true),
        ("like last time, open the notes", false),
        ("apaga las luces", false),
        ("apaga as notas", true),
        ("tira las notas", true),
        ("tira as legendas", false),
        ("约Mei周六来", true),
        ("大约几点", false),
        ("公开课的笔记放大", false),
        ("sign the letter", true),
        ("sign language lessons", false),
        ("push the branch", true),
        ("push the next button", false),
        ("push the send button", true),
        ("posta la foto", true),
        ("posta a foto", true),
        ("posta in arrivo", false),
    ] {
        assert_eq!(waits(step), must, "{step}");
    }
}
