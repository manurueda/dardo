//! What the user wants, from the windows of the app.

use dardo_kernel::config::Book;
use dardo_protocol::brain::RepeatChange;
use dardo_providers::{Pick, Provider, Wanted};
use dardo_system::Point;

use crate::settings::Settings;
use crate::shortcut::TalkKey;

pub enum Wish {
    /// Something they typed.
    Ask(String),
    /// Only show what it would do for this.
    Rehearse(String),
    /// The talk keys went down, or up. A tap is for [`Wish::Live`].
    Talk(bool),
    Live(bool),
    /// Everything, at once.
    Stop,
    /// What did not work, once more.
    Again,
    /// To who gets what, as the view says it.
    Agree(bool),
    Change(Box<dyn FnOnce(&mut Settings) + Send>),
    /// Of what they told it to remember, on the page where all of that stands.
    Know(Box<dyn FnOnce(&mut Book) + Send>),
    /// This one is to think, and lacks something: its program comes, and then their browser opens so that they can sign
    /// in. With all of it there it thinks.
    Bring(&'static Provider),
    /// Claude Code has it among its tools from then on, and can ask it for
    /// something.
    AddToClaude,
    /// They look at who could think for them: how does each of them stand now?
    SeeOffers,
    /// This one thinks from now on, if it answers.
    Take(Pick),
    /// Another model of whoever thinks, or another effort: from the next order on.
    Choose(Wanted),
    /// They want whom they took no more, and it has not answered yet.
    Stay,
    /// The key that is saved for this one goes.
    ForgetKey(&'static Provider),
    /// macOS asks for what is missing, one after another.
    Allow,
    /// They change there what it asked for last.
    OpenSystemSettings,
    /// They look at what macOS allows: what does it allow now?
    SeePermissions,
    /// They look at the version: is there a newer one now?
    SeeVersion,
    /// They look at who pays for the model: is it somebody else now?
    SeeAccount,
    /// All that is kept of them: what they asked for, what it remembers, what it
    /// was told to know in one app only, and what is recorded of what they said.
    Forget,
    /// All that is recorded of what they said.
    DeleteRecordings,
    /// What they talk with on this Mac, or why it does not work.
    TalkKeys(Result<TalkKey, String>),
    /// Something that goes on by itself is to go on in another way, or no longer.
    Repeat(RepeatChange),
    /// Where the ring of what goes on by itself is in the menu bar: its middle. `None`: nobody can see one.
    Ring(Option<Point>),
    /// Where its icon is, to [`View::seeks_icon`](crate::View::seeks_icon).
    /// `None`: the menu bar has no room for it.
    Icon(Option<Point>),
    /// Meanwhile the box under it opens.
    BoxOpens,
    /// Whether those who make Dardo may know how it is used, from now on.
    Usage(bool),
    /// Something is written in a window that they have not kept yet, or no more. Nobody else has it.
    Writes(bool),
    /// They want to hear how the voice sounds that reads aloud, or have heard
    /// enough.
    Sample(bool),
}
