//! The program: from what the user typed to the end of what they asked for.

use std::env;
use std::mem;
use std::time::Duration;

use dardo::{Settings, as_started};
use dardo_kernel::config::Env;
use dardo_kernel::recipient::recipients;
use dardo_protocol::brain::Platform;
use dardo_protocol::{BrainEvent, ErrorEvent, Mode, Origin};

use crate::args::{Args, HELP};
use crate::backend::Backends;
use crate::consent::Sharing;
use crate::fakes;
use crate::link::{Link, installed};
use crate::privacy::{CaptureScope, TargetBinding, private_display};
use crate::session::{Client, Terms, UserMonitor};
use crate::terminal::{Console, Terminal};
use crate::voice::conversation::Conversation;
use crate::voice::{self, Way};
use crate::who;

/// How long it can take until Esc is noticed.
pub(crate) const LOOK_EVERY: Duration = Duration::from_millis(20);

/// It takes a while until something happens. Whoever sees nothing clicks, and that
/// stops it.
pub(crate) const THINKS: &str = "Thinking…";

/// Every system gives the main display this number.
const MAIN_DISPLAY: u32 = 1;

/// What the program of one system adds.
pub struct System {
    /// As the brain is told of it, with its version.
    pub name: &'static str,
    pub platform: Platform,
    /// What is so on the desktop that it runs on.
    pub words: fn(&Env) -> Words,
    /// Its screen, elements and hands, for the app the user picked.
    pub open: fn(&Args) -> Result<Opened, String>,
}

/// For the user to read before their yes.
pub struct Words {
    /// The one of several screens that it sees.
    pub which_screen: &'static str,
    /// With one app: that they pick its window themselves.
    pub which_window: Option<&'static str>,
    /// What else they have to allow, or it cannot use their mouse and keyboard.
    pub to_allow: Option<&'static str>,
    pub how_to_stop: &'static str,
    /// The microphone, and how they are heard again.
    pub how_to_mute: &'static str,
    /// Once they have.
    pub muted: &'static str,
    /// Where it hears them only as long as they press something.
    pub how_to_talk: &'static str,
}

impl Words {
    /// Where it sees the main screen, and their keys.
    pub const USUAL: Words = Words {
        which_screen: "Of several screens it only sees the main one.",
        which_window: None,
        to_allow: None,
        how_to_stop: "Esc twice stops it.",
        how_to_mute: "Press Control twice to mute it, and type unmute to go on.",
        muted: "Muted. Type unmute, and I listen again.",
        how_to_talk: "To talk, press Control twice and hold it the second time.",
    };
}

pub struct Opened {
    pub backends: Backends,
    /// The app instance `--private` names.
    pub target: Option<TargetBinding>,
    pub user: UserMonitor,
}

pub fn main(system: &System) -> ! {
    dardo::is_named_as_started();
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("-h" | "--help") => {
            Console::default().tell(&as_started(HELP.trim_end()));
            dardo::leave(0)
        }
        // What the brain can do besides, such as `dardo doctor`.
        Some(command) if command == "--version" || !command.starts_with('-') => dardo::main(),
        _ => {}
    }
    let args = match Args::read(&args) {
        Ok(args) => args,
        Err(why) => {
            eprintln!("error: {}", as_started(&why));
            dardo::leave(2)
        }
    };
    let stays = args.text.is_none();
    let mut terminal = Console::default();
    let env = Env::from_process().with_vault(dardo::vault());
    let Err(why) = run(system, args, &env, &mut terminal) else {
        dardo::leave(0)
    };
    eprintln!("error: {}", as_started(&why));
    if stays {
        // Its window closes with it, and nobody could read this.
        terminal.ask("Press Enter to close.");
    }
    dardo::leave(1)
}

/// An error is a sentence for the user.
pub fn run(system: &System, args: Args, env: &Env, terminal: &mut dyn Terminal) -> Result<(), String> {
    terminal.begin();
    let done = work(system, args, env, terminal);
    terminal.leave();
    done
}

fn work(system: &System, mut args: Args, env: &Env, terminal: &mut dyn Terminal) -> Result<(), String> {
    if let Some(why) = terminal.unheard() {
        // Without a task it could only ask them for one.
        if args.text.is_none() {
            return Err(why.into());
        }
        terminal.tell(why);
    }
    if can_be_asked(&args, terminal) && !who::is_known(&args.settings, env, terminal)? {
        return Ok(());
    }
    while session(system, &mut args, env, terminal)? {}
    Ok(())
}

/// Whoever gave a task waits for that, and a script for nobody.
fn can_be_asked(args: &Args, terminal: &dyn Terminal) -> bool {
    args.text.is_none() && terminal.is_there()
}

/// From their yes to the last thing that they ask for. Whether another one follows, with
/// somebody else who thinks.
fn session(system: &System, args: &mut Args, env: &Env, terminal: &mut dyn Terminal) -> Result<bool, String> {
    let ears = voice::ears(args, env, terminal);
    let settings = args.settings.clone();
    let settings = match &ears {
        Ok(_) => settings,
        // Nobody listens or talks here.
        Err(_) => settings.with("stt", "off").with("live_provider", "off"),
    };
    let settled = settings.settle_on_what_works(env.clone());
    let (config, is_there) = settled.map_err(|why| why.to_string())?;
    for note in &config.notes {
        terminal.tell(&as_started(&format!("note: {note}")));
    }
    // Whoever they once agreed to may be gone, such as a plan that has ended.
    if !is_there && can_be_asked(args, terminal) {
        return who::ask(&args.settings, env, terminal);
    }
    if let Err(Some(why)) = &ears {
        terminal.tell(why);
    }
    let ears = ears.ok();
    let words = (system.words)(env);
    let way = ears.as_deref().map(|ears| Way::new(&config, ears, &words));
    let mut voice = ears.zip(way);
    if args.fake {
        terminal.tell("This is a screen that is none: nothing here is seen or touched.");
    } else {
        let sharing = Sharing {
            what: shared(args),
            whom: recipients([&config.provider, &config.decider].map(String::as_str), &config),
            voice: voice.as_ref().map(|(_, way)| way.clone()),
            hands: args.mode == Mode::Drive,
        };
        let which = match args.private {
            None => Some(words.which_screen),
            Some(_) => words.which_window,
        };
        let (sees, hears, uses) = (sharing.sees(), sharing.hears(), sharing.uses());
        let all = [
            Some(sees.as_str()),
            which,
            hears.as_deref(),
            uses.as_deref(),
            words.to_allow.filter(|_| sharing.hands),
            Some(words.how_to_stop),
        ];
        all.into_iter().flatten().for_each(|words| terminal.tell(words));
        if !sharing.settle(env, args.yes, terminal)? {
            voice = None;
        }
    }
    let opened = match args.fake {
        true => fake(args),
        false => (system.open)(args)?,
    };
    let terms = Terms {
        client: system.name.into(),
        platform: system.platform,
        mode: args.mode,
        scope: scope(args, &opened)?,
        max_width: args.max_width,
        answers: terminal.is_there(),
        // The default is for programs that announce nothing.
        asks_first: config.confirmations && config.named.contains("confirmations"),
        talks: voice.is_some(),
        tongue: *config.tongue.lock(),
    };
    if args.mode == Mode::DryRun {
        terminal.tell("This is a dry run: it tells what it would do, and does not click or type.");
    }
    let its = voice::for_the_brain(&config, voice.as_ref().map(|(_, way)| way));
    let outside = voice.as_ref().map_or_else(installed, |(ears, _)| ears.outsiders());
    let link = Link::start(its, outside).map_err(|why| format!("the brain did not start: {why}"))?;
    let mut client = Client::new(terms, link, opened.backends, opened.user);
    if let Some((ears, way)) = voice {
        client.listen(ears, &config, way)?;
    }
    match &args.text {
        Some(text) => finish(&mut client, text, terminal)?.map(|()| false),
        None => converse(&mut client, &mut args.settings, env, terminal),
    }
}

/// `true`: they want to go on with somebody else.
fn converse(
    client: &mut Client,
    settings: &mut Settings,
    env: &Env,
    terminal: &mut dyn Terminal,
) -> Result<bool, String> {
    let mut is_there = client.listens();
    let mut conversation = Conversation::default();
    while let Some(text) = match client.listens() {
        true => conversation.next(client, terminal)?,
        false => {
            client.looks_away();
            terminal.ask("\nWhat should Dardo do?")
        }
    } {
        is_there = true;
        let text = without_keys(&text);
        if text.is_empty() {
            continue;
        }
        if dardo::leaves(&text) {
            break;
        }
        if who::is_asked_for(&text) {
            client.stands_still()?;
            if who::is_another(settings, env, terminal) {
                return Ok(true);
            }
            client.goes_on()?;
            continue;
        }
        if client.listens() {
            client.types(&text)?;
        } else if let Err(why) = finish(client, &text, terminal)? {
            terminal.tell(&why);
        }
    }
    match is_there {
        true => Ok(false),
        false => Err("nobody is here to ask: say what to do with --text \"...\"".into()),
    }
}

/// One task, to its end. What went wrong with it is the inner error; the
/// outer one ends the session.
fn finish(client: &mut Client, text: &str, terminal: &mut dyn Terminal) -> Result<Result<(), String>, String> {
    client.ask(text)?;
    terminal.tell(THINKS);
    let mut task = Task::default();
    let mut question = Question::default();
    loop {
        let event = client.pump(LOOK_EVERY);
        let words = client.words();
        task.tells(&words, terminal);
        let event = event?;
        question.heed(client, terminal, !words.is_empty())?;
        match event.and_then(|event| task.heed(event)) {
            Some(Ok(done)) => {
                done.iter().for_each(|done| terminal.tell(done));
                return Ok(Ok(()));
            }
            Some(Err(why)) => return Ok(Err(why)),
            None => {}
        }
    }
}

/// What the user asked for, until it is over.
#[derive(Default)]
pub(crate) struct Task {
    began: bool,
    trouble: Option<ErrorEvent>,
    read_last: Option<String>,
}

impl Task {
    /// What the session tells them meanwhile.
    pub fn tells(&mut self, words: &[String], terminal: &mut dyn Terminal) {
        words.iter().for_each(|words| terminal.tell(words));
        self.read_last = words.last().cloned().or(self.read_last.take());
    }

    /// How it ended, for them to read, unless they have. The error is what went wrong with it.
    pub fn heed(&mut self, event: BrainEvent) -> Option<Result<Option<String>, String>> {
        match event {
            // Refused before it was a task.
            BrainEvent::Error(error) if !self.began => return Some(Err(error.message)),
            BrainEvent::Error(error) => self.trouble = Some(error),
            BrainEvent::TaskUpdated(task) if task.origin == Some(Origin::User) => match task.state.as_str() {
                "done" => {
                    // Of what needed no model it is the line again, which they have read.
                    let note = last_note(task.notes).filter(|note| !note.starts_with("instant: "));
                    let note = note.unwrap_or("Done".into());
                    // Who talks with them has said it already.
                    let is_new = self.read_last.as_ref() != Some(&note);
                    return Some(Ok(is_new.then_some(note)));
                }
                "stopped" => {
                    let trouble = self.trouble.take();
                    let why = trouble.map(|error| what_went_wrong(error, last_note(task.notes)));
                    return Some(Err(why.unwrap_or("Stopped".into())));
                }
                _ => self.began = true,
            },
            _ => {}
        }
        None
    }
}

/// The line that waits for the user, as it stands in the terminal.
#[derive(Default)]
pub(crate) struct Question {
    name: String,
    line: String,
}

impl Question {
    /// Shows what waits for them, and passes on what they type. `told`: other
    /// words stand below it by now.
    pub fn heed(&mut self, client: &mut Client, terminal: &mut dyn Terminal, told: bool) -> Result<(), String> {
        let Some(stands) = client.standing() else {
            if !mem::take(self).name.is_empty() {
                // What they had begun to type was for it.
                terminal.forget();
            }
            return Ok(());
        };
        if self.name != stands.name {
            // They have not read it yet, and it can be of the agent.
            terminal.forget();
        }
        if told || self.line != stands.line {
            // It would take its own bell for somebody who talks.
            terminal.show(&stands.line, !client.is_open());
        }
        (self.name, self.line) = (stands.name, stands.line);
        if let Some(words) = terminal.typed() {
            self.line.clear();
            client.answer(&without_keys(&words))?;
            if client.standing().is_none() {
                *self = Question::default();
            }
        }
        Ok(())
    }
}

/// The first Esc may have stopped it, and the second is in what they type next.
pub fn without_keys(typed: &str) -> String {
    let words: String = typed.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    words.trim().into()
}

/// The model puts stars around what matters most. They show nothing in a terminal, so it has only the words.
pub(crate) fn without_stars(text: &str) -> String {
    let is_part = |sign: char| sign.is_ascii_alphanumeric();
    let mut words = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("**") {
        let bold = after.split_once("**").filter(|(bold, after)| {
            let is_around = !before.ends_with(is_part) && !after.starts_with(is_part);
            is_around && !bold.is_empty() && bold.trim() == *bold
        });
        // Else they stand for themselves, as in `ls **/*.rs`.
        let (bold, after) = bold.unwrap_or(("**", after));
        words.extend([before, bold]);
        rest = after;
    }
    words + rest
}

fn last_note(notes: Option<Vec<String>>) -> Option<String> {
    notes?.pop().map(|note| without_stars(&note))
}

/// With all that was tried, each on a line. `note`: tells also what the agent
/// claimed.
fn what_went_wrong(error: ErrorEvent, note: Option<String>) -> String {
    let tried = error.tried.unwrap_or_default();
    let tried = tried.iter().map(|tried| format!("\n  x {tried}"));
    let what = note.unwrap_or(error.message);
    [what].into_iter().chain(tried).collect()
}

/// The part of the screen others see.
fn shared(args: &Args) -> String {
    match &args.private {
        Some(app) => format!("the windows of {app} and nothing else of your screen"),
        None => "your whole screen".into(),
    }
}

fn scope(args: &Args, opened: &Opened) -> Result<CaptureScope, String> {
    let (Some(binding), Some(name)) = (opened.target, args.private.clone()) else {
        return Ok(CaptureScope::FullScreen { display: MAIN_DISPLAY });
    };
    let capture = &opened.backends.capture;
    let display = match &capture.displays()[..] {
        // It may come to have a window.
        [_] => Some(MAIN_DISPLAY),
        displays => private_display(binding, displays, &capture.windows()),
    };
    let display = display.ok_or_else(|| format!("no display shows a window of {name}"))?;
    Ok(CaptureScope::Private { display, binding, name })
}

fn fake(args: &Args) -> Opened {
    let app = TargetBinding {
        pid: 4242,
        start_time: 1,
    };
    let target = args.private.as_ref().map(|_| app);
    let (backends, _) = fakes::backends(target);
    Opened {
        backends,
        target,
        user: Box::new(|| Ok(vec![])),
    }
}

#[cfg(test)]
mod tests;
