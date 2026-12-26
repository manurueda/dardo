//! Plays one order after another through a whole brain, as in a real session. Whoever hears, thinks and acts is a
//! stand-in, and the clock is the paused one of the test: it goes on when nobody has anything to do.

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use dardo::Outside;
use dardo_http::Http;
use dardo_kernel::config::{ConfigError, Sources};
use dardo_kernel::connection::Connection;
use dardo_kernel::{Config, Conversation, Job, Model, Recognizer};
use futures_util::future::{LocalBoxFuture, ready};
use tempfile::TempDir;
use tokio::time::{Instant, sleep, sleep_until};

use crate::app::App;
use crate::claude::Claude;
use crate::diary::Diary;
use crate::happened::Happened;
use crate::mac::Mac;
use crate::order::Order;
use crate::voice::{MOMENT, Voice};

/// How the setting is called, and the variable that turns it on.
const SWITCH: &str = "works_while_talking";
const TURNS_IT_ON: (&str, &str) = ("DARDO_WORKS_WHILE_TALKING", "1");

/// Nobody talks so soon that the brain has not seen the screen.
const SEES_IT_WITHIN: Duration = Duration::from_secs(1);
/// An order is over when nothing has come for so long.
const QUIET: Duration = Duration::from_secs(2);
/// What is not over by then never ends.
const LONGEST: Duration = Duration::from_secs(5 * 60);

pub struct Player {
    diary: Rc<Diary>,
    voice: Rc<Voice>,
    claude: Rc<Claude>,
    app: Rc<App>,
    began: Instant,
    /// The brain, its app and the microphone. They go on until this is dropped, and then the folder goes.
    work: [Job<()>; 3],
    _home: TempDir,
}

impl Player {
    /// Only inside of a test with the flavor `local` and a paused clock. It fails when the brain does not begin.
    pub async fn new(works_while_talking: bool) -> Player {
        let home = tempfile::tempdir().expect("there is room for a folder");
        let config = settings(home.path(), works_while_talking).unwrap_or_else(|why| panic!("{why}"));
        let mac = Mac::read("orders/mac.json", include_str!("../orders/mac.json"));
        let mac = mac.unwrap_or_else(|why| panic!("{why}"));

        let diary = Rc::<Diary>::default();
        let voice = Rc::new(Voice::new(diary.clone()));
        let claude = Claude::new(diary.clone());
        let played = Played {
            voice: voice.clone(),
            claude: claude.clone(),
        };
        let brain = dardo::start(Rc::new(config), Rc::new(played)).expect("this computer has random numbers");
        let (ours, theirs) = Connection::pair();
        let app = App::open(mac, diary.clone(), theirs.told);
        let work = [
            Job::spawn(async move { brain.attend(ours).await.expect("it takes such an app") }),
            Job::spawn(app.clone().work(theirs.heard)),
            Job::spawn(microphone(app.clone(), voice.clone())),
        ];
        app.turns_live_on();
        let player = Player {
            diary,
            voice,
            claude,
            app,
            began: Instant::now(),
            work,
            _home: home,
        };
        player.comes("it hears them", || player.app.is_live()).await;
        player
    }

    /// Says it, or types it, and goes on until Dardo has nothing left to do. The test fails with all that happened until
    /// then when that never comes, or when a line comes that nobody has drawn.
    pub async fn play(&self, order: &Order) -> Happened {
        // Each order begins at the same place between two reports of the app, however long the ones before it took.
        let seconds = self.began.elapsed().as_secs() + 1;
        sleep_until(self.began + Duration::from_secs(seconds)).await;
        let order = Rc::new(order.clone());
        self.claude.begins(order.clone());
        self.app.begins(order.clone()).unwrap_or_else(|why| panic!("{why}"));
        sleep(SEES_IT_WITHIN).await;

        self.diary.begins();
        match order.typed {
            true => self.app.types(order.say.join(" ")),
            false => self.voice.says(&order),
        }
        let (mut last, mut so_far) = (Instant::now(), 0);
        let is_over = || {
            let now = self.diary.so_far();
            if self.is_busy() || now != so_far {
                (last, so_far) = (Instant::now(), now);
            }
            last.elapsed() >= QUIET
        };
        self.comes(&order.id, is_over).await;
        self.diary.tells(&order.id)
    }

    /// As the last order left it.
    pub fn mac(&self) -> Mac {
        self.app.mac()
    }

    fn is_busy(&self) -> bool {
        !self.voice.is_silent() || self.claude.is_asked() || self.app.is_busy()
    }

    /// Waits for that, which is the end of `what`.
    async fn comes(&self, what: &str, mut is_so: impl FnMut() -> bool) {
        let start = Instant::now();
        while !is_so() {
            sleep(MOMENT).await;
            // What they fell over is printed above.
            let is_gone = self.work.iter().any(Job::is_finished);
            let is_late = start.elapsed() > LONGEST;
            let why = self.app.failed();
            let why = why.or(is_gone.then(|| "the brain or its app is gone".into()));
            if let Some(why) = why.or(is_late.then(|| "it never ends".into())) {
                panic!("{why}\n{}", self.diary.tells(what));
            }
        }
    }
}

/// The same on every computer: nothing of its environment and none of its files is in them.
fn settings(home: &Path, works_while_talking: bool) -> Result<Config, ConfigError> {
    let home = home.to_string_lossy();
    // Nobody holds the talk keys, so nothing has to hear those.
    let vars = [("HOME", &*home), ("DARDO_STT", "off")];
    let vars = vars.into_iter().chain(works_while_talking.then_some(TURNS_IT_ON));
    let config = Config::load(Sources {
        env: vars.map(|(name, value)| (name.to_owned(), value.to_owned())).collect(),
        ..Sources::default()
    })?;
    // A variable for a setting that does not exist is skipped, and then all would be as with the switch off.
    match works_while_talking && !config.named.contains(SWITCH) {
        true => Err(ConfigError::new(format!("this brain is from before {SWITCH}"))),
        false => Ok(config),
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

    fn claude(&self, _: &Config, model: &str, system: Box<dyn Fn() -> String>) -> Box<dyn Conversation> {
        self.claude.talks(model, system)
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
        Player::new(false).await.play(&order).await;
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

    #[test]
    fn the_settings_are_the_same_on_every_computer() {
        let home = tempfile::tempdir().unwrap();
        let config = settings(home.path(), false).unwrap();
        assert_eq!(config.named.iter().collect::<Vec<_>>(), ["stt"]);
        assert!(config.live_provider.starts_with("claude-code:") && config.notes.is_empty());
        assert!(config.data_dir.starts_with(home.path()));
        assert_eq!(config.env.iter().count(), 2);
    }

    /// Whichever brain it is, nobody plays with the switch off and thinks that it is on.
    #[test]
    fn the_switch_is_on_or_it_is_not_there() {
        let home = tempfile::tempdir().unwrap();
        match settings(home.path(), true) {
            Ok(config) => assert!(config.named.contains(SWITCH)),
            Err(why) => assert_eq!(why.to_string(), "this brain is from before works_while_talking"),
        }
    }
}
