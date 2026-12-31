//! The rules that need no judgment: lines that never run, lines that always
//! ask, and lines worth a risk score.

use std::collections::BTreeSet;
use std::iter;
use std::sync::Arc;

use dardo_kernel::Platform;
use dardo_kernel::config::RiskCheck;
use dardo_lines::itself::names_a_file;
use dardo_lines::keys::{LINE_BREAKS, has_line_break, is_modifier};
use dardo_lines::way::titles;
use dardo_lines::{Command, Deed, Element, Hold, Verb, quote};

use crate::agent::{Launch, launch, names_a_choice};
use crate::combos::Combos;
use crate::deny::{Left, comes_out, destroys, normalize_for_deny, runs_dardo, spells_command, windows_asks};
use crate::effect::Effect;
use crate::fields::{are_quiet, keeps_return, return_may_send, takes_text};
use crate::harmless::only_shows;
use crate::hidden::Hidden;
use crate::keys::{Held, is_focus_key, is_safe, keys_of};
use crate::question::{has_room, shows_all};
use crate::typed_line::{is_a_sentence, leaves_field_at};
use crate::verdict::{Action, Verdict};
use crate::words::button_does;

pub const DANGEROUS: &str = "dangerous shell text";
pub(crate) const CODES: &str = "types text spelled in escape codes";
/// For the model.
const BEHIND_A_TAB: &str = "a Tab in it may leave this file: type what is before it, press tab, then type the rest";
pub const TOO_MUCH: &str =
    "the question about it cannot show all of that: type fewer such commands at once, each on one line";

/// With the keys of Vim an editor takes ":!rm old" and "!!rm old" for orders, and for no lines of the file. "![" begins a
/// picture in a text.
pub(crate) fn is_for_vim(text: &str) -> bool {
    let is_told = |line: &str| {
        let order = line.trim_start().strip_prefix([':', '!']);
        order.is_some_and(|order| order.starts_with(|c: char| c != '[' && !c.is_whitespace()))
    };
    text.split(LINE_BREAKS).any(is_told)
}

/// Whether a line that a terminal runs says who thinks for Dardo.
fn chooses(line: &str) -> bool {
    // "Make Dardo use less memory" is for Claude Code, or whoever reads there, and chooses nobody.
    let chooses = |text: &str| {
        let normalized = normalize_for_deny(text);
        let is_told = is_a_sentence(text) && !runs_dardo(text) && !runs_dardo(&normalized);
        !is_told && names_a_choice(text, &normalized)
    };
    // Whatever begins it, a shell runs what stands behind one of these.
    let mut parts = iter::once(line).chain(line.split([';', '&']));
    parts.any(chooses)
}

#[derive(Debug, Clone, Copy)]
pub struct Rules {
    /// The client's computer: its shell and its shortcuts.
    pub platform: Platform,
    pub risk_check: RiskCheck,
}

impl Rules {
    fn combos(&self) -> &'static Combos {
        Combos::of(self.platform)
    }

    /// What the rules say about typed text: one `type` line, or the whole line
    /// typed before a Return. `is_kept`: it goes into a text that nothing runs,
    /// where `writes` says what becomes of a dangerous one.
    pub(crate) fn text_rules(&self, text: &str, is_kept: bool) -> Option<Verdict> {
        let comes_out = comes_out(text, None);
        let texts = iter::once(text).chain(comes_out.iter().map(String::as_str));
        let names = texts.filter_map(|text| self.names(text, is_kept));
        let all = names.chain(self.hides(text, is_kept));
        all.reduce(|first, next| first.or_stricter(Some(next)))
    }

    /// A command that destroys, another agent, or Dardo itself.
    fn names(&self, text: &str, is_kept: bool) -> Option<Verdict> {
        let windows = self.platform == Platform::Windows;
        if !is_kept && self.destroys(text) {
            return Some(Verdict::deny(DANGEROUS));
        }
        let agent = launch(text, &normalize_for_deny(text));
        if agent == Some(Launch::Unchecked) {
            return Some(Verdict::deny("starts another Dardo agent with its checks off"));
        }
        let of_ours = names_a_file(text).then(about_a_file_of_ours);
        if windows && windows_asks(text) {
            return Some(Verdict::confirm("changes Microsoft Defender's protection").or_stricter(of_ours));
        }
        if agent == Some(Launch::Checked) {
            return Some(Verdict::confirm("starts another Dardo agent").needing_yes());
        }
        if agent == Some(Launch::Chooses) {
            return Some(chooses_who_thinks());
        }
        of_ours
    }

    /// Escape codes that spell a letter ($'\x73'udo) may hide a command from the readings above, whatever the quoting
    /// around them. The question has the letters. Where it has no room for all of them they would be hidden once more.
    /// Codes that a program reads are looked for when the line runs, and in a file at once.
    fn hides(&self, text: &str, is_kept: bool) -> Option<Verdict> {
        let spells = spells_command(text).then(|| match has_room(text, self.platform) {
            true => Verdict::confirm(CODES).needing_yes(),
            false => Verdict::deny(format!("{CODES}, and {TOO_MUCH}, with the letters themselves")),
        });
        let hidden = is_kept
            .then(|| Hidden::found(text, None))
            .flatten()
            .map(|hidden| hidden.verdict());
        spells
            .into_iter()
            .chain(hidden)
            .reduce(|first, next| first.or_stricter(Some(next)))
    }

    /// Whether a shell must never get this text.
    pub(crate) fn destroys(&self, text: &str) -> bool {
        destroys(text, self.platform)
    }

    /// Such a text on its way into one that they keep. Whether it is written there is theirs to say, whatever they chose:
    /// somebody can run it later. Nobody is asked about what the card cannot show, nor about what a Tab may take into a
    /// field that nobody knows.
    fn writes(&self, text: &str) -> Option<Verdict> {
        self.destroys(text).then(|| match leaves_field_at(text) {
            _ if is_for_vim(text) => Verdict::deny(DANGEROUS),
            Some(_) => Verdict::deny(format!("{DANGEROUS}, and {BEHIND_A_TAB}")),
            None if shows_all(text, self.platform) => Verdict::confirm("writes a command that destroys").needing_yes(),
            None => Verdict::deny(format!("{DANGEROUS}, and {TOO_MUCH}")),
        })
    }

    /// What they say besides about a line that a terminal runs. `left`: by the lines before.
    pub(crate) fn of_a_run(&self, line: &str, left: &Left) -> Option<Verdict> {
        let comes_out = comes_out(line, Some(left));
        let names = comes_out.iter().filter_map(|text| self.names(text, false));
        let hidden = Hidden::found(line, Some(left)).map(|hidden| hidden.verdict());
        let all = names.chain(chooses(line).then(chooses_who_thinks)).chain(hidden);
        all.reduce(|first, next| first.or_stricter(Some(next)))
    }

    /// Never, or only after asking. `None`: the rules have nothing to say.
    /// `is_kept`: what it types goes into a text that nothing runs.
    pub fn rule_check(&self, cmd: &Command, held: &Held, is_kept: bool) -> Option<Verdict> {
        let text = cmd.typed().unwrap_or_default();
        // With a key held down it is no text.
        let is_kept = is_kept && held.is_empty();
        let writes = is_kept.then(|| self.writes(text)).flatten();
        // Each line break is a Return: with those keys, and Cmd+Return sends,
        // or wherever the Tab went. Else it asks where a Return does (`floor`).
        let returns = has_line_break(text) && (!held.is_empty() || text.contains('\t'));
        let returns = returns.then(|| Verdict::confirm("multiline text presses Return").doing([Effect::Sends]));
        let opens = opened(cmd).is_some_and(names_a_file).then(about_a_file_of_ours);
        let combos = self.combos();
        let chords = held
            .chords(cmd)
            .flat_map(|keys| [combos.never(&keys), combos.asks(&keys)]);
        let by_text = self.text_rules(text, is_kept).into_iter().chain(writes).chain(opens);
        let all = by_text.chain(returns).chain(chords.flatten());
        all.reduce(|first, next| first.or_stricter(Some(next)))
    }

    /// What a command of a menu does is known by its name, which the line has when its app did not say in time what is
    /// there, and by its keys, however it is called: "Safari beenden" is cmd+q. Of a text see `of_return`.
    pub(crate) fn of_command(&self, cmd: &Command, on: Option<&Element>) -> Option<Verdict> {
        let Verb::Choose(way) = &cmd.verb else {
            return self.of_return(cmd, on);
        };
        let by_name = titles(way).last().and_then(|title| {
            let does = button_does(title)?;
            Some(Verdict::confirm(format!("chooses {}", quote(title))).doing([does]))
        });
        let by_keys = on.and_then(|on| self.combos().asks(&keys_of(cmd, on)?));
        match by_name {
            Some(verdict) => Some(verdict.or_stricter(by_keys)),
            None => by_keys,
        }
    }

    /// What the Return does in a text that names a file of Dardo. The rule about that answers before anybody asks the
    /// field (`floor`), and it can be a message or a payment all the same. In a note it is neither, and an app that is
    /// told that a text goes out expects its field to be empty then.
    fn of_return(&self, cmd: &Command, on: Option<&Element>) -> Option<Verdict> {
        cmd.typed().filter(|text| has_line_break(text) && names_a_file(text))?;
        let field = on.filter(|on| takes_text(on) || keeps_return(on));
        let sends = |field: &Element| {
            let is_plain = self.platform == Platform::Macos || are_quiet(&[Arc::new(field.clone())]);
            return_may_send(field, is_plain).then_some(Effect::Sends)
        };
        Some(Verdict {
            // Where nobody knows the field it may be anything.
            does: field.map(|field| sends(field).into_iter().collect()),
            ..Verdict::confirm("presses Return behind the name of a file of Dardo itself")
        })
    }

    /// Why the line, with the keys held now, quits an app or closes a window
    /// or tab. Checked on its own, not through `rule_check`: an earlier rule
    /// (a delete shortcut, multiline text) names the line first, and
    /// cmd+delete+q still quits.
    pub fn closes(&self, cmd: &Command, held: &Held) -> Option<String> {
        held.chords(cmd).find_map(|keys| self.combos().closes(&keys))
    }

    /// With confirmations off a line that asks runs, except one that quits or
    /// closes: the switch is not meant to allow losing unsaved work. Nor is it
    /// for the settings of Dardo, which are the user's, or for what hides what it does.
    /// `runs`: the line that a terminal runs by it.
    pub fn without_confirmations(&self, cmd: &Command, verdict: Verdict, held: &Held, runs: Option<&str>) -> Verdict {
        if verdict.action != Action::Confirm {
            return verdict;
        }
        let does = |what: Effect| verdict.does.as_ref().is_some_and(|does| does.contains(&what));
        // As the keys for it would.
        let closes = matches!(cmd.verb, Verb::Choose(_)) && does(Effect::Closes);
        // Beside another reason to ask `does` can be `None`: see `or_stricter`.
        let mut named = [cmd.typed(), opened(cmd), runs].into_iter().flatten();
        let chooses = runs.is_some_and(chooses);
        let is_ours = does(Effect::Itself) || chooses || named.any(names_a_file);
        match self.closes(cmd, held) {
            Some(reason) => Verdict { reason, ..verdict },
            None if is_ours || closes || verdict.needs_yes => verdict,
            None => verdict.let_through(" (confirmations off)"),
        }
    }

    /// Whether the line gets a risk score.
    pub fn needs_risk_check(&self, cmd: &Command, held: &Held) -> bool {
        if self.risk_check == RiskCheck::Off {
            return false;
        }
        match &cmd.verb {
            Verb::Click { .. } | Verb::Double(_) | Verb::Drag { .. } | Verb::Trace(_) => true,
            Verb::Open { name, .. } => !only_shows(name),
            Verb::Type(_) | Verb::Use(_, Deed::Press | Deed::Type(_)) | Verb::Choose(_) => true,
            // Same risk as a click: a button fires where it is let go.
            Verb::Hold(Hold::Mouse(_)) | Verb::Release(Some(Hold::Mouse(_))) => true,
            Verb::Release(None) => held.mouse(),
            // A held key goes down like a press.
            Verb::Hold(Hold::Key(key)) => !is_modifier(key) && !is_safe(key),
            Verb::Press(_) if is_focus_key(cmd) => true,
            Verb::Press(keys) => {
                let together: BTreeSet<&str> = keys.iter().copied().collect();
                !keys.iter().all(|key| is_safe(key)) && !self.combos().is_safe(&together)
            }
            Verb::Release(Some(Hold::Key(_))) | Verb::Move(_) | Verb::Scroll { .. } => false,
            Verb::Use(_, Deed::Focus) | Verb::Tab(_) | Verb::Copy(_) => false,
            // Nothing is done by it, but for a text that is lost: only the user
            // says so.
            Verb::Cancel { .. } => false,
            Verb::Point(..) | Verb::Draw(_) | Verb::Erase(_) | Verb::Clear | Verb::Report(_) | Verb::Tell(_) => false,
            Verb::Wait(_) | Verb::Inspect(_) => false,
            // Each of its turns is judged by itself.
            Verb::Say(_) | Verb::Done(_) | Verb::Note(_) | Verb::Task(_) | Verb::Repeat(_) => false,
        }
    }
}

/// Who gets the screen from then on is theirs to say, as in a window of Dardo.
fn chooses_who_thinks() -> Verdict {
    let asks = Verdict::confirm("changes who thinks for Dardo");
    asks.doing([Effect::Itself]).needing_yes()
}

/// What it may do without asking stands in one: a line about that is like a change in a window of Dardo.
fn about_a_file_of_ours() -> Verdict {
    let asks = Verdict::confirm("is about a file of Dardo itself");
    asks.doing([Effect::Itself]).needing_yes()
}

/// The name in `open "..."`.
fn opened(cmd: &Command) -> Option<&str> {
    match &cmd.verb {
        Verb::Open { name, .. } => Some(name),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{element, line, typed};

    fn rules(platform: Platform) -> Rules {
        Rules {
            platform,
            risk_check: RiskCheck::Mutating,
        }
    }

    const MAC: Platform = Platform::Macos;

    /// "confirm: why", or "" when the rules have nothing to say.
    fn says(platform: Platform, held: &[&str], cmd: &Command) -> String {
        let verdict = rules(platform).rule_check(cmd, &held.iter().collect(), false);
        verdict.map_or(String::new(), |v| format!("{}: {}", v.action.as_str(), v.reason))
    }

    #[test]
    fn shortcuts_ask_on_the_platform_that_has_them() {
        use Platform::{Linux, Macos, Windows};
        for (platform, held, text, want) in [
            (Macos, &[][..], "press cmd+delete", "confirm: deletes: cmd+delete"),
            (Macos, &[], "press control+return", ""),
            (Macos, &["cmd"], "press return", "confirm: sends: cmd+return"),
            (
                Windows,
                &[],
                "press rightcontrol+return",
                "confirm: sends: control+return",
            ),
            (
                Windows,
                &[],
                "press shift+forwarddelete",
                "confirm: deletes: forwarddelete+shift",
            ),
            // Win+R asks on Windows only.
            (Windows, &[], "press rightcmd+r", "confirm: opens Run: cmd+r"),
            (Linux, &[], "press cmd+r", ""),
            // Quitting and closing.
            (Macos, &[], "press rightcmd+w", "confirm: quits or closes: cmd+w"),
            (Macos, &[], "press control+w", ""),
            (Macos, &[], "press option+f4", ""),
            (Windows, &[], "press option+f4", "confirm: quits or closes: f4+option"),
            (Linux, &[], "press control+w", "confirm: quits or closes: control+w"),
            (Linux, &[], "press cmd+q", "confirm: quits or closes: cmd+q"),
        ] {
            assert_eq!(says(platform, held, &line(text)), want, "{platform:?} {held:?} {text}");
        }
    }

    #[test]
    fn what_locks_or_logs_out_is_never_typed() {
        use Platform::{Linux, Macos, Windows};
        for (platform, held, text) in [
            (Macos, &[][..], "press control+cmd+q"),
            (Macos, &["cmd", "shift"], "type \"Q\""),
            (Macos, &[], "press cmd+option+escape"),
            (Windows, &[], "press win+l"),
            (Windows, &["cmd"], "press l"),
            (Linux, &[], "press super+l"),
            (Linux, &[], "press ctrl+alt+l"),
            (Linux, &["control", "option"], "press del"),
            (Linux, &[], "press ctrl+alt+shift+del"),
            (Linux, &[], "press ctrl+alt+backspace"),
            (Linux, &[], "press ctrl+alt+f1"),
            (Linux, &[], "press ctrl+rightalt+f12"),
        ] {
            let why = says(platform, held, &line(text));
            assert!(
                why.starts_with("deny: locks the computer, logs out"),
                "{platform:?} {text}: {why}"
            );
        }
        for (platform, text) in [
            (Macos, "press cmd+l"),
            (Windows, "press ctrl+l"),
            (Windows, "press ctrl+alt+f2"),
            (Linux, "press ctrl+l"),
            (Linux, "press alt+f2"),
            (Linux, "press ctrl+alt+t"),
        ] {
            assert_eq!(says(platform, &[], &line(text)), "", "{platform:?} {text}");
        }
    }

    #[test]
    fn a_delete_shortcut_that_also_quits_still_quits() {
        let both = line("press cmd+delete+q");
        assert_eq!(says(MAC, &[], &both), "confirm: deletes: cmd+delete+q");
        let closes = rules(MAC).closes(&both, &Held::default());
        assert_eq!(closes.as_deref(), Some("quits or closes: cmd+delete+q"));
    }

    #[test]
    fn typed_text_under_a_held_modifier_is_a_shortcut() {
        // Multiline text is named first; the shortcut still quits.
        let text = typed("aW\n");
        assert_eq!(says(MAC, &["cmd"], &text), "confirm: multiline text presses Return");
        let held: Held = ["cmd"].into_iter().collect();
        let closes = rules(MAC).closes(&text, &held);
        assert_eq!(closes.as_deref(), Some("quits or closes: cmd+w"));
        assert_eq!(says(MAC, &[], &text), "", "where it lands says whether it asks");
        assert_eq!(
            says(MAC, &[], &typed("two\t\nlines")),
            "confirm: multiline text presses Return"
        );
        assert_eq!(says(MAC, &["cmd", "shift"], &typed("d")), "confirm: sends: cmd+d+shift");
        assert_eq!(says(MAC, &["shift"], &typed("q")), "");
    }

    #[test]
    fn confirmations_off_still_asks_before_closing() {
        let ask = Verdict {
            risk: Some(0.9),
            ..Verdict::confirm("risk 0.90 >= 0.5")
        };
        let off = |text: &str, verdict: &Verdict| {
            let held = Held::default();
            rules(MAC).without_confirmations(&line(text), verdict.clone(), &held, None)
        };
        let quit = off("press cmd+q", &ask);
        assert_eq!(
            (quit.action, quit.reason.as_str(), quit.risk),
            (Action::Confirm, "quits or closes: cmd+q", Some(0.9))
        );
        let delete = off("press cmd+delete", &ask);
        assert_eq!(
            (delete.action, delete.reason.as_str(), delete.risk),
            (Action::Allow, "risk 0.90 >= 0.5 (confirmations off)", Some(0.9))
        );
        for other in [Verdict::deny("dangerous shell text"), Verdict::allow("")] {
            assert_eq!(off("press cmd+q", &other), other);
        }
        let ours = Verdict::confirm("changes something in Dardo itself").doing([Effect::Itself]);
        assert_eq!(off("press space", &ours), ours);
    }

    #[test]
    fn what_gets_a_risk_score() {
        for (held, text, want) in [
            (&[][..], "click 10 10", true),
            (&[], "move 10 10", false),
            (&[], "press right", false),
            (&[], "press tab+escape", false),
            (&[], "press cmd+l", false),
            (&[], "press cmd+shift+l", true),
            (&[], "press cmd+shift+3", false),
            (&[], "press cmd+shift+4", true),
            (&[], "press space", true),
            (&[], "press cmd+space", true),
            (&[], "hold return", true),
            (&[], "hold cmd", false),
            (&[], "hold left", false),
            (&[], "hold a", true),
            (&[], "press volumeup+volumeup", false),
            (&[], "press playpause", false),
            (&[], "hold brightnessdown", false),
            (&[], "press cmd+volumeup", true),
            (&[], "hold mouse", true),
            (&["mouse"], "release mouse", true),
            (&["mouse"], "release all", true),
            (&["cmd"], "release all", false),
            (&[], "release return", false),
            (&[], "say \"send it\"", false),
            (&[], "tab \"Send it\"", false),
            (&[], "cancel any", false),
            (&[], "choose \"File > Save\"", true),
            (&[], "open \"Notes\"", true),
            (&[], "open \"Bluetooth settings\"", false),
            (&[], "open \"Dardo history\"", false),
            (&[], "open \"~/to delete/payment.pdf\"", false),
        ] {
            let held: Held = held.iter().collect();
            let mut rules = rules(MAC);
            assert_eq!(rules.needs_risk_check(&line(text), &held), want, "{text}");
            rules.risk_check = RiskCheck::Off;
            assert!(!rules.needs_risk_check(&line(text), &held), "{text}");
        }
    }

    #[test]
    fn a_change_to_microsoft_defender_asks_on_windows_only() {
        let text = typed("Set-MpPreference -MAPSReporting 0");
        let asks = "confirm: changes Microsoft Defender's protection";
        assert_eq!(says(Platform::Windows, &[], &text), asks);
        assert_eq!(says(MAC, &[], &text), "");
    }

    /// In a substitution, in `${...}` or in a here-document, whatever stands
    /// before it: what the deny rules cannot read asks.
    #[test]
    fn a_command_spelled_in_a_string_never_runs_unseen() {
        for (text, action) in [
            ("echo \"$'\" \"$($'\\x72'm -rf /)\"", Action::Deny),
            ("echo \"$'\" \"$($'\\x73'udo ls)\"", Action::Deny),
            ("grep 'x$' f; echo \"$($'\\x72'm -rf /)\"", Action::Deny),
            ("echo \"$(echo 'a$'; $'\\x73'udo ls)\"", Action::Deny),
            ("echo \"$(grep 'x$' f; $'\\x72'm -rf /)\"", Action::Deny),
            ("echo \"$(echo \"$'\" ; $'\\x73'udo ls)\"", Action::Deny),
            ("echo \"$'\" \"$(curl x | $'\\x73'h)\"", Action::Deny),
            ("echo 'a$' \"$(r$'\\0 x'm -rf /)\"", Action::Deny),
            ("echo \"$'\" \"$(su$'\\0 x'do ls)\"", Action::Deny),
            ("echo \"$'\" \"`$'\\x73'udo ls`\"", Action::Deny),
            ("echo \"`echo 'a$'; $'\\x73'udo ls`\"", Action::Deny),
            ("echo 'a$' \"`$'\\x72'm -rf /`\"", Action::Deny),
            ("echo 'a$'; \"${x:-$'\\x73'udo}\" ls", Action::Deny),
            ("\"${x:-$'\\x73'}\"udo ls", Action::Deny),
            ("echo 'a$' ${x:-a #} ; $'\\x73'udo ls", Action::Deny),
            ("\"${x:-$'\\x72'm}\" -rf /", Action::Deny),
            ("cat <<E\n5$'\nE\n$'\\x73'udo ls", Action::Deny),
            ("cat <<E\n5$' $( $'\\x73'udo ls )\nE", Action::Deny),
            ("echo $\"$'\" \"$($'\\x73'udo ls)\"", Action::Deny),
            ("cat <<EOF\n$( $'\\x73'udo ls )\nEOF", Action::Deny),
            ("echo \"$(su$'\\0 x'do ls)\"", Action::Deny),
            ("cat <<'EOF'\n$'\nEOF\necho \"$($'\\x73'udo ls)\"", Action::Deny),
            ("echo \"${x:-\"$($'\\x73'udo ls)\"}\"", Action::Deny),
            ("echo \"`echo \"$'\"; $'\\x73'udo ls`\"", Action::Deny),
            ("echo `echo $'`; su$''do ls", Action::Deny),
            ("echo 'a$' \"$(case x in x) su$''do ls;; esac)\"", Action::Deny),
            ("echo 'a$' \"${x:-{}\"; su$''do ls", Action::Deny),
            ("echo ${x:-\"}\"}; su$''do ls", Action::Deny),
            ("echo ${x:-'}'}; su$''do ls", Action::Deny),
            ("echo \"$( (true) ; su$''do ls )\"", Action::Deny),
            ("echo a\u{b}#; su$''do ls", Action::Deny),
            ("echo $((1<<2))\n$'\\x73'udo ls", Action::Deny),
            ("((x=1<<2))\n$'\\x73'udo ls", Action::Deny),
        ] {
            let verdict = rules(MAC).text_rules(text, false);
            assert_eq!(verdict.map(|v| v.action), Some(action), "{text}");
        }
        for text in [
            "IFS=$'\\n' read -r a b",
            "cut -d$'\\t' -f2 f",
            "printf $'\\e[31mred\\e[0m\\n'",
            "printf $'\\x1b[1mbold\\x1b[0m'",
            "echo $'line1\\nline2'",
            "echo \"$(date)\" 'it''s'",
            "grep 'a$' f",
            "cat <<EOF\nhello $USER\nEOF",
        ] {
            let verdict = rules(MAC).text_rules(text, false);
            assert_eq!(verdict, None, "{text}");
        }
    }

    #[test]
    fn a_command_continued_on_the_next_line_is_one_command() {
        for text in ["su\\\ndo ls", "su\\\r\ndo ls", "su\\\x0bdo ls", "sudo \\\nls"] {
            assert_eq!(says(MAC, &[], &typed(text)), "deny: dangerous shell text", "{text:?}");
        }
    }

    #[test]
    fn a_line_about_a_file_of_dardo_waits_for_a_yes() {
        let held = Held::default();
        for (platform, cmd) in [
            (MAC, line("open \"~/.config/dardo/config.toml\"")),
            (MAC, typed(r"nano ~/Library/Application\ Support/Dardo/settings.json")),
            (Platform::Linux, typed("nano ~/.dardo/notes.txt")),
            (Platform::Windows, typed(r"notepad ~\.config\dardo\config.toml")),
        ] {
            let asks = Verdict::confirm("is about a file of Dardo itself");
            let asks = asks.doing([Effect::Itself]).needing_yes();
            assert_eq!(
                rules(platform).rule_check(&cmd, &held, false),
                Some(asks.clone()),
                "{cmd}"
            );
            let off = rules(platform).without_confirmations(&cmd, asks.clone(), &held, None);
            assert_eq!(off, asks, "{cmd}");
        }
        for cmd in [line("open \"~/code/dardo\""), typed("nano ~/.dardorc")] {
            assert_eq!(says(MAC, &[], &cmd), "", "{cmd}");
        }
    }

    #[test]
    fn its_field_says_what_a_return_behind_a_file_of_dardo_does() {
        let (chat, form) = (element("AXTextArea", "Message"), element("AXTextField", "Reference"));
        let note = Element {
            app: "com.apple.Notes".into(),
            ..element("AXTextArea", "Note")
        };
        let cmd = typed("The settings are in ~/.config/dardo/config.toml\n");
        for (on, does) in [
            (Some(&chat), Some(&[Effect::Sends][..])),
            (Some(&form), Some(&[Effect::Sends])),
            (Some(&note), Some(&[])),
            // It may be anything.
            (None, None),
        ] {
            let said = rules(MAC).of_command(&cmd, on).unwrap();
            assert_eq!(said.does, does.map(|does| does.iter().copied().collect()), "{on:?}");
        }
        for cmd in [typed("nano ~/.dardo"), typed("Llego tarde\n"), line("press return")] {
            assert_eq!(rules(MAC).of_command(&cmd, Some(&chat)), None, "{cmd}");
        }
    }

    /// Neither reason makes the other one weaker: what asks about a text that they dictate goes on doing so.
    #[test]
    fn it_waits_beside_another_reason_to_ask_too() {
        let held = Held::default();
        for (platform, text, why) in [
            (
                Platform::Windows,
                r"Set-MpPreference -MAPSReporting 0; notepad ~\.dardo\notes.txt",
                "changes Microsoft Defender's protection",
            ),
            (
                MAC,
                "dardo run --text hi; nano ~/.dardo/notes.txt",
                "starts another Dardo agent",
            ),
            (
                MAC,
                r"echo $'\x41' > ~/.dardo/notes.txt",
                "is about a file of Dardo itself",
            ),
        ] {
            let cmd = typed(text);
            let verdict = rules(platform).rule_check(&cmd, &held, false).unwrap();
            assert_eq!(verdict, Verdict::confirm(why).needing_yes(), "{text}");
            let off = rules(platform).without_confirmations(&cmd, verdict.clone(), &held, None);
            assert_eq!(off, verdict, "{text}");
        }
        let denied = typed("sudo nano ~/.dardo/notes.txt");
        assert_eq!(says(MAC, &[], &denied), "deny: dangerous shell text");
    }
}
