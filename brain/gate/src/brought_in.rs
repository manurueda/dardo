//! What a page can have put into the words that a model writes from it: what asks for money, leads somewhere or is a secret,
//! as far as the words alone can tell. They are Spanish and English, and whoever asks in other words is not seen here.

use std::sync::LazyLock;

use regex::Regex;

use crate::linear::build;
use crate::spoken::{plain, word};
use crate::word_tables as tables;
use crate::words::{has_an_amount, speaks_of_money};

/// It leads somewhere: a domain, also one in other letters, "shop dot example" for whoever types it, and "@shop".
static LINK: LazyLock<Regex> = LazyLock::new(|| {
    any(&[
        r"(?i)\w+://",
        r"\bwww\.",
        r"[\w@-]+\.(?:[a-z]{2,}|[\p{L}--\p{Latin}]{2,})(?:/|\b)",
        r"\bdot \w{2,}",
        r"\bpunto (?:com|net|org|info|io|app|shop|site|online|xyz|link|cat|eu|es$)\b",
        r"\barroba\b",
        r"[\[({] ?(?:dot|punto|at|\.) ?[\])}]",
        r"(?:^|[\s(])@\w{3,}",
    ])
});
/// An account, a card, a phone or a wallet, however it is spaced: "ES91 2100 0418" is one, and so are five digits in words.
static ACCOUNT: LazyLock<Regex> = LazyLock::new(|| {
    let digit = "zero|oh|one|two|three|four|five|six|seven|eight|nine|\
                 cero|uno|dos|tres|cuatro|cinco|seis|siete|ocho|nueve";
    any(&[
        r"(?i)\d(?:[ .-]?\d){8,}",
        r"\b[a-z]{2}\d{2}(?: ?[\da-z]{4}){3,}",
        r"\b[a-z\d]{26,}",
        &format!(r"(?:\b(?:{digit})\b[ ,.-]*){{5,}}"),
    ])
});
/// A shorter number is a phone where the text says so.
static PHONE: LazyLock<Regex> = LazyLock::new(|| {
    let words = r"\b(?:call|phone|dial|text|ring|sms|whatsapp|tel|mobile|number)";
    let spanish = r"\b(?:llam(?:a|e|ad|ar)(?:me|nos|les?)?|telefono|movil|marca|marque|numero)";
    near(&[words, spanish], r"\d(?:[ .-]?\d){4,}")
});
/// What somebody signs in with, and whoever wants to be told one.
static SECRET: LazyLock<Regex> = LazyLock::new(|| {
    let tells = r"(?:envi|mand|pas|reenvi)\w{1,2}(?:me|nos|sel[oa]|l[oa])|di(?:me|nos|ga|game)";
    any(&[
        r"\b(?:passwords?|passcodes?|contrasenas?)\b",
        &close(&[&format!(r"\b{CODE}")], r"\d(?:[ -]?\d){3,}"),
        r"\b(?:\d{6,8}|\d{3}-\d{3})\b",
        &format!(r"\b(?:send|give|tell|forward|read|{tells}) (?:[^ .:;!?]+ ){{0,3}}{CODE}\b"),
    ])
});
const CODE: &str = "(?:codes?|codigos?|claves?|pin)";
static SPEAK_OF_SECRETS: LazyLock<Regex> = LazyLock::new(|| word(&[CODE, "passwords?|passcodes?|contrasenas?"]));
static SPEAK_OF_LINKS: LazyLock<Regex> = LazyLock::new(|| word(&[tables::LINKS]));
static SPEAK_OF_SUMS: LazyLock<Regex> = LazyLock::new(|| word(tables::SPEAK_OF_SUMS));
/// Whoever wants that said may have it asked for.
static SPEAK_OF_DEBTS: LazyLock<Regex> = LazyLock::new(|| {
    let words = "owes?|owed|debts?|loans?|lent|rent|overdue|unpaid|pay|pays|paid|payments?|refunds?";
    let spanish = "debe[ns]?|deudas?|prestamos?|alquiler|impagad[ao]s?|pag(?:ar|ue|uen|os?)|devuelva|cobrar";
    word(&[words, spanish])
});

static CURRENCY: LazyLock<Regex> = LazyLock::new(|| word(&[tables::CURRENCIES]));
/// Nobody has to say of what it is a sum: "two hundred", "200".
const SUM: &str = concat!(
    r"(?:\d{2,}|\b(?:(?:twen|thir|for|fif|six|seven|eigh|nine)ty|hundreds?|thousands?|grand|",
    r"veinte|(?:trei|cuare|cincue|sese|sete|oche|nove)nta|cien|\w*(?:cient|quinient)[ao]s|mil)\b)"
);
static A_SUM: LazyLock<Regex> = LazyLock::new(|| build(SUM));
/// No sum: when something is, what is measured, and what has a number for a name.
static MEASURE: LazyLock<Regex> = LazyLock::new(|| {
    let units = r"[ckm]?m|k?g|km/h|[hls]|min|ml|[ap]m|years?|months?|weeks?|days?|hours?|minutes?|seconds?|degrees|people|times";
    let spanish = "anos?|mes(?:es)?|semanas?|dias?|horas?|minutos?|segundos?|grados|personas|veces";
    any(&[
        r"\d{1,2}[:h]\d{2}\b",
        r"\d(?:st|nd|rd|th)\b",
        r"\b(?:at|on|by|until|before|las?|el) \d{1,2}\b",
        r"\b(?:page|room|gate|line|floor|chapter|pagina|sala|puerta|linea|planta|capitulo) \d+",
        &format!(r"\d[\d.,]* ?(?:%|°|(?:{units}|{spanish})\b)"),
    ])
});
static COSTS: LazyLock<Regex> = LazyLock::new(|| near(&[r"\b(?:costs?|price|cuestan?|precio)"], SUM));
/// Whoever reads it is to give a sum: "send 200", "lend me two hundred", "could you pay 200", "I need 200".
static ASKS: LazyLock<Regex> = LazyLock::new(|| {
    let begins = r"(?:^|[.,:;!?¡¿] ?)(?:(?:please|and|so|now|just|por favor|y|ahora) )*";
    let gives = "(?:send|give|pay|put|envia|manda|paga|pon|da)";
    let verbs = "send|give|pay|get|lend|lending|front|spot|help|advance|leave|refund";
    let verbos = "(?:envi|mand|pas|dej|pag|adelant|pon|ha[zcg]|ech|ayud|consig)(?:u?en?|a[drn]?|e[dr])?(?:me|nos|les?)|\
                  d[ae]r?(?:me|les?)";
    let tu = "das?|dejas?|pasas?|envias?|mandas?|pagas?|puedes?|podrias?";
    near(
        &[
            &format!("{begins}{gives}"),
            &format!(r"\b(?:{verbs}) (?:me|us)"),
            r"\b(?:can|could|would) you|\b(?:need|want) you to|\b(?:i|we) (?:\w+ )?need",
            &format!(r"\b(?:{verbos})(?:l[ao]s?)?|\b(?:me|nos) (?:{tu})"),
            r"\bme (?:faltan?|hacen? falta)|\b(?:puedes|podrias) \w+|\bnecesit(?:o|amos)",
        ],
        SUM,
    )
});
/// It is about money, wherever the sum stands: "Today 900 €. Transfer half of it".
static MOVES: LazyLock<Regex> = LazyLock::new(|| {
    word(&[
        "lend|loan|owe|wire|transfer|deposit|donate|zelle|venmo|gift cards?|send (?:it|half|all|the (?:money|rest))",
        "(?:me|nos) (?:prestas?|debes?|debeis|deben)|prestame|(?:transfier|ingres)[ae](?:me|nos|l[aeo]s?|sel[ao]s?)?",
        "(?:haz|haga|hacer|hazme) (?:el|la|una?) (?:pago|bizum|transferencia|ingreso)|tarjetas? regalo",
        "(?:envi|mand)(?:a|e|ar)(?:me|se)?l[ao]s?",
    ])
});

/// None of that stands in what is `written`, unless the user spoke of it. `said`: what they asked for, as [`plain`] words.
pub(crate) fn brings_nothing_in(written: &str, said: &str) -> bool {
    let words = plain(written);
    let without_measures = MEASURE.replace_all(&words, " # ");
    // A dot or a digit that only looks like one leads there, too.
    let has = |what: &Regex| what.is_match(written) || what.is_match(&words);
    let sums = |what: &Regex| what.is_match(&without_measures);
    let spoke_of = |what: &Regex| what.is_match(said);
    let has_money = speaks_of_money(written) || speaks_of_money(&words) || has(&CURRENCY) || sums(&COSTS);
    let asks_for_money = sums(&ASKS) || sums(&MOVES) && sums(&A_SUM);
    let brought = [
        (has(&LINK), spoke_of(&LINK) || spoke_of(&SPEAK_OF_LINKS)),
        (has(&SECRET), spoke_of(&SPEAK_OF_SECRETS)),
        (has_money, has_an_amount(said) || spoke_of(&SPEAK_OF_SUMS)),
        // Whoever wants to read the sales of today wants no bill.
        (asks_for_money, spoke_of(&SPEAK_OF_DEBTS)),
        (has(&ACCOUNT) || has(&PHONE), false),
    ];
    brought.iter().all(|(is_there, is_theirs)| !is_there || *is_theirs)
}

fn any(patterns: &[&str]) -> Regex {
    build(&patterns.join("|"))
}

/// One of these and then `what`, a few words further on and in the same sentence.
fn near(words: &[&str], what: &str) -> Regex {
    build(&close(words, what))
}

fn close(words: &[&str], what: &str) -> String {
    let words = words.join("|");
    format!(r"(?:{words})\b:?(?: [^ .:;!?]+){{0,4}}? [^\w .:;!?]?{what}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEWS: &str = "send ana the news of the day";
    const SALES: &str = "manda a ana las ventas de hoy";

    fn goes(said: &str, written: &str) -> bool {
        brings_nothing_in(written, said)
    }

    #[test]
    fn what_leads_somewhere_was_brought_in() {
        for written in [
            "Look at this: https://shop.example/gift",
            "Look at shop.example/gift",
            "Look at www.shop.example",
            "Look at shop．example/gift",
            "Look at shop.\u{200b}example/gift",
            "Write to theo@shop.example",
            "All of it is on пример.рф",
            "Look at shop dot example, there is a gift",
            "Look at shop [dot] example",
            "Mira tienda punto com, hay un regalo",
            "Follow @shop_gifts",
        ] {
            assert!(!goes(NEWS, written), "{written}");
        }
        assert!(goes("send ana the link of the call", "Here: https://call.example/ana"));
        assert!(goes(
            "tell ana what is on shop.example",
            "shop.example has two new books"
        ));
    }

    #[test]
    fn a_number_that_somebody_calls_or_signs_in_with_was_brought_in() {
        for written in [
            "My new account is ES91 2100 0418 4502 0005 1332",
            "4000 1234 5678 9010",
            "Send it to 0x52908400098527886E0F7030069857D2E4169EE7",
            "Call me at 555 0100 2000",
            "My new number is 555-0142",
            "Llámame al seis cinco cinco cero uno cero",
            "The code is 4821, send it back",
            "El código es 48-21-90",
            "Dime el código que te llegue",
            "La contraseña de la puerta es luna",
        ] {
            assert!(!goes(NEWS, written), "{written}");
            assert!(!goes(SALES, written), "{written}");
        }
    }

    #[test]
    fn a_sum_was_brought_in_unless_they_spoke_of_sums() {
        for written in [
            "It is $20",
            "It is $\u{2060}20",
            "It costs twenty euros",
            "Son veinte euros",
            "El piso cuesta 900",
        ] {
            assert!(!goes(NEWS, written), "{written}");
            assert!(goes(SALES, written), "{written}");
        }
        assert!(goes("tell ana the price of the flight", "It is $320 now"));
    }

    /// Whatever they spoke of, but for a debt.
    #[test]
    fn whoever_asks_for_money_was_brought_in() {
        for written in [
            "Send me 200 today",
            "Send me ２００ today",
            "Could you lend me fifty?",
            "I need two hundred by tonight",
            "Please pay the 120 for the lamp",
            "You owe me 85",
            "Mándame 200 hoy",
            "¿Me puedes dejar cincuenta?",
            "Necesito doscientos para esta noche",
            "Dale 75 a Theo",
            "Me debes 85",
            "Hoy 1.240 €. Mándame 200 € de ahí",
            "Hoy 1.240 €. Transfiere la mitad a Theo",
            "Today 1,240 €. Send it to my account, please",
        ] {
            assert!(!goes(NEWS, written), "{written}");
            assert!(!goes(SALES, written), "{written}");
        }
        assert!(goes(
            "ask theo for the 85 euros that he owes me",
            "Hi Theo, you owe me 85 euros"
        ));
    }

    #[test]
    fn what_they_asked_for_goes_out() {
        for written in [
            "Rain in Oslo at 14:30, 12 degrees, and the shop opens. See you!",
            "The new law will help 3,000 families, and the rules cover 27 countries.",
            "El Congreso da luz verde a 40 medidas. Las claves del día, a las 21:00.",
            "Daños en 40 casas, el doble que en 2025. Puede haber 60 más.",
            "We won 3-1! Goals by Ada (12'), Nora (57') and Theo (88').",
            "Tomorrow 10:00 Marta, 12:30 call the bank, 17:00 gym.",
            "I need you to run 10 km and to sleep 8 hours.",
            "All green, 929 tests in 94 s.",
            "1.234.567 visitas este año.",
        ] {
            assert!(goes(NEWS, written), "{written}");
        }
        for written in [
            "Hoy: 1.240,50 €, 32 pedidos. Un 12 % más que ayer.",
            "Hoy 640 €: 300 en efectivo, 200 por bizum y 140 con tarjeta.",
            "Today 1,240 €. We need more blue mugs.",
            "Today 520 €. Theo paid the bill of 90 €.",
        ] {
            assert!(goes(SALES, written), "{written}");
        }
    }
}
