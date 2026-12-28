//! What went wrong goes to who makes the app.

use super::App;
use super::did::Did;
use crate::report::{Evidence, sizes};
use crate::show::now;

impl App {
    /// What failed, for a report that everybody can read: nothing that they have told Dardo until now gets into it.
    pub(super) fn evidence(&mut self) -> &mut Evidence {
        self.evidence.told = self.all_they_told_it();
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
        let to_do = self.view.settings.to_do.iter().cloned();
        let sentences = self.memory.told().into_iter().chain(book.sentences);
        sentences.chain(of_cards).chain(to_do).collect()
    }

    /// They read all of it on a page of GitHub, and send it there themselves.
    pub(super) fn report(&mut self) {
        self.did(Did::Reported);
        let says = &self.tongue.texts().meanwhile;
        let orders = self.orders.all();
        let Some(report) = self.evidence().report(orders.iter()) else {
            return self.show.stage.say(says.nothing_failed, now());
        };
        let mac = &self.ports.mac;
        mac.browse(&report.page(self.view.version, &mac.macos(), &self.seen_of_the_screen()));
        // The card has said what is on that page.
        self.show.stage.user_begins();
        self.show.stage.say(says.read_the_report, now());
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
