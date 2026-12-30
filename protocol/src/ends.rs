//! What is at work on the computer of the user and ends by itself, and how
//! an app says that it is over.

use serde::{Deserialize, Serialize};

/// What is at work, as far as the apps say it.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct Works {
    pub all: Vec<AtWork>,
    /// Apps that did not say in time what they have open, by their names:
    /// nobody knows what else is at work there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub silent: Vec<String>,
}

/// A download, a command in a terminal, an agent in one of its tabs.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct AtWork {
    /// By this the client finds it again, also after a restart. It means
    /// nothing to anybody else.
    pub thing: String,
    pub kind: WorkKind,
    /// "report.pdf", "cargo test", the title of a tab. The user reads it, also
    /// when they have to say which one they mean. No model gets it. Empty: it
    /// has none yet, as a download of Chrome.
    pub name: String,
    /// So many bytes of it are there. Only of a download without a name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// The app that it is in, by its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// `None`: it is somewhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<Near>,
    /// It does not end by itself, as a server.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub endless: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WorkKind {
    /// A file that comes in.
    Download,
    /// Something in a terminal: a run of tests, the answer of an agent.
    Command,
    Other,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Near {
    /// The pointer is on it, or was when they spoke.
    Pointed,
    /// They have it in front.
    Front,
}

/// What happens with the thing that one of them watches.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RepeatSign {
    pub id: String,
    pub sign: Sign,
    /// A tab in front of it hides it, so a picture of its app would show
    /// something else.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub behind: bool,
    /// What the file of a download is called, once it is whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Sign {
    /// It is over, and it went as it should: the file is there, the program
    /// said that all went well.
    Well,
    /// It is over, and the program said that it failed.
    Badly,
    /// Somebody ended it before its end.
    Stopped,
    /// It is gone, and nobody can say how it went.
    Over,
    /// Nothing is at work there now: it is over, or it waits for the user.
    Rests,
    /// It is at work again, so `Rests` or `Still` meant nothing.
    Moves,
    /// It is there, and does not get on any more: nothing of it has moved for ten minutes, or a download broke off.
    Still,
    /// Its app has not answered for a minute, so nobody knows. It is asked
    /// further.
    Silent,
    /// Nobody can tell anything of it any more.
    Lost,
}
