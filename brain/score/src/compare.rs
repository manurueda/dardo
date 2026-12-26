//! Where two texts of plays differ first: the order, and what stands there in each of them. It is for whoever reads why a
//! test failed, and has to know whether that was on purpose.

/// So many lines of each are shown. More is in the text itself.
const SHOWN: usize = 6;
/// What the line begins with that names an order.
const ORDER: &str = "== ";

/// `None`: they are the same.
pub fn difference(old: &str, new: &str) -> Option<String> {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let same = old.iter().zip(&new).take_while(|(old, new)| old == new).count();
    if same == old.len() && same == new.len() {
        return None;
    }
    let goes_on = if same < new.len() { &new } else { &old };
    // That line itself can be the one that names it.
    let order = goes_on[..=same].iter().rfind(|line| line.starts_with(ORDER));
    let order = order.copied().unwrap_or_default();
    let shown = |lines: &[&str], what: &str| {
        let lines = &lines[same..];
        let lines = lines.iter().take(SHOWN).map(|line| format!("\n{what} {line}"));
        match lines.len() {
            0 => format!("\n{what} (nothing more)"),
            _ => lines.collect(),
        }
    };
    Some(format!("{order}{}{}", shown(&old, "old |"), shown(&new, "new |")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "\
== opens-it
     0 they say \"Open the mail\"
  1020 quiet
  1170 asks Live (9 letters of instructions 5f0c, 1 picture)
       | [the user said] Open the mail
== reads-it
     0 they say \"Read it\"
  2570 runs click 20 40: ok
";

    fn told(from: &str, to: &str) -> Option<String> {
        difference(OLD, &OLD.replace(from, to))
    }

    #[test]
    fn the_same_text_has_no_difference() {
        assert_eq!(told("mail", "mail"), None);
    }

    #[test]
    fn one_word_one_line_or_one_moment_is_found_with_its_order() {
        let expected = "\
== opens-it
old |        | [the user said] Open the mail
old | == reads-it
old |      0 they say \"Read it\"
old |   2570 runs click 20 40: ok
new |        | [the user said] Open a mail
new | == reads-it
new |      0 they say \"Read it\"
new |   2570 runs click 20 40: ok";
        assert_eq!(told("said] Open the", "said] Open a").as_deref(), Some(expected));
        for (from, to, first) in [
            ("click 20 40", "click 20 41", "\nnew |   2570 runs click 20 41: ok"),
            ("  2570 runs", "  2571 runs", "\nnew |   2571 runs click 20 40: ok"),
        ] {
            let told = told(from, to).unwrap();
            assert!(told.starts_with("== reads-it\nold |   2570 runs click 20 40: ok") && told.ends_with(first));
        }
    }

    #[test]
    fn an_order_more_or_less_is_found_too() {
        let last = OLD.find("== reads-it").unwrap();
        for (without, order) in [(&OLD[..last], "== reads-it"), ("", "== opens-it")] {
            let more = difference(without, OLD).unwrap();
            assert!(
                more.starts_with(&format!("{order}\nold | (nothing more)\nnew | {order}\n")),
                "{more}"
            );
            let less = difference(OLD, without).unwrap();
            assert!(less.starts_with(&format!("{order}\nold | {order}\n")), "{less}");
            assert!(less.ends_with("\nnew | (nothing more)"), "{less}");
        }
    }
}
