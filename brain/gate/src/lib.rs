//! What keeps the agent safe: the gate a line passes before it runs (`Gate`)
//! and the lock that lets one agent act at a time (`acting`).
//!
//! A line passes, in this order: the rules on typed text and shortcuts
//! (`rules`, `deny`), the fast path for an ordinary text field, a risk score
//! from the decider (`risk`), and the targets that ask at any score (`floor`).
//! In its turn it is checked again with the keys held then and the whole line
//! typed so far. What the user asked for in their own words then runs
//! (`asked_for`): "send it" is a yes to what sends, and one yes to a list of
//! messages is for each of them and for no other. Anything else is a question, in
//! words that name what is pressed (`question`), and what pays always is. When
//! something cannot be known, it is one, too. Writing into a text field never is,
//! whatever the field is called: sending it is. So a button like "Reply" asks only
//! when something is written (`draft`), and in the window for a new post only the one
//! that posts it does (`only_helps_to_write`).
//!
//! The user says what becomes of a question (`Asks`): it waits for a yes, or they
//! are only told, and the line runs unless they say no. "Yes to all" and "don't ask me
//! again" are for the rest of what they asked for, in any language that Dardo hears
//! (`asks_first`). What they said not to do waits for a yes, and of who wants no
//! questions Claude Code looks twice at it instead (`looks_twice`). What is sent or
//! deletes waits after that look, too, and so does the command that they named: "don't
//! push" (`dont`). What changes something in Dardo itself always waits (`own`). What a
//! field for a password holds never leaves it (`stays`).
//!
//! Three switches of theirs come before that (`May`). Money waits for a yes that
//! says so, "sí, paga" and not "vale" (`says_to_pay`). That has no end but their
//! answer, or what it would press going away (`Reply::Gone`), and whoever presses it
//! looks first whether it is still that, for that much (`still`). With `pays` they are
//! only told of what they asked to pay, and money that they never spoke of still waits.
//! Without `sends` it asks before it sends, also what they asked to send. With `signs_in` it
//! types a password that they gave it in this request; without, one that they did not
//! ask it to type waits for a yes.
//! The messages of a list go out by one yes. That question can wait for half an hour, and once
//! something else was talked of the yes has to be to it: "sí, envíalos" (`says_to_send`).
//! What they only dictated ("escribe llego tarde") is no question: a line that
//! sends it is refused, and the model leaves it in its field (`dictated`).
//! What only they can do is none either (`Matter::Theirs`): a yes says that it is done and lets
//! nothing go, and "vale, voy" that they are at it. The box where a page asks whether a person
//! is there is such a thing, and no line presses it, whatever they asked for (`person`).
//!
//! While they still talk nobody is asked anything. A line goes out then only when it needs no
//! question and can be taken back (`early`). Any other one waits until they have finished
//! (`Verdict::waits`), and passes here once more.
//!
//! `tests/fixtures` holds what the gate says about thousands of texts, lines
//! and whole calls. Whoever changes a rule sees there everything it reaches.

pub mod acting;
mod agent;
mod asked_for;
mod asks_first;
mod behind;
mod brought_in;
mod button;
mod buttons;
mod combos;
pub mod deny;
mod dictated;
mod dont;
mod draft;
mod earlier;
pub mod early;
mod effect;
mod everyday;
mod fast_path;
mod fields;
mod floor;
mod form;
mod gate;
mod harmless;
mod hidden;
mod keyboard;
pub mod keys;
mod linear;
mod misread;
mod one_yes;
mod own;
mod own_ai;
mod own_words;
mod past;
mod payment;
mod person;
mod question;
mod reading;
mod refused;
mod removes;
mod reply;
mod risk;
mod rows;
pub mod rules;
mod runs_it;
mod said_no;
mod scripts;
mod several;
mod shop;
mod signs;
mod spoken;
mod stays;
mod still;
mod sum;
#[cfg(test)]
mod testing;
mod told;
mod total;
mod typed_line;
mod unseen;
mod verdict;
mod warm;
mod went;
mod word_for_word;
mod word_tables;
pub mod words;
mod yes_or_no;

pub use asked_for::{AskedFor, Turn, has_a_no, is_for_the_rest, names_what_not, refers_back, says_yes_to};
pub use asks_first::asks_first;
pub use button::may_answer;
pub use dont::{Unwanted, by_nots};
pub use earlier::{Came, Earlier, Wanted};
pub use effect::{Effect, Effects};
pub use fields::{
    PASSWORD_ROLE, gets_to_nobody, hides, is_for_anybody, is_password, is_place, is_search, is_the_same_text,
    keeps_return, reader, sends_with_return, takes_text,
};
pub use floor::says_more;
pub use gate::{Ask, Asks, Confirm, Gate, Landing, Looked, May, Settings, looks_twice};
pub use keyboard::Keyboard;
pub use one_yes::{
    is_begun, is_named, is_send, is_the_message, knows_a_chat, may_send_unseen, speaks_against, takes_a_message,
};
pub use person::asks_for_a_person;
pub use question::to_pay;
pub use reply::{Matter, Question, Reply, answers_first, besides_a_yes, is_an_answer, is_yes_or_no};
pub use said_no::{NOT_CONFIRMED, STOPPED, is_their_no, who_said_no};
pub use several::{Others, is_a_bare_no, takes_off, takes_off_the_list, what_of_the_others};
pub use stays::{Takes, copies, takes};
pub use still::{costs_the_same, is_still};
pub use sum::{is_another_try, pays_for, says_how_it_pays};
pub use total::is_worth;
pub use typed_line::leaves_field_at;
pub use verdict::{Action, Verdict};
pub use warm::warm;
pub use word_for_word::{is_said_again, is_the_same_order};
pub use yes_or_no::{agrees, agrees_to_send, approves, is_neither, lets_go, says_escape, says_to_pay, says_to_send_it};
