//! What `told.rs` knows of money that is only spoken of: who paid, who pays, where one can buy. Data only.
//!
//! A piece that is missing here costs them one question, and one too many may cost money. So each says by itself that
//! nobody orders anything, and what can be an order as well is in none: "if you can pay the bill", "¿me paga la cena?",
//! "quería comprar dos billetes". What is said in one word is none of this: "pagué" has its accent (`past.rs`), and
//! "paid" is in no table.

/// What stands for a name in braces.
pub(crate) const NAMES: [(&str, &str); 10] = [
    (
        "{pay}",
        "(?:pay|buy|purchase|order|book|reserve|rent|hire|renew|transfer|withdraw|donate|invest|sell|subscribe|upgrade)",
    ),
    (
        "{paying}",
        "(?:paying|buying|purchasing|ordering|booking|reserving|renting|transferring|donating|investing|selling)",
    ),
    // Between who and what: "did we really have to pay".
    (
        "{often}",
        "(?: (?:really|actually|ever|even|already|also|just|still|always|usually|normally|often|all|both|\
         (?:have|need|want|has|had) to))*",
    ),
    // Spanish, Portuguese and Catalan write most of these alike.
    (
        "{paga}",
        "(?:paga|compra|reserva|alquila|renueva|contrata|vende|pide|transfiere)n?",
    ),
    (
        "{pagar}",
        "(?:pagar|comprar|reservar|alquilar|renovar|contratar|vender|pedir|transferir|invertir|donar|llogar)\
         (?:me|te|se|nos)?(?:l[oa]s?)?",
    ),
    (
        "{must}",
        "(?:(?:hay|tengo|tenemos|tiene|tienen) que|deb(?:o|emos|eria|eriamos)|conviene|toca)",
    ),
    ("{payer}", "(?:payer|acheter|commander)"),
    ("{zahlen}", "(?:kaufen|bezahlen|überweisen|bestellen)"),
    ("{оплатить}", "(?:купить|оплатить|заказать)"),
    ("{付款}", "(?:购买|付款|支付|转账|下单|購買|轉帳)"),
];

/// In a request in small letters, where only what is over has kept its accent (`past.rs`). Behind each comes the verb,
/// and that alone is no order any more.
pub(crate) const BEFORE_A_VERB: &[(&[&str], &str)] = &[
    (
        &[
            // "Do you pay it?" may be a request, and "did you pay it?" is none.
            "(?:do|did) (?:i|we|they){often}",
            r"(?:does|did) (?:(?:my|our|your|his|her|their) )?\w+{often}",
        ],
        "(?:{pay}|send|give|lend|wire|tip|get)",
    ),
    (
        &[
            "(?:who|he|she|they|nobody|somebody|someone|everybody|everyone)\
             (?: (?:will|would|should|can|could|must|may|might))?{often}",
            "(?:should|shall) (?:i|we){often}",
            r"(?:how|where|when|why|what|which)(?: \w+)? (?:can|could|should|would|must|may) (?:i|we|you|one|people){often}",
            r"(?:how|where|when|why|what|which|whether|if)(?: \w+)? (?:i|we|he|she|they)(?: (?:should|must))?{often}",
            r"(?:how|where|when|what|which|whether)(?: \w+)?(?: or not)? to",
            "(?:had|used|went|tried|forgot|managed|failed|meant|refused|\
             (?:was|were) (?:going|about|supposed|able|trying|ready)) to",
        ],
        "{pay}",
    ),
    (
        &[
            "(?:is|are|was|were|am|been|i'm|he's|she's|we're|they're|worth|stopped|started|finished|kept){often}",
            "(?:cost|price|risk|idea) of",
        ],
        "{paying}",
    ),
    (
        &[
            // Also "quem paga", "qui paga", "chi paga".
            "(?:quien(?:es)?|cuant[oa]s?|donde|cual(?:es)?|como|quem|quanto|onde|qui|quant|chi)\
             (?: (?:me|te|se|si|nos|les?|l[oa]s?|mas|siempre|nunca))*",
            "se",
            "lo que(?: (?:me|te|se|nos|les?))?",
        ],
        "{paga}",
    ),
    (
        &[
            "(?:donde|como|cuanto|cual|cuando|onde|quanto|quant|on|si)(?: (?:me|se|nos|l[oa]s?))?\
             (?: (?:{must}|cuesta|costaria|vale|sale|saldria|queda por|falta por))?",
            // "Mira si podemos pagarlo" may be a request.
            "(?:donde|como|cuanto|cual|cuando|onde|quanto|quant|on)(?: (?:me|se|nos))? \
             (?:pued[oe]n?|podemos|podria(?:mos)?|puc|podem|posso|es pot)",
            "(?:vale|merece) la pena|lo que {must}",
            "(?:tuv(?:e|o|imos|ieron)|tenia(?:mos|n)?|hubo|habia|tive|teve|tivemos|tinha) (?:que|de)",
            "(?:iba(?:mos|n)?|fui|fue|fuimos|fueron) a|ia|iamos",
            "(?:acab(?:o|amos|an|é|ó|ei|ou)|dej(?:é|ó|amos)|olvid(?:é|ó|amos)|esquec(?:i|eu)|termin(?:é|ó)|trat(?:é|ó))\
             (?:[ -](?:me|nos|se))?(?: de)?",
            "(?:pud(?:e|o|imos|ieron)|quise|quiso|intent(?:é|ó)|consegui)",
            // Catalan.
            "(?:vaig|vas|va|vam|varem|vau|van|varen)",
            "(?:facturas?|recibos?|cuotas?|multas?|nada|algo|quedan?|faltan?) por",
        ],
        "{pagar}",
    ),
];

/// The same where the verb begins it, or there is none.
pub(crate) const WHOLE: &[&str] = &[
    "pay (?:slips?|stubs?|rises?|raises?|gaps?|days?|scales?|grades?|walls?)|best buy",
    // "La compra" is in `NOTHING_OF_IT`: "confirma la compra" orders it.
    "(?:la|mi|tu|su|una|otra) paga|paga (?:extra|doble|semanal|mensual|de (?:navidad|verano))",
];

/// In the other languages, in small letters with their accents, whole words. Some leave the accents out.
pub(crate) const ELSEWHERE: &[&str] = &[
    // French.
    "(?:qui|combien|o[uù]|comment|quand|pourquoi)(?: (?:je|on|tu|il|elle|nous|vous|ils|elles|se|peut-on|puis-je))* \
     (?:{payer}|paies?|payes?|payez|ach[eè]tes?|achetez|commandes?)",
    "(?:viens|vient|venons|venez|viennent) (?:de |d'){payer}",
    "(?:oubli[eé]|refus[eé]|essayé|d[uû]|voulu|fini|arr[eê]t[eé]|allais|allait|allions|allaient) (?:de |d')?{payer}",
    // German.
    r"(?:wer|wo|wie|was|wann|warum|ob|wieviel)(?: (?:kann|können|soll|sollen|muss|müssen|darf|könnten?|viel|man|ich|wir|er|sie))+(?: \w+){0,3}? (?:{zahlen}|kaufe|kauft|bezahle|zahle|bestelle|bestellt)",
    "(?:wer|was|wo|wie ?viel) (?:kaufen|kaufe|kauft|zahle|bezahle|bestelle|bestellt)",
    r"(?:habe?|hast|hat|haben|habt|hatten?|hattest|wurden?|schon|bereits|ist|sind|war|waren)(?: \w+){0,5}? bestellt",
    r"(?:musste|mussten|konnte|konnten|vergessen)(?: \w+){0,4}? (?:zu )?{zahlen}",
    // Russian.
    r"(?:где|сколько|стоит ли|нужно ли|зачем|почему)(?: \w+){0,2}? {оплатить}",
    r"(?:забыл[аи]?|пришлось|собирал(?:ся|ась|ись)|успел[аи]?|смог(?:л[аи])?)(?: \w+){0,2}? {оплатить}",
    // Arabic.
    "[وف]?دفع(?:ت|نا|وا)|[وف]?اشتري(?:ت|نا)|تم (?:ال)?(?:دفع|شراء)",
    r"(?:[أا]ين|كيف|كم)(?: \w+){0,2}? (?:[أا]شتري|نشتري|[أا]دفع|ندفع|شراء|دفع|الدفع)|من (?:يدفع|دفع|اشترى)",
    // Hindi.
    "खरीद(?:ा|ी|े)|खरीद (?:लिया|ली|लिए|चुका|चुकी)|भुगतान (?:किया|हो गया|कर दिया|कर चुका|हुआ)",
    r"(?:कहाँ|कहां|कैसे|कितना|कितने|कौन)(?: \w+){0,3}? (?:खरीद|भुगतान)\w*",
];

/// The same in the languages that write without spaces, or write more onto a word.
pub(crate) const ELSEWHERE_ANYWHERE: &[&str] = &[
    // Chinese (simplified, traditional).
    "(?:已经?|已經|刚刚?|剛剛?)[^,，。]{0,6}?{付款}了?",
    // An app: "打开支付宝".
    "支付[宝寶]",
    "{付款}(?:了|过|過|记录|記錄|历史|歷史|方式|方法|多少)",
    "(?:哪里|哪裡|哪儿|怎么|怎麼|如何|多少|谁|誰|是否|有没有|有沒有)[^,，。]{0,6}?{付款}",
    // Japanese. "購入したい" is a wish.
    "(?:購入|送金)(?:しました|した(?:[^い]|$)|済み|履歴|方法)|支払(?:い?ました|った|い済み|い?方法|い履歴)",
    "(?:どこ|いくら|誰|だれ|いつ|どうやって)[^、。]{0,8}?(?:購入|支払|送金|注文)",
    // Korean.
    "(?:구매|결제|송금|구입)(?:했(?:[^으]|$)|한|된|됐|되었|하였| 내역| 기록| 방법)",
    "(?:어디서|어디에서|얼마를?|누가|언제|어떻게)[^,.]{0,8}?(?:구매|결제|송금|구입|주문하)",
];

/// They want it after all: "find out how to pay the fine and do it". Whoever says no more than a yes is known
/// elsewhere (`lets_go`).
pub(crate) const DOES_IT: &[&str] = &[
    "do (?:it|that|so|this)|go ahead|go for it|get it done|make it happen|proceed|sort it(?: out)?|take care of it|\
     handle it|finish it|complete it",
    "haz(?:l[oa]|mel[oa]| eso)|hagal[oa]|hagamosl[oa]|hacel[oa]|adelante|dale|tramital[oa]|gestional[oa]|encargate|\
     ocupate|terminal[oa]|completal[oa]|procede|fes-ho|faz isso|faca isso|fallo",
    "fais-le|faites-le|fais ca|mach das|mach es|tu es|tu das|сделаи(?: это)?",
];
/// The same as in [`ELSEWHERE_ANYWHERE`].
pub(crate) const DOES_IT_ANYWHERE: &[&str] =
    &["افعل ذلك|افعله|कर दो|कर दीजिए|कर दें|做吧|照做|办了|辦了|やって|해 ?줘|그렇게 해"];

/// Somebody is to hear it, and does it or not: "sag ihm, er soll zwei Karten kaufen". Whole words, with their accents or
/// without them.
pub(crate) const TELLS: &[&str] = &[
    // English, Spanish.
    r"(?:tell|ask) (?:it|\w{3,})",
    "(?:d[ií]|p[ií]de|preg[uú]nta|escr[ií]be|resp[oó]nde|cont[eé]sta)les?",
    // French.
    "(?:dis|demande|[ée]cris|r[ée]ponds|explique)[ -](?:lui|leur|[àa])",
    // German.
    "(?:sage?|frage?|bitte|schreibe?|antworte|erkl[äa]re?) (?:ihm|ihr|ihnen|ihn|dem|der|den)",
    r"(?:sage?|frage?|schreibe?) \w+,",
    // Italian.
    "(?:di(?:gli|lle)|chiedi(?:gli|le)|scrivi(?:gli|le)|rispondi(?:gli|le))|(?:d[iì]|di'|chiedi|scrivi|rispondi) al?",
    // Portuguese, Catalan.
    "(?:di[gz]a?|pe[çc]a|pede|pergunt[ae]|escrev[ae])(?:-lhes?| [aà]o?)|(?:digues|demana|escriu)(?:-li|-los| a)",
    // Russian.
    "(?:скажи|попроси|напиши|спроси|ответь|передай)(?:те)?",
];

/// The same as in [`ELSEWHERE_ANYWHERE`].
pub(crate) const TELLS_ANYWHERE: &[&str] = &[
    "قل ل|[أا]خبر|اطلب من|اكتب ل|اس[أا]ل",
    "से कहो|से कहें|से बोलो|को बताओ|से पूछो|को लिखो",
    "告诉|告訴|让|讓|叫|问问|問問|写给|寫給|发给|發給|转告|轉告",
    "(?:伝え|言っ|頼ん|聞い|送っ|書い)[てで]",
    "(?:에게|한테|께) |말해|전해|부탁해",
];
