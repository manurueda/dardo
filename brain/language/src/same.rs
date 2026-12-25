//! For one run: what every text was before is what it is now.

use crate::{Written, before};

fn each(is_the_same: fn(&before::Texts, &crate::Texts)) {
    for (language, code) in [(before::Language::English, "en"), (before::Language::Spanish, "es")] {
        is_the_same(before::texts(Some(language)), Written::of(code).unwrap().texts());
    }
}

#[test]
fn every_text_reads_as_before() {
    each(|old, new| {
        assert_eq!(old.claude.is_missing, new.claude.is_missing);
        assert_eq!(old.claude.is_signed_out, new.claude.is_signed_out);
        assert_eq!(old.claude.was_not_told, new.claude.was_not_told);
        assert_eq!(old.claude.needs_it, new.claude.needs_it);
        assert_eq!(old.claude.comes, new.claude.comes);
        assert_eq!(old.claude.needs_an_account, new.claude.needs_an_account);
        assert_eq!(old.clock.today, new.clock.today);
        assert_eq!(old.clock.yesterday, new.clock.yesterday);
        assert_eq!(old.first_steps.title, new.first_steps.title);
        assert_eq!(old.first_steps.think, new.first_steps.think);
        assert_eq!(old.first_steps.hear, new.first_steps.hear);
        assert_eq!(old.first_steps.act, new.first_steps.act);
        assert_eq!(old.first_steps.see, new.first_steps.see);
        assert_eq!(old.first_steps.what_is_sent, new.first_steps.what_is_sent);
        assert_eq!(old.first_steps.install, new.first_steps.install);
        assert_eq!(old.first_steps.install_claude, new.first_steps.install_claude);
        assert_eq!(old.first_steps.sign_in, new.first_steps.sign_in);
        assert_eq!(old.first_steps.allow, new.first_steps.allow);
        assert_eq!(
            old.first_steps.open_system_settings,
            new.first_steps.open_system_settings
        );
        assert_eq!(old.first_steps.restart, new.first_steps.restart);
        assert_eq!(old.keys.names.control, new.keys.names.control);
        assert_eq!(old.keys.names.option, new.keys.names.option);
        assert_eq!(old.keys.names.shift, new.keys.names.shift);
        assert_eq!(old.keys.names.command, new.keys.names.command);
        assert_eq!(old.keys.names.space, new.keys.names.space);
        assert_eq!(old.keys.names.returns, new.keys.names.returns);
        assert_eq!(old.keys.names.tab, new.keys.names.tab);
        assert_eq!(old.keys.names.esc, new.keys.names.esc);
        assert_eq!(old.keys.names.delete, new.keys.names.delete);
        assert_eq!(old.keys.names.forward_delete, new.keys.names.forward_delete);
        assert_eq!(old.keys.names.home, new.keys.names.home);
        assert_eq!(old.keys.names.end, new.keys.names.end);
        assert_eq!(old.keys.names.page_up, new.keys.names.page_up);
        assert_eq!(old.keys.names.page_down, new.keys.names.page_down);
        assert_eq!(old.keys.names.caps_lock, new.keys.names.caps_lock);
        assert_eq!(old.keys.names.help, new.keys.names.help);
        assert_eq!(old.keys.names.mute, new.keys.names.mute);
        assert_eq!(old.keys.names.volume_up, new.keys.names.volume_up);
        assert_eq!(old.keys.names.volume_down, new.keys.names.volume_down);
        assert_eq!(old.keys.names.brightness_up, new.keys.names.brightness_up);
        assert_eq!(old.keys.names.brightness_down, new.keys.names.brightness_down);
        assert_eq!(old.keys.names.play, new.keys.names.play);
        assert_eq!(old.keys.names.next_track, new.keys.names.next_track);
        assert_eq!(old.keys.names.previous_track, new.keys.names.previous_track);
        assert_eq!(old.keys.control_twice, new.keys.control_twice);
        assert_eq!(old.keys.esc_twice, new.keys.esc_twice);
        assert_eq!(old.keys.mutes, new.keys.mutes);
        assert_eq!(old.keys.others, new.keys.others);
        assert_eq!(old.keys.cancel, new.keys.cancel);
        assert_eq!(old.keys.how_with_control, new.keys.how_with_control);
        assert_eq!(old.keys.one_alone, new.keys.one_alone);
        assert_eq!(old.keys.stops, new.keys.stops);
        assert_eq!(old.keys.would_type, new.keys.would_type);
        assert_eq!(old.keys.dictates, new.keys.dictates);
        assert_eq!(old.light.hears, new.light.hears);
        assert_eq!(old.light.thinks, new.light.thinks);
        assert_eq!(old.light.offline, new.light.offline);
        assert_eq!(old.light.muted, new.light.muted);
        assert_eq!(old.list.title, new.list.title);
        assert_eq!(old.list.empty, new.list.empty);
        assert_eq!(old.list.open, new.list.open);
        assert_eq!(old.list.hide, new.list.hide);
        assert_eq!(old.list.close, new.list.close);
        assert_eq!(old.list.in_corner, new.list.in_corner);
        assert_eq!(old.menu.settings, new.menu.settings);
        assert_eq!(old.menu.quit, new.menu.quit);
        assert_eq!(old.menu.undo, new.menu.undo);
        assert_eq!(old.menu.redo, new.menu.redo);
        assert_eq!(old.menu.cut, new.menu.cut);
        assert_eq!(old.menu.copy, new.menu.copy);
        assert_eq!(old.menu.paste, new.menu.paste);
        assert_eq!(old.menu.select_all, new.menu.select_all);
        assert_eq!(old.menu.close, new.menu.close);
        assert_eq!(old.menu_box.starting, new.menu_box.starting);
        assert_eq!(old.menu_box.needs_you, new.menu_box.needs_you);
        assert_eq!(old.menu_box.offline, new.menu_box.offline);
        assert_eq!(old.menu_box.muted, new.menu_box.muted);
        assert_eq!(old.menu_box.unheard, new.menu_box.unheard);
        assert_eq!(old.menu_box.listening, new.menu_box.listening);
        assert_eq!(old.menu_box.thinking, new.menu_box.thinking);
        assert_eq!(old.menu_box.working, new.menu_box.working);
        assert_eq!(old.menu_box.waits_for_you, new.menu_box.waits_for_you);
        assert_eq!(old.menu_box.paused, new.menu_box.paused);
        assert_eq!(old.menu_box.live, new.menu_box.live);
        assert_eq!(old.menu_box.press_the_keys, new.menu_box.press_the_keys);
        assert_eq!(old.menu_box.try_again, new.menu_box.try_again);
        assert_eq!(old.menu_box.read, new.menu_box.read);
        assert_eq!(old.menu_box.say_something, new.menu_box.say_something);
        assert_eq!(old.menu_box.works_behind, new.menu_box.works_behind);
        assert_eq!(old.menu_box.records, new.menu_box.records);
        assert_eq!(old.menu_box.settings, new.menu_box.settings);
        assert_eq!(old.menu_box.open_the_settings, new.menu_box.open_the_settings);
        assert_eq!(old.menu_box.quit, new.menu_box.quit);
        assert_eq!(old.notices.screen.short, new.notices.screen.short);
        assert_eq!(old.notices.screen.full, new.notices.screen.full);
        assert_eq!(old.notices.accessibility.short, new.notices.accessibility.short);
        assert_eq!(old.notices.accessibility.full, new.notices.accessibility.full);
        assert_eq!(old.notices.microphone.short, new.notices.microphone.short);
        assert_eq!(old.notices.microphone.full, new.notices.microphone.full);
        assert_eq!(old.notices.some_apps_only.short, new.notices.some_apps_only.short);
        assert_eq!(old.notices.some_apps_only.full, new.notices.some_apps_only.full);
        assert_eq!(old.notices.cannot_be_stopped, new.notices.cannot_be_stopped);
        assert_eq!(old.notices.settings_file, new.notices.settings_file);
        assert_eq!(old.notices.model, new.notices.model);
        assert_eq!(old.notices.sees_nothing, new.notices.sees_nothing);
        assert_eq!(old.notices.stopped, new.notices.stopped);
        assert_eq!(old.notices.lid.short, new.notices.lid.short);
        assert_eq!(old.notices.lid.full, new.notices.lid.full);
        assert_eq!(old.notices.no_microphone.short, new.notices.no_microphone.short);
        assert_eq!(old.notices.no_microphone.full, new.notices.no_microphone.full);
        assert_eq!(old.notices.no_sound, new.notices.no_sound);
        assert_eq!(
            old.notices.microphone_stopped.short,
            new.notices.microphone_stopped.short
        );
        assert_eq!(
            old.notices.waits_for_microphone.short,
            new.notices.waits_for_microphone.short
        );
        assert_eq!(
            old.notices.waits_for_speech_model.short,
            new.notices.waits_for_speech_model.short
        );
        assert_eq!(
            old.notices.waits_for_speech_model.full,
            new.notices.waits_for_speech_model.full
        );
        assert_eq!(old.notices.live_stopped, new.notices.live_stopped);
        assert_eq!(old.notices.nobody_runs_live.short, new.notices.nobody_runs_live.short);
        assert_eq!(old.notices.nobody_runs_live.full, new.notices.nobody_runs_live.full);
        assert_eq!(old.notices.keeps_voice, new.notices.keeps_voice);
        assert_eq!(old.notices.listening, new.notices.listening);
        assert_eq!(old.notices.muted, new.notices.muted);
        assert_eq!(old.notices.muted_with_keys, new.notices.muted_with_keys);
        assert_eq!(old.notices.first_see, new.notices.first_see);
        assert_eq!(old.notices.still_starting, new.notices.still_starting);
        assert_eq!(
            old.notices.settings_not_saved.short,
            new.notices.settings_not_saved.short
        );
        assert_eq!(old.notices.memory_not_saved.short, new.notices.memory_not_saved.short);
        assert_eq!(old.notices.voice_not_saved.short, new.notices.voice_not_saved.short);
        assert_eq!(
            old.notices.record_not_deleted.short,
            new.notices.record_not_deleted.short
        );
        assert_eq!(old.notices.voice_not_deleted.short, new.notices.voice_not_deleted.short);
        assert_eq!(old.notices.not_all_deleted, new.notices.not_all_deleted);
        assert_eq!(old.notices.report_it, new.notices.report_it);
        assert_eq!(old.notices.cannot_update, new.notices.cannot_update);
        assert_eq!(old.orders.not_understood, new.orders.not_understood);
        assert_eq!(old.orders.without_words, new.orders.without_words);
        assert_eq!(old.orders.ended.done, new.orders.ended.done);
        assert_eq!(old.orders.ended.answered_you, new.orders.ended.answered_you);
        assert_eq!(old.orders.ended.answered, new.orders.ended.answered);
        assert_eq!(old.orders.ended.asked_you, new.orders.ended.asked_you);
        assert_eq!(old.orders.ended.asked, new.orders.ended.asked);
        assert_eq!(old.orders.ended.for_somebody_else, new.orders.ended.for_somebody_else);
        assert_eq!(old.orders.ended.went_on, new.orders.ended.went_on);
        assert_eq!(old.orders.ended.failed, new.orders.ended.failed);
        assert_eq!(old.orders.ended.by_esc, new.orders.ended.by_esc);
        assert_eq!(old.orders.ended.by_voice, new.orders.ended.by_voice);
        assert_eq!(old.orders.ended.by_hand, new.orders.ended.by_hand);
        assert_eq!(old.orders.ended.stopped, new.orders.ended.stopped);
        assert_eq!(old.orders.did.everything, new.orders.did.everything);
        assert_eq!(old.orders.did.mouse_button, new.orders.did.mouse_button);
        assert_eq!(old.orders.did.last_tab, new.orders.did.last_tab);
        assert_eq!(old.orders.did.cancelled, new.orders.did.cancelled);
        assert_eq!(old.orders.did.dragged, new.orders.did.dragged);
        assert_eq!(old.orders.did.moved, new.orders.did.moved);
        assert_eq!(old.orders.did.scrolled, new.orders.did.scrolled);
        assert_eq!(old.orders.did.copied, new.orders.did.copied);
        assert_eq!(old.orders.did.waited, new.orders.did.waited);
        assert_eq!(old.orders.did.looked_closer, new.orders.did.looked_closer);
        assert_eq!(old.orders.did.gave_time, new.orders.did.gave_time);
        assert_eq!(old.orders.did.stopped, new.orders.did.stopped);
        assert_eq!(old.orders.did.looked_at_your_list, new.orders.did.looked_at_your_list);
        assert_eq!(old.orders.did.crossed_off, new.orders.did.crossed_off);
        assert_eq!(old.orders.did.skipped_one, new.orders.did.skipped_one);
        assert_eq!(old.orders.did.one_did_not_work, new.orders.did.one_did_not_work);
        assert_eq!(
            old.orders.did.changed_your_shortcuts,
            new.orders.did.changed_your_shortcuts
        );
        assert_eq!(old.orders.did.answered, new.orders.did.answered);
        assert_eq!(old.orders.did.wrote, new.orders.did.wrote);
        assert_eq!(old.orders.did.drew, new.orders.did.drew);
        assert_eq!(old.orders.did.erased, new.orders.did.erased);
        assert_eq!(old.orders.did.cleared, new.orders.did.cleared);
        assert_eq!(old.orders.did.reported, new.orders.did.reported);
        assert_eq!(old.orders.why.you_said_no, new.orders.why.you_said_no);
        assert_eq!(old.orders.why.you_stopped_it, new.orders.why.you_stopped_it);
        assert_eq!(old.orders.why.you_did_not_answer, new.orders.why.you_did_not_answer);
        assert_eq!(
            old.orders.why.you_said_something_else,
            new.orders.why.you_said_something_else
        );
        assert_eq!(old.sharing.nobody, new.sharing.nobody);
        assert_eq!(old.sharing.updates, new.sharing.updates);
        assert_eq!(old.unseen.none_came, new.unseen.none_came);
        assert_eq!(old.unseen.cannot_be_read, new.unseen.cannot_be_read);
        assert_eq!(old.unseen.still_works, new.unseen.still_works);
        assert_eq!(old.unseen.asked, new.unseen.asked);
        assert_eq!(old.unseen.asked_again, new.unseen.asked_again);
        assert_eq!(old.unseen.sees_now, new.unseen.sees_now);
        assert_eq!(old.unseen.needs_accessibility, new.unseen.needs_accessibility);
        assert_eq!(old.unseen.something_asks, new.unseen.something_asks);
        assert_eq!(old.unseen.in_a_password_field, new.unseen.in_a_password_field);
        assert_eq!(old.unseen.page_unknown, new.unseen.page_unknown);
        assert_eq!(old.unseen.page_too_large, new.unseen.page_too_large);
        assert_eq!(old.unseen.page_hidden, new.unseen.page_hidden);
        assert_eq!(old.unseen.cannot_follow, new.unseen.cannot_follow);
        assert_eq!(old.welcome.open, new.welcome.open);
        assert_eq!(old.welcome.write, new.welcome.write);
        assert_eq!(old.welcome.mute_with_control, new.welcome.mute_with_control);
        assert_eq!(old.welcome.report, new.welcome.report);
        assert_eq!(old.welcome.not_yet, new.welcome.not_yet);
        assert_eq!(old.welcome.click_here, new.welcome.click_here);
        assert_eq!(old.welcome.home, new.welcome.home);
        assert_eq!(old.welcome.home_with_keys, new.welcome.home_with_keys);
        assert_eq!(old.welcome.no_home, new.welcome.no_home);
        assert_eq!(old.welcome.no_home_with_keys, new.welcome.no_home_with_keys);
        assert_eq!(old.whats_new.title, new.whats_new.title);
        assert_eq!(old.whats_new.press_a_button, new.whats_new.press_a_button);
        assert_eq!(old.whats_new.one_window, new.whats_new.one_window);
        assert_eq!(old.whats_new.remember, new.whats_new.remember);
        assert_eq!(old.whats_new.press_in_a_menu, new.whats_new.press_in_a_menu);
        assert_eq!(old.whats_new.steps_of_a_note, new.whats_new.steps_of_a_note);
        assert_eq!(old.whats_new.to_talk, new.whats_new.to_talk);
        assert_eq!(old.window.pages, new.window.pages);
        assert_eq!(old.window.learn, new.window.learn);
        assert_eq!(old.window.say, new.window.say);
        assert_eq!(old.window.news, new.window.news);
        assert_eq!(old.window.yours, new.window.yours);
        assert_eq!(old.window.my_words, new.window.my_words);
        assert_eq!(old.window.shortcuts, new.window.shortcuts);
        assert_eq!(old.window.history, new.window.history);
        assert_eq!(old.window.settings, new.window.settings);
        assert_eq!(old.window.general, new.window.general);
        assert_eq!(old.window.before_it_acts, new.window.before_it_acts);
        assert_eq!(old.window.privacy, new.window.privacy);
        assert_eq!(old.window.home, new.window.home);
        assert_eq!(old.window.search, new.window.search);
        assert_eq!(old.window.search_say, new.window.search_say);
        assert_eq!(old.window.search_history, new.window.search_history);
        assert_eq!(old.window.back, new.window.back);
        assert_eq!(old.window.microphone, new.window.microphone);
        assert_eq!(old.window.system_default, new.window.system_default);
        assert_eq!(old.window.not_connected, new.window.not_connected);
        assert_eq!(old.window.text_size, new.window.text_size);
        assert_eq!(old.window.standard, new.window.standard);
        assert_eq!(old.window.large, new.window.large);
        assert_eq!(old.window.extra_large, new.window.extra_large);
        assert_eq!(old.window.at_login, new.window.at_login);
        assert_eq!(old.window.approve_login, new.window.approve_login);
        assert_eq!(old.window.programs, new.window.programs);
        assert_eq!(old.window.add, new.window.add);
        assert_eq!(old.window.add_to_claude, new.window.add_to_claude);
        assert_eq!(old.window.added, new.window.added);
        assert_eq!(old.window.arrow, new.window.arrow);
        assert_eq!(old.window.in_screenshots, new.window.in_screenshots);
        assert_eq!(old.window.language, new.window.language);
        assert_eq!(old.window.as_this_mac, new.window.as_this_mac);
        assert_eq!(old.window.when_it_acts, new.window.when_it_acts);
        assert_eq!(old.window.count_down, new.window.count_down);
        assert_eq!(old.window.ask_me, new.window.ask_me);
        assert_eq!(old.window.at_once, new.window.at_once);
        assert_eq!(old.window.to_cancel, new.window.to_cancel);
        assert_eq!(old.window.without_asking, new.window.without_asking);
        assert_eq!(old.window.sends, new.window.sends);
        assert_eq!(old.window.pays, new.window.pays);
        assert_eq!(old.window.how_it_pays, new.window.how_it_pays);
        assert_eq!(old.window.signs_in, new.window.signs_in);
        assert_eq!(old.window.keep, new.window.keep);
        assert_eq!(old.window.pictures, new.window.pictures);
        assert_eq!(old.window.record, new.window.record);
        assert_eq!(old.window.delete_recorded, new.window.delete_recorded);
        assert_eq!(old.window.what_is_sent, new.window.what_is_sent);
        assert_eq!(old.window.read, new.window.read);
        assert_eq!(old.window.read_what_is_sent, new.window.read_what_is_sent);
        assert_eq!(old.window.add_a_word, new.window.add_a_word);
        assert_eq!(old.window.add_a_shortcut, new.window.add_a_shortcut);
        assert_eq!(old.window.shortcut_like, new.window.shortcut_like);
        assert_eq!(old.window.numbers, new.window.numbers);
        assert_eq!(old.window.that_tab, new.window.that_tab);
        assert_eq!(old.window.change_it, new.window.change_it);
        assert_eq!(old.window.you_asked_for, new.window.you_asked_for);
        assert_eq!(old.window.nothing_yet, new.window.nothing_yet);
        assert_eq!(old.window.none_found, new.window.none_found);
        assert_eq!(old.window.delete_all, new.window.delete_all);
        assert_eq!(old.window.deletes_all, new.window.deletes_all);
        assert_eq!(old.window.delete, new.window.delete);
        assert_eq!(old.window.cancel, new.window.cancel);
        assert_eq!(old.window.copy, new.window.copy);
        assert_eq!(old.window.rehearse, new.window.rehearse);
        assert_eq!(old.window.was_asked, new.window.was_asked);
        assert_eq!(old.window.was_said, new.window.was_said);
        assert_eq!(old.window.was_typed, new.window.was_typed);
        assert_eq!(old.window.went_on, new.window.went_on);
        assert_eq!(old.window.took, new.window.took);
        assert_eq!(old.learn.try_it, new.learn.try_it);
        assert_eq!(old.learn.none, new.learn.none_found);
        assert_eq!(old.news.older, new.news.older);
        assert_eq!(old.news.is_new, new.news.is_new);
        assert_eq!(old.news.is_better, new.news.is_better);
    });
}

#[test]
fn what_is_filled_in_reads_as_before() {
    each(|old, new| {
        assert_eq!((old.notices.not_ready)("X y"), new.notices.not_ready("X y"));
        assert_eq!((old.notices.on_a_call)("X y"), new.notices.on_a_call("X y"));
        assert_eq!(
            (old.notices.hears_after_the_call)("X y"),
            new.notices.hears_after_the_call("X y")
        );
        assert_eq!(
            (old.notices.notes_not_deleted)("X y"),
            new.notices.notes_not_deleted("X y")
        );
        assert_eq!(
            (old.notices.diary_not_deleted)("X y"),
            new.notices.diary_not_deleted("X y")
        );
        assert_eq!(
            (old.notices.tasks_not_deleted)("X y"),
            new.notices.tasks_not_deleted("X y")
        );
        assert_eq!((old.notices.updated)("X y"), new.notices.updated("X y"));
        assert_eq!((old.notices.move_it)("X y"), new.notices.move_it("X y"));
        assert_eq!((old.notices.move_it_home)("X y"), new.notices.move_it_home("X y"));
        assert_eq!(
            (old.notices.speech_model_failed)("X y"),
            new.notices.speech_model_failed("X y")
        );
        assert_eq!(
            (old.notices.microphone_stopped.full)("X y"),
            new.notices.microphone_stopped.full("X y")
        );
        assert_eq!(
            (old.notices.waits_for_microphone.full)("X y"),
            new.notices.waits_for_microphone.full("X y")
        );
        assert_eq!(
            (old.notices.settings_not_saved.full)("X y"),
            new.notices.settings_not_saved.full("X y")
        );
        assert_eq!(
            (old.notices.memory_not_saved.full)("X y"),
            new.notices.memory_not_saved.full("X y")
        );
        assert_eq!(
            (old.notices.voice_not_saved.full)("X y"),
            new.notices.voice_not_saved.full("X y")
        );
        assert_eq!(
            (old.notices.record_not_deleted.full)("X y"),
            new.notices.record_not_deleted.full("X y")
        );
        assert_eq!(
            (old.notices.voice_not_deleted.full)("X y"),
            new.notices.voice_not_deleted.full("X y")
        );
        assert_eq!((old.notices.stopped_because)(None), new.notices.stopped_because(None));
        assert_eq!(
            (old.notices.stopped_because)(Some("Why.")),
            new.notices.stopped_because(Some("Why."))
        );
        assert_eq!(
            (old.notices.keeps_voice_because)("live", "down"),
            new.notices.keeps_voice_because("live", "down")
        );
        let keys = new.notices.updated_and_muted("0.5.0");
        assert_eq!(
            [&*(old.notices.updated_and_muted)("0.5.0"), old.notices.to_unmute],
            keys
        );
        assert_eq!((old.claude.did_not_come)("X y."), new.claude.did_not_come("X y."));
        assert_eq!((old.claude.did_not_sign_in)("X y."), new.claude.did_not_sign_in("X y."));
        assert_eq!(
            (old.unseen.asked_for)("1 x 2", "3 x 4"),
            new.unseen.asked_for("1 x 2", "3 x 4")
        );
        assert_eq!((old.unseen.none_in)("Asked", 7), new.unseen.none_in(7, "Asked"));
        assert_eq!(
            (old.unseen.came_unreadable)("Asked"),
            new.unseen.came_unreadable("Asked")
        );
        assert_eq!((old.welcome.mute)("Esc"), new.welcome.mute("Esc"));
        assert_eq!((old.welcome.loads)(41.6), new.welcome.loads("42"));
        assert_eq!((old.menu_box.loading)(41.6), new.menu_box.loading("42"));
        assert_eq!((old.list.more)(3), new.list.more(3));
        assert_eq!((old.list.step)(7, 17), new.list.step("17", "7"));
        assert_eq!((old.window.up_to_date)("X y"), new.window.up_to_date("X y"));
        assert_eq!((old.window.not_checked)("X y"), new.window.not_checked("X y"));
        assert_eq!((old.window.updating)("X y"), new.window.updating("X y"));
        assert_eq!((old.window.is_out)("X y"), new.window.is_out("X y"));
        assert_eq!((old.window.write_like)("X y"), new.window.write_like("X y"));
        assert_eq!((old.window.remove)("X y"), new.window.remove("X y"));
        assert_eq!((old.window.seconds)(1), new.window.seconds(1));
        assert_eq!((old.window.seconds)(2), new.window.seconds(2));
        assert_eq!((old.window.seconds)(10), new.window.seconds(10));
        assert_eq!((old.window.recorded)(0), new.window.recorded(0));
        assert_eq!((old.window.recorded)(1), new.window.recorded(1));
        assert_eq!((old.window.recorded)(2), new.window.recorded(2));
        assert_eq!((old.window.recorded)(59), new.window.recorded(59));
        assert_eq!(
            (old.window.when)("Today", "15:04", None),
            new.window.when(None, "Today", "15:04")
        );
        assert_eq!(
            (old.window.when)("Today", "15:04", Some("Mail")),
            new.window.when(Some("Mail"), "Today", "15:04")
        );
        assert_eq!((old.keys.how)("K"), new.keys.how("K"));
        assert_eq!((old.keys.are_ours)("K"), new.keys.are_ours("K"));
        assert_eq!((old.keys.are_taken)("K"), new.keys.are_taken("K"));
        assert_eq!((old.keys.names.numbered)("10"), new.keys.names.numbered("10"));
        for (before, now) in [
            (before::keys::Does::Spotlight, crate::keys::Does::Spotlight),
            (
                before::keys::Does::SwitchesTheKeyboard,
                crate::keys::Does::SwitchesTheKeyboard,
            ),
            (
                before::keys::Does::SearchesInFinder,
                crate::keys::Does::SearchesInFinder,
            ),
            (before::keys::Does::Emoji, crate::keys::Does::Emoji),
            (before::keys::Does::SwitchesTheApp, crate::keys::Does::SwitchesTheApp),
            (
                before::keys::Does::SwitchesTheWindow,
                crate::keys::Does::SwitchesTheWindow,
            ),
            (before::keys::Does::Quits, crate::keys::Does::Quits),
            (before::keys::Does::LogsOut, crate::keys::Does::LogsOut),
            (before::keys::Does::LocksTheScreen, crate::keys::Does::LocksTheScreen),
            (before::keys::Does::ClosesTheWindow, crate::keys::Does::ClosesTheWindow),
            (before::keys::Does::Hides, crate::keys::Does::Hides),
            (before::keys::Does::HidesTheOthers, crate::keys::Does::HidesTheOthers),
            (before::keys::Does::Minimizes, crate::keys::Does::Minimizes),
            (
                before::keys::Does::OpensTheSettings,
                crate::keys::Does::OpensTheSettings,
            ),
            (before::keys::Does::FillsTheScreen, crate::keys::Does::FillsTheScreen),
            (before::keys::Does::Copies, crate::keys::Does::Copies),
            (before::keys::Does::Pastes, crate::keys::Does::Pastes),
            (before::keys::Does::Cuts, crate::keys::Does::Cuts),
            (before::keys::Does::Undoes, crate::keys::Does::Undoes),
            (before::keys::Does::Redoes, crate::keys::Does::Redoes),
            (before::keys::Does::SelectsAll, crate::keys::Does::SelectsAll),
            (before::keys::Does::Saves, crate::keys::Does::Saves),
            (before::keys::Does::Prints, crate::keys::Does::Prints),
            (before::keys::Does::MakesANewOne, crate::keys::Does::MakesANewOne),
            (before::keys::Does::Opens, crate::keys::Does::Opens),
            (before::keys::Does::Finds, crate::keys::Does::Finds),
            (before::keys::Does::OpensATab, crate::keys::Does::OpensATab),
            (
                before::keys::Does::TakesAScreenshot,
                crate::keys::Does::TakesAScreenshot,
            ),
            (before::keys::Does::Helps, crate::keys::Does::Helps),
            (before::keys::Does::MissionControl, crate::keys::Does::MissionControl),
            (before::keys::Does::AppExpose, crate::keys::Does::AppExpose),
            (
                before::keys::Does::SwitchesTheSpace,
                crate::keys::Does::SwitchesTheSpace,
            ),
        ] {
            let does = new.keys.used_for.what(now);
            assert_eq!((old.keys.are_of_macos)("K", before), new.keys.are_of_macos(does, "K"));
        }
        assert_eq!(
            (old.orders.who_said)("Claude", "hi"),
            new.orders.who_said("hi", "Claude")
        );
        assert_eq!((old.orders.hidden)("1"), new.orders.hidden(1));
        assert_eq!((old.orders.hidden)("2"), new.orders.hidden(2));
        assert_eq!((old.orders.hidden)("13"), new.orders.hidden(13));
        assert_eq!((old.orders.did.clicked)(None), new.orders.did.clicked(None));
        assert_eq!((old.orders.did.clicked)(Some("it")), new.orders.did.clicked(Some("it")));
        assert_eq!(
            (old.orders.did.double_clicked)(None),
            new.orders.did.double_clicked(None)
        );
        assert_eq!(
            (old.orders.did.double_clicked)(Some("it")),
            new.orders.did.double_clicked(Some("it"))
        );
        assert_eq!((old.orders.did.went_to)(None), new.orders.did.went_to(None));
        assert_eq!((old.orders.did.went_to)(Some("it")), new.orders.did.went_to(Some("it")));
        assert_eq!((old.orders.did.pointed_at)(None), new.orders.did.pointed_at(None));
        assert_eq!(
            (old.orders.did.pointed_at)(Some("it")),
            new.orders.did.pointed_at(Some("it"))
        );
        assert_eq!((old.orders.did.highlighted)(None), new.orders.did.highlighted(None));
        assert_eq!(
            (old.orders.did.highlighted)(Some("it")),
            new.orders.did.highlighted(Some("it"))
        );
        assert_eq!((old.orders.did.circled)(None), new.orders.did.circled(None));
        assert_eq!((old.orders.did.circled)(Some("it")), new.orders.did.circled(Some("it")));
        assert_eq!((old.orders.did.typed)("text", None), new.orders.did.typed(None, "text"));
        assert_eq!(
            (old.orders.did.pressed_hidden)("text", None),
            new.orders.did.pressed_hidden(None, "text")
        );
        assert_eq!(
            (old.orders.did.typed)("text", Some("it")),
            new.orders.did.typed(Some("it"), "text")
        );
        assert_eq!(
            (old.orders.did.pressed_hidden)("text", Some("it")),
            new.orders.did.pressed_hidden(Some("it"), "text")
        );
        assert_eq!((old.orders.did.held_it)("7"), new.orders.did.held_it("7"));
        assert_eq!((old.orders.did.let_go_of_it)("7"), new.orders.did.let_go_of_it("7"));
        assert_eq!((old.orders.did.numbered_tab)("7"), new.orders.did.numbered_tab("7"));
        assert_eq!((old.orders.did.chose)("7"), new.orders.did.chose("7"));
        assert_eq!((old.orders.did.looked_at)("7"), new.orders.did.looked_at("7"));
        assert_eq!((old.orders.did.opened)("7"), new.orders.did.opened("7"));
        assert_eq!((old.orders.did.made_a_list)("7"), new.orders.did.made_a_list("7"));
        assert_eq!((old.orders.did.told_you)("7"), new.orders.did.told_you("7"));
        assert_eq!((old.orders.did.said_done)("7"), new.orders.did.said_done("7"));
        assert_eq!((old.orders.did.noted)("7"), new.orders.did.noted("7"));
        assert_eq!(
            (old.orders.did.put_on_your_list)("7"),
            new.orders.did.put_on_your_list("7")
        );
        assert_eq!(
            (old.orders.did.took_off_your_list)("7"),
            new.orders.did.took_off_your_list("7")
        );
        assert_eq!((old.orders.did.remembered)("7"), new.orders.did.remembered("7"));
        assert_eq!((old.orders.did.forgot_it)("7"), new.orders.did.forgot_it("7"));
        assert_eq!((old.orders.did.began_a_task)("7"), new.orders.did.began_a_task("7"));
        assert_eq!((old.orders.did.learned)("7"), new.orders.did.learned("7"));
        assert_eq!((old.orders.did.forgot)("7"), new.orders.did.forgot("7"));
        assert_eq!((old.orders.did.no_command)("7"), new.orders.did.no_command("7"));
        assert_eq!((old.orders.why.may_not)("X"), new.orders.why.may_not("X"));
        let did = &new.orders.did;
        assert_eq!(
            [format!("{} ", old.orders.did.pressed), String::new()],
            did.pressed(None)
        );
        let there = format!(" {}", (old.orders.did.there)("Mail"));
        assert_eq!(
            [format!("{} ", old.orders.did.pressed), there],
            did.pressed(Some("Mail"))
        );
        assert_eq!([&*format!("{} ", old.orders.did.held), ""], did.held);
        assert_eq!([&*format!("{} ", old.orders.did.let_go), ""], did.let_go);
        for month in 0..12 {
            assert_eq!((old.clock.date)(7, month), new.writing.short_date(7, month));
        }
        for hour in 0..24 {
            assert_eq!((old.clock.twelve_hours)(hour, 5), new.writing.time(hour, 5, true));
        }
        for long in [0.0, 0.44, 9.94, 12.5, 59.4] {
            let number = |digits| new.writing.number(long, digits);
            assert_eq!((old.clock.tenths)(long), new.clock.seconds(&number(1)));
            assert_eq!((old.clock.seconds)(long), new.clock.seconds(&number(0)));
            assert_eq!((old.clock.minutes)(long), new.clock.minutes(&number(0)));
            assert_eq!((old.clock.hours)(long), new.clock.hours(&number(0)));
        }
        let names = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        for keys in [
            &[][..],
            &["A"],
            &["A", "B"],
            &["A", "B", "Intro"],
            &["A", "hielo"],
            &["A", "Híbrido"],
        ] {
            let keys = names(keys);
            assert_eq!((old.keys.together)(&keys), new.writing.and(&keys));
        }
        assert_eq!((old.learn.quoted)("hi"), new.writing.quoted("hi"));
        for has_memory in [false, true] {
            assert_eq!(
                (old.sharing.claude_alone)(has_memory),
                new.sent_to_claude_alone(has_memory)
            );
        }
        for bits in 0..16 {
            let is = |bit: u32| bits & (1 << bit) != 0;
            let to = names(&["Anthropic", "Google", "IBM"][..1 + usize::from(is(0)) + usize::from(is(1))]);
            let (is_live, only_app, has_voice, has_memory) = (is(0), is(1).then_some("Mail"), is(2), is(3));
            let before = before::sharing::Sent {
                is_live,
                only_app,
                has_voice,
                has_memory,
                to: &to,
            };
            let now = crate::sharing::Sent {
                is_live,
                only_app,
                has_voice,
                has_memory,
                to: &to,
            };
            assert_eq!((old.sharing.sends)(&before), new.sent(&now));
        }
    });
}

#[test]
fn what_one_can_say_and_what_is_new_read_as_before() {
    each(|old, new| {
        let how = |how: before::learn::How| format!("{how:?}");
        assert_eq!(old.learn.groups.len(), new.learn.groups.len());
        for (old, new) in old.learn.groups.iter().zip(new.learn.groups) {
            assert_eq!(old.title, new.title);
            assert_eq!(old.things.len(), new.things.len());
            for (old, new) in old.things.iter().zip(new.things) {
                let new_how = format!("{:?}", new.how);
                assert_eq!((old.says, old.does, how(old.how)), (new.says, new.does, new_how));
            }
        }
        assert_eq!(old.news.versions.len(), new.news.versions.len());
        for (old, now) in old.news.versions.iter().zip(new.news.versions) {
            assert_eq!((old.number, old.better), (now.number, now.better));
            assert_eq!(format!("{:?}", old.date), format!("{:?}", now.date));
            assert_eq!(old.new.len(), now.new.len());
            for (old, new) in old.new.iter().zip(now.new) {
                let new_how = format!("{:?}", new.how);
                assert_eq!((old.says, old.does, how(old.how)), (new.says, new.does, new_how));
            }
        }
        for today in [20_811, 20_812, 20_813, 20_900] {
            let then = before::news::on(2026, 12, 24).seen_from(today);
            let now = crate::news::on(2026, 12, 24).seen_from(today);
            assert_eq!(
                (old.news.head)("0.4.76", then),
                new.news.head(&new.writing, "0.4.76", now)
            );
        }
    });
}
