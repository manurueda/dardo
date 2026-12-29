//! A picture that they ask for: "draw me a giraffe". It is painted in the paint program in front, with its own brush and
//! bucket, and only a model that has just been told how writes that well. So the instructions say nothing of it, and
//! nobody else pays for that.

use crate::request::words;

/// How to paint one. It comes with the first request for a picture, and stays in the conversation.
pub const NOTE: &str = r#"[Dardo note] They want a picture, and look at the screen now: do not think it over, write the first line at once. You paint in the program that is open: click its brush, and then each line is a shape, from front to back:
click @"Brush"
draw "M540 430C560 400 620 400 640 430S620 500 590 500S520 460 540 430Z" fill=yellow
In quotes is the d of an SVG path, only in capitals (M L C S Q Z), so all numbers are pixels of the screenshot, whole ones. After a C go on with S, as above: no corner, and quick to write. A hand paints its outline as soon as the line is written. Only an open line has no fill; a letter is a shape as well, with its holes in the same line. What is hidden under a shape before it is left out by itself. Small shapes of one color share a line, each with its M.
Make it a drawing by a good illustrator, nearly as large as the white canvas, with a tenth of it free above and below, in smooth curves of few points, lively and full of character. An animal is seen from the side, in the middle of a lively stride, a leg lifted: first head, neck, body and near legs in one outline, then the far legs, the tail, the horns, the ear, a mane along the neck, patches of all shapes on it, a big eye, a smile. 10 to 12 lines. Then click its bucket, write pour, which fills each shape with the nearest color of the palette, and DONE, and no words. Where it has no brush take a pen, and where it has no bucket only write pour. If no such program is open, open one first and look."#;

/// What asks for one, as whole words in small letters without accents.
const ASKS: [&str; 9] = [
    // English
    "draw|sketch|doodle|paint me|paint a|paint an|drawing of|make a picture of|make me a picture of",
    // Spanish
    "dibuja|dibujas|dibujame|dibujanos|dibujes|dibujar|dibujarme|un dibujo|pintame|pinta un|pinta una|pintes",
    // French
    "dessine|dessines|dessinez|dessiner|un dessin",
    // German
    "zeichne|zeichnest|zeichnen|eine zeichnung|male mir|mal mir",
    // Italian
    "disegna|disegnami|disegnaci|disegnare|disegnarmi|un disegno",
    // Portuguese
    "desenha|desenhas|desenhe|desenhar|um desenho",
    // Dutch
    "teken|tekenen|een tekening",
    // Polish
    "narysuj|narysujesz|narysowac",
    // Greek
    "ζωγραφισε|ζωγραφισεις|σχεδιασε|σχεδιασεις|μια ζωγραφια",
];
/// The same anywhere in what they say: no space stands around it, or its marks tell it from another word.
const ASKS_ANYWHERE: [&str; 5] = [
    // Arabic
    "ارسم|ترسم",
    // Japanese
    "描い|描け|描く|絵を",
    // Korean
    "그려|그릴 수",
    // Chinese
    "画一|画个|画张|画只|画出|画画|帮我画|给我画|畫一|畫個|畫張|畫隻|畫出|畫畫|幫我畫|給我畫",
    // Vietnamese
    "vẽ ",
];

/// They want something drawn, as far as their words tell. "Draw the curtains" does as well, and costs no more than the
/// note.
pub fn is_asked_for(said: &str) -> bool {
    let apart = format!(" {} ", words(said).join(" "));
    let is_said = |asks: &&str| asks.split('|').any(|asks| apart.contains(&format!(" {asks} ")));
    let low = format!("{} ", said.to_lowercase());
    let runs_on = |asks: &&str| asks.split('|').any(|asks| low.contains(asks));
    ASKS.iter().any(|asks| is_said(&asks)) || ASKS_ANYWHERE.iter().any(|asks| runs_on(&asks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;

    #[test]
    fn a_picture_is_asked_for_in_every_language_of_the_ears() {
        let asks = "Dardo, draw me a giraffe|Can you draw how a volcano works?|sketch a bicycle|Paint me a cat|\
                    make me a picture of a house|I want a drawing of my cat|Dibújame una jirafa|¿Me dibujas un perro?|\
                    Hazme un dibujo de un volcán|Quiero que me dibujes un gato|píntame un barco|Dessine-moi un mouton|\
                    Tu peux me dessiner une girafe ?|Zeichne mir eine Giraffe|Mal mir ein Haus|Disegnami un gatto|\
                    Desenha-me uma girafa|Teken een giraf|Narysuj mi żyrafę|Ζωγράφισέ μου μια καμηλοπάρδαλη|\
                    ارسم لي زرافة|キリンの絵を描いて|キリンを描いてください|기린 그려 줘|画一只长颈鹿|幫我畫一隻長頸鹿|\
                    Vẽ cho tôi một con hươu cao cổ|Hãy vẽ";
        for said in asks.split('|') {
            assert!(is_asked_for(said), "{said}");
        }
    }

    #[test]
    fn nothing_else_brings_the_note() {
        let others = "|Open Paint|close the drawer|withdraw the offer|open the drawings folder|press Save|\
                      Ve al correo de Ana|abre el dibujo de Marta|eso pinta bien|haz captura|mal sehen|画面が暗い|播放动画|\
                      그러면 메일 열어 줘|về nhà|what does this page say?|put a hat on it";
        for said in others.split('|') {
            assert!(!is_asked_for(said), "{said}");
        }
    }

    #[test]
    fn every_line_of_the_note_is_a_command() {
        let lines = NOTE.lines().filter(|line| line.starts_with(char::is_lowercase));
        let read: Vec<Command> = lines.map(|line| Command::read(line).unwrap().unwrap()).collect();
        assert!(
            matches!(&read[..], [Command::Act(_), Command::Draw { fill: Some(_), .. }]),
            "{read:?}"
        );
        assert_eq!(Command::read("pour"), Some(Ok(Command::Pour)));
        // About as many tokens as a quarter of that.
        assert!(NOTE.len() < 1900, "{}", NOTE.len());
    }

    /// It is not made for one of them.
    #[test]
    fn the_note_names_no_program() {
        let low = NOTE.to_lowercase();
        assert!(
            !["js paint", "jspaint", "mspaint", "tldraw", "excalidraw", "preview"]
                .iter()
                .any(|name| low.contains(name))
        );
    }
}
