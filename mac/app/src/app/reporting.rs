//! What went wrong goes to who makes the app.

use dardo_lines::Fault;
use dardo_text::text::capital;

use super::App;
use super::did::Did;
use crate::report::{Evidence, Setup, sizes};
use crate::settings::Settings;
use crate::show::now;

impl App {
    /// What failed, for a report that everybody can read: nothing that they have told Dardo until now gets into it.
    pub(super) fn evidence(&mut self) -> &mut Evidence {
        self.evidence.told = self.all_they_told_it();
        self.evidence.apps = self.mind.apps.list();
        &mut self.evidence
    }

    fn all_they_told_it(&self) -> Vec<String> {
        let book = self.knows.as_ref().map(|knows| knows.book().clone());
        let book = book.unwrap_or_default();
        let of_cards = book.cards.into_iter().flat_map(|card| {
            let text: Vec<String> = card.text.lines().map(String::from).collect();
            // That an app has a name is no secret.
            let opens = card.opens.filter(|what| what.contains('/'));
            [card.name].into_iter().chain(card.also).chain(opens).chain(text)
        });
        let Settings { to_do, words, .. } = &*self.view.settings;
        // As they are signed in to their Mac.
        let name = self
            .ports
            .env
            .get("USER")
            .into_iter()
            .flat_map(|name| [name.into(), capital(name)]);
        let sentences = self.memory.told().into_iter().chain(book.sentences);
        let settings = to_do.iter().chain(words).cloned();
        sentences.chain(of_cards).chain(settings).chain(name).collect()
    }

    /// They read all of it on a page of GitHub, and send it there themselves. `fault`: as a model tells it, or nothing
    /// when they have only pressed the button.
    pub(super) fn report(&mut self, fault: &Fault) {
        self.did(Did::Reported);
        let says = &self.tongue.texts().meanwhile;
        let orders = self.orders.all();
        let now_they_say = self.orders.goes_on().map(|order| order.said);
        let evidence = self.evidence();
        evidence.says = now_they_say;
        let Some(report) = evidence.report(&orders, fault) else {
            return self.show.stage.say(says.nothing_failed, now());
        };
        self.ports.mac.browse(&report.page(&self.setup().lines()));
        // The card has said what is on that page.
        self.show.stage.user_begins();
        self.show.stage.say(says.read_the_report, now());
    }

    fn setup(&self) -> Setup<'_> {
        let mac = &self.ports.mac;
        Setup {
            version: self.view.version,
            macos: mac.macos(),
            seen: self.seen_of_the_screen(),
            speaks: self.tongue.speaks(),
            mac_in: mac.languages().into_iter().next(),
            config: self.thinker.as_ref().map(|thinker| &*thinker.config),
            settings: &self.view.settings,
            is_live: self.live.is_on(),
        }
    }

    /// The screen that they are at, as long as nothing was seen of any.
    fn seen_of_the_screen(&self) -> String {
        let picture = self.open.as_ref().and_then(|open| open.session.last_picture());
        let picture = picture.or(self.pictured);
        let desk = self.ports.mac.desk();
        let screens = desk.displays();
        let screen = match picture {
            Some(picture) => screens.iter().copied().find(|display| display.id == picture.display),
            None => desk.display_at(desk.pointer()),
        };
        sizes(screen, screens.len(), picture)
    }
}
