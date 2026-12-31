//! A list goes on while the model answers: where it saw the button of one row
//! stands the same button of another one by then.

use dardo_picture::Picture;

use super::*;

/// A mailbox, the newest mail on top. At the right of each stands the same
/// bin, and only its words are its own.
fn mailbox(mails: &[&str]) -> Vec<u8> {
    let (width, height) = (640, 400);
    let mut rgb = vec![255; width * height * 3];
    let mut draw = |x: usize, y: usize, w: usize, h: usize| {
        for line in y..y + h {
            rgb[(line * width + x) * 3..][..w * 3].fill(40);
        }
    };
    for (row, mail) in mails.iter().enumerate() {
        let top = row * 40;
        for (n, letter) in mail.bytes().enumerate() {
            // Each letter has strokes of its own.
            for stroke in (0..5).filter(|stroke| letter >> stroke & 1 == 1) {
                draw(20 + n * 12 + stroke * 2, top + 15, 1, 10);
            }
        }
        draw(593, top + 12, 14, 2);
        draw(595, top + 16, 2, 12);
        draw(603, top + 16, 2, 12);
        draw(595, top + 28, 10, 2);
    }
    let picture = Picture { width, height, rgb };
    picture.to_jpeg(91)
}

/// A mail comes in after the model has seen the screen. All go down by one
/// row, and the bin of Ada's mail is where Grace's was.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_mail_that_comes_in_meanwhile_costs_no_other_mail() {
    let terms = json!({"mode": "drive", "confirmations": false, "capabilities": ["ax.at"]});
    let config = Config {
        live_provider: "claude-code:m".into(),
        ..judged_by_words()
    };
    let thinks = |lines| Reply {
        before_first: Duration::from_secs(2),
        ..Reply::from(lines)
    };
    let model = ScriptedModel::new([
        thinks("click 600 60\n"),
        thinks("click 600 100\n"),
        thinks("DONE It is gone."),
    ]);
    let world = World::with(terms, ScriptedModel::new([""; 0]), config);
    world.services.kept.replace(Some(model.clone()));
    world.app.there.replace(Some(named("AXButton", "Delete")));
    let mails = ["Theo: hello", "Ada: lunch", "Grace: the bridge", "Nora: tickets"];
    world.app.next_frame(&mailbox(&mails[1..]));
    world.types("delete the mail from Grace", false).await;
    assert_eq!(model.turns(), 1, "it has seen it, and thinks");
    world.app.next_frame(&mailbox(&mails));
    sleep(Duration::from_secs(9)).await;
    assert_eq!(world.app.lines(), ["click 600 100"]);
    assert_eq!(model.turns(), 3);
}
