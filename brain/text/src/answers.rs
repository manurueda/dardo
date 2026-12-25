//! What people say to stop Dardo and to answer it, in the languages that it hears: a row for
//! each, and a cell for each meaning. The ears ask the table for what stops, and the gate for
//! what is a yes, a no or thanks, and whether they want to be asked at all.
//!
//! English and Spanish are not here. They say much more than this, in patterns: in
//! `utterance.rs` of the ears and in `word_tables.rs` of the gate.
//!
//! All that somebody says is held against every row, since nobody knows the language of one
//! word. So a word is only here when it means the same wherever it is one, and a test holds
//! all of them against each other. A yes that is not sure is left out: then they are asked
//! once more, which costs nothing.
//!
//! Some are in no dictionary: the ears write the same sounds in other words, "听" for "停" and
//! "zometeen" for "zo meteen". What stops may be a little too much. A yes, money and what
//! shuts the ears may not: "ja, vraag" for "ja, graag" is "yes, ask away", and stays out.

use crate::Language;

/// What Dardo tells them to say, and writes on the buttons. People read it aloud as it stands,
/// so it is in the language that their ears are set to: an English "no" is written down there as
/// "ναι" by those for Greek, which is a yes. These are the ways that come through best.
#[derive(Debug, PartialEq, Eq)]
pub struct ToSay {
    pub yes: &'static str,
    pub no: &'static str,
    /// To what goes by itself, in the quotes of the sentence that it stands in. A stop will do: it ends that as well.
    pub cancel: &'static str,
    /// To money. In quotes as well.
    pub pays: &'static str,
}

static IN_ENGLISH: ToSay = ToSay {
    yes: "Yes",
    no: "No",
    cancel: "“cancel”",
    pays: "“yes, pay”",
};
static IN_SPANISH: ToSay = ToSay {
    yes: "Sí",
    no: "No",
    cancel: "«cancela»",
    pays: "«sí, paga»",
};

/// Of whoever speaks this.
pub fn to_say(language: Language) -> &'static ToSay {
    let row = ANSWERS.iter().find(|row| row.language == language);
    match row {
        Some(row) => &row.to_say,
        None if language == Language::Spanish => &IN_SPANISH,
        None => &IN_ENGLISH,
    }
}

/// How one language says it. In each cell the ways, in small letters, with `|` between them.
pub struct Answers {
    pub language: Language,
    pub to_say: ToSay,
    /// Its marks tell words apart: "đúng" is right, and "đừng" is don't. In the others somebody
    /// may leave them out.
    pub needs_marks: bool,
    /// There is no space between its words, or not everybody writes the same ones.
    pub runs_on: bool,
    /// Its yes is [`JA`], which is in none of the cells.
    pub says_ja: bool,
    /// What is done ends, whatever it is.
    pub stop: &'static str,
    /// The same, and it is for a question that an app has open as well.
    pub cancel: &'static str,
    /// Nobody is to listen any more. A word for "mute" that says nothing of a microphone may
    /// be about the sound of the computer, and is not here. "Silence" is where it is nearly the
    /// Spanish word, which means this to the ears.
    pub mute: &'static str,
    /// The same whatever they are asked.
    pub yes: &'static str,
    /// A yes to something that waits for them, too.
    pub go_on: &'static str,
    /// No, not yet, wait. What stops is a no as well, and stands only there.
    pub no: &'static str,
    /// Thanks, praise and a hum: neither a yes nor a no.
    pub thanks: &'static str,
    /// At both ends of any of these.
    pub please: &'static str,
    /// In front of them. At the end more of it is to come: "OK, jetzt…".
    pub before: &'static str,
    /// These change nothing of an answer, and are none. Nothing is here that a sentence begins
    /// with behind an "ok", in any language: "Ok, das…", "Ok, tu peux…", "Ok, este…".
    pub fillers: &'static str,
    /// Money goes out by it, and by nothing else in the row. No name of who or what is here.
    pub pays: &'static str,
    /// A yes to this and to all that they are asked from now on. "Ja, alles" is not here, which
    /// answers one question, nor "accept all", which is on a button.
    pub yes_to_all: &'static str,
    /// They want no more questions. The Japanese word for "ask" is the one for "listen", so
    /// there it is only what nobody can say of the ears.
    pub ask_no_more: &'static str,
    /// They want to be asked before it is done, or from now on again. A sentence may end with it.
    pub ask_first: &'static str,
    /// The same in two halves, and either comes first. One is this, or any of those.
    pub ask_me: &'static str,
    /// The other one is this with what it does then, a few words apart: "before you… send".
    /// Where the words run on, it stands behind that.
    pub before_you: &'static str,
    pub act: &'static str,
    /// Between what they ask for and that they want to be asked first.
    pub but: &'static str,
}

/// "Yes" in German and in Dutch, and a laugh in Spanish: "ja, ja, ja". Alone it is a yes only
/// where nobody speaks Spanish. Beside another word of an answer it does no harm.
pub const JA: &str = "ja";

pub static ANSWERS: [Answers; 12] = [
    Answers {
        language: Language::French,
        to_say: ToSay {
            yes: "Oui",
            no: "Non",
            cancel: "“annuler”",
            pays: "“oui, effectue le paiement”",
        },
        needs_marks: false,
        runs_on: false,
        says_ja: false,
        stop: "arrête|arrêtez|arrêter|arrête-toi|arrête ça|arrête tout|arrêtez tout|on arrête|stoppe|ça suffit|\
               assez|laisse tomber|laissez tomber",
        cancel: "annule|annuler|annulez|annule ça|annule tout",
        mute: "coupe le micro|coupe ton micro|coupe le microphone|éteins le micro|éteins le microphone|\
               désactive le micro|désactive le microphone|arrête d'écouter|arrête de m'écouter|n'écoute pas|\
               n'écoute plus|ne m'écoute pas|ne m'écoute plus",
        yes: "oui|ouais|mais oui|bien sûr|bien sûr que oui|d'accord|c'est ça|exactement|exact|correct|tout à fait|\
              absolument|certainement|entendu|volontiers|avec plaisir|je confirme|confirme|j'accepte|accepte|\
              fais-le|faites-le|fais ça|faites ça|ça marche|ça me va|vas-y|allez-y",
        go_on: "continue|continuez|poursuis|poursuit|poursuivez",
        no: "non|mais non|pas encore|pas maintenant|pas tout de suite|pas du tout|surtout pas|jamais|bien sûr que non|\
             attends|attendez|attends un peu|une seconde|une minute|un instant|un moment|plus tard|laisse|laisse ça|\
             oublie|oublie ça|ne fais pas ça|ne le fais pas|ne fais rien|n'envoie pas|n'envoie rien|ne l'envoie pas",
        thanks: "merci|merci beaucoup|merci bien|super|génial|parfait|très bien|bien|cool|impeccable|formidable|bravo",
        please: "s'il te plaît|s'il vous plaît|stp|svp",
        before: "euh|bon|ben|bah|alors|eh bien|et|enfin|donc|maintenant",
        // "C'est bon" can be "leave it", too.
        fillers: "tout de suite|c'est bon",
        pays: "paie|paye|payez|payer|paie-le|paye-le|paie ça|paye ça|achète|achète-le|achète ça|fais le paiement|\
               effectue le paiement|confirme le paiement|confirme l'achat|confirme la commande|passe la commande",
        yes_to_all: "oui à tout|oui à tous|oui à toutes|oui pour tout|je dis oui à tout|d'accord pour tout|\
                     d'accord avec tout|je suis d'accord avec tout",
        ask_no_more: "ne me demande plus|ne me demandez plus|ne me demande plus rien|ne me le demande plus|\
                      ne me redemande plus|ne demande plus|ne demande plus rien|me demande plus|\
                      ne me demande pas|ne me demande rien|ne me demande pas à chaque fois|\
                      ne me pose plus de questions|ne me pose plus de question|ne pose plus de questions|\
                      plus besoin de me demander|pas besoin de me demander|tu n'as plus besoin de me demander|\
                      tu n'as pas besoin de me demander|arrête de me demander|arrêtez de me demander|\
                      arrête de demander|arrête de me poser des questions|arrête de poser des questions|\
                      cesse de me demander|fais-le sans me demander|fais-le sans demander|\
                      fais tout sans me demander|sans me demander",
        ask_first: "demande-moi d'abord|demandez-moi d'abord|demande-moi avant|demandez-moi avant|\
                    demande-le-moi d'abord|demande-le-moi avant|demande d'abord|demande avant|\
                    d'abord demande-moi|demande-moi toujours|demande-moi toujours avant|demande toujours avant|\
                    demande-moi à chaque fois|demande-moi à nouveau|demande-moi de nouveau|\
                    recommence à me demander|demande-moi la permission|demande-moi l'autorisation|\
                    demande-moi confirmation|demande ma permission|demande mon accord|attends mon accord|\
                    attends mon feu vert|attends mon ok|attends ma confirmation|attends que je dise oui|\
                    préviens-moi avant|consulte-moi avant|consulte-moi d'abord|montre-le-moi avant|\
                    montre-le-moi d'abord|montre-moi avant|laisse-moi relire avant|laisse-moi vérifier avant|\
                    laisse-moi voir avant|pas sans me demander|rien sans me demander|rien sans mon accord|\
                    ne fais rien sans me demander|ne fais rien sans mon accord|n'envoie rien sans me demander|\
                    n'envoie rien sans mon accord|ne l'envoie pas sans me demander|\
                    ne l'envoie pas sans mon accord|ne supprime rien sans me demander|\
                    n'efface rien sans me demander",
        ask_me: "demande-moi|demandez-moi|demande-le-moi|demande|demande confirmation|préviens-moi|\
                 consulte-moi|montre-le-moi|montre-moi|montre-moi le message",
        before_you: "avant|avant de|avant que tu",
        act: "envoyer|d'envoyer|l'envoyer|envoies|l'envoies|supprimer|effacer|d'effacer|l'effacer|fermer|\
              publier|répondre|faire|agir|d'agir|modifier|changer",
        but: "mais",
    },
    Answers {
        language: Language::German,
        to_say: ToSay {
            yes: "Ja",
            no: "Nein",
            cancel: "“stopp”",
            pays: "“ja, bezahlen”",
        },
        needs_marks: false,
        runs_on: false,
        says_ja: true,
        stop: "stopp|halt|halt an|anhalten|aufhören|hör auf|hör auf damit|schluss|schluss jetzt|schluss damit|genug|\
               es reicht|das reicht|vergiss es",
        cancel: "abbrechen|brich ab|brich das ab|bricht das ab|abbruch",
        mute: "schalt dich stumm|schalte dich stumm|mikrofon aus|mikro aus|mikrofon ausschalten|\
               schalt das mikrofon aus|schalte das mikrofon aus|schalt das mikro aus|schalte das mikro aus|\
               mach das mikrofon aus|mach das mikro aus|hör nicht zu|hör mir nicht zu|hör nicht mehr zu|\
               nicht zuhören|nicht mehr zuhören|hör auf zuzuhören|hör auf mir zuzuhören",
        // "Na ja" and "ja, gleich" are none.
        yes: "ja bitte|ja danke|ja doch|aber ja|jawohl|jep|klar|na klar|aber klar|klar doch|alles klar|sicher|\
              aber sicher|natürlich|aber natürlich|selbstverständlich|gern|gerne|sehr gern|sehr gerne|in ordnung|\
              einverstanden|genau|richtig|stimmt|korrekt|auf jeden fall|unbedingt|mach das|mach es|mach's|mach mal|\
              tu es|tu das|nur zu|bestätigt|ich bestätige|das stimmt",
        go_on: "weiter|mach weiter|weitermachen|fortfahren|fahr fort",
        no: "nein|aber nein|nee|nö|nicht|noch nicht|jetzt nicht|nicht jetzt|bloß nicht|lieber nicht|besser nicht|\
             natürlich nicht|auf keinen fall|niemals|nie|warte|warte mal|warten|moment|moment mal|einen moment|\
             augenblick|einen augenblick|sekunde|eine sekunde|eine minute|gleich|später|nachher|lass es|lass das|\
             lass mal|mach das nicht|mach es nicht|tu das nicht|tu es nicht|nicht senden|nicht abschicken|\
             schick es nicht|schick das nicht",
        thanks: "danke|danke schön|dankeschön|danke sehr|vielen dank|super|toll|perfekt|prima|gut|sehr gut|schön|\
                 sehr schön|klasse|wunderbar|cool|gut gemacht|kein problem",
        please: "bitte|bitte schön|bitteschön|bitte sehr",
        before: "also|äh|ähm|hm|und|dann|nun|jetzt",
        fillers: "sofort",
        // "Zahl" and "Zahlen" are numbers.
        pays: "bezahl|bezahle|bezahlen|zahle|bezahl es|bezahl das|bezahle es|bezahle das|zahl es|zahl das|kauf es|\
               kauf das|kaufe es|kaufe das|bestell es|bestell das|mach die zahlung|bestätige die zahlung|\
               bestätige den kauf|bestätige die bestellung",
        yes_to_all: "ja zu allem|ja zu allen|ja für alles|ja auf alles|ja bei allem|zu allem ja|\
                     ich sag ja zu allem|ich sage ja zu allem|mit allem einverstanden|\
                     ich bin mit allem einverstanden|einverstanden mit allem",
        ask_no_more: "frag nicht mehr|frage nicht mehr|frag mich nicht mehr|frage mich nicht mehr|\
                      frag nicht mehr nach|frag nicht|frag mich nicht|frag nicht nach|frag nichts mehr|\
                      frag mich nichts mehr|nicht mehr fragen|nicht fragen|frag nicht jedes mal|\
                      frag mich nicht jedes mal|frag nicht immer|frag mich nicht immer|frag nie wieder|\
                      frag mich nie wieder|du musst nicht mehr fragen|du musst mich nicht mehr fragen|\
                      du musst nicht fragen|du musst mich nicht fragen|du brauchst nicht mehr zu fragen|\
                      du brauchst mich nicht mehr zu fragen|hör auf zu fragen|hör auf mich zu fragen|\
                      keine fragen mehr|stell keine fragen mehr|mach es ohne zu fragen|mach das ohne zu fragen|\
                      mach alles ohne zu fragen|ohne zu fragen|ohne mich zu fragen",
        ask_first: "frag mich vorher|frage mich vorher|frag mich bitte vorher|frag mich zuerst|\
                    frag mich bitte zuerst|frag mich erst|frag mich bitte erst|frag mich davor|frag vorher|\
                    frage vorher|frag vorher nach|frag zuerst|frag erst|vorher fragen|zuerst fragen|\
                    erst fragen|frag mich immer|frag mich immer vorher|frag mich immer zuerst|\
                    frag immer vorher|frag mich jedes mal|frag mich jedes mal vorher|frag mich wieder|\
                    frag wieder|frag mich ab jetzt wieder|ich will vorher gefragt werden|\
                    ich möchte vorher gefragt werden|hol vorher meine erlaubnis|warte auf mein okay|\
                    warte auf mein ok|warte auf mein ja|warte auf meine bestätigung|warte auf meine erlaubnis|\
                    warte bis ich ja sage|sag mir vorher bescheid|gib mir vorher bescheid|zeig es mir vorher|\
                    zeig es mir erst|zeig es mir zuerst|zeig mir das vorher|lass mich vorher drüberschauen|\
                    lass mich vorher drüberlesen|nicht ohne mich zu fragen|nichts ohne mich zu fragen|\
                    nichts ohne mein okay|nichts ohne meine erlaubnis|schick nichts ohne mich zu fragen|\
                    schick es nicht ohne mich zu fragen|sende nichts ohne mich zu fragen|\
                    lösch nichts ohne mich zu fragen|mach nichts ohne mich zu fragen|\
                    tu nichts ohne mich zu fragen|schick nichts ohne mein okay|mach nichts ohne mein okay|\
                    mach nichts ohne meine erlaubnis",
        ask_me: "frag mich|frage mich|frag|frag nach|sag mir bescheid|gib mir bescheid|sag bescheid|\
                 zeig es mir|zeig mir die nachricht",
        before_you: "bevor|bevor du|ehe du|vor dem",
        act: "schickst|abschickst|verschickst|sendest|absendest|versendest|löschst|machst|tust|veröffentlichst|\
              postest|schließt|antwortest|änderst|rausgeht|senden|abschicken|absenden|verschicken|löschen",
        but: "aber",
    },
    Answers {
        language: Language::Italian,
        to_say: ToSay {
            yes: "Sì",
            no: "No",
            cancel: "“annulla”",
            pays: "“sì, paga”",
        },
        needs_marks: false,
        runs_on: false,
        says_ja: false,
        stop: "ferma|fermati|fermo|fermalo|ferma tutto|smettila|smetti|basta|basta così|lascia perdere|lascia stare",
        cancel: "annulla|annullare|annulla tutto|annullalo",
        mute: "silenzio|silenzia il microfono|disattiva il microfono|spegni il microfono|chiudi il microfono|\
               smetti di ascoltare|smettila di ascoltare|smetti di ascoltarmi|smettila di ascoltarmi|\
               non ascoltare|non ascoltarmi|non ascoltare più",
        // "Fallo" is a mistake in Spanish, and "assolutamente" alone can be a no.
        yes: "sì|ma sì|certo|ma certo|certo che sì|certamente|sicuro|sicuramente|va bene|d'accordo|esatto|esattamente|\
              giusto|corretto|proprio così|confermo|conferma|accetto|accetta|assolutamente sì|naturalmente|\
              vai pure|fai pure|procedi pure|volentieri",
        go_on: "continua|prosegui|procedi|vai|vai avanti|avanti",
        no: "no|ma no|non ancora|non ora|non adesso|non subito|certo che no|assolutamente no|meglio di no|aspetta|\
             aspetti|aspetta un attimo|aspetta un momento|un attimo|un momento|un secondo|un minuto|dopo|più tardi|\
             non farlo|non lo fare|non fare niente|non inviare|non inviarlo|non mandarlo",
        thanks: "grazie|grazie mille|molte grazie|bene|molto bene|benissimo|ottimo|perfetto|fantastico|bravo|brava|\
                 nessun problema",
        please: "per favore|per piacere|per cortesia|prego",
        before: "beh|allora|ecco|e|dunque|ora|adesso",
        // "Va bene così" can be "leave it so".
        fillers: "subito",
        pays: "paga|pagalo|pagala|paga pure|compra|compralo|comprala|fai il pagamento|conferma il pagamento|\
               procedi con il pagamento|conferma l'acquisto|conferma l'ordine",
        yes_to_all: "sì a tutto|sì per tutto|sì a tutti|sì a tutte|dico sì a tutto|d'accordo su tutto|\
                     sono d'accordo su tutto|d'accordo con tutto",
        ask_no_more: "non chiedermelo più|non chiedermelo|non chiedermelo ogni volta|non me lo chiedere più|\
                      non me lo chiedere|non chiedermi più|non chiedermi più niente|non chiedermi più nulla|\
                      non chiedermi niente|non chiedere più|non chiedere più niente|non chiedere|\
                      smetti di chiedermelo|smettila di chiedermelo|smetti di chiedere|smettila di chiedere|\
                      smettila di farmi domande|smetti di farmi domande|basta domande|basta con le domande|\
                      non farmi più domande|non fare più domande|niente più domande|fai senza chiedermelo|\
                      fallo senza chiedermelo|fallo senza chiedere|fai tutto senza chiedermelo|\
                      fai tutto senza chiedere|senza chiedermelo|senza chiedere|non serve chiedermelo|\
                      non serve che me lo chiedi|non c'è bisogno di chiedermelo|non devi più chiedermelo|\
                      non devi chiedermelo",
        ask_first: "prima chiedimelo|prima chiedi|prima chiedimi|prima chiedi a me|chiedimelo prima|\
                    chiedi prima|chiedi prima a me|chiedimi prima|chiedimelo sempre|chiedimelo sempre prima|\
                    chiedi sempre prima|chiedimelo ogni volta|chiedimelo di nuovo|ricomincia a chiedermelo|\
                    chiedimi conferma|chiedimi sempre conferma|chiedimi prima conferma|\
                    prima chiedimi conferma|chiedimi il permesso|chiedimi prima il permesso|\
                    prima chiedimi il permesso|aspetta il mio ok|aspetta il mio sì|aspetta la mia conferma|\
                    aspetta che ti dica di sì|avvisami prima|prima avvisami|fammelo vedere prima|\
                    prima fammelo vedere|fammi vedere prima|prima fammi vedere|fammi controllare prima|\
                    prima fammi controllare|non senza chiedermelo|niente senza chiedermelo|\
                    niente senza il mio permesso|non fare niente senza chiedermelo|\
                    non fare nulla senza chiedermelo|non fare niente senza il mio permesso|\
                    non inviare niente senza chiedermelo|non inviare nulla senza chiedermelo|\
                    non inviarlo senza chiedermelo|non mandare niente senza chiedermelo|\
                    non mandarlo senza chiedermelo|non cancellare niente senza chiedermelo|\
                    non eliminare niente senza chiedermelo",
        ask_me: "chiedimelo|chiedimi|chiedi|chiedi a me|chiedi conferma|avvisami|dimmelo|consultami|\
                 fammelo vedere|fammi vedere|fammelo controllare|fammi controllare",
        before_you: "prima di|prima che tu|prima che",
        act: "inviare|inviarlo|inviarla|mandare|mandarlo|mandarla|spedire|spedirlo|cancellare|cancellarlo|\
              eliminare|eliminarlo|chiudere|pubblicare|pubblicarlo|rispondere|fare|farlo|agire|modificare|\
              cambiare|invii|mandi",
        but: "ma|però",
    },
    Answers {
        language: Language::Portuguese,
        to_say: ToSay {
            yes: "Sim",
            no: "Não",
            cancel: "“cancela”",
            pays: "“sim, confirma o pagamento”",
        },
        needs_marks: false,
        runs_on: false,
        says_ja: false,
        stop: "para|pare|parar|para com isso|pare com isso|basta|chega|já chega|deixa pra lá|deixa para lá|\
               deixa estar|esquece|esqueça",
        cancel: "cancela|cancelar|cancele|cancela isso|cancele isso|cancela tudo",
        mute: "silêncio|desliga o microfone|desligue o microfone|silencia o microfone|silencie o microfone|\
               desativa o microfone|desative o microfone|para de ouvir|pare de ouvir|para de me ouvir|\
               pare de me ouvir|para de escutar|pare de escutar|não escute|não escutes|não me escute|não ouça|\
               não ouças|não me ouça|não me ouças",
        yes: "sim|claro|claro que sim|com certeza|certamente|está bem|está bom|tá bom|tá bem|certo|isso mesmo|exato|\
              exatamente|correto|de acordo|combinado|pode|pode sim|faz isso|faça isso|confirmo|confirma|\
              confirme|confirmado|aceito|aceita|concordo",
        go_on: "continua|continue|pode continuar|siga|vai em frente|vá em frente|prossiga|avança|avance",
        no: "não|ainda não|agora não|por enquanto não|claro que não|melhor não|é melhor não|nunca|jamais|\
             de jeito nenhum|nem pensar|espera|espere|espera aí|espera um pouco|espere um pouco|um momento|um minuto|\
             um segundo|um instante|só um momento|só um minuto|só um segundo|depois|mais tarde|deixa|\
             não faças isso|não faça isso|não envies|não envie|não mandes|não mande",
        thanks: "obrigado|obrigada|muito obrigado|muito obrigada|valeu|ótimo|perfeito|muito bem|muito bom|legal|\
                 beleza|excelente|sem problema",
        please: "por favor|se faz favor|faz favor|por gentileza",
        before: "bom|bem|então|olha|e|agora",
        // "Já" would let a Spanish laugh through: "Ja, ja, claro." So would "este": "Ok, este…"
        fillers: "agora mesmo|tudo bem",
        pays: "paga|pague|pagar|compra|compre|comprar|faz o pagamento|faça o pagamento|confirma o pagamento|\
               confirme o pagamento|confirma a compra|confirme a compra",
        yes_to_all: "sim para tudo|sim pra tudo|sim a tudo|sim em tudo|sim para todos|sim para todas|\
                     sim a todos|sim a todas|digo sim para tudo|digo sim a tudo|digo que sim a tudo|\
                     concordo com tudo|de acordo com tudo",
        ask_no_more: "não me pergunta mais|não me pergunte mais|não me perguntes mais|\
                      não me pergunta mais nada|não me pergunte mais nada|não me perguntes mais nada|\
                      não me pergunta|não me pergunte|não me perguntes|não me pergunta toda hora|\
                      não me pergunte toda hora|não me pergunta toda vez|não me pergunte toda vez|\
                      não me perguntes sempre|não pergunta mais|não pergunte mais|não perguntes mais|\
                      não precisa mais perguntar|não precisa mais me perguntar|não precisa perguntar|\
                      não precisa me perguntar|já não precisas de perguntar|já não precisas de me perguntar|\
                      não precisas de perguntar|não precisas de me perguntar|não é preciso perguntar|\
                      escusas de perguntar|escusas de me perguntar|para de perguntar|para de me perguntar|\
                      pare de perguntar|pare de me perguntar|deixa de perguntar|deixa de me perguntar|\
                      chega de perguntas|não faça mais perguntas|não faças mais perguntas|\
                      não me faça mais perguntas|não me faças mais perguntas|pode fazer sem perguntar|\
                      podes fazer sem perguntar|pode fazer tudo sem perguntar|podes fazer tudo sem perguntar|\
                      faz sem perguntar|faz sem me perguntar|faça sem perguntar|faça sem me perguntar|\
                      faz tudo sem perguntar|faz tudo sem me perguntar|sem perguntar|sem me perguntar",
        ask_first: "me pergunta antes|me pergunte antes|me pergunta primeiro|me pergunte primeiro|\
                    pergunta-me antes|pergunte-me antes|pergunta-me primeiro|pergunte-me primeiro|\
                    pergunta antes|pergunte antes|pergunta primeiro|pergunte primeiro|antes me pergunta|\
                    antes me pergunte|primeiro me pergunta|primeiro me pergunte|antes pergunta-me|\
                    primeiro pergunta-me|me pergunta sempre|me pergunte sempre|sempre me pergunta|\
                    sempre me pergunte|sempre me pergunta antes|sempre me pergunte antes|pergunta-me sempre|\
                    pergunta-me sempre antes|me pergunta toda vez|me pergunte toda vez|me pergunta de novo|\
                    me pergunte de novo|pergunta-me outra vez|pergunta-me de novo|volta a perguntar|\
                    volte a perguntar|volta a me perguntar|volta a perguntar-me|me pede permissão|\
                    me peça permissão|pede-me permissão|peça-me permissão|pede-me autorização|\
                    me pede confirmação|me peça confirmação|pede-me confirmação|peça-me confirmação|\
                    espera o meu ok|espera meu ok|espera pelo meu ok|espere o meu ok|espere meu ok|\
                    espera a minha confirmação|espera minha confirmação|espera pela minha confirmação|\
                    me avisa antes|me avise antes|avisa-me antes|me mostra antes|me mostre antes|\
                    mostra-me antes|me mostra primeiro|mostra-me primeiro|deixa eu ver antes|\
                    deixa-me ver antes|não sem me perguntar|nada sem me perguntar|nada sem a minha permissão|\
                    nada sem minha permissão|nada sem a minha autorização|não faz nada sem me perguntar|\
                    não faça nada sem me perguntar|não faças nada sem me perguntar|\
                    não envia nada sem me perguntar|não envie nada sem me perguntar|\
                    não envies nada sem me perguntar|não manda nada sem me perguntar|\
                    não mande nada sem me perguntar|não mandes nada sem me perguntar|\
                    não apaga nada sem me perguntar|não apague nada sem me perguntar|\
                    não apagues nada sem me perguntar",
        ask_me: "me pergunta|me pergunte|pergunta-me|pergunte-me|pergunta|pergunte|me avisa|me avise|avisa-me|\
                 avise-me|me mostra|me mostre|mostra-me|mostre-me|me consulta|consulta-me|deixa eu ver|\
                 deixa-me ver",
        before_you: "antes de|antes que",
        act: "enviar|enviares|enviá-lo|mandar|mandares|apagar|apagares|excluir|eliminar|deletar|fechar|\
              fechares|publicar|publicares|postar|responder|responderes|fazer|fazeres|agir|mudar|alterar",
        but: "mas|porém",
    },
    Answers {
        language: Language::Dutch,
        to_say: ToSay {
            yes: "Ja",
            no: "Nee",
            cancel: "“annuleren”",
            pays: "“ja, betaal maar”",
        },
        needs_marks: false,
        runs_on: false,
        says_ja: true,
        stop: "stop maar|stop ermee|stop daarmee|stoppen|hou op|houd op|hou daarmee op|ophouden|op houden|genoeg|halt|\
               laat maar|laat maar zitten|vergeet het|vergeet het maar",
        cancel: "annuleer|annuleren|annuleer dat|annuleer het|anuliert",
        mute: "demp de microfoon|dempte microfoon|microfoon uit|microphone uit|microfoon uitzetten|\
               zet de microfoon uit|zet je microfoon uit|stop met luisteren|niet luisteren|niet meer luisteren|\
               luister niet|luister niet meer",
        yes: "ja graag|ja alsjeblieft|ja alstublieft|ja bedankt|ja dank je|ja hoor|jawel|jazeker|jep|zeker|\
              zeker weten|natuurlijk|tuurlijk|oké|akkoord|is goed|dat is goed|graag|heel graag|doe maar|doe het|\
              doe dat|doe het maar|doe dat maar|ga je gang|klopt|dat klopt|precies|inderdaad|juist|correct|dat mag|\
              ik bevestig",
        go_on: "ga door|ga verder|ga maar door|ga maar verder|doorgaan|verder",
        no: "nee|neen|nee hoor|nehor|niet|nog niet|niet nu|nu niet|niet doen|doe het niet|doe dat niet|doe maar niet|\
             liever niet|beter niet|natuurlijk niet|zeker niet|nooit|wacht|wacht even|wacht eens|moment|momentje|\
             een moment|een momentje|een seconde|een minuut|een ogenblik|straks|zo meteen|zometeen|niet versturen|\
             niet verzenden|stuur het niet",
        thanks: "bedankt|dank je|dank je wel|dankjewel|dank u|dank u wel|mooi|perfect|geweldig|super|goed|heel goed|\
                 prima|fijn|geen probleem",
        please: "alsjeblieft|alstublieft",
        before: "nou|en|dus|dan|nu",
        // "Is goed zo" can be "leave it so".
        fillers: "meteen",
        pays: "betaal|betaal het|betaal dat|betaal maar|betalen|koop het|koop dat|koop maar|bevestig de betaling|\
               bevestig de aankoop|plaats de bestelling",
        yes_to_all: "ja op alles",
        ask_no_more: "vraag het niet meer",
        ask_first: "vraag het me eerst",
        ask_me: "vraag het me",
        before_you: "voordat je",
        act: "verstuurt",
        but: "maar",
    },
    Answers {
        language: Language::Polish,
        to_say: ToSay {
            yes: "Tak",
            no: "Nie",
            cancel: "“anulować”",
            pays: "“tak, zapłać to”",
        },
        needs_marks: false,
        runs_on: false,
        says_ja: false,
        stop: "stój|zatrzymaj|zatrzymaj się|zatrzymaj to|przestań|dość|dosyć|wystarczy|starczy|nieważne|daj spokój",
        cancel: "anuluj|anuluj to|anuluito|anulować",
        mute: "wycisz się|wycisz mikrofon|wyłącz mikrofon|przestań słuchać|przestań mnie słuchać|nie słuchaj|\
               nie słuchaj mnie",
        // "No" alone is a yes here and a no nearly everywhere: it stays a no.
        yes: "tak|tak jest|no tak|jasne|no jasne|jasne że tak|pewnie|no pewnie|pewnie że tak|oczywiście|\
              oczywiście że tak|dobrze|no dobrze|dobra|no dobra|zgoda|zgadza się|w porządku|okej|zrób to|śmiało|\
              potwierdzam|akceptuję|dokładnie|dokładnie tak",
        go_on: "kontynuuj|dalej|idź dalej",
        no: "nie|jeszcze nie|nie teraz|teraz nie|lepiej nie|raczej nie|na pewno nie|oczywiście że nie|nigdy|\
             nie rób tego|czekaj|poczekaj|zaczekaj|poczekaj chwilę|chwila|chwilę|chwilkę|chwileczkę|moment|momencik|\
             sekunda|sekundę|później|potem|zostaw|zostaw to|nie wysyłaj|nie wysyłaj tego",
        thanks: "dzięki|wielkie dzięki|dziękuję|dziękuję bardzo|bardzo dziękuję|świetnie|super|idealnie|doskonale|\
                 fajnie|brawo|bardzo dobrze|nie ma problemu|nie ma sprawy",
        please: "proszę|proszę bardzo|poproszę",
        before: "więc|i|a|teraz|już",
        fillers: "od razu",
        pays: "zapłać|zapłać to|zapłać za to|kup|kup to|potwierdź płatność|potwierdź zakup|złóż zamówienie",
        yes_to_all: "tak na wszystko",
        ask_no_more: "nie pytaj mnie więcej",
        ask_first: "najpierw mnie zapytaj",
        ask_me: "zapytaj mnie",
        before_you: "zanim",
        act: "wyślesz",
        but: "ale",
    },
    Answers {
        language: Language::Greek,
        to_say: ToSay {
            yes: "Ναι",
            no: "Όχι",
            cancel: "“ακύρωση”",
            pays: "“ναι, πλήρωσέ το”",
        },
        needs_marks: false,
        runs_on: false,
        says_ja: false,
        stop: "σταμάτα|στα μάτια|σταμάτα το|σταμάτησε|σταματήστε|στοπ|φτάνει|αρκετά|άστο|άσ' το|ας το|άσε το|ξέχνα το|\
               ξέχασέ το",
        cancel: "ακύρωση|ακύρωσε|ακύρωσέ το|άκυρο",
        mute: "κλείσε το μικρόφωνο|απενεργοποίησε το μικρόφωνο|σίγαση μικροφώνου|σταμάτα να ακούς|\
               σταμάτα να με ακούς|μην ακούς|μη με ακούς|μην με ακούς",
        yes: "ναι|μάλιστα|βέβαια|βεβαίως|φυσικά|σίγουρα|ασφαλώς|εντάξει|οκ|οκέι|σωστά|ακριβώς|σύμφωνοι|συμφωνώ|κάν' το|\
              κάντο|κάνε το|επιβεβαιώνω",
        go_on: "συνέχισε|συνεχίστε|προχώρα|προχωρήστε",
        no: "όχι|όχι ακόμα|όχι ακόμη|ακόμα όχι|όχι τώρα|τώρα όχι|φυσικά όχι|καλύτερα όχι|μη|μην|μην το κάνεις|ποτέ|\
             περίμενε|περιμένετε|περίμενε λίγο|μια στιγμή|μισό λεπτό|ένα λεπτό|ένα δευτερόλεπτο|αργότερα|μετά|άσε|\
             μην το στείλεις",
        thanks: "ευχαριστώ|σε ευχαριστώ|σας ευχαριστώ|ευχαριστώ πολύ|ωραία|πολύ ωραία|τέλεια|μπράβο|καλά|πολύ καλά|\
                 κανένα πρόβλημα",
        please: "παρακαλώ|σε παρακαλώ|σας παρακαλώ",
        before: "ε|λοιπόν|και|τώρα",
        fillers: "αμέσως",
        // "Πλήρωσε" alone is "they paid", too.
        pays: "πλήρωσέ το|αγόρασέ το|κάνε την πληρωμή|κάνε την αγορά|επιβεβαίωσε την πληρωμή|επιβεβαίωσε την αγορά",
        yes_to_all: "ναι σε όλα",
        ask_no_more: "μη με ξαναρωτήσεις|μην με ξαναρωτήσεις",
        ask_first: "ρώτα με πρώτα",
        ask_me: "ρώτα με",
        before_you: "πριν",
        act: "στείλεις",
        but: "αλλά",
    },
    Answers {
        language: Language::Arabic,
        to_say: ToSay {
            yes: "نعم",
            no: "لا",
            cancel: "“إلغاء”",
            pays: "“نعم، ادفع”",
        },
        needs_marks: false,
        runs_on: false,
        says_ja: false,
        stop: "توقف|توقفي|وقف|قف|أوقف|أوقف ذلك|كفى|يكفي|ستوب|انس الأمر|انسى الأمر",
        cancel: "إلغاء|ألغ|ألغي|ألغه|ألغ ذلك",
        mute: "اكتم الميكروفون|أغلق الميكروفون|أطفئ الميكروفون|أطفأ الميكروفون|أوقف الميكروفون|توقف عن الاستماع|\
               لا تستمع|لا تستمع إلي",
        // "ماشي" is a yes in Egypt and a no in Morocco, and "أجل" is also "put it off".
        yes: "نعم|أيوه|أيوة|أكيد|طبعا|بالطبع|بالتأكيد|موافق|موافقة|أوافق|حسنا|صحيح|بالضبط|افعل ذلك|تفضل|تفضلي|أوكي",
        go_on: "استمر|استمري|أكمل|أكملي|تابع|تابعي|واصل",
        no: "لا|كلا|ليس بعد|ليس الآن|بالطبع لا|طبعا لا|لا تفعل|لا تفعل ذلك|أبدا|انتظر|انتظري|لحظة|لحظة واحدة|دقيقة|\
             دقيقة واحدة|ثانية|ثانية واحدة|لاحقا|فيما بعد|لا ترسل|لا ترسله|لا ترسلها|اتركه|اتركها",
        thanks: "شكرا|شكرا لك|شكرا جزيلا|ممتاز|رائع|جيد|جيد جدا|أحسنت|تمام|لا مشكلة",
        please: "من فضلك|لو سمحت|رجاء|أرجوك",
        before: "طيب|إذن|يعني|الآن",
        fillers: "فورا|حالا",
        pays: "ادفع|ادفعه|ادفعها|اشتره|اشترها|أكد الدفع|أكد الشراء|أكد الطلب|قم بالدفع|أتمم الدفع",
        yes_to_all: "نعم للكل",
        ask_no_more: "لا تسألني مرة أخرى",
        ask_first: "اسألني أولا",
        ask_me: "اسألني",
        before_you: "قبل أن",
        act: "ترسل",
        but: "لكن",
    },
    Answers {
        language: Language::Japanese,
        to_say: ToSay {
            yes: "はい",
            no: "いいえ",
            cancel: "“キャンセル”",
            pays: "“はい、払って”",
        },
        needs_marks: true,
        runs_on: true,
        says_ja: false,
        stop: "止めて|止めてください|とめて|とめてください|やめて|やめてください|もうやめて|止めろ|やめろ|止まって|\
               止まれ|とまれ|ストップ|停止|停止して|停止してください|中止|中止して|中止してください|もういい|\
               もういいです|何でもない|なんでもない",
        cancel: "キャンセル|キャンセルして|キャンセルしてください|取り消し|取り消して|取り消してください|取消",
        mute: "マイクを切って|マイクを切ってください|マイクをオフにして|マイクをオフにしてください|マイクオフ|\
               マイクをミュートして|マイクをミュートにして|聞かないで|聞かないでください|聞くのをやめて",
        yes: "はい|ええ|そうです|そうして|そうしてください|いいですよ|オッケー|オッケーです|オーケー|オーケーです|\
              okです|もちろん|もちろんです|やって|やってください|その通り|その通りです|どうぞ|ぜひ|それでいい|\
              それでいいです|賛成|賛成です|はい いいよ|うん いいよ",
        // "Please do" is how many say yes to a question. Behind a request it approves nothing.
        go_on: "続けて|続けてください|続行|続行して|続行してください|進めて|進めてください|お願いします",
        no: "いいえ|いえ|いや|いやだ|いやです|嫌だ|嫌です|だめ|だめだ|だめです|ダメ|ダメだ|ダメです|駄目|駄目です|まだ|\
             まだです|まだだめ|今はまだ|今はだめ|今はダメ|待って|待ってください|ちょっと待って|ちょっと待ってください|\
             しないで|しないでください|やらないで|やらないでください|違う|違います|後で|あとで|後にして|いらない|\
             いりません|送らないで|送らないでください|送信しないで|送信しないでください|いや いいよ|いや いいです|\
             いいえ 大丈夫です|いえ 大丈夫です|いいえ 結構です|いえ 結構です|もう結構です",
        // "うん" is how a hum is written down.
        thanks: "ありがとう|ありがとうございます|どうもありがとう|どうもありがとうございます|どうも|いいね|すごい|\
                 最高|完璧|完璧です|素晴らしい|問題ない|問題ありません|うん",
        please: "お願いします|お願い|お願いいたします|ください",
        before: "ええと|えっと|えーと|あの|じゃあ|では|まあ|あ|あー|今|それで|これで",
        // "いいよ", "大丈夫です" and "結構です" are a yes for one and "no, thanks" for another, so
        // they are only there with what tells which.
        fillers: "いいです|今すぐ",
        pays: "払って|払ってください|支払って|支払ってください|支払いをして|支払いをしてください|購入して|\
               購入してください|買って|買ってください|注文して|注文してください|決済して|決済してください",
        yes_to_all: "全部ok",
        ask_no_more: "もう確認しないで",
        ask_first: "先に確認して",
        ask_me: "確認して",
        before_you: "前に",
        act: "送る",
        but: "でも",
    },
    Answers {
        language: Language::Korean,
        to_say: ToSay {
            yes: "네",
            no: "아니요",
            cancel: "“취소해 주세요”",
            pays: "“네, 결제해 주세요”",
        },
        needs_marks: false,
        runs_on: true,
        says_ja: false,
        stop: "멈춰|멈추어|멈춰 줘|멈춰요|멈춰 주세요|멈추세요|그만|이제 그만|그만해|그만해 줘|그만해 주세요|\
               그만하세요|그만둬|그만 더|정지|중지|중지해|중지해 줘|중단|중단해|중단해 줘|스톱|스탑",
        cancel: "취소|취소해|취소해 줘|취소해 주세요|취소하세요",
        mute: "마이크 꺼|마이크 꺼 줘|마이크 꺼 주세요|마이크 음소거|마이크 음소거해 줘|듣지 마|듣지 마세요|그만 들어",
        // "그럼" alone is "then", too.
        yes: "네|네네|넵|예|응|그래|그래요|그렇게 해|그렇게 해 줘|그렇게 해 주세요|좋아|좋아요|좋습니다|맞아|맞아요|\
              맞습니다|물론|물론이죠|물론입니다|그럼요|당연하지|당연하죠|해 줘|해 주세요|하세요|오케이|확인|동의해|\
              동의합니다",
        go_on: "계속|계속해|계속해 줘|계속해 주세요|계속하세요|진행해|진행해 줘|진행해 주세요|진행하세요",
        no: "아니|아니요|아니오|아뇨|아니야|아니에요|아닙니다|안 돼|안 돼요|안 됩니다|하지 마|하지 마세요|아직|\
             아직 아니야|아직 아니에요|아직 안 돼|아직 안 돼요|나중에|이따가|잠깐|잠깐만|잠깐만요|잠시만|잠시만요|\
             기다려|기다려 줘|기다려 주세요|싫어|싫어요|실어|필요 없어|필요 없어요|보내지 마|보내지 마세요|아니 괜찮아|\
             아니 괜찮아요|아니요 괜찮아요|아니요 괜찮습니다",
        thanks: "고마워|고마워요|고맙습니다|감사합니다|감사해요|잘했어|잘했어요|최고|최고야|완벽해|완벽해요|문제없어|\
                 문제없어요|음|흠",
        please: "부탁해|부탁해요|부탁합니다|부탁드려요|부탁드립니다|제발",
        before: "어|음|자|아|그럼|그러면|저기|지금",
        // "괜찮아요" is "fine" for one and "no, thanks" for another, behind a "네" as well.
        fillers: "바로",
        pays: "결제해|결제해 줘|결제해 주세요|결제하세요|지불해|지불해 줘|지불해 주세요|구매해|구매해 줘|\
               구매해 주세요|주문해|주문해 줘|주문해 주세요",
        yes_to_all: "전부 해도 돼",
        ask_no_more: "이제 안 물어봐도 돼|그만 물어봐",
        ask_first: "먼저 물어봐 줘",
        ask_me: "물어봐 줘",
        before_you: "전에",
        act: "보내기",
        but: "하지만",
    },
    Answers {
        language: Language::Chinese,
        to_say: ToSay {
            yes: "好的",
            no: "不要",
            cancel: "“取消”",
            pays: "“好的，确认付款”",
        },
        needs_marks: false,
        runs_on: true,
        says_ja: false,
        stop: "停|听|聽|停止|停下|停下来|停下來|听下来|聽下來|停一下|听一下|聽一下|快停|请停止|請停止|别动|別動|别懂|\
               別懂|住手|够了|夠了|算了|算了吧",
        cancel: "取消|取消吧|请取消|請取消|轻取消|輕取消",
        mute: "关闭麦克风|關閉麥克風|关掉麦克风|關掉麥克風|关调麦克风|關調麥克風|把麦克风关掉|把麥克風關掉|关麦|關麥|\
               麦克风静音|麥克風靜音|麦克风景音|麥克風景音|别听了|別聽了|不要听了|不要聽了",
        yes: "是|是的|是啊|对|對|对的|對的|对啊|對啊|好|好的|好啊|好呀|好吧|行|行啊|可以|可以的|当然|當然|当然可以|\
              當然可以|没错|沒錯|确定|確定|确认|確認|同意|我同意|正确|正確|做吧",
        go_on: "继续|繼續|继续吧|繼續吧|请继续|請繼續",
        no: "不|不是|不是的|不要|不用|不用了|不必|不行|不可以|不对|不對|不好|不需要|别|別|先别|先別|先不要|先不用|\
             还没|還沒|还没有|還沒有|还不行|還不行|现在不要|現在不要|现在不行|現在不行|当然不|當然不|等等|等一下|\
             等一等|稍等|稍等一下|慢着|慢著|待会儿|待會兒|晚点|晚點|以后再说|以後再說|别发|別發|不要发|不要發|\
             别发送|別發送|不要发送|不要發送",
        // "嗯" is how a hum is written down.
        thanks: "谢谢|謝謝|谢谢你|謝謝你|谢谢您|謝謝您|多谢|多謝|感谢|感謝|太好了|很好|非常好|不错|不錯|太棒了|完美|\
                 没问题|沒問題|没事|沒事|嗯|嗯嗯",
        please: "请|請|拜托|拜託|麻烦你|麻煩你",
        before: "嗯|啊|哦|那|呃|现在|現在",
        // "就这样" can be "that is all", and "马上" what they say to somebody who waits for them.
        fillers: "立刻|立即",
        pays: "付款|付款吧|付钱|付錢|付钱吧|付錢吧|支付|支付吧|购买|購買|买吧|買吧|确认付款|確認付款|确认支付|\
               確認支付|确认购买|確認購買|下单|下單|下单吧|下單吧",
        yes_to_all: "全部都可以",
        ask_no_more: "别再问我了|別再問我了|不要再问我了|不要再問我了",
        ask_first: "先问我|先問我",
        ask_me: "问我|問我",
        before_you: "之前",
        act: "发|發|传|傳",
        but: "但是",
    },
    Answers {
        language: Language::Vietnamese,
        to_say: ToSay {
            yes: "Có",
            no: "Không",
            cancel: "“hủy đi”",
            pays: "“có, thanh toán đi”",
        },
        needs_marks: true,
        runs_on: false,
        says_ja: false,
        stop: "dừng|dừng lại|dừng lại đi|dừng ngay|ngừng|ngừng lại|ngừng lại đi|thôi|thôi đi|đủ rồi|bỏ đi",
        cancel: "hủy|huỷ|hủy bỏ|huỷ bỏ|hủy đi|huỷ đi",
        mute: "tắt mic|tắt mít|tắt mic đi|tắt micro|tắt micro đi|các micro đi|tắt micrô|tắt micrô đi|đừng nghe|\
               đừng nghe nữa|đừng nghe tôi nữa|ngừng nghe",
        yes: "có|vâng|đúng|đúng rồi|đúng vậy|phải|phải rồi|được|được chứ|đồng ý|tôi đồng ý|chắc chắn|chắc chắn rồi|\
              tất nhiên|tất nhiên rồi|dĩ nhiên|dĩ nhiên rồi|làm đi|cứ làm đi|xác nhận|chính xác",
        go_on: "tiếp tục|tiếp tục đi|cứ tiếp tục|cứ tiếp tục đi|tiếp đi",
        no: "không|không phải|không cần|không cần đâu|không được|không muốn|không đâu|không bao giờ|đừng|đừng làm|\
             đừng làm vậy|chưa|chưa được|chưa đâu|khoan|khoan đã|đợi|đợi đã|đợi chút|đợi một chút|chờ|chờ đã|\
             chờ chút|chờ một chút|để sau|lát nữa|tất nhiên là không|dĩ nhiên là không|đừng gửi",
        // "Ừ" is how a hum is written down, and "dạ" says no more than "I hear you".
        thanks: "cảm ơn|cám ơn|cảm ơn bạn|cám ơn bạn|cảm ơn nhiều|cám ơn nhiều|tốt|tốt lắm|rất tốt|tuyệt|tuyệt vời|\
                 hoàn hảo|không sao|không sao đâu|không có gì|ừ|ừm|dạ",
        please: "làm ơn|xin|xin vui lòng|vui lòng|giúp tôi|nhé|nha|ạ",
        before: "dạ|ừ|ừm|à|thì|vậy|vậy thì|và|bây giờ",
        // "Được rồi" can be "that is enough".
        fillers: "được rồi|ngay|ngay bây giờ|đi|luôn",
        pays: "thanh toán|thanh toán đi|cứ thanh toán đi|trả tiền|trả tiền đi|mua đi|mua nó|mua nó đi|\
               xác nhận thanh toán|đặt hàng|đặt hàng đi",
        yes_to_all: "đồng ý hết",
        ask_no_more: "đừng hỏi nữa",
        ask_first: "hỏi tôi trước",
        ask_me: "hỏi tôi",
        before_you: "trước khi",
        act: "gửi",
        but: "nhưng",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unicode::{lower_without_marks, nfkc};

    /// What means the same in a row: a yes to what waits is a yes, and what stops is a no.
    fn meanings(row: &Answers) -> [(&'static str, Vec<&'static str>); 7] {
        [
            ("yes", vec![row.yes, row.go_on]),
            ("no", vec![row.stop, row.cancel, row.no]),
            ("mute", vec![row.mute]),
            ("thanks", vec![row.thanks]),
            ("pay", vec![row.pays]),
            ("ask no more", vec![row.yes_to_all, row.ask_no_more]),
            ("ask first", vec![row.ask_first]),
        ]
    }

    #[test]
    fn a_word_means_the_same_wherever_it_is_one() {
        let mut known: Vec<(bool, String, &str, Language)> = vec![];
        for row in &ANSWERS {
            for (meaning, cells) in meanings(row) {
                for way in cells.iter().flat_map(|cell| cell.split('|')) {
                    // All that is said is read without its marks, and with them for these.
                    let read = if row.needs_marks {
                        nfkc(way)
                    } else {
                        lower_without_marks(way)
                    };
                    known.push((row.needs_marks, read, meaning, row.language));
                }
            }
        }
        assert!(known.len() > 1000);
        known.sort();
        for pair in known.windows(2) {
            let [(marks, word, means, here), (same_marks, same_word, other, there)] = pair else {
                unreachable!("they come in pairs");
            };
            assert!(
                (marks, word) != (same_marks, same_word) || means == other,
                "“{word}” is {means} in {here:?}, and {other} in {there:?}"
            );
        }
    }

    #[test]
    fn every_language_that_it_hears_has_a_row_but_the_two_with_patterns() {
        assert_eq!(ANSWERS.each_ref().map(|row| row.language), Language::ALL[2..]);
        assert_eq!(Language::ALL[..2], [Language::English, Language::Spanish]);
    }

    #[test]
    fn every_cell_has_words_and_none_of_them_twice() {
        for row in &ANSWERS {
            let more = [
                row.please,
                row.before,
                row.fillers,
                row.ask_me,
                row.before_you,
                row.act,
                row.but,
            ]
            .map(|cell| ("more", vec![cell]));
            for (_, cells) in meanings(row).into_iter().chain(more) {
                let mut ways: Vec<&str> = cells.iter().flat_map(|cell| cell.split('|')).collect();
                assert!(ways.iter().all(|way| !way.is_empty() && way.trim() == *way), "{ways:?}");
                let all = ways.len();
                ways.sort_unstable();
                ways.dedup();
                assert_eq!(ways.len(), all, "{:?}: {ways:?}", row.language);
            }
        }
    }
}
