use super::*;

#[tokio::test(start_paused = true)]
async fn a_spoken_stop_stops_everything_without_the_model() {
    LocalSet::new()
        .run_until(async {
            let call = Call::start(ok(&["type hello", "stop", "how late is it"]), [PRESS, "Three."]).await;
            call.world.desk.takes.set(Duration::from_secs(9));
            call.say().await;
            call.say().await;
            assert_eq!((call.world.desk.stops.get(), call.model.turns()), (1, 1));
            call.say().await;
            let told = call.model.prompt(1);
            assert!(
                told.contains("[the user said] stop\n[Dardo note] Everything was stopped."),
                "{told}"
            );
            assert!(told.contains("[the user said] how late is it"), "{told}");
        })
        .await;
}

/// The list is at hand again before the model is asked, once they have finished talking.
#[tokio::test(start_paused = true)]
async fn go_on_takes_up_the_list_that_they_stopped() {
    LocalSet::new()
        .run_until(async {
            let begins = "plan \"1. Lock the door\" \"2. Count the till\"\npress tab";
            let said = ok(&["close the shop", "stop", "go on"]);
            let call = Call::start(said, [begins, "tick 1\npress down", "tick 2\nDONE All set."]).await;
            call.world.desk.takes.set(Duration::from_secs(9));
            call.say().await;
            call.say().await;
            assert_eq!((call.world.desk.stops.get(), call.model.turns()), (1, 1));
            call.world.desk.takes.set(Duration::ZERO);
            call.say().await;
            call.hear(quiet(9000)).await;
            let told = call.model.prompt(1);
            for part in [
                "[the user said] go on\n",
                "[Dardo note] A list of theirs goes on. They had asked: \"close the shop\". 0 of 2 are over.",
            ] {
                assert!(told.contains(part), "{part}: {told}");
            }
            assert_eq!(call.news().last(), Some(&says("2 of 2 steps done. All set.")));
        })
        .await;
}

/// The lists that they were told of since the last time.
fn lists(call: &Call) -> Vec<Plan> {
    let list = |news: News| match news {
        News::Plan(plan) => Some(plan),
        _ => None,
    };
    call.news().into_iter().filter_map(list).collect()
}

/// The same of a list of the model's own. All the while they see how far it got.
#[tokio::test(start_paused = true)]
async fn go_on_takes_up_a_list_of_its_own_that_they_stopped() {
    let begins = "plan about \"The trip\" \"Find a train\" \"Write to Ana\"\npress tab\ntick\npress down";
    let ends = "press up\ntick\nDONE All set.";
    for is_spoken in [true, false] {
        LocalSet::new()
            .run_until(async {
                let said = ["find a train and tell Ana", "stop", "go on"];
                let said = said.into_iter().filter(|words| is_spoken || *words != "stop");
                let call = Call::start(ok(&said.collect::<Vec<_>>()), [begins, ends]).await;
                call.world.desk.takes.set(Duration::from_secs(1));
                call.say().await;
                call.hear(quiet(1200)).await;
                assert_eq!(call.lines(), ["press tab", "press down"], "it is at the second part");
                let before = lists(&call).pop().unwrap();
                assert_eq!((&*before.title, before.steps.len(), before.over()), ("The trip", 2, 1));
                match is_spoken {
                    true => call.say().await,
                    false => call.live.stop(),
                }
                call.hear(quiet(500)).await;
                assert_eq!(lists(&call), [], "it stays where it was");
                assert!(!call.live.is_at_work() && !call.world.desk.is_acting());
                call.say().await;
                call.hear(quiet(9000)).await;
                let told = call.model.prompt(1);
                for part in [
                    "[the user said] go on\n",
                    "[Dardo note] They stopped this in the middle, and want you to go on with it. They had asked: \
                     \"find a train and tell Ana\". 1 of 2 are over. Next: \"Write to Ana\". All of it:\nFind a \
                     train (done)\nWrite to Ana\n",
                ] {
                    assert!(told.contains(part), "{part}: {told}");
                }
                assert!(!told.contains("tick and its number"), "it has no numbers: {told}");
                let after = lists(&call);
                assert_eq!(after[0], before, "at hand before the model is asked");
                assert_eq!(after.last().unwrap().over(), 2);
            })
            .await;
    }
}

/// They stopped it with their mouse, only to look at the list. Nobody can read that they said anything.
#[tokio::test(start_paused = true)]
async fn a_list_that_they_only_looked_at_goes_on_by_itself() {
    let begins = "plan about \"The trip\" \"Find a train\" \"Write to Ana\"\npress tab\ntick\npress down";
    for talks in [false, true] {
        LocalSet::new()
            .run_until(async {
                let said = ok(&["find a train and tell Ana", "what time is it"]);
                let call = Call::start(said, [begins, "press up\ntick\nDONE All set."]).await;
                call.world.desk.takes.set(Duration::from_secs(1));
                call.say().await;
                call.hear(quiet(1200)).await;
                let before = lists(&call).pop().unwrap();
                call.live.stop();
                call.hear(quiet(500)).await;
                let through = call.world.desk.through.get();
                if talks {
                    call.hear(speech(300)).await;
                }
                call.live.go_on("go on".into());
                call.hear(quiet(9000)).await;
                let told = call.model.prompt(1);
                assert_eq!(call.model.turns(), 2);
                if talks {
                    assert!(
                        told.contains("[the user said] what time is it") && !told.contains("[the user said] go on"),
                        "what they say themselves comes first: {told}"
                    );
                    return;
                }
                for part in [
                    "[the user said] go on\n",
                    "[Dardo note] They stopped this in the middle, and want you to go on with it. They had asked: \
                     \"find a train and tell Ana\". 1 of 2 are over. Next: \"Write to Ana\".",
                ] {
                    assert!(told.contains(part), "{part}: {told}");
                }
                let news = call.news();
                let begins = [News::Stopped, News::GoesOn("go on".into()), News::Plan(before)];
                assert_eq!(news[..3], begins);
                assert!(matches!(news.last(), Some(News::Says(words)) if words.ends_with("All set.")));
                assert!(
                    !news
                        .iter()
                        .any(|news| matches!(news, News::Heard { .. } | News::Talking(_)))
                );
                assert_eq!(call.world.desk.through.get(), through + 1);
                assert!(!call.live.is_at_work());
            })
            .await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_cancel_is_for_what_an_app_asks_too() {
    LocalSet::new()
        .run_until(async {
            let said = ok(&["Cancela.", "cancel that", "para", "stop", "how late is it"]);
            let call = Call::start(said, ["Three."]).await;
            let desk = &call.world.desk;
            let went = Ordered::Done("cancel what is asked (ok)".into());
            desk.orders.borrow_mut().extend([went, Ordered::Nothing]);
            for _ in 0..4 {
                call.say().await;
            }
            assert_eq!(
                desk.cancels.take(),
                [("Cancela.".into(), false), ("cancel that".into(), false)]
            );
            assert_eq!(desk.ordered.take(), ["Cancela.", "cancel that"]);
            assert_eq!((desk.stops.get(), call.model.turns()), (4, 0));
            assert_eq!(desk.rooms.get(), 2, "whoever acts by then stops for it");
            let is_told = |news: &News| matches!(news, News::Says(_) | News::Failed(_) | News::Answers { .. });
            assert!(!call.news().iter().any(is_told), "the screen shows it");
            call.say().await;
            let told = call.model.prompt(0);
            let notes = "[the user said] Cancela.\n[Dardo note] Everything was stopped.\n\n[user]\n\
                         [Dardo note] That is done: cancel what is asked (ok).\n\n[user]\n\
                         [the user said] cancel that\n[Dardo note] Everything was stopped.\n\n[user]\n\
                         [the user said] para";
            assert!(told.contains(notes), "{told}");
        })
        .await;
}

/// It is "for Dardo", too, but only where there is nothing to stop.
#[tokio::test(start_paused = true)]
async fn para_dardo_stops_whatever_is_under_way() {
    let (asks, delegates) = ("DONE Which one?", "delegate \"look\"\nDONE Which one?");
    for (before, replies, takes, is_online) in [
        // They asked for nothing.
        (0, vec![], 0, true),
        (1, vec![PRESS], 9, true),
        // It works on their answer to its question, and that waits for the internet.
        (2, vec![asks, PRESS], 9, true),
        (2, vec![asks, PRESS], 0, false),
        // It asks something, and a job is at work.
        (1, vec![delegates], 0, true),
    ] {
        LocalSet::new()
            .run_until(async {
                let said = ["write to Ana", "the one from work", "Para Dardo."];
                let said = [&said[..before], &said[2..]].concat();
                let call = Call::start(ok(&said), replies.clone()).await;
                let desk = &call.world.desk;
                desk.takes.set(Duration::from_secs(takes));
                desk.jobs_take.set(Duration::from_secs(60));
                for n in 0..before {
                    if n > 0 && !is_online {
                        call.loses_internet().await;
                    }
                    call.say().await;
                }
                let turns = call.model.turns();
                call.say().await;
                let case = (before, &replies, is_online);
                assert_eq!((desk.stops.get(), call.model.turns()), (1, turns), "{case:?}");
                assert!(!call.live.is_at_work(), "{case:?}");
            })
            .await;
    }
    // A line waits for them: one that it wrote, and one of something they typed.
    LocalSet::new()
        .run_until(async {
            let call = asked_and_said(&["Para Dardo."], &[speech(600), quiet(700)]).await;
            assert_eq!((call.world.desk.stops.get(), call.model.turns()), (1, 1));
            let call = Call::start(ok(&["write to Ana", "Para Dardo."]), [asks]).await;
            call.say().await;
            call.world.desk.ask("may I press enter?");
            call.say().await;
            assert_eq!((call.world.desk.stops.get(), call.model.turns()), (1, 1));
        })
        .await;
}

/// Then only what loses nothing goes with it.
#[tokio::test(start_paused = true)]
async fn a_cancel_may_be_for_the_work_alone() {
    let slow = Reply {
        before_first: Duration::from_secs(30),
        ..Reply::from("DONE")
    };
    for (reply, takes, is_online, was_busy) in [
        (Reply::from(PRESS), 9, true, true),
        (slow, 0, true, true),
        ("DONE Which one?".into(), 0, true, true),
        (PRESS.into(), 0, false, true),
        (PRESS.into(), 0, true, false),
    ] {
        LocalSet::new()
            .run_until(async {
                let call = Call::start(ok(&["go on with it", "cancel"]), [reply]).await;
                let desk = &call.world.desk;
                desk.takes.set(Duration::from_secs(takes));
                call.world.online.set(is_online);
                call.say().await;
                let case = (call.model.turns(), takes, is_online);
                assert_eq!(call.live.is_at_work(), was_busy, "for whoever types it: {case:?}");
                call.say().await;
                assert_eq!(desk.cancels.take(), [("cancel".into(), was_busy)], "{case:?}");
                assert!(desk.stops.get() == 1 && !call.live.is_at_work());
                assert_eq!(desk.was_at_work.get(), was_busy, "for whoever shows it: {case:?}");
            })
            .await;
    }
}

/// What is done again and again waits for as long as something goes on, and a stop much later may be meant for that.
#[tokio::test(start_paused = true)]
async fn a_question_that_nobody_answers_is_no_work_after_a_while() {
    for (waits, is_at_work) in [(50, true), (70, false), (3600, false)] {
        LocalSet::new()
            .run_until(async {
                let said = ok(&["look for the invoice", "stop"]);
                let call = Call::start(said, ["DONE Here it is. Shall I open it?"]).await;
                call.say().await;
                assert_eq!(call.model.turns(), 1);
                sleep(Duration::from_secs(waits)).await;
                assert_eq!(call.live.is_at_work(), is_at_work, "after {waits} s");
                call.say().await;
                let said_stop = call.world.desk.said_stop.take();
                assert_eq!(said_stop, [("stop".into(), is_at_work)], "after {waits} s");
            })
            .await;
    }
}

/// The desk hears it before anything is broken off, and hears of none that the model writes.
#[tokio::test(start_paused = true)]
async fn the_desk_hears_each_stop_that_they_say_and_whether_something_was_under_way() {
    for (said, reply, heard) in [
        (vec!["go on with it", "stop"], PRESS, vec![("stop", true)]),
        (vec!["cancel"], PRESS, vec![("cancel", false)]),
        (vec!["go on with it", "never mind that"], "stop", vec![]),
    ] {
        LocalSet::new()
            .run_until(async {
                let call = Call::start(ok(&said), [reply, reply]).await;
                call.world.desk.takes.set(Duration::from_secs(9));
                for _ in &said {
                    call.say().await;
                }
                let words = call.world.desk.said_stop.take();
                let words: Vec<(&str, bool)> = words.iter().map(|(words, was)| (&**words, *was)).collect();
                assert_eq!(words, heard, "{said:?}");
            })
            .await;
    }
}

/// It is an answer to that line, whoever wrote it.
#[tokio::test(start_paused = true)]
async fn a_line_that_waits_for_them_gets_a_cancel_alone() {
    LocalSet::new()
        .run_until(async {
            let call = asked_and_said(&["cancel", "cancela"], &[speech(600), quiet(700)]).await;
            let desk = &call.world.desk;
            assert_eq!((desk.cancels.take(), desk.stops.get()), (vec![], 1));
            desk.asks.take();
            call.say().await;
            assert_eq!(desk.cancels.take(), [("cancela".into(), false)]);
        })
        .await;
    for by_itself in [true, false] {
        LocalSet::new()
            .run_until(async {
                let said = ok(&["write to Ana", "cancela"]);
                let call = Call::start(said, ["delegate \"write\"\nDONE"]).await;
                let desk = &call.world.desk;
                desk.jobs_take.set(Duration::from_secs(60));
                call.say().await;
                match by_itself {
                    true => desk.announce("I press enter"),
                    false => desk.ask("may I press enter?"),
                }
                call.hear(speech(300)).await;
                // It has gone before they are through.
                desk.asks.take();
                call.hear(speech(300)).await;
                call.hear(quiet(700)).await;
                assert_eq!((desk.cancels.take(), desk.stops.get()), (vec![], 1), "{by_itself}");
            })
            .await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_model_looks_at_what_stays_after_a_cancel() {
    LocalSet::new()
        .run_until(async {
            let call = Call::start(ok(&["cancel"]), ["press escape\nDONE"]).await;
            let stays = Ordered::Unknown {
                why: "it is still open".into(),
                tried: Some("cancel what is asked (error: not_closed)".into()),
            };
            call.world.desk.orders.borrow_mut().push_back(stays);
            call.say().await;
            assert_eq!(call.lines(), ["press escape"]);
            let told = call.model.prompt(0);
            let notes = "[the user said] cancel\n[Dardo note] Everything was stopped.\n\n[user]\n\
                         [Dardo note] That did not work: cancel what is asked (error: not_closed)\n\n\
                         [A screenshot";
            assert!(told.contains(notes), "{told}");
        })
        .await;
}

#[tokio::test(start_paused = true)]
async fn who_wants_nobody_to_listen_needs_no_model() {
    LocalSet::new()
        .run_until(async {
            let call = Call::start(ok(&["type hello", "Deja de escuchar."]), [PRESS, PRESS]).await;
            call.world.desk.takes.set(Duration::from_secs(9));
            call.say().await;
            call.news();
            call.say().await;
            let words = "Deja de escuchar.";
            let news = [
                News::Talking(true),
                heard(words, false),
                News::Talking(false),
                heard(words, true),
                News::Muted,
            ];
            let told = call.news();
            let bare = |news: &News| match news {
                News::Heard { words, complete, .. } => heard(words, *complete),
                other => other.clone(),
            };
            assert_eq!(told.iter().map(bare).collect::<Vec<_>>(), news);
            assert_eq!((call.model.turns(), call.world.desk.stops.get()), (1, 0));
        })
        .await;
}

#[tokio::test(start_paused = true)]
async fn a_stop_from_outside_ends_the_work_and_not_the_conversation() {
    LocalSet::new()
        .run_until(async {
            let call = Call::start(ok(&["type hello", "go on"]), ["press tab\npress enter\nDONE", PRESS]).await;
            call.world.desk.takes.set(Duration::from_secs(9));
            call.say().await;
            call.news();
            call.live.stop();
            sleep(Duration::from_secs(30)).await;
            assert_eq!((call.lines().len(), call.model.turns(), call.news()), (1, 1, vec![]));
            assert_eq!(call.world.desk.stops.get(), 0, "whoever stopped it knows");
            call.say().await;
            let told = call.model.prompt(1);
            assert!(told.contains("press tab (broken off: it may be done"), "{told}");
            assert!(told.contains("press enter (not run: the user stopped it)"), "{told}");
            assert_eq!(call.lines().len(), 2);
        })
        .await;
}

/// It remembers what they asked for, and would do it with the next words.
#[tokio::test(start_paused = true)]
async fn a_model_that_only_thought_hears_of_a_stop_too() {
    LocalSet::new()
        .run_until(async {
            let slow = Reply {
                before_first: Duration::from_secs(3),
                ..Reply::from(PRESS)
            };
            let words = ok(&["delete the last mail", "what time is it"]);
            let call = Call::start(words, [slow, "SILENT".into()]).await;
            call.say().await;
            assert_eq!((call.model.turns(), call.lines().len()), (1, 0));
            call.live.stop();
            call.say().await;
            let told = call.model.prompt(1);
            assert!(
                told.contains("[Dardo note] Everything was stopped.\n\n[the user said] what time is it"),
                "{told}"
            );
        })
        .await;
}

#[tokio::test(start_paused = true)]
async fn a_stop_from_outside_ends_what_was_just_said() {
    LocalSet::new()
        .run_until(async {
            // Nobody can tell yet that it was the last word. Or the words are
            // not understood yet, and the user may go on or has finished. Or
            // the model thinks about them already.
            for (delay, silence, turns) in [(0, 40, 0), (1500, 200, 0), (1500, 900, 0), (0, 200, 1)] {
                let recognizer = ScriptedRecognizer::saying(["type hello"]);
                recognizer.delay.set(Duration::from_millis(delay));
                let call = Call::with(recognizer, [PRESS]).await;
                call.hear(speech(600)).await;
                call.hear(quiet(silence)).await;
                call.live.stop();
                call.hear(quiet(3000)).await;
                assert_eq!((call.lines(), call.model.turns()), (vec![], turns), "{silence}");
                assert_eq!(call.news().last(), Some(&News::Talking(false)), "{silence}");
            }
        })
        .await;
}

/// The rest of it could mean something else: "do not", and then "delete it".
#[tokio::test(start_paused = true)]
async fn a_sentence_that_was_stopped_is_for_nobody_to_its_end() {
    LocalSet::new()
        .run_until(async {
            let recognizer = ScriptedRecognizer::saying(["fill in the form", "thanks"]);
            let call = Call::with(recognizer.clone(), [PRESS, "SILENT"]).await;
            call.say().await;
            call.hear(speech(300)).await;
            call.live.stop();
            for goes_on in [200, 700] {
                call.hear(speech(300)).await;
                call.hear(quiet(goes_on)).await;
            }
            assert_eq!((call.model.turns(), recognizer.heard.borrow().len()), (1, 1));
            call.say().await;
            let told = call.model.prompt(1);
            assert!(
                told.contains("Everything was stopped.\n\n[the user said] thanks\n\n[No"),
                "{told}"
            );
        })
        .await;
}
