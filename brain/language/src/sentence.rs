//! A text with gaps, as its language has it, and how they are filled in.

/// One after another these are the text.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Part {
    Words(&'static str),
    /// The one of this number, of all that is given.
    Gap(usize),
    /// What is drawn there, such as keys.
    Drawn,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Sentence {
    /// Where nothing is there to be filled in, or none to be counted. `None`: it is the same
    /// text then.
    pub none: Option<&'static [Part]>,
    /// One for each form that a word has after a number, or one alone.
    pub forms: &'static [&'static [Part]],
    /// Which of them a number has.
    pub form: fn(u64) -> usize,
}

impl Sentence {
    pub fn whole(&self) -> &'static [Part] {
        self.forms[self.forms.len() - 1]
    }

    pub fn whole_if(&self, is_there: bool) -> &'static [Part] {
        self.none.filter(|_| !is_there).unwrap_or(self.whole())
    }

    pub fn after(&self, number: u64) -> &'static [Part] {
        let none = self.none.filter(|_| number == 0);
        let form = self.forms.get((self.form)(number)).copied();
        none.or(form).unwrap_or(self.whole())
    }
}

pub(crate) fn filled(parts: &[Part], gaps: &[&str]) -> String {
    let parts = parts.iter().map(|part| match part {
        Part::Words(words) => *words,
        Part::Gap(number) => gaps[*number],
        Part::Drawn => "",
    });
    parts.collect()
}

/// What is before the part that is drawn, and what is after it.
pub(crate) fn around(parts: &[Part], gaps: &[&str]) -> [String; 2] {
    let mut halves = parts.split(|part| matches!(part, Part::Drawn));
    [halves.next(), halves.next()].map(|half| filled(half.unwrap_or_default(), gaps))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEPS: Sentence = Sentence {
        none: Some(&[Part::Words("no steps")]),
        forms: &[
            &[Part::Gap(0), Part::Words(" step of "), Part::Gap(1)],
            &[Part::Gap(0), Part::Words(" steps of "), Part::Gap(1)],
        ],
        form: |number| usize::from(number != 1),
    };

    #[test]
    fn a_number_says_which_form_it_is() {
        let steps = |number: u64| filled(STEPS.after(number), &[&number.to_string(), "Ana"]);
        assert_eq!([0, 1, 2].map(steps), ["no steps", "1 step of Ana", "2 steps of Ana"]);
    }

    #[test]
    fn what_is_not_there_has_a_text_of_its_own() {
        assert_eq!(filled(STEPS.whole_if(false), &[]), "no steps");
        assert_eq!(filled(STEPS.whole_if(true), &["Some", "Ana"]), "Some steps of Ana");
        let always = Sentence { none: None, ..STEPS };
        assert_eq!(filled(always.whole_if(false), &["Some", "Ana"]), "Some steps of Ana");
    }

    #[test]
    fn what_is_drawn_is_between_two_halves() {
        let pressed = [Part::Words("Pressed "), Part::Drawn, Part::Words(" in "), Part::Gap(0)];
        assert_eq!(around(&pressed, &["Notes"]), ["Pressed ", " in Notes"]);
        assert_eq!(around(&pressed[..2], &[]), ["Pressed ", ""]);
    }
}
