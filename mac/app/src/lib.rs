//! The Mac app without its windows: what the user chose, a session with the
//! brain, and what there is to see. Nothing in it calls macOS itself: it is tested
//! on a Linux, too.
#![cfg(unix)]

mod app;
mod choice;
mod claude;
mod errands;
mod host;
mod light;
mod limits;
mod memory;
mod microphone;
mod mind;
mod notice;
mod open;
mod orders;
mod others;
mod ports;
mod report;
mod session;
mod settings;
mod sharing;
mod shortcut;
mod show;
mod tasks;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod to_say;
mod tongue;
mod view;
mod wait;
mod wish;
pub mod words;

pub use app::{first_view, run};
pub use claude::{Brings, Missing};
pub use dardo_stage::Speed;
pub use dardo_update::{REPOSITORY, Release, Update, Version};
/// What those who make Dardo are told, for whoever shows it.
pub use dardo_usage as usage;
pub use host::{by_host, by_host_on_a_line};
pub use limits::Used;
pub use notice::Notice;
pub use ports::{
    Brain, Brains, Diary, Guard, Mac, NotFetched, Places, Ports, Provider, Running, Sound, SpeechModel, TellSign, Why,
};
pub use settings::{Before, Settings};
pub use sharing::Sharing;
pub use shortcut::{Modifier, Refusal, Shortcut, TalkKey};
pub use tongue::{asks, pay_words, stops};
pub use view::{Download, Fix, Known, Problem, Rehearsal, Status, Taken, Talk, Thinks, View, Way};
pub use wish::Wish;
