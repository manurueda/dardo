//! What people say when something holds for some time only, in the languages that Dardo hears. A card with a last day is
//! told to no model after it, so nobody but them may set one.

use std::sync::LazyLock;

use dardo_text::pattern::Pattern;

use super::ways::{is_in, one_of};

/// As [`Language::ALL`](dardo_text::Language::ALL) has them. First, whether there is a space between its words.
const ENDS: [(bool, &str); 14] = [
    (
        true,
        "until|till?|today|tonight|tomorrow|(?:day|week|month|year)s?|weekend|for the (?:moment|time being)|temporar{any}",
    ),
    (
        true,
        "hasta|hoy|mañana|días?|semanas?|(?:este|un|próximo|fin de) mes|meses|años?|finde|de momento|\
         por (?:ahora|el momento)|temporal{any}",
    ),
    (
        true,
        "jusqu{any}|aujourd'hui|demain|jours?|semaines?|mois|ans|année|pour l'instant|temporaire{any}|provisoire{any}",
    ),
    (
        true,
        "bis|heute|morgen|tage?n?|wochen?|wochenende|monate?n?|jahre?n?|vorerst|vorübergehend{any}",
    ),
    (
        true,
        "fino|finché|oggi|domani|giorn[oi]|settiman[ae]|mes[ei]|ann[oi]|per (?:ora|il momento)|temporane{any}",
    ),
    (
        true,
        "até|hoje|amanhã|dias?|semanas?|(?:este|um|próximo|do) mês|meses|anos?|por (?:agora|enquanto)|temporári{any}",
    ),
    (
        true,
        "tot|vandaag|morgen|dag|dagen|week|weken|weekend|maand|maanden|jaar|jaren|voorlopig|tijdelijk{any}",
    ),
    (
        true,
        "aż do|do (?:końca|[0-9]{any}|poniedziałku|wtorku|środy|czwartku|piątku|soboty|niedzieli|jutra)|dziś|dzisiaj|\
         jutr[oa]|dni|dzień|tygod{any}|miesią{any}|miesięcy|rok{any}|na razie|tymczasow{any}",
    ),
    (
        true,
        "μέχρι|έως|σήμερα|αύριο|μέρ{any}|ημέρ{any}|εβδομάδ{any}|μήν{any}|χρόν{any}|έτος|προς το παρόν|προσωριν{any}",
    ),
    (false, "حتى|لغاية|اليوم|غدا|أسبوع|اسبوع|شهر|سنة|أيام|ايام|مؤقت"),
    (
        false,
        "まで|今日|明日|今週|来週|今月|来月|今年|来年|日間|週間|[かヶカ]月|しばらく|当面|一時",
    ),
    (
        false,
        "까지|오늘|내일|이번 ?주|다음 ?주|주일|주간|일간|동안|이번 ?달|다음 ?달|개월|올해|내년|당분간|임시",
    ),
    (
        false,
        "直到|到[^ ]{0,8}(?:为止|為止|[日号號月年]|周|週|星期|礼拜|禮拜|底)|今天|明天|今晚|[这這本下](?:个|個)?(?:周|週|星期|月)|\
         今年|明年|[几幾两兩0-9一二三四五六七八九十]+ ?(?:天|周|週|个月|個月|年)|暂时|暫時|期间|期間",
    ),
    (
        true,
        "đến (?:hết|khi|ngày|thứ|tháng|cuối|chủ)|cho (?:đến|tới)|hôm nay|ngày mai|(?:tuần|tháng|năm) (?:này|sau|tới)|\
         [0-9]+ (?:ngày|tuần|tháng|năm)|tạm thời",
    ),
];

/// "Until Friday", "this week". What a day or a page says is none of it.
pub fn says_when_it_ends(said: &str) -> bool {
    static SAYS: LazyLock<Pattern> = LazyLock::new(|| one_of(&ENDS));
    is_in(&SAYS, said)
}

#[cfg(test)]
mod tests {
    use dardo_text::Language;

    use super::*;

    /// With an end, and without one.
    const SAID: [[&str; 2]; 14] = [
        [
            "Remember that I am in Lisbon until Friday",
            "Remember that Marta is my partner at the studio, by WhatsApp",
        ],
        [
            "Recuerda que estoy en Lisboa hasta el viernes",
            "Recuerda que Marta es mi socia, por WhatsApp",
        ],
        [
            "Souviens-toi que je suis à Lisbonne jusqu'à vendredi",
            "Souviens-toi que Marta est mon associée",
        ],
        [
            "Merk dir, dass ich bis Freitag in Lissabon bin",
            "Merk dir, dass Marta meine Partnerin ist",
        ],
        [
            "Ricorda che sono a Lisbona fino a venerdì",
            "Ricorda che Marta è la mia socia",
        ],
        [
            "Lembra-te de que estou em Lisboa até sexta",
            "Lembra-te de que a Marta é minha sócia",
        ],
        [
            "Onthoud dat ik tot vrijdag in Lissabon ben",
            "Onthoud dat Marta mijn partner is",
        ],
        [
            "Zapamiętaj, że jestem w Lizbonie do piątku",
            "Zapamiętaj, że Marta to moja wspólniczka, piszę do Marty",
        ],
        [
            "Θυμήσου ότι είμαι στη Λισαβόνα μέχρι την Παρασκευή",
            "Θυμήσου ότι η Μάρτα είναι συνέταιρός μου",
        ],
        ["تذكر أنني في لشبونة حتى الجمعة", "تذكر أن مارتا شريكتي"],
        [
            "金曜日までリスボンにいると覚えておいて",
            "マルタは私のパートナーだと覚えておいて",
        ],
        ["금요일까지 리스본에 있다고 기억해", "마르타는 내 동업자라고 기억해"],
        ["记住我在里斯本待到星期五", "记住玛尔塔是我的合伙人"],
        [
            "Hãy nhớ rằng tôi ở Lisbon đến thứ sáu",
            "Hãy nhớ rằng Marta là đối tác của tôi",
        ],
    ];

    #[test]
    fn each_language_can_say_when_it_ends() {
        for (language, [ends, stays]) in Language::ALL.into_iter().zip(SAID) {
            assert!(says_when_it_ends(ends), "{language:?}: {ends}");
            assert!(!says_when_it_ends(stays), "{language:?}: {stays}");
        }
    }

    #[test]
    fn it_can_be_said_without_a_day() {
        for said in [
            "She is on leave this week",
            "Marta está de vacaciones dos semanas",
            "De momento trabajo desde casa",
            "Only for today",
        ] {
            assert!(says_when_it_ends(said), "{said}");
        }
    }
}
