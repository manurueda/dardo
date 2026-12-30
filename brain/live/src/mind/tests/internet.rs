use super::*;

/// Longer than any reply takes.
const AWAY: Duration = Duration::from_secs(600);

#[tokio::test(start_paused = true)]
async fn without_internet_a_request_waits_and_then_sees_the_screen_as_it_is() {
    let world = World::new();
    let model = ScriptedModel::new(["press tab\nDONE Done."]);
    world.online.set(false);
    let comes_back = async {
        sleep(AWAY).await;
        assert_eq!(
            (model.turns(), world.desk.news.take()),
            (0, vec![says(ENGLISH.meanwhile.offline)])
        );
        world.ring.push(view(world.clock.now(), 400, 300, 90));
        world.online.set(true);
    };
    let (ended, ()) = join(answer(&world, &model, "press accept", true), comes_back).await;
    assert!(matches!(ended, Answer::Given(words) if words == "Done."));
    assert_eq!(
        (&*world.desk.lines.borrow(), model.turns()),
        (&vec!["press tab".into()], 1)
    );
    let look = LOOK.replace("320x240", "400x300");
    assert_eq!(model.prompt(0), format!("press accept\n\n{WAITED}\n\n{look}"));
}

/// A reply that is written in these pieces, one a second.
fn written(pieces: &[&str]) -> Script {
    Script {
        deltas: pieces.iter().map(|&piece| piece.into()).collect(),
        between: Duration::from_secs(1),
        ..Script::default()
    }
}

/// It gets this reply, and after half a second the internet goes.
async fn loses_the_internet(reply: Script, away: Duration) -> (World, Rc<ScriptedModel>) {
    let world = World::new();
    // Longer than the reply has left.
    world.desk.takes.set(Duration::from_secs(4));
    let model = ScriptedModel::new([reply, "press enter\nDONE Done.".into()]);
    let goes = async {
        sleep(Duration::from_millis(500)).await;
        world.online.set(false);
        sleep(away).await;
        world.online.set(true);
    };
    join(answer(&world, &model, "fill it in", true), goes).await;
    (world, model)
}

#[tokio::test(start_paused = true)]
async fn a_reply_that_loses_the_internet_goes_on_from_what_it_did() {
    let long = written(&["press tab\n", "I am at it.\n", "press sp", "ace\nDONE"]);
    let (world, model) = loses_the_internet(long, AWAY).await;
    assert_eq!(*world.desk.lines.borrow(), ["press tab", "press enter"]);
    assert_eq!(*world.desk.news.borrow(), [says("Done.")]);
    assert_eq!(
        model.prompt(1),
        format!("[what came of your commands]\npress tab (ok)\n\n{CUT_OFF}\n\n{WAITED}\n\n{LOOK}")
    );
    assert_eq!(model.readied.get(), 3, "nor does it write for nobody meanwhile");
}

#[tokio::test(start_paused = true)]
async fn an_error_without_internet_is_no_failure() {
    let failed = Script {
        error: Some(ModelError::other("no way to it")),
        ..written(&["press tab\n"])
    };
    let (world, model) = loses_the_internet(failed, AWAY).await;
    assert_eq!(*world.desk.lines.borrow(), ["press tab", "press enter"]);
    assert!(model.prompt(1).contains(CUT_OFF));
}

#[tokio::test(start_paused = true)]
async fn another_network_is_not_worth_a_word() {
    const CHANGES: Duration = Duration::from_millis(1900);
    let long = written(&["press tab\n", "", "", "press space\nDONE"]);
    let (world, model) = loses_the_internet(long, CHANGES).await;
    assert_eq!(*world.desk.lines.borrow(), ["press tab", "press space"]);
    assert_eq!(model.turns(), 1, "it breaks no reply off");

    let world = World::new();
    let model = ScriptedModel::new(["DONE Done."]);
    world.online.set(false);
    let comes_back = async {
        sleep(CHANGES).await;
        assert_eq!(model.turns(), 0);
        world.online.set(true);
    };
    join(answer(&world, &model, "press accept", true), comes_back).await;
    assert_eq!(*world.desk.news.borrow(), [says("Done.")]);
    assert_eq!(model.prompt(0), format!("press accept\n\n{LOOK}"));
}

/// It is there again by then, or it was only that connection.
#[tokio::test(start_paused = true)]
async fn a_reply_that_loses_its_connection_goes_on_at_once() {
    let world = World::new();
    let lost = |reply: Script| Script {
        error: Some(ModelError::network("the connection was lost")),
        ..reply
    };
    let model = ScriptedModel::new([lost(written(&["press tab\n", "press sp"])), "press enter\nDONE".into()]);
    let ended = answer(&world, &model, "fill it in", true).await;
    assert!(ended.problem(ENGLISH).is_none());
    assert_eq!(*world.desk.lines.borrow(), ["press tab", "press enter"]);
    assert_eq!(
        model.prompt(1),
        format!("[what came of your commands]\npress tab (ok)\n\n{CUT_OFF}\n\n{LOOK}")
    );
    // Where nothing came of it, the next one would fail as well.
    let model = ScriptedModel::new([lost(Script::default())]);
    let ended = answer(&world, &model, "fill it in", true).await;
    assert!(ended.problem(ENGLISH).is_some());
    assert_eq!(model.turns(), 1);
}

/// What comes of a request when the model gives these replies, and how often it is asked.
/// Nothing else ends it.
async fn comes_of(world: &World, replies: Vec<Script>) -> (Answer, usize) {
    let model = ScriptedModel::new(replies);
    let mut mind = mind(world, &model);
    mind.most_steps = usize::MAX;
    mind.history.tell("fill it in");
    let sure = SetOnce::new_with(Some(()));
    let answer = mind.answer("fill it in", None, true, &sure).await;
    (answer, model.turns())
}

/// Three in a row that do nothing are enough, and ten whatever they do. The user reads what
/// the last one broke off with. `x`: only half a line came. `+`: a whole one before that.
/// `t`: it was too long. `v`: it came to its end.
#[tokio::test(start_paused = true)]
async fn replies_that_keep_breaking_off_have_an_end() {
    for (replies, lines, last) in [
        ("xv", 1, None),
        ("xxv", 1, None),
        ("xxxv", 0, Some(3)),
        ("+xx+xxv", 3, None),
        ("+xxxv", 1, Some(4)),
        ("xxtxxv", 1, None),
        ("+++++++++v", 10, None),
        ("++++++++++v", 10, Some(10)),
    ] {
        let world = World::new();
        let why = |n: usize| ModelError::network(format!("it broke off, number {n}"));
        let reply = |(n, reply): (usize, char)| match reply {
            'x' => Script {
                error: Some(why(n + 1)),
                ..written(&["click 640 4"])
            },
            '+' => Script {
                error: Some(why(n + 1)),
                ..written(&["press tab\n", "click 640 4"])
            },
            't' => Script {
                truncated: true,
                ..written(&["click 640 4"])
            },
            _ => written(&["press enter\nDONE Done."]),
        };
        let (answer, asked) = comes_of(&world, replies.chars().enumerate().map(reply).collect()).await;
        let expected = last.map(|n| why(n).told(ENGLISH));
        assert_eq!(answer.problem(ENGLISH).map(|failed| failed.what), expected, "{replies}");
        assert_eq!(asked, last.unwrap_or(replies.len()), "{replies}");
        let ran = world.desk.lines.take();
        assert_eq!(ran.len(), lines, "{replies}");
        assert!(!ran.iter().any(|line| line.starts_with("click")), "{replies}: {ran:?}");
    }
}

/// That is no such reply, however often it goes.
#[tokio::test(start_paused = true)]
async fn whoever_loses_the_internet_again_and_again_only_waits() {
    let world = World::new();
    let long = || Script {
        between: Duration::from_secs(9),
        ..written(&["press sp", "ace\nDONE"])
    };
    let goes = async {
        for _ in 0..4 {
            sleep(Duration::from_secs(1)).await;
            world.online.set(false);
            sleep(AWAY).await;
            world.online.set(true);
        }
    };
    let replies = vec![long(), long(), long(), long(), "press enter\nDONE Done.".into()];
    let ((answer, asked), ()) = join(comes_of(&world, replies), goes).await;
    assert!(answer.problem(ENGLISH).is_none(), "{answer:?}");
    assert_eq!((asked, world.desk.lines.take()), (5, vec!["press enter".to_owned()]));
}

/// Claude Code says so for a moment too, while another one renews their login.
#[tokio::test(start_paused = true)]
async fn whoever_is_said_to_be_signed_out_is_asked_for_once_more() {
    let world = World::new();
    let signed_out = |reply| Script {
        error: Some(ModelError::new(Cause::SignedOut, "nobody is signed in")),
        ..reply
    };
    let refused = || signed_out(Script::default());
    let model = ScriptedModel::new([refused(), "press tab\nDONE Done.".into()]);
    // The one that is asked then has started anew.
    let starts_anew = async {
        sleep(Duration::from_millis(500)).await;
        model.forgot.set(true);
    };
    let (ended, ()) = join(answer(&world, &model, "press accept", true), starts_anew).await;
    assert!(matches!(ended, Answer::Given(words) if words == "Done."));
    assert_eq!(*world.desk.lines.borrow(), ["press tab"]);
    assert_eq!(model.prompt(1), model.prompt(0));
    // It is so, or it has written something already.
    for (replies, turns) in [
        ([refused(), refused()], 2),
        ([signed_out(written(&["press tab\n"])), refused()], 1),
    ] {
        let model = ScriptedModel::new(replies);
        let ended = answer(&world, &model, "press accept", true).await;
        assert!(ended.problem(ENGLISH).is_some());
        assert_eq!(model.turns(), turns);
    }
}

#[tokio::test(start_paused = true)]
async fn whoever_gets_no_answer_hears_of_it_and_can_go_on() {
    let world = World::new();
    let refused = ModelError::refused(Some("a filter")).into();
    let model = ScriptedModel::new(["DONE Hi.".into(), refused, Script::from("DONE Yes.")]);
    let mut mind = mind(&world, &model);
    let mut ends = vec![];
    for words in ["hello", "what nobody should ask", "open the mail"] {
        mind.history.tell(words);
        let answer = mind.answer(words, None, false, &SetOnce::new_with(Some(()))).await;
        ends.push(answer.problem(Tongue::SPANISH.texts()).map(|problem| problem.what));
    }
    let says = "El modelo no ha contestado a eso. Puede ser por las palabras o por algo que hay en tu pantalla: \
                prueba de otra manera.";
    assert_eq!(ends, [None, Some(says.into()), None]);
    assert_eq!(model.prompt(2), format!("open the mail\n\n{NO_LOOK}"));
    let all = mind.history.next_message(true);
    assert!(all.contains("hello") && !all.contains("nobody"), "{all}");
}
