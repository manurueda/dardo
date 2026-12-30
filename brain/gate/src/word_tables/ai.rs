//! How people have something asked of an AI, and how that is put to the AI itself: what `own_words.rs` reads. Data only.
//!
//! In English and in Spanish. A piece that is missing here costs them one question. In the text `AI` stands for the name
//! of the one whose chat is in front and `OTHER` for that of any other, in capitals since all else is in small letters.

/// What stands behind an order to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Then {
    /// The text, or a question that somebody tells: "what the weather is".
    Text,
    /// "If it rains." Without its question mark that would be an order.
    Whether,
    /// "Que busque un tren": to whom it is said that is "busca un tren".
    ToDo,
    /// "For a recipe": whoever wants one may write "give me a recipe".
    Thing,
    /// "About Rome", and so "tell me about Rome".
    About,
}

/// One of the two languages.
pub(crate) struct Language {
    /// Its verbs say who is meant, and what somebody is told to do has a form of its own.
    pub is_spanish: bool,
    /// What stands before an order, beside the courtesies. No "no": that is an order not to.
    pub before: &'static str,
    /// An order up to what is to be written, which is `m`.
    pub orders: &'static [(&'static str, Then)],
    /// Without a name, and the same with it. In "ask Ana" somebody else is asked, so it has to say how the question goes on.
    pub unnamed: &'static [(&'static str, &'static str)],
    /// The same, and what stands behind can name somebody or a place: "type in the search".
    pub unnamed_types: &'static [(&'static str, &'static str)],
    /// They say to go there first: "open ChatGPT and …".
    pub goes_there: &'static str,
    /// What they say behind it to Dardo, and not to the AI: "… and send it", "… and read me the answer".
    pub ends: &'static str,
    /// Behind any order: "please", "can you".
    pub opens: &'static str,
    /// Behind one for a thing, and behind one about something.
    pub wants: &'static str,
    pub is_about: &'static str,
    /// Words that come, go or move when a question that is told is asked.
    pub light: &'static [&'static str],
    /// Who is meant. They stay, in their order.
    pub persons: &'static [&'static str],
    /// The same one, for whoever talks to the AI: "what it thinks" is "what do you think".
    pub is_you: &'static [(&'static str, &'static str)],
    /// Of the persons those that can be left out.
    pub may_go: &'static [&'static str],
}

/// Names that belong to none of the five, and programs that only share the name of one.
pub(crate) const OTHERS: &str = "claude (?:code|desktop)|github co-?pilot|gemini (?:cli|live)|perplexity|deep ?seek|\
    mistral|le chat|meta ai|siri|alexa|codex|open ?code";

pub(crate) static ENGLISH: Language = Language {
    is_spanish: false,
    before: "and|so|then|ok|okay|yes|well|now|just|also|dardo|let's|let me|(?:can|could|would|will) you|\
             (?:i want|i need|i would like|i'd like) (?:you )?to",
    orders: &[
        ("ask {ai},? (?:if|whether) (?P<m>.+)", Then::Whether),
        ("ask {ai},? about (?P<m>.+)", Then::About),
        ("ask {ai},? for (?P<m>.+)", Then::Thing),
        ("ask {ai},? (?P<m>(?:the|an?|some) .+)", Then::Thing),
        ("ask {ai},? to (?P<m>.+)", Then::Text),
        ("ask {ai}[,:]? (?P<m>.+)", Then::Text),
        ("(?:tell|message|text) {ai}[,:]? (?:that |to )?(?P<m>.+)", Then::Text),
        (
            "{writes} (?:(?:to|in|into|on) )?{ai}[,:]? (?:that )?(?P<m>.+)",
            Then::Text,
        ),
        ("{writes}[,:]? (?P<m>.+),? (?:to|in|into|on) {ai}", Then::Text),
    ],
    unnamed: &[
        (
            "ask(?: it)?(?P<m>,? (?:if|whether|to|for|about|how|what|which|who|whose|when|where|why)\\b.+)",
            "ask AI",
        ),
        ("ask(?: it)?(?P<m>: .+)", "ask AI"),
        ("tell it(?P<m>[,:]? .+)", "tell AI"),
    ],
    unnamed_types: &[("{writes}(?: (?:to it|in it|there|here))?(?P<m>[,:]? .+)", "type in AI")],
    goes_there: "(?:open|go to|switch to|use|in|on|with)(?: an?)?(?: new)?(?: (?:tab|window|chat) (?:with|in|on))? {ai}\
                 (?:[,.:]| and| then)* ",
    ends: "(?:,? (?:and|then))+ (?:{sends}|(?:tell|read|show|give) (?:it to )?me\
           (?: what (?:it|he) (?:says|said|answers|answered)| (?:the|its) (?:answer|reply|response)| back| aloud| out loud)*)",
    opens: "(?:(?:hi|hello|hey),? )?(?:AI[,.!:]? )?(?:please,? )?(?:(?:can|could|would|will) you (?:please )?)?(?:tell me )?",
    wants: "(?:(?:give|show|find|get|write|make|create|draw|suggest|recommend)(?: me)? |i (?:want|need|would like) |\
            what(?: is| are|'s) )",
    is_about: "(?:tell me (?:more |something )?about |what (?:do you know|can you tell me) about |what(?: is| are|'s) )",
    light: &[
        "a", "an", "the", "is", "are", "am", "be", "do", "does", "did", "that", "please",
    ],
    persons: &[
        "i", "me", "my", "mine", "myself", "you", "your", "yours", "yourself", "he", "him", "his", "himself", "she",
        "her", "hers", "herself", "it", "its", "itself", "we", "us", "our", "ours", "they", "them", "their", "theirs",
    ],
    is_you: &[
        ("it", "you"),
        ("he", "you"),
        ("she", "you"),
        ("him", "you"),
        ("her", "you"),
        ("its", "your"),
        ("his", "your"),
        ("her", "your"),
        ("itself", "yourself"),
        ("himself", "yourself"),
        ("herself", "yourself"),
    ],
    may_go: &["me", "us"],
};

pub(crate) static SPANISH: Language = Language {
    is_spanish: true,
    before: "y|pues|vale|si|ahora|entonces|tambien|luego|mira|dardo|me|vamos a|si puedes|puedes|podrias|\
             (?:quiero|queria|necesito|me gustaria)(?: que)?",
    orders: &[
        ("{asks} {to}{ai},? (?:que )?si (?P<m>.+)", Then::Whether),
        ("{asks} {to}{ai},? (?:por|sobre|acerca de) (?P<m>.+)", Then::About),
        (
            "{asks} {to}{ai}[,:]? (?:que )?(?P<m>(?:que|quien(?:es)?|cual(?:es)?|cuando|donde|como|cuant[oa]s?|por que) .+)",
            Then::Text,
        ),
        ("{asks} {to}{ai}[,:]? (?P<m>.+)", Then::Text),
        ("{begs} {to}{ai},? que (?P<m>.+)", Then::ToDo),
        ("{begs} {to}{ai}[,:]? (?P<m>.+)", Then::Thing),
        ("{begs} (?P<m>.+) al? {ai}", Then::Thing),
        ("{tells} {to}{ai}[,:]? que (?P<m>.+)", Then::ToDo),
        ("{tells} {to}{ai}[,:]? (?P<m>.+)", Then::Text),
        ("{tells}[,:]? (?P<m>.+) {to}{ai}", Then::Text),
    ],
    unnamed: &[
        (
            "{asks}(?P<m>,? (?:que|si|quien(?:es)?|cual(?:es)?|cuando|donde|como|cuant[oa]s?|por|sobre)\\b.+)",
            "pregunta a AI",
        ),
        ("{asks}(?P<m>: .+)", "pregunta a AI"),
        (
            "{begs}(?P<m>,? (?:que|un[oa]?s?|otr[oa]s?|el|la|los|las|mas|algun[oa]?s?) .+)",
            "pide a AI",
        ),
    ],
    unnamed_types: &[
        ("(?:dile|le digas|decirle)(?P<m>[,:]? .+)", "di a AI"),
        ("{types}(?: (?:ahi|aqui|alli))?(?P<m>[,:]? .+)", "di en AI"),
    ],
    goes_there: "(?:abre|abres|abrir|abras|ve al?|vas al?|vete al?|ir al?|entra en|usa|en|con)(?: una?)?(?: nuev[oa])?\
                 (?: (?:pestana|ventana|chat|conversacion)(?: nuev[oa])? (?:con|en|de))? {ai}(?:[,.:]| y| luego)* ",
    ends: "(?:,? (?:y|e|luego|despues))+ (?:{sends}|(?:me )?(?:dime|dices|di|lee|leeme|cuentame|ensename|muestrame)(?:lo)?\
           (?: (?:lo )?que (?:dice|diga|responde|responda|contesta|conteste|pone|ponga)| (?:la|su) respuesta| en (?:alto|voz alta))*)",
    opens: "(?:hola,? )?(?:AI[,.!:]? )?(?:por favor,? )?(?:(?:me )?(?:puedes|podrias) )?(?:(?:dime|decirme) )?",
    wants: "(?:(?:da|haz|escribe|crea|busca|ensena|muestra|recomienda|sugiere|pon|dibuja)(?:me|nos)? |(?:quiero|necesito) |\
            (?:cual es|cuales son) )",
    is_about: "(?:(?:habla|cuenta|di)(?:me|nos)? (?:mas |algo )?(?:de|del|sobre|acerca de|por) |\
               que (?:es|son|sabes (?:de|del|sobre)) )",
    light: &[
        "el", "la", "los", "las", "lo", "un", "una", "unos", "unas", "es", "son", "eres", "esta", "estan", "estas",
        "porfa",
    ],
    persons: &[
        "yo", "me", "mi", "mis", "tu", "tus", "te", "ti", "usted", "ella", "ellos", "ellas", "su", "sus", "se", "le",
        "les", "nosotros", "nos", "nuestro", "nuestra", "nuestros", "nuestras",
    ],
    is_you: &[("su", "tu"), ("sus", "tus"), ("se", "te"), ("le", "te")],
    // The verb says who it is.
    may_go: &[
        "yo", "me", "te", "se", "le", "les", "usted", "ella", "ellos", "ellas", "nosotros", "nos",
    ],
};

/// What stands for a name in braces.
pub(crate) const NAMES: [(&str, &str); 8] = [
    ("{ai}", "(?:the |el )?AI(?: (?:app|website|web|page|chat|tab))?"),
    ("{writes}", "(?:write|type|put|say|send|enter)"),
    (
        "{asks}",
        "(?:le )?(?:pregunt(?:a|as|e|es|ar)|consult(?:a|as|e|es|ar))(?:le|les)?",
    ),
    ("{begs}", "(?:le )?(?:pid(?:e|es|a|as)|pedir)(?:le|les)?"),
    (
        "{tells}",
        "(?:le )?(?:di|dices|digas|decir|cuenta|responde|contesta|{types})(?:le|les)?",
    ),
    (
        "{types}",
        "(?:le )?(?:escrib(?:e|es|a|as|ir)|pon|pones|pongas|poner|teclea|teclees|teclear|mand(?:a|as|es|ar)|\
        envi(?:a|as|es|ar))(?:le|les)?",
    ),
    ("{to}", "(?:al?|en) "),
    (
        "{sends}",
        "(?:send it|submit it|(?:hit|press) (?:enter|return|send)|envia(?:selo|lo)|manda(?:selo|lo)|\
        (?:dale a|pulsa) (?:enviar|intro|enter))(?: now| off| ya)?",
    ),
];

/// Subjunctive and imperative of the verbs that do not follow the others, and what the imperative is with "puedes".
pub(crate) const IRREGULAR: [(&str, [&str; 2]); 12] = [
    ("haga", ["haz", "hacer"]),
    ("diga", ["di", "decir"]),
    ("ponga", ["pon", "poner"]),
    ("tenga", ["ten", "tener"]),
    ("venga", ["ven", "venir"]),
    ("salga", ["sal", "salir"]),
    ("traiga", ["trae", "traer"]),
    ("vaya", ["ve", "ir"]),
    ("sea", ["se", "ser"]),
    ("vea", ["ve", "ver"]),
    ("oiga", ["oye", "oir"]),
    ("de", ["da", "dar"]),
];

/// What may hang on such a verb: "explícamelo".
pub(crate) const HANGS_ON: [&str; 20] = [
    "", "me", "nos", "te", "se", "le", "les", "lo", "la", "los", "las", "melo", "mela", "melos", "melas", "noslo",
    "nosla", "selo", "sela", "telo",
];
