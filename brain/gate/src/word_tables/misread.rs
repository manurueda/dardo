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
pub(crate) const LEAVES_IT_BEHIND: &str = "し(?:ない|ません)|せず| ?안 ?(?:함|하기)|하?지 ?(?:않|마)";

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

/// The name of a page or a list, how one gets there, and what takes something off it: "Payment history", "Manage
/// payment methods", "Cancel transfer". With "the payment" alone it may be the last word on it.
pub(crate) const SHOWS: &[&str] = &[
    // English
    "(?:(?:view|see|show|manage|open|check|go to|edit|change) )?(?:(?:my|your|the|all) )*(?:payments? (?:methods?|\
     details?|info|information|history|settings|preferences|options?|profiles?|cards?|receipts?|reminders?|terms|\
     polic(?:y|ies)|records?|dates?|status|activity|limits?|pages?|alerts?|notifications?)|purchases? (?:history|\
     details|info|information|settings|preferences|receipts?|terms|activity|status)|transfers? (?:limits?|fees?|status|\
     receipts?|history)|(?:future|upcoming|past|previous|recent|last|pending|scheduled) (?:payments|purchases|\
     transfers)|payments|purchases|transfers)",
    "restore (?:(?:my|your|the|all|previous|past) )*purchases?",
    "(?:cancel|delete|remove|stop|pause) (?:(?:this|the|my|your|all|an?|scheduled|pending|upcoming|future|next|last|\
     automatic|recurring) )*(?:payments?|purchases?|transfers?)",
    "check ?out (?:(?:this|the|an?|new|remote|local|selected) )*(?:branch|commit|tag|revision|pull request)",
    // Spanish
    "(?:(?:ver|mostrar|gestionar|administrar|consultar|editar|cambiar|ir a) )?(?:(?:los|las|mis|tus|sus|el|la) \
     )*(?:(?:metodos?|medios?|formas?|historial|datos|detalles?|informacion|ajustes|opciones|preferencias|tarjetas?|\
     recibos?|recordatorios?|avisos|condiciones|politica|fechas?|estado|limites?) de (?:(?:los|las|mis|tus|sus|la|el) \
     )?(?:pagos?|compras?|transferencias?)|(?:(?:futur|proxim|ultim)[ao]s )?(?:pagos|compras|transferencias)(?: \
     (?:futur[ao]s|anteriores|recientes|pendientes|programad[ao]s))?)",
    "restaurar (?:(?:las|mis|tus) )?compras",
    "(?:cancel|elimin|borr|quit|anul|paus)(?:a|ar) (?:(?:este|esta|el|la|los|las|mis?|una?|proxim[ao]) )*(?:pagos?|\
     compras?|transferencias?)(?: (?:programad[ao]s?|pendientes?|automatic[ao]s?|recurrentes?))?",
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
/// Who does this with a card pays with it what the last one did not: whole words of a button.
pub(crate) const PAYS_WITH_IT: &str = "(?:use|update|change|replace|switch to|try) (?:(?:an?|the|my|your|this|that|\
     another|new|different|other|credit|debit|bank|saved|existing) )*(?:cards?|payment (?:methods?|info|information|\
     details?|options?))|\
     (?:us(?:a|ar|e)|utiliz(?:a|ar)|actualiz(?:a|ar)|cambi(?:a|ar)|modific(?:a|ar)) (?:(?:una?|el|la|los|las|mis?|\
     tus?|sus?|esta?|este|otr[ao]|nuev[ao]) )*(?:tarjetas?|(?:metodos?|medios?|formas?|datos|informacion) de pago)|\
     (?:utilis|modifi|chang)(?:e|er|ez) (?:(?:une?|le|la|les|ma|mon|mes|votre|vos|cette|ce|autre|nouvelle|nouveau) \
     )*(?:cartes?|(?:moyens?|modes?|methodes?|informations?) de paiement)|\
     (?:(?:kredit|bank)?karten?|zahlungs[a-z]+) (?:verwenden|nutzen|aktualisieren|andern|ersetzen)|\
     (?:us|utiliz|atualiz|alter|mud)(?:e|ar) (?:(?:uma?|o|a|os|as|meus?|minhas?|seus?|suas?|este|esta|outr[ao]|\
     nov[ao]) )*(?:cartao|cartoes|(?:formas?|metodos?|meios?|dados) de pagamento)|\
     (?:us|utilizz|aggiorn|modific|cambi)(?:a|are) (?:(?:una?|il|la|lo|i|le|mi[oa]|tu[oa]|quest[oa]|altr[oa]|\
     nuov[oa]) )*(?:cart[ae]|(?:metod[oi]|dati) di pagamento)|\
     (?:set|make) (?:[a-z]+ ){0,3}default|(?:establec|pon)er (?:[a-z]+ ){0,4}(?:predeterminad|por defecto)[a-z]*|\
     definir (?:[a-z]+ ){0,4}(?:padrao|par defaut)|als standard [a-z]+|imposta(?:re)? (?:[a-z]+ ){0,4}predefinit[oa]";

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

/// Each has a button of its own that pays, and may show beside the form of a card what that will be.
pub(crate) const WALLETS: &str = "(?:google|apple|samsung|shop|g) ?pay|google payments?";
/// On the form of a card these have a word for money, and none goes by it. Any other word for it there may be one that
/// pays. In small letters, and with their accents or without them.
pub(crate) const ON_A_FORM: &[&str] = &[
    // English
    "(?:google|apple|samsung|amazon|shop|g) ?pay|google payments?(?: (?:terms(?: of service)?|privacy (?:notice|policy)|\
     cent(?:er|re)|profiles?|account))?|payments? (?:methods?|info|information|details?|cards?|data|options?|profiles?|\
     settings)|billing (?:address(?:es)?|info|information|details?|name|zip(?: code)?|post(?:al )?code|country|city|\
     state|contact|e-?mail)",
    "(?:to )?pay (?:(?:even|more) )?(?:faster|quicker|quickly|easily|securely|safely)|check ?out (?:faster|quicker|\
     quickly|easily|securely)|(?:for|with) (?:(?:your|all|any|my|the|even|more) )*(?:faster|quicker|easier|easy|quick|\
     fast|secure|safe|simple|future|later|upcoming)(?:,? and (?:faster|easier|safer|secure|simple|easy))? \
     (?:payments?|purchases?|checkouts?|check[- ]out)",
    // Spanish
    "(?:m[eé]todos?|medios?|formas?|datos|informaci[oó]n|tarjetas?|opciones) de pagos?|(?:direcci[oó]n|datos|\
     informaci[oó]n|nombre|pa[ií]s) de facturaci[oó]n|pag(?:a|ar|ue|as) (?:m[aá]s )?(?:r[aá]pido|r[aá]pidamente|\
     f[aá]cil|f[aá]cilmente|con seguridad)|para (?:(?:tus?|mis?|los|las|sus?|el|la) )*(?:(?:futur[ao]s?|\
     pr[oó]xim[ao]s?|siguientes?) (?:pagos?|compras?|pedidos?)|(?:pagos|compras|pedidos) (?:futur[ao]s|posteriores|\
     m[aá]s r[aá]pid[ao]s))",
    // French
    "(?:moyens?|modes?|m[eé]thodes?|informations?|donn[eé]es|coordonn[eé]es|cartes?|options?) de paiement|(?:adresse|\
     informations?|coordonn[eé]es|donn[eé]es) de facturation|pay(?:er|ez|e) plus (?:vite|rapidement|facilement)|\
     pour (?:(?:vos|mes|tes|les|de) )*(?:(?:futur[es]*|prochaine?s?) (?:paiements?|achats?|commandes?)|(?:paiements|\
     achats|commandes) (?:futur[es]*|ult[eé]rieure?s|[aà] venir|plus rapides))",
    // German
    "(?:schneller|einfacher|sicher(?:er)?) (?:be)?zahlen|f[uü]r (?:(?:alle|die|deine|meine|ihre) )*(?:zuk[uü]nftigen?|\
     k[uü]nftigen?|weiteren?|sp[aä]teren?|schnellere) (?:zahlungen|eink[aä]ufe|bestellungen)",
    // Portuguese
    "(?:formas?|m[eé]todos?|meios?|dados|informa[cç](?:[aã]o|[oõ]es)|cart(?:[aã]o|[oõ]es)|op[cç][oõ]es) de pagamentos?|\
     (?:endere[cç]o|dados|informa[cç][oõ]es) de (?:cobran[cç]a|faturamento|fatura[cç][aã]o)|pag(?:ue|ar|a) (?:mais \
     )?(?:r[aá]pido|rapidamente|f[aá]cil|facilmente|depressa|com seguran[cç]a)|para (?:(?:os|as|seus|suas|meus|\
     minhas|teus|tuas) )*(?:(?:futur[ao]s|pr[oó]xim[ao]s) (?:pagamentos|compras|pedidos)|(?:pagamentos|compras|\
     pedidos) futur[ao]s)",
    // Italian
    "(?:metod[oi]|dati|informazioni|cart[ae]|modalit[aà]|opzioni) di pagamento|(?:indirizzo|dati|informazioni) di \
     fatturazione|paga(?:re)? (?:pi[uù] )?(?:velocemente|in fretta|rapidamente|facilmente|in sicurezza)|per (?:(?:i|\
     gli|le|tuoi|tue|miei|mie|tutti) )*(?:(?:futur[ie]|prossim[ie]) (?:pagamenti|acquisti|ordini)|(?:pagamenti|\
     acquisti|ordini) futuri)",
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
/// And with one of these that money may go by it all the same, without a word for that: a card that was refused, a
/// trial that begins, a plan, what is due. Whole words.
pub(crate) const MONEY_GOES: &[&str] = &[
    // English
    "transfer[a-z]*|top[- ]?ups?|recharge|reload|refill|funds|money|cash|crypto|bitcoins?|deposits?|withdraw[a-z]*|\
     invest[a-z]*|amounts?|recurring|standing orders?|schedul[a-z]*|auto[- ]?(?:pay|renew|top|reload|refill|invest|buy|\
     charge|debit|recharge|bill)[a-z]*|automatic[a-z]*|subscri[a-z]*|trials?|memberships?|renew[a-z]*|donat[a-z]*|\
     bids?|charg(?:e|ed|es|ing)|fail(?:s|ed|ure)?|declin[a-z]*|unsuccessful|overdue|past due|ow(?:e|ed|ing)|\
     instal?lments?|retry|try again|orders?",
    "bill(?:s|ed|ing)?|free|due|unpaid|outstanding|balance|invoices?|upgrad[a-z]*|plans?|premium|seats?|tips?|credits|\
     budgets?|rent(?:s|al)?|fees?|prices?|costs?|monthly|yearly|annual(?:ly)?|weekly|(?:a|per|every|each) (?:month|year|\
     week|seat|user)|payees?|beneficiar(?:y|ies)|iban|on (?:file|hold)|suspended|paused|problems?|issues?|\
     go through|not successful|(?:will|we'll) (?:use|be used)|ships?|shipped|insur[a-z]*|bookings?|reserv[a-z]*|\
     tickets?",
    // Spanish
    "transfer[a-z]*|transfier[a-z]*|recarg[a-z]*|fondos|dinero|deposit[a-z]*|invertir|inversion(?:es)?|\
     importes?|recurrentes?|program(?:ar|ad[ao]s?)|domicili[a-z]*|automatic[a-z]*|suscri[a-z]*|(?:periodo de )?prueba|\
     renov[a-z]*|renuev[a-z]*|don(?:ar|acion|ativo)|puj[a-z]*|cobr[a-z]*|cargos?|cargar[a-z]*|fall(?:o|ado|id[ao]s?)|\
     rechazad[ao]s?|denegad[ao]s?|vencid[ao]s?|atrasad[ao]s?|debes|deudas?|plazos|reint[a-z]*|de nuevo",
    "factur[a-z]*|gratis|gratuit[ao]s?|pendientes?|saldo|pedidos?|plan(?:es)?|propinas?|creditos|presupuestos?|\
     alquiler(?:es)?|cuotas?|comision(?:es)?|tarifas?|precios?|cuestan?|costes?|(?:al|por|cada) (?:mes|ano|semana|\
     persona)|mensual[a-z]*|anual[a-z]*|semanal[a-z]*|periodic[ao]s?|beneficiari[ao]s?|iban|concepto|suspendid[ao]s?|\
     en pausa|problemas?|no se (?:ha podido|pudo|puede)|usaremos|contrat[a-z]*|reserv[a-z]*|entradas",
    // French
    "virements?|transfer[a-z]*|recharg[a-z]*|fonds|argent|depot|deposer|investi[a-z]*|montants?|recurrente?s?|\
     programme[re][a-z]*|planifi[a-z]*|prelev[a-z]*|automatique[a-z]*|abonn[a-z]*|essai|renouvel[a-z]*|encher[a-z]*|\
     debite[a-z]*|factur[a-z]*|echou[a-z]*|echec|refuse[a-z]*|impaye[a-z]*|en retard|reessay[a-z]*|a nouveau",
    "gratuit[a-z]*|offert[a-z]*|solde|commandes?|forfaits?|formules?|pourboires?|credits|budgets?|loyers?|frais|prix|\
     couts?|tarifs?|(?:par|chaque) (?:mois|an|annee|semaine|personne)|mensu[a-z]*|annuel[a-z]*|hebdomadaire[a-z]*|\
     beneficiaires?|iban|motif|suspendu[a-z]*|en pause|problemes?|abouti[a-z]*|reserv[a-z]*|billets?",
    // German
    "uberweis[a-z]*|auflad[a-z]*|guthaben|geld|einzahl[a-z]*|auszahl[a-z]*|investier[a-z]*|betrag|wiederkehrend[a-z]*|\
     dauerauftrag|geplant[a-z]*|planen|lastschrift|automatisch[a-z]*|abonn[a-z]*|abo|probe[a-z]*|testphase|\
     mitgliedschaft|verlanger[a-z]*|spende[a-z]*|gebot[a-z]*|belast[a-z]*|abgebucht|fehlgeschlagen|abgelehnt|\
     uberfallig|schuld[a-z]*|raten|erneut",
    "rechnung(?:en)?|berechne[a-z]*|abrechn[a-z]*|gratis|kostenlos[a-z]*|kostenfrei[a-z]*|offene?[nrs]?|fallig[a-z]*|\
     ausstehend[a-z]*|saldo|kontostand|bestellung(?:en)?|tarife?|trinkgeld|budget|miete|gebuhr(?:en)?|preise?|kosten|\
     kostet|(?:im|pro|jeden|jedes|jede) (?:monat|jahr|woche|person)|monatlich[a-z]*|jahrlich[a-z]*|wochentlich[a-z]*|\
     empfanger(?:in)?|iban|verwendungszweck|gesperrt|pausiert|probleme?|nicht (?:erfolgreich|moglich)|konnten? nicht|\
     buchung(?:en)?",
    // Portuguese
    "transfer[a-z]*|recarreg[a-z]*|recarga|fundos|dinheiro|deposit[a-z]*|sacar|saque|investi[a-z]*|recorrentes?|\
     agend[a-z]*|automatic[a-z]*|assin[a-z]*|(?:periodo de )?teste|renova[a-z]*|doar|doacao|cobra[a-z]*|\
     falhou|falha|recusad[ao]s?|atrasad[ao]s?|vencid[ao]s?|parcelas?|novamente",
    "fatur[a-z]*|gratis|gratuit[ao]s?|pendentes?|saldo|pedidos?|planos?|gorjetas?|creditos|orcamentos?|alugue(?:l|is)|\
     taxas?|precos?|custam?|custos?|por (?:mes|ano|semana|pessoa)|(?:tod[ao]|cada) (?:mes|ano|semana)|mensa(?:l|is)\
     [a-z]*|anua(?:l|is)[a-z]*|beneficiari[ao]s?|iban|suspens[ao]s?|pausad[ao]s?|problemas?|nao (?:foi|pode)|\
     reserv[a-z]*",
    // Italian
    "bonific[a-z]*|trasferi[a-z]*|ricaric[a-z]*|fondi|denaro|soldi|deposit[a-z]*|prelev[a-z]*|invest[a-z]*|importo|\
     ricorrent[a-z]*|programmat[a-z]*|addebit[a-z]*|automatic[a-z]*|abbon[a-z]*|prova|rinnov[a-z]*|donazion[a-z]*|\
     fallit[ao]|rifiutat[ao]|scadut[ao]|in ritardo|riprova|di nuovo",
    "fattur[a-z]*|gratis|gratuit[a-z]*|in sospeso|insolut[a-z]*|saldo|ordin[ei]|pian[oi]|manc(?:e|ia)|crediti|budget|\
     affitto|commission[ei]|prezz[oi]|cost(?:a|ano|i|o)|tariff[ae]|(?:al|ogni) (?:mese|anno|settimana)|all'anno|\
     mensil[a-z]*|annual[a-z]*|settimanal[a-z]*|beneficiari[oa]|iban|causale|sospes[oa]|in pausa|problem[ai]|\
     non (?:e|ha) [a-z]+|prenot[a-z]*",
];

/// Who wants to be rid of one of these pays for that, and so does who has to pay for the end itself. Whole words, and
/// besides those for paying.
pub(crate) const COSTS_TO_END: &[&str] = &[
    "ads?|adverts?|advertis(?:ements?|ing)|watermarks?|limits?|branding|paywall|restrictions?",
    "anuncios?|publicidad|marcas? de agua|limites?|restricciones|pubs?|publicites?|filigranes?|werbung|anzeigen",
    "wasserzeichen|marca d'?agua|pubblicita|annunci|filigrana|limiti|реклам[аыу]",
    "(?:cancell?ation|termination|early[- ][a-z]+) (?:fees?|charges?)|penalt(?:y|ies)|penalizacion|\
     (?:comision|cargo) (?:por|de) (?:cancelacion|baja)|frais (?:de |d')?(?:resiliation|annulation)|penalites?|\
     (?:kundigungs|storno)gebuhr(?:en)?|vertragsstrafe|multa|taxa de cancelamento|penale",
    "charg(?:e|ed|es|ing)|bill(?:ed|ing)|fees?|ow(?:e|ed|es|ing)|unpaid|outstanding|cargos?|cobr[a-z]*|factur[a-z]*|\
     permanencia|preleve[a-z]*|frais|gebuhr(?:en)?|berechnet|rechnung(?:en)?|abgebucht|taxas?|fatur[a-z]*|\
     commission[ei]|addebit[a-z]*|fattur[a-z]*",
];
