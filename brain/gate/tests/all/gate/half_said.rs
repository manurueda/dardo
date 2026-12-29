//! "Tell Claude that… eh…" They may not have said all of it, or said something since that nobody could write down. Words
//! that stay unsent until a Return harm nobody, and they see them where they stand. So it is the Return that asks.

use super::*;

/// They look for a word, or it may be a no that got lost.
const UNSURE: [(Looked, bool); 2] = [(Looked::Last, false), (Looked::Never, true)];

/// What becomes of these lines then. `unsent`: their app sees that what is typed stays unsent.
async fn comes(
    (looked, is_in_doubt): (Looked, bool),
    sends: bool,
    unsent: bool,
    lines: &[(&str, Option<&Arc<Element>>)],
) -> Vec<&'static str> {
    let mut desk = desk();
    (desk.settings.asks, desk.settings.may.sends) = (Asks::Never, sends);
    desk.user.yes.set(true);
    desk.user.looked.set(looked);
    desk.user.unsent.set(unsent);
    let asked_for = AskedFor::in_words("dile a Claude que mire los tests").in_doubt(is_in_doubt);
    becomes(&desk, asked_for, lines).await
}

#[tokio::test]
async fn words_for_a_terminal_ask_before_they_go_and_not_before_they_are_written() {
    let claude = Arc::new(Element {
        app: "com.mitchellh.ghostty".into(),
        ..element("AXTextArea", "Terminal content area")
    });
    let note = note();
    let (writes, goes) = (
        ("type \"mira los tests\"", Some(&claude)),
        ("press return", Some(&claude)),
    );
    for (why, sends) in UNSURE.into_iter().flat_map(|why| [(why, true), (why, false)]) {
        let what = format!("{why:?}, {sends}");
        assert_eq!(
            comes(why, sends, true, &[writes, goes]).await,
            ["runs", "asked"],
            "{what}"
        );
        // In vim, before a prompt with y/n, or in a shell, which looks like a text that vim shows.
        assert_eq!(
            comes(why, sends, false, &[writes, goes]).await,
            ["asked", "asked"],
            "{what}"
        );
        // Its own end sends it.
        let whole = ("type \"mira los tests\\n\"", Some(&claude));
        assert_eq!(comes(why, sends, true, &[whole]).await, ["asked"], "{what}");
        // No other field is asked for: somebody may read each letter of it.
        let elsewhere = ("type \"mira los tests\"", Some(&note));
        assert_eq!(comes(why, sends, true, &[elsewhere]).await, ["asked"], "{what}");
    }
}
