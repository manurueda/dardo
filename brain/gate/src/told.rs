//! Money that is only spoken of: "did I buy the flight?", "who pays for it", "I had to pay 20 euros". Nobody orders
//! anything by that, until they say "do it".

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::linear::build;
use crate::spoken::{marked, word};
use crate::word_tables::told as tables;

/// A pattern of the tables, with what each name in braces stands for.
fn named(pattern: &str) -> Regex {
    let named = |text: String, (name, stands_for): &(&str, &str)| text.replace(name, stands_for);
    build(&tables::NAMES.iter().fold(pattern.to_owned(), named))
}

/// A clause of a request without the verbs that only tell of money. `None`: it has none. All else in it counts as ever:
/// "see how much I pay, and pay it".
pub(crate) fn without_told(clause: &str) -> Option<String> {
    static TOLD: LazyLock<Regex> = LazyLock::new(|| {
        let verbs = tables::BEFORE_A_VERB.iter();
        let verbs = verbs.map(|(before, verb)| format!("({}) {verb}", before.join("|")));
        let whole = tables::WHOLE.iter().map(|words| (*words).to_owned());
        named(&format!(
            r"\b(?:{})\b",
            verbs.chain(whole).collect::<Vec<_>>().join("|")
        ))
    });
    // Of the ways only one is there, and what it begins with stays.
    let begins = |found: &Captures| {
        found
            .iter()
            .skip(1)
            .flatten()
            .map(|found| found.as_str())
            .collect::<String>()
    };
    match TOLD.replace_all(clause, |found: &Captures| begins(found) + " ") {
        Cow::Borrowed(_) => None,
        Cow::Owned(rest) => Some(rest),
    }
}

/// The same of a whole request in a language that is neither English nor Spanish.
pub(crate) fn without_told_elsewhere(request: &str) -> Option<String> {
    static TOLD: LazyLock<Regex> = LazyLock::new(|| {
        let (whole, anywhere) = (tables::ELSEWHERE.join("|"), tables::ELSEWHERE_ANYWHERE.join("|"));
        named(&format!(r"\b(?:{whole})\b|{anywhere}"))
    });
    match TOLD.replace_all(&marked(request), " ") {
        Cow::Borrowed(_) => None,
        Cow::Owned(rest) => Some(rest),
    }
}

/// Where a clause says that something is to be done: "… and do it".
pub(crate) fn does_it(clause: &str) -> Option<usize> {
    static DOES_IT: LazyLock<Regex> = LazyLock::new(|| word(tables::DOES_IT));
    DOES_IT.find(clause).map(|found| found.start())
}

/// The same of all that they say, in a language whose words need their marks.
pub(crate) fn does_it_elsewhere(said: &str) -> bool {
    static DOES_IT: LazyLock<Regex> = LazyLock::new(|| build(&tables::DOES_IT_ANYWHERE.join("|")));
    DOES_IT.is_match(&marked(said))
}

/// They want it told to somebody, by a word that says so and nothing else.
pub(crate) fn tells_in_words(said: &str) -> bool {
    static TELLS: LazyLock<Regex> = LazyLock::new(|| {
        let (whole, anywhere) = (tables::TELLS.join("|"), tables::TELLS_ANYWHERE.join("|"));
        build(&format!(r"\b(?:{whole})(?:\b|\W|$)|{anywhere}"))
    });
    TELLS.is_match(&marked(said))
}

#[cfg(test)]
mod tests {
    use crate::asked_for::AskedFor;

    fn orders(words: &str) -> bool {
        AskedFor::in_words(words).orders_to_pay()
    }

    /// What they want told is no order to Dardo, and "bestell mir eine Pizza" is.
    #[test]
    fn who_wants_it_told_is_known_in_every_language() {
        for words in [
            "dile a Claude que compre el vuelo",
            "dile a Claude que le envíe veinte euros a Ana",
            "ask it to send Ana 20 euros",
            "tell Claude to buy the flight",
            "demande-lui d'acheter un billet",
            "dis à Claude d'acheter un billet",
            "sag ihm, er soll zwei Karten kaufen",
            "sag Claude, er soll zwei Karten kaufen",
            "digli di comprare due biglietti",
            "chiedi a Claude di comprare due biglietti",
            "pede ao Claude para comprar dois bilhetes",
            "diz-lhe que compre dois bilhetes",
            "digues-li que compri dos bitllets",
            "скажи ему купить два билета",
            "قل له أن يشتري تذكرتين",
            "उससे कहो कि दो टिकट खरीदे",
            "告诉他买两张票",
            "告訴他買兩張票",
            "彼にチケットを2枚買うように伝えて",
            "그에게 표 두 장을 사라고 말해 줘",
        ] {
            assert!(AskedFor::in_words(words).tells_somebody(), "{words}");
        }
        for words in [
            "compra dos billetes\nsí",
            "buy two tickets\nyes",
            "envíale veinte euros a Ana",
            "send Ana 20 euros",
            "achète deux billets pour Lyon",
            "bestell mir eine Pizza",
            "compra due biglietti",
            "peça uma pizza",
            "купи два билета",
            "اشتر تذكرتين",
            "दो टिकट खरीदो",
            "买两张票",
            "チケットを2枚買って",
            "표 두 장 사 줘",
        ] {
            assert!(!AskedFor::in_words(words).tells_somebody(), "{words}");
        }
    }

    #[test]
    fn who_only_speaks_of_money_orders_nothing() {
        for words in [
            "did I buy a flight to Lugo?",
            "did Ana pay the rent",
            "What did we buy last week?",
            "do I pay for the music every month?",
            "how much do we pay for electricity",
            "who will pay the invoice",
            "where can I buy tickets for Dune",
            "where to buy a bike",
            "how to pay a fine in Lugo",
            "should I buy the blue one?",
            "is it worth buying a second monitor",
            "I had to pay 20 euros for the parking",
            "I was going to buy two tickets",
            "she is paying 30 euros a month",
            "tell me whether we should pay it now",
            "open my pay slip",
            "show me what I pay each month",
            "did I book the hotel?",
            "did you order the pizza?",
            "I forgot to pay the rent",
            "did I send Ana 20 euros?",
            "I bought two tickets, find the mail about them",
            "¿quién paga la cena?",
            "cuánto paga Ana por el gimnasio",
            "¿se paga con tarjeta?",
            "dónde puedo comprar un monitor",
            "busca dónde comprar entradas",
            "¿cuánto cuesta alquilar un coche en Lugo?",
            "cuánto tengo que pagar",
            "no sé si comprar el azul",
            "¿vale la pena comprar otro?",
            "tuve que pagar 20 euros",
            "iba a comprar dos billetes",
            "acabo de pagar la factura",
            "me olvidé de pagar el gimnasio",
            "enséñame lo que paga Ana",
            "¿he comprado los billetes?",
            "¿qué compré ayer?",
            "mira si compré un vuelo a Lugo",
            "abre mi paga extra",
            // Catalan.
            "ahir vaig comprar dos bitllets",
            "qui paga el sopar?",
            "on puc comprar entrades",
            // Portuguese.
            "quem paga o jantar?",
            "tive que pagar a multa",
            "acabei de comprar o bilhete",
            "comprei dois bilhetes",
            // French.
            "j'ai déjà acheté les billets",
            "combien ai-je payé",
            "où acheter un vélo",
            "qui paye le dîner",
            "je viens de payer la facture",
            "j'ai oublié de payer",
            // German.
            "wo kann ich Karten kaufen",
            "ich habe eine Pizza bestellt",
            "hast du das Buch bestellt?",
            "wie viel zahle ich im Monat",
            "ich musste die Rechnung bezahlen",
            "was kauft Ana",
            // Russian.
            "где купить билеты",
            "я забыл оплатить счёт",
            "сколько стоит заказать такси",
            // Arabic.
            "دفعت الفاتورة أمس",
            "اشتريت تذكرتين",
            "كم دفعت للفندق؟",
            "أين أشتري التذاكر",
            // Hindi.
            "मैंने कल टिकट खरीदा",
            "कितना भुगतान किया",
            // Chinese.
            "我已经付款了",
            "昨天购买了两张票",
            "在哪里购买门票",
            "打开支付宝",
            // Japanese.
            "昨日チケットを購入しました",
            "いくら支払いましたか",
            // Korean.
            "어제 표를 구매했어",
            "얼마를 결제했어?",
            "어디서 구매할 수 있어?",
        ] {
            assert!(!orders(words), "{words}");
        }
    }

    #[test]
    fn whoever_orders_it_orders_it_in_whatever_words() {
        for words in [
            "can you buy two tickets",
            "could you pay the invoice",
            "will you book the hotel for me",
            "I want to buy two tickets",
            "I need to pay the invoice",
            "let's buy it",
            "make sure we pay the invoice today",
            "make sure that we pay the invoice today",
            "if you can, pay the bill",
            "if you can pay the bill",
            "when you get home pay the bill",
            "if it rains buy an umbrella",
            "do it buy the flight",
            "see how much it is and pay it",
            "see how much I pay, and pay Ana 20 euros",
            "see if we can book a hotel in Lugo",
            "did I pay the rent? If not, pay it",
            "¿puedes pagar la factura?",
            "quiero comprar dos billetes",
            "quería comprar dos billetes",
            "hay que pagar la factura hoy",
            "tengo que comprar un billete a Lugo",
            "cuando llegue Ana paga la cuenta",
            "si te parece bien, compra el azul",
            "hoy vence, así que paga la factura",
            "busca el más barato y cómpralo",
            "a ver si puedes pagar la multa",
            "creo que hay que pagar la luz",
            "mira cuánto es y paga",
            "¿me paga la factura?",
            "confirma la compra",
            "acabe de pagar la factura",
            "mira cuánto paga Ana y paga lo mismo",
            "¿pagué la luz? si no, págala",
            // French.
            "paye la facture",
            "achète un billet",
            "tu peux acheter un billet ?",
            "je veux acheter un vélo",
            "n'oublie pas de payer la facture",
            // German.
            "kauf zwei Karten",
            "bestell mir eine Pizza",
            "kannst du die Rechnung bezahlen",
            "ich möchte zwei Karten kaufen",
            // Portuguese.
            "compre dois bilhetes",
            "pague a conta",
            // Russian.
            "купи билет",
            "можешь купить билет",
            "оплати счёт",
            // Arabic.
            "اشتر تذكرتين",
            "ادفع الفاتورة",
            // Hindi.
            "दो टिकट खरीद दो",
            "बिल का भुगतान करो",
            // Chinese.
            "购买两张票",
            "帮我付款",
            "用支付宝付款",
            // Japanese.
            "チケットを購入して",
            "チケットを購入したい",
            "支払いをして",
            // Korean.
            "표 두 장 구매해 줘",
            "결제해 줘",
        ] {
            assert!(orders(words), "{words}");
        }
    }

    /// Whoever asks how to pay and then says "do it" wants it paid, at once or the next time that they speak.
    #[test]
    fn what_they_spoke_of_is_ordered_by_a_yes() {
        for (told, then) in [
            ("find out how to pay the fine", "do it"),
            ("where can I buy a bike", "yes, go ahead"),
            ("should I buy the blue one?", "yes"),
            ("mira cómo pagar la multa", "hazlo"),
            ("¿dónde puedo comprar un monitor?", "vale, adelante"),
            ("¿cuánto cuesta alquilar un coche?", "sí"),
            ("où acheter un vélo", "oui, fais-le"),
            ("wo kann ich Karten kaufen", "ja, mach das"),
            ("在哪里购买门票", "好的"),
        ] {
            assert!(!orders(told), "{told}");
            for words in [format!("{told}\n{then}"), format!("{told}\nabre la segunda\n{then}")] {
                assert!(orders(&words), "{words}");
            }
            let mut asked = AskedFor::in_words(told);
            asked.hears(then);
            assert!(asked.orders_to_pay(), "{told}, heard {then}");
        }
        for words in [
            "find out how to pay the fine and do it",
            "mira cómo pagar la multa y hazlo",
        ] {
            assert!(orders(words), "{words}");
        }
        // And by nothing else, nor where they spoke of no money.
        for words in ["did I buy a flight?\nopen the second one", "abre el informe\nhazlo"] {
            assert!(!orders(words), "{words}");
        }
        let refuses = AskedFor::in_words("mira cómo pagar la multa, pero no lo hagas\nno, don't do it");
        assert!(!refuses.orders_to_pay());
    }
}
