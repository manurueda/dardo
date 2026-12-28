use super::*;

#[tokio::test(start_paused = true)]
async fn acts_and_closes_without_a_second_reply() {
    let world = World::new();
    let model = ScriptedModel::new(["click 100 50\npress enter\nDONE Done."]);
    let ended = answer(&world, &model, "press accept", true).await;
    assert!(matches!(ended, Answer::Given(words) if words == "Done."));
    assert_eq!(*world.desk.lines.borrow(), ["click 100 50", "press enter"]);
    assert_eq!(*world.desk.news.borrow(), [says("Done.")]);
    assert_eq!((model.turns(), model.sent.borrow()[0].images), (1, 1));
    assert_eq!(model.prompt(0), format!("press accept\n\n{LOOK}"));
}

#[tokio::test(start_paused = true)]
async fn tells_what_a_record_of_it_needs() {
    let world = World::new();
    let replies = ["press tab\nclick @t9\npress enter", "plan \"Look\"\nwait 5\ntick\nDONE"];
    let model = ScriptedModel::new(replies);
    answer(&world, &model, "the next one", true).await;
    let expected = [
        "asks with a picture",
        "Writes",
        "Refused { line: \"click @t9\", why: \"unknown ref t9\" }",
        "Refused { line: \"press enter\", why: \"not run: the one before it did not finish\" }",
        "Looked(Look { first: None, last: None, look: 1000, then: None })",
        "asks with a picture",
        "Writes",
        "Did(\"plan \\\"Look\\\"\")",
        "Did(\"wait 5\")",
        "Did(\"tick\")",
        "Answered(Given(\"\"))",
    ];
    assert_eq!(world.desk.notes.take(), expected);

    let model = ScriptedModel::new(["click 5 5\nDONE", "DONE"]);
    answer(&world, &model, "go ahead", false).await;
    assert_eq!(world.desk.notes.borrow()[0], "asks without a picture");
    let why = "not run: you had no screenshot to point in. Here it is.";
    assert_eq!(
        world.desk.notes.borrow()[2],
        format!("Refused {{ line: \"click 5 5\", why: {why:?} }}")
    );
}

#[tokio::test(start_paused = true)]
async fn looks_at_the_result_when_more_depends_on_it() {
    let world = World::new();
    let model = ScriptedModel::new(["click 100 50", "It is open now."]);
    let start = Instant::now();
    answer(&world, &model, "open the mail", true).await;
    assert_eq!(*world.desk.news.borrow(), [says("It is open now.")]);
    assert_eq!(
        model.prompt(1),
        format!("[what came of your commands]\nclick 100 50 (ok)\n\n{LOOK}")
    );
    assert_eq!(start.elapsed().as_millis(), 1000, "the screen had its time to react");
}

#[tokio::test(start_paused = true)]
async fn it_gets_all_the_names_to_choose_a_tab_from() {
    let world = World::new();
    let names = vec![format!("\"{}\"", "n".repeat(60)); 40].join(", ");
    let why = format!("no_tab: Google Chrome: {names}");
    world.desk.ends.borrow_mut().push_back(Ok(How::Failed(why.clone())));
    let model = ScriptedModel::new(["tab \"Ana\"", "There is none."]);
    answer(&world, &model, "go to the Ana tab", true).await;
    let told = format!("[what came of your commands]\ntab \"Ana\" (error: {why})\n");
    assert!(model.prompt(1).starts_with(&told), "{}", model.prompt(1));
}

/// Such as words that they typed: nothing broke off the reply.
#[tokio::test(start_paused = true)]
async fn hears_what_they_said_to_a_line_that_waited() {
    let world = World::new();
    let words = How::Answered("how much is it?".into());
    world.desk.ends.borrow_mut().push_back(Ok(words));
    let model = ScriptedModel::new(["click 1 1\npress enter\nDONE Paid.", "It is $41.20."]);
    answer(&world, &model, "pay it", true).await;
    assert_eq!(*world.desk.news.borrow(), [says("It is $41.20.")]);
    let told = model.prompt(1);
    let came = "\nclick 1 1 (not run: the user was asked about it, and said this instead: \"how much is it?\")\n\
                press enter (not run: the one before it did not finish)";
    assert!(told.contains(&format!("{came}\n\n{HELD_BACK}\n\n")), "{told}");
}

/// They said it, whatever came of the click.
#[tokio::test(start_paused = true)]
async fn what_they_want_remembered_needs_no_line_before_it() {
    let world = World::new();
    world.desk.remembered.set(Some(vec![]));
    let gone = How::Failed("not there".into());
    world.desk.ends.borrow_mut().push_back(Ok(gone));
    let model = ScriptedModel::new(["click 1 1\nremember \"I walk\"\npress enter", "DONE"]);
    answer(&world, &model, "open the train, and remember that I walk", true).await;
    assert_eq!(world.desk.remembered.list().unwrap(), ["I walk"]);
    let told = model.prompt(1);
    let came = "\nremember \"I walk\" (ok)\npress enter (not run: the one before it did not finish)";
    assert!(told.contains(came), "{told}");
}

/// Nothing on the screen waits for what is written down about them. That it is kept they hear only when it is.
#[tokio::test(start_paused = true)]
async fn what_it_could_not_remember_holds_nothing_back() {
    let world = World::new();
    let model = ScriptedModel::new([
        "click 1 1\nremember \"My train goes at nine\"\nclick 2 2\nI will remember it.\nDONE Saved.",
        "I keep nothing here.",
    ]);
    answer(&world, &model, "open the train at nine, and remember it", true).await;
    assert_eq!(*world.desk.lines.borrow(), ["click 1 1", "click 2 2"]);
    assert_eq!(*world.desk.news.borrow(), [says("I keep nothing here.")]);
    let told = model.prompt(1);
    let came = "\nremember \"My train goes at nine\" (they want no memory)\nclick 2 2 (ok)";
    assert!(told.contains(&format!("{came}\n\n{NOT_SHOWN}\n\n")), "{told}");
}
