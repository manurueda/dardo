//! What the user does to what is shown.

use std::time::Instant;

use dardo_protocol::brain::KnowHow;

/// For whoever runs the app. [`Stage::touched`](crate::Stage::touched) takes
/// each one first.
#[derive(Debug, Clone, PartialEq)]
pub enum Touch {
    /// The agent stops.
    Stop,
    /// To the question.
    Yes,
    No,
    /// The pointer is on something else now. `None`: nothing there waits for
    /// it.
    Over(Option<Waits>),
    /// One drawing goes, by its number.
    Dismiss(u64),
    /// So do all on the same window as that one.
    DismissWindow(u64),
    /// All of them go.
    Clear,
    /// They want to see no more of all the steps of the agent. Of a long request the bar
    /// is there still, and the card of a short one stays away.
    DismissPlan,
    /// So does what is new.
    DismissWhatsNew,
    /// So does what somebody does first.
    DismissFirstSteps,
    /// So does the card of what the user has to do. It is small then.
    DismissToDo,
    /// So does what it has found by itself.
    DismissFound,
    /// The same, and they want to see it in the app of that name. Or what it has kept, in the window of Dardo that
    /// `open` calls so.
    See(String),
    /// What the agent has done behind their windows comes before them, where it did it.
    SeeDone,
    /// What became of the line that asks them whether to keep something: they see it, press its button, or it went by
    /// itself.
    Offer(KnowHow),
    /// They want to see all the steps of the agent, of which the bar, or what is small in the
    /// corner, says only one. They stay until the user has seen enough.
    OpenPlan,
    /// The same of what they have to do, which goes by itself.
    OpenToDo,
    /// What is small in the corner goes, until something on it is another.
    HideSmall,
    /// The answer goes to the pasteboard.
    Copy(String),
    /// Who makes the app gets to know what did not work: what the card with
    /// these words is about.
    Report(String),
    /// They want what a button under what did not work stands for: this order.
    GoesOn(String),
    /// The same button leads to the settings of macOS, where they allow what is
    /// missing.
    OpenSettings,
    /// Their browser opens, where they sign in to whoever thinks.
    SignIn,
    /// These words go to who makes the app: they have read them.
    Send(String),
    /// They ticked that their data may go there, or took the tick back. It is no answer yet.
    Tick(bool),
    /// And this is their answer.
    Agree(bool),
}

/// What does not go while the pointer is on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waits {
    /// By when it came up. So does what they can send.
    Question(Instant),
    /// What the companion says, by when that came up.
    Words(Instant),
    /// By its number.
    Answer(u64),
    /// The bar of a long request, or the list under it.
    Steps,
    /// What they add to something shorter, or what somebody does first: the card in the corner.
    List,
    /// The one in the middle.
    News,
    /// The one of what they have to do.
    ToDo,
    /// The one that asks for their data.
    Consent,
    /// What it has found by itself or kept for them, by when that came up.
    Found(Instant),
    /// Whether to keep something, by when that came up.
    Offer(Instant),
}
