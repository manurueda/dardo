mod app;
mod corners;
mod hotkeys;
mod keys;
mod knows;
mod list;
mod listens;
mod look;
mod minds;
mod mirror;
mod pages;
mod place;
mod run;
mod seconds;
mod sheet;
mod speed;
mod stage;
mod tiles;
mod whole;

use std::env;

use objc2::MainThreadMarker;
use objc2::rc::autoreleasepool;

type Test = (&'static str, fn(MainThreadMarker));

macro_rules! tests {
    ($($module:ident: $($test:ident)*;)*) => {
        &[$($((stringify!($test), $module::$test)),*),*]
    };
}

const TESTS: &[Test] = tests! {
    sheet:
        a_field_keeps_its_text_its_selection_and_the_keyboard
        a_hint_is_as_high_as_what_is_written_in_its_place
        a_cleared_field_is_empty
        what_comes_into_a_field_is_there_to_go_on_with
        who_writes_keeps_the_keyboard_while_the_pointer_is_over_a_row
        a_field_on_the_window_itself_is_as_wide_as_the_plates
        what_the_user_does_reaches_the_page
        what_is_written_through_accessibility_reaches_the_page
        a_control_shows_what_the_user_did_until_there_is_news
        two_options_may_have_the_same_name
        keys_to_press_are_seen_as_a_picture_and_heard_as_words
        a_row_with_keys_is_as_high_as_the_others_and_touches_none
        keys_among_the_words_of_a_row_are_seen_and_heard_where_they_belong
        a_picture_is_small_and_upright_and_a_lost_one_takes_no_room
        a_row_that_is_one_button_has_all_that_others_have
        what_has_no_room_on_a_line_goes_on_in_the_next_one
        there_is_more_under_the_pointer_and_for_who_hears_it
        more_of_a_row_is_the_help_of_what_one_uses_in_it
        every_note_ends_at_the_edge
        every_control_has_a_name_to_be_spoken
        a_line_with_nothing_to_press_is_a_text_for_who_hears_it
        what_was_used_stands_as_it_was_drawn
        the_blue_key_lights_up_and_goes_down
        words_for_the_user_alone_are_marked_for_as_long_as_they_are_there;
    seconds:
        a_click_on_a_sign_takes_a_second_away_or_adds_one
        the_arrows_set_the_seconds_and_other_keys_go_on
        voice_over_says_the_seconds_and_sets_them
        voice_over_hears_that_tab_is_there
        who_reads_from_the_right_has_more_at_the_left
        a_sign_that_leads_nowhere_is_grey
        both_signs_are_sharp_also_with_few_pixels
        the_seconds_stay_as_the_user_set_them_until_there_is_news;
    list:
        a_long_list_makes_only_the_rows_one_sees
        the_arrows_go_from_one_to_the_next_that_can_be_pressed
        a_list_stays_where_one_scrolled_it
        a_line_of_the_history_fits_wherever_it_stands;
    whole:
        nothing_is_cut_off
        nothing_of_ours_is_cut_off_in_the_box
        what_is_wrong_is_one_line_of_the_box
        voice_over_names_the_settings_and_how_to_quit
        what_was_used_is_heard_in_sentences
        nothing_of_ours_is_cut_off_where_something_repeats
        voice_over_has_something_to_say_wherever_it_stops
        none_of_them_calls_itself_a_question
        a_window_is_as_high_as_its_page;
    pages:
        every_part_is_where_the_drawing_has_it
        a_click_opens_a_page_and_the_window_stays
        the_settings_open_where_they_were_the_last_time
        the_arrows_go_from_page_to_page_and_esc_closes_the_window
        the_field_to_look_for_something_is_a_key_and_a_click_away
        what_holds_of_three_is_seen_heard_and_a_key_away
        the_button_that_closes_it_stays_on_the_plate_of_the_list
        it_gets_higher_and_no_wider
        what_stands_over_a_page_gets_its_click
        a_page_begins_at_its_top_and_a_long_one_stays_where_it_was
        the_settings_need_no_scrolling;
    listens:
        a_press_on_a_card_chooses_it
        a_card_that_the_app_does_not_take_holds_no_more
        the_arrows_go_from_card_to_card_and_choose
        who_hears_them_hears_one_choice_of_two
        the_ring_follows_what_they_say
        a_card_has_the_keys_that_they_chose
        the_picture_of_the_other_one_is_pale
        the_ring_stands_as_one_reads;
    minds:
        who_thinks_is_heard_as_one_of_a_few
        the_light_goes_to_whoever_thinks_now
        the_arrows_go_from_key_to_key_and_choose_none
        a_key_that_they_paste_is_tried_and_nobody_reads_it
        whoever_reads_from_the_right_can_write_at_once_too
        a_page_that_no_browser_opens_is_named_there
        a_model_and_an_effort_are_chosen_from_menus
        each_state_fits_in_every_language_and_is_heard;
    place:
        somebody_new_says_where_they_use_it
        the_arrows_go_from_card_to_card_and_return_takes_one
        esc_goes_back_to_the_question
        the_drawing_follows_their_own_key
        the_cards_change_places_and_the_keyboard_does_not
        both_pages_are_as_high_in_every_language
        what_somebody_says_has_room_in_every_language;
    knows:
        a_card_opens_from_its_tile_and_esc_leads_back
        return_keeps_a_card_and_with_shift_it_is_another_line
        a_new_card_begins_with_its_name
        tab_goes_from_field_to_field
        another_card_does_not_take_what_they_type
        those_that_nobody_needed_lie_under_their_heading
        a_secret_on_a_card_is_for_their_eyes_alone
        a_sentence_is_whole_on_its_card_however_long_it_is
        nothing_of_ours_is_cut_off_on_a_card
        a_card_stands_as_in_a_mirror
        who_reads_from_the_right_begins_a_card_there
        every_part_of_a_card_has_its_name;
    mirror:
        all_of_a_window_stands_as_in_a_mirror
        the_language_says_from_where_one_reads_and_the_window_stays
        the_box_opens_with_its_dart_under_the_one_in_the_menu_bar
        what_is_drawn_is_there_too
        a_hint_and_what_one_writes_begin_at_the_right
        the_arrow_to_the_left_goes_on;
    corners:
        the_line_around_the_box_follows_its_corners
        the_line_around_the_settings_follows_their_corners;
    tiles:
        the_arrows_go_from_tile_to_tile_and_then_from_kind_to_kind
        one_hears_only_what_is_there
        what_one_opens_is_there_before_one_sees_it
        who_turns_back_in_the_middle_gets_there_too
        nothing_takes_a_way_for_who_wants_less_to_move
        a_picture_gives_back_what_painted_it;
    app:
        the_shortcut_opens_the_box_under_the_menu_bar_and_closes_it
        the_box_grows_downwards_for_what_is_wrong
        the_arrows_and_return_do_what_they_do_in_a_menu
        the_blue_key_opens_the_settings
        return_and_space_are_for_the_blue_key_under_the_pointer
        space_is_for_the_row_that_is_lit
        the_box_closes_with_esc_and_when_they_go_elsewhere
        the_click_that_closes_the_box_does_not_open_it_again
        the_app_behind_gets_the_keyboard_after_the_last_of_ours
        the_menus_have_the_keys_that_one_expects_in_a_field
        a_window_shows_what_is_new_only_while_it_is_open
        others_see_all_of_them_until_the_user_turns_that_off
        what_is_for_the_user_alone_is_told_before_they_see_it
        what_scrolls_can_have_it_anywhere
        the_settings_find_out_what_they_show
        what_takes_a_moment_comes_later
        permissions_are_looked_at_for_as_long_as_they_show
        the_first_steps_open_by_themselves_and_go
        the_agent_opens_a_window_and_hears_its_number
        a_window_behind_takes_nothing_from_the_user
        what_a_window_asks_goes_away_when_they_cancel
        esc_keeps_what_a_window_asks_about
        what_is_missing_leads_to_them_again
        the_app_hears_that_there_is_no_icon
        what_hangs_from_the_icon_makes_room_for_the_box
        the_next_keys_are_the_new_shortcut
        it_does_not_go_on_listening_when_the_keys_they_hold_change
        the_app_hears_that_macos_dictates_with_the_same_keys
        the_app_hears_that_somebody_else_has_our_keys
        what_is_sent_is_there_to_read_again
        what_went_out_is_read_in_the_settings
        the_history_opens_at_what_they_click
        nobody_wishes_for_anything_after_they_quit;
    hotkeys:
        a_key_of_ours_is_told_when_it_goes_down_and_up
        a_key_may_change_the_keys;
    run:
        the_program_ends_once_the_app_has_put_everything_back
        the_program_does_not_wait_forever_for_the_app
        the_program_ends_with_the_app
        the_agent_opens_a_window_while_the_program_runs
        the_app_opens_again_when_system_settings_quits_it;
    keys:
        the_page_goes_with_tab
        tab_never_stops_at_a_bar
        tab_finds_its_way_into_the_next_page;
    speed:
        what_the_box_says_is_laid_out_once
        what_a_window_says_is_kept_while_it_is_open;
};

const MEASURES: &[Test] = tests! {
    speed:
        how_long_the_box_takes_to_open
        how_long_a_long_history_takes_to_open
        what_runs_while_nothing_changes;
};

pub fn main() {
    let words: Vec<String> = env::args().skip(1).collect();
    let mtm = MainThreadMarker::new().expect("a program begins on its main thread");
    run::as_a_child(&words, mtm);
    let tests = match words.iter().any(|word| word == "--ignored") {
        true => MEASURES,
        false => TESTS,
    };
    let wanted = words.iter().find(|word| !word.starts_with('-'));
    for (name, test) in tests {
        if wanted.is_none_or(|wanted| name.contains(wanted)) {
            autoreleasepool(|_| test(mtm));
            println!("{name}: ok");
        }
    }
}
