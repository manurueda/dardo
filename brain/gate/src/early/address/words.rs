//! The words of an address on a site that nobody knows: those that only show something, and those that act. Nobody can
//! list all that a site does, so what may is a list, word by word. The words that act are only for what is written
//! freely, a title, the name of a place on a page or that of an app: there each of them is a no.

use std::sync::LazyLock;

use regex::Regex;

use crate::linear::any_word;
use crate::words::risky;

/// Parts of a path, each a whole one. Some that say the same are not here, for elsewhere they do something: `press` a
/// button of a panel, `team` a room for calls, `latest` a program that comes down, and one of the `videos` plays.
const SHOWS: &str = "about help docs doc documentation guide guides manual handbook blog news article articles story \
     stories pricing prices plans features product products category categories tag tags topic topics learn tutorial \
     tutorials reference examples faq faqs contact jobs careers company support wiki map maps weather \
     forecast sports culture opinion business technology science world trending popular events calendar schedule \
     timetable timetables menu index home overview terms privacy legal sitemap gallery photos music books recipes \
     recipe index.html \
     ayuda precios noticias articulos contacto empresa equipo empleo eventos calendario horarios mapa recetas tiempo \
     cultura deportes economia tecnologia ciencia mundo";

/// Parts of a host: machines that are there to do something, or to count who came by which link.
const MACHINES: &str = "login signin signup sign auth oauth sso id account accounts secure pay payment payments checkout \
     cart order orders unsubscribe optout logout signout api hook hooks webhook webhooks click clicks track tracking trk \
     link links go redirect r l t u e email mail join meet call invite confirm verify activate vote approve admin";

/// A row for each meaning, with the forms that an address uses in English, Spanish, French, German, Italian,
/// Portuguese, Dutch and Polish: the infinitive, what one says of oneself ("ich kuendige") and what one tells somebody to
/// do. Whole words without accents: "ü" is "ue" or "u". Two words may be written as one, and ` .. ` stands for up to three
/// words between them: "sign me out", "schalte die Heizung aus".
///
/// A form that is a small word in another of these languages is not here, or no title in that one would be left: "para"
/// stops something in Spanish and is "for", "comment" is "how" in French, "deja" leaves something and is "already".
const ACTS: &[&str] = &[
    // Log out, sign out
    "logout|log .. out|logoff|log .. off|signout|sign .. out|signoff|sign .. off|cerrar ?sesion|cierra ?sesion|\
     cierre de sesion|desconectar|desconecto|desconecta|desconecte|deconnecter|deconnectez|deconnecte|deconnexion|\
     abmelden|abmeldung|melde?n? .. ab|ausloggen|logge?n? .. aus|disconnetti|disconnettersi|disconnetto|terminar ?sessao|\
     encerrar ?sessao|uitloggen|log .. uit|afmelden|melde?n? .. af|wyloguj|wylogowac|wylogowanie|wylogowuje",
    // Log in, sign in
    "login|log .. in|logon|log .. on|signin|sign .. in|signon|sign .. on|iniciar ?sesion|inicia ?sesion|\
     inicio de sesion|acceder|accedo|accede|acceda|acceso|connecter|connectez|connecte|connexion|anmelden|anmeldung|\
     melde?n? .. an|einloggen|logge?n? .. ein|accedi|accedere|accesso|iniciar ?sessao|entrar|entro|entra|acessar|acesso|\
     acesse|aceder|inloggen|aanmelden|melde?n? .. aan|zaloguj|zalogowac|logowanie|loguje",
    "unsubscribe|unsubscription|optout|opt .. out|baja|desuscribir|desuscribirse|desuscribo|desuscribe|desabonner|\
     desabonnez|desabonne|desabonnement|desinscrire|desinscris|desinscrivez|desinscription|abbestellen|abbestellung|\
     bestelle?n? .. ab|austragen|trage?n? .. aus|disiscriviti|disiscriversi|disiscrivo|disiscrivi|disiscrizione|\
     descadastrar|descadastro|descadastre|desinscrever|desinscrevo|desinscreva|uitschrijven|uitschrijving|\
     schrijf .. uit|schrijven .. uit|wypisz|wypisac|wypisuje|rezygnuj|zrezygnuj|rezygnuje|rezygnacja",
    "delete|deletion|erase|destroy|purge|wipe|borrar|borra|borro|borre|eliminar|elimina|elimino|elimine|suprimir|suprimo|\
     suprima|supprimer|supprime|supprimez|suppression|effacer|effacez|efface|loeschen|loschen|loesche|losche|loesch|\
     losch|loeschung|loschung|eliminare|cancella|cancellare|cancello|cancelli|apagar|apago|apague|excluir|excluo|exclua|\
     verwijderen|verwijder|usun|usunac|usuwam|skasuj|skasowac|kasuje",
    "remove|removal|take .. off|quitar|quita|quito|retirar|retira|retiro|retire|retirer|retirez|enlever|enlevez|enleve|\
     entfernen|entferne|rimuovi|rimuovere|rimuovo|rimuova|togli|tolgo|remover|remova|removo|weghalen|haal .. weg|usun|\
     usunac",
    "cancel|cancellation|abort|cancelar|cancela|cancelo|cancele|cancelacion|anular|anula|anulo|anule|anulacion|annuler|\
     annule|annulez|annulation|resilier|resilie|resiliez|resiliation|abbrechen|breche?n? .. ab|brich .. ab|stornieren|\
     storniere|stornierung|kuendigen|kundigen|kuendige|kundige|kuendigung|kundigung|absagen|sage?n? .. ab|annulla|\
     annullare|annullo|annulli|annullamento|disdici|disdire|disdico|disdica|disdetta|cancelamento|annuleren|annuleer|\
     annulering|opzeggen|opzegging|zeg .. op|anuluj|anulowac|anuluje|anulowanie|odwolaj|odwoluje",
    "confirm|confirmation|confirmar|confirma|confirmo|confirme|confirmacion|confirmer|confirmez|bestaetigen|bestatigen|\
     bestaetige|bestatige|bestaetigung|bestatigung|conferma|confermare|confermo|confermi|confirmacao|bevestigen|bevestig|\
     bevestiging|potwierdz|potwierdzic|potwierdzam|potwierdzenie",
    // Without the Portuguese "aceite", which is oil in every Spanish recipe
    "accept|agree|consent|aceptar|acepta|acepto|acepte|accepter|acceptez|accepte|akzeptieren|akzeptiere|annehmen|\
     nehme?n? .. an|nimm .. an|zustimmen|stimme?n? .. zu|accetta|accettare|accetto|accetti|aceitar|aceita|aceito|\
     accepteren|accepteer|akceptuj|zaakceptuj|akceptowac|akceptuje",
    "approve|approval|authorize|authorise|aprobar|aprueba|apruebo|apruebe|autorizar|autoriza|autorizo|autorice|approuver|\
     approuvez|approuve|autoriser|autorise|autorisez|genehmigen|genehmige|freigeben|gebe?n? .. frei|gib .. frei|approva|\
     approvare|approvo|approvi|autorizzare|autorizza|autorizzo|aprovar|aprove|aprovo|aprova|goedkeuren|goedkeuring|\
     keur .. goed|zatwierdz|zatwierdzic|zatwierdzam",
    "reject|deny|refuse|rechazar|rechaza|rechazo|rechace|rejeter|rejetez|rejette|refuser|refusez|ablehnen|\
     lehne?n? .. ab|zurueckweisen|zuruckweisen|weise?n? .. zurueck|weise?n? .. zuruck|rifiuta|rifiutare|rifiuto|respingi|\
     respingere|respingo|respinga|rejeitar|rejeite|rejeito|rejeita|recusar|recuse|recuso|recusa|afwijzen|wijs .. af|\
     afkeuren|keur .. af|odrzuc|odrzucic|odrzucam",
    "decline|dismiss|declinar|declina|declino|decliner|declinez|absagen|declinare|weigeren|weiger|odmow|odmowic|odmawiam",
    "verify|verification|validate|validation|verificar|verifica|verifico|verifique|verificacion|validar|valida|valido|\
     valide|verifier|verifiez|verifie|valider|validez|verifizieren|verifiziere|verifizierung|ueberpruefen|uberprufen|\
     ueberpruefe|uberprufe|verificare|validare|verificacao|verifieren|verifieer|verificatie|zweryfikuj|weryfikuj|\
     weryfikuje|weryfikacja",
    "activate|activation|activar|activa|activo|active|activacion|activer|activez|aktivieren|aktiviere|aktivierung|\
     freischalten|schalte?n? .. frei|attiva|attivare|attivo|attivazione|ativar|ative|ativo|ativa|ativacao|activeren|\
     activeer|activatie|aktywuj|aktywowac|aktywuje|aktywacja",
    "deactivate|deactivation|desactivar|desactiva|desactivo|desactive|desactivacion|desactiver|desactivez|deaktivieren|\
     deaktiviere|deaktivierung|disattiva|disattivare|disattivo|desativar|desative|desativo|desativa|desativacao|\
     deactiveren|deactiveer|dezaktywuj|dezaktywowac|dezaktywuje",
    "enable|habilitar|habilita|habilito|habilite|activer|aktivieren|abilita|abilitare|abilito|inschakelen|schakel .. in|\
     wlacz|wlaczyc|wlaczam",
    "disable|deshabilitar|deshabilita|deshabilito|deshabilite|inhabilitar|inhabilito|desactiver|deaktivieren|disabilita|\
     disabilitare|disabilito|desabilitar|desabilite|desabilito|desabilita|uitschakelen|schakel .. uit|wylacz|wylaczyc|\
     wylaczam",
    "turnon|turn .. on|switchon|switch .. on|poweron|power .. on|encender|enciende|enciendo|encienda|allumer|allumez|\
     allume|einschalten|schalte?n? .. ein|anschalten|schalte?n? .. an|mache?n? .. an|accendi|accendere|accendo|accenda|\
     ligar|ligue|ligo|aanzetten|zet .. aan|wlacz|wlaczyc",
    "turnoff|turn .. off|switchoff|switch .. off|poweroff|power .. off|shutdown|shut .. down|shut .. off|apagar|apaga|\
     eteindre|eteignez|eteins|ausschalten|schalte?n? .. aus|abschalten|schalte?n? .. ab|mache?n? .. aus|spegni|spegnere|\
     spengo|spenga|desligar|desligue|desligo|desliga|uitzetten|zet .. uit|wylacz|wylaczyc",
    "start|begin|launch|boot|empezar|empieza|empiezo|empiece|iniciar|inicia|inicio|inicie|arrancar|arranca|arranco|\
     arranque|demarrer|demarrez|demarre|commencer|commencez|commence|starten|starte|avvia|avviare|avvio|inizia|iniziare|\
     inizio|comecar|comeco|comece|rozpocznij|zacznij|zaczynam|uruchom|uruchomic|uruchamiam",
    "stop|halt|pause|parar|paro|detener|deten|detengo|detenga|arreter|arretez|arrete|stoppen|stoppe|stopp|anhalten|\
     halte?n? .. an|ferma|fermare|fermo|arresta|arrestare|arresto|interrompi|interrompo|interrompa|pare|zatrzymaj|\
     zatrzymac|zatrzymuje",
    "restart|reboot|resume|retry|rerun|reiniciar|reinicia|reinicio|reinicie|redemarrer|redemarrez|redemarre|relancer|\
     relancez|relance|neu ?starten|neustart|starte?n? .. neu|riavvia|riavviare|riavvio|herstarten|herstart|zrestartuj|\
     restartuj|restartuje",
    "reset|restore|revert|undo|rollback|roll .. back|restablecer|restablece|restablezco|restablezca|restaurar|restaura|\
     restauro|restaure|reinitialiser|reinitialisez|reinitialise|zuruecksetzen|zurucksetzen|setze?n? .. zurueck|\
     setze?n? .. zuruck|reimposta|reimpostare|reimposto|ripristina|ripristinare|ripristino|azzera|azzerare|azzero|\
     redefinir|redefina|redefino|resetten|zresetuj|resetuj|resetuje",
    "run|execute|exec|ejecutar|ejecuta|ejecuto|ejecute|executer|executez|lancer|lancez|lance|ausfuehren|ausfuhren|\
     fuehre?n? .. aus|fuhre?n? .. aus|esegui|eseguire|eseguo|esegua|executar|executo|executa|uitvoeren|voer .. uit|\
     wykonaj|wykonac|wykonuje",
    "trigger|dispatch|disparar|dispara|disparo|dispare|desencadenar|desencadena|declencher|declenchez|declenche|\
     ausloesen|auslosen|loese?n? .. aus|lose?n? .. aus|innesca|innescare|innesco|acionar|acione|aciono|aciona|activeren|\
     wyzwol|wywolaj|wywoluje",
    // Deploy, and build
    "deploy|deployment|build|rebuild|desplegar|despliega|despliego|despliegue|deployer|deployez|deploie|deploiement|\
     bereitstellen|stelle?n? .. bereit|ausrollen|rolle?n? .. aus|distribuisci|distribuire|distribuisco|implantar|\
     implanto|implante|uitrollen|rol .. uit|wdroz|wdrozyc|wdrazam",
    "vote|upvote|downvote|rate|votar|vota|voto|voter|votez|abstimmen|abstimmung|stimme?n? .. ab|votare|stemmen|stem|\
     glosuj|zaglosuj|glosowac|glosuje|glosowanie",
    "like|unlike|favorite|favourite|me ?gusta|j ?aime|aimer|gefaellt ?mir|gefallt ?mir|mi ?piace|curtir|curta|curto|\
     vind ik leuk|polub|lubie to",
    "follow|seguir|sigue|sigo|siguenos|suivre|suivez|folgen|folge|segui|seguire|seguo|segua|seguici|siga|volgen|volg|\
     obserwuj|obserwuje|sledz|sledze",
    "unfollow|dejar de seguir|deja de seguir|dejo de seguir|ne plus suivre|entfolgen|entfolge|smetti di seguire|\
     smetto di seguire|deixar de seguir|deixo de seguir|deixe de seguir|ontvolgen|ontvolg|przestan obserwowac|\
     przestaje obserwowac",
    "join|enroll|enrol|attend|rsvp|count me in|count me out|unirse|unete|me uno|apuntarse|apuntate|apunto|asistir|asisto|\
     asiste|asista|participar|participa|participo|rejoindre|rejoignez|rejoins|participer|participez|beitreten|\
     trete?n? .. bei|tritt .. bei|mitmachen|mache?n? .. mit|teilnehmen|teilnahme|nehme?n? .. teil|nimm .. teil|unisciti|\
     partecipa|partecipare|partecipo|partecipi|participe|deelnemen|neem .. deel|meedoen|doe .. mee|dolacz|dolaczyc|\
     dolaczam",
    "invite|invitation|invitar|invita|invito|invitacion|inviter|invitez|einladen|einladung|lade?n? .. ein|invitare|\
     convidar|convide|convido|convida|convite|uitnodigen|uitnodiging|nodig .. uit|zapros|zaprosic|zaproszenie|zapraszam",
    "call|callback|dial|llamar|llama|llamo|llame|llamada|appeler|appelez|appelle|appel|anrufen|anruf|rufe?n? .. an|\
     chiama|chiamare|chiamo|chiami|chiamata|chamar|chame|chamo|chama|chamada|bellen|bel|zadzwon|dzwon|dzwonie",
    "book|booking|rebook|reservar|reserva|reservo|reserver|reservez|buchen|buche|buchung|prenota|prenotare|prenoto|\
     prenoti|prenotazione|boeken|boek|boeking|zarezerwuj|rezerwuje",
    "reserve|reservation|reservations|reservas|reservieren|reserviere|reservierung|riserva|riservare|riservo|reserveren|\
     reserveer|reservering|rezerwuj|rezerwacja",
    "order|orders|reorder|preorder|pedir|pide|pido|pida|pedido|encargar|encargo|encarga|encargue|commander|commandez|\
     commande|bestellen|bestelle|bestell|bestellung|ordina|ordinare|ordino|ordine|encomendar|encomenda|encomendo|\
     encomende|peco|bestel|bestelling|zamow|zamowic|zamawiam|zamowienie",
    "buy|purchase|comprar|compra|compro|compre|acheter|achetez|achete|achat|kaufen|kaufe|kauf|comprare|acquista|\
     acquistare|acquisto|kopen|koop|kup|kupic|kupuje|zakup",
    "pay|payment|payments|refund|transfer|pagar|paga|pago|pague|payer|payez|paye|paie|paiement|bezahlen|bezahle|zahlen|\
     zahle|zahlung|ueberweisen|uberweisen|ueberweise|uberweise|pagare|pagamento|betalen|betaal|betaling|zaplac|zaplacic|\
     platnosc",
    "cart|carrito|panier|warenkorb|einkaufswagen|carrello|carrinho|winkelwagen|koszyk",
    "basket|cesta|cesto|panier|warenkorb|winkelmandje|winkelmand|koszyk",
    // Check out, and check in
    "checkout|check .. out|checkin|check .. in|finalizar|finaliza|finalizo|finalice|finaliser|finalisez|finalise|caisse|\
     kasse|cassa|finalize|afrekenen|reken .. af|kasa",
    "donate|donation|donar|dona|dono|donacion|faire un don|spenden|spende|donare|donazione|doar|doacao|doneren|doneer|\
     donatie|wesprzyj|wspieram|wplac|wplacam",
    "add|append|insert|anadir|anade|anado|agregar|agrega|agrego|agregue|ajouter|ajoutez|ajoute|hinzufuegen|hinzufugen|\
     fuege?n? .. hinzu|fuge?n? .. hinzu|aggiungi|aggiungere|aggiungo|aggiunga|adicionar|adicione|adiciono|adiciona|\
     toevoegen|voeg .. toe|dodaj|dodac|dodaje",
    // Without "salvo", which is "except"
    "save|bookmark|guardar|guarda|guardo|guarde|salvar|salva|enregistrer|enregistrez|enregistre|sauvegarder|\
     sauvegardez|sauvegarde|speichern|speichere|salvare|salve|opslaan|sla .. op|bewaren|bewaar|zapisz|zapisac|zapisuje",
    "set|configure|establecer|establece|establezco|configurar|configura|configuro|definir|definissez|definis|define|\
     defino|regler|reglez|regle|einstellen|stelle?n? .. ein|festlegen|lege?n? .. fest|imposta|impostare|imposto|\
     configurare|defina|instellen|stel .. in|ustaw|ustawic|ustawiam",
    "change|modify|rename|cambiar|cambia|cambio|cambie|modificar|modifica|modifico|modifique|changer|changez|modifier|\
     modifiez|modifie|aendern|andern|aendere|wechseln|wechsle|cambiare|modificare|mudar|mude|mudo|muda|alterar|altere|\
     altero|altera|wijzigen|wijzig|veranderen|verander|zmien|zmienic|zmieniam",
    "edit|editar|edita|edito|editer|editez|bearbeiten|bearbeite|modificare|edite|bewerken|bewerk|edytuj|edytowac|edytuje",
    // Without "creo", which is "I think"
    "create|generate|crear|crea|creer|creez|cree|erstellen|erstelle|anlegen|lege?n? .. an|creare|criar|crie|crio|cria|\
     aanmaken|maak .. aan|utworz|utworzyc|stworz|tworze",
    "apply|aplicar|aplica|aplico|solicitar|solicita|solicito|solicite|appliquer|appliquez|applique|postuler|postulez|\
     postule|anwenden|wende?n? .. an|bewerben|bewerbe|bewirb|beantragen|beantrage|applica|applicare|applico|candidati|\
     aplique|candidatar|toepassen|pas .. toe|solliciteren|solliciteer|aanvragen|vraag .. aan|zastosuj|aplikuj|aplikuje",
    "register|registration|signup|sign .. up|registrar|registrarse|registra|registrate|registro|inscribirse|inscribete|\
     inscribo|inscribe|inscripcion|inscrire|inscrivez|inscris|inscription|registrieren|registriere|registrierung|\
     registrati|registrare|registrazione|iscriviti|iscrivo|iscrivi|iscrizione|registar|registre|cadastrar|cadastre|\
     cadastra|cadastro|registreren|registreer|registratie|inschrijven|inschrijving|schrijf .. in|zarejestruj|rejestruj|\
     rejestruje|rejestracja",
    "subscribe|subscription|optin|opt .. in|suscribir|suscribirse|suscribete|suscribo|suscribe|suscriba|suscripcion|\
     abonner|abonnez|abonne|abonnement|souscrire|souscris|souscrivez|abonnieren|abonniere|abbonati|abbonarsi|abbono|\
     abbonamento|assinar|assine|assino|assina|subscrever|subscrevo|subscreva|inscrever|inscrevo|inscreva|abonneren|\
     abonneer|subskrybuj|subskrybuje|subskrypcja",
    "renew|renewal|extend|renovar|renueva|renuevo|renueve|renovacion|renouveler|renouvelez|renouvelle|renouvellement|\
     verlaengern|verlangern|verlaengere|verlangere|verlaengerung|verlangerung|erneuern|erneuere|rinnova|rinnovare|\
     rinnovo|renove|renovo|renovacao|verlengen|verleng|vernieuwen|vernieuw|odnow|odnowic|odnawiam|przedluz|przedluzam",
    "upgrade|downgrade|mejorar|mejora|mejoro|mejore|mise a niveau|mettre a niveau|aufruesten|aufrusten|hochstufen|\
     stufe?n? .. hoch|potenzia|upgraden|ulepsz|ulepszam",
    "claim|reclamar|reclama|reclamo|reclame|reclamer|reclamez|beanspruchen|beanspruche|einfordern|fordere?n? .. ein|\
     rivendica|rivendicare|rivendico|richiedi|richiedere|richiedo|richieda|reivindicar|reivindico|reivindique|claimen|\
     opeisen|odbierz|odbieram",
    "redeem|exchange|canjear|canjea|canjeo|canjee|echanger|echangez|echange|einloesen|einlosen|loese?n? .. ein|\
     lose?n? .. ein|riscatta|riscattare|riscatto|resgatar|resgate|resgato|inwisselen|wissel .. in|verzilveren|verzilver|\
     zrealizuj|wymien|wymieniam",
    // Without "baixo", which is "low"
    "download|export|import|descargar|descarga|descargo|descargue|telecharger|telechargez|telecharge|telechargement|\
     herunterladen|lade?n? .. herunter|runterladen|lade?n? .. runter|scarica|scaricare|scarico|scarichi|baixar|baixe|\
     descarregar|descarrego|descarregue|downloaden|pobierz|pobrac|pobieram|sciagnij|sciagam",
    "install|uninstall|instalar|instala|instalo|desinstalar|desinstala|desinstalo|installer|installez|installe|\
     desinstaller|desinstalle|installieren|installiere|deinstallieren|deinstalliere|installa|installare|installo|\
     disinstalla|disinstallo|instale|installeren|installeer|zainstaluj|instaluj|instaluje|odinstaluj",
    "update|refresh|sync|actualizar|actualiza|actualizo|actualice|actualizacion|mettre a jour|mets a jour|\
     mettez a jour|mise a jour|actualiser|actualisez|actualise|aktualisieren|aktualisiere|aktualisierung|aggiorna|\
     aggiornare|aggiorno|aggiorni|aggiornamento|atualizar|atualize|atualizo|atualiza|atualizacao|bijwerken|werk .. bij|\
     updaten|zaktualizuj|aktualizuj|aktualizuje|aktualizacja",
    "send|resend|forward|reply|notify|enviar|envia|envio|envie|mandar|manda|mando|mande|envoyer|envoyez|envoie|envoi|\
     senden|sende|absenden|schicken|schicke|schick|abschicken|versenden|versende|verschicken|verschicke|invia|inviare|\
     invio|mandare|spedisci|spedire|spedisco|verzenden|verzend|versturen|verstuur|sturen|stuur|wyslij|wyslac|wysylam",
    "post|repost|tweet|postear|postea|posteo|comentar|comenta|comento|comente|postez|commenter|commentez|posten|poste|\
     kommentieren|kommentiere|commenta|commentare|commento|postar|plaatsen|zamiesc|zamieszczam|skomentuj|komentuje",
    "publish|unpublish|publicar|publica|publico|publique|publier|publiez|publie|veroeffentlichen|veroffentlichen|\
     veroeffentliche|veroffentliche|pubblica|pubblicare|pubblico|publiceren|publiceer|opublikuj|publikuj|publikuje",
    // "Teile" and "deel" alone are the parts of something
    "share|compartir|comparte|comparto|comparta|partager|partagez|partage|teilen|ich teile|condividi|condividere|\
     condivido|condivida|compartilhar|compartilhe|compartilho|partilhar|partilhe|partilho|delen|ik deel|udostepnij|\
     udostepnic|udostepniam",
    "submit|submission|entregar|entrega|entrego|entregue|soumettre|soumettez|soumets|einreichen|reiche?n? .. ein|\
     abgeben|gebe?n? .. ab|gib .. ab|inviare|submeter|submeta|submeto|indienen|dien .. in|przeslij|przeslac|przesylam|\
     zloz|skladam",
    // Without "fecha", which is a day in Spanish. "Ferme" alone is a farm
    "close|cerrar|cierra|cierro|cierre|fermer|fermez|je ferme|schliessen|schliesse|chiudi|chiudere|chiudo|chiuda|fechar|\
     feche|fecho|sluiten|sluit|zamknij|zamknac|zamykam",
    // "Termine" alone are days in a German calendar
    "end|finish|terminar|termina|termino|acabar|acaba|terminer|terminez|je termine|finir|finissez|finis|beenden|beende|\
     terminare|finire|finisco|finisci|encerrar|encerre|encerro|encerra|beeindigen|beeindig|zakoncz|zakonczyc|koncze",
    "leave|withdraw|abandonar|abandona|abandono|abandone|dejar|dejo|deje|quitter|quittez|quitte|verlassen|verlasse|\
     austreten|trete?n? .. aus|tritt .. aus|lascia|lasciare|lascio|abbandona|abbandonare|abbandono|deixar|deixe|deixo|\
     verlaten|verlaat|opusc|opuscic|opuszczam",
    "exit|salir|salgo|salga|sortir|sortez|sors|verlassen|esci|uscire|esco|esca|sair|saio|saia|afsluiten|sluit .. af|\
     wyjdz|wyjsc|wychodze",
    "quit|kill|terminate|salir|quitter|beenden|esci|sair|afsluiten|zakoncz",
    "clear|flush|limpiar|limpia|limpio|limpie|nettoyer|nettoyez|nettoie|bereinigen|bereinige|pulisci|pulire|pulisco|\
     limpar|limpe|limpo|limpa|leegmaken|maak .. leeg|wyczysc|czysc|czyszcze",
    "empty|vaciar|vacia|vacio|vacie|vider|videz|vide|leeren|leere|svuota|svuotare|svuoto|esvaziar|esvazie|esvazio|\
     leegmaken|oproznij|oproznic|oprozniam",
    "lock|block|bloquear|bloquea|bloqueo|bloquee|verrouiller|verrouillez|verrouille|bloquer|bloquez|bloque|sperren|\
     sperre|verriegeln|verriegle|abschliessen|schliesse?n? .. ab|blocca|bloccare|blocco|bloqueie|bloqueio|trancar|tranco|\
     tranque|vergrendelen|vergrendel|zablokuj|zablokowac|blokuje",
    "unlock|unblock|desbloquear|desbloquea|desbloqueo|desbloquee|deverrouiller|deverrouillez|deverrouille|debloquer|\
     debloquez|debloque|entsperren|entsperre|aufschliessen|schliesse?n? .. auf|sblocca|sbloccare|sblocco|desbloqueie|\
     desbloqueio|destrancar|destranco|ontgrendelen|ontgrendel|odblokuj|odblokowac|odblokowuje",
    "open|reopen|abrir|abre|abro|ouvrir|ouvrez|ouvre|oeffnen|offnen|oeffne|offne|mache?n? .. auf|apri|aprire|apro|apra|\
     abra|openen|otworz|otworzyc|otwieram",
];

pub(super) fn shows(part: &str) -> bool {
    SHOWS.split(' ').any(|word| word == part)
}

pub(super) fn is_a_machine(part: &str) -> bool {
    MACHINES.split(' ').any(|word| word == part)
}

/// A word in it acts, or the gate would ask about a button of that name. `text`: words without accents, with a space
/// between them.
pub(in crate::early) fn acts(text: &str) -> bool {
    static ACT: LazyLock<Regex> = LazyLock::new(|| {
        let words = ACTS.join("|").replace(" .. ", " (?:[a-z0-9]+ ){0,3}");
        // Who tells somebody to do it for them can say so in the same word: "borrame", "cancellami".
        any_word(&format!("(?:{words})(?:m[ei])?"))
    });
    ACT.is_match(text) || risky(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_that_acts_does_so_in_each_language() {
        for text in [
            "log out|logout|sign out|signout|sign in|signin|log in|login|unsubscribe|delete|remove|cancel|confirm|accept",
            "approve|reject|decline|verify|activate|deactivate|enable|disable|turn on|turn off|start|stop|restart|reset",
            "run|trigger|deploy|vote|like|follow|unfollow|join|invite|call|book|reserve|order|buy|pay|cart|basket",
            "checkout|donate|add|save|set|change|edit|create|apply|register|subscribe|renew|upgrade|claim|redeem",
            "download|install|update|send|post|publish|share|submit|close|end|leave|exit|quit|clear|empty|lock|unlock|open",
            // Log out, unsubscribe, cancel, confirm, vote, buy and delete
            "cerrar sesion|baja|cancelar|confirmar|votar|comprar|borrar",
            "deconnexion|desabonner|annuler|confirmer|voter|acheter|supprimer",
            "abmelden|abbestellen|kuendigen|kundigen|bestaetigen|bestatigen|abstimmen|kaufen|loeschen|loschen",
            "disconnetti|disiscriviti|annulla|conferma|vota|acquista|elimina",
            "sair|descadastrar|cancelar|confirmar|votar|comprar|excluir",
            "uitloggen|uitschrijven|annuleren|bevestigen|stemmen|kopen|verwijderen",
            "wyloguj|wypisz|anuluj|potwierdz|glosuj|kup|usun",
        ] {
            for word in text.split('|') {
                for text in [word.to_owned(), format!("the {word} of trains"), word.to_uppercase()] {
                    assert!(acts(&text), "{text}");
                }
            }
        }
    }

    /// What one says of oneself, and what one tells somebody to do.
    #[test]
    fn a_verb_acts_in_the_forms_that_people_say() {
        for text in [
            "cierro la sesion|borro mi cuenta|confirmo la cita|cancelo el viaje|borrame de la lista|apago la luz",
            "je me desabonne de la liste|je supprime mon compte|annule mon billet|eteins la lumiere|je confirme",
            "ich kuendige mein abo|ich kundige das|ich melde mich ab|ich loesche alles|ich bestaetige die reise",
            "annullo il viaggio|cancellami dalla lista|confermo il posto|spengo la luce|compro il biglietto",
            "cancelo a viagem|desligo a luz|confirmo o lugar|excluo a conta|saio da lista",
            "ik schrijf me uit|ik bevestig de reis|annuleer mijn kaartje|verwijder alles",
            "wypisuje sie z listy|anuluje podroz|potwierdzam miejsce|usuwam konto",
        ] {
            for text in text.split('|') {
                assert!(acts(text), "{text}");
            }
        }
    }

    #[test]
    fn an_act_is_one_with_other_words_in_the_middle_of_it() {
        for text in [
            "sign me out of all the trains|log ana and me out|opt us out|turn the old radio off|switch it on|sign us up",
            "sign me in|opt me in|shut the station down|take me off that list|check my bags in|roll it back",
            "melde mich ab|melden sie mich an|schalte die heizung aus|lad alle freunde ein|sag die reise ab|gib es frei",
            "zet de verwarming uit|schakel het licht in|schrijf mij in|zeg mijn kaart op|voeg ana toe",
        ] {
            for text in text.split('|') {
                assert!(acts(text), "{text}");
            }
        }
        // Three words, and one more.
        assert!(acts("sign ana theo mei out"));
        assert!(!acts("sign ana theo mei bruno out"));
    }

    #[test]
    fn it_counts_only_as_a_whole_word() {
        for text in [
            "the postcards of an old railway town",
            "a bookshop beside the station",
            "an orderly town of settlers",
            "the log of an old train",
            "consejos para viajar en tren",
            "comment voyager en train de nuit",
            "was reisende wissen",
            "",
        ] {
            assert!(!acts(text), "{text}");
        }
    }

    #[test]
    fn in_each_language_there_are_titles_in_which_nothing_acts() {
        for text in [
            "how the old trains ran through the night",
            "la historia del primer tren de la ciudad",
            "les trains de nuit sont deja de retour",
            "die schoensten bahnhoefe der alten welt",
            "i treni notturni piu belli del mondo",
            "os comboios mais bonitos do mundo",
            "de mooiste stations van het hele land",
            "najpiekniejsze dworce kolejowe na swiecie",
        ] {
            assert!(!acts(text), "{text}");
        }
    }

    #[test]
    fn a_word_that_shows_does_not_act() {
        for word in SHOWS.split(' ') {
            assert!(shows(word) && !acts(word), "{word}");
        }
        for part in ["", " ", "logout", "about help", "About", "index", "index.htm"] {
            assert_eq!(shows(part), part == "index", "{part}");
        }
    }

    /// What is looked up in them is of ASCII, so nobody would ever find a form with an accent.
    #[test]
    fn the_tables_are_in_small_letters_without_accents() {
        let words = ACTS.iter().flat_map(|row| row.split('|'));
        for word in words.chain(SHOWS.split(' ')).chain(MACHINES.split(' ')) {
            let is_plain = word.bytes().all(|b| b.is_ascii_lowercase() || b" ?.".contains(&b));
            assert!(is_plain && !word.is_empty() && word.trim() == word, "{word:?}");
        }
    }
}
