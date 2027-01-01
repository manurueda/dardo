//! What a model hears of an app that opened behind the windows of the user.
//! In Background none comes to the front, and who asked to see it sees nothing until they press a button.

use dardo_kernel::Frame;
use dardo_protocol::brain::{Unseen, WorksIn};
use dardo_text::text::prefix;

/// Of the name of an app, which can be anything.
const MAX_NAME: usize = 60;

/// For a model: the app that this picture shows, because the user's windows cover it. `None`: it shows a screen.
pub fn alone(frame: &Frame) -> Option<String> {
    let details = frame.details();
    let app = details.as_ref()?.app.as_deref()?;
    Some(format!("{:?} alone", prefix(app, MAX_NAME)))
}

/// For a model: why no picture shows the app that its lines go to. `None`: the newest one does.
pub fn unseen(works_in: &WorksIn) -> Option<String> {
    let app = prefix(&works_in.app, MAX_NAME);
    let why = match works_in.unseen? {
        // Who hears only that nothing is there does it again, and then the message goes out twice.
        Unseen::Gone => format!(
            "{app:?}, where you worked, shows no window on this desktop any more: it has closed, as some do once \
             something is sent, or it is hidden. That is no reason to do anything again."
        ),
        Unseen::NoWindow => format!(
            "{app:?}, where you work, shows no window on this desktop: it has none, or that is hidden or on another \
             desktop."
        ),
        Unseen::NoFrame => format!("{app:?}, where you work, has a window, and no picture of it has come yet."),
    };
    Some(format!(
        "{why} The user's own windows take no click of yours now: to work in one, open its app first."
    ))
}

/// For a model, beside the line that opened it.
pub const STAYED_BEHIND: &str = "ok, but it stays behind the other windows: Background is on. No line brings it to the \
                                 front. Work in it there. At the end the user gets a button that shows it: if they \
                                 only asked to see it, say that it is open";

/// For a model, beside keys that no command of the app took.
pub const ONLY_PAGE: &str = "ok, but the app has that command off behind the windows: at most its page did \
                             something with the keys. Look for it before you say that it is done";
/// For the same, when the user was told already.
pub const WHY_BEHIND: &str = "That is open, but behind the other windows: Background is on, and no line brings it to \
                              the front. They get a button that shows it.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_hears_why_no_picture_shows_the_app() {
        let told = |why| {
            let works_in = WorksIn {
                app: "Chat".into(),
                unseen: why,
            };
            unseen(&works_in)
        };
        assert_eq!(told(None), None);
        for (why, says) in [
            (
                Unseen::Gone,
                "\"Chat\", where you worked, shows no window on this desktop any more: it has closed",
            ),
            (
                Unseen::NoWindow,
                "\"Chat\", where you work, shows no window on this desktop: it has none",
            ),
            (
                Unseen::NoFrame,
                "\"Chat\", where you work, has a window, and no picture of it has come yet.",
            ),
        ] {
            let told = told(Some(why)).unwrap();
            assert!(told.starts_with(says), "{told}");
            assert!(told.ends_with("open its app first."), "{told}");
        }
    }
}
