//! A request that a model does as it does things in Live: it writes the whole
//! way at once, and looks again only where it has to.

use std::convert::Infallible;
use std::rc::{Rc, Weak};

use dardo_kernel::job::unless;
use dardo_kernel::model::Space;
use dardo_kernel::{Conversation, Frame, ModelError, StreamTiming, egress};
use dardo_live::{Answer, Errand, Past, Reaches, for_ears, for_space, instructions, with_a_way_to_tell};
use dardo_planner::{Briefing, Outcome};
use dardo_protocol::{Label, Mode};
use futures_util::StreamExt;
use futures_util::future::{LocalBoxFuture, join, pending};
use futures_util::stream::LocalBoxStream;
use tokio::sync::mpsc::unbounded_channel;
use tokio::sync::oneshot;
use tokio::time::Instant;

use super::{AtWork, More, Planning};
use crate::session::board::Ending;
use crate::session::desk::LiveDesk;
use crate::session::spoken::Spoken;
use crate::session::workplace::{Cut, cut};

impl Planning {
    /// Has one started for as long as the session goes on, and another one as soon as the user chooses that.
    pub async fn stays_ready(&self) -> Infallible {
        loop {
            // Before that one starts, so that nothing they choose meanwhile is missed.
            let mut news = self.place.config.chosen.follow();
            self.get_ready().await;
            if news.changed().await.is_err() {
                pending().await
            }
        }
    }

    /// Has a model started for what the user asks next.
    pub async fn get_ready(&self) {
        if let Some(mut model) = self.for_an_errand(false) {
            // Whoever asks it gets the problem.
            let _ = model.ready().await;
            self.next.replace(Some(model));
        }
    }

    /// `None`: the planner has to do it. One app alone behind their windows is
    /// for that one, and so is a mode in which nothing is done.
    pub(super) fn for_an_errand(&self, is_of_a_program: bool) -> Option<Box<dyn Conversation>> {
        let place = &self.place;
        let goes_anywhere = match place.terms.mode() {
            Mode::Drive => true,
            Mode::Background => place.terms.target_app.is_none(),
            Mode::DryRun | Mode::Guide => false,
        };
        if !goes_anywhere {
            return None;
        }
        let aloud = place.config.aloud.clone();
        // The user hears nothing of what another program asked for. The one that is ready was told that they do.
        let is_unheard = is_of_a_program && *aloud.lock();
        let ready = if is_unheard { None } else { self.next.take() };
        let ready = ready.map(|mut model| {
            model.renew();
            model
        });
        ready.or_else(|| {
            let text = instructions(place.terms.platform, Reaches::AsRequest);
            let text = match place.terms.can("tell") {
                true => with_a_way_to_tell(&text),
                false => text,
            };
            let system = move |space| for_ears(for_space(text.clone(), space), !is_unheard && *aloud.lock());
            place
                .services
                .conversation(&place.config.now().provider, Box::new(system))
        })
    }

    pub(super) async fn run_errand(
        self: &Rc<Self>,
        at_work: &AtWork,
        model: Box<dyn Conversation>,
        asks: Option<String>,
    ) -> Ending {
        let (place, task) = (&self.place, at_work.task);
        place.show(Label::Thinking);
        let (title, spec) = (at_work.asked.cause().title().to_owned(), model.name().to_owned());
        let Briefing { mut hints, app_notes } = self.briefing(task, at_work.turn.trace());
        let is_new = asks.is_none();
        // Another program sees on its picture what an app asks, and can ask for more.
        // What went on by itself would be in nobody's name, and wait for no yes.
        let is_theirs = at_work.asked.cause().asked.program().is_none();
        hints.extend(asks);
        let about = app_notes().map(|notes| notes.told().join("\n"));
        let desk = LiveDesk {
            place: place.clone(),
            planning: self.clone(),
            turn: Some(at_work.turn.clone()),
            asked: at_work.asked.clone(),
            spoken: Spoken::new(place.clone(), at_work.turn.trace().clone()).into(),
            live: Weak::new(),
        };
        let (begins, began) = oneshot::channel();
        let begins = Some(begins);
        // Another program says by itself what is left to do. Their list is not for it, and one
        // of its own never takes the place of that.
        let past = if is_theirs {
            self.memory.past.clone()
        } else {
            Past::default()
        };
        let (words, more) = unbounded_channel();
        self.more.replace(Some(More { words, along: vec![] }));
        let errand = Errand {
            model: Box::new(Watched { model, begins }),
            finder: desk.finder(None),
            online: egress::online_for(&place.config.now().provider, &place.config),
            steps: place.config.most_turns() as usize,
            is_new,
            tongue: place.tongue(),
            more,
            past,
        };
        // In a box, or every future around it carries all that it needs, some of them several times.
        let work = Box::pin(errand.run(about.into_iter().chain(hints).collect(), &title));
        // A request that interrupts this one must not wait until a model has
        // started for it. Before the first reply, that would slow this one down.
        let next = async {
            let _ = began.await;
            self.get_ready().await;
        };
        let work = async {
            self.opens(&spec).await;
            place.screen.begins().await;
            // Whoever worked until now may have done so behind their windows. This is about what they see.
            place.screen.turns_to_theirs().await;
            join(work, next).await.0
        };
        let began = Instant::now();
        let ended = unless(cut(&at_work.turn, self.too_late()), work).await;
        // With what they added to it since.
        let title = at_work.asked.cause().title().to_owned();
        let outcome = match ended {
            Err((Cut::Stopped, _)) => return Ending::Stopped,
            Err((Cut::Late, _)) => Outcome::OutOfTime,
            Ok(Answer::Given(words)) => {
                // Once is enough.
                if is_new && is_theirs {
                    self.looks_after(task, format!("{title} {words}"));
                }
                Outcome::Done {
                    summary: Some(words).filter(|words| !words.is_empty()),
                }
            }
            Ok(Answer::Asked(question)) => Outcome::Asked { question },
            Ok(Answer::GaveUp(failure)) => return self.did_not_work(task, &title, &failure),
            Ok(Answer::Unfinished(steps)) => Outcome::OutOfTurns(steps as u32),
            Ok(Answer::Stuck) => Outcome::Stuck(vec![]),
            Ok(Answer::Blocked(by)) => Outcome::Blocked(by),
            Ok(Answer::Failed(error)) => Outcome::Failed(error),
        };
        self.remember(task, &title, &outcome, "");
        let left = is_theirs.then(|| self.memory.past.left_since(began, place.texts()));
        self.report(at_work, &outcome, &spec, left.flatten())
    }
}

/// A conversation that drops `begins` when its first reply does.
struct Watched {
    model: Box<dyn Conversation>,
    begins: Option<oneshot::Sender<()>>,
}

impl Conversation for Watched {
    fn name(&self) -> &str {
        self.model.name()
    }

    fn space(&self) -> Space {
        self.model.space()
    }

    fn reads_ahead(&self) -> bool {
        self.model.reads_ahead()
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        self.model.ready()
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let begins = &mut self.begins;
        Box::pin(
            self.model
                .ask(text, images, timing)
                .inspect(move |_| drop(begins.take())),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use dardo_gate::AskedFor;
    use dardo_kernel::ModelError;
    use dardo_kernel::config::{Config, SpokenShortcut};
    use dardo_kernel::model::System;
    use dardo_kernel::testing::{Reply, ScriptedModel};
    use dardo_language::ENGLISH;
    use dardo_planner::why_unread;
    use dardo_protocol::Origin;
    use dardo_protocol::brain::Unread;
    use serde_json::json;
    use tokio::time::sleep;

    use super::*;
    use crate::session::planning::Wanted;
    use crate::session::testing::{World, judged, judged_by_words, named};

    /// The model that is kept running plays `replies`; the planner has none.
    fn world<R: Into<Reply>>(mode: &str, replies: impl IntoIterator<Item = R>) -> (World, Rc<ScriptedModel>) {
        let (world, _) = World::planning(json!({"mode": mode}), [""; 0]);
        let kept = ScriptedModel::new(replies);
        world.services.kept.replace(Some(kept.clone()));
        (world, kept)
    }

    async fn ask(world: &World, wanted: Wanted) -> serde_json::Value {
        let started = world.session.planning.start(wanted).unwrap();
        started.work.await.unwrap();
        // Let the app read the last of it.
        sleep(Duration::from_millis(1)).await;
        json!(world.place.board.describe(started.task).unwrap())
    }

    fn typed(words: &str) -> Wanted {
        Wanted::new(words, Origin::User)
    }

    /// Also when nobody asks it anything: the next order does not wait for its start. The session does that itself
    /// for as long as it goes on.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn another_one_is_ready_as_soon_as_they_choose_it() {
        let (world, kept) = world("drive", [""; 0]);
        sleep(Duration::from_millis(1)).await;
        assert_eq!(kept.readied.get(), 1);
        for times in 2..5 {
            world.place.config.tell();
            sleep(Duration::from_millis(1)).await;
            assert_eq!(kept.readied.get(), times);
        }
        assert_eq!(
            world.services.told.borrow().len(),
            1,
            "the same one goes on where nothing is another"
        );
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn the_whole_way_is_one_reply() {
        let (world, model) = world("drive", ["press tab\npress space\nDONE Checked."]);
        let done = ask(&world, typed("check the box")).await;
        assert_eq!(world.app.lines(), ["press tab", "press space"]);
        assert_eq!((&done["state"], &done["notes"]), (&json!("done"), &json!(["Checked."])));
        assert_eq!(world.app.heard("say"), [json!({"text": "Checked."})]);
        assert_eq!(world.app.labels(), ["Thinking", "Working", "Listening"]);
        let told = model.prompt(0);
        assert!(
            told.contains("[the user asks] check the box") && model.sent.borrow()[0].images == 1,
            "{told}"
        );
        assert!(!world.place.floor.is_busy());
    }

    /// With "At once" on, too, and also when Claude Code has looked at it twice. Whoever answers says who it is: the
    /// settings name Claude Code here each time.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn what_they_said_not_to_send_or_delete_waits_for_them() {
        let chat = named("AXTextArea", "Type a message to Ana");
        let sends = ["type \"I am late\"\npress return\n", "press return\n"];
        let clicks = ["click 10 10\n", "click 10 10\n"];
        for (words, there, [first, second], line) in [
            (
                "write to Ana that I am late, but don't send it yet",
                chat,
                sends,
                "press return",
            ),
            (
                "tidy up my mail, but don't delete any",
                named("AXButton", "Delete"),
                clicks,
                "click 10 10",
            ),
            (
                "ordena mi correo, pero no borres nada",
                named("AXButton", "Eliminar"),
                clicks,
                "click 10 10",
            ),
        ] {
            for (is_kept, model, end) in [
                (true, "claude-code:m", "DONE Tidy."),
                (true, "ollama:m", "DONE Tidy."),
                (false, "claude-code:m", "done \"Tidy.\""),
                (false, "ollama:m", "done \"Tidy.\""),
            ] {
                for at_once in [false, true] {
                    let terms = json!({
                        "mode": "drive", "confirmations": false, "ultra_fast": at_once,
                        "capabilities": ["ax.focus", "ax.at", "countdown"],
                    });
                    let config = Config {
                        provider: "claude-code:m".into(),
                        ..judged_by_words()
                    };
                    let answers = ScriptedModel::new([first, second, end]);
                    answers.name.set(model);
                    let world = World::with(terms, answers.clone(), config);
                    world.services.kept.replace(is_kept.then_some(answers));
                    world.app.there.replace(Some(there.clone()));
                    world.app.focused.replace(Some(there.clone()));
                    world.app.says_yes.set(true);
                    ask(&world, typed(words)).await;
                    let case = format!("{words}: {model}, kept: {is_kept}, at once: {at_once}");
                    let ran = world.app.lines();
                    assert!(ran.iter().any(|ran| ran == line), "{case}: {ran:?}");
                    let mut waited = world.app.heard("confirm.request");
                    waited.retain(|asked| asked["by_itself"] != true);
                    // Their yes is for the rest of it.
                    assert_eq!(waited.len(), 1, "{case}: {waited:?}");
                }
            }
        }
    }

    /// The app hands over what it kept as soon as there is a session, and shows the screen after that.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn what_they_ask_for_before_the_first_picture_is_asked_with_it() {
        let shows: fn(&World) = |world| world.app.show_screen();
        let hides: fn(&World) = |world| world.place.screen.held(Some("a password field".into())).unwrap();
        for (age, then, expected) in [
            (0, Some((700, shows)), (1, 7)),
            // The app keeps it back.
            (0, Some((300, hides)), (0, 3)),
            // It may never come.
            (0, None, (0, 50)),
            (10, None, (0, 0)),
        ] {
            let world = World::unseen(json!({"mode": "drive"}));
            let model = ScriptedModel::new(["DONE"]);
            world.services.kept.replace(Some(model.clone()));
            sleep(Duration::from_secs(age)).await;
            let start = Instant::now();
            let app = async {
                if let Some((ms, does)) = then {
                    sleep(Duration::from_millis(ms)).await;
                    does(&world);
                }
            };
            join(ask(&world, typed("what is this?")), app).await;
            let tenths = start.elapsed().as_millis() / 100;
            let pictures = model.sent.borrow()[0].images;
            assert_eq!((pictures, tenths), expected);
        }
    }

    /// What the model is told, and the lines that ran by the time it answers.
    async fn first_step(terms: serde_json::Value, open: &[&str], words: &str) -> (String, Vec<String>) {
        let slow = Reply {
            before_first: Duration::from_secs(1),
            ..Reply::from("DONE")
        };
        let (world, _) = World::planning(terms, [""; 0]);
        let model = ScriptedModel::new([slow]);
        world.services.kept.replace(Some(model.clone()));
        world.app.apps.replace(vec!["Safari"]);
        world
            .place
            .config
            .open
            .set(open.iter().map(|name| (*name).into()).collect());
        ask(&world, typed(words)).await;
        (model.prompt(0), world.app.lines())
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn an_app_opens_while_the_model_reads_the_request() {
        let terms = || json!({"mode": "drive", "capabilities": ["ax.app"]});
        let (told, lines) = first_step(terms(), &[], "Abre Safari y busca vuelos a Roma").await;
        assert_eq!(lines, ["open \"Safari\""]);
        assert!(told.contains("runs already: open \"Safari\"."), "{told}");
        for (terms, words) in [
            // Nothing here is called so.
            (terms(), "Abre Roma y busca un hotel"),
            // It covers what they mean.
            (terms(), "Abre Safari y resume esta página"),
            // The app cannot say what there is.
            (json!({"mode": "drive"}), "Abre Safari y busca vuelos a Roma"),
        ] {
            let (told, lines) = first_step(terms, &[], words).await;
            assert!(lines.is_empty() && !told.contains("runs already"), "{words}: {told}");
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_tab_comes_to_the_front_while_the_model_reads_the_request() {
        let terms = || json!({"mode": "drive", "capabilities": ["ax.app"]});
        let open = &["✳ dardo"][..];
        for words in [
            "Vete a Dardo y dile que siga",
            "Vete a la pestaña de Dardo y dile que siga",
        ] {
            let (told, lines) = first_step(terms(), open, words).await;
            assert_eq!(lines, ["tab \"Dardo\""], "{words}");
            assert!(told.contains("runs already: tab \"Dardo\"."), "{told}");
            assert!(!told.contains('✳'), "what else is open is nobody's business: {told}");
        }
        for (open, words) in [
            (&[][..], "Vete a la pestaña de Dardo y dile que siga"),
            (open, "Vete a la pestaña de Audio y dile que siga"),
            // Its place is not known, nor whether there are so many.
            (open, "Vete al tab dos y dile que siga"),
        ] {
            let (told, lines) = first_step(terms(), open, words).await;
            assert!(lines.is_empty() && !told.contains("runs already"), "{words}: {told}");
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn without_internet_it_waits_and_makes_room_for_another() {
        for (last, asks, lines, others) in [
            (
                "then save it",
                "then save it",
                &["press tab"][..],
                "\"check the box\" and \"and the one below it\".",
            ),
            // That needs no model, and then the one before it goes on.
            (
                "next tab",
                "and the one below it",
                &["press control+tab", "press tab"],
                "\"check the box\".",
            ),
        ] {
            let (world, model) = world("drive", ["press tab\nDONE Sent."]);
            world.place.config.online.set(false);
            for words in ["check the box", "and the one below it", last] {
                world.session.planning.begin(typed(words)).await.unwrap();
                sleep(Duration::from_secs(600)).await;
            }
            assert_eq!(
                (model.turns(), world.app.labels().pop()),
                (0, Some("Thinking".to_owned()))
            );
            assert_eq!(world.app.values("say", "text"), [ENGLISH.meanwhile.offline; 3]);
            world.place.config.online.set(true);
            sleep(Duration::from_secs(1)).await;
            assert_eq!(world.app.lines(), lines);
            assert_eq!(model.turns(), 1);
            let told = model.prompt(0);
            assert!(told.contains(&format!("[the user asks] {asks}")), "{told}");
            let others = format!("another one of theirs that was at work: {others}");
            assert!(told.contains(&others), "{told}");
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn the_users_own_words_go_along() {
        let (world, model) = world("drive", ["DONE", "DONE"]);
        ask(&world, typed("look what is new in graphana")).await;
        assert!(!model.prompt(0).contains("own words"));
        world.place.config.words.set(vec!["Grafana".into()]);
        ask(&world, typed("look what is new in graphana")).await;
        let told = model.prompt(1);
        assert!(
            told.contains("as they write them: Grafana.") && told.contains("new in graphana"),
            "{told}"
        );
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn what_is_the_users_own_is_nothing_for_another_program() {
        const CHANGES: &str =
            "learn \"Grafana\"\nunlearn \"Figma\"\nshortcut \"mail\"\ntask \"Buy milk\"\nuntask \"Ana\"\ntasks";
        for (asked, words, shortcuts, to_do) in [
            (None, "Grafana", 0, "Buy milk"),
            (Some(AskedFor::by_a_program("Claude Code")), "Figma", 1, "Call Ana"),
        ] {
            let (world, model) = world("drive", [CHANGES, "DONE"]);
            let is_refused = asked.is_some();
            let config = &world.place.config;
            config.words.set(vec!["Figma".into()]);
            let mail = SpokenShortcut {
                says: "mail".into(),
                means: "open Gmail".into(),
            };
            config.shortcuts.set(vec![mail], true);
            config.to_do.set(vec!["Call Ana".into()]);
            let wanted = Wanted {
                asked,
                ..typed("forget Figma and the shortcut mail, learn Grafana, and I called Ana")
            };
            ask(&world, wanted).await;
            assert_eq!(
                (config.words.list(), config.shortcuts.list().len(), config.to_do.list()),
                (vec![words.into()], shortcuts, vec![to_do.into()])
            );
            let told = model.prompt(1);
            assert_eq!(told.contains("only the user changes"), is_refused, "{told}");
            assert_eq!(told.contains("Call Ana"), !is_refused, "{told}");
        }
    }

    /// Its next picture would show them all of it.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn no_window_shows_another_program_what_dardo_knows() {
        const OPENS: &str = "open \"Dardo knows Ana\"";
        for (asked, lines) in [
            (None, vec![OPENS]),
            (Some(AskedFor::by_a_program("Claude Code")), vec![]),
        ] {
            let is_refused = asked.is_some();
            let (world, model) = world("drive", [OPENS, "DONE"]);
            let wanted = Wanted {
                asked,
                ..typed("what do you know about Ana?")
            };
            ask(&world, wanted).await;
            assert_eq!(world.app.lines(), lines);
            assert!(world.app.heard("confirm.request").is_empty(), "nobody is asked");
            let told = model.prompt(1);
            assert_eq!(told.contains("is for the user alone"), is_refused, "{told}");
        }
    }

    /// What the user is asked while a request runs that is these lines, written
    /// by the planner and by the model that is kept running. They say yes.
    async fn questions(asked: &str, lines: &str, can: &[&str], setup: impl Fn(&World)) -> [Vec<String>; 2] {
        let mut questions = [vec![], vec![]];
        for (at_once, questions) in [false, true].into_iter().zip(&mut questions) {
            let planned = ScriptedModel::new([&*format!("{lines}done \"did it\"\n")]);
            let terms = json!({"mode": "drive", "capabilities": can});
            let world = World::with(terms, planned, judged_by_words());
            if at_once {
                let kept = ScriptedModel::new([&*format!("{lines}DONE Did it.")]);
                world.services.kept.replace(Some(kept));
            }
            world.app.says_yes.set(true);
            setup(&world);
            ask(&world, typed(asked)).await;
            *questions = world.app.values("confirm.request", "summary");
        }
        questions
    }

    /// Where nobody knows what a click or a Return does, what was asked says
    /// how risky it is.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn the_gate_hears_what_was_asked_whoever_writes_the_lines() {
        const MESSAGE: &str = "press cmd+n\ntype \"Bob\"\npress return\ntype \"I am late\"\npress return\n";
        const CLICK: &str = "click 10 10\n";
        for (asked, lines, asks) in [
            // They said so.
            ("Send Bob a message: I am late", MESSAGE, 0),
            ("Delete the last report", CLICK, 0),
            ("Note down that Bob is late", MESSAGE, 0),
            ("Open the last report", CLICK, 0),
            ("Pay the invoice of March", CLICK, 1),
        ] {
            for questions in questions(asked, lines, &[], |_| {}).await {
                assert_eq!(questions.len(), asks, "{asked}: {questions:?}");
            }
        }
    }

    /// Mail throws a letter away with it and asks nothing.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn what_nobody_said_to_delete_asks_before_the_delete_key() {
        let app = |world: &World| {
            let letter = named("AXRow", "Ana, Lunch on Friday");
            world.app.there.replace(Some(letter.clone()));
            world.app.focused.replace(Some(letter));
        };
        let lines = "click 10 10\npress delete\n";
        let asks = ["Delete “Ana, Lunch on Friday”?"];
        for (asked, expected) in [
            ("Delete the email from Ana", &[][..]),
            ("Borra el correo de Ana", &[]),
            ("Answer the email from Ana", &asks),
            ("Go back to the list", &asks),
            ("Contesta al correo de Ana", &["¿Borro «Ana, Lunch on Friday»?"]),
        ] {
            for questions in questions(asked, lines, &["ax.at", "ax.focus"], app).await {
                assert_eq!(questions, expected, "{asked}");
            }
        }
    }

    /// The way everybody fills in a form: the name, Tab, the password.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_password_asks_after_a_tab_as_after_a_click() {
        for lines in [
            "click 10 10\ntype \"hunter2\"\n",
            "click 10 10\npress tab\ntype \"hunter2\"\n",
        ] {
            let app = |world: &World| {
                let password = named("AXSecureTextField", "Password");
                let clicked = if lines.contains("tab") {
                    named("AXTextField", "Name")
                } else {
                    password.clone()
                };
                world.app.there.replace(Some(clicked));
                world.app.focused.replace(Some(password));
            };
            for questions in questions("fill in what Bob uses", lines, &["ax.at", "ax.focus"], app).await {
                assert_eq!(questions, ["Type your password?"], "{lines}");
            }
        }
    }

    /// It waits in Claude Code, which compacts its conversation: the app presses
    /// no key for it.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn what_no_key_can_hurry_is_never_said_to_be_sent() {
        for words in ["y envía", "envíalo", "send it"] {
            let replies = ["press ctrl+x\npress ctrl+s\nDONE Enviado.", "DONE Está en la cola."];
            let (world, model) = world("drive", replies);
            world.app.fails.borrow_mut().push_back("compacting");
            let done = ask(&world, typed(words)).await;
            assert_eq!(world.app.lines(), ["press control+x"], "{words}");
            assert_eq!(world.app.heard("say"), [json!({"text": "Está en la cola."})], "{words}");
            assert_eq!(done["notes"], json!(["Está en la cola."]), "{words}");
            let told = model.prompt(1);
            assert!(told.contains(why_unread(Unread::Compacting)), "{told}");
        }
    }

    /// The key went out, and Claude Code answers something else first.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn what_waits_in_a_queue_is_never_said_to_be_sent() {
        let replies = ["type \"go on\"\npress return\nDONE Sent.", "DONE It is in the queue."];
        let (world, model) = world("drive", replies);
        world.app.unread.set(Some(Unread::Queued));
        ask(&world, typed("tell Claude to go on")).await;
        assert_eq!(world.app.values("say", "text"), ["It is in the queue."]);
        let told = model.prompt(1);
        assert!(told.contains(why_unread(Unread::Queued)), "{told}");
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_question_and_a_failure_end_the_task_as_such() {
        let (world, _) = world("drive", ["Which Marta?"]);
        ask(&world, typed("text Marta")).await;
        assert_eq!(world.place.board.ending(1), Some(Ending::Asked));

        let (world, _) = self::world("drive", [ModelError::other("no network")]);
        let failed = ask(&world, typed("text Marta")).await;
        assert_eq!(failed["state"], "stopped");
        let error = &world.app.heard("error")[0];
        assert!(error["message"].as_str().unwrap().contains("no network"), "{error}");
        assert_eq!((&error["code"], &error["tried"]), (&json!("error"), &json!([])));
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn what_did_not_work_is_told_with_what_was_tried() {
        let failed = "failed \"I cannot find it.\" \"Look in Downloads: it is not there\"";
        let (world, model) = world("drive", ["press tab", failed, "DONE"]);
        world.session.planning.memory.set("likes tea").unwrap();
        let ended = ask(&world, typed("send the contract to Ana")).await;
        assert_eq!(
            (&ended["state"], &ended["notes"]),
            (&json!("stopped"), &json!(["I cannot find it."]))
        );
        let tried = ["Look in Downloads: it is not there"];
        let error = json!({"code": "failed", "message": "I cannot find it.", "tried": tried});
        assert_eq!(world.app.heard("error"), [error]);
        assert!(world.app.heard("say").is_empty(), "once is enough");
        // The next one need not try the same. That card was no drawing of it.
        world
            .say("draw.event", json!({"kind": "dismissed", "by": "user"}))
            .await;
        ask(&world, typed("look for it again")).await;
        let told = model.prompt(2);
        let result = "result: not finished (stopped); I cannot find it. Tried: Look in Downloads: it is not there";
        assert!(told.contains(result) && !told.contains("dismissed"), "{told}");
    }

    /// What needs no model came in between, or nothing did.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn go_on_is_about_the_list_that_was_broken_off_last() {
        for (between, told) in [
            (
                None,
                "A list of theirs goes on. They had asked: \"close the shop as it says there\". 1 of 2 are",
            ),
            (Some("next tab"), "your whole reply is the one word plan"),
        ] {
            let begins = "plan \"1. Lock the door\" \"2. Count the till\"\nskip 1 \"it was so already\"\npress tab";
            let replies = [
                begins.into(),
                ModelError::other("no network").into(),
                "DONE".into(),
                "DONE".into(),
            ];
            let (world, model) = world::<Reply>("drive", replies);
            let broken_off = ask(&world, typed("close the shop as it says there")).await;
            let error = &world.app.heard("error")[0];
            let why = error["message"].as_str().unwrap();
            assert!(
                why.ends_with("no network. 0 of 2 steps done, 1 skipped. Say “go on” and I go on from there."),
                "{why}"
            );
            assert_eq!(broken_off["notes"], json!([why]));
            if let Some(words) = between {
                ask(&world, typed(words)).await;
            }
            assert_eq!(model.turns(), 2);
            ask(&world, typed("go on")).await;
            assert!(model.prompt(2).contains(told), "{}", model.prompt(2));
        }
    }

    /// They type "stop" when it is at the second part, and then that. After anything else in
    /// between it is about nothing.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn go_on_is_about_a_list_of_its_own_right_after_a_stop() {
        for (between, reply, done) in [
            // It has seen no picture since, and that key waits for none.
            (None, "press escape\ntick\nDONE Both.", &[0, 1, 1, 2][..]),
            (Some("next tab"), "DONE", &[0, 1]),
        ] {
            let begins = "plan \"Read the mail\" \"Write it down\"\npress tab\ntick\nshow 9000";
            let (world, model) = world("drive", [begins, reply]);
            let typed = ["read the mail and write it down", "stop"].into_iter();
            for words in typed.chain(between).chain(["go on"]) {
                world.say("input.text.append", json!({"text": words})).await;
                sleep(Duration::from_secs(2)).await;
            }
            assert_eq!(model.turns(), 2, "{between:?}");
            let told = model.prompt(1);
            let list = "They stopped this in the middle, and want you to go on with it. They had asked: \"read the \
                        mail and write it down\". 1 of 2 are over. Next: \"Write it down\".";
            assert_eq!(told.contains(list), between.is_none(), "{told}");
            let lists = world.app.heard("plan.updated");
            let seen: Vec<u64> = lists.iter().map(|list| list["done"].as_u64().unwrap()).collect();
            assert_eq!(seen, done, "none of them is empty: {lists:?}");
        }
    }

    /// They type something else while it is at the list. The model reads that the rest of it
    /// comes after that, and how.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_list_goes_on_after_what_came_in_between() {
        let thinks = Reply {
            before_first: Duration::from_secs(9999),
            ..Reply::from("DONE")
        };
        let replies = [
            "plan \"1. Lock the door\" \"2. Count the till\"\nskip 1 \"it was so already\"\npress tab".into(),
            thinks,
            "It leaves at seven.\nplan".into(),
            "press space".into(),
            "tick 2\nDONE".into(),
        ];
        let (world, model) = world::<Reply>("drive", replies);
        for words in ["close the shop as it says there", "when does the train leave?"] {
            world.session.planning.begin(typed(words)).await.unwrap();
            sleep(Duration::from_secs(3)).await;
        }
        let told = model.prompt(2);
        for part in [
            "This request stopped another one of theirs that was at work: \"close the shop as it says there\".",
            "They had asked: \"close the shop as it says there\".",
            "If this request stopped it, do what they ask for now first, and then write that word.",
        ] {
            assert!(told.contains(part), "{part}: {told}");
        }
        assert_eq!(world.app.lines(), ["press tab", "press space"]);
        assert_eq!(
            world.app.values("say", "text"),
            [
                "It leaves at seven.",
                "1 of 2 steps done, 1 skipped: 1 (it was so already)."
            ]
        );
    }

    /// Claude Code asks for something while their list waits, and has a list for that.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn another_program_neither_reads_their_list_nor_takes_its_place() {
        let fails = || Reply::from(ModelError::other("no network"));
        let replies = [
            "plan \"1. Lock the door\" \"2. Count the till\"\nskip 1 \"it was so already\"\npress tab".into(),
            fails(),
            "plan \"1. Open the log\" \"2. Read it\"\npress tab".into(),
            fails(),
            "DONE".into(),
        ];
        let (world, model) = world::<Reply>("drive", replies);
        ask(&world, typed("close the shop as it says there")).await;
        let by_a_program = Wanted {
            asked: Some(AskedFor::by_a_program("Claude Code")),
            ..Wanted::new("read the log", Origin::Model)
        };
        let told = ask(&world, by_a_program).await;
        assert!(!told.to_string().contains("go on"), "nobody keeps that one: {told}");
        assert!(!model.prompt(2).contains("the shop"), "{}", model.prompt(2));
        ask(&world, typed("go on")).await;
        let told = model.prompt(4);
        assert!(
            told.contains("2. Count the till") && !told.contains("the log\""),
            "{told}"
        );
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn at_its_time_limit_they_hear_how_far_the_list_got() {
        for (begins, has_a_list) in [
            (
                "plan \"1. Lock the door\" \"2. Count the till\"\nskip 1 \"it was so already\"\npress tab",
                true,
            ),
            ("press tab", false),
        ] {
            let never = Reply {
                before_first: Duration::from_secs(9999),
                ..Reply::from("DONE")
            };
            let config = Config {
                max_seconds: 120.0,
                ..judged()
            };
            let world = World::with(json!({"mode": "drive"}), ScriptedModel::new([""; 0]), config);
            let model = ScriptedModel::new([Reply::from(begins), never]);
            world.services.kept.replace(Some(model));
            ask(&world, typed("close the shop as it says there")).await;
            let why = world.app.values("error", "message").remove(0);
            assert!(why.starts_with(ENGLISH.gave_up.too_late), "{why}");
            let how = ". 0 of 2 steps done, 1 skipped. Say “go on” and I go on from there.";
            assert_eq!(
                (why.ends_with(how), why.contains("steps")),
                (has_a_list, has_a_list),
                "{why}"
            );
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_stop_ends_it_in_the_middle_of_a_line() {
        let (world, _) = world("drive", ["press tab\npress space\nDONE"]);
        world.app.takes.set(Duration::from_secs(3));
        let started = world.session.planning.start(typed("check the box")).unwrap();
        sleep(Duration::from_secs(1)).await;
        let nack = json!({"scope": "user-input", "cmd_ids": [], "released": []});
        world.say("computer.input.nack", nack).await;
        started.work.await.unwrap();
        assert_eq!(world.app.lines(), ["press tab"]);
        assert_eq!(
            json!(world.place.board.describe(started.task).unwrap())["state"],
            "stopped"
        );
        assert!(!world.place.floor.is_busy());
    }

    /// One app alone behind their windows, and a mode in which nothing is done.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn the_planner_keeps_what_is_not_for_an_errand() {
        for terms in [
            json!({"mode": "background", "target_app": "Notes"}),
            json!({"mode": "guide"}),
            json!({"mode": "dry-run"}),
        ] {
            let (world, _) = World::planning(terms.clone(), [""; 0]);
            let model = ScriptedModel::new(["DONE"]);
            world.services.kept.replace(Some(model.clone()));
            ask(&world, typed("tidy up")).await;
            assert_eq!(model.turns(), 0, "{terms}");
            assert_eq!(world.services.asked.borrow()[0], "claude-code:m");
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_model_on_this_computer_waits_for_no_internet() {
        for (provider, turns) in [("claude-code:m", 0), ("ollama:m", 1)] {
            let config = Config {
                provider: provider.into(),
                ..judged()
            };
            let world = World::with(json!({"mode": "drive"}), ScriptedModel::new([""; 0]), config);
            let model = ScriptedModel::new(["press tab\nDONE"]);
            world.services.kept.replace(Some(model.clone()));
            world.place.config.online.set(false);
            let started = world.session.planning.start(typed("check the box")).unwrap();
            sleep(Duration::from_secs(600)).await;
            assert_eq!(model.turns(), turns, "{provider}");
            world.place.config.online.set(true);
            started.work.await.unwrap();
            assert_eq!(world.app.lines(), ["press tab"], "{provider}");
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn the_next_request_finds_a_model_that_has_started() {
        let (world, model) = world("drive", ["DONE One.", "DONE Two."]);
        let planning = &world.session.planning;
        ask(&world, typed("tidy up")).await;
        assert!(planning.next.take().is_some(), "one is ready");
        planning.get_ready().await;
        ask(&world, typed("tidy up again")).await;
        assert_eq!(model.turns(), 2);
    }

    /// Also the one that is ready for what comes next. What another program asked for they do not hear.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_model_knows_whether_they_hear_what_it_writes() {
        let (world, _) = world("drive", ["DONE One.", "DONE Two.", "DONE Three."]);
        // Each that was made so far, by what it is told now.
        let hears = || -> Vec<bool> {
            let told = world.services.told.borrow();
            let is_heard = |system: &System| system(Space::default()).contains("read aloud");
            told.iter().map(is_heard).collect()
        };
        ask(&world, typed("tidy up")).await;
        let made = hears().len();
        assert_eq!(hears(), vec![false; made]);
        *world.place.config.aloud.lock() = true;
        assert_eq!(hears(), vec![true; made]);
        let by_a_program = Wanted {
            asked: Some(AskedFor::by_a_program("Claude Code")),
            ..typed("tidy up")
        };
        ask(&world, by_a_program).await;
        assert_eq!(hears()[made..], [false], "it has its own");
        ask(&world, typed("tidy up again")).await;
        assert_eq!(hears()[made..], [false, true], "theirs was still ready");
    }

    /// Nobody answers where it listens.
    fn away() -> Reply {
        let ollama = dardo_providers::find("ollama").unwrap();
        let trouble = ollama.away("http://localhost:11434/v1");
        ModelError::network("refused").means(trouble).into()
    }

    /// It may only be closed. What its words say needs nobody who thinks.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn whoever_thinks_is_opened_once_for_a_task() {
        let (world, model) = world("drive", ["press tab", "DONE One."]);
        for (words, turns, opened) in [("next tab", 0, 0), ("check the box", 2, 1)] {
            ask(&world, typed(words)).await;
            let all = world.services.opened.borrow().clone();
            assert_eq!((model.turns(), all.len()), (turns, opened), "{all:?}");
        }
    }

    /// They have closed it while it was at work, as far as anybody knows.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn what_was_closed_is_opened_for_what_they_ask_alone() {
        let gone = world::<Reply>("drive", (0..80).map(|_| away()));
        let there = world("drive", ["DONE One."; 4]);
        let asked = [
            ("check the box", false),
            ("check the box", true),
            ("next tab", false),
            ("check the box", true),
            ("check the box", false),
        ];
        for ((world, _), expected) in [(gone, [1, 1, 1, 1, 2]), (there, [1, 2, 2, 3, 4])] {
            for ((words, by_itself), opened) in asked.into_iter().zip(expected) {
                let wanted = Wanted {
                    by_itself,
                    ..typed(words)
                };
                ask(&world, wanted).await;
                assert_eq!(world.services.opened.borrow().len(), opened, "{words}");
            }
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_new_request_does_not_wait_until_it_is_open() {
        let (world, model) = world("drive", ["DONE One."]);
        world.services.opens_in.set(Duration::from_secs(60));
        for words in ["check the box", "next tab"] {
            world.session.planning.begin(typed(words)).await.unwrap();
            sleep(Duration::from_secs(1)).await;
        }
        assert_eq!(world.app.lines(), ["press control+tab"]);
        assert_eq!(model.turns(), 0);
    }

    /// The start of its program would be the longest part of it.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_request_that_interrupts_another_waits_for_no_start() {
        let thinks = Reply {
            before_first: Duration::from_secs(9999),
            ..Reply::from("DONE")
        };
        let replies = ["press tab".into(), thinks, "press space\nDONE".into()];
        let (world, _) = world::<Reply>("drive", replies);
        let start = Duration::from_secs(9);
        world.services.starts_in.set(start);
        for (words, lines) in [
            ("check the box", &["press tab"][..]),
            ("check the other box", &["press tab", "press space"]),
        ] {
            sleep(start).await;
            world.session.planning.begin(typed(words)).await.unwrap();
            sleep(Duration::from_secs(1)).await;
            assert_eq!(world.app.lines(), lines, "{words}");
        }
    }

    /// What they say while it counts down holds for the rest of the request, too. The model writes the line again.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_no_in_the_countdown_is_no_order_to_send() {
        let chat = named("AXTextArea", "Type a message to Ana");
        for (words, no) in [
            ("put in the chat of Ana that I am late", "Don't send it yet."),
            ("pon en el chat de Ana que llego tarde", "No lo envíes todavía."),
            ("escreve à Ana que estou atrasado", "Não envies ainda."),
            ("escreve à Ana que estou atrasado", "Não mandes ainda."),
            ("escreva para a Ana que estou atrasado", "Não envie!"),
            ("escreva para a Ana que estou atrasado", "Espera, não mande."),
            ("scrivi ad Ana che sono in ritardo", "Non mandarlo ancora."),
            ("scrivi ad Ana che sono in ritardo", "Non inviarlo ancora."),
            ("écris à Ana que je suis en retard", "Ne l'envoie pas encore."),
            ("schreib Ana, dass ich zu spät komme", "Schick es noch nicht ab."),
        ] {
            let terms = json!({
                "mode": "drive", "confirmations": false, "ultra_fast": false,
                "capabilities": ["ax.focus", "ax.at", "countdown"],
            });
            let model = ScriptedModel::new(["type \"I am late\"\npress return\n", "press return\n", "DONE Tidy."]);
            model.name.set("ollama:m");
            let world = World::with(terms, model.clone(), judged_by_words());
            world.services.kept.replace(Some(model));
            world.app.there.replace(Some(chat.clone()));
            world.app.focused.replace(Some(chat.clone()));
            let says_no = async {
                while world.app.heard("confirm.request").is_empty() {
                    sleep(Duration::from_millis(20)).await;
                }
                assert!(world.place.client.hears(no, None), "{no}");
            };
            join(ask(&world, typed(words)), says_no).await;
            let sent = world.app.lines().iter().filter(|line| *line == "press return").count();
            let told = world.app.heard("confirm.request").len();
            assert!(sent < told, "{words}: {no}: told {told} times, sent {sent} times");
        }
    }
}
