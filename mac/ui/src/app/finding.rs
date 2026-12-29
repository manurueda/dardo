//! What a page shows that somebody has to find out first.

use dardo_app::Wish;
use dardo_system::spawn_on_main;

use super::App;
use crate::host::Soon;
use crate::own::Own;
use crate::shown::Need;

impl App {
    /// Finds out what a page needs that the user did not see before.
    pub(super) fn look(&self) {
        let now = self.shown();
        let before = self.seen.replace(now.clone());
        if now == before {
            return;
        }
        // The next keys are for what they see now, and what it asked them
        // before is no question any more.
        self.own.borrow_mut().turn_away();
        let new = now.iter().filter(|shown| !before.contains(shown));
        new.flat_map(|shown| shown.needs())
            .for_each(|need| self.find_out(*need));
        // macOS tells nobody when the user allows something.
        let asks = |app: &App| app.wish(Wish::SeePermissions);
        let asks = self.sees_permissions().then(|| self.each(1.0, asks));
        if let Some(over) = self.each_second.replace(asks) {
            over.invalidate();
        }
    }

    fn find_out(&self, need: Need) {
        let mut own = self.own.borrow_mut();
        match need {
            Need::Permissions => own.wish(Wish::SeePermissions),
            Need::Keyboard => own.keyboard.dictates = self.host.dictates(),
            Need::Microphones => own.microphones = self.host.microphones(),
            Need::Voices => self.later(self.host.voices(), |own, voices| own.voices = Some(voices)),
            Need::Login => self.later(self.host.login(), |own, login| own.login = login),
            Need::Version => own.wish(Wish::SeeVersion),
            Need::Account => own.wish(Wish::SeeAccount),
            Need::Offers => own.wish(Wish::SeeOffers),
        }
    }

    pub(super) fn later<T: 'static>(&self, coming: Soon<T>, tell: fn(&mut Own, T)) {
        let me = self.me.clone();
        spawn_on_main(self.mtm, async move {
            if let (Ok(found), Some(app)) = (coming.await, me.upgrade()) {
                app.act(Box::new(move |own| tell(own, found)));
            }
        });
    }

    fn sees_permissions(&self) -> bool {
        self.sees(Need::Permissions)
    }

    fn sees(&self, need: Need) -> bool {
        self.shown().iter().any(|shown| shown.needs().contains(&need))
    }

    /// The user may come from the settings of macOS, or from where they got what somebody lacks who could think.
    pub fn came_to_the_front(&self) {
        if self.sees_permissions() {
            self.wish(Wish::SeePermissions);
        }
        if self.sees(Need::Offers) {
            self.wish(Wish::SeeOffers);
        }
        if self.sees(Need::Voices) {
            self.find_out(Need::Voices);
        }
    }
}
