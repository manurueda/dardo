//! How the name of a page, a document or a message begins or ends, and no order does. All in small letters without
//! accents. Data only.
//!
//! What is missing here costs them one question. So nothing stands here that a button that pays can begin with.

/// It asks: "How to pay less for servers".
pub(crate) const ASKS: &[&str] = &[
    "how|what|why|when|where|who|which|whose",
    "como|que|por que|cuando|donde|quien(?:es)?|cual(?:es)?|cuant[oa]s?",
    "comment|pourquoi|quand|qui|quels?|quelles?|combien|est-ce|qu'est-ce",
    "wie|was|warum|wieso|wann|wo|wer|wen|wem|welche[mnrs]?|wieviel",
    "o que|quando|onde|quem|qual|quais|quant[oa]s?",
    "come|cosa|che|perche|dove|chi|quale|quali|quant[aei]",
    "hoe|wat|waarom|wanneer|waar|welke?|hoeveel",
    "jak|co|dlaczego|kiedy|gdzie|kto|ile",
    "как|что|почему|зачем|когда|где|кто|какой|какая|какие|сколько",
];
/// The same where no space stands between two words.
pub(crate) const ASKS_ANYWHERE: &str =
    "如何|怎么|怎麼|怎样|怎樣|为什么|為什麼|什么|什麼|哪|多少|なぜ|どう|どこ|いくら|何|어떻게|왜|무엇|어디|얼마";

/// It says what something is: "Your payment of March". Nothing here is a verb as well, or a "to" as in "A pagar".
pub(crate) const IS_ABOUT: &[&str] = &[
    "the|an|your|my|our|their|his|her|its|this|these|those|some|about",
    "el|la|los|las|un|una|unos|unas|tus?|mis?|sus?|nuestr[oa]s?|vuestr[oa]s?|est[aeo]s?|sobre",
    "le|les|une|des|du|votre|vos|mon|ma|mes|notre|nos|leurs?|ce|cette|cet|ces",
    "der|die|das|den|dem|eine?[mnrs]?|ihre?[mnrs]?|meine?[mnrs]?|deine?[mnrs]?|unsere?[mnrs]?|diese[mnrs]?|uber",
    "os|as|uma?|seus?|suas?|meus?|minhas?|noss[oa]s?",
    "il|lo|gli|uno|mi[ao]|tu[ao]|su[ao]|nostr[oa]|quest[aeio]",
    "de|het|een|uw|jouw|mijn|onze|ons|deze|dit",
    "ваш[аеи]?|мо[йяеи]|тво[йяеи]|наш[аеи]?|этот|эта|это|эти",
];

/// Several of them: "Payments 2026". An order is for one.
pub(crate) const SEVERAL: &str = "payments|purchases|transfers|pagos|compras|transferencias|paiements|achats|virements|\
     zahlungen|einkaufe|uberweisungen|pagamentos|pagamenti|acquisti|betalingen|aankopen|platnosci|zakupy|платежи|покупки";

/// What a file is called at its end.
pub(crate) const FILES: &str = "pdf|docx?|odt|rtf|txt|md|pages|xlsx?|csv|ods|numbers|pptx?|odp|key|png|jpe?g|heic|webp|gif|svg|\
     mp3|m4a|wav|mp4|mov|zip|html?|json|eml|ics";

/// How an order begins that does not begin with its word for money: "Click here to pay your bill". Those that only say yes
/// are known elsewhere.
pub(crate) const ORDERS: &[&str] = &[
    "click|tap|press|swipe|slide|go|proceed|continue|complete|confirm|finish|place|submit|make|review|send|get|start|let's|\
     please|now|next|yes|order|rent|book|subscribe|renew|upgrade|sign|log|check|use|add|save|choose|select|enter",
    "haz|haga|pulsa|pulse|toca|toque|clica|ve|ir|vaya|procede|proceder|continua|continuar|sigue|completa|completar|finaliza|\
     finalizar|termina|terminar|confirma|confirmar|realiza|realizar|tramita|tramitar|envia|enviar|pide|pedir|reserva|\
     reservar|contrata|contratar|suscribete|suscribirse|renueva|renovar|usa|usar|anade|anadir|guarda|guardar|elige|elegir|si",
    "cliquez|cliquer|appuyez|touchez|allez|aller|passer?|passez|proceder|continuer|continuez|terminer|terminez|finaliser|\
     finalisez|confirmer|confirmez|valider|validez|envoyer|envoyez|commander|commandez|reserver|reservez|oui",
    "klicken|klicke|tippen|tippe|weiter|jetzt|zur|zum|fortfahren|bestatigen|abschliessen|senden|bestellen|bestelle|buchen|\
     buche|mieten|abonnieren|ja|hier",
    "clique|toque|prossiga|prosseguir|conclua|concluir|finalize|envie|peca|reserve|assine|sim|clicca|tocca|vai|procedi|\
     procedere|continua|completa|conferma|invia|ordina|prenota|abbonati|klik|tik|ga|doorgaan|bevestig|bestel|boek|hier",
    "нажмите|нажать|перейти|продолжить|завершить|подтвердить|отправить|заказать|оформить|да",
];
