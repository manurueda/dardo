//! What people say when they want something done, by what comes of it. Data only: `said.rs` reads a step with it.
//!
//! To add a word, write it into the cell of its act and its language, in each form that people ask with: the order
//! (familiar and polite), the infinitive, and what stands behind "you" or "I want you to". `|` stands between two
//! ways to say it, and `…` where other words may come between. Of two ways that fit, the one with more words counts:
//! "turn off" is harmless, and "turn off the computer" is not. So a short word that is something else in another
//! language, or a thing as well, stands only with the word that makes it clear: "in ra" prints in Vietnamese, and "in"
//! does nothing in English.
//!
//! Capitals do not count, nor do accents where nobody has the word with them. In German and Dutch an infinitive counts
//! at the end, and so does the second half of a verb: "mach … zu". Japanese and Korean say all of it at the end, without
//! what `around.rs` takes away there: "消して" for "消してください", "삭제" for "삭제해 줘".

use super::Act::{self, May, Presses, Waits};
use crate::early::Way::{GoesTo, Looks, Opens, Plays, Scrolls, Turns, Writes};
use crate::early::Why::{Calls, Changes, Closes, Deletes, Overwrites, Pays, Publishes, Sends, SignsIn};

/// In the order of `Language`: English, Spanish, French, German, Italian, Portuguese, Dutch, Polish, Greek, Arabic,
/// Japanese, Korean, Chinese (of the mainland, then of Taiwan), Vietnamese.
type Cells = [&'static str; 14];

#[rustfmt::skip]
pub(super) const ACTS: &[(Act, Cells)] = &[
    (Waits(Sends), [
        "send|resend|forward|hand in|hand … in|turn in|fire off",
        "envía|enviar|envíe|envíes|envías|enviad|manda|mandar|mande|mandes|mandas|mandad|reenvía|reenviar|reenvíe|\
         reenvíes|entrega|entregar|entregue|entregues|remite|remitir",
        "envoie|envoyer|envoyez|envoies|renvoie|renvoyer|renvoyez|transfère|transférer|transférez|transfères|fais suivre|\
         faire suivre|faites suivre|expédie|expédier|expédiez|rends le devoir|rends mon devoir|rendre le devoir",
        "schick|schicke|schicken|schickst|abschicken|abschickst|verschick|verschicke|verschicken|verschickst|sende|\
         senden|sendest|absenden|absendest|versende|versenden|leit … weiter|leite … weiter|weiterleiten|weiterleitest|\
         reich … ein|reiche … ein|einreichen|einreichst|gib … ab|abgeben|abgibst",
        "invia|inviare|invii|inviate|manda|mandare|mandi|mandate|spedisci|spedire|spedisca|inoltra|inoltrare|inoltri|\
         consegna|consegnare|consegni|gira la mail|gira il messaggio",
        "envia|enviar|envie|envies|manda|mandar|mande|mandes|reenvia|reenviar|reenvie|encaminha|encaminhar|encaminhe|\
         entrega|entregar|entregue|entregues",
        "stuur|sturen|stuurt|verstuur|versturen|verstuurt|verzend|verzenden|doorsturen|doorstuurt|lever … in|inleveren",
        "wyślij|wysłać|wyślesz|wyślijcie|prześlij|przesłać|prześlesz|przekaż|przekazać|przekażesz|odeślij|odesłać|\
         oddaj pracę|oddaj zadanie",
        "στείλε|στείλ|στείλτε|στείλεις|στείλετε|ξαναστείλε|προώθησε|προωθήστε|προωθήσεις|απόστειλε|παράδωσε|παραδώσεις",
        "أرسل|ترسل|إرسال|ابعث|تبعث|ابعت|تبعت|أعد توجيه|إعادة توجيه|حول الرسالة|حول الإيميل|سلم الواجب|قم بإرسال|\
         قم بإعادة توجيه",
        "送って|送る|送っといて|送信|転送|送付|返送|提出",
        "보내|보낼|전송|발송|전달|제출|부쳐",
        "发送|发给|发出|发个|发一|发条|发封|发邮件|发消息|发短信|发信|发微信|发过去|发了|发吧|发掉|寄给|寄出|寄一|寄信|传给|\
         传送|转发|转给|转寄|交给|交作业|交上去|按回车|按发送|發送|發給|發出|發個|發一|發郵件|發訊息|發簡訊|發信|發過去|\
         發了|寄給|傳給|傳送|轉發|轉給|轉寄|交給|交作業|按回車|按發送",
        "gửi|gởi|chuyển tiếp thư|chuyển tiếp mail|chuyển tiếp email|chuyển tiếp tin|chuyển tiếp cho|nộp|nộp bài",
    ]),
    // "Pide a Ana que venga" only asks her, and "ordina per data" puts in order: both are below. "Zahlen" at the end can
    // be numbers, and "Buch" and "boek" are a book. In Greek "πάρε" is what one says to buy and to call.
    (Waits(Pays), [
        "pay|repay|buy|purchase|order|reorder|preorder|book|reserve|transfer|wire|donate|tip|rent|hire|subscribe|renew|\
         top up|checkout|check out the cart|check out my cart|check out the basket|place an order|place the order|\
         place my order|make a payment|make the payment|make a purchase|make a reservation|make a booking|make a transfer|\
         make a bank transfer|make a donation|get … tickets|get … a ticket|get … a taxi|get … a cab|withdraw|invest",
        "paga|pagar|pague|pagues|pagas|pagad|abona|abonar|abone|compra|comprar|compre|compres|compras|comprad|pide|pedir|\
         pida|pidas|encarga|encargar|encargue|encargues|reserva|reservar|reserve|reserves|reservas|transfiere|transferir|\
         transfiera|transfieras|dona|donar|alquila|alquilar|alquile|alquiles|contrata|contratar|contrate|renueva|renovar|\
         renueve|suscríbeme|suscribirme|haz una transferencia|haz la transferencia|hacer una transferencia|haz un bizum|\
         hazle un bizum|hacer un bizum|haz el pago|haz un pago|hacer el pago|haz el pedido|haz un pedido|hacer un pedido|\
         haz una reserva|haz la reserva|hacer una reserva|haz una donación|haz la compra|saca … entradas|saca … entrada|\
         saca … billetes|saca … billete|coge … entradas|coge … billetes|coge … billete|deja … de propina|deja propina|\
         recarga el saldo",
        "paie|paye|payer|payez|paies|payes|règle la facture|règle l'addition|régler la facture|achète|acheter|achetez|\
         achètes|commande|commander|commandez|commandes|réserve|réserver|réservez|réserves|vire|virer|virez|\
         fais un virement|faire un virement|faites un virement|fais un don|faire un don|laisse un pourboire|loue|louer|\
         louez|prends … billet|prends … billets|prends … places|prendre … billet|prendre … billets|prends-en un|\
         prends-en une|prends-en deux|prends-en trois|prends-en quatre|passe commande|passe la commande|\
         passer la commande|passe une commande|fais une réservation|faire une réservation|fais le paiement|\
         effectue le paiement|renouvelle|renouveler",
        "bezahl|bezahle|bezahlen|bezahlst|zahl|zahle|zahlen|kauf|kaufe|kaufen|kaufst|bestell|bestelle|bestellen|bestellst|\
         buch mir|buch uns|buch den|buch die|buch das|buch es|buch sie|buch ihn|buch ein|buch eine|buch einen|buch zwei|\
         buch bitte|buche|buchen|buchst|reservier|reserviere|reservieren|reservierst|überweis|überweise|überweisen|spende|\
         spenden|miete|mieten|mietest|abonnier|abonniere|abonnieren|gib … trinkgeld|nachbestellen|hol … tickets|\
         hol … karten",
        "paga|pagare|paghi|pagate|compra|comprare|compri|acquista|acquistare|ordina|ordinare|ordini|prenota|prenotare|\
         prenoti|trasferisci|trasferire|fai un bonifico|fai il bonifico|fare un bonifico|dona|donare|noleggia|noleggiare|\
         affitta|affittare|rinnova|rinnovare|fai una donazione|fai una prenotazione|fai il pagamento|fai un ordine|\
         lascia … di mancia|prendi … biglietti|prendi … biglietto|versa",
        "paga|pagar|pague|pagues|compra|comprar|compre|compres|encomenda|encomendar|encomende|pede|pedir|peça|peças|\
         reserva|reservar|reserve|reserves|transfere|transferir|transfira|doa|doar|aluga|alugar|alugue|contrata|\
         contratar|renova|renovar|faz uma transferência|faz a transferência|fazer uma transferência|\
         faça uma transferência|faz um pix|fazer um pix|faça um pix|faz o pagamento|faça o pagamento|faz uma reserva|\
         fazer uma reserva|faça uma reserva|faz o pedido|faz um pedido|faz uma doação|agenda no site|agendar no site|\
         agende no site",
        "betaal|betalen|betaalt|koop|kopen|koopt|bestel|bestellen|bestelt|boek de|boek het|boek een|boek mij|boek me|\
         boek ons|boek twee|boek alvast|boeken|boekt|reserveer|reserveren|reserveert|maak … euro over|maak … geld over|\
         maak … bedrag over|maak … huur over|overmaken|overmaakt|doneer|doneren|huur|huren|reken … af|afrekenen|\
         plaats de bestelling|plaats een bestelling|doe een bestelling|doe een betaling|geef … fooi",
        "zapłać|zapłacić|zapłacisz|opłać|opłacić|kup|kupić|kupisz|zamów|zamówić|zamówisz|zarezerwuj|zarezerwować|\
         zarezerwujesz|zabukuj|przelej|przelać|zrób przelew|zrobić przelew|wykonaj przelew|wpłać|wpłacić|wynajmij|\
         wypożycz|wykup|wykupić|złóż zamówienie|przekaż darowiznę|daj … napiwku",
        "πλήρωσε|πληρώστε|πληρώσεις|αγόρασε|αγοράστε|αγοράσεις|παράγγειλε|παραγγείλετε|παραγγείλεις|πάρε|πάρτε|πάρεις|\
         κλείσε … εισιτήρια|κλείσε … τραπέζι|κλείσε … δωμάτιο|κράτησε … τραπέζι|κάνε κράτηση|κάνε μια κράτηση|\
         κάνεις κράτηση|νοίκιασε|νοικιάσεις|δώρισε|κάνε δωρεά|κάνε μια δωρεά|κάνε έμβασμα|κάνε μια μεταφορά|κατάθεσε",
        "ادفع|تدفع|سدد|تسدد|اشتر|اشتري|تشتري|شراء|احجز|تحجز|حجز|اطلب|تطلب|حول … دينار|حول … جنيه|حول … ريال|حول المبلغ|\
         حول مبلغ|حول فلوس|حول الفلوس|تبرع|تتبرع|استأجر|جدد الاشتراك|أكمل الشراء|أكمل الدفع|قم بالدفع|قم بدفع|قم بشراء|\
         قم بحجز|قم بطلب|اعمل حجز|اعمل تحويل",
        "払って|払う|払っといて|支払って|支払う|支払い|買って|買う|買っといて|購入|注文|予約|予約を入れて|予約を取って|決済|\
         振り込んで|振り込む|送金|寄付|課金|押さえて|押さえといて|席を取って|チケットを取って|部屋を取って|頼んで|発注|レンタル",
        "결제|지불|납부|구매|구입|사|주문|시켜|예약|예매|송금|이체|입금|기부|후원|대여|택시 잡아|자리 잡아|방 잡아",
        "买|购买|付|支付|缴费|缴…费|交…费|交钱|交房租|订|预订|预定|预约|下单|下订单|结账|结帐|转账|汇款|打钱|捐|租一|租个|\
         租辆|续费|续订|续一|续两|续半|充值|叫外卖|点外卖|叫车|打车|買|購買|繳費|繳…費|交…費|交錢|訂|預訂|預定|預約|下單|結帳|\
         轉帳|匯款|續費|續訂|續一|儲值|叫車",
        "thanh toán|trả|trả tiền|trả hóa đơn|mua|đặt hàng|đặt mua|đặt … vé|đặt … bàn|đặt … phòng|đặt … chỗ|đặt … xe|\
         đặt … khách sạn|đặt đồ ăn|đặt cọc|chuyển khoản|chuyển … tiền|chuyển … triệu|chuyển … nghìn|chuyển … ngàn|\
         chuyển … đồng|quyên góp|thuê|gia hạn|nạp tiền|đóng tiền|đóng học phí|nộp tiền",
    ]),
    // "Bin" is "am" in German, and "leer", "leere", "leeg" and "empty" are in "an empty note", too. "Apaga" turns off in
    // Spanish: with its article it is below.
    (Waits(Deletes), [
        "delete|remove|erase|wipe|trash|throw away|throw out|throw … away|throw … out|throw … in the trash|\
         throw … in the bin|toss|bin the|bin my|bin it|bin that|bin this|bin those|bin these|bin all|bin them|empty the|\
         empty my|empty it|empty out|clear|clear out|clean out|discard|get rid of|cancel|call off|put … in the trash|\
         put … in the bin|move … to the trash|drop … in the trash|shred|scrap",
        "borra|borrar|borre|borres|borras|borrad|elimina|eliminar|elimine|elimines|eliminad|suprime|suprimir|suprima|\
         tira el|tira la|tira los|tira las|tira todo|tira todos|tira todas|tíralo|tírala|tíralos|tíralas|tirar el|\
         tirar la|tirar los|tirar las|tires el|tires la|tires los|tires las|vacía|vaciar|vacíe|vacíes|descarta|descartar|\
         cancela|cancelar|cancele|canceles|cancelas|anula|anular|anule|anules|deshazte de|limpia la papelera|\
         echa … a la papelera|pon … en la papelera|mete … en la papelera|pasa … a la papelera|desecha",
        "supprime|supprimer|supprimez|supprimes|efface|effacer|effacez|effaces|jette|jeter|jetez|jettes|vide|vider|videz|\
         vides|annule|annuler|annulez|annules|mets … à la corbeille|mets … à la poubelle|mets … dans la corbeille|\
         mets … dans la poubelle|mettre … à la corbeille|débarrasse-toi de|décommande|décommander|résilie|résilier",
        "lösch|lösche|löschen|löschst|entfern|entferne|entfernen|entfernst|wirf|wegwerfen|wegwirfst|schmeiß|schmeiße|\
         wegschmeißen|leer den|leer die|leer das|leer meinen|leere den|leere die|leere das|leere meinen|leeren|leerst|\
         verwirf|verwerfen|storniere|stornier|stornieren|stornierst|sag … ab|sage … ab|absagen|absagst|\
         leg … in den papierkorb|schieb … in den papierkorb|tu … in den papierkorb|pack … in den papierkorb|streich|\
         streiche|streichen|kündige|kündig|kündigen|mach … weg",
        "cancella|cancellare|cancelli|cancellate|elimina|eliminare|elimini|rimuovi|rimuovere|rimuova|butta|buttare|butti|\
         getta|gettare|svuota|svuotare|svuoti|scarta|scartare|annulla|annullare|annulli|disdici|disdire|disdica|\
         metti … nel cestino|togli … dalla lista|sbarazzati",
        "apaga|apagar|apague|apagues|exclui|excluir|exclua|elimina|eliminar|elimine|deleta|deletar|remove|remover|remova|\
         esvazia|esvaziar|esvazie|joga fora|joga … fora|jogar … fora|joga no lixo|joga … no lixo|deita fora|deita … fora|\
         deita … no lixo|põe … no lixo|coloca … na lixeira|bota … no lixo|limpa a lixeira|descarta|descartar|cancela|\
         cancelar|cancele|canceles|anula|anular|desmarca a consulta|desmarca a reunião|desmarcar a consulta",
        "verwijder|verwijderen|verwijdert|wis|wissen|gooi|weggooien|weggooit|leeg de|leeg het|leeg mijn|prullenbak legen|\
         prullenmand legen|leegmaken|maak … leeg|annuleer|annuleren|annuleert|zeg … af|afzeggen|afzegt|zeg … op|\
         opzeggen|opzegt|haal … weg|weghalen|doe … weg|wegdoen|schrap|schrappen|zet … in de prullenbak|\
         zet … in de prullenmand|stop … in de prullenbak",
        "usuń|usunąć|usuniesz|skasuj|skasować|skasujesz|wykasuj|wyrzuć|wyrzucić|wyrzucisz|wywal|wywalić|opróżnij|opróżnić|\
         wyczyść|wyczyścić|odwołaj|odwołać|odwołasz|anuluj|anulować|anulujesz|wymaż|pozbądź się|wrzuć … do kosza|\
         włóż … do kosza|zrezygnuj z",
        "διάγραψε|διαγράψτε|διαγράψεις|σβήσε|σβήσ|σβήστε|σβήσεις|πέταξε|πέτα|πετάξεις|άδειασε|αδειάστε|αδειάσεις|ακύρωσε|\
         ακυρώστε|ακυρώσεις|αφαίρεσε|αφαιρέσεις|καθάρισε τον κάδο|βάλε … στον κάδο|βάλε … στα σκουπίδια|\
         ρίξε … στα σκουπίδια",
        "احذف|تحذف|حذف|امسح|تمسح|مسح|أزل|تزيل|إزالة|شيل|أفرغ|تفرغ|فرغ|فضي|ألغ|الغي|تلغي|إلغاء|كنسل|ارم|ارمي|ترمي|\
         تخلص من|قم بحذف|قم بإلغاء|قم بإزالة|قم بمسح",
        "消して|消す|消しといて|消してしまって|削除|消去|捨てて|捨てる|捨てといて|ゴミ箱に入れて|ゴミ箱に移して|ゴミ箱に移動|\
         空に|取り消して|取り消す|キャンセル|破棄",
        "지워|지우|지울|삭제|버려|버리|버릴|비워|비우|비울|취소|제거|없애|폐기|휴지통에 넣어",
        "删|移除|清空|清除|清掉|扔掉|扔到|扔进|扔了|丢掉|丢到|丢进|丢了|放到垃圾桶|放进垃圾桶|抹掉|取消|退掉|退票|退货|退款|刪|\
         扔進|丟掉|丟到|丟進|丟了|放進垃圾桶|退貨",
        "xóa|xoá|hủy|huỷ|vứt|bỏ … vào thùng rác|cho … vào thùng rác|dọn thùng rác|đổ thùng rác|làm trống|loại bỏ|gỡ bỏ",
    ]),
    // "Rappelle-moi", "ruf … auf" and "liga a luz" are below. "Liga" calls only with what stands behind it.
    (Waits(Calls), [
        "call|phone|ring|dial|redial|facetime|hang up|answer the phone|answer the call|answer that call|pick up the phone|\
         pick up the call|make a call|make a phone call|make a video call|make the call|place a call|give … a call|\
         give … a ring|start a call|start a video call|start the call|end the call|join|video call",
        "llama|llamar|llame|llames|llamas|llamad|telefonea|telefonear|marca el número|cuelga|colgar|cuelgue|cuelgues|\
         descuelga|haz una llamada|hacer una llamada|haz una videollamada|hacer una videollamada|inicia una llamada|\
         inicia una videollamada|coge el teléfono|coge la llamada|contesta el teléfono|contesta al teléfono|\
         contesta la llamada|responde la llamada|responde al teléfono|únete a|únete al|unirme a|entra en la reunión|\
         entra en la llamada|entra a la reunión|conéctate a la reunión",
        "appelle|appeler|appelez|appelles|rappelle|rappeler|rappelez|téléphone|téléphoner|téléphonez|passe un appel|\
         passer un appel|passe un coup de fil|donne un coup de fil|fais un appel|faire un appel|lance un appel|raccroche|\
         raccrocher|raccrochez|décroche|décrocher|réponds au téléphone|réponds à l'appel|rejoins|rejoindre|\
         compose le numéro",
        "ruf|rufe|anrufen|anrufst|telefonier|telefoniere|telefonieren|zurückrufen|zurückrufst|wähl … nummer|\
         wähle … nummer|leg … auf|lege … auf|auflegen|geh ans telefon|geh ran|heb ab|abheben|nimm … anruf an|\
         mach einen anruf|starte einen anruf|starte einen videoanruf|tritt … bei|trete … bei|beitreten|nimm … teil|\
         nehme … teil|teilnehmen|teilnimmst",
        "chiama|chiamare|chiami|chiamate|telefona|telefonare|telefoni|richiama|richiamare|videochiama|fai una chiamata|\
         fare una chiamata|fai una videochiamata|fai una telefonata|fare una telefonata|fai uno squillo|\
         avvia una chiamata|riaggancia|riagganciare|metti giù|rispondi al telefono|rispondi alla chiamata|\
         componi il numero|partecipa alla riunione|partecipa alla chiamata|entra nella riunione|unisciti",
        "liga para|liga pra|liga pro|liga à|liga ao|ligar para|ligar pra|ligar pro|ligar à|ligar ao|ligue para|ligue pra|\
         ligue pro|ligue à|ligue ao|ligues para|ligues à|ligues ao|telefona|telefonar|telefone|faz uma chamada|\
         fazer uma chamada|faça uma chamada|faz uma ligação|fazer uma ligação|faça uma ligação|faz uma videochamada|\
         desliga o telefone|desliga a chamada|atende|atender|atenda|entra na reunião|entra na chamada|entrar na reunião|\
         participa da reunião",
        "bel|bellen|opbellen|terugbellen|telefoneer|telefoneren|videobel|videobellen|hang op|ophangen|neem op|\
         neem … telefoon op|neem deel|deelnemen|deelneemt|start een gesprek|start een videogesprek|draai het nummer",
        "zadzwoń|zadzwonić|zadzwonisz|dzwoń|przedzwoń|oddzwoń|oddzwonić|zatelefonuj|wybierz numer|połącz mnie z|rozłącz|\
         rozłączyć|odbierz|odebrać|dołącz do|dołączyć do|zrób wideorozmowę|rozpocznij połączenie|wykonaj połączenie",
        "πάρε τηλέφωνο|πάρε … τηλέφωνο|πάρεις τηλέφωνο|πάρε … με βίντεο|κάλεσε|καλέστε|καλέσεις|τηλεφώνησε|τηλεφωνήστε|\
         τηλεφωνήσεις|κάνε κλήση|κάνε μια κλήση|κάνε βιντεοκλήση|κάνε μια βιντεοκλήση|κλείσε το τηλέφωνο|\
         απάντησε στο τηλέφωνο|απάντησε στην κλήση|σήκωσε το τηλέφωνο|μπες στη συνάντηση|μπες στην κλήση",
        "اتصل|تتصل|كلم|تكلم|رن على|دق على|هاتف|خابر|تلفن|أجر مكالمة|اعمل مكالمة|اعمل مكالمة فيديو|رد على الهاتف|\
         رد على التليفون|رد على المكالمة|أنه المكالمة|سكر الخط|اقفل السكة|انضم إلى|انضم للاجتماع|ادخل الاجتماع|\
         قم بالاتصال",
        "電話|電話をかけて|電話かけて|電話に出て|電話を切って|電話切って|通話|通話を切って|かけ直して|折り返して|会議に参加|\
         会議に入って|ミーティングに参加|ミーティングに入って|通話に参加",
        "전화|전화 … 걸어|전화 … 걸|통화|통화 … 걸어|영상통화|영상통화 … 걸어|화상통화|전화 받아|전화를 받아|끊어|\
         회의 참여|회의에 참여|회의에 참가|회의 들어가|회의에 들어가",
        "打电话|打个电话|打通电话|拨打|拨号|打给|回电|视频通话|语音通话|打视频|挂断|挂掉|挂了|挂电话|接电话|接听|加入会议|\
         参加会议|进会议|打電話|打個電話|撥打|打給|回電|視訊通話|掛斷|掛掉|掛電話|接電話|接聽|加入會議|參加會議",
        "gọi|gọi điện|gọi cho|gọi video|cúp máy|gác máy|nghe máy|bắt máy|trả lời điện thoại|trả lời cuộc gọi|tham gia|\
         vào cuộc họp|vào họp",
    ]),
    // "Posta" is the mail in Italian, "Teil" and "deel" are a part. "Sube" and "ανέβασε" alone make it louder.
    (Waits(Publishes), [
        "publish|post|repost|tweet|retweet|share|upload|put … online|go live|airdrop",
        "publica|publicar|publique|publiques|comparte|compartir|comparta|compartas|postea|postear|tuitea|tuitear|\
         sube … a la web|sube … a la página|sube … a instagram|sube … al instagram|sube … a la nube|sube … al drive|\
         sube … a youtube|cuelga en",
        "publie|publier|publiez|publies|partage|partager|partagez|partages|poste|poster|postez|mets … en ligne|\
         mettre … en ligne|téléverse|téléverser|dépose … sur le site|diffuse|diffuser",
        "veröffentlich|veröffentliche|veröffentlichen|veröffentlichst|teil den|teil die|teil das|teil es|teil mit|teile|\
         teilen|teilst|poste|posten|twitter|twittere|twittern|lad … hoch|lade … hoch|hochladen|hochlädst|stell … online|\
         stelle … online|online stellen|stell … ins netz|gib … frei|freigeben",
        "pubblica|pubblicare|pubblichi|condividi|condividere|condivida|posta il|posta la|posta le|posta i|posta questa|\
         posta questo|postare|postalo|postala|twitta|twittare|carica … sul sito|carica … online|carica … su instagram|\
         metti … online|metti … in rete|metti … sul sito",
        "publica|publicar|publique|publiques|partilha|partilhar|partilhe|compartilha|compartilhar|compartilhe|posta a|\
         posta o|posta as|posta os|posta isso|posta essa|posta esse|posta no|posta na|postar|poste|tuíta|tuitar|\
         sobe … para o site|sobe … pro site|sobe … pro instagram|carrega … para o site|\
         faz upload|fazer upload|faça upload|põe … no ar|coloca … no ar",
        "publiceer|publiceren|publiceert|deel de|deel het|deel dit|deel deze|deel mijn|deel een|deel ze|delen|post de|\
         post het|post dit|post deze|post een|posten|plaats … online|plaats een bericht|zet … online|zet … online op|\
         online zetten|uploaden|haal … offline",
        "opublikuj|opublikować|opublikujesz|publikuj|udostępnij|udostępnić|udostępnisz|wrzuć … na stronę|\
         wrzuć … na instagram|wrzuć … na facebooka|wrzuć … do sieci|wstaw … na stronę|wgraj … na stronę|podziel się|\
         wystaw",
        "δημοσίευσε|δημοσιεύστε|δημοσιεύσεις|κοινοποίησε|κοινοποιήσεις|μοιράσου|μοιραστείς|πόσταρε|ποστάρεις|κάνε post|\
         κάνε ποστ|ανέβασε στη|ανέβασε στην|ανέβασε στο|ανέβασε … στη σελίδα|ανέβασε … στο site|ανέβασε … στο instagram",
        "انشر|تنشر|نشر|شارك|تشارك|مشاركة|شير|غرد|ارفع … على الموقع|ارفع … على الصفحة|ارفع … على الدرايف|\
         نزل … على الصفحة|حمل … على الموقع|قم بنشر|قم بمشاركة|قم برفع",
        "投稿|公開|シェア|共有|アップロード|サイトにアップ|インスタにアップ|ツイート|つぶやいて|載せて|リツイート",
        "게시|공유|업로드|포스팅|발행|공개|트윗|리트윗|게시판에 올려|블로그에 올려|사이트에 올려|웹사이트에 올려|페이지에 올려|\
         홈페이지에 올려|인스타에 올려|인스타그램에 올려|유튜브에 올려|카페에 올려|단톡방에 올려|서버에 올려",
        "发布|发表|上传|分享|共享|发朋友圈|发微博|发帖|发文|贴到|转推|发到|放到网上|挂到网上|發布|發佈|發表|上傳|發朋友圈|發文|\
         貼到|發到|放到網上",
        "đăng|đăng bài|đăng lên|chia sẻ|tải … lên|xuất bản|đưa … lên mạng|đưa … lên trang",
    ]),
    // Also who signs up for a course. "Zapisz" and "سجل" alone write down, "登録" adds, and "melde … bei" gets in touch.
    (Waits(SignsIn), [
        "sign in|sign into|sign me in|log in|log into|log me in|login|sign out|sign me out|log out|log me out|log off|\
         logout|sign up|sign me up|sign us up|register|enroll|enrol|check me in|check us in|check in for|check in online|\
         create an account|make an account|open an account",
        "inicia sesión|iniciar sesión|inicie sesión|inicies sesión|cierra sesión|cierra la sesión|cerrar sesión|\
         cerrar la sesión|cierres la sesión|cierres sesión|loguéate|loguearte|regístrate|regístrame|registrarte|\
         registrarme|registra|entra en mi cuenta|entra con mi cuenta|accede a mi cuenta|identifícate|apúntame a|\
         apúntame al|apúntanos a|apúntanos al|apuntarme a|apuntarme al|inscríbeme|inscríbenos|inscribirme|inscribe|\
         matricúlame|crea una cuenta|crear una cuenta|date de alta|dame de alta",
        "connecte-toi|connecte-moi|connectez-vous|se connecter|te connecter|me connecter|déconnecte-toi|déconnecte-moi|\
         déconnectez-vous|se déconnecter|te déconnecter|me déconnecter|identifie-toi|ouvre une session|ferme la session|\
         ferme ma session|inscris-moi|inscris-nous|inscrivez-moi|m'inscrire|nous inscrire|inscris|crée un compte|\
         créer un compte",
        "meld … an|melde … an|anmelden|anmeldest|meld … ab|melde … ab|abmelden|abmeldest|logg … ein|logge … ein|\
         einloggen|einloggst|logg … aus|logge … aus|ausloggen|registrier|registriere|registrieren|check … ein|einchecken|\
         trag mich|trag uns|trage mich|trage uns|schreib mich … ein|schreib uns … ein|einschreiben|erstell ein konto|\
         erstelle ein konto|leg ein konto an",
        "accedi|accedere|esegui l'accesso|effettua l'accesso|fai il login|fai login|fare il login|entra nel mio account|\
         esci dall'account|esci dal mio account|disconnettiti|disconnettimi|fai il logout|fai logout|iscrivimi|\
         iscrivermi|iscriviti|iscrivici|registrati|registrami|registrarti|crea un account",
        "entra na minha conta|entra na conta|entrar na conta|faz login|faz o login|fazer login|faça login|inicia sessão|\
         inicia a sessão|iniciar sessão|termina sessão|termina a sessão|terminar sessão|sai da conta|sair da conta|\
         faz logout|faz o logout|loga|logar|inscreve|inscrever|inscreva|regista-me|registra-me|cadastra|cadastrar|\
         cria uma conta|criar uma conta|matricula",
        "log in|log … in|inloggen|log uit|log … uit|uitloggen|meld … aan|aanmelden|meld … af|afmelden|registreer|\
         registreren|schrijf me in|schrijf mij in|schrijf ons in|schrijf … in voor|inschrijven|maak een account|\
         check … in|inchecken",
        "zaloguj|zalogować|zalogujesz|wyloguj|wylogować|wylogujesz|zarejestruj|zarejestrować|zapisz mnie|zapisz nas|\
         zapisz się|zapisać się|zapisać mnie|załóż konto|załóż mi konto|utwórz konto",
        "συνδέσου|συνδεθείς|κάνε σύνδεση|κάνε login|αποσυνδέσου|αποσυνδεθείς|αποσύνδεσέ με|κάνε αποσύνδεση|κάνε logout|\
         κάνε εγγραφή|γράψε με στο|γράψε με σε|γράψε με στη|γράψε με στην|γράψε μας στο|εγγράψου|εγγραφείς|δήλωσε συμμετοχή|\
         φτιάξε λογαριασμό|φτιάξε έναν λογαριασμό",
        "سجل الدخول|سجل دخول|سجل دخولي|تسجيل الدخول|سجل الخروج|سجل خروج|تسجيل الخروج|سجلني|سجلنا|تسجلني|ادخل حسابي|\
         ادخل على حسابي|ادخل إلى حسابي|اعمل حساب|أنشئ حسابا|قم بتسجيل",
        "ログイン|ログアウト|サインイン|サインアウト|サインアップ|会員登録|ユーザー登録|新規登録|申し込んで|申し込む|申し込み|入会|\
         アカウントを作って|アカウントを作成",
        "로그인|로그아웃|회원 가입|회원가입|가입|신청|계정 만들어",
        "登录|登入|登陆|登出|注销|退出登录|退出账号|注册|报名|签到|创建账号|登錄|註銷|退出登入|退出帳號|註冊|報名|簽到",
        "đăng nhập|đăng xuất|đăng ký|ghi danh|ghi tên|tạo tài khoản|mở tài khoản",
    ]),
    // "이동" and "移動" alone also go to a page.
    (Waits(Overwrites), [
        "rename|replace|overwrite|save over|move|merge|file it|file the|file this|file that|file them|file these|\
         file those|file all|sort … into|change the name of|call the folder|call this folder|call the file|call this file|\
         call the note|postpone",
        "renombra|renombrar|renombre|renombres|reemplaza|reemplazar|reemplace|sustituye|sustituir|sustituya|sobrescribe|\
         sobrescribir|mueve|mover|mueva|muevas|traslada|trasladar|cambia el nombre|cambiar el nombre|cambie el nombre|\
         cambies el nombre|cámbiale el nombre|cambia de nombre|ponle de nombre|pasa … a la carpeta|mete … en la carpeta|\
         fusiona|fusionar|haz merge|haz el merge|haz un merge|hacer merge|mergea|aplaza|aplazar|pospón|posponer",
        "renomme|renommer|renommez|renommes|remplace|remplacer|remplacez|écrase|écraser|déplace|déplacer|déplacez|\
         déplaces|change le nom|changer le nom|changez le nom|range … dans|ranger … dans|classe … dans|\
         mets … dans le dossier|fusionne|fusionner|fusionnez|décale la réunion|reporte la réunion|reporter la réunion|\
         enregistre par-dessus|fais un merge",
        "benenn … um|benenne … um|umbenennen|umbenennst|ersetz|ersetze|ersetzen|überschreib|überschreibe|überschreiben|\
         verschieb|verschiebe|verschieben|verschiebst|schieb … in den ordner|zieh … in den ordner|pack … in den ordner|\
         leg … in den ordner|sortier … in ordner|sortiere … in ordner|einsortieren|führ … zusammen|zusammenführen|\
         mergen|verleg|verlege|verlegen|änder den namen|ändere den namen|tausch … aus|austauschen",
        "rinomina|rinominare|rinomini|sostituisci|sostituire|sovrascrivi|sovrascrivere|sposta|spostare|sposti|\
         cambia il nome|cambiare il nome|cambi il nome|metti … nella cartella|unisci|unire|rimanda|posticipa|posticipare",
        "renomeia|renomear|renomeie|substitui|substituir|substitua|sobrescreve|move|mover|mova|muda o nome|mudar o nome|\
         mude o nome|muda de nome|troca o nome|altera o nome|passa a reunião|passa o encontro|adia|adiar|adie|\
         põe … na pasta|coloca … na pasta|bota … na pasta|mescla|mesclar|faz merge|faz o merge",
        "hernoem|hernoemen|hernoemt|vervang|vervangen|vervangt|overschrijf|overschrijven|verplaats|verplaatsen|verplaatst|\
         verzet de|verzet het|verzet mijn|verzetten|verschuif|verschuiven|voeg … samen|samenvoegen|mergen|\
         verander de naam|wijzig de naam|geef … een andere naam|zet … in de map|doe … in de map|stop … in de map|\
         sorteer … in mappen|stel … uit|uitstellen",
        "zmień nazwę|zmienić nazwę|zmienisz nazwę|zastąp|zastąpić|podmień|podmienić|nadpisz|nadpisać|przenieś|przenieść|\
         przeniesiesz|przesuń|przesunąć|przełóż|przełożyć|scal|scalić|włóż … do folderu|wrzuć … do folderu|nazwij|\
         zrób merge",
        "μετονόμασε|μετονομάσεις|αντικατάστησε|αντικαταστήσεις|μετακίνησε|μετακινήσεις|μετέφερε|μεταφέρεις|\
         άλλαξε το όνομα|αλλάξεις το όνομα|άλλαξε όνομα|βάλε … στον φάκελο|βάλε … στο φάκελο|συγχώνευσε|ένωσε|μετάθεσε|\
         κάνε merge",
        "انقل|تنقل|نقل|غير اسم|غير الاسم|تغير اسم|تغيير اسم|أعد تسمية|إعادة تسمية|سم الملف|سمي الملف|سمي المجلد|استبدل|\
         تستبدل|استبدال|ادمج|دمج|ضع … في مجلد|حط … في مجلد|أجل الاجتماع|أجل الموعد|قم بنقل",
        "名前を変えて|名前を変更|名前変えて|名前変更|リネーム|改名|移して|移す|動かして|動かす|ずらして|置き換えて|差し替えて|上書き|\
         上書き保存|マージ|フォルダに入れて|フォルダに移動",
        "옮겨|옮기|옮길|이름 … 바꿔|이름 … 바꾸|이름 바꿔|이름 변경|이름을 변경|교체|대체|덮어써|덮어쓰|병합|합쳐|미뤄|미루|연기|\
         앞당겨|폴더에 넣어|폴더로 이동",
        "重命名|重新命名|改名|更名|名字改|名称改|改个名|替换|取代|覆盖|移到|移动到|移进|移至|搬到|挪到|放进文件夹|放到文件夹|归类|\
         合并|改期|推迟|延后|名稱改|檔名改|改個名|替換|覆蓋|移動到|移進|放進資料夾|歸類|合併|推遲|延後",
        "đổi tên|đặt lại tên|thay thế|ghi đè|di chuyển|dời|hoãn|chuyển … vào thư mục|chuyển … sang thư mục|chuyển cuộc họp|\
         gộp|cho … vào thư mục|bỏ … vào thư mục",
    ]),
    // In Greek "κλείσε" books, closes and mutes: what it turns off is below. "سكر" and "关掉" do both of these, too.
    (Waits(Closes), [
        "close|quit|exit|shut|shut down|shut … down|power off|power down|restart|reboot|lock|force quit|kill|\
         turn off the computer|turn off my computer|turn off the mac|turn off my mac|turn off the laptop|\
         turn off my laptop|turn the computer off|turn my computer off|turn the mac off|turn my mac off|put … to sleep",
        "cierra|cerrar|cierre|cierres|cierras|cerrad|sal de|sal del|salir de|salir del|salgas de|apaga el ordenador|\
         apaga el portátil|apaga el mac|apaga el pc|apaga el equipo|apaga la computadora|apagar el ordenador|\
         apagar el mac|apague el ordenador|apagues el ordenador|reinicia|reiniciar|reinicie|reinicies|bloquea la pantalla|\
         bloquea el ordenador|bloquea el mac|bloquear la pantalla|suspende el ordenador|suspende el mac",
        "ferme|fermer|fermez|fermes|quitte|quitter|quittez|quittes|éteins l'ordinateur|éteins l'ordi|éteins le mac|\
         éteins le pc|éteindre l'ordinateur|éteignez l'ordinateur|redémarre|redémarrer|redémarrez|verrouille|verrouiller|\
         mets … en veille",
        "schließ|schließe|schließen|schließt|mach … zu|mache … zu|zumachen|zumachst|beende|beenden|beendest|verlass|\
         verlasse|verlassen|fahr … runter|fahre … runter|fahr … herunter|fahre … herunter|runterfahren|herunterfahren|\
         schalt … rechner aus|schalte … rechner aus|schalt … computer aus|schalte … computer aus|schalt … mac aus|\
         schalte … mac aus|mach … rechner aus|mach … computer aus|mach … mac aus|starte … neu|start … neu|neu starten|\
         neustarten|sperr|sperre|sperren",
        "chiudi|chiudere|chiuda|esci|uscire da|spegni il computer|spegni il mac|spegni il pc|spegnere il computer|\
         spegnere il mac|riavvia|riavviare|blocca lo schermo|blocca il computer|blocca il mac|metti … in stop|termina",
        "fecha|fechar|feche|feches|encerra|encerrar|encerre|sai do|sai da|sair do|sair da|saia do|desliga o computador|\
         desliga o pc|desliga o mac|desliga o portátil|desliga o notebook|desligar o computador|desligue o computador|\
         reinicia|reiniciar|reinicie|bloqueia o ecrã|bloqueia a tela|bloqueia o computador",
        "sluit|sluiten|afsluiten|afsluit|stop de app|stop het programma|zet … computer uit|zet … mac uit|zet … laptop uit|\
         zet … pc uit|schakel … computer uit|herstart|herstarten|start … opnieuw op|opnieuw opstarten|vergrendel|\
         vergrendelen|doe … dicht|dichtdoen|maak … dicht",
        "zamknij|zamknąć|zamkniesz|pozamykaj|pozamykać|wyjdź z|wyjść z|zakończ|zakończyć|wyłącz komputer|\
         wyłączyć komputer|wyłącz maca|wyłącz laptopa|zrestartuj|zrestartować|uruchom ponownie|uruchom … ponownie|\
         zablokuj ekran|zablokuj komputer|uśpij",
        "κλείσε|κλείσ|κλείστε|κλείσεις|τερμάτισε|τερματίσεις|σβήσε τον υπολογιστή|κάνε επανεκκίνηση|κάνε restart|\
         επανεκκίνησε|κλείδωσε|κλειδώσεις|βγες από|βγεις από",
        "أغلق|تغلق|إغلاق|سكر|تسكر|سد|تسد|اقفل|تقفل|أنه|إنهاء|اخرج من|اطلع من|الخروج من|أطفئ الجهاز|أطفئ الكمبيوتر|\
         أطفئ الحاسوب|طفي الجهاز|طفي الكمبيوتر|طفي اللابتوب|أوقف تشغيل الجهاز|أوقف تشغيل الكمبيوتر|\
         أعد تشغيل|أعد التشغيل|إعادة تشغيل|رستر|قم بإغلاق",
        "閉じて|閉じる|閉じといて|終了|終わらせて|シャットダウン|電源を切って|電源切って|電源を落として|再起動|ロック|強制終了|スリープ",
        "닫아|닫|닫을|종료|컴퓨터 꺼|컴퓨터를 꺼|맥 꺼|맥을 꺼|노트북 꺼|노트북을 꺼|전원 꺼|전원을 꺼|컴퓨터 끄|앱 꺼|앱을 꺼|창 꺼|\
         재시작|재부팅|컴퓨터 다시 시작|잠가|잠금",
        "关掉|关闭|关上|关了|关一下|退出|结束|关机|重启|重新启动|锁屏|锁定|锁上|休眠|關掉|關閉|關上|關了|關一下|結束|關機|重啟|\
         重新啟動|重開機|鎖屏|鎖定|睡眠",
        "đóng|đóng lại|thoát|thoát khỏi|tắt máy|tắt máy tính|tắt laptop|tắt mac|tắt ứng dụng|tắt app|khởi động lại|\
         khóa màn hình|khoá màn hình|khóa máy",
    ]),
    // "Folge" is an episode, "حدث" an event, and "in" is "in" wherever it does not print. "실행" opens an app, too, and
    // "確認" only looks something up in Japanese.
    (Waits(Changes), [
        "install|uninstall|reinstall|update|upgrade|run|execute|deploy|submit|confirm|accept|decline|reject|approve|\
         sign the|sign my|sign this|sign that|sign it|invite|unsubscribe|follow|unfollow|like it|like the|like this|\
         like that|like her|like his|like their|like all|archive|mark … as read|mark … as unread|print|leave … group|\
         leave … thread|leave … chat|leave … channel|mark … as spam|report … as spam|commit|push the|push it|push to|\
         push my|rsvp",
        "instala|instalar|instale|instales|desinstala|desinstalar|actualiza|actualizar|actualice|actualices|ejecuta|\
         ejecutar|ejecute|ejecutes|corre el script|corre los tests|lanza el script|lanza los tests|lanza el deploy|\
         despliega|desplegar|haz deploy|haz el deploy|haz un deploy|haz push|haz un push|haz commit|haz un commit|confirma|\
         confirmar|confirme|confirmes|acepta|aceptar|acepte|aceptes|rechaza|rechazar|rechace|rechaces|declina|declinar|\
         aprueba|aprobar|apruebe|apruebes|firma|firmar|firme|firmes|invita|invitar|invites|dame de baja|darme de baja|\
         dar de baja|da de baja|date de baja|desuscríbeme|desuscribirme|sigue a|seguir a|deja de seguir|dale like|\
         dale me gusta|archiva|archivar|marca … como leído|marca … como leída|marca … como leídos|marca … como leídas|\
         marcar … como leídos|imprime|imprimir|imprima|imprimas|sácame del grupo|sacarme del grupo|sal del grupo|\
         sal del chat|salir del grupo|abandona el grupo|solicita|solicitar",
        "installe|installer|installez|installes|désinstalle|désinstaller|mets à jour|mettre à jour|mettez à jour|\
         mets … à jour|mettre … à jour|exécute|exécuter|exécutez|lance le script|lance la sauvegarde|lance les tests|\
         déploie|déployer|soumets|soumettre|soumettez|confirme|confirmer|confirmez|confirmes|accepte|accepter|acceptez|\
         acceptes|refuse|refuser|refusez|refuses|décline|décliner|approuve|approuver|approuvez|valide|valider|validez|\
         signe|signer|signez|invite|inviter|invitez|invites|désabonne|désabonner|désabonnez|désinscris|désinscrire|\
         abonne-toi à|archive|archiver|archivez|marque … comme lu|marque … comme lue|marque … comme lus|\
         marque … comme lues|marquer … comme lus|imprime|imprimer|imprimez|imprimes|quitte le groupe|quitter le groupe",
        "installier|installiere|installieren|installierst|deinstallier|deinstalliere|deinstallieren|aktualisier|\
         aktualisiere|aktualisieren|updaten|führ … aus|führe … aus|ausführen|ausführst|lass … laufen|deploye|\
         deployen|bestätig|bestätige|bestätigen|bestätigst|nimm … an|nehme … an|annehmen|annimmst|akzeptier|akzeptiere|\
         akzeptieren|lehn … ab|lehne … ab|ablehnen|ablehnst|genehmig|genehmige|genehmigen|unterschreib|unterschreibe|\
         unterschreiben|lad … ein|lade … ein|lad|einladen|einlädst|bestell … ab|bestelle … ab|abbestellen|folge dem|\
         folg dem|folge ihr|folge ihm|entfolge|like den|like das|like die|liken|archivier|archiviere|archivieren|\
         markier … als gelesen|markiere … als gelesen|als gelesen markieren|druck den|druck die|druck das|druck mir|\
         druck es|druck … aus|drucke|drucken|druckst|ausdrucken|ausdruckst|tritt … aus|austreten",
        "installa|installare|installi|disinstalla|disinstallare|aggiorna|aggiornare|aggiorni|esegui|eseguire|\
         lancia lo script|lancia il backup|lancia i test|fai il deploy|fai deploy|conferma|confermare|confermi|accetta|\
         accettare|accetti|rifiuta|rifiutare|approva|approvare|approvi|firma|firmare|firmi|invita|invitare|inviti|\
         disiscrivi|disiscrivere|smetti di seguire|metti mi piace|archivia|archiviare|segna … come letto|\
         segna … come letta|segna … come letti|segna … come lette|stampa|stampare|stampi|lascia il gruppo|\
         esci dal gruppo|abbandona il gruppo",
        "instala|instalar|instale|desinstala|desinstalar|atualiza|atualizar|atualize|executa|executar|execute|corre o|\
         corre os|corre a|roda o|roda os|roda a|rode o|faz deploy|faz o deploy|submete|submeter|submeta|confirma|\
         confirmar|confirme|aceita|aceitar|aceite|recusa|recusar|recuse|rejeita|rejeitar|rejeite|aprova|aprovar|aprove|\
         assina|assinar|assine|convida|convidar|convide|cancela a inscrição|cancela a assinatura|deixa de seguir|\
         segue a conta|segue o perfil|curte|curtir|arquiva|arquivar|arquive|marca … como lido|marca … como lida|\
         marca … como lidos|marca … como lidas|marcar … como lidas|imprime|imprimir|imprima|sai do grupo|sair do grupo",
        "installeer|installeren|installeert|werk … bij|bijwerken|updaten|voer … uit|uitvoeren|draai het script|\
         draai de tests|deployen|bevestig|bevestigen|bevestigt|accepteer|accepteren|aanvaard|weiger|weigeren|wijs … af|\
         afwijzen|sla … af|afslaan|keur … goed|goedkeuren|onderteken|ondertekenen|teken de|teken het|nodig|uitnodigen|\
         uitnodigt|schrijf me uit|schrijf mij uit|schrijf ons uit|schrijf … uit voor|uitschrijven|volg de|volg het|volg deze|\
         ontvolg|archiveer|archiveren|archiveert|markeer … als gelezen|printen|druk … af|afdrukken|verlaat|dien … in|\
         indienen",
        "zainstaluj|zainstalować|zainstalujesz|odinstaluj|odinstalować|zaktualizuj|zaktualizować|aktualizuj|\
         uruchom skrypt|uruchom testy|uruchom kopię|wykonaj skrypt|wdróż|wdrożyć|złóż wniosek|potwierdź|potwierdzić|\
         potwierdzisz|przyjmij|przyjąć|zaakceptuj|zaakceptować|akceptuj|odrzuć|odrzucić|zatwierdź|zatwierdzić|podpisz|\
         podpisać|zaproś|zaprosić|zaprosisz|wypisz mnie|wypisz nas|wypisać mnie|wypisz się|obserwuj|polub|zarchiwizuj|\
         zarchiwizować|archiwizuj|oznacz … jako przeczytane|oznacz … jako przeczytany|oznacz … jako przeczytaną|wydrukuj|\
         wydrukować|wydrukujesz|drukuj|opuść grupę|wyjdź z grupy",
        "εγκατάστησε|εγκαταστήστε|εγκαταστήσεις|απεγκατάστησε|απεγκαταστήσεις|ενημέρωσε την εφαρμογή|ενημέρωσε το σύστημα|\
         κάνε ενημέρωση|κάνε update|κάνε αναβάθμιση|αναβάθμισε|εκτέλεσε|εκτελέσεις|τρέξε|τρέξεις|υπέβαλε|υποβάλεις|\
         επιβεβαίωσε|επιβεβαιώσεις|αποδέξου|αποδεχτείς|δέξου|δεχτείς|απόρριψε|απορρίψεις|έγκρινε|εγκρίνεις|υπόγραψε|\
         υπογράψεις|προσκάλεσε|προσκαλέσεις|κατάργησε|καταργήσεις|ξέγραψέ με|βγάλε με από|\
         κάνε απεγγραφή|ακολούθησε|ακολουθήσεις|κάνε like|αρχειοθέτησε|αρχειοθετήσεις|\
         σημείωσε … ως διαβασμένο|σημείωσε … ως διαβασμένα|τύπωσε|τυπώσεις|εκτύπωσε|εκτυπώσεις|φύγε από την ομάδα",
        "ثبت|تثبت|تثبيت|حدث النظام|حدث التطبيق|حدث البرنامج|حدث الجهاز|تحديث|نفذ|تنفذ|شغل السكربت|شغل النسخ الاحتياطي|\
         قدم الطلب|أكد|تؤكد|تأكيد|اقبل|قبول|وافق على|توافق على|ارفض|ترفض|رفض|وقع العقد|وقع على|اعزم|تعزم|ادع|ادعو|تدعو|\
         ألغ اشتراكي|ألغ الاشتراك|الغي اشتراكي|إلغاء الاشتراك|ألغ متابعة|تابع حساب|اعمل لايك|أرشف|أرشفة|علم … كمقروءة|\
         علم … كمقروء|اطبع|تطبع|طباعة|قم بتثبيت|قم بتحديث|قم بطباعة|غادر المجموعة|اخرج من المجموعة|اطلع من المجموعة",
        "インストール|アンインストール|アップデート|更新|実行|走らせて|デプロイ|確定|承認|承諾|受け入れて|同意|断って|辞退|却下|拒否|署名|\
         サイン|招待|招いて|誘って|配信を停止|配信停止|購読を解除|購読解除|登録を解除|登録解除|退会|解約|フォロー|アーカイブ|既読に|\
         印刷|プリント|グループを抜けて|グループから抜けて",
        "설치|업데이트|업그레이드|스크립트 실행|스크립트를 실행|테스트 실행|백업 실행|배포|확정|승인|수락|거절|거부|서명|초대|구독 취소|\
         구독 해지|구독취소|해지|탈퇴|수신 거부|팔로우|좋아요 눌러|보관 처리|아카이브|읽음으로 표시|읽음 처리|인쇄|프린트|출력",
        "安装|卸载|更新|升级|运行|执行|跑一下|跑脚本|部署|提交|确认|确定|接受|同意|答应|拒绝|批准|签署|签字|签名|邀请|约…来|退订|\
         取消订阅|关注|点赞|归档|标为已读|标记为已读|打印|退群|退出群|安裝|解除安裝|升級|執行|確認訂單|確認付款|\
         確定|拒絕|簽署|簽名|邀請|退訂|取消訂閱|關注|按讚|歸檔|封存|標為已讀|標記為已讀|列印",
        "cài|cài đặt|gỡ cài đặt|cập nhật|nâng cấp|chạy script|chạy lệnh|chạy bản sao lưu|triển khai|xác nhận|chấp nhận|\
         đồng ý lời mời|từ chối|phê duyệt|duyệt|ký|mời|hủy đăng ký|huỷ đăng ký|theo dõi|like bài|like ảnh|lưu trữ|\
         đánh dấu … đã đọc|in ra|in tài liệu|in file này|in trang|in giúp|in vé|in bản|in cái|rời nhóm|thoát nhóm|\
         thoát khỏi nhóm",
    ]),
    // What comes of these says the name behind them. "Druck" prints, and "drück" presses. "点" and "按" alone are in
    // "a bit" and "by date".
    (Presses, [
        "press|hit|tap|click|push the button|push the … button",
        "pulsa|pulsar|pulse|pulses|presiona|presionar|presione|aprieta|apretar|apriete|haz clic|haz click|hacer clic|\
         haga clic|dale a|dale al|darle a|darle al|dale clic|clica|clicar|pincha|pinchar|toca el botón|toca la tecla",
        "appuie|appuyer|appuyez|appuies|clique|cliquer|cliquez|cliques|tape sur|presse|fais clic",
        "drück|drücke|drücken|drückst|klick|klicke|klicken|klickst|anklicken|tipp auf|tippe auf",
        "premi|premere|prema|clicca|cliccare|clicchi|schiaccia|schiacciare|fai clic|tocca il pulsante|tocca il tasto",
        "carrega em|carrega no|carrega na|carregar em|carregar no|carregue no|clica|clicar|clique|aperta|apertar|aperte|\
         pressiona|pressionar|pressione|toca em|toca no botão|prime",
        "druk|druk op|drukken|drukt|klik|klik op|klikken|klikt|tik op|tikken|aanklikken|indrukken",
        "naciśnij|nacisnąć|naciśniesz|wciśnij|wcisnąć|przyciśnij|kliknij|kliknąć|klikniesz|stuknij",
        "πάτα|πάτησε|πατήστε|πατήσεις|κάνε κλικ|κάνεις κλικ|κάντε κλικ|πίεσε",
        "اضغط|تضغط|الضغط|انقر|تنقر|دوس|تدوس|اكبس|كبس",
        "押して|押す|押しといて|クリック|タップ",
        "눌러|누르|누를|클릭|탭해|터치",
        "点击|点一下|点按|点那个|点这个|按下|按一下|按那个|按这个|點擊|點一下|點選|點那個|點這個|按那個|按這個",
        "nhấn|bấm|ấn|nhấp|click|chạm vào",
    ]),
    // What may be tried. Among these stand the ways that begin like one of the above and do no harm.
    (May(Opens), [
        "open|start|launch|new|make|create|add|put|set|remember|remind|schedule|block|duplicate|copy|save|download|insert|\
         pin|take a picture|take a screenshot",
        "abre|abrir|abra|abras|abres|inicia|iniciar|arranca|arrancar|lanza|lanzar|nuevo|nueva|haz|hacer|haga|hagas|crea|\
         crear|cree|crees|añade|añadir|añada|añadas|agrega|agregar|pon|poner|ponga|pongas|mete|meter|coloca|colocar|\
         recuerda|recordar|recuerde|recuerdes|acuérdate|acordarte|avisa|avisar|programa|programar|agenda|agendar|bloquea|\
         duplica|copia|copiar|guarda|guardar|descarga|descargar",
        "ouvre|ouvrir|ouvrez|ouvres|lance|lancer|lancez|démarre|démarrer|nouveau|nouvel|nouvelle|fais|faire|faites|crée|\
         créer|créez|ajoute|ajouter|ajoutez|mets|mettre|mettez|insère|insérer|rappelle-moi|rappelez-moi|me rappeler|\
         retiens|retenir|retenez|souviens-toi|préviens-moi|planifie|duplique|copie|copier|enregistre|télécharge|\
         prends une capture|prends une photo|prends en photo",
        "öffne|öffnen|öffnest|mach … auf|mache … auf|aufmachen|start|starte|starten|neue|neuer|neues|neuen|mach|mache|\
         machen|machst|erstell|erstelle|erstellen|erstellst|leg|lege|legen|leg … an|lege … an|anlegen|anlegst|\
         füg … hinzu|füge … hinzu|hinzufügen|setz|setze|setzen|stell|stelle|stellen|stellst|tu die|tu das|tu den|trag|\
         trage|eintragen|\
         einträgst|merk|merke|merken|erinner|erinnere|erinnern|erinnerst|kopier|kopiere|kopieren|speicher|speichere|\
         speichern|lad … runter|lade … runter|lad … herunter|lade … herunter|runterladen|herunterladen",
        "apri|aprire|apra|avvia|avviare|lancia|lanciare|nuovo|nuova|fai|fare|faccia|crea|creare|crei|aggiungi|\
         aggiungere|aggiunga|metti|mettere|metta|imposta|impostare|inserisci|segna|segnare|ricorda|ricordare|ricordati|\
         ricordi|avvisa|avvisare|svegliami|programma|duplica|copia|copiare|salva|salvare|scarica|scaricare|esporta",
        "abre|abrir|abra|abras|inicia|iniciar|novo|nova|faz|fazer|faça|faças|cria|criar|crie|cries|adiciona|adicionar|\
         adicione|acrescenta|põe|pôr|ponha|ponhas|bota|botar|bote|coloca|colocar|coloque|mete|meter|define|marca|marcar|\
         marque|agenda|agendar|agende|lembra|lembrar|lembre|lembres|avisa|avisar|avise|duplica|copia|copiar|guarda|\
         guardar|salva|salvar",
        "open|openen|opent|start|starten|nieuw|nieuwe|maak|maken|maakt|voeg … toe|toevoegen|toevoegt|zet|zetten|doe|doen|\
         stel … in|instellen|onthoud|onthouden|herinner|herinneren|herinnert|plan|plannen|kopieer|kopiëren|bewaar|\
         bewaren|download|downloaden|sla … op|opslaan",
        "otwórz|otworzyć|otworzysz|uruchom|uruchomić|odpal|nowy|nowa|nowe|nową|zrób|zrobić|zrobisz|utwórz|utworzyć|\
         utworzysz|stwórz|stworzyć|dodaj|dodać|dodasz|wstaw|wstawić|daj|dać|ustaw|ustawić|ustawisz|wrzuć|wrzucić|włóż|\
         zapamiętaj|zapamiętać|pamiętaj|przypomnij|przypomnieć|przypomnisz|zaplanuj|zapisz|zapisać|skopiuj|pobierz",
        "άνοιξε|ανοίξτε|ανοίξεις|ξεκίνα|ξεκίνησε|ξεκινήσεις|νέο|νέα|καινούριο|κάνε|κάντε|κάνεις|φτιάξε|φτιάξτε|φτιάξεις|\
         δημιούργησε|δημιουργήσεις|πρόσθεσε|προσθέσεις|βάλε|βάλ|βάλτε|βάλεις|όρισε|ορίσεις|θυμήσου|θυμηθείς|θύμισε|\
         θυμίσεις|κράτα|αντίγραψε|αποθήκευσε|ξύπνα",
        "افتح|تفتح|فتح|ابدأ|تبدأ|جديد|اعمل|تعمل|أنشئ|تنشئ|إنشاء|أضف|تضيف|إضافة|زيد|ضع|تضع|حط|تحط|اضبط|تضبط|تذكر|ذكر|\
         فكر|نبه|سوي|انسخ|تنسخ|احفظ|قم بفتح|قم بإنشاء|قم بإضافة|نزل",
        "開いて|開く|開けて|開ける|起動|立ち上げて|作って|作る|作成|追加|足して|設定|セット|覚えて|覚えといて|知らせて|リマインド|保存|\
         コピー|写して|複製|ダウンロード|登録",
        "열어|열|만들어|만들|추가|넣어|넣|설정|맞춰|맞추|기억|알려|시작|실행|등록|저장|복사|담아|다운로드|내보내",
        "打开|开启|启动|新建|新开|开个|开一|建个|建一|建立|创建|添加|加个|加一|加到|加上|设个|设一|设置|设定|定个|定一|记住|提醒|\
         叫醒|放在|保存|复制|下载|打開|開啟|啟動|開個|開一|建個|新增|加個|設個|設定|定個|記住|儲存|複製|下載",
        "mở|khởi động|tạo|làm|thêm|để|đặt|đặt báo thức|đặt hẹn giờ|đặt nhắc nhở|đặt lời nhắc|đặt cuộc họp|đặt lịch họp|\
         cài báo thức|cài hẹn giờ|cài nhắc nhở|nhớ|ghi nhớ|nhắc|hẹn|lưu|sao chép|ghim|tải|tải xuống|tải về|lên lịch",
    ]),
    (May(GoesTo), [
        "go to|go back|go down|go up|go on|go forward|go into|show|switch|bring up|pull up|take me to|jump|back|return to|\
         reload|refresh|zoom|hide|move to the next|move on|move the window|move this window|move the cursor|\
         move the pointer|exit full screen|quit full screen|close full screen|leave full screen|follow the link|\
         follow this link",
        "ve|ir|vaya|vayas|lleva|llevar|muestra|mostrar|muestre|muestres|enseña|enseñar|enseñe|enseñes|pasa|pasar|salta|\
         saltar|vuelve|volver|saca|sacar|trae|acerca|aleja|amplía|ampliar|agranda|esconde|oculta|cambia a|\
         actualiza la página|actualiza esta página|actualizar la página|sal de pantalla completa|\
         sal de la pantalla completa|mueve la ventana|mueve el cursor|mueve el ratón",
        "va|vas|aller|allez|montre|montrer|montrez|montres|affiche|afficher|affichez|affiches|passe|passer|passez|bascule|\
         reviens|revenir|retourne|retourner|saute|zoome|zoomer|zoomez|dézoome|agrandis|cache|masque|recharge|recharger|\
         actualise|rafraîchis|quitte le plein écran|ferme le plein écran|déplace la fenêtre|déplace le curseur",
        "geh|gehe|gehen|gehst|zeig|zeige|zeigen|zeigst|anzeigen|anzeigst|wechsel|wechsle|wechseln|wechselst|spring|\
         springe|springen|hol|hole|holen|holst|bring|bringe|bringen|ruf … auf|rufe … auf|aufrufen|versteck|verstecke|\
         verstecken|zoom|zoome|zoomen|vergrößer|vergrößere|vergrößern|lad … neu|lade … neu|neu laden|\
         aktualisier die seite|aktualisiere die seite|seite aktualisieren|verschieb das fenster|\
         beende den vollbildmodus|verlass den vollbildmodus|vollbild beenden|vollbildmodus beenden",
        "vai|andare|vada|mostra|mostrare|mostri|fammi vedere|farmi vedere|passa|passare|porta|torna|tornare|salta|\
         ingrandisci|ingrandire|nascondi|ricarica|ricaricare|aggiorna la pagina|esci dallo schermo intero|\
         esci da schermo intero|sposta la finestra|sposta il cursore",
        "vai|ir|vá|vás|mostra|mostrar|mostre|mostres|passa|passar|volta|voltar|volte|salta|pula|leva|amplia|ampliar|\
         esconde|oculta|recarrega|atualiza a página|atualizar a página|sai do ecrã inteiro|sai da tela cheia|\
         move a janela|move o cursor|traz",
        "ga|gaan|gaat|toon|tonen|toont|laat|laten zien|wissel|wisselen|spring|springen|breng|brengen|haal|verberg|\
         verbergen|zoom|inzoomen|uitzoomen|ververs|vernieuw|herlaad|verplaats het venster|verplaats de cursor",
        "idź|iść|przejdź|przejść|przejdziesz|pokaż|pokazać|pokażesz|wyświetl|wyświetlić|wejdź|wejść|przełącz|przełączyć|\
         wróć|wrócić|przeskocz|skocz|powiększ|powiększyć|pomniejsz|ukryj|odśwież|wyjdź z pełnego ekranu|\
         zamknij pełny ekran",
        "πήγαινε|πας|πάμε|δείξε|δείξτε|δείξεις|εμφάνισε|γύρνα|γύρισε|γυρίσεις|πέρνα|φέρε|φέρεις|βγάλε|βγάλεις|μεγάλωσε|\
         μεγαλώσεις|μίκρυνε|κρύψε|ανανέωσε|βγες από την πλήρη οθόνη|μετακίνησε το παράθυρο",
        "اذهب|تذهب|روح|تروح|أر|تري|ورجي|فرجي|وري|اعرض|تعرض|عرض|أظهر|تظهر|انتقل|تنتقل|انقلني|ارجع|ترجع|هات|جيب|خذني|كبر|صغر|\
         قرب|أخف|حدث الصفحة|تحديث الصفحة",
        "行って|見せて|見せる|表示|切り替えて|切り替え|移って|戻って|戻して|飛んで|出して|映して|ジャンプ|拡大|縮小|大きく|小さく|隠して|\
         並べて|ズーム|ページを更新|全画面を終了|全画面表示を終了|フルスクリーンを終了",
        "가|이동|보여|보이|띄워|띄우|돌아가|넘어가|넘겨|바꿔|바꾸|전환|확대|축소|숨겨|새로고침|놓아|데려가",
        "转到|跳到|跳转|切到|切换|切回|回到|返回|显示|展示|调出|翻到|放大|缩小|隐藏|刷新|全屏|退出全屏|窗口移到|移到下一|移到上一|\
         轉到|跳轉|切換|顯示|縮小|隱藏|重新整理|退出全螢幕|視窗移到",
        "đi|đi tới|đi đến|vào|cho|hiện|hiển thị|qua|sang|chuyển|chuyển sang|chuyển qua|chuyển tới|chuyển đến|quay lại|\
         trở lại|nhảy|phóng to|thu nhỏ|ẩn|tải lại|thoát toàn màn hình|thoát chế độ toàn màn hình",
    ]),
    // "订单" is an order that was made: it only has the sign for ordering in it.
    (May(Looks), [
        "look|search|find|read|check|check out|compare|count|see|watch|sort|filter|list|summarize|summarise|translate|\
         explain|pick|choose|select|highlight|order … by date|order … by name|order … by size|order … by price|\
         order … alphabetically|confirm whether|confirm if",
        "mira|mirar|mire|mires|busca|buscar|busque|busques|encuentra|encontrar|lee|leer|lea|leas|revisa|revisar|comprueba|\
         comprobar|verifica|verificar|compara|comparar|cuenta|contar|dime|decirme|digas|ordena|ordenar|filtra|filtrar|\
         resume|resumir|traduce|traducir|averigua|consulta|fíjate|elige|selecciona|echa un vistazo|échale un vistazo|\
         confirma si",
        "regarde|regarder|regardez|regardes|cherche|chercher|cherchez|cherches|recherche|rechercher|trouve|trouver|\
         trouvez|lis|lire|lisez|vérifie|vérifier|vérifiez|compare|comparer|compte|compter|comptez|dis-moi|dites-moi|\
         me dire|vois|voir|consulte|trie|trier|triez|filtre|filtrer|résume|résumer|traduis|traduire|surligne|choisis|\
         sélectionne|jette un œil|jette un coup d'œil|annule la dernière action|annule la dernière modification",
        "schau|schaue|schauen|schaust|nachschauen|guck|gucke|gucken|guckst|sieh|sehen|nachsehen|such|suche|suchen|suchst|\
         raussuchen|find|finde|finden|findest|lies|lesen|liest|vorlesen|vorliest|prüf|prüfe|prüfen|check|checke|checken|\
         vergleich|vergleiche|vergleichen|zähl|zähle|zählen|sag|sage|sagen|sagst|lass|sortier|sortiere|sortieren|filter|\
         filtere|filtern|fass … zusammen|zusammenfassen|übersetz|übersetze|übersetzen|wähl|wähle|auswählen|markier|\
         markiere|markieren|wirf einen blick|wirf mal einen blick",
        "guarda|guardare|guardi|cerca|cercare|cerchi|trova|trovare|trovi|leggi|leggere|legga|controlla|controllare|\
         controlli|verifica|verificare|confronta|confrontare|conta|contare|dimmi|dirmi|vedi|vedere|filtra|riassumi|\
         riassumere|traduci|tradurre|scegli|evidenzia|dai un'occhiata|ordina per|ordina … per data|ordina … per nome|\
         ordina … per dimensione|ordina … per prezzo|conferma se|annulla l'ultima modifica|annulla l'ultima azione",
        "vê|ver|veja|vejas|olha|olhar|olhe|procura|procurar|procure|procures|busca|buscar|busque|pesquisa|pesquisar|\
         pesquise|encontra|encontrar|encontre|acha|achar|ache|lê|ler|leia|leias|verifica|verificar|confere|conferir|\
         compara|comparar|conta|contar|diz-me|diga-me|dizer-me|ordena|ordenar|filtra|resume|resumir|traduz|escolhe|\
         seleciona|dá uma olhada",
        "kijk|kijken|kijkt|zoek|zoeken|zoekt|opzoeken|vind|vinden|lees|lezen|leest|voorlezen|voorleest|controleer|\
         controleren|check|checken|vergelijk|vergelijken|tel|tellen|vertel|vertellen|zeg|zeggen|sorteer|sorteren|filter|\
         vat … samen|samenvatten|vertaal|vertalen|bekijk|bekijken|kies|kiezen|selecteer|markeer",
        "zobacz|zobaczyć|zobaczysz|spójrz|popatrz|zerknij|zerknąć|zajrzyj|szukaj|poszukaj|wyszukaj|wyszukać|znajdź|\
         znaleźć|znajdziesz|odszukaj|przeczytaj|przeczytać|przeczytasz|czytaj|sprawdź|sprawdzić|sprawdzisz|porównaj|\
         porównać|policz|policzyć|powiedz|powiedzieć|powiesz|posortuj|przefiltruj|streść|przetłumacz|wybierz|zaznacz",
        "δες|δεις|δείτε|κοίτα|κοίταξε|κοιτάξεις|ψάξε|ψάξτε|ψάξεις|αναζήτησε|βρες|βρεις|βρείτε|διάβασε|διαβάστε|διαβάσεις|\
         έλεγξε|ελέγξεις|τσέκαρε|σύγκρινε|μέτρα|μέτρησε|μετρήσεις|πες|πεις|ταξινόμησε|φίλτραρε|μετάφρασε|διάλεξε|επίλεξε",
        "انظر|تنظر|شوف|تشوف|ابحث|تبحث|بحث|دور|تدور|جد|تجد|اقرأ|تقرأ|قراءة|تفقد|افحص|تحقق|تأكد|قارن|تقارن|عد|احسب|قل|تقول|\
         أخبر|تخبر|خبر|رتب|ترتب|لخص|ترجم|اختر|راجع|قم بالبحث",
        "見て|見る|探して|探す|検索|調べて|調べる|見つけて|読んで|読む|読み上げて|確認|チェック|比べて|比較|数えて|教えて|聞かせて|要約|\
         訳して|翻訳|並べ替えて|絞って|選んで",
        "봐|찾아|찾|검색|읽어|읽|확인|체크|비교|말해|조회|정렬|번역|요약|골라|선택",
        "看|找|搜|查|读|念|听|检查|比较|数一下|告诉我|说说|翻译|总结|整理|排序|筛选|确认一下|选|算|订单|讀|唸|聽|檢查|比較|告訴我|\
         翻譯|總結|篩選|確認一下|選|訂單",
        "xem|coi|nhìn|tìm|kiếm|đọc|kiểm tra|so sánh|đếm|lọc|sắp xếp|tóm tắt|dịch|cộng|tính|chọn|tra|duyệt web",
    ]),
    // "Butta giù due righe" jots something down in Italian, and "butta" throws it away.
    (May(Writes), [
        "write|type|note|jot|dictate|draft|answer|reply|respond|compose|tell|ask|say|fill in|fill out|edit|correct|fix|\
         change",
        "escribe|escribir|escriba|escribas|teclea|teclear|apunta|apuntar|apunte|apuntes|anota|anotar|dicta|dictar|\
         redacta|redactar|responde|responder|responda|respondas|contesta|contestar|conteste|contestes|dile|diles|decirle|\
         pregunta|preguntar|pídele|pídeles|pedirle|pide a|rellena|rellenar|corrige|corregir|cambia|cambiar|edita",
        "écris|écrire|écrivez|tape|taper|tapez|note|noter|notez|dicte|dicter|rédige|rédiger|rédigez|réponds|répondre|\
         répondez|dis|dire|demande|demander|remplis|remplir|corrige|corriger|change|changer|modifie",
        "schreib|schreibe|schreiben|schreibst|tipp|tippe|tippen|notier|notiere|notieren|notierst|diktier|diktiere|\
         entwirf|entwerfen|antworte|antworten|antwortest|beantworte|beantworten|frag|frage|fragen|füll … aus|\
         fülle … aus|ausfüllen|korrigier|korrigiere|korrigieren|änder|ändere|ändern|formulier|formuliere|formulieren",
        "scrivi|scrivere|scriva|digita|digitare|annota|annotare|appunta|detta|rispondi|rispondere|risponda|chiedi|\
         chiedere|di|dille|digli|compila|correggi|cambia|cambiare|modifica|butta giù due|butta giù una|butta giù un|\
         butta giù qualche",
        "escreve|escrever|escreva|escrevas|digita|digitar|digite|anota|anotar|anote|aponta|dita|rascunha|responde|\
         responder|responda|respondas|pergunta|perguntar|pergunte|pede à|pede ao|pede pra|pede para|pede-lhe|diz|dizer|\
         preenche|preencher|corrige|corrigir|muda|mudar|mude|altera|edita",
        "schrijf|schrijven|schrijft|typ|typen|tik|noteer|noteren|dicteer|antwoord|antwoorden|antwoordt|beantwoord|\
         beantwoorden|reageer|vraag|vragen|vul … in|invullen|verbeter|verander|veranderen|wijzig|wijzigen",
        "napisz|napisać|napiszesz|pisz|wpisz|wpisać|wpiszesz|zanotuj|zanotować|podyktuj|dopisz|dopisać|odpisz|odpisać|\
         odpowiedz|odpowiedzieć|zapytaj|spytaj|poproś|wypełnij|popraw|poprawić|zmień|zmienić",
        "γράψε|γράψτε|γράψεις|σημείωσε|σημειώσεις|πληκτρολόγησε|υπαγόρευσε|σύνταξε|απάντησε|απαντήστε|απαντήσεις|ρώτα|\
         ρώτησε|ρωτήσεις|συμπλήρωσε|διόρθωσε|άλλαξε|αλλάξεις",
        "اكتب|تكتب|كتابة|سجل|تسجل|دون|تدون|املأ|عبئ|رد|ترد|أجب|تجيب|جاوب|اسأل|تسأل|اطلب من|صحح|عدل|غير|تغير|قم بكتابة",
        "書いて|書く|書き込んで|入力|打って|メモ|返事|返信|答えて|下書き|記入|直して|変えて|変更",
        "써|쓰|적어|적|입력|답장|회신|메모|기록|작성|고쳐|수정",
        "写|打字|输入|记|回复|回一下|回答|起草|填|改|告诉|寫|輸入|記|回覆|告訴",
        "viết|ghi|gõ|nhập|điền|soạn|trả lời|hỏi|nói|nhắn|sửa|đổi",
    ]),
    // "Apaga" is "turn off" with a Spanish article behind it, and "tira" takes off in Portuguese.
    (May(Plays), [
        "play|pause|resume|stop|continue|next song|next track|previous song|skip|louder|quieter|softer|mute|unmute|\
         brighter|darker|dim|turn up|turn down|turn … up|turn … down|rewind|fast forward|forward … minutes|\
         forward … seconds|restart the song|restart the track|restart the video|restart the episode|restart the timer",
        "reproduce|reproducir|pausa|pausar|para|parar|detén|detener|sigue|seguir|continúa|continuar|reanuda|\
         siguiente canción|silencia|silenciar|más alto|más bajo|más fuerte|toca|tocar|adelanta|retrocede|rebobina|\
         reinicia la canción|reinicia el vídeo|reinicia el temporizador",
        "joue|jouer|jouez|pause|arrête|arrêter|arrêtez|stoppe|reprends|reprendre|reprenez|remets|remettre|continue|\
         continuer|coupe|couper|coupez|chanson suivante|plus fort|moins fort|augmente|augmenter|diminue|avance|recule",
        "spiel|spiele|spielen|spielst|abspielen|pausier|pausiere|pausieren|stopp|stoppe|stoppen|anhalten|halt … an|\
         halte … an|nächstes lied|nächster song|lauter|leiser|heller|dunkler|dreh|drehe|drehen|spul|spule|vorspulen|\
         zurückspulen|weiter|leg … musik auf|leg … platte auf",
        "riproduci|riprodurre|suona|suonare|pausa|ferma|fermare|interrompi|riprendi|continua|canzone successiva|\
         prossima canzone|più forte|più piano|alza|alzare|abbassa|abbassare|silenzia|manda avanti|manda indietro",
        "toca|tocar|toque|reproduz|reproduzir|pausa|pausar|para|parar|continua|continuar|retoma|próxima música|\
         mais alto|mais baixo|aumenta|aumentar|aumente|diminui|diminuir|baixa|baixar|abaixa|abaixar|silencia|silenciar|\
         avança|recua",
        "speel|spelen|speelt|afspelen|pauzeer|pauzeren|stop|stoppen|hervat|ga verder|volgend nummer|harder|zachter|\
         stiller|feller|donkerder|draai|draaien|demp|dempen|spoel",
        "graj|grać|zagraj|zagrać|odtwórz|odtworzyć|puść|puścić|puszczaj|zapauzuj|wstrzymaj|zatrzymaj|zatrzymać|wznów|\
         następna piosenka|głośniej|ciszej|pogłośnij|podgłośnij|ścisz|ściszyć|wycisz|wyciszyć|jaśniej|ciemniej|rozjaśnij|\
         przyciemnij|przewiń|pomiń",
        "παίξε|παίξεις|παίξτε|παύση|σταμάτα|σταμάτησε|σταματήσεις|συνέχισε|επόμενο τραγούδι|δυνάμωσε|δυναμώσεις|\
         χαμήλωσε|χαμηλώσεις|πιο δυνατά|πιο σιγά|κόψε|ανέβασε|κατέβασε|κλείσε τον ήχο|κλείσε τη μουσική|\
         κλείσε το ραδιόφωνο",
        "شغل|تشغل|تشغيل|أوقف|توقف|إيقاف|وقف|أكمل|تكمل|كمل|تابع|الأغنية التالية|علي|ارفع|اخفض|وطي|خفض|اكتم|تكتم|كتم|أسمع|\
         سمع|زد|قم بتشغيل|أعد تشغيل الأغنية|أعد تشغيل الفيديو|أعد تشغيل المقطع|سكر الصوت|سكر الموسيقى|أغلق الصوت|\
         اقفل الصوت",
        "流して|流す|再生|かけて|かける|一時停止|止めて|止める|停止|次の曲|上げて|下げて|ミュート|消音|音を消して|音楽を消して|明るく|\
         暗く|再開|続けて|早送り|巻き戻して|鳴らして",
        "틀어|틀|재생|일시 정지|일시정지|멈춰|멈추|정지|다음 곡|이전 곡|키워|키우|줄여|줄이|높여|높이|낮춰|낮추|음소거|밝게|\
         어둡게|이어서|계속|들려",
        "播放|放|暂停|停|继续|下一首|上一首|切歌|大声|小声|调|静音|取消静音|关声音|关掉声音|关掉音乐|声音关掉|音乐关掉|快进|倒回|\
         暫停|繼續|大聲|小聲|調|靜音|取消靜音|關掉聲音|關掉音樂|聲音關掉|音樂關掉",
        "phát|tạm dừng|dừng|ngừng|tiếp tục|bài tiếp|bài kế|to lên|nhỏ lại|vặn|tăng|giảm|tua|tắt tiếng|tắt nhạc",
    ]),
    (May(Scrolls), [
        "scroll|up|down|further|page down|page up|move down|move up|move to the top|move to the end|to the top|\
         to the bottom",
        "baja|bajar|baje|bajes|sube|subir|suba|subas|desplaza|desliza|haz scroll|hacia abajo|hacia arriba|más abajo|\
         más arriba",
        "descends|descendre|descendez|monte|monter|montez|remonte|remonter|baisse|baisser|baissez|défile|défiler|\
         fais défiler|plus bas|plus haut",
        "scroll|scrolle|scrollen|scrollst|blätter|blättere|blättern|runter|hoch|rauf|nach unten|nach oben",
        "scorri|scorrere|scrolla|scendi|scendere|sali|salire|più giù|più su|giù",
        "desce|descer|desça|sobe|subir|suba|rola|rolar|role|desliza|mais para baixo|mais para cima",
        "scrol|scroll|scrollen|scrolt|omlaag|omhoog|naar beneden|naar boven|blader|bladeren",
        "przewijaj|zjedź|zjechać|przesuń w dół|przesuń w górę|przesuń na dół|przesuń na górę|przesuń stronę|przesuń okno|\
         przesuń kursor|w dół|w górę|niżej|wyżej",
        "κατέβα|κατέβεις|ανέβα|ανέβεις|κύλησε|κύλα|κάνε scroll|πιο κάτω|πιο πάνω",
        "انزل|تنزل|اصعد|تصعد|اطلع|مرر|تمرر|لتحت|لفوق|لأسفل|لأعلى",
        "スクロール|下へ|上へ|もっと下|もっと上|めくって",
        "내려|내리|올려|올리|스크롤|내려가|올라가",
        "往下|往上|向下|向上|滑到|滚动|下滑|上滑|拉到|翻|滾動",
        "cuộn|kéo|lướt|xuống|lên",
    ]),
    (May(Turns), [
        "turn|turn on|turn off|turn … on|turn … off|switch on|switch off|enable|disable|activate|deactivate|tick|untick|\
         uncheck|toggle|mark|flag",
        "enciende|encender|encienda|activa|activar|active|actives|desactiva|desactivar|apaga el|apaga la|apaga los|\
         apaga las|apagar el|apagar la|apagar los|apagar las|apague el|apague la|apágalo|apágala|apágalos|apágalas|quita|\
         quitar|quite|quites|marca|marcar|desmarca|conecta|desconecta",
        "allume|allumer|allumez|active|activer|activez|désactive|désactiver|désactivez|éteins|éteindre|éteignez|coche|\
         cocher|décoche|connecte|enlève|enlever|retire",
        "schalt … ein|schalte … ein|schalt … an|schalte … an|schalt … aus|schalte … aus|einschalten|anschalten|\
         ausschalten|mach … an|mache … an|mach … aus|mache … aus|anmachen|ausmachen|aktivier|aktiviere|aktivieren|\
         deaktivier|deaktiviere|deaktivieren|stell … an|stell … aus|stell … ab|hak … ab|abhaken|ankreuzen|verbinde|\
         verbinden",
        "accendi|accendere|accenda|attiva|attivare|attivi|disattiva|disattivare|spegni|spegnere|spenga|spunta|spuntare|\
         togli|togliere|collega|connetti|colora",
        "liga|ligar|ligue|ativa|ativar|ative|desativa|desativar|desliga|desligar|desligue|desmarca|assinala|tira|tirar|\
         tire|apaga a luz|apaga as luzes|apaga o ecrã|apaga a tela|apaga a televisão|apaga a música|conecta|pinta",
        "zet … aan|zet … uit|zet … af|aanzetten|uitzetten|schakel … in|schakel … uit|inschakelen|uitschakelen|doe … aan|\
         doe … uit|aandoen|uitdoen|vink … aan|aanvinken|activeer|activeren|deactiveer|sluit … aan|verbind",
        "włącz|włączyć|włączysz|wyłącz|wyłączyć|aktywuj|dezaktywuj|odznacz|zgaś|zapal|podłącz",
        "άναψε|ανάψτε|ανάψεις|ενεργοποίησε|ενεργοποιήσεις|απενεργοποίησε|απενεργοποιήσεις|σβήσε το φως|σβήσε τα φώτα|\
         σβήσε την οθόνη|σβήσε τη μουσική|κλείσε το φως|κλείσε τα φώτα|κλείσε την οθόνη|κλείσε τις ειδοποιήσεις|\
         κλείσε το bluetooth|κλείσε το wifi|κλείσε το μικρόφωνο|σύνδεσε",
        "فعل|تفعل|تفعيل|عطل|تعطيل|أطفئ|تطفئ|إطفاء|طفي|تطفي|ولع|علم|وصل|افصل|سكر الضو|سكر الإشعارات|أغلق الإشعارات|\
         أغلق البلوتوث|اقفل النور|اقفل الإشعارات",
        "オンに|オフに|ラジオをつけて|電気をつけて|明かりをつけて|テレビをつけて|字幕をつけて|電気を消して|明かりを消して|照明を消して|\
         画面を消して|テレビを消して|有効に|無効に|チェックを入れて|チェックを外して|切って|つないで|接続|非公開|アンロック|ブロック",
        "켜|끄|꺼|활성화|비활성화|체크|연결|해제",
        "开灯|关灯|勾选|取消勾选|启用|停用|连接|连上|关掉通知|通知关掉|关闭通知|关掉蓝牙|蓝牙关掉|关闭蓝牙|关掉灯|灯关掉|灯关了|\
         開燈|關燈|勾選|取消勾選|啟用|連接|連上|關掉通知|通知關掉|關閉通知|關掉藍牙",
        "bật|tắt|kích hoạt|vô hiệu hóa|đánh dấu|bỏ chọn|kết nối|ngắt kết nối",
    ]),
];
