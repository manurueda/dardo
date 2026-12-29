//! Paints the card that asks whether a longer message may go out again and again into picture files, dark and light.
//! Nothing comes on the screen and nothing of the screen is in them.
//!
//! `cargo run -p dardo-stage --features testing --example messages -- <folder> [NAME]`
//!
//! `NAME`: only what begins like that.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    pictures::paint()
}

#[cfg(target_os = "macos")]
mod pictures {
    use std::time::{Duration, Instant};

    use dardo_language::Written;
    use dardo_protocol::{Label, ToSend};
    use dardo_stage::testing::{Film, FilmLooks};
    use dardo_stage::{Choices, PayWords, Stage, TextSize, shows_message};
    use dardo_system::{Point, Rect};

    const TWO: &str = "¿Cómo vas con la mudanza? Dime a qué hora llega el camión y voy para allá.";
    const MORE: &str = "Si prefieres que lo dejemos para el domingo, dímelo también y aviso a los demás.";
    const WORDS: PayWords = PayWords {
        say: [""; 3],
        no: "No",
        yes: "Sí",
        paid: "",
        cancelled: "Cancelado",
    };

    pub fn paint() -> std::io::Result<()> {
        let given: Vec<String> = std::env::args().skip(1).collect();
        let folder = given.first().expect("a folder");
        let only = given.get(1).map_or("", String::as_str);
        let texts = Written::of("es").expect("Spanish").texts();
        let says = &texts.repeats;
        let begins = |text: &str| ToSend {
            to: says.card_to("Marta"),
            app: "WhatsApp".into(),
            text: text.into(),
            how: vec![
                says.card_until_so("10 min", &texts.writing.quoted("Marta ha contestado")),
                says.card_asks_again(10),
            ],
            asks: says.card_asks.into(),
        };
        let four = format!("Hola, Marta. {TWO} {MORE}");
        let goes_on = ToSend {
            how: vec![says.card_sent(10)],
            asks: says.card_goes_on.into(),
            ..begins(TWO)
        };
        let all = [
            ("two", begins(TWO), None),
            ("four", begins(&four), None),
            ("goes-on", goes_on, None),
            ("yes", begins(TWO), Some((true, 0.45))),
            ("no", begins(TWO), Some((false, 0.9))),
        ];
        for (name, message, answer) in all {
            println!(
                "{name}: {}",
                if shows_message(&message) {
                    "all of it is there"
                } else {
                    "it is cut off"
                }
            );
            for (size, text_size) in [("", TextSize::Standard), ("-large", TextSize::ExtraLarge)] {
                for (look, is_dark) in [("dark", true), ("light", false)] {
                    let file = format!("{name}{size}-{look}");
                    if !file.starts_with(only) || !size.is_empty() && answer.is_some() {
                        continue;
                    }
                    let looks = FilmLooks {
                        is_dark,
                        text_size,
                        ..FilmLooks::default()
                    };
                    std::fs::write(format!("{folder}/{file}.png"), picture(message.clone(), answer, looks))?;
                }
            }
        }
        Ok(())
    }

    /// `answer`: what they say to it, and how many seconds ago.
    fn picture(message: ToSend, answer: Option<(bool, f64)>, looks: FilmLooks) -> Vec<u8> {
        let start = Instant::now();
        let choices = Choices {
            shown_in: Written::of("es"),
            text_size: looks.text_size,
            ..Choices::default()
        };
        let zoom = if looks.text_size == TextSize::Standard {
            1.0
        } else {
            1.5
        };
        // The smallest display there is, with the companion in the middle of its upper edge.
        let display = Rect::new(0.0, 0.0, 1024.0, 640.0);
        let (mut stage, scene) = Stage::new(choices, start);
        stage.preview(Point::new(40.0, 20.0), start);
        stage.label(Label::Asking, start);
        let half_an_hour = Duration::from_secs(1800);
        stage.ask_to_send((message, String::new()), WORDS, Some(half_an_hour), start);
        let mut film = Film::new((420.0 * zoom, 470.0 * zoom), display, 2.0, true, looks, start);
        let stands = 72;
        let more = answer.map_or(0, |(_, since)| (since * 60.0) as u32);
        for n in 0..=stands + more {
            let now = start + Duration::from_secs_f64(f64::from(n) / 60.0);
            if let Some((yes, _)) = answer.filter(|_| n == stands) {
                stage.answered(yes, now);
            }
            let shown = scene.borrow().clone();
            film.show(&shown, Point::new(1000.0, 600.0), now);
        }
        film.picture()
    }
}
