//! What one has to have to see the same thing go wrong: this version on such a Mac, who thinks and hears, and how they
//! want it to work.

use std::env::consts::ARCH;

use dardo_kernel::Config;
use dardo_kernel::config::{key_vendor, split_spec};
use dardo_kernel::egress::{Job, is_local, speech_is_local};
use dardo_protocol::Mode;
use dardo_stage::brand::NAME;
use dardo_text::Language;
use dardo_text::text::squash;
use serde_json::{Value, json};

use crate::settings::{Before, Settings};

/// Of the settings, those that change what happens and have nothing of theirs in them, by their names in the file. The
/// rest of these is said in words.
pub(super) const TOLD: [&str; 16] = [
    "sends",
    "pays",
    "signs_in",
    "tolerance",
    "memory",
    "programs_ask",
    "companion",
    "follows_pointer",
    "speed",
    "text_size",
    "drawings_seen",
    "in_screenshots",
    "list_in_corner",
    "numbers",
    "speaks",
    "records_voice",
];

pub struct Setup<'a> {
    pub version: &'a str,
    pub macos: String,
    /// See [`sizes`](super::sizes).
    pub seen: String,
    /// What they talk in. `None`: nobody knows.
    pub speaks: Option<Language>,
    /// As macOS names it: `en-US`.
    pub mac_in: Option<String>,
    /// `None`: nobody thinks yet.
    pub config: Option<&'a Config>,
    pub settings: &'a Settings,
    pub is_live: bool,
}

impl Setup<'_> {
    pub fn lines(&self) -> Vec<String> {
        let chip = if ARCH == "aarch64" { "Apple silicon" } else { "Intel" };
        let mut lines = vec![
            format!("{NAME} {}, macOS {}, {chip}", self.version, self.macos),
            self.seen.clone(),
        ];
        let speaks = self.speaks.map(|language| format!("I speak {language:?}"));
        let mac_in = self.mac_in.as_ref().map(|language| format!("the Mac is in {language}"));
        lines.extend(together([speaks, mac_in]));
        lines.extend(self.config.map(|config| self.thinks(config)));
        lines.push(self.works());
        lines.extend(self.changed());
        lines
    }

    fn thinks(&self, config: &Config) -> String {
        let with = |job, spec: &str| through(spec, is_local(job, spec, config));
        let thinks = with(Job::Planner, &config.provider);
        let live = match with(Job::Live, &config.live_provider) {
            live if live == thinks => "also in Live".into(),
            live => format!("in Live with {live}"),
        };
        // Most have no model for that, and it goes by rules of its own.
        let judges = match split_spec(&config.decider) {
            (_, "") => "judges on this Mac".into(),
            _ => format!("judges with {}", with(Job::Decider, &config.decider)),
        };
        let hears = match &*config.stt {
            "off" => "hears nothing".into(),
            stt => format!("hears with {}", through(stt, speech_is_local(stt, config))),
        };
        let told = [
            Some(format!("Thinks with {thinks}")),
            Some(live).filter(|_| self.is_live),
            Some(judges),
            Some(hears),
        ];
        together(told).unwrap_or_default()
    }

    fn works(&self) -> String {
        let Settings {
            mode, countdown, drive, ..
        } = self.settings;
        let how = match mode {
            Mode::Background if *drive => "Works behind my windows",
            Mode::Background => "Works behind my windows and may not use my mouse",
            _ => "Works with my mouse and keyboard",
        };
        let before = match self.settings.before() {
            Before::Asks => "asks me before it sends, deletes or closes".into(),
            Before::CountsDown => format!("counts down {countdown} s before it sends, deletes or closes"),
            Before::AtOnce => "sends, deletes and closes at once".into(),
        };
        let live = if self.is_live { "Live is on" } else { "Live is off" };
        [how, &before, live].join(", ")
    }

    /// In the settings. Which app it is that it may work in is theirs to know.
    fn changed(&self) -> Option<String> {
        let [now, usual] = [self.settings, &Settings::default()].map(|settings| json!(settings));
        let changed = TOLD.into_iter().filter(|name| now[name] != usual[name]);
        let changed = changed.map(|name| {
            let is = match &now[name] {
                Value::Bool(true) => "on",
                Value::Bool(false) => "off",
                other => other.as_str().unwrap_or("changed"),
            };
            format!("{} {is}", name.replace('_', " "))
        });
        let only_app = self.settings.only_app.as_ref();
        let only_app = only_app.map(|_| "works in one app only".to_owned());
        let told = together(only_app.into_iter().chain(changed).map(Some))?;
        Some(format!("Changed in the settings: {told}"))
    }
}

/// What there is of it, one behind the other.
fn together(told: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let told = told.into_iter().flatten().collect::<Vec<_>>().join(", ");
    (!told.is_empty()).then_some(told)
}

/// A model, and how they reach it: never where, since that can be a computer of theirs.
fn through(spec: &str, is_local: bool) -> String {
    let (vendor, model) = split_spec(spec);
    if vendor == "structured" && !model.is_empty() {
        return through(model, is_local);
    }
    // "ft:gpt-4.1:their-company:…" names whoever trained it.
    let model = match model.strip_prefix("ft:") {
        Some(own) => format!("my own {}", own.split(':').next().unwrap_or_default()),
        None => model.to_owned(),
    };
    let told = match &*vendor {
        "claude-code" => format!("{model} through Claude Code"),
        "codex" => format!("{model} through Codex"),
        "chatgpt" => format!("{model} through ChatGPT"),
        _ if is_local => format!("{vendor} {model} on this Mac"),
        _ => match key_vendor(spec) {
            Some(owner) => format!("{model} with a key for {owner}"),
            None => format!("{model} through {vendor}"),
        },
    };
    squash(&told)
}
