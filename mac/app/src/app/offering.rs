//! The brain would keep something that they said in passing. They are asked that in one line, which goes by itself: a few
//! times a day, and not about what they did not want.

use dardo_data::today;
use dardo_knows::Offered;
use dardo_protocol::brain::{KnowHow, KnowOffer, KnowOver};

use super::{App, knows_file};

/// The line that asks, there or on its way.
pub(super) struct Line {
    offer: KnowOffer,
    is_seen: bool,
}

impl App {
    /// It comes once nothing else is beside the companion.
    pub(super) fn offers(&mut self, offer: KnowOffer) {
        let is_there = self.view.settings.memory && !self.ports.mac.is_locked();
        if !is_there || !self.offered().may_ask(&offer.name, today()) {
            self.tell_offer(offer.offer_id, KnowHow::Gone);
            return;
        }
        let keep = self.tongue.texts().knows.keep;
        self.show.stage.offer(&offer.question, keep);
        self.offer = Some(Line { offer, is_seen: false });
    }

    /// The brain wants no answer any more, or has it.
    pub(super) fn offer_is_over(&mut self, over: &KnowOver) {
        if let Some(line) = self.offer.take_if(|line| line.offer.offer_id == over.offer_id) {
            self.show.stage.leave_offer();
            if !over.again {
                self.refuses(&line);
            }
        }
    }

    pub(super) fn offer_becomes(&mut self, how: KnowHow) {
        let Some(mut line) = self.offer.take() else { return };
        self.ports.diary.write(match how {
            KnowHow::Shown => "Asks whether to keep something",
            KnowHow::Yes => "They want it kept",
            KnowHow::Gone => "They do not want it kept",
        });
        self.tell_offer(line.offer.offer_id.clone(), how);
        match how {
            KnowHow::Shown => {
                line.is_seen = true;
                self.offer = Some(line);
                // Nobody has to hear that they may be asked too often.
                let _ = self.offered().asks(today());
            }
            KnowHow::Yes => {}
            KnowHow::Gone => self.refuses(&line),
        }
    }

    /// They press Esc.
    pub(super) fn leaves_offer(&mut self) {
        self.show.stage.leave_offer();
        self.offer_becomes(KnowHow::Gone);
    }

    /// Whoever was not there to see it has turned nothing down.
    fn refuses(&self, line: &Line) {
        if line.is_seen && !self.ports.mac.is_locked() {
            let _ = self.offered().refuses(&line.offer.name, today());
        }
    }

    fn offered(&self) -> Offered {
        Offered::beside(&knows_file(&self.ports.places))
    }

    fn tell_offer(&self, offer_id: String, how: KnowHow) {
        if let Some(open) = &self.open {
            open.session.offer_became(offer_id, how);
        }
    }
}
