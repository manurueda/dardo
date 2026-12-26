//! Whether they said that nothing may begin before they are through: "don't do anything until I tell you", "warte, bis
//! ich fertig bin". A bare "wait" is how people talk, and what waits for something else ("when the meeting is over") is
//! an order like any other.

use std::sync::LazyLock;

use dardo_text::Language;
use dardo_text::answers::ANSWERS;
use dardo_text::text::squash;
use regex::Regex;

use crate::linear::build;
use crate::reading::normalize;
use crate::spoken::plain;

/// What stands for a name in braces.
const NAMES: [(&str, &str); 2] = [
    ("{few}", "[,،]?(?: [^ .!?]+){0,6}?"),
    // Nothing more is said of it. "Espera a que termine la descarga" waits for something else.
    ("{end}", "(?: ?[.,;:!?)]|$)"),
];

/// Patterns, in the order of `Language`. Only the first person is in them, or what leaves it out: it is their end, or a
/// word of theirs, that is waited for.
const WAITS: [&str; 14] = [
    // English
    "(?:wait|hold|hang on|don't|dont|do not|nothing|not|only){few} (?:until|till|til|before|unless) \
     i(?:'m| am|'ve| have|'ll)? (?:[^ .!?]+ )?(?:done|finish|finished|through|ready|say|said|tell|told|give|gave)\\b|\
     wait for (?:my|the|me to) (?:word|go|go-ahead|signal|ok|okay|finish|say)\\b|\
     when i (?:say|give you the|give the) (?:go|so|now|start|word|signal)\\b|\
     let me (?:just )?(?:finish|talk|speak)(?:{end}| (?:first|talking|speaking|my sentence|what i)\\b)|\
     (?:don't|dont|do not) (?:do anything|start|begin) yet\\b",
    // Spanish
    "(?:no|nada|espera|esperate|espere|esperes|aguanta){few} (?:hasta|a|antes de) que (?:yo )?(?:te )?(?:l[oa]s? )?\
     (?:(?:diga|avise|confirme|haya (?:acabado|terminado|dicho)|esté list[oa]|dé (?:la|el|mi))\\b|\
     (?:acabe|termine)(?:{end}| (?:yo|de (?:hablar|decir|explicar|contar|dictar)|y|primero|por favor|porfa)\\b))|\
     cuando (?:yo )?te (?:l[oa] )?(?:diga|avise)(?:{end}| (?:ya|yo|que sí)\\b)|cuando (?:yo )?diga (?:ya|adelante|ahora)\\b|\
     déjame (?:acabar|terminar|hablar)(?:{end}| (?:primero|antes|de hablar|la frase|y)\\b)|\
     espera (?:a )?mi (?:señal|aviso|orden|ok)\\b|no (?:hagas nada|empieces|toques nada) (?:todavía|aún)\\b",
    // French
    "(?:attends|attendez|ne|rien|pas){few} (?:que|jusqu'à ce que|avant que|tant que) (?:j'aie|j'ai|je n'ai pas|je)\
     (?: (?:te|vous|le))*(?: l')? ?(?:fini|terminé|finisse|termine|dise|dis|donne|fasse signe)\\b|\
     quand je (?:te |vous )?(?:le )?(?:dis|dirai)(?:{end}| (?:go|top|vas-y)\\b)|\
     laissez?-moi (?:finir|terminer|parler)(?:{end}| (?:d'abord|de parler|ma phrase|avant|et)\\b)|\
     attends mon (?:signal|feu vert|accord|ok)\\b|ne (?:fais rien|commence pas) (?:encore|pour l'instant)\\b",
    // German
    "(?:warte|warten|wartest|nichts|nicht|erst){few} (?:bis|bevor|ehe|wenn|sobald) ich(?: [^ .!?]+){0,3}? \
     (?:fertig|sage?|sag's|bescheid|ausgeredet|gesagt)\\b|(?:wenn|sobald) ich (?:los|jetzt|go|es) sage?\\b|\
     lass mich (?:(?:erst|zuerst|noch|kurz|bitte) )*(?:ausreden|fertig (?:reden|sprechen)|zu ende)\\b|\
     warte auf mein (?:zeichen|okay|ok|signal|kommando)\\b|mach (?:noch|erst ?mal) nichts\\b",
    // Italian
    "(?:aspetta|aspetti|non|niente|nulla){few} (?:che|finché|fin quando|fino a quando|prima che) (?:io )?(?:non )?\
     (?:(?:te |ti |lo |abbia |ho |l'ho )*(?:finito|terminato|detto|dica|dico|avviso|avvisi)\\b|\
     (?:finisca|termini)(?:{end}| (?:io|di (?:parlare|dire|spiegare)|e)\\b))|\
     quando (?:te )?lo dico\\b|quando dico (?:via|vai|io|ora)\\b|\
     (?:lasciami|fammi) (?:finire|terminare|parlare)(?:{end}| (?:prima|di parlare|la frase|e)\\b)|\
     aspetta il mio (?:segnale|via|via libera|ok)\\b|non (?:fare niente|iniziare|cominciare) (?:ancora|per ora)\\b",
    // Portuguese
    "(?:espera|espere|aguarda|aguarde|não|nada){few} (?:que|até|até que|antes de|antes que|enquanto) eu \
     (?:(?:te|lhe|não|já|o) )*(?:acabar|terminar|acabe|termine|dizer|disser|diga|avisar|avise|falar|mandar|tiver acabado|\
     tiver terminado)\\b|quando eu (?:te |lhe )?(?:disser|avisar|mandar)(?:{end}| (?:já|agora|vai|para)\\b)|\
     (?:deixa|deixe)(?:-me| eu| me) (?:acabar|terminar|falar)(?:{end}| (?:primeiro|de falar|antes|a frase|e)\\b)|\
     (?:espera|aguarda) (?:o|pelo) meu (?:sinal|ok|aviso)\\b|não (?:faças|faça) nada (?:ainda|por agora)\\b",
    // Dutch
    "(?:wacht|wachten|niets|niks|niet|pas){few} (?:tot|totdat|voordat|voor|als|wanneer|zodra) ik(?: [^ .!?]+){0,3}? \
     (?:klaar|zeg|uitgepraat|uitgesproken|gezegd|sein)\\b|als ik (?:nu|go|start) zeg\\b|zodra ik het zeg\\b|\
     laat (?:me|mij) (?:(?:eerst|even) )*(?:uitpraten|uitspreken)\\b|wacht op mijn (?:teken|sein|seintje|ok|woord)\\b|\
     doe nog (?:niets|niks)\\b",
    // Polish
    "(?:czekaj|poczekaj|zaczekaj|nie|nic){few} (?:aż|dopóki|póki|zanim)(?: (?:ja|ci|nie|wszystkiego))* \
     (?:skończę|skończyłem|skończyłam|powiem|dam znać|dokończę)\\b|dopiero,? (?:jak|gdy|kiedy) (?:ci )?(?:powiem|skończę)\\b|\
     (?:jak|gdy|kiedy) powiem (?:już|start|teraz)\\b|(?:daj|pozwól) mi (?:najpierw )?(?:dokończyć|skończyć)\\b|\
     czekaj na mój (?:znak|sygnał)\\b|nic jeszcze nie rób\\b",
    // Greek
    "(?:περίμενε|μη|μην|τίποτα){few} (?:μέχρι|ώσπου|πριν|να|αν δεν)(?: (?:να|σου|το|δεν))* \
     (?:τελειώσω|ολοκληρώσω|πω)\\b|όταν (?:σου )?(?:το )?πω(?:{end}| (?:εγώ|τώρα|πάμε)\\b)|\
     άσε με (?:να )?(?:τελειώσω|ολοκληρώσω|μιλήσω)\\b|περίμενε το (?:σήμα|οκ) μου\\b|μην κάνεις τίποτα ακόμα\\b",
    // Arabic
    "(?:انتظر|استنى|استنا|اصبر|لا|ما|ولا){few} (?:حتى|لحتى|لحد ما|إلى أن|قبل أن|قبل ما|لين) \
     (?:أنتهي|أنهي|أخلص|خلص|أقول|أقولك|قلك|أقلك|أكمل|أعطيك)\\b|(?:لما|عندما|بس) (?:أقول لك|أقولك|أقلك|قلك)\\b|\
     (?:خليني|دعني) (?:أخلص|خلص|أكمل|أنهي|أنتهي)\\b|انتظر (?:إشارتي|إذني)\\b|لا تفعل شيئا (?:بعد|الآن)\\b",
    // Japanese
    "(?:(?:私|僕|俺)が[^。、]{0,8}終わる|(?:^|[。、 ])(?:全部)?終わる|話し終わる|話し終える|話が終わる|言い終わる|言い終える|言う|合図する|\
     合図を出す)まで[^。]{0,14}?(?:待|何も|しない|やらない|動かない|始めない|触らない)|(?:いい|よし|どうぞ)(?:って|と)言ったら|\
     合図(?:した|を出した)ら|最後まで(?:言わせて|話させて|聞いて)|まだ何もしないで",
    // Korean
    "(?:말할|말 ?끝날|말 ?끝낼|말을 마칠|얘기할|이야기할|신호할|하라고 할|(?:내|제)가 (?:[^ ]+ )?(?:끝날|끝낼|마칠)|(?:^|[.,!?] ?)\
     (?:다 )?(?:끝날|끝낼)) ?때까지[^.!?]{0,16}?(?:기다|아무것도|하지 ?마|건드리지|시작하지)|(?:내가|제가) 말하면|\
     (?:시작)?하라고 하면|말 ?(?:다 )?끝나면|끝까지 들어|아직 아무것도 하지 ?마",
    // Chinese
    "等我(?:全部|都|先|把话|把話)?(?:说|說|讲|講)(?:完|好|开始|開始|可以|了|一声|一聲)|\
     (?:别|別|不要|先)[^。!?]{0,12}我(?:还没|還沒)(?:说|說|讲|講)完|\
     我(?:说|說|喊)(?:开始|開始|可以|好了)(?:了)?(?:再|才|你再|的时候|的時候)|等我的?(?:指令|信号|口令|命令|訊號)|\
     (?:先别|先別|先不要)(?:做|动|動|开始|開始)[^。!?]{0,8}等我",
    // Vietnamese
    "(?:đợi|chờ|khoan|đừng|chưa){few} (?:tôi|em|anh|chị|mình) (?:nói xong|nói hết|bảo|xong|ra lệnh|ra hiệu|báo|kêu)\\b|\
     để (?:tôi|em|anh|chị|mình) nói (?:xong|hết)\\b|\
     (?:khi|khi nào|chừng nào) (?:tôi|em|anh|chị|mình) (?:bảo|ra hiệu|hô|nói bắt đầu|nói xong)\\b|\
     đừng làm gì (?:vội|hết)\\b",
];

/// `said`: all that they said in this order.
pub(crate) fn waits_for_their_word(said: &str) -> bool {
    static PLAIN: LazyLock<Regex> = LazyLock::new(|| any(false));
    static MARKED: LazyLock<Regex> = LazyLock::new(|| any(true));
    let said = squash(said);
    PLAIN.is_match(&plain(&said)) || MARKED.is_match(&normalize(&said))
}

/// The patterns of all the languages that need their marks, or of all the others.
fn any(needs_marks: bool) -> Regex {
    let row = |language| ANSWERS.iter().find(|row| row.language == language);
    let all = Language::ALL.into_iter().zip(WAITS);
    let all = all.filter(|(language, _)| row(*language).is_some_and(|row| row.needs_marks) == needs_marks);
    let patterns = all.map(|(language, pattern)| {
        let pattern = match needs_marks {
            true => normalize(pattern),
            false => plain(pattern),
        };
        // Where the words run on there is no edge between them.
        match row(language).is_some_and(|row| row.runs_on) {
            true => format!("(?:{pattern})"),
            false => format!(r"\b(?:{pattern})"),
        }
    });
    let any = patterns.collect::<Vec<_>>().join("|");
    let named = |any: String, (name, stands_for): (&str, &str)| any.replace(name, stands_for);
    build(&NAMES.into_iter().fold(any, named))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What says it, and what only sounds like it.
    const SAID: [([&str; 3], [&str; 2]); 14] = [
        (
            [
                "Don't do anything until I tell you. Open the mail.",
                "Wait until I'm done, there is more.",
                "Nothing yet, let me finish first.",
            ],
            [
                "Wait, no, open the other one.",
                "Wait until the train is here and then write to Theo.",
            ],
        ),
        (
            [
                "No hagas nada hasta que acabe.",
                "Espera a que termine, que hay más.",
                "Abre el correo cuando yo te diga.",
            ],
            [
                "Espera, y también la de ayer.",
                "Cuando acabe la reunión ábreme el correo.",
            ],
        ),
        (
            [
                "Attends que j'aie fini.",
                "Ne fais rien avant que je te le dise.",
                "Laisse-moi finir, il y en a d'autres.",
            ],
            [
                "Attends, non, ouvre l'autre.",
                "Quand la réunion est finie, ouvre le mail.",
            ],
        ),
        (
            [
                "Warte, bis ich fertig bin.",
                "Mach nichts, bevor ich es sage.",
                "Lass mich erst ausreden.",
            ],
            [
                "Warte, nein, mach die andere auf.",
                "Wenn der Zug da ist, schreib Theo.",
            ],
        ),
        (
            [
                "Aspetta che abbia finito.",
                "Non fare niente finché non te lo dico.",
                "Lasciami finire, c'è dell'altro.",
            ],
            [
                "Aspetta, no, apri quell'altra.",
                "Quando finisce la riunione apri la posta.",
            ],
        ),
        (
            [
                "Espera até eu acabar.",
                "Não faças nada até eu dizer.",
                "Deixa-me terminar primeiro.",
            ],
            ["Espera, não, abre a outra.", "Quando a reunião acabar, abre o mail."],
        ),
        (
            [
                "Wacht tot ik klaar ben.",
                "Doe niets totdat ik het zeg.",
                "Laat me eerst uitpraten.",
            ],
            [
                "Wacht, nee, open die andere.",
                "Als de vergadering klaar is, open de mail.",
            ],
        ),
        (
            [
                "Poczekaj, aż skończę.",
                "Nic nie rób, dopóki nie powiem.",
                "Daj mi najpierw dokończyć.",
            ],
            ["Czekaj, nie, otwórz tę drugą.", "Jak skończy się film, otwórz pocztę."],
        ),
        (
            [
                "Περίμενε να τελειώσω.",
                "Μην κάνεις τίποτα μέχρι να σου πω.",
                "Άσε με να ολοκληρώσω πρώτα.",
            ],
            [
                "Περίμενε, όχι, άνοιξε το άλλο.",
                "Όταν τελειώσει η συνάντηση άνοιξε το mail.",
            ],
        ),
        (
            ["انتظر حتى أنتهي", "لا تفعل شيئا حتى أقول لك", "خليني أخلص الأول"],
            ["انتظر، لا، افتح الثانية", "لما يخلص الاجتماع افتح البريد"],
        ),
        (
            [
                "私が話し終わるまで待って。",
                "いいって言うまで何もしないで。",
                "最後まで言わせて。",
            ],
            [
                "ちょっと待って、違う、もう一つのほうを開いて。",
                "会議が終わったらメールを開いて。",
            ],
        ),
        (
            [
                "내가 말할 때까지 기다려.",
                "말 끝날 때까지 아무것도 하지 마.",
                "하라고 하면 그때 시작해.",
            ],
            ["잠깐, 아니, 다른 거 열어.", "회의 끝나면 메일 열어 줘."],
        ),
        (
            ["等我说完再开始。", "先别动，等我说可以。", "別急，我還沒說完。"],
            ["等一下，不对，打开另一个。", "等会议结束了打开邮件。"],
        ),
        (
            [
                "Đợi tôi nói xong đã.",
                "Đừng làm gì cho đến khi tôi bảo.",
                "Để anh nói hết đã.",
            ],
            ["Đợi chút, không, mở cái kia.", "Khi nào họp xong thì mở mail."],
        ),
    ];

    #[test]
    fn who_wants_to_be_heard_to_the_end_says_so_in_every_language() {
        for (says, sounds) in SAID {
            for said in says {
                assert!(waits_for_their_word(said), "{said}");
            }
            for said in sounds {
                assert!(!waits_for_their_word(said), "{said}");
            }
        }
    }

    #[test]
    fn a_wait_for_something_else_is_none_and_nor_is_a_breath() {
        for said in [
            "Hold on.",
            "Un momento, a ver.",
            "Espera a que termine la descarga y ábrela.",
            "Play some jazz until I'm home.",
            "When I say mail, open the calendar.",
            "Attends que le train arrive.",
            "Turn on do not disturb until lunch.",
            "",
            "…",
        ] {
            assert!(!waits_for_their_word(said), "{said}");
        }
        assert!(waits_for_their_word("Start the timer when I say go."));
        assert!(waits_for_their_word("Fang nicht an,  bevor ICH fertig bin!"));
    }
}
