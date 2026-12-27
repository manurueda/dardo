//! What `misread.rs` knows of names with a word for money that pay nothing. All in small letters without accents.
//! Data only.
//!
//! Each of these says all of a name, or of one of the things that it says. A word that is missing here costs them one
//! question. So nothing stands here that also buys something, and no pattern ends in "and whatever else".

/// Where one thing that a name says ends: "Save and pay", "保存して支払う".
pub(crate) const BETWEEN: &str =
    r"[&+,;:.?!·•|/()\n、。–—]+|\s-\s|\s(?:and|then|y|luego|e|et|puis|und|dann|и)\s|[并並且及和与與]|して|하고";

/// A name that says no before what it would do: "Don't transfer data".
pub(crate) const LEAVES_IT: &str =
    r"(?:don['’]?t|do not|no|ne pas|ne jamais|nicht|n[aã]o|не|لا|عدم|न|मत)\s+|不要?|请勿|請勿|勿|暂不|暫不";
/// Behind it: "送信しない".
pub(crate) const LEAVES_IT_BEHIND: &str = r"し(?:ない|ません)|せず| ?안 ?(?:함|하기)|하?지 ?(?:않|마)\w{0,3}";

/// How one language says that something is kept, changed or shown: "Save my card for future purchases". "Save payment"
/// is not here: that can be one of each month.
pub(crate) struct Keeps {
    pub verbs: &'static str,
    /// They stand behind it all, as in German.
    pub ends_with_them: bool,
    /// In place of a thing: "Save it for later".
    pub it: &'static str,
    /// What can stand before a thing. Nothing that is a verb, too: "Purchase card" buys one.
    pub which: &'static str,
    pub things: &'static str,
    /// What can stand behind it, and what for.
    pub behind: &'static str,
}

/// In a name with one of these behind the thing, it is kept for what is paid later.
pub(crate) const FOR: &str = "for|para|pour|fur|per";
/// And then only who does this with it pays nothing. A name begins with it, or ends with it in German.
pub(crate) const SAVES: &[&str] = &[
    "^(?:save|store|remember|keep|add|enter) ",
    "^(?:guard(?:a|ar|e|ame|al[ao]|arl[ao])|almacen(?:a|ar)|recuerda|recordar|conserv(?:a|ar)|anad(?:e|ir)|\
     agreg(?:a|ar)|introduc(?:e|ir)) ",
    "^(?:enregistr|sauvegard|memoris|conserv|gard|ajout)(?:e|er|ez) ",
    " (?:speichern|sichern|merken|hinzufugen|eingeben)$",
    "^(?:salv|guard|lembr|adicion)(?:e|ar) ",
    "^(?:(?:salv|memorizz|ricord)(?:a|are)|aggiung(?:i|ere)|inseri(?:sci|re)) ",
];

/// Whoever does one of these with a card may pay with it what the last one did not: "Update payment method". A name
/// begins with it, or ends with it in German. "Set up payment method" only opens a form.
pub(crate) const USES: &[&str] = &[
    "^(?:(?:use|update|change|replace|switch|try|make) |set (?:[^u]|u[^p]))",
    "^(?:(?:utiliz|actualiz|cambi|modific|reemplaz)(?:a|ar)|us(?:a|ar|e)|sustitu(?:ye|ir)|establecer?|pon(?:er)?) ",
    "^(?:(?:utilis|modifi|chang|remplac)(?:e|er|ez)|defini(?:r|s|ssez)) ",
    " (?:verwenden|nutzen|benutzen|aktualisieren|andern|ersetzen|festlegen)$",
    "^(?:(?:us|utiliz|atualiz|alter|mud|troc)(?:e|ar)|substitu(?:a|ir)|defin(?:a|ir)) ",
    "^(?:(?:us|utilizz|aggiorn|modific|cambi|impost)(?:a|are)|sostitui(?:sci|re)) ",
];
/// It opens a form with "Set up payment method". With "Set up as default payment method" that one pays from then on.
pub(crate) const SETS_UP: &[&str] = &[
    "^set up ",
    "^configura(?:r|re)? ",
    "^configur(?:e|er|ez) ",
    " (?:einrichten|einstellen)$",
];
/// The same with the one that they point at: "Choose this card". "Choose a card" shows them all.
pub(crate) const CHOOSES: &[&str] = &[
    "^(?:choose|select|pick) ",
    "^(?:elige|elegir|escog(?:e|er)|seleccion(?:a|ar)) ",
    "^(?:choisi(?:r|s|ssez)|selectionn(?:e|er|ez)) ",
    " (?:wahlen|auswahlen)$",
    "^(?:escolh(?:a|er)|selecion(?:e|ar)) ",
    "^(?:scegli(?:ere)?|seleziona(?:re)?) ",
];
pub(crate) const THIS_ONE: &str = "this|that|selected|saved|stored|existing|current|est[ae]|seleccionad[ao]|\
     guardad[ao]|actual|existente|cette|ce|selectionnee?|enregistree?|actuelle?|diese[nrs]?|ausgewahlte[nrs]?|\
     gespeicherte[nrs]?|aktuelle[nrs]?|selecionad[ao]|salv[ao]|atual|quest[oa]|selezionat[oa]|salvat[oa]|attuale|\
     [0-9]{2,4}";
/// What pays, as whole words.
pub(crate) const A_CARD: &str = "cards?|(?:payment|billing|bank) (?:methods?|info|information|details?|options?|data|\
     accounts?)|tarjetas?|(?:metodos?|medios?|formas?|opciones|datos|informacion|detalles) de (?:pago|facturacion)|\
     (?:datos|cuentas?) bancari[ao]s?|cartes?|(?:moyens?|modes?|methodes?|options?|donnees|coordonnees|\
     informations?|details) de (?:paiement|facturation)|(?:donnees|coordonnees|informations|comptes?) bancaires?|\
     (?:kredit|debit|bank)?karten?(?:daten|nummer)?|zahlungs[a-z]+|rechnungs(?:daten|angaben|informationen)|\
     bank(?:daten|verbindung|konto)|cart(?:ao|oes)|(?:formas?|metodos?|meios?|opcoes|dados|informac(?:ao|oes)|\
     detalhes) de (?:pagamento|cobranca|faturamento|faturacao)|(?:dados|contas?) bancari[ao]s?|cart[ae]|(?:metod[oi]|\
     opzioni|dati|informazioni|dettagli) di (?:pagamento|fatturazione)|(?:dati|cont[oi]) bancari[oi]?";
/// Whoever keeps it as one of these pays with it from then on: "Save as my default card". Whole words.
pub(crate) const THE_FIRST: &str = "default|primary|main|preferred|backup|predeterminad[ao]s?|por defecto|\
     principal(?:es)?|preferid[ao]s?|habitual(?:es)?|par defaut|principale?s?|prefere?e?s?|habituelle?s?|\
     standard[a-z]*|haupt[a-z]*|bevorzugte[nrs]?|padrao|predefinit[aeio]|preferit[aeio]|principali";

/// Whoever gets one of the next may buy it: "Add data" at a phone company, "Add a number to my account".
pub(crate) const GETS: &[&str] = &[
    "^(?:add|get|keep|set up) ",
    "^(?:anad(?:e|ir)|(?:agreg|configur|conserv)(?:a|ar)) ",
    "^(?:ajout|configur|conserv|gard)(?:e|er|ez) ",
    " (?:hinzufugen|einrichten|behalten)$",
    "^(?:(?:adicion|configur)(?:e|ar)|mant(?:enha|er)) ",
    "^(?:aggiung(?:i|ere)|configura(?:re)?|manten(?:ere|i)|mantieni) ",
];
/// Whole words. With a card beside them they are what a form asks for: "Add card data".
pub(crate) const SOLD: &str = "data|numbers?|accounts?|phones?|profile|names?|e-?mails?|datos|numeros?|cuentas?|\
     telefonos?|movil(?:es)?|perfil|nombres?|correos?|donnees|comptes?|telephones?|portables?|profil|noms?|daten|\
     nummern?|telefonnummer|handynummer|konto|konten|namen?|dados|contas?|telefones?|celular(?:es)?|nomes?|dati|\
     numer[oi]|cont[oi]|telefon[oi]|cellular[ei]|profilo|nom[ei]";

pub(crate) const KEEPS: &[Keeps] = &[
    // English
    Keeps {
        verbs: "save|store|remember|keep|add|edit|change|update|remove|delete|use|choose|select|enter|replace|manage|\
                view|see|show|check|review|set up|set|make",
        ends_with_them: false,
        it: "it|this|that|them|these|me",
        which: "an?|the|my|your|our|this|that|these|another|new|different|other|all|any|or|default|primary|main|\
                preferred|backup|credit|debit|bank|billing|shipping|delivery|contact|personal|saved|stored|company|\
                business|tax|card|payment|account|existing|old|expired|selected|current|first|last|full|\
                e-?mail|phone|mobile|postal|home|work",
        things: "cards?|payment methods?|address(?:es)?|info|information|details?|data|profile|names?|numbers?|\
                 e-?mails?|phones?|changes|drafts?|preferences|settings|accounts?",
        behind: "for (?:(?:my|your|the|all|any|an?) )*(?:future|next|later|upcoming|fast|faster|quick|quicker|easy|\
                 (?:one|1)[- ]click|easier|other)(?: (?:use|payments?|purchases?|orders?|checkouts?|visits?|time|\
                 transactions?|bookings?|trips?))?|(?:as )?(?:(?:my|the|your|an?) )*(?:default|primary|main|preferred|\
                 backup)(?: (?:card|payment method|method|address|account|option))?|as (?:an? )?draft|(?:to|in|on|\
                 from) (?:(?:my|your|the|this|our) )*(?:(?:google|apple) )?(?:account|profile|wallet|file|device|phone|\
                 browser|computer|mac)|(?:to|in|from) (?:google|apple|samsung|shop|amazon) pay|(?:that )?(?:ending|\
                 ends)(?: in| with)? [0-9]{2,4}|securely",
    },
    // Spanish
    Keeps {
        verbs: "guard(?:a|ar|e|ame|al[ao]|arl[ao])|almacen(?:a|ar)|recuerda|recordar|conserv(?:a|ar)|anad(?:e|ir)|\
                agreg(?:a|ar)|edit(?:a|ar)|cambi(?:a|ar)|modific(?:a|ar)|actualiz(?:a|ar)|us(?:a|ar|e)|\
                utiliz(?:a|ar)|elige|elegir|escog(?:e|er)|seleccion(?:a|ar)|introduc(?:e|ir)|quit(?:a|ar)|\
                elimin(?:a|ar)|borr(?:a|ar)|gestion(?:a|ar)|administr(?:a|ar)|configur(?:a|ar)|ver|mostrar|\
                revis(?:a|ar)|consult(?:a|ar)|establecer",
        ends_with_them: false,
        it: "l[ao]s?|est[aeo]|est[ao]s|eso",
        which: "una?|el|la|los|las|mis?|tus?|sus?|nuestr[ao]s?|esta?|este|estos|estas|otr[ao]s?|nuev[ao]s?|tod[ao]s|o",
        things: "(?:tarjetas?|(?:metodos?|medios?|formas?) de pago|direccion(?:es)?|informacion|datos|detalles|perfil|\
                 nombres?|apellidos?|numeros?|correos?|telefonos?|cambios|borrador|preferencias|ajustes|cuentas?)(?: \
                 (?:de|del) (?:(?:la|el|mi|tu|su) )?(?:pago|facturacion|envio|entrega|contacto|tarjeta|credito(?: o \
                 debito)?|debito(?: o credito)?|telefono|movil|correo|perfil|cuenta))*(?: (?:nuev[ao]s?|personales|\
                 fiscales|bancari[ao]s?|guardad[ao]s?|electronico|predeterminad[ao]s?|principal(?:es)?))*",
        behind: "para (?:(?:mis?|los|las|el|la|tus?|una?) )*(?:futur[ao]s?|proxim[ao]s?|siguientes?|otr[ao]s?|\
                 mas tarde|despues|luego)(?: (?:pagos?|compras?|pedidos?|vez|visitas?|reservas?))?|\
                 para (?:(?:mis|los|las|tus) )*(?:pagos|compras|pedidos) (?:futur[ao]s|posteriores)|\
                 como (?:(?:mi|la|el|tu) )*(?:(?:tarjeta|(?:metodo|forma) de pago|direccion|cuenta) )?\
                 (?:predeterminad[ao]|principal|preferid[ao]|habitual)|como borrador|\
                 (?:a|en|de) (?:(?:mi|tu|la|el|este|esta) )*(?:cuenta(?: de google)?|perfil|cartera|dispositivo|\
                 telefono|movil|navegador|ordenador|mac|google pay|apple pay)|\
                 (?:que )?(?:terminad[ao]|termina|acabad[ao]) en [0-9]{2,4}",
    },
    // French
    Keeps {
        verbs: "(?:enregistr|sauvegard|memoris|conserv|gard|ajout|modifi|chang|affich|consult|selectionn|utilis|retir|\
                supprim|configur)(?:e|er|ez)|gerer|gerez|voir|choisir|choisissez",
        ends_with_them: false,
        it: "le|la|les|ceci|cela",
        which: "une?|le|la|les|ma|mon|mes|votre|vos|cette|ce|ces|autres?|nouvelles?|nouveaux?|toutes|tous|ou",
        things: "(?:(?:l'|d')?(?:cartes?|(?:moyens?|modes?|methodes?) de paiement|adresses?|informations?|infos?|\
                 donnees|coordonnees|details?|profil|noms?|prenoms?|numeros?|e-?mails?|telephones?|modifications|\
                 brouillon|preferences|parametres|comptes?))(?: (?:de la |de l'|de |du |des |d')(?:paiement|\
                 facturation|livraison|contact|carte|credit(?: ou de debit)?|debit|compte|telephone))*(?: \
                 (?:bancaires?|personnelles?|enregistree?s?|par defaut))*",
        behind: "pour (?:(?:mes|vos|les|la|mon|une?) )*(?:futurs?|futures|prochaine?s?|plus tard|autres?)\
                 (?: (?:paiements?|achats?|commandes?|fois|visites?|reservations?))?|\
                 pour (?:(?:mes|vos|les) )*(?:paiements|achats|commandes)(?: (?:futurs?|futures|ulterieure?s|\
                 a venir))?|comme (?:(?:ma|mon|la|le) )*(?:(?:carte|moyen de paiement|adresse) )?(?:par defaut|\
                 principale?)|comme brouillon|(?:a|dans|sur|de) (?:(?:mon|ma|votre|ce|cet|cette) )*(?:compte|profil|\
                 portefeuille|appareil|telephone|navigateur|ordinateur|mac|google pay|apple pay)",
    },
    // German
    Keeps {
        verbs: "speichern|sichern|merken|hinzufugen|bearbeiten|andern|aktualisieren|verwalten|anzeigen|ansehen|\
                auswahlen|wahlen|verwenden|nutzen|loschen|entfernen|einrichten|eingeben|ersetzen|festlegen",
        ends_with_them: true,
        it: "diese|dies|sie|es",
        which: "neuen?|neues|andere[nrs]?|weitere[nrs]?|diesen?|dieses|meinen?|mein|ihre[nr]?|die|der|das|den|\
                eine[nr]?|ein|alle|gespeicherten?|oder",
        things: "(?:kredit|debit|bank)?karten?|kartendaten|kartennummer|zahlungs(?:methoden?|arten?|mittel|daten|\
                 informationen)|(?:liefer|rechnungs|versand)?adressen?|anschrift|daten|angaben|anderungen|\
                 informationen|infos|details|profil|namen?|nummern?|telefonnummer|e-?mail(?:-adresse)?|konto|entwurf|\
                 einstellungen",
        behind: "fur (?:(?:meine|ihre|die|alle|das|zukunftigen?|kunftigen?|nachste[ns]?|weiteren?|spateren?) )*\
                 (?:zahlungen|einkaufe|kaufe|bestellungen|mal|besuche|buchungen|spater)|\
                 als (?:(?:meine|mein|neue) )*(?:standard(?:karte|zahlungsmethode|adresse)?|entwurf)|\
                 (?:in|auf|zu|im|aus|von) (?:(?:meinem|meiner|ihrem|diesem|dem|der) )*(?:google-)?(?:konto|profil|\
                 gerat|telefon|handy|browser|computer|mac|google pay|apple pay|wallet)",
    },
    // Portuguese
    Keeps {
        verbs: "(?:salv|guard|lembr|adicion|edit|alter|mud|atualiz|gerenci|mostr|selecion|us|utiliz|configur|consult|\
                apag)(?:e|ar)|escolh(?:a|er)|remov(?:a|er)|exclu(?:a|ir)|ver",
        ends_with_them: false,
        it: "isto|isso|este|esta",
        which: "uma?|o|a|os|as|meus?|minhas?|seus?|suas?|este|esta|estes|estas|outr[ao]s?|nov[ao]s?|tod[ao]s|ou",
        things: "(?:cartao|cartoes|(?:formas?|metodos?|meios?) de pagamento|enderecos?|informac(?:ao|oes)|dados|\
                 detalhes|perfil|nomes?|numeros?|telefones?|e-?mails?|alteracoes|rascunho|preferencias|configuracoes|\
                 contas?)(?: (?:de|do|da) (?:pagamento|cobranca|entrega|credito(?: ou debito)?|debito|contato|\
                 cartao|conta|telefone))*(?: (?:bancari[ao]s?|pessoais|salv[ao]s?|padrao))*",
        behind: "para (?:(?:as|os|meus|minhas|uma|a) )*(?:futur[ao]s|proxim[ao]s?|outr[ao]s?|mais tarde|depois)\
                 (?: (?:pagamentos?|compras?|pedidos?|vez|visitas?))?|para (?:pagamentos|compras) futur[ao]s|\
                 como (?:(?:meu|minha|o|a) )*(?:(?:cartao|forma de pagamento|endereco) )?(?:padrao|principal)|\
                 como rascunho|(?:a|ao|na|no|da|do) (?:(?:minha|meu|sua|seu) )*(?:conta|perfil|carteira|dispositivo|\
                 telefone|navegador|computador|mac|google pay|apple pay)",
    },
    // Italian
    Keeps {
        verbs: "(?:salv|memorizz|ricord|modific|cambi|aggiorn|mostr|selezion|us|utilizz|elimin|configur)(?:a|are)|\
                aggiung(?:i|ere)|gesti(?:sci|re)|vedi|scegli(?:ere)?|rimuov(?:i|ere)|inseri(?:sci|re)",
        ends_with_them: false,
        it: "l[oaie]|quest[oa]",
        which: "una?|il|la|lo|i|le|gli|mi[oae]|miei|tu[oae]|tuoi|quest[oaei]|altr[oaei]|nuov[oaei]|tutt[ei]|o",
        things: "(?:l')?(?:cart[ae]|metod[oi] di pagamento|indirizz[oi]|informazioni|dati|dettagli|profilo|nom[ei]|\
                 numer[oi]|telefono|e-?mail|modifiche|bozza|preferenze|impostazioni|cont[oi])(?: (?:di|della|del) \
                 (?:pagamento|fatturazione|spedizione|consegna|credito(?: o debito)?|debito|contatto|carta|conto|\
                 telefono))*(?: (?:bancari[oae]|personali|salvat[oaei]|predefinit[oa]))*",
        behind: "per (?:(?:i|le|gli|la|miei|mie|una?) )*(?:futur[ie]|prossim[aeio]|altr[ie]|dopo|piu tardi)\
                 (?: (?:pagamenti|acquisti|ordini|volta|visite))?|per (?:pagamenti|acquisti) futuri|\
                 come (?:(?:mi[oa]|la|il) )*(?:(?:carta|metodo di pagamento|indirizzo) )?(?:predefinit[oa]|\
                 principale)|come bozza|(?:al|nel|sul|dal|su|in) (?:(?:mi[oa]|tu[oa]|questo) )*(?:conto|account|\
                 profilo|portafoglio|dispositivo|telefono|browser|computer|mac|google pay|apple pay)",
    },
];

/// With one of these a payment of theirs ends before it goes out: "Cancel transfer". That costs nothing, and somebody
/// may wait for the money.
pub(crate) const ENDS_A_PAYMENT: &[&str] = &[
    "(?:cancel|delete|remove|stop|pause) (?:(?:this|the|my|your|all|an?|scheduled|pending|upcoming|future|next|last|\
     automatic|recurring) )*(?:payments?|purchases?|transfers?)",
    "(?:cancel|elimin|borr|quit|anul|paus)(?:a|ar) (?:(?:este|esta|el|la|los|las|mis?|una?|proxim[ao]) )*(?:pagos?|\
     compras?|transferencias?)(?: (?:programad[ao]s?|pendientes?|automatic[ao]s?|recurrentes?))?",
];

/// The name of a page or a list, and how one gets there: "Payment history", "Manage payment methods". With "the
/// payment" alone it may be the last word on it.
pub(crate) const SHOWS: &[&str] = &[
    // English
    "(?:(?:view|see|show|manage|open|check|go to|edit|change) )?(?:(?:my|your|the|all) )*(?:payments? (?:methods?|\
     details?|info|information|history|settings|preferences|options?|profiles?|cards?|receipts?|reminders?|terms|\
     polic(?:y|ies)|records?|dates?|status|activity|limits?|pages?|alerts?|notifications?)|purchases? (?:history|\
     details|info|information|settings|preferences|receipts?|terms|activity|status)|transfers? (?:limits?|fees?|status|\
     receipts?|history)|(?:future|upcoming|past|previous|recent|last|pending|scheduled) (?:payments|purchases|\
     transfers)|payments|purchases|transfers)",
    "restore (?:(?:my|your|the|all|previous|past) )*purchases?",
    "check ?out (?:(?:this|the|an?|new|remote|local|selected) )*(?:branch|commit|tag|revision|pull request)",
    // Spanish
    "(?:(?:ver|mostrar|gestionar|administrar|consultar|editar|cambiar|ir a) )?(?:(?:los|las|mis|tus|sus|el|la) \
     )*(?:(?:metodos?|medios?|formas?|historial|datos|detalles?|informacion|ajustes|opciones|preferencias|tarjetas?|\
     recibos?|recordatorios?|avisos|condiciones|politica|fechas?|estado|limites?) de (?:(?:los|las|mis|tus|sus|la|el) \
     )?(?:pagos?|compras?|transferencias?)|(?:(?:futur|proxim|ultim)[ao]s )?(?:pagos|compras|transferencias)(?: \
     (?:futur[ao]s|anteriores|recientes|pendientes|programad[ao]s))?)",
    "restaurar (?:(?:las|mis|tus) )?compras",
    // French
    "(?:(?:voir|afficher|gerer|consulter|modifier) )?(?:(?:les|mes|vos|le|la|l') ?)?(?:(?:moyens?|modes?|methodes?|\
     historique|informations?|coordonnees|details?|parametres|options?|cartes?|recus?|rappels?|conditions) (?:de |des |\
     du |d')(?:(?:mes|vos|les|la) )?(?:paiements?|achats?|virements?)|paiements|achats|virements)",
    "restaurer (?:(?:les|mes|vos) )?achats",
    // German
    "(?:(?:meine|ihre|alle) )?(?:zahlungen|zahlungs(?:methoden?|arten?|verlauf|details|informationen|einstellungen))\
     (?: (?:anzeigen|verwalten|ansehen))?",
    // Portuguese, Italian
    "(?:(?:ver|mostrar|gerenciar|consultar) )?(?:(?:os|as|meus|minhas|seus|suas) )?(?:(?:metodos?|formas?|meios?|\
     historico|dados|detalhes?|informac(?:ao|oes)|configuracoes|opcoes|cart(?:ao|oes)|recibos?) (?:de|do|dos|das) \
     (?:pagamentos?|compras?)|pagamentos|compras)",
    "(?:(?:vedi|mostra|gestisci) )?(?:(?:i|le|miei|mie) )?(?:(?:metod[oi]|cronologia|dati|dettagli|impostazioni|\
     informazioni|cart[ae]|opzioni) (?:di|dei|degli) (?:pagamento|pagamenti)|pagamenti|acquisti)",
    // Russian
    "(?:способы?|история|данные|настройки|детали) (?:оплаты|покупок|платежей)",
    // Chinese, Japanese, Korean
    "(?:付款|支付|购买|購買)(?:方式|方法|信息|資訊|资料|資料|记录|記錄|历史|歷史|设置|設定|选项|選項)",
    "お?(?:支払い?|購入|決済)(?:方法|情報|履歴|設定|手段)",
    "(?:결제|구매) ?(?:수단|방법|정보|내역|설정|기록)",
    // What stands beside one of these: "Payments & subscriptions".
    "(?:subscriptions?|billing|orders|invoices|receipts|refunds|returns|wallet|suscripciones|facturacion|pedidos|\
     facturas|devoluciones|abonnements|commandes|factures)",
];

/// Of a box to tick, or one of several to choose from: they are told of payments, two addresses are the same.
pub(crate) const TICKS: &[&str] = &[
    "optional|recommended|opcional|recomendado|facultatif|recommande|empfohlen|facoltativo|consigliato",
    "(?:payment|purchase|transfer|order)s? (?:reminders?|alerts?|notifications?|receipts?)",
    "(?:recordatorios?|avisos|alertas|notificaciones|recibos?) de (?:los |mis )?(?:pagos?|compras?|transferencias?)",
    "(?:(?:my|the|billing|shipping|delivery|contact|address|details|info|information|is|are|as|use|for) )*same\
     (?: (?:my|the|billing|shipping|delivery|contact|address|details|info|information|is|are|as|for))*",
    "(?:(?:mi|la|el|los|direccion|datos|de|facturacion|envio|entrega|es|son|usar|utilizar) )*mism[ao]s?\
     (?: (?:mi|la|el|los|direccion|datos|de|facturacion|envio|entrega|que|para))*",
];
/// With what they pay: one of several to choose from.
pub(crate) const WAYS_TO_PAY: &[&str] = &[
    "(?:(?:pay|payment|pagar|pago|payer|paiement|pagamento|paga) (?:with|by|via|using|in|on|con|por|mediante|par|avec|\
     com|di) )?(?:(?:an?|the|my|your|new|another|saved|credit|debit|or|una|la|mi|tu|otra|o|une|ma|bank) )*\
     (?:cards?|tarjetas?|cartes?|cart[ae]|cartao|google pay|apple pay|samsung pay|amazon pay|shop pay|paypal|bizum|\
     klarna|ideal|sofort|venmo|zelle|cash|cash on delivery|efectivo|contra reembolso|contanti|dinheiro|pix|boleto|\
     bank transfer|transferencia(?: bancaria)?|virement(?: bancaire)?|bonifico(?: bancario)?)\
     (?: (?:de (?:credito|debito|credit)|bancaire|bancaria|di credito))?(?: (?:ending in|terminada en) [0-9]{2,4})?",
    "(?:mit )?(?:kredit)?karte(?: (?:be)?zahlen)?|per (?:rechnung|lastschrift|uberweisung)",
];
/// All of these words, and one of the last, are of a box where they agree to what is written somewhere: "I accept the
/// terms and conditions". What they are of may be money, and nothing else there: see `TERMS_OF`.
pub(crate) const TERMS: &[&str] = &[
    // English, Spanish
    "i|we|have|read|accept|agree|understand|consent|to|with|the|these|all|of|for|your|our|and|general|use|service|sale|\
     sales|refund|returns?|cancellation|privacy|delivery|shipping|website|site|store",
    "he|leido|acepto|aceptar|estoy|de|acuerdo|con|entiendo|la|las|los|el|del|y|legal|generales|venta|uso|servicio|\
     privacidad|devolucion|devoluciones|cancelacion|envio|contratacion|reembolso",
    // French, German
    "j'ai|j'accepte|je|suis|d'accord|lu|accepte|avec|et|les|le|des|du|generales?|vente|ventes|d'utilisation|\
     utilisation|confidentialite|retour|remboursement|annulation|livraison",
    "ich|habe|die|den|der|das|allgemeinen?|gelesen|und|akzeptiere|stimme|zu|bin|mit|einverstanden",
    // Portuguese, Italian
    "li|e|aceito|concordo|com|os|as|do|da|dos|das|gerais|privacidade|devolucao|entrega|ho|letto|accetto|i|gli|di|della|\
     dei|generali|vendita|utilizzo|servizio|riservatezza|recesso",
];
pub(crate) const TERMS_THEMSELVES: &str = "terms|conditions|policy|policies|terminos|condiciones|politicas?|aviso|\
     politique|geschaftsbedingungen|agb|(?:nutzungs|verkaufs|zahlungs)bedingungen|widerrufsbelehrung|\
     datenschutzerklarung|termos|condicoes|termini|condizioni|informativa";
/// Behind one of those: "conditions of purchase", "condiciones de pago".
pub(crate) const TERMS_OF: &str = "(?:(?:of|for|de|del|di|do|da|des|du) (?:(?:the|la|las|el|los) )?|d')(?:purchases?|\
     payments?|compras?|pagos?|achats?|paiements?|pagamentos?|acquist[oi]|pagament[oi])";
/// "Transfer data to another user": whole words, and none of a bank.
pub(crate) const MOVES_THINGS: &str = "(?:transfer(?:ring)?|transf(?:iere|erir|ira)|transferer|transferez) (?:(?:my|\
     your|our|their|his|her|its|the|this|that|these|those|all|any|an?|of|users?|user's|account|company|group|shared|\
     selected|existing|current|old|app|drive|docs?|work|personal|phone|mobile|remaining|other|call|chat|project|mis?|\
     tus?|sus?|el|la|los|las|este|esta|estos|estas|tod[ao]s|una?|de|del|les|vos|mes|mon|votre|os|as|seus?|meus?) \
     )*(?:data|files?|folders?|documents?|photos?|pictures?|images?|videos?|music|notes?|contacts?|calendars?|\
     e-?mails?|messages?|chats?|calls?|history|settings|bookmarks?|ownership|projects?|repositor(?:y|ies)|repos?|\
     licen[cs]es?|workspaces?|channels?|sites?|reports?|tasks?|issues?|content|datos|archivos?|ficheros?|carpetas?|\
     documentos?|fotos?|imagenes|musica|notas?|contactos?|calendarios?|correos?|mensajes?|llamadas?|historial|ajustes|\
     propiedad|titularidad|proyectos?|repositorios?|licencias?|canales|informes?|tareas?|contenido|donnees|fichiers?|\
     dossiers?|propriete|appels?|projets?|dados|pastas?|contatos?|propriedade|titularidade|chamadas?)";
/// Whose data it is, where one of them is deleted.
pub(crate) const HAS_DATA: &str = "users?|accounts?|members?|people|employees?|profiles?|devices?|workspaces?|\
     projects?|usuari[oa]s?|cuentas?|miembros?|personas?|emplead[oa]s?|perfil(?:es)?|dispositivos?|proyectos?|\
     utilisateurs?|comptes?|membres?|personnes?|profils?|appareils?|projets?|contas?|membros?|pessoas?|perfis|\
     aparelhos?|projetos?";
/// Their number, and never one to send something to.
pub(crate) const MOVES_A_NUMBER: &str = "(?:transfer(?:ring)?|transf(?:iere|erir|ira)) (?:e?sims?|(?:(?:my|your|the|\
     this|an?|existing|current|old|phone|mobile|mi|tu|su|el|un) )+(?:numbers?|numero(?: de telefono)?|e?sims?))";
/// Behind one of these: to whom, and where.
pub(crate) const TO_THEM: &str = "(?: (?:to|into|from|between|a|al|para|en|de|vers|au|aux) [^ ]+(?: [^ ]+){0,7})?";

/// With one of these a dialog is of a bank, whatever else it seems to move: "Transfer Note Ana Amount". Whole words.
pub(crate) const OF_A_BANK: &[&str] = &[
    "amounts?|iban|bic|swift|sort code|payees?|beneficiar(?:y|ies)|references?|fees?|balance|savings|checking",
    "importes?|cuantia|concepto|beneficiari[ao]s?|comision(?:es)?|saldo|ahorros?|referencia",
    "montants?|motif|libelle|beneficiaires?|solde|epargne|frais",
    "betrag|verwendungszweck|empfanger(?:in)?|gebuhr(?:en)?|kontostand|guthaben",
    "valor|quantia|taxas?|poupanca|importo|causale|commission[ei]|risparmi",
];

/// A page says with one of these what they keep there: a card, or where they live. Whole words.
pub(crate) const OF_WHAT_IS_KEPT: &[&str] = &[
    "cards?|cardholder|security code|cvc|cvv|payment methods?|address(?:es)?|zip code|postal code",
    "tarjetas?|titular|codigo de seguridad|caducidad|(?:metodos?|medios?|formas?) de pago|direccion(?:es)?|codigo \
     postal",
    "cartes?|cryptogramme|(?:moyens?|modes?) de paiement|adresses?|code postal",
    "(?:kredit|debit|bank)?karten?|kartennummer|prufziffer|ablaufdatum|zahlungs(?:methoden?|arten?|mittel)|\
     (?:liefer|rechnungs)?adressen?|anschrift|postleitzahl",
    "cartao|cartoes|codigo de seguranca|(?:formas?|metodos?|meios?) de pagamento|enderecos?|cep",
    "cart[ae]|titolare|codice di sicurezza|metod[oi] di pagamento|indirizz[oi]",
];
