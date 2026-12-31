//! A session that is open, and what goes on for as long as it is.

use std::rc::Rc;
use std::time::Duration;

use dardo_eyes::{Seen, Sight};
use dardo_hands::Takeover;
use dardo_kernel::Job;
use dardo_kernel::connection::Connection;
use dardo_kernel::job::unless;
use dardo_protocol::Mode;
use dardo_system::{Desk, Display, Point, Window};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::time::{Instant, sleep, timeout};

use crate::ports::{Brain, Guard, Mac};
use crate::session::{Devices, Plan, Session, Shows, Told};
use crate::settings::Settings;
use crate::shortcut::Shortcut;
use crate::wait::next_of;

/// Before it looks once more at what it could not see.
const AGAIN: Duration = Duration::from_secs(1);
/// So long the first picture of an app may take. The brain waits a little longer.
const LOOKS_WITHIN: Duration = Duration::from_secs(5);
/// So long after its first picture an app has been looked through for what has to be black: the first one leaves before
/// anybody has.
const LOOKED_THROUGH: Duration = Duration::from_millis(700);

pub struct Open {
    pub plan: Plan,
    pub session: Rc<Session>,
    told: UnboundedReceiver<Told>,
    takeovers: UnboundedReceiver<Takeover>,
    guard: Option<Rc<dyn Guard>>,
    mac: Rc<dyn Mac>,
    sight: Sight,
    /// The display that Dardo went to by itself, and where the pointer was then.
    went: Option<(u32, Point)>,
    seen: UnboundedSender<Seen>,
    eyes: Job<()>,
    brain: Job<Result<(), String>>,
    _work: Job<()>,
}

pub enum News {
    Told(Told),
    /// The user touched the mouse or the keyboard.
    Takeover(Takeover),
}

impl Open {
    /// `None`: nobody would hear the user take over, while the agent uses their
    /// mouse.
    pub fn new(plan: Plan, brain: &dyn Brain, mac: Rc<dyn Mac>, settings: &Settings) -> Option<Open> {
        let (guard, takeovers) = match mac.guard() {
            Some((guard, takeovers)) => (Some(guard), takeovers),
            None if plan.mode == Mode::Drive => return None,
            None => (None, unbounded_channel().1),
        };
        let (app, other) = Connection::pair();
        let devices = Devices {
            desk: mac.desk(),
            hands: mac.hands(),
            heed: match guard.clone() {
                Some(guard) => Box::new(move |stops| guard.heed(stops)),
                None => Box::new(|_| {}),
            },
            looks: Box::new({
                let mac = mac.clone();
                move |app| Box::pin(look_at(mac.clone(), app))
            }),
            at_work: Box::new({
                let mac = mac.clone();
                move |of| mac.at_work(of)
            }),
        };
        let (session, told) = Session::open(plan.clone(), app.told, devices);
        let session = Rc::new(session);
        let (seen, sees) = unbounded_channel();
        let sight = sight(&plan, &*mac.desk());
        let open = Open {
            told,
            takeovers,
            guard,
            eyes: Job::spawn(watch(mac.clone(), sight.clone(), seen.clone())),
            brain: Job::spawn(brain.attend(other)),
            _work: Job::spawn({
                let session = session.clone();
                async move { session.work(app.heard, sees).await }
            }),
            plan,
            session,
            mac,
            sight,
            went: None,
            seen,
        };
        open.heed(settings);
        Some(open)
    }

    /// Whether anybody hears the user take over.
    pub fn is_guarded(&self) -> bool {
        self.guard.is_some()
    }

    /// Goes on as the user wants it now, with all that is under way. Whether it can.
    pub fn follow(&mut self, plan: &Plan) -> bool {
        if *plan == self.plan {
            return true;
        }
        // Else nobody would hear the user take over.
        let is_heard = self.is_guarded() || plan.mode != Mode::Drive;
        let can = self.plan.can_become(plan) && is_heard;
        if can {
            self.session.change(plan);
            self.plan = plan.clone();
        }
        can
    }

    /// How much of touching the mouse stops the agent, which keys do not, and
    /// which keys to talk macOS does not tell the windows of.
    pub fn heed(&self, settings: &Settings) {
        if let Some(guard) = &self.guard {
            guard.tolerate(settings.tolerance);
            guard.talk_with(settings.talk.as_ref().and_then(Shortcut::alone));
            let ours = [&settings.talk, &settings.open].into_iter().flatten();
            guard.leave(ours.filter_map(Shortcut::stroke).collect());
        }
    }

    /// The user wants something, and means the display they are at: that of their pointer, or
    /// the one where Dardo went, as long as they have left the pointer alone since.
    pub fn look(&mut self) {
        self.session.they_ask();
        // What works there goes on, and so do the pictures of it.
        if !self.session.looks_behind() {
            self.goes_back();
        }
    }

    /// The pictures are of the display again.
    pub fn goes_back(&mut self) {
        let desk = self.mac.desk();
        let is_there = |display: u32| desk.displays().iter().any(|one| one.id == display);
        let stays = |(display, pointer): &(u32, Point)| *pointer == desk.pointer() && is_there(*display);
        self.went = self.went.filter(stays);
        let sight = match self.went {
            Some((display, _)) => Sight::Screen(Some(display)),
            None => sight(&self.plan, &*desk),
        };
        let shows = match sight {
            Sight::Screen(Some(display)) => Shows::Display(display),
            _ => Shows::Any,
        };
        self.turns(sight, shows);
    }

    /// Dardo has brought something to the front on that display.
    pub fn goes_to(&mut self, display: u32) {
        self.went = Some((display, self.mac.desk().pointer()));
        self.turns(Sight::Screen(Some(display)), Shows::Display(display));
    }

    /// It works in this process, behind the user's windows.
    pub fn goes_into(&mut self, app: i32) {
        self.turns(Sight::App(app.to_string()), Shows::Behind(app, None));
    }

    fn turns(&mut self, sight: Sight, shows: Shows) {
        if sight != self.sight || self.eyes.is_finished() {
            self.session.is_shown(shows);
            self.eyes = Job::spawn(watch(self.mac.clone(), sight.clone(), self.seen.clone()));
            self.sight = sight;
        }
    }

    /// The display that the pictures are of. `None`: it is asleep or gone, or they
    /// are of an app.
    pub fn display(&self) -> Option<Display> {
        let Sight::Screen(id) = self.sight else { return None };
        let displays = self.mac.desk().displays();
        displays
            .into_iter()
            .find(|display| id.is_none_or(|id| id == display.id))
    }

    /// Whether there is anything that a picture could show: of an app it is one of
    /// its windows.
    pub fn has_a_view(&self) -> bool {
        match &self.sight {
            Sight::App(name) => shows_a_window(&*self.mac.desk(), name),
            Sight::Screen(_) => self.display().is_some(),
        }
    }

    pub async fn next(&mut self) -> News {
        match unless(next_of(self.takeovers.recv()), self.told.recv()).await {
            Err(takeover) => News::Takeover(takeover),
            Ok(told) => News::Told(told.unwrap_or(Told::Ended)),
        }
    }

    /// Nothing of it goes on. Why, if it was the brain that ended it.
    pub async fn close(self) -> Option<String> {
        self.session.close().await;
        if self.brain.is_finished() {
            return self.brain.await.err();
        }
        None
    }
}

fn sight(plan: &Plan, desk: &dyn Desk) -> Sight {
    match &plan.only_app {
        Some(app) => Sight::App(app.clone()),
        None => Sight::Screen(desk.display_at(desk.pointer()).map(|display| display.id)),
    }
}

fn shows_a_window(desk: &dyn Desk, app: &str) -> bool {
    let named = || desk.app(app).map(|app| app.pid);
    let app = app.parse().ok().or_else(named);
    let is_its = |window: &Window| window.is_ordinary() && Some(window.pid) == app;
    !desk.displays().is_empty() && desk.windows().iter().any(is_its)
}

/// One picture of that app alone, also behind the windows of others. `None`: it shows no window, or something in it
/// cannot be hidden.
async fn look_at(mac: Rc<dyn Mac>, app: String) -> Option<Vec<u8>> {
    shows_a_window(&*mac.desk(), &app).then_some(())?;
    let (_running, mut sees) = mac.watch(Sight::App(app));
    let looked_through = async {
        let mut first = None;
        loop {
            match sees.recv().await? {
                Seen::Bound(..) => {}
                // While nothing changes there is one each second.
                Seen::Shot(shot) => {
                    let first: &mut Instant = first.get_or_insert_with(Instant::now);
                    if first.elapsed() >= LOOKED_THROUGH {
                        return Some(shot.jpeg);
                    }
                }
                Seen::Held(_) | Seen::Lost { .. } => return None,
            }
        }
    };
    timeout(LOOKS_WITHIN, looked_through).await.ok()?
}

/// Looks for as long as it is of any use.
async fn watch(mac: Rc<dyn Mac>, sight: Sight, seen: UnboundedSender<Seen>) {
    loop {
        let (_running, mut sees) = mac.watch(sight.clone());
        let mut again = false;
        while let Some(news) = sees.recv().await {
            again = matches!(news, Seen::Lost { again: true, .. });
            if seen.send(news).is_err() {
                return;
            }
        }
        if !again {
            return;
        }
        sleep(AGAIN).await;
    }
}

#[cfg(test)]
mod tests {
    use dardo_eyes::{Hold, Lost, Shot};
    use dardo_protocol::NackScope;
    use dardo_protocol::brain::{ClientEvent, Incoming};
    use dardo_system::{Mapping, Point, Rect};
    use futures_util::future::join;

    use super::*;
    use crate::show::now;
    use crate::testing::{FakeBrain, FakeMac, LEFT, RIGHT, settle, soon};

    fn plan(mode: Mode) -> Plan {
        let settings = Settings {
            mode,
            drive: true,
            ..Settings::default()
        };
        Plan::of(&settings, false)
    }

    fn open(plan: Plan, mac: &Rc<FakeMac>) -> (Open, Rc<FakeBrain>) {
        let brain = Rc::new(FakeBrain::default());
        (
            Open::new(plan, &*brain, mac.clone(), &Settings::default()).unwrap(),
            brain,
        )
    }

    /// One of the windows of that app, wherever they are.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn an_app_shows_itself_behind_others_unless_something_is_hidden() {
        let mac = Rc::new(FakeMac::with_two_displays());
        let area = Rect::new(0.0, 0.0, 400.0, 200.0);
        let looks = |mac: &Rc<FakeMac>| look_at(mac.clone(), "Chat".into());
        assert_eq!(looks(&mac).await, None);
        mac.desk.open_app(11, "Chat", "org.example.chat");
        assert_eq!(looks(&mac).await, None, "it has no window");
        mac.desk.open_window(1, 11, area);
        assert_eq!(mac.looked(), 0);
        let mapping = Mapping {
            width: 200,
            height: 100,
            display: LEFT,
            area,
        };
        let shot = |jpeg: &[u8]| {
            Seen::Shot(Shot {
                jpeg: jpeg.into(),
                mapping,
                windows: None,
                changed: None,
                captured: now(),
            })
        };
        // A card or a password is black once somebody has looked through the app.
        for (all, picture) in [
            (
                vec![shot(b"bare"), shot(b"bare"), shot(b"black")],
                Some(b"black".to_vec()),
            ),
            (vec![shot(b"bare"), Seen::Held(Hold::NoBounds)], None),
            (vec![Seen::Held(Hold::NoBounds)], None),
            (vec![lost(false)], None),
        ] {
            let sees = async {
                settle().await;
                assert_eq!(mac.looks_at(), Some(Sight::App("Chat".into())));
                for seen in all {
                    mac.see(seen);
                    sleep(LOOKED_THROUGH / 2).await;
                }
            };
            let (told, ()) = join(looks(&mac), sees).await;
            assert_eq!(told, picture);
            assert_eq!(mac.looks_at(), None, "nobody looks any longer");
        }
        let before = Instant::now();
        assert_eq!(looks(&mac).await, None);
        assert_eq!(before.elapsed(), LOOKS_WITHIN);
    }

    fn lost(again: bool) -> Seen {
        Seen::Lost {
            why: Lost::Failed,
            again,
        }
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn it_looks_at_the_display_of_the_pointer_when_the_user_wants_something() {
        let mac = Rc::new(FakeMac::with_two_displays());
        let (mut open, _brain) = open(plan(Mode::Background), &mac);
        settle().await;
        assert_eq!(mac.looks_at(), Some(Sight::Screen(Some(LEFT))));
        mac.desk.point(Point::new(600.0, 10.0));
        settle().await;
        assert_eq!(mac.looks_at(), Some(Sight::Screen(Some(LEFT))), "not before they do");
        open.look();
        settle().await;
        assert_eq!(mac.looks_at(), Some(Sight::Screen(Some(RIGHT))));
        open.look();
        settle().await;
        assert_eq!(mac.looked(), 2, "the same one goes on");
        open.close().await;
        settle().await;
        assert_eq!(mac.looks_at(), None);
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn it_stays_where_it_went_until_they_move_the_pointer() {
        let mac = Rc::new(FakeMac::with_two_displays());
        let (mut open, _brain) = open(plan(Mode::Drive), &mac);
        settle().await;
        assert_eq!(mac.looks_at(), Some(Sight::Screen(Some(LEFT))));
        open.goes_to(RIGHT);
        settle().await;
        assert_eq!(mac.looks_at(), Some(Sight::Screen(Some(RIGHT))));
        open.look();
        settle().await;
        assert_eq!(
            mac.looks_at(),
            Some(Sight::Screen(Some(RIGHT))),
            "they left the pointer where it was"
        );
        assert_eq!(mac.looked(), 2, "the same one goes on");
        mac.desk.point(Point::new(10.0, 30.0));
        open.look();
        settle().await;
        assert_eq!(mac.looks_at(), Some(Sight::Screen(Some(LEFT))));

        open.goes_to(RIGHT);
        settle().await;
        let left = mac
            .desk
            .displays()
            .into_iter()
            .find(|display| display.id == LEFT)
            .unwrap();
        mac.desk.have_displays(&[left]);
        open.look();
        settle().await;
        assert_eq!(
            mac.looks_at(),
            Some(Sight::Screen(Some(LEFT))),
            "nobody has the other one any more"
        );
    }

    /// They talk on while it works in an app that their windows cover.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn it_stays_with_the_app_behind_them_until_it_is_through_there() {
        const CHAT: i32 = 11;
        let mac = Rc::new(FakeMac::with_two_displays());
        let (mut open, _brain) = open(plan(Mode::Background), &mac);
        settle().await;
        let chat = Some(Sight::App(CHAT.to_string()));
        open.goes_into(CHAT);
        settle().await;
        assert_eq!(
            (mac.looks_at(), open.has_a_view()),
            (chat.clone(), false),
            "it has no window yet"
        );
        mac.desk.open_app(CHAT, "Chat", "org.example.chat");
        mac.desk.open_window(1, CHAT, Rect::new(0.0, 0.0, 400.0, 200.0));
        assert!(open.has_a_view());
        mac.desk.point(Point::new(600.0, 10.0));
        open.look();
        settle().await;
        assert_eq!((mac.looks_at(), mac.looked()), (chat, 2));
        open.goes_back();
        settle().await;
        assert_eq!(
            mac.looks_at(),
            Some(Sight::Screen(Some(RIGHT))),
            "where they are by now"
        );
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn it_looks_again_when_that_can_help() {
        let mac = Rc::new(FakeMac::with_two_displays());
        let (mut open, _brain) = open(plan(Mode::Background), &mac);
        settle().await;
        mac.see(lost(true));
        sleep(AGAIN - Duration::from_millis(1)).await;
        assert_eq!((mac.looks_at(), mac.looked()), (None, 1));
        sleep(Duration::from_millis(2)).await;
        assert_eq!(mac.looked(), 2);
        mac.see(lost(false));
        sleep(AGAIN * 9).await;
        assert_eq!((mac.looks_at(), mac.looked()), (None, 2));
        open.look();
        settle().await;
        assert_eq!(mac.looked(), 3, "the user may have changed something");
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn nobody_uses_the_mouse_when_nobody_would_hear_the_user() {
        let mac = Rc::new(FakeMac::with_two_displays());
        mac.deaf.set(true);
        let brain = FakeBrain::default();
        let drive = Open::new(plan(Mode::Drive), &brain, mac.clone(), &Settings::default());
        assert!(drive.is_none());
        assert!(Open::new(plan(Mode::Background), &brain, mac, &Settings::default()).is_some());
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn it_goes_on_with_what_can_change_and_all_else_takes_another_session() {
        let mac = Rc::new(FakeMac::with_two_displays());
        let drive = plan(Mode::Drive);
        let (mut open, brain) = open(drive.clone(), &mac);
        let asks = Plan {
            ask_first: true,
            ..plan(Mode::Background)
        };
        for plan in [&asks, &asks, &drive] {
            assert!(open.follow(plan) && open.plan == *plan);
        }
        let changes = brain.heard().into_iter().filter_map(|event| match event {
            ClientEvent::SessionUpdate(changed) => Some((changed.mode, changed.confirmations)),
            _ => None,
        });
        let expected = [
            (None, Some(true)),
            (Some(Mode::Background), None),
            (None, Some(false)),
            (Some(Mode::Drive), None),
        ];
        assert_eq!(changes.collect::<Vec<_>>(), expected);
        let one_app = Plan {
            only_app: Some("Notes".into()),
            ..drive.clone()
        };
        for other in [one_app, drive.clone().rehearsed()] {
            assert!(!open.follow(&other) && open.plan == drive, "{other:?}");
        }
    }

    /// They let it use their mouse for the first time while it works. The brain hears so before it is to work with it.
    #[tokio::test(flavor = "local", start_paused = true)]
    async fn it_goes_on_with_their_mouse_once_it_may() {
        let mac = Rc::new(FakeMac::with_two_displays());
        let behind = Plan {
            drive: false,
            ..plan(Mode::Background)
        };
        let (mut open, brain) = open(behind.clone(), &mac);
        let drive = plan(Mode::Drive);
        assert!(open.follow(&drive) && open.plan == drive);
        let told = brain
            .texts()
            .into_iter()
            .filter_map(|text| match Incoming::parse(&text).unwrap().event {
                ClientEvent::ClientState(state) => Some((state.drive_consent, None)),
                ClientEvent::SessionUpdate(changed) => changed.mode.map(|mode| (None, Some(mode))),
                _ => None,
            });
        assert_eq!(
            told.collect::<Vec<_>>(),
            [(Some(true), None), (None, Some(Mode::Drive))]
        );
        assert!(
            !open.follow(&behind),
            "not without a new session when they take it away"
        );
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn it_does_not_take_the_mouse_when_nobody_would_hear_the_user() {
        let mac = Rc::new(FakeMac::with_two_displays());
        mac.deaf.set(true);
        let (mut open, _brain) = open(plan(Mode::Background), &mac);
        assert!(!open.follow(&plan(Mode::Drive)));
        assert_eq!(open.plan.mode, Mode::Background);
    }

    #[tokio::test(flavor = "local", start_paused = true)]
    async fn the_brain_hears_the_session_and_the_app_hears_the_user() {
        let mac = Rc::new(FakeMac::with_two_displays());
        let (mut open, brain) = open(plan(Mode::Drive), &mac);
        open.session.stop(NackScope::UserInput);
        settle().await;
        let heard = brain.heard();
        assert!(matches!(
            heard[..],
            [ClientEvent::SessionCreate(_), ClientEvent::InputNack(_)]
        ));
        mac.touch(Takeover::Escape);
        assert!(matches!(soon(open.next()).await, News::Takeover(Takeover::Escape)));
        brain.refuse("not today");
        assert!(matches!(soon(open.next()).await, News::Told(Told::Ended)));
        assert_eq!(open.close().await.as_deref(), Some("not today"));
    }
}
