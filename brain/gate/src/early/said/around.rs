//! What people say around the thing that they want done, one language after the other. Data only, written like `acts.rs`:
//! `said.rs` takes it away to find the act.

use dardo_text::Language;

pub(super) struct Around {
    pub language: Language,
    /// In front of the act, as many as they like: "please", "can you", "I want you to", "now". Also the pronouns that
    /// stand before a verb: "tu peux me l'envoyer".
    pub before: &'static str,
    /// Behind it, where the act stands at the end.
    pub behind: &'static str,
    /// What follows is a second thing.
    pub and: &'static str,
    /// What begins so says only when, or whether. The act stands behind the next comma,
    pub when: &'static str,
    /// or behind one of these.
    pub then: &'static str,
    /// Written onto the verb: "bórrala", "inviaglielo", "احذفها".
    pub joined: &'static str,
    /// The key that sends.
    pub enter: &'static str,
}

/// In Arabic "and" and "so" are written onto the word behind them.
pub(super) const LEADS: [char; 2] = ['و', 'ف'];

#[rustfmt::skip]
pub(super) const AROUND: [Around; 14] = [
    Around {
        language: Language::English,
        before: "please|can you|could you|would you|will you|would you mind|can you please|could you please|i want you to|\
                 i need you to|i'd like you to|i would like you to|i want to|i'd like to|i need to|to|let's|let us|help me|\
                 help me to|go ahead and|just|quickly|now|then|also|and|ok|okay|so|hey|dardo|first|after that|tonight|today|\
                 tomorrow|tomorrow morning|this evening|later",
        behind: "please",
        and: "and|then",
        when: "if|when|once|as soon as|after|before|unless|in case|whenever",
        then: "then",
        joined: "",
        enter: "enter|return",
    },
    // "Se" is "if" in Italian and in Portuguese.
    Around {
        language: Language::Spanish,
        before: "por favor|porfa|puedes|podrías|puede|podría|quiero que|quisiera que|necesito que|me gustaría que|quiero|\
                 quisiera|necesito|me gustaría|hay que|tienes que|vamos a|ayúdame a|a ver|venga|vale|bueno|oye|dardo|y|pues|\
                 ahora|luego|después|entonces|también|primero|esta noche|esta tarde|hoy|mañana|me|te|nos|le|les|lo|los|la|las",
        behind: "por favor",
        and: "y|e|luego",
        when: "si|cuando|en cuanto|después de|después de que|antes de|antes de que|una vez que|a no ser que",
        then: "entonces",
        joined: "me|te|se|nos|os|lo|la|los|las|le|les|melo|mela|melos|melas|telo|tela|selo|sela|selos|selas|noslo|nosla",
        enter: "intro|retorno",
    },
    Around {
        language: Language::French,
        before: "s'il te plaît|s'il vous plaît|stp|svp|tu peux|peux-tu|vous pouvez|pouvez-vous|tu pourrais|pourrais-tu|\
                 pourriez-vous|est-ce que tu peux|est-ce que tu pourrais|est-ce que vous pouvez|je veux que tu|\
                 je voudrais que tu|j'aimerais que tu|je veux|je voudrais|j'aimerais|il faut que tu|il faut|merci de|\
                 veuillez|alors|bon|et|maintenant|ensuite|puis|d'abord|ce soir|demain|aujourd'hui|dardo|me|m'|te|t'|\
                 nous|vous|le|la|les|l'|lui|leur|y|en",
        behind: "s'il te plaît|s'il vous plaît",
        and: "et|puis|ensuite",
        when: "si|s'il|s'ils|s'elle|quand|dès que|lorsque|une fois que|après|avant de",
        then: "alors",
        joined: "",
        enter: "entrée",
    },
    Around {
        language: Language::German,
        before: "bitte|kannst du|könntest du|würdest du|können sie|könnten sie|ich möchte|ich will|ich hätte gern|dass du|\
                 du sollst|du musst|lass uns|hilf mir|und|dann|danach|jetzt|also|ok|okay|mal|mir|mich|uns|hey|dardo|erst|\
                 zuerst|heute|heute abend|heute nacht|morgen|morgen früh|nachher|gleich",
        behind: "bitte|mal|jetzt|danke",
        and: "und|dann|danach",
        when: "wenn|falls|sobald|nachdem|bevor|sofern|sollte",
        then: "dann",
        joined: "",
        enter: "eingabe|eingabetaste",
    },
    Around {
        language: Language::Italian,
        before: "per favore|per piacere|per cortesia|puoi|potresti|può|potrebbe|voglio che|vorrei che|voglio|vorrei|\
                 ho bisogno che|devi|dovresti|aiutami a|e|poi|ora|adesso|allora|ok|ehi|dardo|prima|stasera|stanotte|oggi|\
                 domani|mi|ti|ci|gli|me|te|lo|la|li|le",
        behind: "per favore",
        and: "e|ed|poi",
        when: "se|quando|appena|non appena|una volta che|dopo|prima di|prima che",
        then: "allora",
        joined: "mi|ti|ci|vi|si|lo|la|li|le|gli|ne|melo|mela|meli|mele|telo|tela|celo|cela|glielo|gliela|glieli|gliele",
        enter: "invio",
    },
    Around {
        language: Language::Portuguese,
        before: "por favor|se faz favor|faz favor|podes|pode|podias|podia|poderias|poderia|você pode|você poderia|quero que|\
                 queria que|gostava que|gostaria que|quero|queria|gostava de|gostaria de|preciso que|preciso|tens de|\
                 tens que|tem que|ajuda-me a|me ajuda a|e|agora|depois|então|também|primeiro|olha só|ok|ei|dardo|hoje|\
                 hoje à noite|amanhã|você|me|te|nos|lhe",
        behind: "por favor",
        and: "e",
        when: "se|quando|assim que|depois de|depois que|antes de|antes que|caso|logo que",
        then: "então",
        joined: "",
        enter: "retorno",
    },
    Around {
        language: Language::Dutch,
        before: "alsjeblieft|alstublieft|graag|kun je|kan je|kunt u|wil je|zou je|zou je willen|ik wil|ik wil graag|dat je|\
                 je moet|laten we|help me|en|dan|daarna|nu|eerst|even|eens|me|mij|ons|het|ook|ok|oké|hey|hé|dardo|vanavond|\
                 vannacht|vandaag|morgen|straks",
        behind: "alsjeblieft|alstublieft|even|graag|nu",
        and: "en|dan|daarna",
        when: "als|wanneer|zodra|nadat|voordat|indien",
        then: "dan",
        joined: "",
        enter: "",
    },
    Around {
        language: Language::Polish,
        before: "proszę|poproszę|czy możesz|możesz|mógłbyś|mogłabyś|czy mógłbyś|czy mogłabyś|chcę|chciałbym|chciałabym|\
                 żebyś|musisz|pomóż mi|i|a|teraz|potem|najpierw|więc|no|ok|okej|dobra|hej|dardo|dziś|dzisiaj|jutro|wieczorem|\
                 mi|mnie|nam|go|ją|je|to|jeszcze",
        behind: "proszę",
        and: "i|oraz|potem",
        when: "jeśli|jeżeli|gdy|kiedy|jak|jak tylko|po tym jak|zanim|gdyby",
        then: "wtedy",
        joined: "",
        enter: "",
    },
    Around {
        language: Language::Greek,
        before: "παρακαλώ|σε παρακαλώ|σας παρακαλώ|μπορείς|μπορείτε|θα μπορούσες|θέλω|θα ήθελα|πρέπει|βοήθησέ με|να|και|κι|\
                 τώρα|μετά|πρώτα|λοιπόν|έλα|εντάξει|οκ|dardo|απόψε|σήμερα|αύριο|μου|του|της|το|τη|την|τον|τα|τις|τους|μας",
        behind: "παρακαλώ",
        and: "και|κι",
        when: "αν|εάν|όταν|μόλις|αφού|πριν|άμα",
        then: "τότε",
        joined: "",
        enter: "έντερ",
    },
    Around {
        language: Language::Arabic,
        before: "من فضلك|لو سمحت|رجاء|أرجوك|ممكن|هل يمكنك|هل يمكنك أن|يمكنك|هل تستطيع|هل تستطيع أن|أريدك أن|أريد منك أن|\
                 أريد أن|أريد|بدي|بدي ياك|عايز|عايزك|أن|الآن|هلأ|دلوقتي|بعدين|ثم|طيب|يلا|اليوم|الليلة|بكرا|بكرة|غدا|ساعدني",
        behind: "من فضلك",
        and: "ثم|بعدين|وبعدين",
        when: "إذا|اذا|إن|لو|لما|عندما|بعد ما|بعد أن|قبل ما|قبل أن|حالما",
        then: "",
        joined: "ه|ها|هم|هن|هما|ني|نا|لي|لنا|له|لها|لهم|ي|وا|هالي|هاله|هالها",
        enter: "إنتر|انتر|إدخال|الإدخال",
    },
    // The act stands at the end of what they say, so nothing is taken away in front of it.
    Around {
        language: Language::Japanese,
        before: "",
        behind: "して|する|しといて|しておいて|しちゃって|しろ|せよ|したい|します|ください|下さい|くださいませんか|くれ|くれる|\
                 くれない|くれますか|くれませんか|もらえる|もらえない|もらえますか|もらえませんか|いただけますか|\
                 いただけませんか|ほしい|欲しい|ほしいです|ほしいんだけど|ちょうだい|頂戴|おいて|お願い|お願いします|ね|よ|な|\
                 いいよ|いい|みて|しまって|今すぐ",
        and: "それから|そして|その後|そのあと|次に",
        when: "",
        then: "",
        joined: "",
        enter: "エンター|リターン",
    },
    Around {
        language: Language::Korean,
        before: "",
        behind: "해|해요|하고|하세요|하십시오|해라|하자|할래|할래요|하기|합시다|해서|줘|줘요|줘라|주세요|주십시오|주고|주라|줄래|\
                 줄래요|주시겠어요|줄 수 있어|줄 수 있어요|고|세요|으세요|십시오|라|자|래|기|요|봐|놔|둬|좀|부탁해|부탁해요|\
                 부탁합니다|부탁드려요|지금|바로|버려",
        and: "그리고",
        when: "",
        then: "",
        joined: "",
        enter: "엔터|리턴",
    },
    // What it says first may stand anywhere, behind "把…" or "给…", so nothing is taken away here either.
    Around {
        language: Language::Chinese,
        before: "",
        behind: "",
        and: "然后|并且|接着|再|然後|並且|接著",
        when: "如果|要是|假如|等|当|若|一旦|只要|當",
        then: "就|那么|那麼|的话|的話",
        joined: "",
        enter: "回车|回車",
    },
    Around {
        language: Language::Vietnamese,
        before: "làm ơn|xin|xin hãy|vui lòng|hãy|giúp|giùm|giúp tôi|giùm tôi|giúp em|giúp anh|giúp chị|bạn có thể|có thể|\
                 em có thể|tôi muốn bạn|tôi muốn em|tôi muốn|tôi cần bạn|tôi cần|nhờ|nhờ bạn|nhờ em|bạn|em|và|rồi|thì|\
                 bây giờ|giờ|ngay|tối nay|đêm nay|khuya nay|chiều nay|trưa nay|sáng mai|chiều mai|tối mai|hôm nay|ngày mai|\
                 mai|lát nữa",
        behind: "",
        and: "và|rồi|sau đó",
        when: "nếu|khi|khi nào|lúc nào|sau khi|trước khi|hễ",
        then: "thì",
        joined: "",
        enter: "",
    },
];
