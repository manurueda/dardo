//! Which of their models thinks for whoever is lit on the keys, and how much: two small menus in the row under
//! those. What is recommended comes first, and says so.

use dardo_app::{Thinks, View, Wish};
use dardo_language::texts;
use dardo_language::who_thinks::Texts;
use dardo_providers::{Choice, Wanted};

use super::minds;
use crate::own::Own;
use crate::page::{Control, Item, Row, choice, line};

const ANY: &str = "default";

/// `None` while something is asked under the keys, or whoever is to think cannot.
pub fn row(view: &View, own: &Own) -> Option<Row> {
    let now = view.thinker.as_ref().filter(|now| now.can)?;
    if minds::asked(view, own).is_some() {
        return None;
    }
    let says = &texts(view.shown_in).who_thinks;
    let Some(of) = &view.choices else {
        // They are being asked what there is, and what comes takes the place of this.
        let row = line(says.model_and_effort).about_keys();
        return Some(Row {
            note: before(now),
            ..row
        });
    };
    let is = is_on(now, of);
    let any_effort = of.iter().any(|choice| !choice.efforts.is_empty());
    let row = line(if any_effort { says.model_and_effort } else { says.model }).about_keys();
    let row = match (is, of.len()) {
        // There is nothing to choose.
        (_, 0 | 1) => Row {
            note: is.map_or_else(|| before(now), |is| is.name.clone()),
            ..row
        },
        _ => row.with(models(now, is, of, says)),
    };
    let row = match is {
        Some(is) if !is.efforts.is_empty() => row.with(efforts(now, is, says)),
        _ => row,
    };
    (!row.note.is_empty() || !row.controls.is_empty()).then_some(row)
}

/// The one of these that thinks now. Codex calls the one that thinks by itself `default`, and that is the first.
fn is_on<'a>(now: &Thinks, of: &'a [Choice]) -> Option<&'a Choice> {
    let named = of.iter().find(|choice| choice.id == now.model);
    named.or_else(|| of.first().filter(|_| now.model == ANY))
}

/// Its name, before anybody has said what there is.
fn before(now: &Thinks) -> String {
    match &*now.model {
        ANY => String::new(),
        model => now.provider.name_of(model),
    }
}

fn models(now: &Thinks, is: Option<&Choice>, of: &[Choice], says: &Texts) -> Control {
    let option = |one: &Choice| (one.id.clone(), item(&one.name, one.recommended, says));
    let options = of.iter().map(option).collect();
    let (provider, effort) = (now.provider, now.effort.clone());
    let choose = move |model, own: &mut Own| {
        own.wish(Wish::Choose(Wanted {
            provider,
            model,
            effort: effort.clone(),
            is_effort_alone: false,
        }));
    };
    let on = is.map_or(&now.model, |is| &is.id);
    choice(options, on, choose).named(says.model)
}

fn efforts(now: &Thinks, is: &Choice, says: &Texts) -> Control {
    // Only what somebody has measured.
    let best = now.provider.recommended().find(|best| best.model == is.id);
    let best = best.and_then(|best| best.effort);
    let option = |effort: &String| {
        let is_recommended = best == Some(effort);
        (effort.clone(), item(&said(effort, says), is_recommended, says))
    };
    let options = is.efforts.iter().map(option).collect();
    let on = now.effort.clone().or(is.effort.clone()).unwrap_or_default();
    let (provider, model) = (now.provider, is.id.clone());
    let choose = move |effort, own: &mut Own| {
        own.wish(Wish::Choose(Wanted {
            provider,
            model: model.clone(),
            effort: Some(effort),
            is_effort_alone: true,
        }));
    };
    choice(options, &on, choose).named(says.effort)
}

fn item(name: &str, is_recommended: bool, says: &Texts) -> Item {
    let around = is_recommended.then(|| says.recommended(name));
    Item {
        around,
        ..Item::from(name.to_owned())
    }
}

/// The words of the makers' own apps. One that came since then has the name that its maker gave it.
fn said(effort: &str, says: &Texts) -> String {
    let known = match effort {
        "none" => says.not_at_all,
        "minimal" => says.minimal,
        "low" => says.low,
        "medium" => says.medium,
        "high" => says.high,
        "xhigh" => says.very_high,
        "max" => says.highest,
        _ => {
            let mut letters = effort.chars();
            let first = letters.next().map(|letter| letter.to_uppercase().to_string());
            return first.unwrap_or_default() + letters.as_str();
        }
    };
    known.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::{Kind, Page};
    use crate::testing::samples::{choice_of, of_claude, own, ready, wants, with_choices, with_thinker};

    const MODEL: &str = "Model";
    const EFFORT: &str = "Effort";

    fn seen(view: &View) -> Page {
        Page(row(view, &own()).into_iter().collect())
    }

    /// The last thing that they wanted.
    fn wanted(own: &mut Own) -> (String, Option<String>) {
        match own.wishes().pop() {
            Some(Wish::Choose(wanted)) => (wanted.model, wanted.effort),
            _ => panic!("they chose nothing"),
        }
    }

    /// What an open menu puts around the names.
    fn around(view: &View, name: &str) -> Vec<String> {
        let page = seen(view);
        let Kind::Choice { options, .. } = page.control(name) else {
            panic!("it is no menu");
        };
        options.iter().filter_map(|one| one.around.clone()).collect()
    }

    #[test]
    fn one_sees_which_model_thinks_and_how_much_and_chooses_another() {
        let view = ready();
        let page = seen(&view);
        assert_eq!(page.words(), ["Model and effort"]);
        let models = vec!["Sonnet 5.6", "Opus 5.6", "Haiku 5.5"];
        assert_eq!(page.options(MODEL), (models, Some("Sonnet 5.6")));
        let efforts = vec!["Low", "Medium", "High", "Very high", "Highest"];
        assert_eq!(page.options(EFFORT), (efforts, Some("Low")));
        let mut own = own();
        page.choose(MODEL, "Opus 5.6", &mut own);
        assert_eq!(wanted(&mut own), ("claude-opus-5-6".into(), None));
        page.choose(EFFORT, "Very high", &mut own);
        assert_eq!(wanted(&mut own), ("claude-sonnet-5-6".into(), Some("xhigh".into())));
    }

    /// The one that thinks may do so in place of theirs. They can choose it, too.
    #[test]
    fn a_menu_changes_only_what_it_shows() {
        let (page, mut own) = (seen(&ready()), own());
        for (menu, option, is_effort_alone) in [(MODEL, "Sonnet 5.6", false), (EFFORT, "High", true)] {
            page.choose(menu, option, &mut own);
            let Some(Wish::Choose(wanted)) = own.wishes().pop() else {
                panic!("{menu}: they chose nothing");
            };
            assert_eq!(wanted.is_effort_alone, is_effort_alone, "{menu}");
        }
    }

    #[test]
    fn only_what_was_measured_is_recommended_and_only_the_menu_says_so() {
        let view = ready();
        assert_eq!(around(&view, MODEL), ["Sonnet 5.6 (recommended)"]);
        assert_eq!(around(&view, EFFORT), ["Low (recommended)"]);
        let mut larger = view;
        larger.thinker.as_mut().unwrap().model = "claude-opus-5-6".into();
        assert!(around(&larger, EFFORT).is_empty(), "that is said of Sonnet");
        assert_eq!(seen(&larger).options(MODEL).1, Some("Opus 5.6"));
    }

    #[test]
    fn what_they_chose_of_it_is_what_one_sees() {
        let mut view = ready();
        view.thinker.as_mut().unwrap().effort = Some("max".into());
        let page = seen(&view);
        assert_eq!(page.options(EFFORT).1, Some("Highest"));
        // The effort goes with them to another model: the app sees whether that one has it.
        let mut own = own();
        page.choose(MODEL, "Haiku 5.5", &mut own);
        assert_eq!(wanted(&mut own), ("claude-haiku-5-5".into(), Some("max".into())));
    }

    #[test]
    fn what_cannot_be_chosen_is_a_plain_word_or_not_there() {
        let gemini = |choices| with_choices(choices, with_thinker("gemini", "gemini-helium", ready()));
        let (plain, thinks) = (
            choice_of("gemini-helium", &[]),
            choice_of("gemini-helium", &["minimal", "low"]),
        );
        let page = seen(&gemini(vec![plain.clone()]));
        assert_eq!(
            (page.words(), page.0[0].controls.len()),
            (vec!["Model", "Gemini Helium"], 0)
        );
        let page = seen(&gemini(vec![thinks.clone()]));
        assert_eq!(page.words(), ["Model and effort", "Gemini Helium"]);
        assert_eq!(page.options(EFFORT), (vec!["Minimal", "Low"], Some("Minimal")));
        // One of them thinks, and the one that is on does not.
        let other = choice_of("gemini-4-neon", &["low"]);
        let page = seen(&gemini(vec![plain, other]));
        assert_eq!((page.words(), page.0[0].controls.len()), (vec!["Model and effort"], 1));
        assert_eq!(page.options(MODEL).1, Some("Gemini Helium"));
    }

    /// Nothing moves under it once they have said what there is.
    #[test]
    fn the_row_is_there_while_they_are_asked() {
        let asked = |vendor: &str, model: &str| View {
            choices: None,
            ..with_thinker(vendor, model, ready())
        };
        for (vendor, model, words) in [
            ("gemini", "gemini-helium", vec!["Model and effort", "Gemini Helium"]),
            ("chatgpt", "default", vec!["Model and effort"]),
        ] {
            let page = seen(&asked(vendor, model));
            assert_eq!((page.words(), page.0[0].controls.len()), (words, 0));
        }
        // Whoever has nothing to say has no such row.
        let nothing = with_choices(vec![], asked("chatgpt", "default"));
        assert!(row(&nothing, &own()).is_none());
    }

    /// Codex says which one that is, and lists it first.
    #[test]
    fn the_one_that_a_plan_takes_by_itself_is_the_first() {
        let [terra, luna, older] =
            ["gpt-6.1-terra", "gpt-6-luna", "gpt-5.6-luna"].map(|id| choice_of(id, &["low", "high"]));
        for (choices, name, id, recommended) in [
            (
                vec![terra, luna.clone()],
                "GPT-6.1 Terra",
                "gpt-6.1-terra",
                vec!["Low (recommended)"],
            ),
            // A plan without Terra. Nobody could tell the efforts of Luna apart.
            (vec![luna, older], "GPT-6 Luna", "gpt-6-luna", vec![]),
        ] {
            let view = with_choices(choices, with_thinker("chatgpt", "default", ready()));
            let page = seen(&view);
            assert_eq!(page.options(MODEL).1, Some(name));
            assert_eq!(around(&view, EFFORT), recommended);
            let mut own = own();
            page.choose(EFFORT, "High", &mut own);
            assert_eq!(wanted(&mut own), (id.into(), Some("high".into())));
        }
    }

    #[test]
    fn an_effort_that_is_newer_than_dardo_has_the_name_of_its_maker() {
        let says = &texts(None).who_thinks;
        assert_eq!((said("ultra", says), said("", says)), ("Ultra".into(), String::new()));
    }

    #[test]
    fn there_is_no_such_row_while_something_is_asked_or_nobody_can_think() {
        assert!(row(&ready(), &wants("Gemini", &ready())).is_none());
        let mut lacks = ready();
        lacks.thinker.as_mut().unwrap().can = false;
        let nobody = View {
            thinker: None,
            ..ready()
        };
        for view in [lacks, nobody] {
            assert!(row(&view, &own()).is_none());
        }
        assert_eq!(of_claude().len(), 3);
    }
}
