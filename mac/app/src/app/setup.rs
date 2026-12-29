//! What the user changes: the settings, and what is kept of them.

use std::sync::Arc;

use dardo_data::{Notes, Record, today};
use dardo_kernel::config::Book;
use dardo_kernel::job::off_thread;
use dardo_kernel::private::{self, reason};
use dardo_kernel::redact::is_never_kept;
use dardo_knows::Knows;
use futures_util::stream::once;

use super::did::Did;
use super::{App, Errand, choices, knows_file, memory_file, settings_file, tasks_file, then};
use crate::memory::Memory;
use crate::notice::Notice;
use crate::orders::Orders;
use crate::settings::Settings;

impl App {
    pub(super) fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        let before = self.view.settings.clone();
        let settings = Arc::make_mut(&mut self.view.settings);
        change(settings);
        settings.tidy();
        if self.view.settings == before {
            return;
        }
        if self.view.settings.shown_in != before.shown_in {
            self.follow_language();
            // They are answered in it, too, until they speak another one.
            if let Some(thinker) = &self.thinker {
                self.tongue = self.knows_tongue(&thinker.config);
            }
        }
        self.saved(
            self.shown().notices.settings_not_saved,
            self.view.settings.save(&settings_file(&self.ports.places)),
        );
        self.show_as_chosen();
        let settings = self.view.settings.clone();
        if let Some(open) = &self.open {
            open.heed(&settings);
        }
        if settings.only_app != before.only_app {
            self.forget_what_is_open();
        }
        if settings.memory != before.memory {
            // They may have turned cards off while they wanted no memory.
            self.take_back_what_it_knows();
            self.tell_memory();
        }
        if settings.record != before.record {
            // With the record goes what came from it.
            if !settings.record {
                self.forget_orders();
            }
            self.tell_record();
        }
        if settings.programs_ask != before.programs_ask {
            self.let_programs_ask();
        }
        if settings.speaks != before.speaks {
            self.end_live();
        }
        if settings.holds_to_talk != before.holds_to_talk {
            // What Esc had muted is no more to be undone.
            self.switched_by_esc = None;
            self.greets = settings.live;
            if settings.holds_to_talk {
                self.say_how_to_talk();
            }
        }
        if settings.microphone != before.microphone {
            self.microphone.take_if(|microphone| microphone.is_live());
        }
    }

    pub(super) fn show_as_chosen(&mut self) {
        self.show.stage.choose(choices(&self.view));
        self.show.stage.mute(!self.view.settings.live);
        self.show.stage.hold_to_talk(self.view.settings.holds_to_talk);
    }

    /// Which of them work now.
    pub(super) fn look_at_models(&mut self) {
        self.view.speech = self.ports.brains.speech_models();
        let Some(thinker) = &self.thinker else { return };
        let providers = self.ports.brains.providers(thinker.config.clone());
        let news = async move {
            let providers = providers.await;
            then(move |app| app.knows_models(providers))
        };
        self.errands.start(Errand::Providers, once(news));
    }

    /// Without its notes where they cannot be read, as a task goes on.
    pub(super) fn look_at_what_it_knows(&mut self) {
        let notes = self.notes().and_then(|notes| notes.all().ok());
        let has_notes = notes.is_some_and(|notes| !notes.is_empty());
        let has_a_file = match &self.knows {
            Some(knows) => *knows.book() != Book::default(),
            None => knows_file(&self.ports.places).exists(),
        };
        self.view.knows_them = has_notes || has_a_file || !self.memory.is_empty();
    }

    /// What they wrote there by hand counts from now on. For whoever keeps no cards, or wants no memory, it is neither read
    /// nor written.
    pub(super) fn look_in_their_file(&mut self) {
        let has_cards = self.thinker.as_ref().is_some_and(|thinker| thinker.config.cards);
        if !has_cards || !self.view.settings.memory {
            self.knows = None;
            return;
        }
        let texts = self.shown();
        let is_new = self.knows.is_none();
        let path = knows_file(&self.ports.places);
        let knows = self.knows.get_or_insert_with(|| Knows::new(path));
        let mut done = knows.look();
        // What they told it until now goes in there, and only then away from where it was.
        let before = self.memory.kept();
        if is_new && !before.is_empty() {
            let moved = knows.take_in(before, today(), texts);
            if moved.is_ok() {
                self.memory.hand_over();
                self.write_memory();
            }
            done = done.and(moved);
        }
        self.saved(texts.notices.memory_not_saved, done);
        if is_new {
            self.look_at_what_it_knows();
        }
    }

    /// They told Dardo to forget all of it, and not only what a brain knows: also what an older app noted by itself, and
    /// the cards that wait in their file while they want none.
    pub(super) fn follow_a_clean_slate(&mut self) {
        if !self.mind.was_cleared() {
            return;
        }
        let gone = match &mut self.knows {
            Some(knows) => knows.clear(),
            None => Knows::delete(&knows_file(&self.ports.places)),
        };
        self.saved(self.shown().notices.memory_not_saved, gone);
        self.memory.keep(vec![]);
        self.save_memory();
    }

    /// Whoever keeps cards no longer has the sentences where they always were. The cards wait in their file, and so does
    /// what a brain with cards is not given: a secret, or the number of an identity document.
    pub(super) fn take_back_what_it_knows(&mut self) {
        let wants_none = self.thinker.as_ref().is_some_and(|thinker| !thinker.config.cards);
        let path = knows_file(&self.ports.places);
        if !wants_none || !self.view.settings.memory || !path.exists() {
            return;
        }
        let mut knows = Knows::new(path);
        let mut done = knows.look();
        let mut theirs = knows.book().sentences.clone();
        theirs.retain(|one| !is_never_kept(one));
        if !theirs.is_empty() {
            let mut all = self.memory.kept();
            all.extend(theirs.iter().filter(|one| !self.memory.kept().contains(one)).cloned());
            self.memory.keep(all);
            let kept = self.memory.save(&memory_file(&self.ports.places));
            done = kept.and_then(|()| knows.give_back(theirs, today(), self.shown()));
        }
        self.saved(self.shown().notices.memory_not_saved, done);
    }

    /// `None`: nobody knows yet where they are.
    fn notes(&self) -> Option<Notes> {
        let thinker = self.thinker.as_ref()?;
        Some(Notes::in_folder(&thinker.config.data_dir))
    }

    /// What they asked for before the app began, when they want a record of it.
    /// It may be long. Without them where it cannot be read.
    pub(super) fn read_orders(&mut self) {
        let Some(thinker) = self.thinker.as_ref().filter(|_| self.view.settings.record) else {
            return;
        };
        let folder = thinker.config.data_dir.clone();
        let kept = async move {
            let kept = off_thread(move || Orders::of(&Record::in_folder(&folder))).await;
            then(move |app| {
                app.orders.join(kept.unwrap_or_default());
                app.hears_of_before();
            })
        };
        self.errands.start(Errand::Orders, once(kept));
    }

    /// They go on in the language that they asked for most of the last ones in.
    fn hears_of_before(&mut self) {
        let orders = self.orders.all();
        let theirs = orders.iter().filter(|order| order.who.is_none());
        let said: Vec<&str> = theirs.take(20).map(|order| &*order.said).collect();
        self.tongue.hears(&said.join(" "));
    }

    /// Those too that are on their way from the record, and what failed.
    fn forget_orders(&mut self) {
        self.errands.cancel(&Errand::Orders);
        self.orders = Orders::default();
        self.evidence.forget();
    }

    /// Also when no session is there that could do it.
    fn delete_record(&self) -> Result<(), String> {
        let Some(thinker) = &self.thinker else { return Ok(()) };
        let deleted = Record::in_folder(&thinker.config.data_dir).delete();
        deleted.map_err(|why| reason(&why))
    }

    pub(super) fn tell_record(&mut self) {
        let on = self.view.settings.record;
        if let Some(open) = &self.open {
            open.session.record(on);
        }
        if !on && let Err(why) = self.delete_record() {
            self.notify(&Notice::failed(self.shown().notices.record_not_deleted, &why));
        }
    }

    /// An older version of the app kept them in a file.
    fn delete_old_tasks(&mut self) -> Result<(), String> {
        let deleted = private::delete(&tasks_file(&self.ports.places));
        self.view.has_old_tasks = deleted.is_err();
        deleted.map_err(|why| reason(&why))
    }

    pub(super) fn forget(&mut self) {
        self.forget_orders();
        self.mind.forget();
        self.memory = Memory::default();
        self.save_memory();
        self.delete_recordings();
        self.knows = None;
        let notices = &self.shown().notices;
        let knows = Knows::delete(&knows_file(&self.ports.places));
        let knows = knows.map_err(|why| notices.memory_not_saved.full(&reason(&why)));
        let notes = self.notes().map_or(Ok(()), |notes| notes.clear());
        let notes = notes.map_err(|why| notices.notes_not_deleted(&why.to_string()));
        let diary = self.ports.diary.delete();
        let diary = diary.map_err(|why| notices.diary_not_deleted(&reason(&why)));
        let record = self
            .delete_record()
            .map_err(|why| notices.record_not_deleted.full(&why));
        let tasks = self.delete_old_tasks().map_err(|why| notices.tasks_not_deleted(&why));
        let sent = self
            .forget_sent()
            .map_err(|why| notices.sent_not_deleted(&reason(&why)));
        if let Err(why) = notes.and(diary).and(record).and(tasks).and(knows).and(sent) {
            self.notify(&Notice::new(notices.not_all_deleted, why));
        }
        self.look_at_what_it_knows();
    }

    pub(super) fn remember(&mut self, task: &str) {
        if self.view.settings.memory {
            self.memory.remember(task);
            self.save_memory();
        }
    }

    /// An order is over, and this is what may be kept of its words.
    pub(super) fn forget_what_it_hides(&mut self, said: &str) {
        if self.memory.is_over(said) {
            self.save_memory();
        }
    }

    /// All that they told the brain to remember. It has that already.
    pub(super) fn keep(&mut self, all: Option<Book>) {
        let Some(all) = all.filter(|_| self.view.settings.memory) else {
            return;
        };
        // They may have had all of it deleted while it learned this.
        if self.knows.is_none() {
            self.look_in_their_file();
        }
        let (given, texts) = (self.mind.given(), self.shown());
        let mut unopened = Knows::new(knows_file(&self.ports.places));
        let knows = match &mut self.knows {
            Some(knows) => knows,
            // A card has no other place, also when their settings broke at that moment, or want none any more.
            None if all.cards != given.cards => &mut unopened,
            None => {
                if self.keep_sentences(all.sentences.clone()) {
                    self.show_what_is_kept(&given, &all);
                }
                return;
            }
        };
        if all == given {
            return;
        }
        let done = knows.learn(&given, &all, today(), texts);
        if self.saved(texts.notices.memory_not_saved, done) {
            self.show_what_is_kept(&given, &all);
        }
        let count = |book: &Book| book.sentences.len() + book.cards.len();
        if count(&all) > count(&given) {
            self.did(Did::ToldItMore);
        }
        self.look_at_what_it_knows();
    }

    /// Returns whether they are in its file.
    fn keep_sentences(&mut self, all: Vec<String>) -> bool {
        if all == self.memory.kept() {
            return true;
        }
        if all.len() > self.memory.kept().len() {
            self.did(Did::ToldItMore);
        }
        let before = self.memory.context();
        self.memory.keep(all);
        let is_there = self.write_memory();
        if self.memory.context() != before {
            self.tell_memory();
        }
        self.look_at_what_it_knows();
        is_there
    }

    fn save_memory(&mut self) {
        self.write_memory();
        self.tell_memory();
    }

    fn write_memory(&mut self) -> bool {
        self.saved(
            self.shown().notices.memory_not_saved,
            self.memory.save(&memory_file(&self.ports.places)),
        )
    }

    pub(super) fn tell_memory(&mut self) {
        self.look_at_what_it_knows();
        let known = match self.view.settings.memory {
            true => self.memory.context(),
            false => String::new(),
        };
        if let Some(open) = &self.open {
            open.session.remember(known);
        }
    }
}
