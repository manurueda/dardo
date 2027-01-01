//! What a page made a button and its browser calls a box, a picture or a text: `<div onclick>Delete</div>`.

use std::time::{Duration, Instant};

use dardo_console::plan::Mapping;
use dardo_lines::boxes::{self, App, Kind, Named};

use super::around::Said;
use super::roles::{ROLE_HEADING, has_state, is_secure, state};
use super::under::{Shown, is_a_control};
use super::{MAX_TEXT, NodeInfo, Source, role_of, some};

/// So many elements in a box are looked at for its texts.
const IN_A_BOX: usize = 24;
/// For all of these, however slow the app is: the brain waits for it.
const TIME: Duration = Duration::from_millis(400);

/// How wide a screen is on which a pixel is a point. Nobody says how dense one is: one of 4K shows all of it at twice
/// the size.
const WIDE: f64 = 1920.0;

/// Which of these [goes by the name of a button](boxes::name_of), and what that says. `near`: from the inside out.
pub fn name_of(src: &mut dyn Source, near: &[Said], window: &Shown, picture: &Mapping) -> Option<Named> {
    let dense = (picture.region[2] / WIDE).max(1.0);
    let kind = |info: &NodeInfo| match role_of(info) {
        "text" if info.role == ROLE_HEADING => Kind::Heading,
        "text" => Kind::Text,
        "row" | "cell" => Kind::Row,
        _ => Kind::Other,
    };
    let shown = |(_, info): &Said| boxes::Shown {
        kind: kind(info),
        size: window
            .place_of(info)
            .map(|[.., w, h]| [w, h].map(|side| f64::from(side) / dense)),
        // A text is called what is written in it.
        names: match role_of(info) {
            "text" => vec![info.description.clone()],
            _ => vec![info.name.clone(), info.description.clone()],
        },
    };
    boxes::name_of(&near.iter().map(shown).collect::<Vec<_>>(), &mut Asked { src, near })
}

struct Asked<'a> {
    src: &'a mut dyn Source,
    near: &'a [Said],
}

impl App for Asked<'_> {
    fn text(&mut self, nth: usize) -> Option<String> {
        written(self.src, &self.near[nth])
    }

    fn can_press(&mut self, nth: usize) -> bool {
        self.src.can_press(&self.near[nth].0)
    }

    fn texts(&mut self, nth: usize) -> Vec<String> {
        let mut texts = vec![];
        let mut left = vec![self.near[nth].clone()];
        let end = Instant::now() + TIME;
        for _ in 0..IN_A_BOX {
            let Some(part) = left.pop().filter(|_| Instant::now() < end) else {
                break;
            };
            let inside = self.src.children(&part.0).unwrap_or_default();
            let inside = inside.into_iter().take(IN_A_BOX).take_while(|_| Instant::now() < end);
            let known = |one| self.src.info(&one).ok().map(|info| (one, info));
            let inside: Vec<Said> = inside.filter_map(known).collect();
            // Chromium lists the texts in a box, and Firefox says them of the box itself.
            if !inside.iter().any(|(_, info)| role_of(info) == "text") {
                texts.extend(written(self.src, &part));
            }
            left.extend(inside.into_iter().filter(|(_, info)| !is_a_control(info)));
        }
        texts
    }
}

/// What is written there to be read. What somebody writes there is not looked at.
fn written(src: &mut dyn Source, (obj, info): &Said) -> Option<String> {
    if has_state(&info.states, state::EDITABLE) || is_secure(info.role, &info.role_name) {
        return None;
    }
    let name = some(&info.name).filter(|_| role_of(info) == "text");
    let text = name.or_else(|| info.has("Text").then(|| src.text(obj, MAX_TEXT)).flatten())?;
    // This letter stands for each element in the text.
    some(&text.replace('\u{fffc}', " "))
}
