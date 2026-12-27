//! What `form.rs` knows of the form of a card: all that it says, in small letters without accents. Data only.
//!
//! A word that is missing here costs them one question, and one too many may cost money. So there is none here that is
//! also of a plan, a debt, a sum, a time or a thing that is bought, and none that says what for: "Add a card to
//! continue" and "Add a payment method to add a number" want money. A verb stands only with the card, the address or
//! what else is kept, and "data", "phone" and "line" only in the name of a field or in a whole sentence.

/// What it says in one language, piece by piece. What stands on a form in any language is in `ON_ANY`.
pub(crate) struct Form {
    /// The card, a way to pay, or where the bill goes: the first thing that it says. "Mobile data", "Your phone" and
    /// "Cards" may be what is bought there.
    pub is_about: &'static [&'static str],
    /// What else.
    pub says: &'static [&'static str],
    /// Besides, where it asks whether to end or to delete something.
    pub ends: &'static [&'static str],
}

/// Each has a button of its own that pays, and may show on its own form of a card what that will be.
pub(crate) const WALLETS: &[&str] = &[
    "(?:google|g) ?pay|google payments?",
    "apple ?pay",
    "samsung ?pay",
    "shop ?pay",
    "amazon ?pay",
];

/// Whose account it is.
pub(crate) const E_MAIL: &str = r"[a-z0-9._%+-]+@[a-z0-9-]+(?:\.[a-z0-9-]+)*\.[a-z]{2,}";

/// The button that closes it can come before all that.
pub(crate) const CLOSES: &str = "close|cancel|back|cerrar|cancelar|atras|volver|fermer|annuler|retour|schliessen|\
     abbrechen|zuruck|fechar|voltar|chiudi|annulla|indietro";

pub(crate) const ON_ANY: &[&str] = &[
    "google|visa|master ?card|maestro|american express|amex|discover|diners(?: club)?|jcb|union ?pay|c[iv][dcv]2?|cvn|\
     csc|mm|yy(?:yy)?|aa(?:aa)?|jj(?:jj)?|e-?mail|ssl|tls",
    // Where they live, as a list of countries has it chosen: "Spain (ES)".
    "(?:spain|mexico|argentina|colombia|chile|peru|united states(?: of america)?|united kingdom|ireland|canada|\
     australia|france|germany|austria|switzerland|italy|portugal|brazil|espana|estados unidos|reino unido|francia|\
     alemania|italia|brasil|espagne|etats-unis|royaume-uni|allemagne|suisse|belgique|italie|bresil|deutschland|\
     osterreich|schweiz|spanien|frankreich|italien|espanha|franca|alemanha|spagna|stati uniti|regno unito|germania|\
     svizzera|brasile|portogallo)(?: [(][a-z]{2}[)])?",
];

pub(crate) const FORMS: &[Form] = &[
    // English
    Form {
        is_about: &[
            "(?:(?:add|save|store|enter|remember|edit|change|remove|delete|scan|fill in) )?(?:(?:an?|the|your|my|our|\
             this|that|new|another|other) )*(?:(?:credit|debit) ?(?:or|and|/) ?(?:credit|debit) cards?|card)(?: \
             (?:numbers?|details?|info|information|data))?",
            // "Add credit card number" may be a field under "Add credit".
            "(?:(?:add|save|store|enter|remember|edit|change|remove|delete|scan) )?(?:(?:an?|the|your|my|our|this|\
             that|new|another|other) )+(?:credit|debit) cards?(?: (?:numbers?|details?|info|information|data))?",
            "(?:credit|debit) cards?(?: (?:numbers?|details?|info|information|data))?|add (?:credit|debit) \
             cards?(?:[.:?!]| card (?:numbers?|details?|info|information|data))",
            "(?:(?:add|save|store|enter|remember|edit|change|remove|delete) )?(?:(?:an?|the|your|my|our|this|that|new|\
             another|other) )*(?:payment (?:methods?|cards?|info|information|details?|data|options?|profiles?)|\
             billing (?:address(?:es)?|info|information|details?|name|zip(?: code)?|post(?:al )?code|country|city|\
             state|contact|e-?mail|phone))",
            "card ?holder(?:'?s)?(?: name)?|name on (?:(?:the|your) )?card",
        ],
        says: &[
            "(?:(?:add|save|store|enter|remember|edit|change|remove|delete) )?(?:(?:an?|the|your|my|our|this|that|new|\
             another|other) )*address(?:es)?",
            "name|(?:first|last|full|family) name|surname|expir(?:y|ation)(?: (?:date|month|year))?|valid (?:thru|\
             through|until)|date|security code|code|(?:last )?[34][- ]digits?|back|front|reverse",
            // "Line 2", "Suite" and "Your phone" may be what is bought.
            "zip(?: code)?|postal code|post ?code|street(?: address)?|address line [12]|(?:apartment|apt|suite|\
             unit)(?:,? (?:or )?(?:apartment|apt|suite|unit|etc))+|house number|city|town|state|county|province|\
             region|country|territory|(?:phone|mobile|telephone|mobile phone) number|company(?: name)?|optional|\
             (?:indicates )?required fields?",
            "secure(?:ly)?|safe(?:ly)?|encrypted|encryption|(?:is|are|will be) (?:(?:always|securely|safely) \
             )*(?:encrypted|stored|saved)|(?:your|the|all|any) (?:(?:card|payment|billing|personal) )?(?:data|info|\
             information|details) (?:is|are|will be) (?:(?:always|kept|securely|safely) )*(?:encrypted|protected|\
             stored|saved|secure|safe|private)|(?:we )?(?:never|do not|don't|will not|won't) (?:share|sell|store|save|\
             see)(?: or (?:share|sell|store))?(?: (?:(?:your|the|any|this|these) )?(?:(?:card|payment|personal) \
             )?(?:data|info|information|details))?|we accept|accepted cards",
            "(?:to )?pay (?:(?:even|more) )?(?:faster|quicker|quickly|securely|safely)|check ?out (?:faster|quicker|\
             quickly|securely)|for (?:an? )?(?:(?:even|more) )?(?:faster|quicker|easier|secure|safe) (?:check[- \
             ]?outs?|payments?)|next time|(?:in|at|on) (?:(?:every|all|any|your) )*(?:shops?|stores?|apps?|sites?|\
             websites?|devices?)|everywhere|online",
            // "We use this card for all future payments" is another thing.
            "(?:save|store|remember)d?(?: (?:it|this|my|your|the|cards?|details?|info|information|payment|methods?|\
             securely))* for (?:(?:your|my|all|any|the) )*(?:future|next|later|faster|easier) (?:use|payments?|\
             purchases?|orders?|checkouts?|visits?|time)",
            "(?:to|in|on|from|with) (?:(?:your|my|the|this) )?(?:(?:google|apple) )?(?:account|wallet|profile|device|\
             browser)|(?:google|apple) account|you can (?:remove|delete|edit|change) (?:it|them|this|your cards?)(?: \
             (?:at )?any ?time)?",
            "save|cancel|close|back|done|skip|not now|no,? thanks|edit|clear|show|hide|help|learn more|(?:and|&) \
             (?:continue|close)|add(?: (?:cancel|close|back))?$",
            "by (?:continuing|saving|adding|pressing|clicking|tapping)(?: (?:on|the|this|button|save|your|a|card|it|\
             below))*,? (?:you|i) (?:agree|accept|consent)(?: to)?|terms(?: (?:of (?:service|use|the card)|and \
             conditions))?|privacy (?:policy|notice|statement)|describes? how your (?:data|info|information) is \
             (?:handled|stored|protected)",
            "an?|the|your|my|our|this|it|its|and|or|of|on|in|is|are|not|you",
        ],
        ends: &[
            "(?:delet|remov)(?:e|es|ed|ing)|cancel(?:s|l?ed|l?ing)?|unsubscribe|plans?|subscriptions?|memberships?|\
             accounts?|files?|photos?|users?|people|items?|data|cards|everything|all|these|those|their|them|can|will|\
             be|too|also|as well|lost|(?:you(?:'ll)? )?(?:will )?lose|access(?: to)?|(?:can't|cannot|can not) be \
             undone|undo|permanent(?:ly)?|are you sure|sure|do you|really|want to|stays? (?:in|on|saved)|no longer|\
             [0-9]{1,3} (?:users?|files?|photos?|items?|people)|ending (?:in|with) [0-9]{2,4}",
        ],
    },
    // Spanish
    Form {
        is_about: &[
            "(?:(?:anad(?:e|ir)|agreg(?:a|ar)|guard(?:a|ar)|introduc(?:e|ir)|recuerda|recordar|edit(?:a|ar)|cambi(?:a|\
             ar)|quit(?:a|ar)|elimin(?:a|ar)|borr(?:a|ar)|escane(?:a|ar)|rellen(?:a|ar)) )?(?:(?:una?|el|la|los|las|\
             tus?|mis?|sus?|est[ae]|otr[ao]s?|nuev[ao]s?) )*(?:(?:datos|numeros?|detalles|informacion|titular|\
             nombre(?: del titular)?) (?:de|en) (?:(?:la|tu|mi|su) )?)?(?:tarjeta(?: (?:nueva|bancaria|guardada))*(?: \
             de (?:credito|debito)(?: ?(?:o|y|/) ?(?:de )?(?:credito|debito))?)?|tarjetas (?:de (?:credito|debito)(?: \
             ?(?:o|y|/) ?(?:de )?(?:credito|debito))?|bancarias|guardadas))",
            "(?:(?:anad(?:e|ir)|agreg(?:a|ar)|guard(?:a|ar)|introduc(?:e|ir)|recuerda|recordar|edit(?:a|ar)|cambi(?:a|\
             ar)|quit(?:a|ar)|elimin(?:a|ar)|borr(?:a|ar)) )?(?:(?:una?|el|la|los|las|tus?|mis?|sus?|est[ae]|\
             otr[ao]s?|nuev[ao]s?) )*(?:(?:metodos?|medios?|formas?|datos|informacion|opciones|detalles|perfil) de \
             pagos?|(?:direccion(?:es)?|datos|informacion|nombre|pais|codigo postal|correo) de facturacion)",
        ],
        says: &[
            "(?:(?:anad(?:e|ir)|agreg(?:a|ar)|guard(?:a|ar)|introduc(?:e|ir)|recuerda|recordar|edit(?:a|ar)|cambi(?:a|\
             ar)|quit(?:a|ar)|elimin(?:a|ar)|borr(?:a|ar)) )?(?:(?:una?|el|la|los|las|tus?|mis?|sus?|est[ae]|\
             otr[ao]s?|nuev[ao]s?) )*direccion(?:es)?",
            "titular|nombre(?: y apellidos)?|apellidos?|fecha(?: de (?:caducidad|vencimiento|expiracion))?|caducidad|\
             vencimiento|valid[ao] hasta|codigo(?: (?:de (?:seguridad|verificacion)|postal))?|(?:ultimos )?[34] \
             digitos|reverso|dorso|parte (?:trasera|de atras|posterior)",
            // "Seguro de móvil", "Datos en España" and "Línea 2" are bought.
            "calle|linea de direccion [12]|direccion,? linea [12]|piso,? (?:(?:y|o) )?puerta|ciudad|poblacion|\
             localidad|municipio|provincia|estado|region|pais|numero de (?:telefono|movil)|correo(?: electronico)?|\
             empresa|opcional|campos? obligatorios?",
            "de forma segura|con seguridad|cifrad[ao]s?|encriptad[ao]s?|guardad[ao]s?|se (?:guarda|almacena|\
             cifra)(?:n|ra|ran)?|(?:todos )?(?:tus|los|sus) datos (?:(?:de (?:pago|la tarjeta|tu tarjeta)|personales|\
             bancarios) )?(?:(?:estan|estaran|son|van|quedan) (?:siempre )?(?:cifrados|encriptados|protegidos|seguros|\
             guardados|a salvo)|se (?:guardan|guardaran|almacenan|cifran|encriptan))|(?:nunca|no) (?:compartimos|\
             compartiremos|guardamos|vemos)(?: (?:tus|los|sus) datos)?|aceptamos",
            "(?:para )?pag(?:a|ar|ue|as) (?:mas (?:rapido|rapidamente|deprisa)|con seguridad|de forma segura)|la \
             proxima vez|en (?:(?:tod[ao]s|cualquier|las|los|tus) )*(?:tiendas?|webs?|sitios?|apps?|aplicaciones|\
             paginas?|dispositivos?)",
            "(?:guard(?:a|ar|ad[ao]s?)|recuerda|recordar)(?: (?:l[ao]s?|esta|mi|mis|tu|tus|tarjetas?|datos|metodo|de|\
             pago))* para (?:(?:(?:mis|tus|las|los|la|el) )*(?:futur[ao]s|proxim[ao]s?|siguientes?) (?:pagos?|\
             compras?|pedidos?|vez|veces)|(?:(?:mis|tus) )?(?:pagos|compras|pedidos) futur[ao]s)",
            "(?:a|en|de) (?:(?:tu|mi|la|el|su|este) )?(?:cuenta(?: de google)?|cartera|perfil|dispositivo|navegador|\
             google pay|apple pay)|cuenta de google",
            "guardar|cancelar|cerrar|atras|volver|listo|hecho|omitir|saltar|ahora no|no,? gracias|editar|borrar|\
             mostrar|ocultar|ayuda|mas informacion|saber mas|[ye&] (?:continuar|seguir|cerrar)|(?:anadir|agregar)(?: \
             (?:cancelar|cerrar|volver))?$",
            "al (?:continuar|guardar|anadir|pulsar)(?: (?:tu|la|el|tarjeta|boton|en))*,? acept(?:as|o)|terminos(?: \
             (?:y condiciones|del servicio|de servicio|de uso))*|condiciones(?: (?:del servicio|de servicio|de uso))?|\
             (?:aviso|politica|declaracion) de privacidad|describen? como se (?:gestionan|tratan|protegen) tus datos",
            "una?|el|la|los|las|tus?|mis?|sus?|nuestr[ao]s?|este|esta|y|o|de|del|en|es|son|no",
        ],
        ends: &[
            "(?:se |te )?(?:elimin|borr|quit|cancel)(?:a|an|ar|as|ara|aras|aran|ad[ao]s?)|darse de baja|baja|\
             plan(?:es)?|suscripci(?:on|ones)|membresia|cuentas?|archivos?|ficheros?|fotos?|usuarios?|personas?|\
             elementos?|datos|tarjetas|acceso(?: a)?|tod[ao]s?|tambien|perderas|se perderan?|no se puede deshacer|no \
             podras deshacerlo|para siempre|permanentemente|definitivamente|estas segur[ao]|seguro que|quieres|de \
             verdad|se quedan? en|[0-9]{1,3} (?:usuarios?|archivos?|fotos?|elementos?|personas?)|terminad[ao] en \
             [0-9]{2,4}",
        ],
    },
    // French
    Form {
        is_about: &[
            "(?:(?:(?:ajout|enregistr|modifi|chang|supprim|retir)(?:e|er|ez)|(?:memoris|scann)(?:e|er|ez)|saisir|\
             saisissez) )?(?:(?:une?|le|la|les|l|votre|vos|mon|ma|mes|ce|cette|autre|nouveau|nouvelle) \
             )*(?:(?:numeros?|informations|donnees|details|titulaire|nom(?: du titulaire)?) (?:de |sur )(?:(?:la|\
             votre|ma) )?)?(?:carte(?: (?:de (?:credit|debit|paiement)(?: ?(?:ou|et|/) ?(?:de )?(?:credit|debit))?|\
             bancaire|enregistree))*|cartes (?:de (?:credit|debit|paiement)(?: ?(?:ou|et|/) ?(?:de )?(?:credit|\
             debit))?|bancaires|enregistrees))",
            "(?:(?:ajout|enregistr|modifi|chang|supprim|retir)(?:e|er|ez) )?(?:(?:une?|le|la|les|l|votre|vos|mon|ma|\
             mes|ce|cette|autre|nouveau|nouvelle) )*(?:(?:moyens?|modes?|methodes?|informations?|donnees|coordonnees|\
             options?|details) de paiement|(?:(?:l')?adresses?|informations?|coordonnees|donnees) de facturation)",
        ],
        says: &[
            "(?:(?:ajout|enregistr|modifi|chang|supprim|retir)(?:e|er|ez) )?(?:(?:une?|le|la|les|l|votre|vos|mon|ma|\
             mes|ce|cette|autre|nouveau|nouvelle) )*(?:l')?adresses?",
            "titulaire|(?:nom et )?prenom|nom(?: et prenom)?|date(?: d'expiration)?|expiration|code(?: (?:de \
             (?:securite|verification)|postal))?|cryptogramme(?: visuel)?|(?:les )?[34] (?:derniers )?chiffres|verso|\
             recto|dos",
            // "Un portable", "Ligne 2" and "Données de votre mobile" are bought.
            "rue|ligne d'adresse [12]|adresse,? ligne [12]|ville|commune|departement|region|pays|numero de \
             (?:telephone|portable|mobile)|courriel|entreprise|societe|facultatif|optionnel|champs? obligatoires?",
            "securisee?s?|chiffree?s?|enregistree?s?|(?:toutes )?vos (?:donnees|informations|coordonnees) (?:(?:de \
             (?:carte|paiement)|bancaires|personnelles) )?(?:sont|seront|restent) (?:toujours )?(?:chiffrees|cryptees|\
             securisees|protegees|enregistrees)|nous acceptons|nous ne (?:partageons|conservons) (?:pas|jamais)(?: \
             vos (?:donnees|informations))?|en toute securite",
            "(?:pour )?pay(?:e|er|ez) (?:plus (?:vite|rapidement)|en toute securite)|partout|en ligne|la prochaine \
             fois|dans (?:(?:toutes?|tous|les|vos) )*(?:boutiques?|magasins?|applications?|sites?)",
            "(?:enregistr|memoris)(?:e|er|ez)(?: (?:la|ma|votre|cette|carte|mes|informations|moyen de paiement))* \
             pour (?:(?:mes|vos|les|la) )*(?:futurs?|futures|prochaine?s?) (?:paiements?|achats?|commandes?|fois)",
            "(?:a|dans|sur|de|avec) (?:(?:votre|mon|ce|le) )?(?:compte(?: google)?|portefeuille|profil|appareil|\
             navigateur)|compte google",
            "enregistrer|annuler|fermer|retour|termine|ignorer|passer|pas maintenant|non,? merci|modifier|effacer|\
             afficher|masquer|en savoir plus|(?:et|&) (?:continuer|poursuivre|fermer)|ajouter(?: (?:annuler|fermer|\
             retour))?$",
            "en (?:continuant|enregistrant|ajoutant|cliquant)(?: (?:votre|la|le|carte|sur|bouton))*,? vous acceptez|\
             conditions(?: (?:d'utilisation|generales|de service|du service))*|(?:avis|politique|regles|charte|\
             declaration) de confidentialite|(?:decrit|decrivent|explique) comment vos donnees sont (?:traitees|\
             gerees|protegees)",
            "une?|le|la|les|l|d|votre|vos|mon|ma|mes|notre|nos|ce|cette|et|ou|de|du|des|en|sur|est|sont",
        ],
        ends: &[
            "(?:supprim|annul|resili|retir)(?:e|er|ez|ee?s?|era|erez|eront)|desabonner|se desabonner|sera|seront|\
             forfait|abonnements?|comptes?|fichiers?|photos?|utilisateurs?|personnes?|elements?|donnees|cartes|\
             acces(?: a)?|tous?|toutes?|aussi|egalement|perdrez|perdu(?:e|s|es)?|cette action est irreversible|\
             definitivement|etes-vous sur|voulez-vous|vraiment|vous|reste(?:nt)? (?:dans|enregistree?s?)|[0-9]{1,3} \
             (?:utilisateurs?|fichiers?|photos?|elements?|personnes?)|se terminant par [0-9]{2,4}",
        ],
    },
    // German
    Form {
        is_about: &[
            // "Karten" are tickets as well.
            "(?:(?:eine?n?|die|ihre|deine|meine|diese|neue|andere|weitere) )*(?:karte|(?:kredit|debit|bank|\
             zahlungs)karten?|kredit- ?(?:oder|und|/) ?debitkarten?|zahlungs(?:methoden?|arten?|mittel|daten|\
             informationen|optionen|details|profil)|rechnungs(?:adressen?|anschrift))(?: (?:hinzufugen|speichern|\
             eingeben|bearbeiten|andern|entfernen|loschen|scannen|merken))?",
            "kartennummer|kartendaten|(?:name des )?karteninhaber(?:in|s)?|name auf der karte",
        ],
        says: &[
            "(?:(?:eine?n?|die|ihre|deine|meine|diese|neue|andere|weitere) )*(?:adressen?|anschrift)(?: (?:hinzufugen|\
             speichern|eingeben|bearbeiten|andern|entfernen|loschen))?",
            "name|inhaber(?:in)?|vorname|nachname|ablaufdatum|gultig bis|datum|pruf(?:ziffer|nummer)|\
             kartenpruf(?:ziffer|nummer)|sicherheits(?:code|nummer)|code|[34][- ]?(?:stelliger?|ziffern|stellen)|\
             ruckseite|vorderseite",
            "adresszeile [12]|strasse|hausnummer|postleitzahl|plz|ort|stadt|bundesland|land|region|telefonnummer|\
             handynummer|mobilnummer|e-?mail-adresse|firma|optional|pflichtfeld(?:er)?",
            "sicher|verschlusselt|gespeichert|(?:wird|werden) (?:(?:sicher|verschlusselt) )*(?:gespeichert|\
             ubertragen)|(?:alle )?(?:ihre|deine) (?:(?:karten|zahlungs)?daten|angaben|informationen) (?:werden|sind|\
             bleiben) (?:(?:immer|sicher|verschlusselt) )*(?:gespeichert|ubertragen|geschutzt|verschlusselt|sicher)|\
             wir akzeptieren",
            "(?:schneller|sicher(?:er)?) (?:be)?zahlen|(?:beim )?nachste[ns] mal|uberall|in (?:(?:allen|jedem|vielen|\
             deinen|ihren) )*(?:shops?|geschaften|apps?|websites?)",
            "fur (?:(?:alle|die|deine|meine|ihre) )*(?:zukunftigen?|kunftigen?|weiteren?|spateren?|nachsten?) \
             (?:zahlungen|einkaufe|kaufe|bestellungen|mal) (?:speichern|merken|sichern)",
            "(?:in|zu|im|auf|mit) (?:(?:ihrem|deinem|meinem|dem|diesem|der) )?(?:google-?|google )?(?:konto|wallet|\
             profil|gerat|browser)|google-?konto",
            "speichern|abbrechen|schliessen|zuruck|fertig|uberspringen|nicht jetzt|nein,? danke|bearbeiten|anzeigen|\
             ausblenden|hilfe|mehr (?:erfahren|infos|informationen)|(?:und|&) (?:weiter|fortfahren|schliessen)|\
             hinzufugen(?: (?:abbrechen|schliessen|zuruck))?$",
            "(?:indem|wenn) sie (?:fortfahren|speichern),? (?:stimmen|akzeptieren) sie|nutzungsbedingungen|agb|\
             datenschutz(?:erklarung|hinweise?n?|bestimmungen)?|zu",
            "eine?[nmrs]?|der|die|das|den|dem|des|ihre?[nmrs]?|deine?[nmrs]?|meine?[nmrs]?|diese?[nmrs]?|und|oder|mit|\
             von|auf|in|im|ist|sind",
        ],
        ends: &[
            "(?:ge)?loscht?|geloscht|loschen|entfern(?:en|t)|kundigen|gekundigt|beenden|beendet|abo(?:nnement)?|\
             mitgliedschaft|konto|dateien?|fotos?|nutzer|benutzer|personen|elemente|daten|karten|zugriff(?: auf)?|\
             alle|auch|ebenfalls|wird|werden|verlieren|verloren|kann nicht ruckgangig gemacht werden|dauerhaft|\
             endgultig|sind sie sicher|mochten sie|wirklich|sie|bleibt (?:in|gespeichert)|[0-9]{1,3} (?:nutzer|\
             benutzer|dateien?|fotos?|elemente|personen)|endet auf [0-9]{2,4}",
        ],
    },
    // Portuguese
    Form {
        is_about: &[
            "(?:(?:(?:adicion|salv|guard|edit|alter|insir|inser|remov|exclu)(?:a|ar|e|er|ir)|escane(?:ie|ar)) \
             )?(?:(?:uma?|os?|as?|seus?|suas?|meus?|minhas?|este|esta|outr[ao]|nov[ao]) )*(?:(?:numero|dados|\
             informacoes|nome(?: do titular)?|titular|validade) (?:do|no|de) (?:(?:seu|meu) )?)?(?:cartao(?: (?:de \
             (?:credito|debito)(?: ?(?:ou|e|/) ?(?:de )?(?:credito|debito))?|salvo|bancario))*|cartoes (?:de \
             (?:credito|debito)(?: ?(?:ou|e|/) ?(?:de )?(?:credito|debito))?|salvos|bancarios))",
            "(?:(?:adicion|salv|guard|edit|alter|insir|inser|remov|exclu)(?:a|ar|e|er|ir) )?(?:(?:uma?|os?|as?|seus?|\
             suas?|meus?|minhas?|este|esta|outr[ao]|nov[ao]) )*(?:(?:formas?|metodos?|meios?|dados|informac(?:ao|oes)|\
             opc(?:ao|oes)|detalhes) de pagamentos?|(?:enderecos?|dados|informacoes) de (?:cobranca|faturamento|\
             faturacao))",
        ],
        says: &[
            "(?:(?:adicion|salv|guard|edit|alter|insir|inser|remov|exclu)(?:a|ar|e|er|ir) )?(?:(?:uma?|os?|as?|seus?|\
             suas?|meus?|minhas?|este|esta|outr[ao]|nov[ao]) )*enderecos?",
            // "Seguro Cartão Protegido", "Dados do celular" and "Linha 2" are bought.
            "titular|nome(?: completo)?|sobrenome|validade|data de (?:validade|vencimento|expiracao)|valido ate|\
             codigo(?: (?:de (?:seguranca|verificacao)|postal))?|cep|[34] digitos|verso|rua|linha de endereco [12]|\
             endereco,? linha [12]|complemento|bairro|cidade|estado|pais|regiao|numero de (?:telefone|celular)|\
             empresa|cpf|opcional|campos? obrigatorios?",
            "com seguranca|de forma segura|criptografad[ao]s?|salv[ao]s?|guardad[ao]s?|armazenad[ao]s?|(?:todos \
             )?(?:os )?seus dados (?:(?:do cartao|de pagamento|pessoais|bancarios) )?(?:sao|estao|ficam|serao) \
             (?:sempre )?(?:criptografados|protegidos|seguros|salvos|armazenados|guardados)|(?:nunca|nao) \
             (?:compartilhamos|partilhamos|guardamos)(?: (?:os )?seus dados)?|aceitamos",
            "(?:para )?pag(?:ue|ar|a) (?:com seguranca|mais (?:rapido|rapidamente|depressa))|[nd]a proxima vez|em \
             (?:(?:tod[ao]s|as|os|qualquer|suas) )*(?:lojas?|apps?|aplicativos?|sites?)",
            "(?:salv|guard|lembr)(?:a|e|ar)(?: (?:os?|meus?|seus?|este|cartao|dados|forma|de|pagamento))* para \
             (?:(?:(?:as|os|a|minhas|meus|suas|seus) )*(?:futur[ao]s|proxim[ao]s?) (?:pagamentos?|compras?|pedidos?|\
             vez)|(?:compras|pagamentos|pedidos) futur[ao]s)",
            "(?:a|na|no|da|do|em) (?:(?:sua|minha|seu|meu) )?(?:conta(?: do google)?|carteira|perfil|dispositivo|\
             navegador)|conta do google",
            "salvar|guardar|cancelar|fechar|voltar|concluido|pular|agora nao|nao,? obrigad[ao]|editar|limpar|mostrar|\
             ocultar|ajuda|saiba mais|[e&] (?:continuar|seguir|fechar)|adicionar(?: (?:cancelar|fechar|voltar))?$",
            "ao (?:continuar|salvar|adicionar|clicar)(?: (?:o|seu|cartao|em|no|botao))*,? voce (?:concorda(?: com)?|\
             aceita)|termos(?: (?:de (?:servico|uso)|e condicoes))*|(?:politica|aviso) de privacidade|descrevem? como \
             (?:os )?seus dados sao (?:tratados|protegidos)",
            "uma?|os?|as?|seus?|suas?|meus?|minhas?|este|esta|e|ou|de|do|da|dos|das|no|na|em|sao",
        ],
        ends: &[
            "(?:exclu|cancel|remov|apag)(?:a|ar|e|er|ir|ira|id[ao]s?|ad[ao]s?)|sera|serao|plano|assinatura|inscricao|\
             contas?|arquivos?|ficheiros?|fotos?|usuarios?|utilizadores|pessoas?|itens|dados|cartoes|acesso(?: a)?|\
             tod[ao]s?|tambem|voce|perdera|nao pode ser desfeit[ao]|permanentemente|definitivamente|tem certeza|\
             deseja|quer|mesmo|ficam? (?:na|salv[ao]s?)|[0-9]{1,3} (?:usuarios?|arquivos?|fotos?|itens|pessoas?)|\
             (?:com )?final [0-9]{2,4}",
        ],
    },
    // Italian
    Form {
        is_about: &[
            "(?:(?:aggiung(?:i|ere)|inseri(?:sci|re)|(?:salv|modific|cambi|elimin)(?:a|are)|rimuov(?:i|ere)|\
             (?:scansion|memorizz)(?:a|are)) )?(?:(?:una?|il|lo|la|le|i|l|tu[oae]|tuoi|mi[oae]|miei|quest[oa]|\
             altr[oa]|nuov[oa]) )*(?:(?:numero|dati|informazioni|(?:nome del )?titolare|nome|intestatario) (?:della|\
             di|sulla) (?:(?:tua|mia) )?)?(?:carta(?: (?:di (?:credito|debito)(?: ?(?:o|e|/) ?(?:di )?(?:credito|\
             debito))?|salvata|bancaria))*|carte (?:di (?:credito|debito)(?: ?(?:o|e|/) ?(?:di )?(?:credito|debito))?|\
             salvate|bancarie))",
            "(?:(?:aggiung(?:i|ere)|inseri(?:sci|re)|(?:salv|modific|cambi|elimin)(?:a|are)|rimuov(?:i|ere)) \
             )?(?:(?:una?|il|lo|la|le|i|l|tu[oae]|tuoi|mi[oae]|miei|quest[oa]|altr[oa]|nuov[oa]) )*(?:(?:metod[oi]|\
             dati|informazioni|opzioni|dettagli|modalita) di pagamento|(?:(?:l')?indirizzo|dati|informazioni) di \
             fatturazione)",
        ],
        says: &[
            "(?:(?:aggiung(?:i|ere)|inseri(?:sci|re)|(?:salv|modific|cambi|elimin)(?:a|are)|rimuov(?:i|ere)) \
             )?(?:(?:una?|il|lo|la|le|i|l|tu[oae]|tuoi|mi[oae]|miei|quest[oa]|altr[oa]|nuov[oa]) )*(?:l')?indirizzo",
            // "Dati del telefono", "Telefono protetto" and "Riga 2" are bought.
            "titolare|intestatario|nome(?: e cognome)?|cognome|(?:data di )?scadenza|valida fino al|codice(?: (?:di \
             (?:sicurezza|verifica)|postale))?|cap|[34] cifre|retro|via|riga (?:di |dell')?indirizzo [12]|indirizzo,? \
             riga [12]|numero civico|citta|comune|provincia|regione|paese|stato|numero di (?:telefono|cellulare)|\
             azienda|facoltativ[oa]|opzionale|camp[oi] obbligatori[oa]?",
            "in (?:modo sicuro|(?:tutta )?sicurezza)|crittografat[oaie]|salvat[oaie]|memorizzat[oaie]|(?:tutti )?i \
             tuoi dati (?:(?:della carta|di pagamento|personali|bancari) )?(?:sono|saranno|restano|vengono) (?:sempre \
             )?(?:protetti|crittografati|al sicuro|salvati|memorizzati)|non condividiamo(?: mai)?(?: i tuoi dati)?|\
             accettiamo",
            "(?:per )?pag(?:a|are) (?:in (?:tutta )?sicurezza|piu (?:velocemente|rapidamente|in fretta))|ovunque|la \
             prossima volta|in (?:(?:tutti|ogni|i) )*(?:negozio?|app|siti)",
            "(?:salv|memorizz|ricord)(?:a|are)(?: (?:la|mia|questa|carta|i|miei|dati|metodo|di|pagamento))* per \
             (?:(?:(?:i|gli|le|la|miei|mie) )*(?:futur[ie]|prossim[aei]) (?:pagamenti|acquisti|ordini|volta)|\
             (?:pagamenti|acquisti|ordini) futuri)",
            "(?:al|nel|sul|con il|del) (?:(?:tuo|mio) )?(?:account(?: google)?|conto google|portafoglio|profilo|\
             dispositivo|browser)|account google",
            "salva|annulla|chiudi|indietro|fatto|salta|non ora|no,? grazie|modifica|cancella|mostra|nascondi|aiuto|\
             scopri di piu|ulteriori informazioni|[e&] (?:continua|prosegui|chiudi)|aggiungi(?: (?:annulla|chiudi|\
             indietro))?$",
            "(?:continuando|salvando|aggiungendo|cliccando)(?: (?:la|carta|su|il|pulsante))*,? accett[io]|termini(?: \
             (?:di (?:servizio|utilizzo)|d'uso|e (?:le )?condizioni))*|condizioni(?: d'uso)?|(?:informativa|norme|\
             avviso) (?:sulla|di) privacy|descriv(?:e|ono) come vengono (?:gestiti|trattati|protetti) i tuoi dati",
            "una?|il|lo|la|i|gli|le|l|tuo|tua|tuoi|tue|mio|mia|miei|mie|quest[oa]|e|o|di|del|della|dei|delle|nel|\
             nella|su|sul|sulla|in|sono",
        ],
        ends: &[
            "(?:elimin|annull|cancell|rimoss)(?:a|are|at[oaie]|[oaie])|disdici|disdire|verr(?:a|anno)|sar(?:a|anno)|\
             piano|abbonamento|iscrizione|account|file|foto|utenti|persone|elementi|dati|carte|accesso(?: a)?|\
             tutt[oaie]|anche|perderai|perso|non si puo annullare|definitivamente|sei sicuro|vuoi|davvero|\
             resta(?:no)? (?:nel|salvat[oaie])|[0-9]{1,3} (?:utenti|file|foto|elementi|persone)|che termina con \
             [0-9]{2,4}",
        ],
    },
];
