//! Whether what the user said needs a look at the screen.
//!
//! The microphone is open and not everything it hears is for Dardo, so a
//! screenshot goes out only with words that may need one. The model asks when
//! it misses it, which takes a whole step more.

use std::collections::HashSet;
use std::sync::LazyLock;

use dardo_gate::early::begins_with_an_act;
use dardo_gate::words::{around_courtesy, imperative};
use dardo_gate::{approves, is_yes_or_no, lets_go};
use dardo_text::Language;
use dardo_text::sentences::sentences;
use dardo_text::tongue::Tongue;
use dardo_text::unicode::lower_without_marks;

use crate::matching::{LAST, ORDINALS};

/// In this many words "the one on the right" is all there is to say.
const SHORT: usize = 6;
/// And in this many, a word such as "volume" says what is wanted of it.
const BRIEF: usize = 8;

/// Orders open a sentence: "abre el correo", "next". Those that count wherever
/// they stand, such as "open", are in [`imperative`].
static ENGLISH: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    let words = "accept add answer approve arrange back book brighten buy call cancel change check choose clear commit \
                 compare connect continue copy create cut decline delete deploy dim disable disconnect download drag draw \
                 drop edit email enable enter erase exit export fill filter fix focus go hide highlight import insert \
                 install join launch log look lower make maximize merge message minimize mute next pair paste pause pick \
                 pin press previous print publish pull push put quit raise read record redo refresh reject release reload \
                 remind remove rename reopen reply resize restart resume return review run save schedule select set share \
                 skip sort submit switch tap tell text tick toggle turn undo unmute update upload use zoom";
    words.split_whitespace().collect()
});
static SPANISH: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    let words = "abre acepta activa actualiza adelante adjunta agranda agrega amplia anade anota anterior apaga aplaza \
                 apunta aprueba archiva arranca arrastra arregla asigna atenua atras aumenta avanza baja bloquea borra \
                 busca calcula calla cambia cancela carga centra cierra clica clicka clickea cliquea coge colorea comenta \
                 commitea comparte completa compra comprueba conecta confirma contesta continua convierte copia corrige \
                 corta crea da deja desactiva desbloquea descarga desconecta deshaz desmarca despliega desplaza di dibuja \
                 duplica edita ejecuta elige elimina empareja enciende encuentra ensena entra envia escoge escribe exporta \
                 filtra firma graba guarda haz importa imprime inicia inserta instala lanza lee limpia llama localiza \
                 manda marca maximiza mergea mete minimiza modifica mueve navega ordena organiza pasa pausa pega pide \
                 pincha pon pospon prepara presiona programa publica pulsa pushea quita recarga rechaza recorta recuerda \
                 redacta reduce reemplaza reenvia refresca rehaz reinicia rellena renombra repite reproduce reserva \
                 responde restaura resume retrocede revisa rota saca sal salta selecciona senala siguiente sigue silencia \
                 sincroniza soluciona sube subraya suelta sustituye teclea termina toca traduce usa ve verifica vincula \
                 vuelve";
    words.split_whitespace().collect()
});

/// "¿Me abres Slack?" is the order and an s, but not with these.
const ASKED: [&str; 5] = ["pones", "haces", "deshaces", "rehaces", "sales"];

/// Spanish writes these onto the verb: "ponlo", "mándaselo".
const PRONOUNS: [&str; 10] = ["me", "te", "se", "nos", "lo", "la", "le", "los", "las", "les"];

/// "Quiero que abras el calendario", "necesito mandar un correo".
const WISHES: [&str; 12] = [
    "puedes", "puede", "podrias", "podria", "quiero", "querria", "quisiera", "necesito", "gustaria", "need", "want",
    "id",
];

/// "Que no me moleste nadie", "que se oiga más".
#[rustfmt::skip]
const WISHED: [&str; 32] = [
    "abra", "apague", "aparezca", "avise", "baje", "borre", "cierre", "conecte", "dure", "encienda", "funcione",
    "guarde", "interrumpa", "interrumpan", "lea", "moleste", "molesten", "muestre", "oiga", "pare", "ponga", "quite",
    "reproduzca", "salga", "salgan", "salte", "suba", "suene", "suenen", "vaya", "vea", "vean",
];

/// Said before the order. They alone ask for nothing.
#[rustfmt::skip]
const BEFORE_IT: [&str; 47] = [
    "a", "ah", "ahora", "and", "bien", "bueno", "claude", "eh", "entonces", "favor", "dardo", "hey", "hola", "i",
    "just", "la", "las", "le", "les", "lo", "los", "luego", "me", "mira", "mejor", "no", "nos", "now", "oh", "ok",
    "okay", "oye", "please", "por", "porfa", "pues", "se", "si", "so", "te", "then", "tio", "vale", "venga", "ver", "y",
    "yes",
];

/// A Spanish verb after one of these tells something: "te llama tu madre", "no
/// abre hoy". An order has another form there: "no abras", "me abres Slack".
const TELLING: [&str; 7] = ["le", "les", "me", "no", "nos", "se", "te"];

/// What is on a screen.
#[rustfmt::skip]
const ON_SCREEN: [&str; 26] = [
    "boton", "botones", "button", "buttons", "casilla", "checkbox", "cursor", "desplegable", "dropdown", "enlace",
    "icon", "icono", "link", "menu", "pantalla", "pestana", "pestanas", "popup", "screen", "scroll", "sidebar", "tab",
    "tabs", "ventana", "ventanas", "window",
];

/// A part of the computer, or something in it.
#[rustfmt::skip]
const COMPUTER: [&str; 76] = [
    "airpods", "altavoces", "altavoz", "app", "apps", "aplicacion", "aplicaciones", "archivo", "archivos",
    "auriculares", "bateria", "battery", "bluetooth", "brightness", "brillo", "calendar", "calendario", "cancion",
    "carpeta", "carpetas", "chrome", "correo", "correos", "descargas", "document", "documento", "documentos",
    "downloads", "email", "emails", "excel", "fichero", "ficheros", "file", "files", "finder", "folder", "folders",
    "foto", "fotos", "gmail", "headphones", "mail", "mails", "mensaje", "mensajes", "message", "messages", "microfono",
    "microphone", "monitor", "musica", "music", "navegador", "nota", "notas", "notes", "notion", "photos", "raton",
    "safari", "settings", "slack", "song", "sonido", "sound", "speaker", "speakers", "spotify", "teclado", "video",
    "volume", "volumen", "whatsapp", "wifi", "youtube",
];

/// What is wrong with it.
#[rustfmt::skip]
const TROUBLES: [&str; 9] = [
    "se oye", "se ve", "no oigo", "no veo", "no me entero", "cant hear", "cant see", "too loud", "too quiet",
];

/// Of what somebody said or did: "me ha mandado un correo".
#[rustfmt::skip]
const TOLD: [&str; 20] = [
    "ayer", "dice", "dicho", "dije", "dijo", "era", "estaba", "fue", "ha", "had", "han", "has", "he", "hemos", "said",
    "she", "told", "was", "were", "yesterday",
];

/// Where to look, in "the one on the left".
#[rustfmt::skip]
const PLACES: [&str; 13] = [
    "abajo", "ahi", "alli", "aqui", "arriba", "bottom", "derecha", "here", "izquierda", "left", "right", "there", "top",
];

/// Something the user looks at, in a question.
const THINGS: [&str; 4] = ["eso", "esto", "that", "this"];

const QUESTIONS: [&str; 17] = [
    "como", "cual", "cuales", "cuando", "cuanto", "cuantos", "donde", "how", "que", "quien", "what", "whats", "when",
    "where", "which", "who", "why",
];

/// How much, or which one of several, when somebody asks for it politely.
#[rustfmt::skip]
const WHICH: [&str; 28] = [
    "again", "another", "anterior", "bigger", "closer", "faster", "further", "higher", "larger", "less", "longer",
    "mas", "menos", "more", "next", "other", "otra", "otras", "otro", "otros", "previous", "proxima", "proximo",
    "shorter", "siguiente", "slower", "smaller", "wider",
];

/// No second one of several is meant.
const MOMENTS: [&str; 4] = ["a second", "one second", "un segundo", "um segundo"];

/// Where a part of a sentence ends or begins.
const MARKS: [char; 8] = ['.', ',', ';', ':', '!', '?', '¿', '¡'];

/// People ask each other politely, too. So a word of courtesy makes no order of
/// "sit down, please", and beside an order it changes nothing.
pub fn needs_screen(said: &str, tongue: Tongue) -> bool {
    let parts = around_courtesy(said);
    let asked = parts.join(" ");
    let is_act = || tongue.other().is_some() && sentences(said, tongue).into_iter().any(begins_with_an_act);
    is_for_the_screen(&asked, tongue)
        // "I am late, so please reply to Ana."
        || parts[1..].iter().any(|part| begins_with_an_order(part, tongue))
        || parts.len() > 1 && (says_which(&asked) || is_act())
}

fn is_for_the_screen(said: &str, tongue: Tongue) -> bool {
    let Some(first) = first_word(said) else {
        return false;
    };
    let first = first.as_str();
    let wanted = without_what_it_tells(said);
    let (all, there) = (words(said), words(&wanted));
    let any = |of: &[&str]| has(&all, of);
    let asks = said.contains('?') || QUESTIONS.contains(&first);
    let has_trouble = || {
        let said = format!(" {} ", all.join(" "));
        TROUBLES.iter().any(|trouble| said.contains(&format!(" {trouble} ")))
    };
    imperative(&wanted)
        || begins_with_an_order(said, tongue)
        || said
            .split(['.', ',', ';', ':', '!', '?'])
            .skip(1)
            .any(|part| goes_on_with_an_order(part, tongue))
        || WISHES.contains(&first)
        || first == "que" && any(&WISHED)
        || all.len() <= BRIEF && !any(&TOLD) && (any(&COMPUTER) || has_trouble())
        || any(&ON_SCREEN)
        || has(&there, &PLACES) && (asks || all.len() <= SHORT)
        || has(&there, &THINGS) && asks
}

fn has(words: &[String], of: &[&str]) -> bool {
    words.iter().any(|word| of.contains(&word.as_str()))
}

/// Somebody is asked to do something with themselves, and "here" is no place on
/// the screen: "¿te sientas aquí?", "¿os lo lleváis de ahí?".
fn is_about_themselves(part: &str) -> bool {
    let words = words(part);
    let mut words = words
        .iter()
        .map(String::as_str)
        .skip_while(|word| *word != "te" && BEFORE_IT.contains(word));
    let ending = match words.next() {
        Some("te") => "s",
        Some("os") => "is",
        _ => return false,
    };
    let verb = words.find(|word| !["la", "las", "lo", "los"].contains(word));
    // "OS is slow" is English.
    verb.is_some_and(|verb| verb.len() > ending.len() && verb.ends_with(ending))
}

/// "El segundo, por favor", "bigger, please".
fn says_which(asked: &str) -> bool {
    let words = words(asked);
    let is_moment = || MOMENTS.iter().any(|moment| words.join(" ").contains(moment));
    let is_ordinal = || ORDINALS.iter().any(|(_, names)| has(&words, names));
    let is_one = || words.last().is_some_and(|last| last == "one" || last == "ones");
    words.len() <= SHORT && !is_moment() && (has(&words, &WHICH) || has(&words, LAST) || is_ordinal() || is_one())
}

/// Without the verbs that are no orders, see [`TELLING`], and without what is
/// said to somebody about themselves.
fn without_what_it_tells(said: &str) -> String {
    let to_dardo: String = said
        .split_inclusive(MARKS)
        .filter(|part| !is_about_themselves(part))
        .collect();
    let mut before = String::new();
    let mut rest = Vec::new();
    for word in to_dardo.split_whitespace() {
        let low = lower_without_marks(word);
        // The comma counts: "no, abre la otra" is an order.
        let low = low.trim_start_matches(['¿', '¡']);
        let verb = low.trim_end_matches(|c: char| !c.is_alphanumeric());
        if !(TELLING.contains(&before.as_str()) && SPANISH.contains(verb)) {
            rest.push(word);
        }
        // "Me lo manda Ana."
        if !["la", "las", "lo", "los"].contains(&low) {
            before = low.to_owned();
        }
    }
    rest.join(" ")
}

/// Whether the Spanish orders are among theirs. French, Italian and Portuguese
/// share many. In German others look like them: "das", "da".
fn shares_the_spanish(tongue: Tongue) -> bool {
    use Language::{French, Italian, Portuguese};
    tongue
        .other()
        .is_none_or(|language| matches!(language, French | Italian | Portuguese))
}

fn begins_with_an_order(said: &str, tongue: Tongue) -> bool {
    first_word(&without_what_it_tells(said)).is_some_and(|word| is_order(&word, tongue))
}

fn is_order(word: &str, tongue: Tongue) -> bool {
    is_bare_order(word, tongue) || is_order_with_pronouns(word, tongue)
}

fn is_bare_order(word: &str, tongue: Tongue) -> bool {
    let one = word.strip_suffix('s').unwrap_or(word);
    let is_in = |orders: &HashSet<&str>| orders.contains(word) || orders.contains(one);
    is_in(&ENGLISH) || shares_the_spanish(tongue) && (ASKED.contains(&word) || is_in(&SPANISH))
}

/// One, or two: "mándaselo".
fn is_order_with_pronouns(word: &str, tongue: Tongue) -> bool {
    fn stems(word: &str) -> impl Iterator<Item = &str> {
        PRONOUNS.iter().filter_map(|pronoun| word.strip_suffix(pronoun))
    }
    let is_order = |stem| is_bare_order(stem, tongue);
    shares_the_spanish(tongue) && stems(word).any(|stem| is_order(stem) || stems(stem).any(is_order))
}

/// After a comma: "esto va lento, ciérralo". A Spanish verb alone is no order
/// there, for "vuelve" is also what a sister does at ten.
fn goes_on_with_an_order(said: &str, tongue: Tongue) -> bool {
    first_word(said).is_some_and(|word| {
        ENGLISH.contains(word.as_str())
            || shares_the_spanish(tongue) && ["haz", "pon"].contains(&word.as_str())
            || is_order_with_pronouns(&word, tongue)
    })
}

/// The first one that is not only said before an order.
fn first_word(said: &str) -> Option<String> {
    words(said).into_iter().find(|word| !BEFORE_IT.contains(&word.as_str()))
}

/// Small letters without accents.
pub fn words(text: &str) -> Vec<String> {
    lower_without_marks(text)
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// All that they said is to go on with something: "sigue", "vale, sigue". A yes alone and
/// "envíalo" answer what was asked.
pub fn only_goes_on(said: &str) -> bool {
    is_yes_or_no(said) && lets_go(said) && !approves(said)
}

#[cfg(test)]
mod tests {
    use dardo_language::Written;

    use super::*;

    /// Dardo says it for them.
    #[test]
    fn the_words_to_go_on_with_a_list_say_only_that_in_every_language() {
        for language in Written::all() {
            let words = language.texts().list.goes_on;
            assert!(only_goes_on(words), "{}: {words}", language.code());
        }
    }

    #[test]
    fn to_go_on_is_neither_a_yes_nor_anything_more() {
        for said in [
            "sigue",
            "Vale, sigue.",
            "sí, continúa",
            "go on",
            "ok, keep going",
            "weiter",
            "続けて",
        ] {
            assert!(only_goes_on(said), "{said}");
        }
        for said in [
            "",
            "sí",
            "vale",
            "ok",
            "envíalo",
            "gracias",
            "no",
            "para",
            "sigue con los mensajes",
            "sigue bajando",
        ] {
            assert!(!only_goes_on(said), "{said}");
        }
    }

    const FOR_THE_SCREEN: &str = "
        abre los ajustes
        abre Safari
        pulsa el botón Cancel
        haz clic en Guardar
        cierra la ventana
        baja un poco
        sube el volumen
        busca restaurantes en Madrid
        escribe hola qué tal
        ponme música
        ponlo en pantalla completa
        ¿me abres el correo?
        ¿me pones el vídeo de ayer?
        puedes abrir Slack
        podrías cerrar esto
        quiero que abras el calendario
        necesito que mandes un mensaje a Elena
        vete a la siguiente pestaña
        ve a la página anterior
        dale a enviar
        dale al play
        selecciona todo
        copia esto
        pégalo ahí
        borra el último párrafo
        manda un email a Dan
        mándaselo a Dan
        responde que sí
        crea una carpeta nueva
        muéstrame dónde está el botón
        enséñame los pull requests
        quita esa pestaña
        haz un commit
        haz merge de la pull request
        mergea la PR
        minimiza todo
        cambia a la otra ventana
        vuelve atrás
        siguiente
        reproduce el vídeo
        descarga el fichero
        traduce esto al inglés
        léeme el último mensaje
        apunta que mañana tengo reunión
        recuérdame llamar a Elena
        no, el otro botón
        el de la derecha
        qué pone ahí
        ¿qué es esto?
        qué es eso
        vale, ahora ciérrala
        oye, ponle un título
        bueno, pues guárdalo
        go back
        next
        press enter
        scroll down
        what does it say here?
        read this to me
        I want to reply to Ana
        now paste it there
        could you make it bigger
        the second tab
        No se oye nada, arréglalo.
        Que no me moleste nadie.
        que se vea más grande
        El wifi va fatal, pásate al del iPhone.
        Dile a Marta que llego diez minutos tarde.
        dime cuántos correos tengo sin leer
        Me queda poca batería, haz que dure más.
        No me entero de nada, súbelo.
        esto va muy lento, ciérralo
        hay mucha luz, ponlo más oscuro
        conéctame los auriculares
        se oye muy bajo
        no veo nada
        el volumen al máximo
        más brillo
        tengo correos nuevos
        dónde está el documento de Laura
        no encuentro la carpeta de facturas
        tell Marta I'm running late
        fix the wifi
        it's too dark, turn the brightness up
        I can't hear anything
        any new emails?
        connect my AirPods
        dim the screen a bit
        please next
        porfa ciérralo
        no, abre la otra
        no. Borra la otra
        no abras Safari
        no me abre el correo
        no se ve nada
        me abres la segunda
        ¿me lo mandas?
        se lo mandas a Ana
        la siguiente
        el segundo, por favor
        el último, por favor
        la siguiente, porfa
        otra vez, por favor
        un poco más grande, por favor
        bigger, please
        a bit slower, please
        the blue one, please
        tengo prisa, así que por favor manda la foto a Ada
        I'm late, so please reply to Theo
        ¿te bajas el documento de Nora?";

    const NOT_FOR_IT: &str = "
        qué hora es
        cuántos días tiene febrero
        y luego le dije que no pasaba nada
        pues eso, que mañana hablamos
        sí
        no
        vale, gracias
        bueno, ya veremos lo que pasa con el contrato de Elena
        me ha dicho que llega a las cinco
        la reunión de mañana es a las diez
        hoy he comido fatal
        qué tal el fin de semana
        creo que no le gustó nada la propuesta del martes
        se lo comenté a mi hermano el otro día y no sabía qué decir
        what time is it
        yeah, I told him it was fine
        thanks a lot
        how many days does February have
        he said he would be late
        Vale Juan, mañana te llamo y lo vemos.
        Oye, ¿has sacado ya la basura?
        Mamá, ahora bajo, que estoy terminando una cosa.
        No, si yo ya le dije a Carlos que el viernes no podía.
        mi hermana sale tarde, vuelve a las diez
        pues nada, sigue igual que siempre
        mi hermano vuelve mañana y se va el domingo
        que no, que no, que ya te lo dije ayer
        que tengas buen día
        le mandé un correo ayer y no me ha contestado
        me ha escrito un mensaje mi madre
        se me ha olvidado el cargador en casa
        ayer me quedé sin batería en el tren y tuve que volver andando
        a mí esa canción no me gusta nada, la verdad
        ¿quieres un café?
        ¿a qué hora comemos?
        ¿vienes o qué?
        dice que no le funciona el wifi en su casa
        I sent him an email yesterday and he never replied
        she told me the wifi was down all day
        do you want some coffee?
        let me think about it
        Please.
        Por favor.
        porfa
        please, please
        Te llama tu madre.
        ¿te llama tu madre?
        Me da igual.
        No abre hoy.
        ya no abre los lunes
        Se llama Ana.
        No pasa nada.
        me lo manda Ana mañana
        no lo usa nadie
        nos llama luego
        le da miedo
        me di cuenta tarde
        ¿Te sientas aquí, por favor?
        Nora, ¿te lo llevas de ahí?
        ¿Te quitas de ahí, por favor?
        ¿Os venís aquí, por favor?
        Siéntate, por favor.
        Un café con leche, por favor.
        Un segundo, por favor.
        Por favor, qué calor.
        Theo, por favor, que ya voy.
        Sit down, please.
        One second, please.
        Please be quiet for a moment.
        Would you pass the salt, please?
        Bring a coat for Theo, please.";

    fn lines(text: &str) -> impl Iterator<Item = &str> {
        text.lines().map(str::trim).filter(|line| !line.is_empty())
    }

    fn needs(said: &str) -> bool {
        needs_screen(said, Tongue::UNKNOWN)
    }

    #[test]
    fn an_order_needs_the_screen_and_talk_does_not() {
        let missed: Vec<&str> = lines(FOR_THE_SCREEN).filter(|said| !needs(said)).collect();
        assert!(missed.is_empty(), "{missed:?}");
        let sent: Vec<&str> = lines(NOT_FOR_IT).filter(|said| needs(said)).collect();
        assert!(sent.is_empty(), "{sent:?}");
        assert!(!needs("") && !needs("¿...?") && !needs("oye"));
    }

    #[test]
    fn a_word_of_courtesy_changes_nothing() {
        for line in lines(FOR_THE_SCREEN).chain(lines(NOT_FOR_IT)) {
            let polite = [
                format!("Please, {line}"),
                format!("Por favor, {line}"),
                format!("{line}, please."),
                format!("{line}, por favor"),
            ];
            let changed: Vec<&String> = polite.iter().filter(|said| needs(said) != needs(line)).collect();
            assert!(changed.is_empty(), "{changed:?}");
        }
    }

    /// "Das" is no "das", and there the gate knows more orders than this list.
    #[test]
    fn another_language_has_its_own_orders() {
        let of = |code: &str| Tongue::chosen(code, &[]);
        for (code, said) in [
            ("de", "Öffne bitte den Kalender."),
            ("de", "Kannst du bitte die Rechnung öffnen?"),
            ("de", "Ich bin gleich da. Spiel bitte Jazz."),
            ("ja", "請求書を開いてください。"),
            ("ko", "계산서를 열어 주세요."),
            ("fr", "Dis à Nora que j'arrive."),
            ("it", "Manda la foto a Nora."),
            ("pt", "Responde à Nora, por favor."),
        ] {
            assert!(needs_screen(said, of(code)), "{said}");
        }
        for (code, said) in [
            ("de", "Das ist schön."),
            ("de", "Da bist du ja."),
            ("de", "Komm bitte zum Essen."),
            ("de", "Wie bitte?"),
            ("fr", "Assieds-toi, s'il te plaît."),
            ("ja", "座ってください。"),
            ("ko", "앉아 주세요."),
        ] {
            assert!(!needs_screen(said, of(code)), "{said}");
        }
        // Spanish may be spoken there.
        assert!(needs("das la vuelta a la foto"));
    }

    #[test]
    fn reads_what_spanish_writes_onto_a_verb() {
        for word in [
            "pon",
            "ponlo",
            "mandaselo",
            "abremela",
            "vete",
            "dejanos",
            "abres",
            "pones",
        ] {
            assert!(is_order(word, Tongue::UNKNOWN), "{word}");
        }
        for word in ["me", "selo", "hola", "hermano", "tampoco", "les"] {
            assert!(!is_order(word, Tongue::UNKNOWN), "{word}");
        }
    }
}
