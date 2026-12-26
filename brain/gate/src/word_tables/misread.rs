//! What `misread.rs` looks for: words for money where they pay nothing. In small letters, with an accent or without it.
//! Data only.
//!
//! A word that is missing here costs them one question. One too many can cost them money, so a word that also buys
//! something is in none of these.

/// Where one thing that a name says ends: "Save and pay", "保存して支払う".
pub(crate) const BETWEEN: &str =
    r"[&+,;:.?!·•|/()\n、。–—]+|\s-\s|\s(?:and|then|y|luego|e|et|puis|und|dann|и)\s|[并並且及和与與]|して|하고";

/// A name that says no before what it would do: "Don't transfer data".
pub(crate) const LEAVES_IT: &str =
    r"(?:don['’]?t|do not|no|ne pas|ne jamais|nicht|n[aã]o|не|لا|عدم|न|मत)\s+|不要?|请勿|請勿|勿|暂不|暫不";
/// Behind it: "送信しない".
pub(crate) const LEAVES_IT_BEHIND: &str = "し(?:ない|ません)|せず| ?안 ?(?:함|하기)|하?지 ?(?:않|마)";

/// With one of these it may be the last word: "Confirm payment method", "Continue to checkout". Whole words.
pub(crate) const GOES_AHEAD: &[&str] = &[
    // English
    "complet(?:e|ing)|confirm(?:ing)?|finish(?:ing)?|mak(?:e|ing)|plac(?:e|ing)|submit(?:ting)?|authori[sz](?:e|ing)",
    "approv(?:e|ing)|proceed(?:ing)?|continu(?:e|ing)|go|start|begin|send|accept|agree|sign|schedule|subscribe|order",
    "rent|book|reserve|upgrade|renew|activate|enable|unlock|buy|pay",
    // Spanish
    "complet(?:a|ar|e)|confirm(?:a|ar|e|o)|termin(?:a|ar|e)|finali[zc](?:a|ar|e)|reali[zc](?:a|ar|e)|haz|hacer|haga",
    "tramit(?:a|ar|e)|autori[zc](?:a|ar|e)|aprueb[ae]|aprobar|proced(?:a|e|er)|contin[uú](?:a|ar|e)|ir",
    "env[ií](?:a|ar|e)|acept(?:a|ar|e|o)|firm(?:a|ar|e)|program(?:a|ar|e)|suscr[ií]b(?:e|ete|ir|irse|irme)|pid[ea]",
    "pedir|alquil(?:a|ar|e)|reserv(?:a|ar|e)|renovar|renueva|activ(?:a|ar|e)|empezar|empieza|paga|pagar|comprar",
    // French
    "(?:termin|confirm|finalis|effectu|pass|valid|autoris|proc[eé]d|continu|envoy|accept|sign|command|r[eé]serv|pay|\
     achet)(?:e|er|ez)",
    "aller|faire|souscrire|louer|(?:s['’])?abonner",
    // German. A sharp s is two of them in small letters.
    "abschlie(?:ß|ss)en|best[aä]tigen|ausf[uü]hren|durchf[uü]hren|t[aä]tigen|freigeben|fortfahren|weiter|senden",
    "zustimmen|abonnieren|bestellen|buchen|mieten|kaufen|zahlen|bezahlen|starten",
    // Portuguese, Italian
    "conclu(?:a|ir)|efetu(?:e|ar)|fazer|fa[cç]a|prosseguir|prossiga|aceitar|aceite|assinar|assine|come[cç]ar|alugar",
    "(?:conferm|effettu|invi|accett|abbon|ordin|prenot|noleggi|pag|acquist|firm|continu|autorizz)(?:a|are|ati|arsi)",
    "completare|proced(?:i|ere)|iniziare|inizia",
    // Russian
    "подтвердить|завершить|оформить|продолжить|перейти|отправить|совершить|принять|начать|оплатить|купить",
];

/// What belongs to paying and pays nothing itself: "Payment methods". Whole words.
pub(crate) const OF_PAYING: &[&str] = &[
    // English
    "(?:payments?|purchases?) (?:methods?|details?|info(?:rmation)?|history|settings|preferences|options?|profiles?|\
     cards?|receipts?|reminders?|terms|polic(?:y|ies)|records?|dates?|status|address(?:es)?|activity|limits?|pages?|\
     alerts?|notifications?)",
    "transfers? (?:limits?|fees?|status|receipts?|schedule)",
    "(?:future|next|upcoming|past|previous|recent|last|pending|scheduled) (?:payments?|purchases?|transfers)",
    "restor(?:e|ing) (?:(?:my|your|the|all|previous|past) )*purchases?",
    "(?:for|at|during) checkout|checkout (?:[^ ]+ ){0,3}(?:branch|commit|tag|revision|pull request)",
    // Spanish
    "(?:m[eé]todos?|medios?|formas?|historial|datos|detalles?|informaci[oó]n|ajustes|opciones|preferencias|tarjetas?|\
     recibos?|recordatorios?|condiciones|pol[ií]tica|fechas?|estado|l[ií]mites?) de \
     (?:(?:los|las|mis|tus|sus|la|el|mi|tu|su) )?(?:pagos?|compras?|transferencias?)",
    "(?:futur[oa]s?|pr[oó]xim[oa]s?|[uú]ltim[oa]s?|anterior(?:es)?|recientes?|pendientes?) (?:pagos?|compras?)",
    "(?:pagos?|compras?) (?:futur[oa]s?|anterior(?:es)?|recientes?|pendientes?|programad[oa]s?)",
    "restaurar (?:(?:las|mis|tus) )?compras",
    // French
    "(?:moyens?|modes?|m[eé]thodes?|historique|informations?|coordonn[eé]es|d[eé]tails?|param[eè]tres|options?|cartes?|\
     re[cç]us?|rappels?|conditions) (?:de |des |du |d['’])(?:(?:mes|vos|les|la) )?(?:paiements?|achats?|virements?)",
    "restaurer (?:(?:les|mes|vos) )?achats",
    // Portuguese, Italian
    "(?:m[eé]todos?|formas?|meios?|hist[oó]rico|dados|detalhes?|informa[cç](?:[aã]o|[oõ]es)|configura[cç][oõ]es|\
     op[cç][oõ]es|cart(?:[aã]o|[oõ]es)|recibos?) (?:de|do|dos|das) (?:pagamentos?|compras?)",
    "(?:metod[oi]|cronologia|dati|dettagli|impostazioni|informazioni|cart[ae]|opzioni) (?:di|dei|degli) \
     (?:pagamento|pagamenti)",
    // Russian
    "(?:способы?|история|данные|настройки|детали) (?:оплаты|покупок|платежей)",
];
/// All of a thing that a name says: a page or a list of them.
pub(crate) const PAGES_OF_THEM: &str = "(?:(?:my|your|all|the) )?(?:payments|purchases|transfers)|\
     (?:(?:mis|tus|los|las|mes|vos|meus|seus) )?(?:pagos|compras|paiements|achats|virements|zahlungen|pagamentos)";
/// The same in the languages that write no space between their words.
pub(crate) const OF_PAYING_ANYWHERE: &[&str] = &[
    "(?:付款|支付|购买|購買)(?:方式|方法|信息|資訊|资料|資料|记录|記錄|历史|歷史|设置|設定|选项|選項)",
    "お?(?:支払い?|購入|決済)(?:方法|情報|履歴|設定|手段)",
    "(?:결제|구매) ?(?:수단|방법|정보|내역|설정|기록)",
    "भुगतान (?:विधि|विधियां|के तरीके|का तरीका|जानकारी|इतिहास|सेटिंग)",
    "(?:طريقة|طرق|وسيلة|وسائل|معلومات|بيانات|سجل|إعدادات) (?:ال)?(?:دفع|شراء)",
];

/// It keeps something, changes what is kept, or shows it. What stands behind is what it does that to. Whole words.
pub(crate) const KEEPS: &[&str] = &[
    // English
    "sav(?:e|ing)|stor(?:e|ing)|remember|keep|add|edit|chang(?:e|ing)|updat(?:e|ing)|manag(?:e|ing)|view|see|show",
    "choos(?:e|ing)|select|pick|us(?:e|ing)|review|check|remov(?:e|ing)|delet(?:e|ing)|cancel|enter|set up|download",
    "print|export|search|find|filter|sort|replace|switch|track|hide|skip|link|open",
    // Spanish
    "gu[aá]rd(?:a|ar|e|al[oa]s?|arl[oa]s?)|recuerda|recordar|conserv(?:a|ar)|a[nñ]ad(?:e|ir)|agreg(?:a|ar)",
    "edit(?:a|ar)|cambi(?:a|ar)|actualiz(?:a|ar)|gestion(?:a|ar)|administr(?:a|ar)|modific(?:a|ar)|ver|mostrar",
    "muestra|elige|elegir",
    "escog(?:e|er)|seleccion(?:a|ar)|us(?:a|ar)|utiliz(?:a|ar)|revis(?:a|ar)|consult(?:a|ar)|quit(?:a|ar)",
    "elimin(?:a|ar)|borr(?:a|ar)|cancel(?:a|ar)|anul(?:a|ar)|configur(?:a|ar)|introduc(?:e|ir)|descarg(?:a|ar)",
    "busc(?:a|ar)|vincul(?:a|ar)|omit(?:e|ir)",
    // French
    "(?:enregistr|sauvegard|m[eé]moris|conserv|ajout|modifi|chang|g[eé]r|affich|consult|s[eé]lectionn|utilis|supprim|\
     retir|annul|configur|t[eé]l[eé]charg|ignor)(?:e|er|ez)|voir|choisir|choisissez",
    // Portuguese, Italian
    "(?:salv|guard|lembr|adicion|edit|alter|mud|atualiz|gerenci|mostr|selecion|us|utiliz|cancel|configur|consult|apag)\
     (?:e|ar)|escolh(?:a|er)|remov(?:a|er)|exclu(?:a|ir)",
    "(?:salv|memorizz|modific|cambi|aggiorn|mostr|selezion|us|utilizz|elimin|annull|configur)(?:a|are)",
    "aggiung(?:i|ere)|gesti(?:sci|re)|vedi|scegli(?:ere)?|rimuov(?:i|ere)",
    // Russian
    "сохранить|запомнить|добавить|изменить|обновить|управление|посмотреть|показать|выбрать|использовать|удалить",
    "отменить",
];
/// The same in German, where it stands behind what it does that to: "Karte für Zahlungen speichern".
pub(crate) const KEEPS_BEHIND: &[&str] = &[
    "speichern|sichern|merken|hinzuf[uü]gen|bearbeiten|[aä]ndern|aktualisieren|verwalten|anzeigen|ansehen|ausw[aä]hlen",
    "w[aä]hlen|verwenden|l[oö]schen|entfernen|abbrechen|stornieren|einrichten|eingeben|[uü]berspringen",
];
/// It costs less so, and that is another way to save: "Save 20% on this purchase".
pub(crate) const IS_CHEAPER: &str = r"save (?:\d|(?:up|big|more|extra|an? extra|when|if|with|by|on|now|today|money)\b)";

/// The nouns. "Purchase" and "checkout" are more than that: `misread.rs` says when.
pub(crate) const PAYMENTS: &[&str] = &[
    "payments?|purchases?|transfers?|(?:faster|quick|quicker|easy|easier|future|next|secure|[^ ]+[- ]click) checkout",
    "pagos?|compras?|transferencias?|paiements?|achats?|virements?|zahlung(?:en)?|bezahlung|kauf|k[aä]ufe",
    "[uü]berweisung(?:en)?|pagamentos?|pagamenti|acquist[oi]|оплат[аыу]|покупк[аиу]",
];

/// These have the verb in their name.
pub(crate) const WALLETS: &str = "(?:google|apple|samsung|shop|amazon|garmin|fitbit|g) pay";
/// To use one can be to pay with it, and these are not that.
pub(crate) const PUTS_INTO_A_WALLET: &[&str] = &[
    "save|store|add|set up|manage|remove|edit|guardar?|a[nñ]ad(?:e|ir)|agreg(?:a|ar)|configur(?:a|ar|er)|gestionar?",
    "quitar|ajouter|enregistrer|supprimer|hinzuf[uü]gen|einrichten|entfernen|adicionar|salvar|remover|aggiungi|salva",
    "rimuovi",
];

/// All of a thing that a name says, in small letters without accents: it keeps that, and no more.
pub(crate) const KEEPS_THIS: &[&str] = &[
    "(?:save|store|remember|add|edit|change|update|remove|use|choose|select|enter)\
     (?: (?:an?|the|my|your|this|that|these|another|new|different|all|or|default|primary|main|credit|debit|bank|\
     billing|shipping|delivery|contact|personal|saved|company|tax|card|payment|account))* \
     (?:cards?|payments?|methods?|address(?:es)?|info|information|details?|data|profile|names?|numbers?|e-?mails?|\
     phones?|changes|drafts?|preferences|settings|accounts?)(?: (?:for|as|to|on|in|ending) .*)?",
    "(?:guard(?:a|ar|e)|recuerda|recordar|anad(?:e|ir)|agreg(?:a|ar)|edit(?:a|ar)|cambi(?:a|ar)|modific(?:a|ar)|\
     actualiz(?:a|ar)|us(?:a|ar|e)|utiliz(?:a|ar)|elige|elegir|escog(?:e|er)|seleccion(?:a|ar)|introduc(?:e|ir)|\
     quit(?:a|ar))\
     (?: (?:una?|el|la|los|las|mis?|tus?|sus?|esta?|estos|estas|otr[ao]|nuev[ao]|todos|todas|o|de|del|credito|debito|\
     facturacion|envio|entrega|pago|contacto|personales|fiscales|bancari[ao]))* \
     (?:tarjetas?|pago|metodos?|formas? de pago|direccion(?:es)?|informacion|datos|detalles|perfil|nombres?|numeros?|\
     correos?|telefonos?|cambios|borrador|preferencias|ajustes|cuentas?)(?: (?:de|del|para|como|en|a) .*)?",
    "(?:enregistr|sauvegard|memoris|ajout|modifi|chang|utilis|selectionn|retir)(?:e|er|ez)\
     (?: (?:une?|la|le|les|ma|mon|mes|votre|vos|cette|ce|ces|autre|nouvelle?|ou|de|du|des|credit|bancaire|facturation|\
     livraison|paiement))* \
     (?:cartes?|paiement|adresses?|informations?|infos?|donnees|coordonnees|details|profil|noms?|numeros?|\
     modifications|brouillon|preferences|parametres|comptes?)(?: (?:de|du|pour|comme|en|dans) .*)?",
    "(?:(?:neue|andere|diese|meine|die|eine|den|das|als) )*\
     (?:(?:kredit)?karte|zahlungsmethode|zahlungsart|(?:liefer|rechnungs)?adresse|daten|angaben|anderungen|\
     informationen|profil|konto)(?: (?:fur|als) .*)? \
     (?:speichern|sichern|hinzufugen|bearbeiten|andern|verwenden|auswahlen|entfernen|aktualisieren|merken)",
    "(?:(?:salv|guard|adicion|edit|alter|atualiz|us|utiliz|selecion)(?:e|ar)|escolh(?:a|er)|remov(?:a|er))\
     (?: (?:uma?|o|a|os|as|meu|minha|seu|sua|este|esta|outr[ao]|nov[ao]|ou|de|do|da|credito|debito|cobranca|entrega|\
     pagamento))* \
     (?:cartao|cartoes|pagamento|metodo|forma de pagamento|enderecos?|informacoes|dados|detalhes|perfil|alteracoes|\
     rascunho|preferencias|configuracoes|conta)(?: (?:de|do|para|como|em) .*)?",
    "(?:(?:salv|memorizz|modific|cambi|aggiorn|us|utilizz|selezion)(?:a|are)|aggiung(?:i|ere)|scegli(?:ere)?|\
     rimuov(?:i|ere))\
     (?: (?:una?|il|la|lo|i|le|mi[oa]|tu[oa]|quest[oa]|altr[oa]|nuov[oa]|o|di|credito|debito|fatturazione|spedizione|\
     pagamento))* \
     (?:carta|carte|pagamento|metodo|indirizzo|informazioni|dati|dettagli|profilo|modifiche|bozza|preferenze|\
     impostazioni|conto)(?: (?:di|per|come|in) .*)?",
];

/// Of a box to tick: from then on it pays without them. Whole words.
pub(crate) const PAYS_BY_ITSELF: &[&str] = &[
    "auto[- ]?pay(?:ments?)?|automatic(?:ally)? pay(?:ments?)?|pay(?:ments?)? automatically",
    "pagos? autom[aá]ticos?|pagar autom[aá]ticamente|paiements? automatiques?|automatische zahlung(?:en)?",
    "pagamentos? autom[aá]ticos?|pagament[oi] automatic[oi]",
];

/// Who wants to be rid of one of these pays for that. Whole words.
pub(crate) const IS_SOLD: &[&str] = &[
    "ads?|adverts?|advertis(?:ements?|ing)|watermarks?|limits?|branding|paywall|restrictions?",
    "anuncios?|publicidad|marcas? de agua|l[ií]mites?|restricciones|pubs?|publicit[eé]s?|filigranes?|werbung|anzeigen",
    "wasserzeichen|an[uú]ncios?|marca d['’]?[aá]gua|pubblicit[aà]|annunci|filigrana|limiti|реклам[аыу]",
];

/// "Transfer data to another user". In small letters without accents; `spoken.rs` says what stands in braces.
pub(crate) const MOVES_THINGS: &str = "\\b(?:transfer(?:ring|er|e)?|transf(?:iere|erir|ira)) (?:{which} ){0,3}\
     (?:{word} ){0,2}(?:{file}|donnees|fichiers?|propriete|appels?|dossiers?|domaine|arquivos?|dados|propriedade|\
     titularidade|chamadas?|contatos?)(?:{and_so}|[^\\w ])";
/// Between the two one of these is what goes: "Transfer balance to project". Whole words.
pub(crate) const OF_A_BANK: &str = "balance|savings|checking|accounts?|bank|iban|payees?|amounts?|credits?|debit|\
     wallets?|funds?|money|cash|salary|rent|deposit|saldo|cuentas?|ahorros?|banco|importe|cantidad|fondos|dinero|\
     comptes?|solde|banque|epargne|argent|contas?|poupanca|valor|dinheiro";
