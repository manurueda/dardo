//! Plays one order after another through a whole brain, as in a real session. Whoever hears, thinks and acts is a
//! stand-in, and the clock is the paused one of the test: it goes on when nobody has anything to do.

use std::cell::Cell;
use std::net::Ipv4Addr;
use std::path::Path;
use std::process::Stdio;
use std::rc::Rc;
use std::time::Duration;
use std::{env, fs, io};

use dardo::Outside;
use dardo_http::Http;
use dardo_kernel::config::{ConfigError, Sources};
use dardo_kernel::connection::{Connection, Message};
use dardo_kernel::job::unless;
use dardo_kernel::model::System;
use dardo_kernel::phrases::{Phrase, Phrases};
use dardo_kernel::{Config, Conversation, Job, Model, Recognizer};
use dardo_protocol::SESSION_PATH;
use dardo_protocol::brain::SessionUpdate;
use futures_util::future::{LocalBoxFuture, ready};
use futures_util::{SinkExt, StreamExt};
use tempfile::TempDir;
use tokio::net::{TcpListener, TcpStream};
use tokio::process::{Child, Command};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{Instant, interval, sleep, sleep_until};
use tokio_tungstenite::tungstenite::Message as Frame;
use tokio_tungstenite::{WebSocketStream, client_async};

use crate::app::App;
use crate::claude::Claude;
use crate::diary::Diary;
use crate::director::Wrong;
use crate::doors;
use crate::happened::Happened;
use crate::mac::Mac;
use crate::order::Order;
use crate::voice::{MOMENT, Voice};

/// The variable that lets Dardo work while they still talk.
const SWITCH: (&str, &str) = ("DARDO_WORKS_WHILE_TALKING", "1");
/// Nobody holds the talk keys, so nothing has to hear those. And what it writes goes nowhere but into its home.
const ALWAYS: [(&str, &str); 2] = [("DARDO_STT", "off"), ("DARDO_RUNS_DIR", "~/runs")];

/// Nobody talks so soon that the brain has not seen the screen.
const SEES_IT_WITHIN: Duration = Duration::from_secs(1);
/// An order is over when nothing has come for so long.
const QUIET: Duration = Duration::from_secs(2);
/// What is not over by then never ends, if nobody says otherwise.
const LONGEST: Duration = Duration::from_secs(5 * 60);
/// A program that does not listen by then never does.
const STARTS_WITHIN: Duration = Duration::from_secs(60);

pub struct Player {
    diary: Rc<Diary>,
    voice: Rc<Voice>,
    claude: Rc<Claude>,
    app: Rc<App>,
    phrases: Phrases,
    longest: Cell<Duration>,
    began: Instant,
    /// The brain, its app and the microphone. They go on until this is dropped, and then the folder goes.
    work: Vec<Job<()>>,
    /// The brain, where it is a program of its own. It ends with this.
    _program: Option<Child>,
    home: TempDir,
}

impl Player {
    /// Only inside of a test with the flavor `local` and a paused clock. It fails when the brain does not begin.
    pub async fn new(works_while_talking: bool) -> Player {
        let on = works_while_talking.then_some(SWITCH);
        Player::with(on.as_slice()).await
    }

    /// The same of a brain with these settings, each as the variable for it: `("DARDO_LOG_SESSIONS", "1")`. It fails
    /// with the name of one that this brain does not know.
    pub async fn with(settings: &[(&str, &str)]) -> Player {
        let home = tempfile::tempdir().expect("there is room for a folder");
        let config = config(home.path(), settings).unwrap_or_else(|why| panic!("{why}"));
        let phrases = config.phrases.clone();
        let stands = StandIns::default();
        let played = Played {
            voice: stands.voice.clone(),
            claude: stands.claude.clone(),
        };
        let brain = dardo::start(Rc::new(config), Rc::new(played)).expect("this computer has random numbers");
        let (ours, theirs) = Connection::pair();
        let brain = Job::spawn(async move { brain.attend(ours).await.expect("it takes such an app") });
        let behind = Behind {
            work: vec![brain],
            program: None,
            phrases,
            home,
        };
        let player = Player::begins(stands, theirs, behind).await;
        player.unwrap_or_else(|why| panic!("{why}"))
    }

    /// The same orders in `program`, the `dardo` of any version, by the clock of this computer. `claude_code` passes on
    /// what the one of the user would say (`bin/speed.rs`). The error says why it cannot be played.
    pub async fn of_program(program: &Path, claude_code: &Path, settings: &[(&str, &str)]) -> Result<Player, String> {
        let begins = Player::with_doors(program, claude_code, settings).await;
        let (stands, theirs, behind) = begins.map_err(|e| format!("{}: {e}", program.display()))?;
        Player::begins(stands, theirs, behind).await
    }

    async fn with_doors(
        program: &Path,
        claude_code: &Path,
        settings: &[(&str, &str)],
    ) -> io::Result<(StandIns, Connection, Behind)> {
        let home = tempfile::tempdir()?;
        let door = || TcpListener::bind((Ipv4Addr::LOCALHOST, 0));
        let (ear, mind) = (door().await?, door().await?);
        let claude = home.path().join(format!("claude{}", env::consts::EXE_SUFFIX));
        fs::copy(claude_code, &claude)?;
        fs::write(claude.with_extension("port"), mind.local_addr()?.port().to_string())?;
        // Nobody else gets this number so soon after.
        let port = door().await?.local_addr()?.port();
        let log = home.path().join("log.txt");
        let mut brain = Command::new(program)
            .args(["serve", "--port", &port.to_string()])
            .envs(["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA"].map(|name| (name, home.path())))
            .envs([("DARDO_PROVIDER", doors::MODEL), ("DARDO_LIVE_PROVIDER", doors::MODEL)])
            .envs([
                ("DARDO_STT", "off"),
                ("DARDO_LOCAL_STT", "whisper-local"),
                ("DARDO_STT_LANGUAGE", "en"),
            ])
            .envs([("DARDO_DECIDER", "local"), ("DARDO_DRIVE_ALLOWED", "1")])
            .env(
                "DARDO_WHISPER_LOCAL_BASE_URL",
                format!("http://{}/v1", ear.local_addr()?),
            )
            .env("DARDO_CLAUDE_BIN", &claude)
            .envs(settings.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(fs::File::create(&log)?)
            .kill_on_drop(true)
            .spawn()?;
        let start = Instant::now();
        let stream = loop {
            match TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await {
                Ok(stream) => break stream,
                Err(e) if start.elapsed() > STARTS_WITHIN => return Err(e),
                Err(_) => sleep(MOMENT).await,
            }
            if let Some(ended) = brain.try_wait()? {
                let why = fs::read_to_string(&log)?;
                return Err(io::Error::other(format!("it ended with {ended}: {why}")));
            }
        };
        stream.set_nodelay(true)?;
        let address = format!("ws://127.0.0.1:{port}{SESSION_PATH}");
        let (socket, _) = client_async(address, stream).await.map_err(io::Error::other)?;
        let (ours, theirs) = Connection::pair();
        let stands = StandIns::default();
        let (voice, claude) = (stands.voice.clone(), stands.claude.clone());
        let behind = Behind {
            work: vec![
                Job::spawn(passes_on(socket, ours)),
                Job::spawn(async move { doors::ear(ear, voice).await.expect("its ear has a door") }),
                Job::spawn(async move { doors::claude(mind, claude).await.expect("its Claude has a door") }),
            ],
            program: Some(brain),
            phrases: Phrases::default(),
            home,
        };
        Ok((stands, theirs, behind))
    }

    /// `brain`: what an app hears of it, and where it hears the app.
    async fn begins(stands: StandIns, brain: Connection, behind: Behind) -> Result<Player, String> {
        let mac = Mac::read("orders/mac.json", include_str!("../orders/mac.json"))?;
        let StandIns { diary, voice, claude } = stands;
        let app = App::open(mac, diary.clone(), brain.told);
        let mut work = behind.work;
        work.push(Job::spawn(app.clone().work(brain.heard)));
        work.push(match behind.program {
            None => Job::spawn(microphone(app.clone(), voice.clone())),
            Some(_) => Job::spawn(microphone_by_the_clock(app.clone(), voice.clone())),
        });
        app.turns_live_on();
        let player = Player {
            diary,
            voice,
            claude,
            app,
            phrases: behind.phrases,
            longest: LONGEST.into(),
            began: Instant::now(),
            work,
            _program: behind.program,
            home: behind.home,
        };
        player.comes("it hears them", || player.app.is_live()).await?;
        Ok(player)
    }

    /// From now on it is noted, too, when their words are text.
    pub fn notes_words(&self) {
        self.app.notes_words();
    }

    /// The home that this brain knows of. What it keeps is in `.dardo` there, and the logs of its sessions in `runs`.
    pub fn home(&self) -> &Path {
        self.home.path()
    }

    /// From the next order on the Director goes wrong in this way. `None`: it does what the order says.
    pub fn directs(&self, wrong: Option<Wrong>) {
        self.claude.directs(wrong);
    }

    /// So long from the beginning of an order to its end, and it never ends. Whoever knows how long theirs are does not
    /// have to play five minutes in which nothing comes.
    pub fn gives_up_after(&self, longest: Duration) {
        self.longest.set(longest);
    }

    /// They change their settings.
    pub fn sets(&self, changed: &SessionUpdate) {
        self.app.sets(changed);
    }

    /// The user wants a record of their orders.
    pub fn keeps_a_record(&self) {
        self.app.keeps_a_record();
    }

    /// What a recording of them would hold, from now on. The sound of thousands of orders fills the memory, so nobody
    /// follows them otherwise.
    pub fn phrases(&self) -> UnboundedReceiver<Phrase> {
        self.phrases.follow()
    }

    /// Says it, or types it, and goes on until Dardo has nothing left to do. The test fails with all that happened
    /// until then when that never comes, or when a line comes that nobody has drawn.
    pub async fn play(&self, order: &Order) -> Happened {
        self.tries(order).await.unwrap_or_else(|why| panic!("{why}"))
    }

    /// The same for whoever goes on when an order cannot be played. The error is the reason, which is its first line,
    /// and all that happened until then. After that nobody knows what this brain still does: the next order needs
    /// another player.
    pub async fn tries(&self, order: &Order) -> Result<Happened, String> {
        // Each order begins at the same place between two reports of the app, however long the ones before it took.
        let seconds = self.began.elapsed().as_secs() + 1;
        sleep_until(self.began + Duration::from_secs(seconds)).await;
        let order = Rc::new(order.clone());
        self.claude.begins(order.clone());
        self.app.begins(order.clone())?;
        sleep(SEES_IT_WITHIN).await;

        self.diary.begins();
        let types = order.types.clone().map(|typed| {
            let app = self.app.clone();
            Job::spawn(async move {
                sleep(Duration::from_millis(typed.after)).await;
                app.types(typed.words);
            })
        });
        match order.typed {
            true => self.app.types(order.say.join(" ")),
            false => self.voice.says(&order),
        }
        let (mut last, mut so_far) = (Instant::now(), 0);
        let is_over = || {
            let now = self.diary.so_far();
            let types = types.as_ref().is_some_and(|types| !types.is_finished());
            if self.is_busy() || types || now != so_far {
                (last, so_far) = (Instant::now(), now);
            }
            last.elapsed() >= QUIET
        };
        self.comes(&order.id, is_over).await?;
        Ok(self.diary.tells(&order.id))
    }

    /// As the last order left it.
    pub fn mac(&self) -> Mac {
        self.app.mac()
    }

    fn is_busy(&self) -> bool {
        !self.voice.is_silent() || self.claude.is_asked() || self.app.is_busy()
    }

    /// Waits for that, which is the end of `what`. The error: it never comes.
    async fn comes(&self, what: &str, mut is_so: impl FnMut() -> bool) -> Result<(), String> {
        let start = Instant::now();
        while !is_so() {
            sleep(MOMENT).await;
            // What they fell over is printed above.
            let is_gone = self.work.iter().any(Job::is_finished);
            let is_late = start.elapsed() > self.longest.get();
            let why = self.app.failed().or(self.claude.failed());
            let why = why.or(is_gone.then(|| "the brain or its app is gone".into()));
            if let Some(why) = why.or(is_late.then(|| "it never ends".into())) {
                let still = if is_late {
                    format!("still {:?}\n", self.app.busy())
                } else {
                    String::new()
                };
                return Err(format!("{why}\n{}{still}", self.diary.tells(what)));
            }
        }
        Ok(())
    }
}

/// The same on every computer: nothing of its environment and none of its files is in it. `chosen`: what a test wants
/// otherwise.
fn config(home: &Path, chosen: &[(&str, &str)]) -> Result<Config, ConfigError> {
    let home = home.to_string_lossy();
    let vars = [("HOME", &*home)]
        .into_iter()
        .chain(ALWAYS)
        .chain(chosen.iter().copied());
    let config = Config::load(Sources {
        env: vars.map(|(name, value)| (name.to_owned(), value.to_owned())).collect(),
        ..Sources::default()
    })?;
    // A variable for a setting that does not exist is skipped, and then a test would play something else than it says.
    let setting = |name: &str| name.strip_prefix("DARDO_").map(str::to_lowercase);
    let is_unknown = |name: &&str| setting(name).is_none_or(|setting| !config.named.contains(&setting));
    match chosen.iter().map(|(name, _)| *name).find(is_unknown) {
        Some(name) => Err(ConfigError::new(format!("this brain has no setting {name}"))),
        None => Ok(config),
    }
}

/// Who plays all that is not Dardo, and writes it down.
struct StandIns {
    diary: Rc<Diary>,
    voice: Rc<Voice>,
    claude: Rc<Claude>,
}

impl Default for StandIns {
    fn default() -> StandIns {
        let diary = Rc::<Diary>::default();
        StandIns {
            voice: Rc::new(Voice::new(diary.clone())),
            claude: Claude::new(diary.clone()),
            diary,
        }
    }
}

/// What a brain needs for as long as it is there.
struct Behind {
    work: Vec<Job<()>>,
    program: Option<Child>,
    phrases: Phrases,
    home: TempDir,
}

/// What an app and a brain that is a program of its own say to each other, until one of them is gone.
async fn passes_on(socket: WebSocketStream<TcpStream>, app: Connection) {
    let Connection { mut heard, told } = app;
    let (mut to, mut from) = socket.split();
    let there = async {
        while let Some(message) = heard.recv().await {
            let sent = to.send(match message {
                Message::Text(text) => Frame::text(text),
                Message::Media(media) => Frame::binary(media),
            });
            if sent.await.is_err() {
                return;
            }
        }
    };
    let back = async {
        while let Some(Ok(frame)) = from.next().await {
            let message = match frame {
                Frame::Text(text) => Message::Text(text.as_str().into()),
                Frame::Binary(media) => Message::Media(media.into()),
                _ => continue,
            };
            if told.send(message).is_err() {
                return;
            }
        }
    };
    let _ = unless(there, back).await;
}

/// As the one below, on a clock that nobody has paused: what a sleep takes too long is made up for.
async fn microphone_by_the_clock(app: Rc<App>, voice: Rc<Voice>) {
    let mut moments = interval(MOMENT);
    loop {
        moments.tick().await;
        app.sounds(&voice.next_apart());
    }
}

/// It hears the room, too.
async fn microphone(app: Rc<App>, voice: Rc<Voice>) {
    loop {
        sleep(MOMENT).await;
        app.sounds(&voice.next());
    }
}

/// Who hears and who thinks.
struct Played {
    voice: Rc<Voice>,
    claude: Rc<Claude>,
}

impl Outside for Played {
    fn model(&self, spec: &str, _: &Config, _: &Http) -> Result<Rc<dyn Model>, ConfigError> {
        Ok(self.claude.thinks(spec))
    }

    fn conversation(&self, spec: &str, _: &Config, _: &Http, system: System) -> Option<Box<dyn Conversation>> {
        Some(self.claude.talks(spec, system))
    }

    fn ask_limits<'a>(&self, _: &'a Config) -> LocalBoxFuture<'a, ()> {
        Box::pin(ready(()))
    }

    fn ear(&self, _: &Config) -> Result<Rc<dyn Recognizer>, String> {
        Ok(self.voice.clone())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::happened::What;

    fn order(lines: &[&str]) -> Order {
        Order {
            id: "shows-friday".into(),
            front: "Calendar".into(),
            say: vec!["What is there on Friday?".into()],
            does: vec![lines.iter().map(|&line| line.into()).collect()],
            ..Order::default()
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn an_order_goes_from_the_voice_to_the_mac_and_its_end_to_the_user() {
        let player = Player::new(false).await;
        let happened = player
            .play(&order(&["click @\"Friday\"", "DONE Nothing is there."]))
            .await;
        let told: Vec<&What> = happened.all.iter().map(|moment| &moment.what).collect();
        assert_eq!(*told[0], What::Says("What is there on Friday?".into()));
        assert!(told.contains(&&What::IsTold("Nothing is there.".into())), "{happened}");
        let pressed = || player.mac().app().unwrap().windows[0].pressed.clone();
        assert_eq!(pressed().as_deref(), Some("Friday"));
        // The next one finds the Mac as it was at first.
        let happened = player.play(&order(&["DONE Again nothing."])).await;
        assert!(
            happened.to_string().contains("they are told \"Again nothing.\""),
            "{happened}"
        );
        assert_eq!(pressed(), None);
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    #[should_panic(expected = "nobody has drawn what comes of this line: drag 9 9 60 60")]
    async fn a_line_that_nobody_has_drawn_does_not_pass_for_done() {
        Player::new(false).await.play(&order(&["drag 9 9 60 60", "DONE"])).await;
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    #[should_panic(expected = "it never ends\n== shows-friday\n     0 they say \"What is there on Friday?\"")]
    async fn what_never_ends_fails_with_what_happened_until_then() {
        let order = Order {
            thinks: crate::order::Times::Always(400_000),
            ..order(&["DONE"])
        };
        let player = Player::new(false).await;
        player.gives_up_after(Duration::from_secs(20));
        player.play(&order).await;
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    #[should_panic(expected = "shows-friday: no app on this Mac is called Chess")]
    async fn an_order_needs_an_app_that_is_there() {
        let order = Order {
            front: "Chess".into(),
            ..order(&["DONE"])
        };
        Player::new(false).await.play(&order).await;
    }

    /// Whoever plays thousands of orders goes on with the next one.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn the_first_line_of_an_error_is_the_reason() {
        let player = Player::new(false).await;
        assert!(player.tries(&order(&["DONE"])).await.is_ok());
        let why = player.tries(&order(&["drag 9 9 60 60", "DONE"])).await.unwrap_err();
        let (reason, happened) = why.split_once('\n').unwrap();
        assert_eq!(reason, "nobody has drawn what comes of this line: drag 9 9 60 60");
        assert!(happened.starts_with("== shows-friday\n     0 they say"), "{happened}");
    }

    #[test]
    fn the_settings_are_the_same_on_every_computer() {
        let home = tempfile::tempdir().unwrap();
        let config = config(home.path(), &[]).unwrap();
        assert_eq!(config.named.iter().collect::<Vec<_>>(), ["runs_dir", "stt"]);
        assert!(config.live_provider.starts_with("claude-code:") && config.notes.is_empty());
        for folder in [&config.data_dir, &config.runs_dir] {
            assert!(folder.starts_with(home.path()), "{}", folder.display());
        }
        assert_eq!(config.env.iter().count(), 3);
    }

    /// Whichever brain it is, nobody plays with a switch off and thinks that it is on.
    #[test]
    fn a_setting_counts_or_it_is_not_there() {
        let home = tempfile::tempdir().unwrap();
        assert!(config(home.path(), &[SWITCH]).unwrap().works_while_talking);
        for name in ["DARDO_FLIES_WHILE_TALKING", "WORKS_WHILE_TALKING"] {
            let why = config(home.path(), &[SWITCH, (name, "1")]).unwrap_err();
            assert_eq!(why.to_string(), format!("this brain has no setting {name}"));
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn a_session_has_a_log_when_the_settings_say_so() {
        for (settings, logs) in [(&[][..], 0), (&[("DARDO_LOG_SESSIONS", "1")], 1)] {
            let player = Player::with(settings).await;
            player.play(&order(&["DONE"])).await;
            let written = fs::read_dir(player.home().join("runs")).map_or(0, Iterator::count);
            assert_eq!(written, logs, "{settings:?}");
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn an_order_is_in_the_record_of_a_user_who_wants_one() {
        for wants_one in [false, true] {
            let player = Player::new(false).await;
            if wants_one {
                player.keeps_a_record();
            }
            player.play(&order(&["DONE"])).await;
            let kept = fs::read_to_string(player.home().join(".dardo/record.jsonl")).unwrap_or_default();
            assert_eq!(kept.contains("What is there on Friday?"), wants_one, "{kept}");
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn whoever_follows_what_they_say_gets_it_with_its_words() {
        let player = Player::new(false).await;
        player.play(&order(&["DONE"])).await;
        let mut phrases = player.phrases();
        assert!(phrases.try_recv().is_err(), "nobody had asked for that one");
        player.play(&order(&["DONE"])).await;
        let phrase = phrases.try_recv().unwrap();
        assert_eq!(phrase.words.unwrap(), "What is there on Friday?");
        assert!(!phrase.sound.is_empty());
    }
}
