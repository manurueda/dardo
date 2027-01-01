//! A picture that they ask for: "draw me a giraffe". It is painted in the paint program in front, with its own brush and
//! bucket, and only a model that has just been told how writes that well. So the instructions say nothing of it, and
//! nobody else pays for that.

use dardo_kernel::Frame;
use dardo_kernel::job::off_thread;
use dardo_kernel::model::Space;
use dardo_lines::Scale;
use dardo_painting::plain_areas;
use dardo_picture::Picture;

use crate::request::words;

/// What the numbers of the note count, and what they do for a model that counts on a grid.
const PIXELS: &str = "all numbers are pixels of the screenshot";
const GRID: &str = "all numbers are on the grid of the screenshot";

/// How to paint one. It comes with the first request for a picture, and stays in the conversation.
pub fn note(space: Space) -> String {
    match space {
        Space::Pixels => NOTE.into(),
        Space::Norm1000 => NOTE.replace(PIXELS, GRID),
    }
}

/// A model draws as far as it is told that the canvas goes, and a little farther, so one part in so many is kept back at
/// each side.
const AIR: i64 = 40;

/// Where the canvas may be. A model that is told so paints inside of it, and not beside it: what goes
/// beside is not drawn.
pub async fn areas(frame: &Frame, scale: Scale) -> Option<String> {
    let jpeg = frame.jpeg.clone();
    let areas = off_thread(move || Some(plain_areas(&Picture::from_jpeg(&jpeg).ok()?))).await?;
    let told = areas.iter().map(|(area, [red, green, blue])| {
        let (across, down) = (area.w / AIR, area.h / AIR);
        let (left, top) = scale.written((area.x + across, area.y + down));
        let (right, bottom) = scale.written((area.x + area.w - across, area.y + area.h - down));
        format!("x {left} to {right}, y {top} to {bottom} in #{red:02X}{green:02X}{blue:02X}")
    });
    let told: Vec<String> = told.collect();
    let says = "[Dardo note] The canvas is one of the plain parts of this screenshot, if it is there";
    (!told.is_empty()).then(|| format!("{says}: {}.", told.join("; ")))
}

const NOTE: &str = r#"[Dardo note] If it is a picture that they want, look at the screen now, do not think it over, write the first line at once and all of it in this reply. A mark on the screen, such as a circle around something, is no picture: that is for circle, arrow and label. You paint in the program that is open: click its brush, and then each line is a shape, from front to back:
click @"Brush"
draw "M540 430C560 400 620 400 640 430S620 500 590 500S520 460 540 430Z" fill=yellow
In quotes is the d of an SVG path, only in capitals (M L C S Q Z), so all numbers are pixels of the screenshot, whole ones. After a C go on with S, as above: no corner, and quick to write. A hand paints its outline as soon as the line is written. Only an open line has no fill; a letter is a shape as well, with its holes in the same line. What is hidden under a shape before it is left out by itself. Small shapes of one color share a line, each with its M.
Make it a drawing by a good illustrator, nearly as large as the canvas and inside of it, with a little air on every side, in smooth curves of few points, lively and full of character. An animal is seen from the side, in the middle of a lively stride, a leg lifted: first head, neck, body and near legs in one outline, then the far legs, the tail, the horns, the ear, a mane along the neck, patches of all shapes on it, a big eye, a smile. 10 to 12 lines. Then click its bucket, write pour, which fills each shape with the nearest color of the palette, and DONE, and no words. Where it has no brush take a pen, and where it has no bucket only write pour. If no such program is open, open one first and look."#;

/// What asks for one, as whole words in small letters without accents: also й is и there.
const ASKS: [&str; 22] = [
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
    // Catalan
    "dibuixa|dibuixam|dibuixar|dibuixes|un dibuix",
    // Czech and Slovak
    "nakresli|nakreslis|nakreslit|namaluj|namalovat",
    // Danish and Norwegian
    "tegn en|tegn et|tegn ei|tegn mig|tegn meg|tegne|en tegning",
    // Swedish
    "rita en|rita ett|rita at mig|kan du rita|en teckning",
    // Finnish
    "piirra|piirrat|piirtaa|piirtaisitko|piirros",
    // Croatian
    "nacrtaj|nacrtati|naslikaj",
    // Slovenian
    "narisi|narises|narisati|naslikaj",
    // Hungarian
    "rajzolj|rajzold|rajzolni|rajzolnal|egy rajzot",
    // Indonesian and Malay
    "gambarkan|menggambar|gambar seekor|gambar sebuah|lukiskan|lukis",
    // Romanian
    "deseneaza|desenezi|desenati|un desen",
    // Russian
    "нарисуи|нарисуите|нарисовать|нарисуешь",
    // Ukrainian
    "намалюи|намалюите|намалювати|намалюєш",
    // Turkish
    "ciz|cizer|cizin|cizebilir",
];

/// The same anywhere in what they say: no space stands around it, or its marks tell it from another
/// word. A space before it is the beginning of a word, or of what they say.
const ASKS_ANYWHERE: [&str; 18] = [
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
    // Hebrew
    "צייר|ציור של",
    // Thai
    " วาด|ช่วยวาด|ให้วาด|วาดรูป|วาดภาพ",
    // Hindi
    "चित्र बना|तस्वीर बना|ड्रॉइंग बना|ड्रा कर|ड्रॉ कर",
    // Marathi
    "चित्र काढ|रेखाट",
    // Bengali
    "আঁক|এঁকে",
    // Punjabi
    "ਚਿੱਤਰ ਬਣਾ|ਤਸਵੀਰ ਬਣਾ|ਡਰਾਇੰਗ ਬਣਾ",
    // Gujarati
    "ચિત્ર દોર|ચિત્ર બનાવ|દોરી આપ|દોરો",
    // Odia
    "ଆଙ୍କ|ଚିତ୍ର କର",
    // Tamil
    "வரைந்து|வரையவும்|வரையுங்கள்|படம் வரை",
    // Telugu
    "బొమ్మ గీ|బొమ్మ వేయ|గీయండి|గీసి ఇ",
    // Kannada
    "ಚಿತ್ರ ಬಿಡಿಸ|ಚಿತ್ರ ಬರೆ|ಚಿತ್ರಿಸ",
    // Malayalam
    "വരയ്ക്ക|വരച്ച",
    // Urdu
    "تصویر بنا|ڈرائنگ بنا|خاکہ بنا",
];

/// They want something drawn, as far as their words tell. "Draw the curtains" does as well, and costs no more than the
/// note.
pub fn is_asked_for(said: &str) -> bool {
    let apart = format!(" {} ", words(said).join(" "));
    let is_said = |asks: &&str| asks.split('|').any(|asks| apart.contains(&format!(" {asks} ")));
    let low = format!(" {} ", said.to_lowercase());
    let runs_on = |asks: &&str| asks.split('|').any(|asks| low.contains(asks));
    ASKS.iter().any(is_said) || ASKS_ANYWHERE.iter().any(runs_on)
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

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
    fn a_picture_is_asked_for_in_every_other_language_too() {
        let asks = "Dibuixa'm una girafa|Nakresli mi žirafu|Tegn en giraf|Tegn meg en sjiraff|Rita en giraff|\
                    Piirrä minulle kirahvi|Nacrtaj mi žirafu|Nariši mi žirafo|Rajzolj nekem egy zsiráfot|\
                    Gambarkan aku seekor jerapah|Lukiskan saya seekor zirafah|Desenează-mi o girafă|\
                    Нарисуй мне жирафа|Намалюй мені жирафа|Bana bir zürafa çiz|צייר לי ג'ירפה|\
                    วาดยีราฟให้หน่อย|मेरे लिए जिराफ का चित्र बनाओ|माझ्यासाठी जिराफाचे चित्र काढ|\
                    আমার জন্য একটা জিরাফ আঁকো|ਮੇਰੇ ਲਈ ਜਿਰਾਫ ਦੀ ਤਸਵੀਰ ਬਣਾਓ|મારા માટે જિરાફ દોરો|\
                    ମୋ ପାଇଁ ଗୋଟିଏ ଜିରାଫ ଆଙ୍କ|எனக்கு ஒரு ஒட்டகச்சிவிங்கி வரைந்து கொடு|\
                    నాకు ఒక జిరాఫీ బొమ్మ గీయి|ನನಗೆ ಜಿರಾಫೆಯ ಚಿತ್ರ ಬರೆದುಕೊಡು|\
                    എനിക്ക് ഒരു ജിറാഫ് വരച്ചു തരൂ|میرے لیے زرافے کی تصویر بناؤ";
        for said in asks.split('|') {
            assert!(is_asked_for(said), "{said}");
        }
    }

    /// What the window of Dardo tells people to say for it.
    #[test]
    fn what_dardo_says_one_can_say_brings_the_note() {
        let all = |language: Written| {
            let things = language.texts().learn.groups.iter().flat_map(|group| group.things);
            things.map(|thing| thing.says)
        };
        let which = all(Written::of("en").unwrap()).position(|says| says == "Draw me a giraffe");
        for language in Written::all() {
            let says = all(language).nth(which.unwrap()).unwrap();
            assert!(is_asked_for(says), "{says}");
        }
    }

    #[test]
    fn nothing_else_brings_the_note() {
        let others = "|Open Paint|close the drawer|withdraw the offer|open the drawings folder|press Save|\
                      Ve al correo de Ana|abre el dibujo de Marta|eso pinta bien|haz captura|mal sehen|画面が暗い|播放动画|\
                      그러면 메일 열어 줘|về nhà|what does this page say?|put a hat on it|\
                      Rita llega a las seis|กวาดบ้านให้สะอาด|Открой почту|Postayı aç";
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

    /// "Draw a circle around the button" asks for one with the same words.
    #[test]
    fn a_mark_on_the_screen_is_no_picture() {
        assert!(is_asked_for("Draw a circle around the save button"));
        assert!(NOTE.starts_with("[Dardo note] If it is a picture that they want"));
        let marks = NOTE.split_once("is no picture: that is for ").unwrap().1;
        assert!(marks.starts_with("circle, arrow and label."), "{marks}");
    }

    #[test]
    fn whoever_counts_on_a_grid_writes_no_pixels() {
        assert_eq!(note(Space::Pixels), NOTE);
        let on_grid = note(Space::Norm1000);
        assert!(!on_grid.contains("pixel") && on_grid.contains(GRID));
    }

    #[tokio::test]
    async fn it_is_told_where_the_canvas_may_be() {
        let mut screen = Picture {
            width: 600,
            height: 400,
            rgb: [0, 128, 0].repeat(600 * 400),
        };
        for at in (100..300).flat_map(|y| (200..500).map(move |x| 3 * (y * 600 + x))) {
            screen.rgb[at..at + 3].copy_from_slice(&[255; 3]);
        }
        let frame = Frame::new(screen.to_jpeg(91), 600, 400, 0.0);
        let told = areas(&frame, Scale::Pixels(600, 400)).await.unwrap();
        // What is around it is plain as well, and larger.
        assert!(told.contains("if it is there: x 15 to 585, y 10 to 390 in #"), "{told}");
        // The ear of a cat goes over the edge that it is told, and not over that of the canvas.
        assert!(told.ends_with("; x 208 to 492, y 105 to 295 in #FFFFFF."), "{told}");
        let told = areas(&frame, Scale::Grid(600, 400)).await.unwrap();
        assert!(told.contains("; x 347 to 820, y 26"), "{told}");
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
