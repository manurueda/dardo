//! Every way in which a talk ends, and what becomes then of what nobody can take back. It goes out only when their last
//! words were heard whole and ask for it.

use super::*;

const SENDS: &str = "then send it";
const YES: &str = "yes, do that";
const NO: &str = "no, not to her";
const HALF: &str = "yes, and also the";

/// What waits for their last word while they begin to talk once more.
#[derive(Clone, Copy, Debug)]
enum Waits {
    /// A line of the question that they asked: something has come of that by now.
    Line,
    /// The first line of it, so all of it can still be asked anew.
    FirstLine,
    /// A line of something that stands on the list.
    OnTheList,
    /// Nobody has begun with it.
    NotBegun,
}

/// What ends the talk.
#[derive(Clone, Copy, Debug)]
enum Ends {
    /// They say nothing more.
    Silence,
    /// They press the button of the app or close the lid: it sends nothing but zeros until it is told that they have
    /// finished.
    Button,
    /// They only cough after it.
    Cough,
    /// Nobody hears them any more: a call, another microphone or none, the settings, or they have said "mute".
    Off,
    Esc,
    /// The session ends, or goes on with another account or model.
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Then {
    Goes,
    /// They are asked first.
    Asks,
    Stays,
}

/// When it ends; what the speech model reads in their last sentence (`None`: it fails), and how long that takes; how
/// long they are silent before the end, both in milliseconds; what ends it; and what becomes of what waits.
type Row = (&'static str, Option<&'static str>, u64, usize, Ends, Then);

#[rustfmt::skip]
const ALL: [Row; 27] = [
    ("they have finished", Some(YES), 0, 1_000, Ends::Silence, Then::Goes),
    ("they have finished with a no", Some(NO), 0, 1_000, Ends::Silence, Then::Stays),
    ("they do not find the word", Some(HALF), 0, 1_000, Ends::Silence, Then::Asks),
    ("nobody understands it", None, 0, 1_000, Ends::Silence, Then::Asks),
    ("nobody understands it, and they cough", None, 0, 1_000, Ends::Cough, Then::Asks),
    ("they only cough", Some(""), 0, 1_000, Ends::Silence, Then::Goes),
    ("the button in the first moment of a word", Some(""), 0, 0, Ends::Button, Then::Asks),
    ("the same, behind a yes", Some(YES), 0, 0, Ends::Button, Then::Asks),
    ("the button once they have finished", Some(YES), 0, 200, Ends::Button, Then::Goes),
    ("in the middle of a word", Some(YES), 0, 0, Ends::Off, Then::Asks),
    ("between two words", Some(YES), 0, 40, Ends::Off, Then::Asks),
    ("before anybody has read it", Some(YES), 1_000, 300, Ends::Off, Then::Asks),
    ("in the pause after it", Some(YES), 0, 200, Ends::Off, Then::Goes),
    ("in the pause after a name", Some("yes, to Ada"), 0, 200, Ends::Off, Then::Goes),
    ("in the pause after a no", Some(NO), 0, 200, Ends::Off, Then::Stays),
    ("while they look for a word", Some(HALF), 0, 200, Ends::Off, Then::Asks),
    ("in the pause after what nobody understands", None, 0, 200, Ends::Off, Then::Asks),
    ("a while after what nobody understands", None, 0, 1_000, Ends::Off, Then::Asks),
    ("they mute it by a word", Some("mute"), 0, 1_000, Ends::Off, Then::Goes),
    ("the button of the app after a yes", Some(YES), 0, 3_000, Ends::Off, Then::Goes),
    ("the button of the app after a no", Some(NO), 0, 3_000, Ends::Off, Then::Stays),
    ("the button of the app in the middle of a sentence", Some(HALF), 0, 3_000, Ends::Off, Then::Asks),
    ("Esc in the middle of a word", Some(YES), 0, 0, Ends::Esc, Then::Stays),
    ("Esc in the pause", Some(YES), 0, 200, Ends::Esc, Then::Stays),
    ("it is gone in the middle of a word", Some(YES), 0, 0, Ends::Gone, Then::Stays),
    ("it is gone in the pause", Some(YES), 0, 200, Ends::Gone, Then::Stays),
    ("it is gone before anybody has read it", Some(YES), 1_000, 300, Ends::Gone, Then::Stays),
];

impl Waits {
    /// What they said before, what came of it, and the line that the Director wrote.
    fn before(self) -> (Vec<&'static str>, Vec<Reply>, Option<Line>) {
        let (mail, sends) = ("press cmd+1\nDONE Here.", "press enter\nDONE Sent.");
        match self {
            Waits::Line => {
                let both = "press cmd+1\npress enter\nDONE Sent.";
                (vec!["open the mail and send it"], vec![both.into()], None)
            }
            // They talk again by the time it comes.
            Waits::FirstLine => (vec!["send the mail"], vec![after(1_500, sends)], None),
            Waits::OnTheList => {
                let sends = "press cmd+2\npress enter\nDONE Sent.";
                (
                    vec!["open the mail", SENDS],
                    vec![mail.into(), sends.into()],
                    Some(now(10, SENDS)),
                )
            }
            Waits::NotBegun => {
                let ready = Line::Ready(10, Step::Do(SENDS.into()));
                (
                    vec!["open the mail", SENDS],
                    vec![mail.into(), sends.into()],
                    Some(ready),
                )
            }
        }
    }

    /// They have talked for two seconds, and it waits. Whoever reads those `words` whole lets it go, unless they are a
    /// no. `is_asked`: then the model hears of them.
    async fn while_they_say(self, words: Option<&str>, reads_for: u64, is_asked: bool) -> WithAList {
        let (said, mut replies, line) = self.before();
        let is_no = words == Some(NO);
        let undoes = is_no.then(|| Line::Undo(if line.is_some() { 10 } else { 1 }));
        replies.extend(is_asked.then(|| "press enter\nDONE Sent.".into()));
        replies.push("DONE".into());
        let ear = ScriptedRecognizer::new(ok(&said));
        let last = words.map(str::to_owned).ok_or(SpeechError::Status(500));
        ear.texts.borrow_mut().extend([last, Ok("(cough)".into())]);
        let director = Rc::new(Script::default());
        let lines = line.into_iter().chain(undoes);
        director.answers.borrow_mut().extend(lines.map(|line| writes([line])));

        let call = WithAList::with(ear.clone(), replies, director).await;
        let desk = &call.world.desk;
        let (first_takes, ran): (_, &[&str]) = match self {
            Waits::Line => (800, &["press cmd+1", "press enter"]),
            Waits::FirstLine => (800, &["press enter"]),
            Waits::OnTheList => (3_000, &["press cmd+1", "press cmd+2", "press enter"]),
            Waits::NotBegun => (3_000, &["press cmd+1"]),
        };
        if !matches!(self, Waits::NotBegun) {
            sends_after(desk, ran.len() - 1);
        }
        desk.takes.set(Duration::from_millis(first_takes));
        call.talks(600, 1_000).await;
        if said.len() > 1 {
            desk.takes.set(Duration::from_millis(100));
            call.talks(600, 800).await;
        }
        ear.delay.set(Duration::from_millis(reads_for));
        call.hear(speech(2_000)).await;
        assert_eq!(call.ran(), ran, "it is only tried: {self:?}, {:?}", call.states());
        call
    }
}

/// How many times it went out, and how many times they were asked first.
fn went_out(ran: &[String]) -> (usize, usize) {
    let count = |of: &str| ran.iter().filter(|line| *line == of).count();
    (count("press enter"), count("asks: press enter"))
}

#[tokio::test(start_paused = true)]
async fn what_nobody_can_take_back_goes_out_unasked_only_after_words_that_were_heard_whole() {
    let mut wrong = vec![];
    for waits in [Waits::Line, Waits::FirstLine, Waits::OnTheList, Waits::NotBegun] {
        for (when, words, reads_for, silent, ends, then) in ALL {
            // What somebody reads behind the first line is one question with it.
            let is_read = words == Some(HALF) && silent > 200 || words == Some(YES) && matches!(ends, Ends::Button);
            let is_one = matches!(waits, Waits::FirstLine) && is_read;
            let is_asked = is_one || then == Then::Goes;
            let mut story = ((0, 0), true, vec![]);
            plays(async {
                let call = waits.while_they_say(words, reads_for, is_asked).await;
                call.hear(quiet(silent)).await;
                let mut is_over = true;
                match ends {
                    Ends::Silence => call.hear(quiet(A_WHILE)).await,
                    Ends::Button => call.hear(turned_off(A_WHILE)).await,
                    Ends::Cough => call.talks(300, A_WHILE).await,
                    Ends::Off => {
                        let over = tokio::time::timeout(Duration::from_mins(1), call.live.finishes());
                        is_over = over.await.is_ok();
                    }
                    Ends::Esc => {
                        call.live.stop();
                        call.hear(quiet(A_WHILE)).await;
                    }
                    Ends::Gone => {}
                }
                let (desk, keeper) = (call.world.desk.clone(), call.keeper.clone());
                // Whoever ends a conversation drops it, now or once it is over.
                drop(call);
                sleep(Duration::from_mins(1)).await;
                let shown = keeper.shown().iter().map(|it| format!("{:?}", it.how)).collect();
                story = (went_out(&desk.lines.take()), is_over && !desk.is_acting(), shown);
            })
            .await;
            let times = (usize::from(then == Then::Goes), usize::from(then == Then::Asks));
            if (story.0, story.1) != (times, true) {
                wrong.push(format!("{waits:?}, {when}: {story:?}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "((times that it went out, that they were asked), whether it is over, the list)\n{}",
        wrong.join("\n")
    );
}

/// Live is on again while something else of theirs is still under way. A cough is no yes to what waits.
#[tokio::test(start_paused = true)]
async fn after_words_that_were_cut_off_they_are_asked() {
    plays(async {
        let said = ["open the mail", SENDS, "(cough)", YES];
        let replies = ["press cmd+1\nDONE Here.", "press enter\nDONE Sent."];
        let sends = Line::Ready(10, Step::Do(SENDS.into()));
        let call = WithAList::start(&said, replies, [writes([sends])]).await;
        call.world.desk.takes.set(Duration::from_secs(8));
        call.talks(600, 1_000).await;
        call.talks(600, 800).await;
        call.hear(speech(300)).await;
        let is_over = call.live.finishes();
        // What comes without a pause is the rest of that sentence.
        call.hear(quiet(1_000)).await;
        drop(is_over);
        call.talks(300, A_WHILE).await;
        let asked = ["press cmd+1", "asks: press enter"];
        assert_eq!(call.ran(), asked, "{:?}", call.states());
        call.talks(600, A_WHILE).await;
        assert_eq!(call.ran(), ["press enter"], "{:?}", call.states());
        assert!(call.is_through(), "{:?}", call.states());
    })
    .await;
}

/// "Yes. But not to A–": the yes stands on its own only when nothing came after it. What goes by itself does not go
/// either.
#[tokio::test(start_paused = true)]
async fn a_yes_with_more_behind_it_that_nobody_heard_is_none() {
    for goes_by_itself in [false, true] {
        for (goes_on, is_all) in [(0, true), (200, false)] {
            plays(async {
                let replies = ["press cmd+1\npress enter\nDONE Sent."];
                let call = WithAList::start(&["open the mail and send it", "yes"], replies, []).await;
                let desk = &call.world.desk;
                desk.takes.set(Duration::from_secs(1));
                call.talks(600, 1_900).await;
                match goes_by_itself {
                    true => desk.announce("I send it."),
                    false => desk.ask("may I send it?"),
                }
                call.hear(quiet(1_000)).await;
                assert!(desk.is_acting() && desk.question().is_some(), "it waits");
                call.talks(400, 200).await;
                call.hear(speech(goes_on)).await;
                let is_over = call.live.finishes();
                call.hear(quiet(A_WHILE)).await;
                drop(is_over);
                let answers = desk.answers.take();
                let what = format!("{goes_by_itself} {goes_on}: {answers:?}");
                assert_eq!(answers.contains(&Says::Yes), is_all, "{what}");
                assert_eq!(desk.question().is_none(), is_all || goes_by_itself, "{what}");
            })
            .await;
        }
    }
}

/// They had time to look, and were cut off as they began to say something. The hand stood still for those words, and
/// nothing else would let it go on.
#[tokio::test(start_paused = true)]
async fn nothing_stands_still_for_words_that_nobody_will_hear() {
    plays(async {
        let replies = ["press cmd+1\nshow 3000\npress cmd+2\nDONE Here."];
        let call = WithAList::start(&["go through my tabs"], replies, []).await;
        call.talks(600, 2_000).await;
        call.hear(speech(700)).await;
        let is_over = tokio::time::timeout(Duration::from_mins(10), call.live.finishes());
        assert!(is_over.await.is_ok(), "{:?}", call.states());
        assert_eq!(call.ran(), ["press cmd+1", "press cmd+2"]);
        assert!(call.is_through(), "{:?}", call.states());
    })
    .await;
}

/// Two questions were asked before they had finished, and nobody understands the rest. By then the list has the words
/// of both, and no model reads them once more in front of what they say next.
#[tokio::test(start_paused = true)]
async fn words_that_stand_on_the_list_are_asked_once() {
    plays(async {
        let said = [
            Ok("open the mail".to_owned()),
            Ok("and the map".to_owned()),
            Err(SpeechError::Status(500)),
            Ok("and what time is it".to_owned()),
        ];
        let slow = || after(9_000, "DONE");
        let replies = [
            slow(),
            slow(),
            "press cmd+1\nDONE Here.".into(),
            "DONE Ten past nine.".into(),
        ];
        let call = WithAList::with(ScriptedRecognizer::new(said), replies, Rc::default()).await;
        for silent in [1_000, 450, A_WHILE, A_WHILE] {
            call.talks(600, silent).await;
        }
        assert_eq!(call.ran(), ["press cmd+1"], "{:?}", call.states());
        assert_eq!(call.model.turns(), 4);
        let told = call.model.prompt(2) + &call.model.prompt(3);
        for words in ["open the mail", "and the map", "and what time is it"] {
            assert_eq!(told.matches(words).count(), 1, "{words}: {told}");
        }
        assert!(call.is_through(), "{:?}", call.states());
    })
    .await;
}

/// Of the second reader: somebody comes in while they look for a word, or a noise is written down.
#[tokio::test(start_paused = true)]
async fn half_a_message_is_asked_about_whatever_they_say_to_others() {
    for (more, asks) in [
        ("Do you want some coffee?", true),
        ("Thank you for watching.", true),
        ("yes, send it", false),
    ] {
        plays(async {
            let replies = ["press cmd+1\npress enter\nDONE Sent."];
            let call = WithAList::start(&["write to Ana about the", more], replies, []).await;
            call.talks(600, 5_000).await;
            call.talks(600, A_WHILE).await;
            let last = if asks { "asks: press enter" } else { "press enter" };
            assert_eq!(call.ran(), ["press cmd+1", last], "{more}: {:?}", call.states());
        })
        .await;
    }
}
