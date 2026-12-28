//! Which cards some words name. No model is asked, because it is looked up while they wait for an answer.

use std::cmp::Reverse;

use dardo_kernel::config::{Book, Card};
use dardo_lines::sounds;
use dardo_text::text::lower;
use dardo_text::unicode::nfkc;

use crate::name::names;

/// What more of them say is no longer about these words.
const MOST: usize = 3;
/// Letters from here on have no space between their words, or not everybody writes the same ones.
const RUN_ON: char = '\u{2E80}';

/// The longest name first, and otherwise in the order of their file.
pub fn fits<'b>(book: &'b Book, said: &str) -> Vec<&'b Card> {
    let said = Said {
        // "Al" is somebody, too.
        words: [sounds::of_a_name(said), sounds::all(said)],
        run_on: run_on(said),
    };
    let found = book.cards.iter().filter_map(|card| {
        let lengths = names(card).filter_map(|name| said.names(name));
        Some((lengths.max()?, card))
    });
    let mut found: Vec<(usize, &Card)> = found.collect();
    found.sort_by_key(|(length, _)| Reverse(*length));
    found.into_iter().take(MOST).map(|(_, card)| card).collect()
}

struct Said {
    /// Without the small ones, and with them.
    words: [Vec<String>; 2],
    run_on: String,
}

impl Said {
    /// How long it is, when it stands in there whole.
    fn names(&self, name: &str) -> Option<usize> {
        if name.chars().any(|c| c >= RUN_ON) {
            let name = run_on(name);
            return (!name.is_empty() && self.run_on.contains(&name)).then(|| name.chars().count());
        }
        let name = sounds::of_a_name(name);
        let is_in = |said: &Vec<String>| said.windows(name.len()).any(|words| words == name);
        let is_named = !name.is_empty() && self.words.iter().any(is_in);
        is_named.then(|| name.iter().map(|word| word.chars().count()).sum())
    }
}

fn run_on(text: &str) -> String {
    let text = lower(&nfkc(text));
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card on each line: its name, and then what else it is called.
    fn book(cards: &str) -> Book {
        let cards = cards.lines().map(|line| {
            let mut names = line.split(" · ").map(str::to_owned);
            Card {
                name: names.next().unwrap(),
                also: names.collect(),
                ..Card::default()
            }
        });
        Book {
            sentences: vec![],
            cards: cards.collect(),
        }
    }

    fn named<'b>(book: &'b Book, said: &str) -> Vec<&'b str> {
        fits(book, said).into_iter().map(|card| card.name.as_str()).collect()
    }

    const CARDS: &str = "\
Marta Soler · Marta · mi socia
Iker Zubiri · Iker · el diseñador
Nuria Pons · Nuria · la gestora · mi gestora
Lucía Ferrer · Lucía · mi hermana
Tom Baker · Tom · el inversor
Lince · la app de fotos · la tienda de fotos
Molino · el molino · la web del molino
Faro · el faro · el podcast
Brújula · brujula · la memoria de la empresa
Taller · el taller · la oficina nueva
Tarjeta azul · la azul · la del estudio
Tarjeta verde · la verde · la personal · la mía
Correo del estudio · el correo del trabajo · la cuenta del estudio
Correo personal · mi correo · la cuenta personal
Dirección de casa · mi dirección · mi código postal · el código postal
Teléfono inglés · mi número inglés · el número de Londres
La terminal · terminal · la consola
Mensajes · escribe un mensaje · contesta";

    #[test]
    fn what_they_say_names_a_card() {
        let book = book(CARDS);
        for (said, cards) in [
            ("Dile a Marta que llego tarde", &["Marta Soler"][..]),
            ("Mándale esto a mi socia", &["Marta Soler"]),
            ("Pásaselo a Iquer para que lo vea", &["Iker Zubiri"]),
            (
                "Escribe a la gestora y dile que mañana le mando los papeles",
                &["Nuria Pons"],
            ),
            ("Contesta a Tom que sí, que el jueves", &["Mensajes", "Tom Baker"]),
            ("Abre una terminal en la carpeta de linse", &["La terminal", "Lince"]),
            ("Resume la última sesión del molino", &["Molino"]),
            ("Busca los audios sin cortar del podcast", &["Faro"]),
            ("Dile que cambie la portada de la tienda de fotos", &["Lince"]),
            (
                "Mira en la memoria de la empresa lo que hablamos con ellos",
                &["Brújula"],
            ),
            ("Compra el dominio con la tarjeta del estudio", &["Tarjeta azul"]),
            ("Pide una pizza y paga con la verde", &["Tarjeta verde"]),
            (
                "Regístrate aquí con la cuenta del estudio",
                &["Correo del estudio", "Tarjeta azul"],
            ),
            ("Mira en mi correo a qué hora sale el vuelo", &["Correo personal"]),
            ("Pon mi código postal", &["Dirección de casa"]),
            ("Pon mi número inglés", &["Teléfono inglés"]),
        ] {
            assert_eq!(named(&book, said), cards, "{said}");
        }
    }

    #[test]
    fn what_they_say_every_day_names_none() {
        let book = book(CARDS);
        for said in [
            "Baja un poco",
            "Cierra esta pestaña",
            "Abre los ajustes del Mac",
            "Sube el volumen",
            "Selecciona todo y cópialo",
            "Explícame qué hace este botón",
            "Vete a la tercera pestaña",
            "Pon la ventana a pantalla completa",
            "Busca un restaurante japonés cerca",
            "Léeme este párrafo",
            "Borra la última frase",
            "Traduce esto al inglés",
            "Dile que sí",
            "Pregúntale cómo va",
            "Abre el calendario",
            "¿Qué tiempo hace mañana?",
            "Quita el filtro",
            "Ponlo en negrita",
            "Enséñame la siguiente",
            "Descarga el archivo",
            "",
            "Compra unos faros",
        ] {
            assert_eq!(named(&book, said), [""; 0], "{said}");
        }
    }

    #[test]
    fn in_any_script_and_whatever_a_name_is() {
        let book = book("東京 · とうきょう\nΕλένη · η αδελφή μου\nسارة · أختي\nAl\nRoom 100\nJosé Ángel\nC#\n🏠 · 🏡");
        for (said, cards) in [
            ("明日東京に行く", &["東京"][..]),
            ("とうきょうの天気", &["東京"]),
            ("Γράψε στην Ελενη ότι αργώ", &["Ελένη"]),
            ("اكتب إلى سارة أنني سأتأخر", &["سارة"]),
            ("write to Al", &["Al"]),
            ("write to all of them", &[]),
            ("book room 100 for ten", &["Room 100"]),
            ("book room 10 for a hundred", &[]),
            ("llama a jose angel", &["José Ángel"]),
            ("llama a José", &[]),
        ] {
            assert_eq!(named(&book, said), cards, "{said}");
        }
    }

    /// They read it in seconds, and a model reads them all.
    #[test]
    fn only_a_few_and_the_longest_name_first() {
        let book = book("Ana\nNora\nTheo\nThe band · Ada and Theo\nAda");
        assert_eq!(
            named(&book, "Is Ana with Nora, or Ada and Theo?"),
            ["The band", "Nora", "Ana"]
        );
    }
}
