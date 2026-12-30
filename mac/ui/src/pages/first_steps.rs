//! The one page before the first task: what it does, who thinks for that, who gets what, and what
//! macOS has to allow.

use std::borrow::Cow;

use dardo_app::{Missing, View, Way, Wish};
use dardo_data::Lack;
use dardo_language::first_steps;
use dardo_language::{Texts, texts};
use dardo_providers::Provider;

use super::minds;
use super::place::{self, At};
use crate::own::{Own, Todo};
use crate::page::{Mark, Page, Row, bare, dart, line, primary, sentence, title};

/// In the order macOS asks for it.
const NEEDS: [Lack; 3] = [Lack::Microphone, Lack::Accessibility, Lack::Screen];

/// What brings the next thing that is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// It goes on by itself, or they have macOS in front of them.
    Wait,
    /// Nobody thinks for them yet. They press a key of the row.
    Choose,
    /// Whoever thought for them lacks this now.
    Bring(&'static Provider, Missing),
    /// They read who gets what, and agree to it. macOS asks them for the rest.
    Agree,
    Allow,
    /// They said no to macOS, which does not ask again.
    OpenSettings,
    /// Only a new start sees what they allowed.
    Restart,
}

impl Step {
    /// On its button, beside what it is for.
    pub fn title(self, texts: &first_steps::Texts) -> &'static str {
        match self {
            // The row is what they press.
            Step::Wait | Step::Choose => "",
            Step::Bring(_, Missing::Program) => texts.install,
            Step::Bring(_, Missing::SignIn) => texts.sign_in,
            Step::Agree | Step::Allow | Step::OpenSettings => texts.allow,
            Step::Restart => texts.restart,
        }
    }

    pub fn go(self, own: &mut Own) {
        match self {
            // The row is on the page.
            Step::Wait | Step::Choose => {}
            Step::Bring(provider, _) => own.wish(Wish::Bring(provider)),
            Step::Agree | Step::Allow => {
                own.wish(Wish::Agree(true));
                own.wish(Wish::Allow);
            }
            Step::OpenSettings => own.wish(Wish::OpenSystemSettings),
            Step::Restart => own.todo.push(Todo::Restart),
        }
    }
}

/// Nothing can be done before they have been here. Who gets what has to be
/// known: they agree to it here.
pub fn is_needed(view: &View) -> bool {
    view.sharing.is_some() && next(view).is_some()
}

/// The one thing to do now, and what for. `None`: all of it is done.
pub fn next(view: &View) -> Option<(Cow<'static, str>, Step)> {
    if let Some(thinks) = nobody_thinks(view) {
        return Some(thinks);
    }
    let texts = &texts(view.shown_in).first_steps;
    if let Some((lack, way)) = view.asked {
        let step = match way {
            Way::Asks => Step::Wait,
            Way::Settings => Step::OpenSettings,
            Way::Restart => Step::Restart,
        };
        return Some((what_for(lack, texts).into(), step));
    }
    view.sharing.as_ref()?;
    if view.asks {
        return Some((texts.what_is_sent.into(), Step::Agree));
    }
    let lack = NEEDS.into_iter().find(|lack| view.lacks.contains(lack))?;
    Some((what_for(lack, texts).into(), Step::Allow))
}

/// Somebody new chooses one. Whoever had somebody hears what that one lacks, if it can be brought.
fn nobody_thinks(view: &View) -> Option<(Cow<'static, str>, Step)> {
    let all = texts(view.shown_in);
    let now = view.thinker.as_ref().filter(|now| !now.can)?;
    if view.settings.agreed.is_none() {
        return Some((all.who_thinks.who.into(), Step::Choose));
    }
    let missing = now.missing?;
    let mut comes = view.brings.iter().filter(|one| one.trouble.is_none());
    let comes = comes.any(|one| one.provider.id == now.provider.id);
    let (says, brings) = (&all.menu_box, Step::Bring(now.provider, missing));
    Some(match missing {
        Missing::Program if comes => (says.installing.into(), Step::Wait),
        Missing::Program => (says.no_claude.into(), brings),
        // Also while they sign in: they may have closed that page.
        Missing::SignIn => (says.signed_out(now.provider.thinker()).into(), brings),
    })
}

fn what_for(lack: Lack, texts: &first_steps::Texts) -> &'static str {
    match lack {
        Lack::Microphone => texts.hear,
        Lack::Accessibility => texts.act,
        Lack::Screen => texts.see,
    }
}

pub fn page(view: &View, own: &Own) -> Page {
    let all = texts(view.shown_in);
    match place::at(view, own) {
        At::Where => place::question(all),
        At::Key => place::key(view, all),
        At::Needs => needs(view, own, all),
    }
}

/// Who thinks for it, who gets what, and what macOS has to allow.
fn needs(view: &View, own: &Own, all: &Texts) -> Page {
    let head = [bare(dart()).leading().loose(), title(all.first_steps.title)];
    let text = match nobody_thinks(view) {
        Some(_) => Some(all.who_thinks.choose.to_owned()),
        None => view
            .sharing
            .as_ref()
            .map(|sharing| sharing.sentence(&view.settings, all)),
    };
    let text = text.map(|text| sentence(text).loose().close());
    let keys = minds::rows(view, own);
    let needs = NEEDS.map(|lack| need(view, lack, all));
    let way_on = match (place::way_back(view, all), way_on(view, all)) {
        (Some(back), on) => {
            let mut row = on.unwrap_or_else(|| line("").loose());
            row.controls.insert(0, back);
            Some(row.split())
        }
        (None, on) => on,
    };
    Page(
        head.into_iter()
            .chain(text)
            .chain(keys)
            .chain(needs)
            .chain(way_on)
            .collect(),
    )
}

fn need(view: &View, lack: Lack, all: &Texts) -> Row {
    let row = line(what_for(lack, &all.first_steps));
    if !view.lacks.contains(&lack) {
        return row.marked(Mark::Done, all);
    }
    match view.asked.filter(|(asked, _)| *asked == lack) {
        Some((_, Way::Asks)) => row.marked(Mark::Runs, all),
        Some((_, Way::Settings | Way::Restart)) => row.marked(Mark::Refused, all),
        None => row,
    }
}

fn way_on(view: &View, all: &Texts) -> Option<Row> {
    // What there is to press for that is in the row, and under it.
    if nobody_thinks(view).is_some() {
        return None;
    }
    let (_, step) = next(view)?;
    let title = match step {
        // The window stays as high as it is.
        Step::Wait => return Some(line("").loose()),
        // It stands alone, and there is room to say it all.
        Step::OpenSettings => all.first_steps.open_system_settings,
        _ => step.title(&all.first_steps),
    };
    Some(bare(primary(title, move |own| step.go(own))).loose())
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::*;
    use crate::testing::samples::{self, allowing, installed, lacking, ready, without_claude};

    /// Somebody who has pressed nothing.
    fn page(view: &View) -> Page {
        super::page(view, &Own::default())
    }

    fn asked(lack: Lack, way: Way) -> View {
        View {
            asked: Some((lack, way)),
            lacks: Lack::ALL.into(),
            ..allowing()
        }
    }

    fn marks(view: &View) -> [Option<Mark>; 3] {
        let (rows, texts) = (page(view).0, &texts(view.shown_in).first_steps);
        NEEDS.map(|lack| {
            let is_it = |row: &&Row| row.words == what_for(lack, texts);
            rows.iter().find(is_it).unwrap().mark
        })
    }

    /// The dart is one of them, and so is the row of who could think.
    fn controls(view: &View) -> usize {
        page(view).0.iter().map(|row| row.controls.len()).sum()
    }

    #[test]
    fn one_page_says_it_all_and_one_yes_is_for_all_of_it() {
        let mut own = Own::default();
        let page = page(&installed());
        assert_eq!(
            page.words(),
            [
                "Tell your Mac what to do",
                "Dardo listens until you mute it. It sends the words it hears, what you told it to remember and \
                 pictures of your screen to Claude, on your plan. Your voice stays on this Mac.",
                "Hear you",
                "Click and type for you",
                "See your screen",
            ]
        );
        // And one leads back to the question before it.
        assert_eq!((marks(&installed()), controls(&installed())), ([None; 3], 4));
        assert_eq!(page.options("Who thinks").1, Some("Claude Code"));
        page.press("Allow", &mut own);
        assert!(matches!(own.wishes()[..], [Wish::Agree(true), Wish::Allow]));
    }

    #[test]
    fn who_reads_spanish_agrees_to_it_in_spanish() {
        let view = |view: View| View {
            shown_in: Written::of("es"),
            ..view
        };
        let first = page(&view(installed()));
        assert_eq!(
            first.words(),
            [
                "Dile a tu Mac qué hacer",
                "Dardo te escucha hasta que lo silencies. Envía a Claude, con tu plan, las palabras que oye, lo que le \
                 has pedido que recuerde e imágenes de tu pantalla. Tu voz se queda en este Mac.",
                "Oírte",
                "Hacer clic y escribir por ti",
                "Ver tu pantalla",
            ]
        );
        assert!(first.has("Permitir"));
        let without = page(&view(without_claude(Some(Missing::Program), false)));
        assert_eq!(without.words()[..2], ["Dile a tu Mac qué hacer", "Elige quién piensa."]);
    }

    #[test]
    fn while_macos_asks_there_is_nothing_to_press_here() {
        let mut view = asked(Lack::Accessibility, Way::Asks);
        view.lacks.remove(&Lack::Microphone);
        assert_eq!(marks(&view), [Some(Mark::Done), Some(Mark::Runs), None]);
        assert_eq!(controls(&view), 2);
    }

    #[test]
    fn a_no_can_be_changed_in_the_settings_of_macos() {
        let mut own = Own::default();
        let view = asked(Lack::Microphone, Way::Settings);
        assert_eq!((marks(&view), controls(&view)), ([Some(Mark::Refused), None, None], 3));
        page(&view).press("Open System Settings", &mut own);
        assert!(matches!(own.wishes()[..], [Wish::OpenSystemSettings]));
    }

    #[test]
    fn a_yes_that_only_a_new_start_sees_needs_one() {
        let mut own = Own::default();
        let mut view = asked(Lack::Screen, Way::Restart);
        view.lacks = [Lack::Screen].into();
        assert_eq!(marks(&view), [Some(Mark::Done), Some(Mark::Done), Some(Mark::Refused)]);
        page(&view).press("Restart Dardo", &mut own);
        assert!(matches!(own.todo[..], [Todo::Restart]));
    }

    #[test]
    fn whoever_is_new_and_has_nobody_chooses_one() {
        let (program, sign_in) = (Some(Missing::Program), Some(Missing::SignIn));
        for missing in [program, sign_in] {
            let view = without_claude(missing, false);
            let page = page(&view);
            assert_eq!(page.words()[1..3], ["Choose who thinks.", "Hear you"]);
            assert_eq!(page.options("Who thinks").1, None);
            assert_eq!((marks(&view), controls(&view)), ([None; 3], 3));
            assert_eq!(next(&view), Some(("Who thinks".into(), Step::Choose)));
        }
    }

    #[test]
    fn what_that_one_lacks_comes_under_its_key() {
        let view = without_claude(Some(Missing::Program), false);
        let mut own = Own::default();
        page(&view).choose("Who thinks", "Claude Code", &mut own);
        let asks = super::page(&view, &own);
        assert_eq!(asks.words()[1..3], ["Choose who thinks.", "Needs a paid Claude plan"]);
        asks.press("Install Claude Code", &mut own);
        assert!(matches!(own.wishes()[..], [Wish::Bring(who)] if who.id == "claude-code"));
        // It has come, and the page goes on with what goes where.
        let view = without_claude(None, false);
        own.choosing = None;
        let page = super::page(&view, &own);
        assert_eq!(page.words()[1], page_of(&installed()).words()[1]);
        assert_eq!(page.options("Who thinks").1, Some("Claude Code"));
        assert!(page.has("Allow"));
    }

    fn page_of(view: &View) -> Page {
        page(view)
    }

    #[test]
    fn whoever_is_signed_out_later_finds_that_here_at_once() {
        for (id, plan, in_the_menu) in [
            ("claude-code", "With your Claude plan", "Signed out of Claude"),
            ("chatgpt", "With your ChatGPT plan", "Signed out of ChatGPT"),
        ] {
            let view = lacking(id, Some(Missing::SignIn), false, ready());
            let page = page(&view);
            assert!(is_needed(&view) && page.words()[1..3] == ["Choose who thinks.", plan]);
            assert_eq!(marks(&view), [Some(Mark::Done); 3]);
            let mut own = Own::default();
            page.press("Sign in", &mut own);
            assert!(matches!(own.wishes()[..], [Wish::Bring(who)] if who.id == id));
            assert_eq!(next(&view).unwrap().0, in_the_menu);
        }
        let comes = lacking("claude-code", Some(Missing::Program), true, ready());
        assert_eq!(next(&comes).unwrap().1, Step::Wait);
    }

    #[test]
    fn whoever_lacks_a_key_hears_it_where_the_problems_are() {
        let mut view = samples::with_thinker("gemini", "", ready());
        view.thinker.as_mut().unwrap().can = false;
        assert!(!is_needed(&view), "the box says it, and opens the settings");
        assert!(page(&view).has("Paste your Gemini key"));
    }

    #[test]
    fn they_agree_only_to_what_they_can_read() {
        let view = View {
            sharing: None,
            ..installed()
        };
        assert!(!is_needed(&view) && controls(&view) == 3);
    }

    #[test]
    fn afterwards_it_is_only_there_to_read() {
        assert!(!is_needed(&ready()) && controls(&ready()) == 2);
        assert_eq!(marks(&ready()), [Some(Mark::Done); 3]);
        // Somebody new would get it.
        let asks = View { asks: true, ..ready() };
        assert!(is_needed(&asks) && page(&asks).has("Allow"));
    }
}
