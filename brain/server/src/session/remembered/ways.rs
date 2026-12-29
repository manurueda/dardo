//! What people say when something is to hold from now on, or to hold no more, in the
//! languages that Dardo hears.

use std::iter;
use std::sync::LazyLock;

use dardo_gate::approves;
use dardo_text::pattern::{Pattern, group};
use dardo_text::unicode::lower_without_marks;

use super::own_words::{from_to, not_theirs};

/// How one language says it, in small letters. `{any}` is what a word goes on with, and
/// `{some}` a few words.
struct Ways {
    /// There is a space between its words, so that only whole ones count. In the others a
    /// small word clings to the next, or not everybody writes the same spaces.
    is_apart: bool,
    /// It is to hold: "remember", "from now on".
    keep: &'static str,
    /// It holds each time: "always", "never". Many a sentence has one that asks for nothing
    /// to be kept: "write to her that I am never late".
    lasts: &'static str,
    /// "Forget it". What says not to forget stands in `keep`.
    forget: &'static str,
    /// It goes, or is no longer so. People say that of a mail and a window as well.
    gone: &'static str,
    /// What makes the contrary of a sentence.
    not: &'static str,
    /// What they have just said is put right, or goes on: "better", "sorry", "also".
    right: &'static str,
}

/// As [`Language::ALL`](dardo_text::Language::ALL) has them.
const ALL: [Ways; 14] = [
    // English
    Ways {
        is_apart: true,
        keep: "remember|memori[sz]e|(?:keep|bear) (?:that |this |it )?in mind|(?:don'?t|do not|never) forget|\
               note that|(?:make a|take) note|so you know|learn that|from (?:now|today|here) on|going forward|\
               (?:to|in|into) your memory|\
               (?:save|store|keep|put|add|commit) (?:{some})?(?:to|in|into) (?:the )?memory(?! (?:card|stick|of))|\
               (?:save|store|keep) my (?:name|surname|birthday|birth ?date|date of birth|age|\
               (?:home |e-?mail )?address|(?:phone |mobile )?(?:number|phone)|e-?mail)",
        lasts: "in (?:the )?future|always|never(?! ?mind)|(?:every|each|any|next) time|whenever|by default|as a rule|\
               for good|forever",
        forget: "(?<!don't )(?<!dont )(?<!not )(?<!never )forget",
        gone: "no longer|any ?more|delet{any}|remov{any}|eras{any}|drop|clear|undo|\
               take {some}(?:out|away|off|back)|take (?:out|away|off|back)|get rid of|wrong|not (?:true|right|so)|stop|\
               chang{any}",
        not: "no|not|never|nor|neither|without|[^ ]+n't|dont|doesnt|didnt|isnt|arent|cant|wont",
        right: "better|sorry|i mean|i meant|actually|rather|instead|also|too|as well|make (?:that|it)|put (?:that|it) right|correct{any}",
    },
    // Spanish. The ear loses the beginning of "apunta que" and of "anota que".
    Ways {
        is_apart: true,
        keep: "recuerd[ae][sn]?(?:l[oa]s?)?|record(?:ar|ad)(?:l[oa]s?)?|acuerd(?:ate|en?se|[ae]s)|\
               acord(?:arte|arse|aos)|no (?:(?:te|se|lo|la) ){0,2}olvid{any}|memoriza{any}|apunta(?:l[oa]|te|telo)?|\
               anota(?:l[oa]|te|telo)?|que (?:te )?(?:l[oa] )?(?:apunt|anot|memoric)es|tom(?:a|e|es|ar) nota|\
               (?:punta|nota) que|ten(?:l[oa]|er|erl[oa]|gas?)? (?:en cuenta|presente)|que (?:lo )?sepas|\
               a partir de (?:ahora|hoy|ya)|en adelante|desde (?:ahora|hoy|ya)|(?:en|a) tu memoria|\
               en (?:la )?memoria(?! (?:del?|usb|externa|interna))|te (?:l[oa]s? )?guard[ae]s|\
               guárdate(?:l[oa]s?)?|guardarte(?:l[oa]s?)?|guard(?:a|e|es|ar) mis? (?:nombre|apellidos?|cumpleaños|\
               fecha de nacimiento|edad|dirección|(?:número de )?(?:teléfono|móvil)|número|correo|e-?mail|datos)",
        lasts: "en (?:el )?futuro|siempre|nunca|jamás|cada vez|la próxima(?: vez)?|por (?:defecto|norma)",
        forget: "olvida(?:l[oa]s?|te|os)?|olvidar(?:l[oa]s?|te)?|que (?:te |l[oa] )?olvides",
        gone: "ya no|borr{any}|quit{any}|elimin{any}|suprim{any}|tach{any}|sac{any}|fuera|dej(?:a|es|ar) de|\
               no es (?:así|verdad|cierto|correcto)|está mal|equivoc{any}|cambi{any}",
        not: "no|nunca|jamás|ni|sin|tampoco|nada|nadie|ningun{any}",
        right: "mejor|perdon[ae]?|perdón|digo|quería decir|quise decir|en realidad|en vez de|también|además|corr(?:ige|ijo){any}",
    },
    // French
    Ways {
        is_apart: true,
        keep: "rappelle[- ]toi|rappelez[- ]vous|souviens[- ]toi|souvenez[- ]vous|retiens|retenez|retenir|\
               n'oubli{any} (?:pas|jamais)|ne pas oublier|gard{any} (?:ça |cela )?en (?:tête|mémoire)|mémoris{any}|\
               not(?:e|ez) (?:bien )?que|sach(?:e|ez) que|désormais|dorénavant|\
               à partir (?:de maintenant|d'aujourd'hui)|dès maintenant|à l'avenir|(?:dans|en) (?:ta|votre) mémoire|\
               (?:enregistr|sauvegard|gard|met){any} (?:{some})?(?:en|dans la) mémoire(?! (?:du?|de|usb|interne))|\
               (?:enregistre|sauvegarde|garde)z? (?:mon|ma|mes) (?:nom|prénom|anniversaire|date de naissance|âge|\
               adresse|numéro|téléphone|e-?mail|mail|coordonnées)",
        lasts: "toujours|jamais|chaque fois|la prochaine fois|par défaut",
        forget: "oubli(?:e|ez)(?:-l[ea])?|(?<!pas )oublier",
        gone: "ne {some}plus|n'{any} {some}?plus|plus besoin|supprim{any}|effac{any}|enlev{any}|retir{any}|faux|\
               pas vrai|arrêt{any}|chang{any}",
        not: "ne|n'{any}|pas|jamais|sans|ni|aucune?",
        right: "plutôt|pardon|je veux dire|je voulais dire|en fait|aussi|également|corrige{any}",
    },
    // German
    Ways {
        is_apart: true,
        keep: "merk(?:e|en)?|erinnere? dich|erinnern sie sich|(?:vergiss|vergesst) (?:das |es |bitte )?nicht|\
               nicht vergessen|denk(?:e|en)? (?:daran|dran)|behalt(?:e|en)?|notier(?:e|en)?|\
               ab (?:jetzt|sofort|heute|nun)|von (?:jetzt|nun|heute) an|fortan|in (?:dein|ihr)(?:em|en)? gedächtnis|\
               (?:speicher|sicher|leg|pack|schreib)(?:e|n)? (?:{some})?(?:im|ins) gedächtnis|\
               (?:speicher|sicher)(?:e|n)? (?:dir )?meine?n? (?:namen?|nachnamen|geburtstag|geburtsdatum|alter|adresse|\
               (?:telefon|handy)?nummer|e-?mail(?:-?adresse)?|daten)",
        lasts: "in zukunft|künftig|zukünftig|immer|nie|niemals|jedes ?mal|nächstes mal|beim nächsten mal|\
               standardmäßig|grundsätzlich",
        forget: "(?:vergiss|vergesst)(?! (?:das |es |bitte )?nicht )|(?<!nicht )vergessen",
        gone: "nicht mehr|kein{any} {some}?mehr|lösch{any}|entfern{any}|streich{any}|nimm {some}(?:raus|weg|heraus)|\
               stimmt nicht|falsch|hör auf|änder{any}|geändert",
        not: "nicht|nichts|nie|niemals|kein{any}|ohne",
        right: "besser|lieber|entschuldigung|ich meine|ich meinte|eigentlich|sondern|auch|korrigier{any}",
    },
    // Italian
    Ways {
        is_apart: true,
        keep: "ricord(?:a|i|ati|alo|atelo|are|arti|arlo|artelo)|non (?:ti )?dimenticar{any}|\
               tien{any} (?:a mente|presente|conto)|memorizza{any}|annota{any}|appunta(?:ti|telo)?|segna(?:ti|telo)|\
               sappi che|d'ora in (?:poi|avanti)|da (?:ora|adesso|oggi) in (?:poi|avanti)|da oggi|\
               nella (?:tua|sua) memoria|\
               (?:salv|mett|tien){any} (?:{some})?(?:in|nella) memoria(?! (?:del|di|usb|interna))|\
               salva(?:re|ti)? (?:il mio|la mia|i miei) (?:nome|cognome|compleanno|data di nascita|età|indirizzo|\
               numero|telefono|e-?mail|dati)",
        lasts: "in futuro|sempre|mai|ogni volta|la prossima volta|di default",
        forget: "dimentica(?:l[oa]|ti|telo|tene)?|(?<!non )dimenticare",
        gone: "non {some}più|cancell{any}|elimin{any}|togli{any}|rimuov{any}|sbagliat{any}|non è vero|smett{any}|\
               cambia{any}",
        not: "non|mai|senza|né|nessun{any}",
        right: "meglio|scusa{any}|anzi|volevo dire|voglio dire|in realtà|anche|pure|corregg{any}",
    },
    // Portuguese
    Ways {
        is_apart: true,
        keep: "lembr(?:a|e|ar)(?:-?(?:te|se|lo))?|record(?:a|e|ar)(?:-?(?:te|se))?|\
               não (?:(?:te|se|me|o|a) ){0,2}esque{any}|memoriz{any}|anot[ae]|(?:tem|tenha|ter) em (?:conta|mente)|\
               a partir de (?:agora|hoje)|de agora em diante|daqui (?:em|por) diante|daqui (?:para a|pra) frente|\
               doravante|na (?:tua|sua) memória|\
               (?:guard|salv|grav|põe){any} (?:{some})?na memória(?! (?:d[oa]|usb|interna|externa))|\
               (?:guard|salv|grav)(?:a|e|ar) (?:[oa]s? )?(?:meus?|minhas?) (?:nome|apelido|sobrenome|aniversário|\
               data de nascimento|idade|endereço|morada|número|telefone|telemóvel|celular|e-?mail|dados)",
        lasts: "no futuro|sempre|nunca|jamais|cada vez|toda vez|todas as vezes|[dn]?a próxima vez|\
               por (?:padrão|defeito)",
        forget: "(?<!não )(?<!te )(?<!se )(?<!me )esque(?:ce|ça|cer)(?:-?(?:o|a|te|se))?",
        gone: "já não|não {some}mais|apag{any}|elimin{any}|remov{any}|tir[ae]{any}|exclu{any}|errad{any}|\
               não é verdade|(?:deix|par)[ae]r? de|mud(?:a|e|ou|ei)",
        not: "não|nunca|jamais|nem|sem|nenhum{any}",
        right: "melhor|desculp{any}|aliás|queria dizer|quero dizer|na verdade|também|corri(?:ge|ja|jo){any}",
    },
    // Dutch
    Ways {
        is_apart: true,
        keep: "onthoud?|onthouden|herinner je|vergeet (?:het |dat )?niet|niet vergeten|denk (?:eraan|erom)|\
               noteer|houd? er rekening|vanaf (?:nu|vandaag)|van nu af aan|voortaan|in het vervolg|\
               in (?:je|jouw|uw) geheugen|(?:bewaar|sla|zet|stop) (?:{some})?in het geheugen(?! van)|\
               (?:bewaar|sla) mijn (?:naam|achternaam|verjaardag|geboortedatum|leeftijd|adres|(?:telefoon)?nummer|\
               e-?mail(?:adres)?|gegevens)",
        lasts: "in de toekomst|altijd|nooit|(?:elke|iedere|volgende) keer|standaard",
        forget: "vergeet(?! (?:het |dat )?niet )|(?<!niet )vergeten",
        gone: "niet (?:langer|meer)|geen {some}meer|verwijder{any}|wis|haal {some}weg|schrap{any}|klopt niet|fout|\
               stop met|verander{any}",
        not: "niet|niets|nooit|geen|zonder",
        right: "beter|liever|sorry|ik bedoel{any}|eigenlijk|ook|corrigeer",
    },
    // Polish
    Ways {
        is_apart: true,
        keep: "(?:za)?pamięta(?:j|jcie|ć|sz)|nie zapom{any}|miej na uwadze|weź pod uwagę|zanotuj|\
               od (?:teraz|dziś|dzisiaj)|od tej pory|odtąd|(?:w|do) (?:swojej|twojej) pamięci|\
               (?:zapisz|zachowaj|dodaj|wpisz) (?:{some})?(?:w|do) pamięci(?! (?:telefonu|urządzenia|usb))|\
               (?:zapisz|zachowaj) (?:mój|moje|moją) (?:imię|nazwisko|urodziny|datę urodzenia|wiek|adres|numer|telefon|\
               e-?mail|dane)",
        lasts: "na przyszłość|w przyszłości|zawsze|nigdy|za każdym razem|następnym razem|domyślnie",
        forget: "(?<!nie )zapomnij|(?<!nie )zapomnieć",
        gone: "już nie|nie {some}już|usuń|usunąć|skasuj|wykreśl|wymaż|nieprawda|błąd|źle|przestań|zmieni{any}",
        not: "nie|nigdy|bez|ani|żaden|żadn{any}",
        right: "lepiej|raczej|przepraszam|to znaczy|właściwie|też|także|również|popraw{any}",
    },
    // Greek
    Ways {
        is_apart: true,
        keep: "θυμήσου|θυμάσαι|θυμηθείς|μην? (?:το |την |τον )?ξεχ{any}|έχε υπόψη|σημείωσε|\
               από (?:εδώ|δω) και (?:πέρα|εμπρός|στο εξής)|από (?:τώρα|σήμερα)|στο εξής|στη μνήμη σου|\
               (?:αποθήκευσε|κράτα|κράτησε|βάλε) (?:{some})?στη μνήμη(?! (?:του|της))|\
               (?:αποθήκευσε|κράτα|κράτησε) (?:το|την?|τα) (?:όνομα|επώνυμο|γενέθλια|ημερομηνία γέννησης|ηλικία|\
               διεύθυνση|τηλέφωνο|αριθμό|e-?mail|στοιχεία) μου",
        lasts: "στο μέλλον|πάντα|πάντοτε|ποτέ|κάθε φορά|την επόμενη φορά",
        forget: "ξέχασε|ξέχνα|ξεχάστε",
        gone: "δεν {some}πια|όχι πια|διέγραψε|σβήσε|βγάλε|αφαίρεσε|λάθος|δεν ισχύει|σταμάτα|άλλαξ{any}",
        not: "δεν|δε|μην?|ποτέ|χωρίς|ούτε",
        right: "καλύτερα|μάλλον|συγγνώμη|εννοώ|εννοούσα|βασικά|επίσης|διόρθωσ{any}",
    },
    // Arabic: "تذكرة" is a ticket.
    Ways {
        is_apart: false,
        keep: "تذكر(?![ةت])|لا تنس|في ذاكرتك|ضع في اعتبارك|من الآن|من اليوم|احفظ[^ ]* في الذاكرة(?! (?:ال|لل))|\
               احفظ (?:اسمي|عنواني|رقمي|رقم هاتفي|تاريخ ميلادي|عيد ميلادي|عمري|بريدي|بياناتي)",
        lasts: "دائما|أبدا|كل مرة|المرة القادمة|المرة المقبلة|في المستقبل|مستقبلا",
        forget: " انس | انسى | انسي | انسه | انسها ",
        gone: "لم يعد|لم تعد|لم أعد|احذف|امسح|أزل|خطأ|غير صحيح|توقف عن|تغير",
        not: " لا | ليس{any} | لم | لن | بدون | دون | غير ",
        right: " بل | عفوا | أقصد | قصدي | في الواقع | أيضا | كذلك |صحح",
    },
    // Japanese
    Ways {
        is_apart: false,
        keep: "覚えて|覚えと|おぼえて|おぼえと|忘れないで|忘れずに|記憶して|メモして|今後|今日から|次から|今度から|\
               記憶に(?:保存|登録|入れ|残|とど|留)|\
               私?の?(?:名前|誕生日|生年月日|年齢|住所|電話番号|メールアドレス)を(?:保存|登録)して",
        lasts: "これから|以後|次回|いつも|必ず|常に|毎回|絶対|決して|二度と|ずっと|デフォルト",
        forget: "忘れて(?![ない])|忘れろ",
        gone: "もう|消して|削除|取り消して|外して|やめて|違う|違います|間違い|変わった|変わりました",
        not: "ない|なく|なし|ません|ずに",
        right: "やっぱり|やはり|ごめん|じゃなくて|ではなく|というか|実は|訂正|直して",
    },
    // Korean
    Ways {
        is_apart: false,
        keep: "기억해|기억하|잊지 ?[마말]|외워|메모해|명심|이제부터|지금부터|오늘부터|다음부터|기억에 ?(?:저장|넣|담|남)|\
               내 (?:이름|생일|생년월일|나이|주소|전화번호|번호|이메일)[을를도만]? ?저장해",
        lasts: "앞으로|항상|언제나|절대|매번|다음번|결코|기본으로",
        forget: "잊어",
        gone: "더 ?이상|더는|이제 ?안|이제 ?아니|지워|삭제|빼 ?줘|틀렸|틀려|그만|바뀌었|바꿨",
        not: " 안 |않|못|없|말고|마세요|지 ?마",
        right: "아니라|미안|죄송|사실은|정정|고쳐|또한",
    },
    // Chinese (simplified, traditional)
    Ways {
        is_apart: false,
        keep: "记住|記住|记得|記得|记下|記下|[别別]忘|不要忘|从现在|從現在|从今|從今|从此|從此|今后|今後|\
               (?:存|放|记|記|写|寫|加)(?:到|在|进|進|入)?[你您]?的?(?:记忆|記憶)|\
               (?:保存|存下)我的?(?:名字|姓名|生日|出生日期|年龄|年齡|地址|电话|電話|手机|手機|号码|號碼|邮箱|郵箱)",
        lasts: "以后|以後|往后|往後|将来|將來|总是|總是|一直|永远|永遠|从不|從不|每次|每当|每當|下次|默认|默認|預設|始终|始終|一律",
        forget: "(?<![别別要])忘(?:了|掉|记|記)",
        gone: "不再|不用|删除|刪除|删掉|刪掉|去掉|不对|不對|错了|錯了|已经不|已經不|不是了|改了|变了|變了",
        not: "不|没|沒|别|別|无|無|勿",
        right: "应该|應該|抱歉|对不起|對不起|其实|其實|而是|也|还有|還有|改成|更正",
    },
    // Vietnamese
    Ways {
        is_apart: true,
        keep: "(?:hãy|ghi|phải) nhớ|nhớ (?:rằng|là|giúp|cho)|đừng (?:có )?quên|lưu ý|từ (?:nay|giờ|bây giờ|hôm nay)|\
               (?:vào|trong) (?:bộ|trí) nhớ (?:của )?(?:bạn|em|cậu)|(?:lưu|cất) (?:{some})?vào trí nhớ|\
               lưu (?:họ tên|tên|ngày sinh|sinh nhật|tuổi|địa chỉ|số điện thoại|số|e-?mail) \
               (?:của )?(?:tôi|mình|em|anh|chị)",
        lasts: "kể từ|về sau|sau này|trong tương lai|luôn|không bao giờ|đừng bao giờ|mỗi (?:khi|lần)|lần (?:sau|tới)|\
               mặc định|mãi mãi",
        forget: "(?<!đừng )(?<!đừng có )quên",
        gone: "không còn|không {some}nữa|xóa|bỏ|sai rồi|hết rồi|thay đổi|đổi rồi",
        not: "không|chưa|chẳng",
        right: "đúng hơn|xin lỗi|ý tôi là|ý mình là|thật ra|mà là|cũng|sửa lại",
    },
];

/// How Dardo asks whether to, in the languages it is written in: "¿Lo apunto?". "¿Guardo los cambios?" is about a
/// document, and so is what it would write down in one.
const OFFERS_TO_KEEP: &str = " (?:note (?:that|this|it|down)|save (?:that (?:you|your|they|their|he|she)|your (?:full |first |last )?\
     (?:name|surname|birthday|birth ?date|date of birth|age))|(?:to|in|into) my memory|recuerdo|apunt[eo]|anot[eo]|\
     guard[eo] (?:que|tus? (?:nombre|apellidos?|cumpleaños|fecha de nacimiento|edad))|en mi memoria)";
/// What they say to that, when it is not in the words of [`Ways::keep`]. Said of anything else it is about a document.
const KEEPS_IT: &str =
    " (?:(?:save|keep|store|note|write) (?:it|that|this|them)(?: down)?|guard[ae]l[oa]s?|guardarl[oa]s?) ";
/// "¿Apunto 600 111 222 en la hoja?".
const IN_A_DOCUMENT: &str = " (?:en|al?|in|on|to|into) (?:[^ ]+ ){0,2}(?:hojas?|documentos?|notas?|calendario|agenda|lista|\
     tabla|celda|formulario|campo|archivo|fichero|recordatorios?|tareas?|mensaje|correo|contactos?|pagina|excel|\
     sheets?|spreadsheets?|documents?|docs?|notes?|calendar|list|table|cell|form|field|file|reminders?|tasks?|message|\
     e-?mail|contacts?|page) ";
const OFFERS_TO_FORGET: &str = " olvid[eo]";

static KEEP: LazyLock<Pattern> = LazyLock::new(|| any(|ways| ways.keep));
static LASTS: LazyLock<Pattern> = LazyLock::new(|| any(|ways| ways.lasts));
static FORGET: LazyLock<Pattern> = LazyLock::new(|| any(|ways| ways.forget));
static GONE: LazyLock<Pattern> = LazyLock::new(|| any(|ways| ways.gone));
static NOT: LazyLock<Pattern> = LazyLock::new(|| any(|ways| ways.not));
static RIGHT: LazyLock<Pattern> = LazyLock::new(|| any(|ways| ways.right));

/// They stand beside what puts something right, and wish for nothing: "ay, espera, es Nora", "oh, wait, make it nine".
/// English and Spanish, without marks.
const BESIDE: &str = "ah before change either make oh okay oops please put said set thanks that wait was \
                      antes ay bueno cambia cambialo cambiala dicho dije era eso espera favor gracias he oye \
                      pon ponlo ponla pongas vale";

/// Any of what stands in this cell of all the languages, without marks.
fn any(cell: fn(&Ways) -> &'static str) -> Pattern {
    one_of(&ALL.each_ref().map(|ways| (ways.is_apart, cell(ways))))
}

/// The same of a table of its own: see [`Ways::is_apart`].
pub fn one_of(rows: &[(bool, &str)]) -> Pattern {
    let of = |is_apart: bool| {
        let rows = rows.iter().filter(|row| row.0 == is_apart);
        rows.map(|row| row.1).collect::<Vec<_>>().join("|")
    };
    let all = format!(" (?:{}) |{}", of(true), of(false));
    let all = all.replace("{any}", "[^ ]*").replace("{some}", "((?:[^ ]+ ){1,4})");
    Pattern::plain(&lower_without_marks(&all))
}

pub fn is_in(ways: &Pattern, said: &str) -> bool {
    ways.is_in(&format!(" {} ", bare(said).join(" ")))
}

/// Only words and what is in the middle of one: "don't", "rappelle-toi".
fn bare(said: &str) -> Vec<String> {
    let said = lower_without_marks(said).replace('’', "'");
    let words = said.split(|c: char| !(c.is_alphanumeric() || "'-".contains(c)));
    words.filter(|word| !word.is_empty()).map(str::to_owned).collect()
}

/// What stands before the words that ask to keep it, between them and behind them.
pub fn around_the_asking(said: &str) -> Vec<&str> {
    /// No sign that a word has.
    const ASKS: &str = "_";
    let words: Vec<&str> = said.split_whitespace().collect();
    // One for each of them, so that the first is the first.
    let all: Vec<String> = words.iter().map(|word| bare(word).concat()).collect();
    let all: Vec<&str> = all
        .iter()
        .map(|word| if word.is_empty() { "-" } else { word })
        .collect();
    let marked = KEEP.replace(&format!(" {} ", all.join(" ")), |asks| {
        let words = group(asks, 0).split(' ');
        let marked: Vec<&str> = words.map(|word| if word.is_empty() { "" } else { ASKS }).collect();
        marked.join(" ")
    });
    let asks: Vec<bool> = marked.split_whitespace().map(|word| word.contains(ASKS)).collect();
    let mut around = vec![];
    for of_a_kind in iter::zip(words, asks).collect::<Vec<_>>().chunk_by(|a, b| a.1 == b.1) {
        if let [(first, false), ..] = of_a_kind
            && let [.., (last, _)] = of_a_kind
        {
            around.push(from_to(said, first, last));
        }
    }
    around
}

/// Something of this is to hold from now on.
pub fn wants_it_kept(said: &str) -> bool {
    is_in(&KEEP, said)
}

/// Dardo asks them whether to keep something.
pub fn offers_to_keep(question: &str) -> bool {
    static OFFERS: LazyLock<Pattern> = LazyLock::new(|| Pattern::plain(OFFERS_TO_KEEP));
    static ELSEWHERE: LazyLock<Pattern> = LazyLock::new(|| Pattern::plain(IN_A_DOCUMENT));
    wants_it_kept(question) || is_in(&OFFERS, question) && !is_in(&ELSEWHERE, question)
}

/// All that they say is to keep it: "sí, apúntalo", "save it, please". It is a yes to whoever asked them whether to.
pub fn says_to_keep_it(said: &str) -> bool {
    static KEEPS: LazyLock<Pattern> = LazyLock::new(|| Pattern::plain(KEEPS_IT));
    let all = format!(" {} ", bare(said).join(" "));
    let rest = KEEPS.replace(&KEEP.replace(&all, |_| " ".into()), |_| " ".into());
    rest != all && (approves(&rest) || approves(&format!("yes{rest}")))
}

/// It is so each time, or never.
pub fn says_it_lasts(said: &str) -> bool {
    is_in(&LASTS, said)
}

/// Something of what they told Dardo is to be forgotten.
pub fn wants_it_forgotten(said: &str) -> bool {
    is_in(&FORGET, said)
}

/// Dardo asks them whether to forget something of it.
pub fn offers_to_forget(question: &str) -> bool {
    static OFFERS: LazyLock<Pattern> = LazyLock::new(|| Pattern::plain(OFFERS_TO_FORGET));
    wants_it_forgotten(question) || is_in(&OFFERS, question)
}

/// Something goes or is no longer so, whatever it is.
pub fn wants_it_gone(said: &str) -> bool {
    is_in(&GONE, said)
}

/// Something in it is not so.
pub fn says_not(said: &str) -> bool {
    is_in(&NOT, said)
}

/// "No, perdona, a las nueve", "better make that nine", "and on Thursdays too".
fn puts_right(said: &str) -> bool {
    says_not(said) || wants_it_gone(said) || is_in(&RIGHT, said)
}

/// Whether it does, and all else in it is of `about`: what was so, and what is. "No, mejor léeme su correo" is a wish
/// of its own.
pub fn only_puts_right(said: &str, about: &str) -> bool {
    let mut rest = format!(" {} ", bare(said).join(" "));
    while let Some(way) = [&GONE, &NOT, &RIGHT].into_iter().find(|way| way.is_in(&rest)) {
        rest = way.replace(&rest, |found| {
            // What stands in the middle of one stays: "take" her mail "away".
            let within: String = found.iter().skip(1).flatten().map(|some| some.as_str()).collect();
            format!(" {within}")
        });
    }
    puts_right(said) && not_theirs(&rest, &format!("{about}\n{BESIDE}"), &[]).is_empty()
}

#[cfg(test)]
mod tests {
    use dardo_text::Language;

    use super::*;

    /// What is to hold, what is to be forgotten, what is no longer so, and what is none of
    /// these.
    const SAID: [[&str; 4]; 14] = [
        [
            "Remember that I take the train",
            "Forget what my terminal is",
            "I don't take the train any more",
            "Read me this page",
        ],
        [
            "De ahora en adelante escríbeme en inglés",
            "Olvida lo de la terminal",
            "Ya no voy en tren",
            "Escribe a mi madre que llego tarde",
        ],
        [
            "Souviens-toi que je prends le train",
            "Oublie ce que je t'ai dit de Marta",
            "Je ne prends plus le train",
            "Lis-moi cette page",
        ],
        [
            "Merk dir, dass ich Zug fahre",
            "Vergiss das mit dem Terminal",
            "Ich fahre nicht mehr Zug",
            "Lies mir diese Seite vor",
        ],
        [
            "D'ora in poi scrivimi in inglese",
            "Dimentica quello del terminale",
            "Non prendo più il treno",
            "Leggimi questa pagina e apri la mail",
        ],
        [
            "Lembra-te de que vou de comboio",
            "Esquece o que te disse da Marta",
            "Já não vou de comboio",
            "Lê-me esta página",
        ],
        [
            "Onthoud dat ik de trein neem",
            "Vergeet wat mijn terminal is",
            "Ik neem de trein niet meer",
            "Lees me deze pagina voor",
        ],
        [
            "Zapamiętaj, że jeżdżę pociągiem",
            "Zapomnij o terminalu",
            "Już nie jeżdżę pociągiem",
            "Przeczytaj mi tę stronę",
        ],
        [
            "Από εδώ και πέρα γράφε μου στα αγγλικά",
            "Ξέχασε τι είπα για τη Μάρτα",
            "Δεν παίρνω πια το τρένο",
            "Διάβασέ μου αυτή τη σελίδα",
        ],
        [
            "تذكر أنني أسافر بالقطار",
            "انس ما قلته عن مارتا",
            "لم أعد أسافر بالقطار",
            "افتح تذكرة القطار في انستغرام",
        ],
        [
            "私のターミナルは Ghostty だと覚えておいて",
            "ターミナルのことは忘れてください",
            "もう電車には乗りません",
            "このページを読んで",
        ],
        [
            "이제부터 영어로 답해 줘",
            "터미널 얘기는 잊어 줘",
            "이제 안 타요, 기차는",
            "이 페이지를 읽어 줘",
        ],
        [
            "记住我的终端是 Ghostty",
            "把终端的事忘了吧",
            "我不再坐火车了",
            "给我读一下这个网页",
        ],
        [
            "Từ nay hãy viết cho tôi bằng tiếng Anh",
            "Quên chuyện terminal đi",
            "Tôi không đi tàu nữa",
            "Đọc cho tôi trang này",
        ],
    ];

    /// "Eso te lo guardas en tu memoria" was no wish to keep it. A photo in the memory of a phone is none.
    #[test]
    fn to_save_it_in_its_memory_is_to_keep_it() {
        for (in_yours, about_them) in [
            ("I was born in May, save that in your memory", "Save my date of birth"),
            (
                "Nací en mayo, eso te lo guardas en tu memoria",
                "Guarda mi fecha de nacimiento",
            ),
            ("Garde ça dans ta mémoire", "Enregistre ma date de naissance"),
            ("Speicher das in deinem Gedächtnis", "Speichere mein Geburtsdatum"),
            ("Mettilo nella tua memoria", "Salva la mia data di nascita"),
            ("Guarda isso na tua memória", "Guarda a minha data de nascimento"),
            ("Bewaar dat in je geheugen", "Sla mijn geboortedatum op"),
            ("Zapisz to w swojej pamięci", "Zapisz moją datę urodzenia"),
            ("Κράτα το στη μνήμη σου", "Αποθήκευσε την ημερομηνία γέννησής μου"),
            ("احفظ هذا في ذاكرتك", "احفظ تاريخ ميلادي"),
            ("記憶に残しておいて", "私の誕生日を保存して"),
            ("기억에 저장해 줘", "내 생일 저장해 줘"),
            ("存到你的记忆里", "保存我的生日"),
            ("Lưu vào trí nhớ của bạn", "Lưu ngày sinh của tôi"),
        ] {
            assert!(wants_it_kept(in_yours), "{in_yours}");
            assert!(wants_it_kept(about_them), "{about_them}");
        }
        for nothing in [
            "Save this document",
            "Copy the photo to the memory card",
            "How much is in the memory of my phone?",
            "Guarda el documento",
            "Guarda la foto en la memoria del móvil",
            "Guárdalo en el escritorio",
            "Enregistre la photo dans la mémoire du téléphone",
            "Speichere das Dokument",
            "Salva la foto nella memoria del telefono",
            "Guarda a foto na memória do telemóvel",
            "Bewaar de foto in het geheugen van de telefoon",
            "Zapisz zdjęcie w pamięci telefonu",
            "Αποθήκευσε το έγγραφο",
            "احفظ المستند",
            "書類を保存して",
            "문서를 저장해 줘",
            "保存这个文件",
            "Lưu tài liệu này",
        ] {
            assert!(!wants_it_kept(nothing), "{nothing}");
        }
        for asks in [
            "¿Guardo tu fecha de nacimiento?",
            "¿Guardo en mi memoria que vives en León?",
            "¿Guardo que vives en León?",
            "Shall I save your birthday?",
            "Shall I keep that in my memory?",
        ] {
            assert!(offers_to_keep(asks), "{asks}");
        }
        for asks in [
            "¿Guardo los cambios?",
            "¿Lo guardo?",
            "¿Guardo tu dirección en este formulario?",
            "Shall I save it?",
            "Shall I save that file?",
            "Shall I save your address on this site?",
        ] {
            assert!(!offers_to_keep(asks), "{asks}");
        }
    }

    #[test]
    fn each_language_can_say_it() {
        for (language, [keeps, forgets, goes, nothing]) in Language::ALL.into_iter().zip(SAID) {
            assert!(wants_it_kept(keeps), "{language:?}: {keeps}");
            assert!(!wants_it_forgotten(keeps), "{language:?}: {keeps}");
            assert!(wants_it_forgotten(forgets), "{language:?}: {forgets}");
            assert!(!wants_it_kept(forgets), "{language:?}: {forgets}");
            assert!(wants_it_gone(goes), "{language:?}: {goes}");
            assert!(says_not(goes), "{language:?}: {goes}");
            for says in [wants_it_kept, wants_it_forgotten, puts_right] {
                assert!(!says(nothing), "{language:?}: {nothing}");
            }
        }
    }

    #[test]
    fn not_to_forget_is_to_keep() {
        for said in [
            "Don’t forget that I take the train",
            "No te olvides de que voy en tren",
            "Que no se te olvide que voy en tren",
            "N'oublie pas que je prends le train",
            "Vergiss nicht, dass ich Zug fahre",
            "Non dimenticare che prendo il treno",
            "Não te esqueças de que vou de comboio",
            "Vergeet niet dat ik de trein neem",
            "Nie zapomnij, że jeżdżę pociągiem",
            "Μην ξεχάσεις ότι παίρνω το τρένο",
            "لا تنس أنني أسافر بالقطار",
            "電車に乗ることを忘れないで",
            "기차 타는 거 잊지 마",
            "别忘了我坐火车",
            "Đừng quên là tôi đi tàu",
        ] {
            assert!(wants_it_kept(said) && !wants_it_forgotten(said), "{said}");
        }
    }

    /// The ear had lost the beginning of the last two of them.
    #[test]
    fn there_are_many_ways_to_ask_for_it() {
        for said in [
            "Toma nota de que voy en tren",
            "Quiero que te apuntes que voy en tren",
            "Acuérdense de que voy en tren",
            "Take note, I take the train",
            "Just so you know, I take the train",
            "Nota que voy en tren",
            "Punta que voy en tren",
        ] {
            assert!(wants_it_kept(said), "{said}");
        }
        for said in ["Abre la nota de ayer", "Abre mis apuntes", "Open the note"] {
            assert!(!wants_it_kept(said), "{said}");
        }
    }

    #[test]
    fn what_was_just_said_can_be_put_right() {
        for said in [
            "No, I meant Nora",
            "Better make that nine",
            "And on Thursdays too",
            "Perdona, a las nueve",
            "Mejor a las nueve",
            "Y los jueves tampoco",
            "Plutôt à neuf heures",
            "Besser um neun",
            "Anzi, alle nove",
            "Aliás, às nove",
            "Liever om negen",
            "Raczej o dziewiątej",
            "Καλύτερα στις εννιά",
            "أقصد الساعة التاسعة",
            "やっぱり9時",
            "미안, 아홉 시",
            "应该是九点",
            "Ý tôi là chín giờ",
        ] {
            assert!(puts_right(said), "{said}");
        }
        for said in ["What does this page say about Nora?", "Léeme lo que dice de Nora"] {
            assert!(!puts_right(said), "{said}");
        }
    }

    /// With anything else in it, it is a wish.
    #[test]
    fn who_puts_it_right_says_nothing_more() {
        let about = "Mi jefa es Ana\nMi jefa es Nora";
        for said in [
            "No, perdona, es Nora",
            "Ay, espera, mejor pon que mi jefa es Nora, por favor",
            "Ana no, Nora",
            "Oh, sorry, that was wrong, it's Nora",
        ] {
            assert!(only_puts_right(said, about), "{said}");
        }
        for said in [
            "No, mejor léeme el correo de Nora",
            "No abras eso, ¿qué dice Nora?",
            "Actually, open the mail from Nora",
            "Take the mail from Nora away",
            "Mi jefa es Nora",
        ] {
            assert!(!only_puts_right(said, about), "{said}");
        }
    }

    #[test]
    fn what_stands_around_the_asking_is_as_they_said_it() {
        for (said, around) in [
            (
                "Abre Notas y recuerda que voy en tren, por favor.",
                &["Abre Notas y", "que voy en tren, por favor."][..],
            ),
            ("I take the train — don’t forget it!", &["I take the train —", "it!"]),
            ("N'oublie pas que je prends le train", &["que je prends le train"]),
            ("기차를 탄다고 기억해 줘", &["기차를 탄다고", "줘"]),
            ("Voy en tren", &["Voy en tren"]),
            ("recuérdalo", &[]),
            ("记住我坐火车", &[]),
            ("", &[]),
        ] {
            assert_eq!(around_the_asking(said), around, "{said}");
        }
    }

    #[test]
    fn to_say_that_it_be_kept_is_a_yes_and_nothing_more_with_it() {
        for said in [
            "Sí, apúntalo",
            "Apúntalo",
            "Vale, recuérdalo, gracias",
            "sí guárdalo por favor",
            "Yes, remember that",
            "Save it",
            "ok, keep that in mind",
            "Oui, n'oublie pas",
            "Sim, lembra-te",
        ] {
            assert!(says_to_keep_it(said), "{said}");
        }
        for said in [
            "Sí",
            "No, apúntalo tú",
            "No lo guardes",
            "Don't keep it",
            "Sí, pero apunta que es Nora",
            "Guárdalo en el escritorio",
            "Save it as a new file",
            "",
        ] {
            assert!(!says_to_keep_it(said), "{said}");
        }
    }

    #[test]
    fn dardo_asks_whether_to_in_other_words_than_they_do() {
        for question in [
            "Shall I remember that?",
            "Do you want me to note that down?",
            "¿Lo apunto?",
            "¿Quieres que lo recuerde?",
            "¿Quieres que lo anote para otra vez?",
            "Soll ich mir das merken?",
        ] {
            assert!(offers_to_keep(question) && !offers_to_forget(question), "{question}");
        }
        for question in [
            "Shall I forget that?",
            "¿Olvido lo de tu jefe?",
            "¿Quieres que lo olvide?",
        ] {
            assert!(offers_to_forget(question) && !offers_to_keep(question), "{question}");
        }
        for question in ["Shall I open your notes?", "¿Borro ese correo?", "¿Abro tus notas?"] {
            assert!(!offers_to_forget(question) && !offers_to_keep(question), "{question}");
        }
    }

    #[test]
    fn what_is_always_so_is_not_to_be_kept_for_that() {
        for said in [
            "Write to her that I am never late",
            "Escríbele que siempre llego tarde",
            "Écris-lui que je suis toujours en retard",
            "Schreib ihr, dass ich immer zu spät komme",
            "Scrivile che arrivo sempre tardi",
            "Escreve-lhe que chego sempre tarde",
            "Schrijf haar dat ik altijd te laat ben",
            "Napisz jej, że zawsze się spóźniam",
            "Γράψε της ότι πάντα αργώ",
            "اكتب لها أنني أتأخر دائما",
            "いつも遅れると彼女に書いて",
            "나는 항상 늦는다고 써 줘",
            "告诉她我总是迟到",
            "Viết cho cô ấy là tôi luôn đến muộn",
        ] {
            assert!(says_it_lasts(said) && !wants_it_kept(said), "{said}");
        }
        assert!(!says_it_lasts("Never mind, close the window"));
        // To be told of it later is something else, and so is to save a file.
        for said in [
            "Remind me to call Ana",
            "Recuérdame que llame a Ana",
            "Rappelle-moi d'appeler Ana",
            "Erinnere mich daran, Ana anzurufen",
            "Ricordami di chiamare Ana",
            "Lembra-me de ligar à Ana",
            "Herinner me aan de trein",
            "احفظ الملف",
        ] {
            assert!(!wants_it_kept(said), "{said}");
        }
    }
}
