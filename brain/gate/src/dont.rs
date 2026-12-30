//! "Run the tests, but don't push": the command whose own word is that verb waits for them, and no other does.
//!
//! English says the verb as the command does, and the other languages borrow it: "don't rebase", "no hagas push", "nicht
//! pushen". For some words of commands they have one of their own as well: "no lo subas" is `git push`.

use std::collections::HashSet;
use std::iter::once;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::asked_for::questions_in;
use crate::deny::normalize_for_deny;
use crate::early::{Early, of_words};
use crate::everyday::takes_names;
use crate::linear::build;
use crate::question::short;
use crate::reading::normalize;
use crate::removes::{before, commands};
use crate::spoken::plain;
use crate::typed_line::is_a_sentence;

/// Words of commands, and how they are said where nobody borrows them: as a word, and in the languages that put nothing
/// between two. What is published may be deployed for that.
const SAID_AS: &[(&[&str], &str, &str)] = &[
    (
        &["push", "upload"],
        concat!(
            r"sub(?:ir|o|as|a|an|e|es|imos|iendo)(?:me|nos)?(?:l[oae]s?)?|sobe|empuj\w+|pouss\w+|hoch(?:lad\w+|zuladen)?|",
            r"caric\w+|wypych\w+|wypchn\w+|wrzuć\w*|ανεβα\w+|(?:ال|[تاب])?رفع\w*|đẩy|tải",
        ),
        "推送|推|上传|上傳|プッシュ|アップロード|アップ|上げ|푸시|푸쉬|올리|올려|업로드",
    ),
    (
        &["commit"],
        r"(?:za|s)?[ck]omm?it\w*|eincheck\w*|einzuchecken|(?:ال)?كوميت",
        "提交|コミット|커밋",
    ),
    (
        &["publish", "release", "deploy"],
        concat!(
            r"releas\w*|publi(?:car\w*|co|ques?|quen|cas?|cal[oae]s?|quel[oae]s?|cando\w*|er|ez|es?|ons)|",
            r"publi(?:k|sh|zier|cer)\w*|pubblic\w+|opublikuj\w*|veröffentlich\w*|δημοσιευ\w+|(?:ال|[تاب])?نشر\w*|xuất|phát",
        ),
        "发布|發佈|發布|公开|公開|上线|上線|リリース|パブリッシュ|게시|공개|배포|출시|릴리스|릴리즈|퍼블리시",
    ),
    (
        &["deploy"],
        concat!(
            r"desplieg\w+|despleg\w+|deplo[iy]\w*|implant\w+|bereitstell\w*|bereitzustellen|ausroll\w*|auszurollen|",
            r"distribui\w+|rilasci\w+|uitrol\w*|wdraż\w+|wdroż\w*|wdróż\w*|triển",
        ),
        "部署|デプロイ|디플로이",
    ),
    (
        &["merge"],
        concat!(
            r"fusion\w*|mezcl\w+|mescl\w+|zusammenführ\w*|zusammenzuführen|unir\w+|unisc\w+|samenvoeg\w*|",
            r"scal(?:a?j\w*|ać|ić)?|zmerg\w*|συγχωνευ\w+|(?:ال|[تاب])?دمج\w*|gộp|hợp",
        ),
        "合并|合併|マージ|머지|병합",
    ),
    (
        &["apply"],
        concat!(
            r"appl(?:ies|ied)|appliqu\w+|applic(?:ar\w*|hi\w*|a)|aplic(?:ar\w*|o|as?|al[oae]s?|ando\w*)|apliqu\w+|anwend\w*|",
            r"anzuwenden|toepas\w*|zastosuj\w*|zastosowa\w*|εφαρμο\w+|[تاب]?طبق\w*|áp",
        ),
        "应用|應用|適用|적용",
    ),
    (
        &["down"],
        concat!(
            r"shutdown|tir(?:es|ar|o|arl[oae]s?|al[oae]s?)|tumb\w+|baj(?:es|ar|arl[oae]s?|al[oae]s?)|apag\w+|derrub\w+|",
            r"deslig\w+|arret\w+|etein\w+|herunterfahr\w*|herunterzufahren|abschalt\w*|abzuschalten|spegn\w+|afsluit\w*|",
            r"wyłącz\w*|κατεβα\w+|توقف\w*|اوقف\w*|tắt",
        ),
        "停掉|关闭|關閉|关掉|落と|止め|停止|내리|내려|끄",
    ),
    (
        &["install"],
        r"(?:za|do)?instal\w*|εγκατ\w+|[تاب]?ثبت\w*|تثبيت\w*|cài",
        "安装|安裝|インストール|설치|인스톨",
    ),
];

/// "Not", right before what they do not want: in English and in Spanish.
const NOT: &str = "don't|dont|never|without|not|nor|shouldn't|mustn't|can't|cannot|cant|avoid|but|except|\
                   no|sin|ni|nunca|jamás|tampoco|ningún|ninguna|nada|evita|evitar|evites|menos|excepto|salvo";
/// The same in the other languages. There more can stand between the two.
const NOT_BEFORE: &str = "ne|n|pas|sans|jamais|aucun|aucune|nicht|nichts|ohne|kein|keine|keinen|keinem|nie|niemals|\
                          niet|niets|zonder|geen|nooit|non|senza|mai|niente|nessun|não|nem|sem|bez|ani|nigdy|żadnego|\
                          żadnych|μην|μη|δεν|χωρίς|ούτε|μήτε|ποτέ|όχι|لا|ولا|بدون|دون|بلا|لن|لم|đừng|không|chưa|khỏi|안|\
                          不要|不用|不必|不|别|別|勿|没|沒|无需|無需|禁止";
/// And in those that say it behind the verb: "push het niet", "プッシュしないで".
const NOT_BEHIND: &str = "pas|jamais|nicht|nichts|nie|niemals|niet|niets|nooit|ない|ません|せず|なし|やめ|禁止|\
                          하지|하지는|하지도|하지마|하지말고|지|지는|지도|지마|지말고|없이|말고|마세요|안";
/// "Without" and "before" in these, as [`plain`] text.
const WITHOUT: &str = "ohne|sans|senza|sem|zonder|bez|χωρις|بدون|دون|بلا";
const BEFORE: &str = "vor|bevor|avant|prima|antes|voor|voordat|przed|zanim|πριν|قبل|truoc";
/// "Don't forget to push" is an order to do it.
const FORGETS: &str = "hésite|hésitez|zögere|esitare|hesite|hesites|vergiss|vergesst|vergessen|oublie|oublies|oubliez|\
                       dimenticare|dimenticarti|dimenticate|scordare|scordarti|esqueça|esqueças|esquecer|vergeet|\
                       vergeten|zapomnij|zapominaj|ξεχάσεις|ξεχνάς|تنس|تنسى|quên|忘|잊지";
/// With one of these beside a "not" it is none to the command: "the push does not work", "not only commit".
const TOLD: &str = "geht|ging|klappt|klappte|geklappt|läuft|lief|gelaufen|funktioniert|funktionierte|marche|marchait|\
                    fonctionne|passe|werkt|werkte|gewerkt|lukt|lukte|gelukt|gaat|działa|działał|działało|funziona|\
                    funzionava|funciona|funcionou|δουλεύει|λειτουργεί|يعمل|تعمل|ينجح|でき|動|通|されて|前に|가|이|전에|\
                    only|solo|solamente|nur|bloß|seulement|soltanto|só|somente|apenas|alleen|tylko|μόνο|chỉ|只";
/// What may stand between a "not" and its verb, and before an order: "don't you git push", "no me hagas ningún push",
/// "ok, now push it".
const BESIDE: &str = "a|again|ahead|all|alright|also|an|and|any|anything|anyway|be|been|being|bring|bringing|by|can|\
                      circumstances|create|creating|dare|do|doing|either|even|ever|everything|execute|fine|for|from|\
                      get|getting|go|going|great|have|having|it|its|just|let's|make|making|may|mistake|more|must|my|\
                      need|new|now|ok|okay|on|one|or|our|own|perfect|please|pull|pulling|put|putting|right|run|running|\
                      should|shut|shutting|so|start|starting|sure|take|taking|tear|tearing|that|the|them|then|these|\
                      this|those|to|trigger|triggering|try|trying|under|us|use|using|want|well|yeah|yep|yes|yet|you|\
                      your|\
                      ahora|algo|aún|bajo|caso|claro|concepto|corras|correr|dale|de|del|ejecuta|ejecutar|ejecutes|el|\
                      en|entonces|eso|esto|falta|favor|hace|hacer|haciendo|haga|hagáis|hagas|hago|haya|haz|hazme|\
                      intentes|la|lances|lanza|lanzar|las|le|les|lo|los|luego|más|me|mi|momento|necesito|nada|nos|o|\
                      ocurra|otro|otra|por|puedas|puedes|pues|que|quieras|quiero|se|sí|su|te|tengas|todavía|todo|tu|un|\
                      una|vale|vaya|vayas|venga|y|ya|\
                      rien|nulla|nic|να|ja|jetzt|dann|bitte|doch|du|kannst|mach|mal|es|oui|maintenant|alors|peux|fais|\
                      vas|ora|puoi|di|fare|fai|allora|sim|agora|pode|podes|faz|fazer|então|nu|dan|je|mag|doe|tak|teraz|\
                      możesz|zrób|ναι|τώρα|κάνε|μπορείς|نعم|الان|giờ|đi|hãy|好|好的|现在|可以|はい|네|이제";
/// Here one thing ends and another begins. After the first of them the "not" of before does not count any more.
const BUT: &str = "but|then|pero|sino|luego|aber|sondern|ma|però|porém|maar|ale|lecz|αλλά|لكن|ولكن|nhưng|但|但是|지만";
const AND: &str = "and|y|und|et|e|en|i|oraz|και|و|và|和|并|並|하고|고|して";
/// "The push failed" is no order, and "do the push" is one.
const ARTICLES: &str = "the|a|an|my|our|your|this|that|el|la|un|una|los|las|mi|tu|su|der|die|das|den|dem|ein|eine|einen|\
                        le|les|une|il|gli|os|as|de|het|een";
const DOES: &str = "do|make|run|create|start|trigger|execute|haz|hazme|hagas|hacer|ejecuta|lanza|mach|fais|fai|fare|faz|\
                    fazer|doe|zrób|κάνε";
/// "Ya lo subo yo": they do it themselves.
const MINE: &str = "subo|publico|despliego|fusiono|mezclo|aplico|instalo|tiro|tumbo|apago";
/// These only show something.
const SHOWS: &str = "diff|get|help|info|list|log|logs|open|search|show|status|version|view";

/// More of them where the verb can be any, in English and in Spanish.
const NOTHING: &str = "nothing|none|neither|nobody|ninguno|nadie";
/// The same in Korean, at the end of the verb.
const NOT_KOREAN: &str = "하지|지마|지말고|말고|마세요";
/// Before one of these nothing is taken back: "open it without asking me". Those of [`WITHOUT`] are, too.
const ONLY_AHEAD: &str = "without|except|sin|excepto|salvo";
/// With a "not" these make an order, too.
const FORGETS_HERE: &str = "forget|hesitate|olvida|olvidar|olvidarte|olvide|olvideis|olviden|olvides|dudeis|dudes";
/// "Don't push": behind the others the next verb can be one of theirs as well, as in "everything but push and open it".
const ORDERS_NOT: &str = "don't|dont|no|tampoco";
/// What harms nobody, as an order of English or Spanish says it. Behind a "no" that would be "abras".
const HARMLESS: &str = "find|look|open|play|read|search|show|\
                        abre|abrela|abrelo|avisame|busca|buscala|buscalo|cuentame|dime|ensena|ensename|ensenamelo|\
                        lee|leela|leelo|leeme|leemelo|mira|mirala|miralo|muestra|muestrame|muestramelo";
/// What people call a request to merge something.
const REQUEST: &str = "pr|prs|mr|mrs|request|requests";
/// How they say to make one, as [`plain`] text, where [`DOES`] has it not.
const OPENS: &str = "abra|abras|abre|abrir|crea|crear|crees|file|filing|manda|mandar|mandes|open|opening|raise|raising|\
                     send|sending|submit|submitting";
/// The word of a command that makes one.
const PR: &str = "pr";
/// Behind "don't send it," these go on with it.
const OR: &str = "or|nor|ni|o|u|oder|noch|ou|of|lub|czy|ani";
/// Where they say one of these, "no Finder" is "in the Finder".
const PORTUGUESE: &str = "ao|aos|depois|isso|nao|quando|uma|voce";
/// So many words can be from a "not" to its verb, that one with them.
const NEAR: usize = 5;
/// So much of what they said stands in a question.
const MOST_SAID: usize = 60;

/// Options with a value of its own behind them, and what stands before the name of a folder.
const WITH_A_VALUE: &str = "-C|-c|-F|-f|-p|-n|-H|-R|-w|-a|--app|--cluster|--config|--context|--cwd|--dir|--env-file|\
                            --file|--filter|--git-dir|--namespace|--prefix|--profile|--project|--project-name|--region|\
                            --repo|--work-tree|--workspace|workspace";
/// Behind these stands what is done: `gh pr merge`, `docker compose down`.
const PARTS: &str = "app|cloudformation|compose|container|db|dlx|exec|functions|git|hosting|image|migrate|mr|npm|nuget|\
                     package|pages|pip|pr|project|pub|release|service|services|stack|task|tool|twine|worker|xtask";
/// They do all that stands behind them: `make clean deploy`.
const MAKES: &str = "ant|cap|fab|gradle|gradlew|invoke|just|make|mvn|mvnw|nx|rake|task|turbo";
/// They find the program that stands behind them.
const FINDS: &str = "bunx|npx|pnpx|uvx";
/// So begins what somebody reads there, and no command.
const READ: &str = "please|now|and|ok|also|so|dont|not|never|no|you|haz|por|ahora|luego|ya|sin|vale";
/// Of `git push`: whatever comes there goes online.
const HOSTS: &str = "dokku|heroku";
/// `vercel` puts a folder online. With one of these it does something else, or says so itself.
const VERCEL: &str = "alias|blob|build|certs|deploy|dev|dns|domains|env|git|help|init|inspect|install|integration|link|\
                      list|login|logout|logs|ls|project|projects|pull|remove|rm|switch|target|teams|telemetry|whoami";
const ONLY_TELLS: &str = "--help|--version|-h|-v";
/// On a button: something is done already, or it is the name of a thing, as "Deployments".
const NO_VERB: [&str; 5] = ["ado", "ed", "ido", "ment", "s"];

/// The lists of above as [`plain`] text.
struct Words {
    not: HashSet<String>,
    before: HashSet<String>,
    behind: HashSet<String>,
    forgets: HashSet<String>,
    told: HashSet<String>,
    beside: HashSet<String>,
    but: HashSet<String>,
    /// All that ends one thing.
    ends: HashSet<String>,
    articles: HashSet<String>,
    does: HashSet<String>,
    mine: HashSet<String>,
    said_as: Vec<Regex>,
    /// What to look for in a text that puts nothing between its words.
    known: Regex,
}

static WORDS: LazyLock<Words> = LazyLock::new(|| {
    let all = |words: &str| plain(words).split('|').map(str::to_owned).collect::<HashSet<_>>();
    let mut known: Vec<String> = SAID_AS.iter().flat_map(|(_, _, inside)| all(inside)).collect();
    let lists = [NOT_BEFORE, NOT_BEHIND, FORGETS, TOLD, BESIDE, BUT, AND].map(all);
    known.extend(lists.into_iter().flatten().filter(|word| word.contains(is_han_or_kana)));
    // Of two that begin alike the longer one.
    known.sort_by_key(|word| std::cmp::Reverse(word.len()));
    Words {
        not: all(NOT),
        before: all(NOT_BEFORE),
        behind: all(NOT_BEHIND),
        forgets: all(FORGETS),
        told: all(TOLD),
        beside: all(BESIDE),
        but: all(BUT),
        ends: &all(BUT) | &all(AND),
        articles: all(ARTICLES),
        does: all(DOES),
        mine: all(MINE),
        said_as: SAID_AS
            .iter()
            .map(|(_, alone, inside)| build(&plain(&format!("^(?:{alone}|{inside})$"))))
            .collect(),
        known: build(&format!("[a-z]+|{}", known.join("|"))),
    }
});

/// A command that they said not to run: its own words for it, and how they said so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unwanted {
    pub words: Vec<String>,
    pub said: String,
}

/// What they said for and against commands, the last of it last. Nothing before they say the first "not".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Donts(Vec<Step>);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// All of one time that they spoke. `lets`: what they want in it takes a "not" of before back.
    Said { words: String, lets: bool },
    /// They said yes to a command with this word.
    LetGo(String),
    /// They said yes to these words of the model. Empty: nobody knows them.
    Yes(String),
}

impl Donts {
    pub(crate) fn hear(&mut self, words: &str, lets: bool) {
        let has_a_not = |clause: &Clause| clause.words.iter().any(|(_, word)| is_a_not(word));
        if !self.0.is_empty() || Clause::all(words).iter().any(has_a_not) {
            let words = words.to_owned();
            self.0.push(Step::Said { words, lets });
        }
    }

    /// They said that of something else. It takes nothing back of what they said here.
    pub(crate) fn add(&mut self, more: Donts) {
        for step in more.0 {
            if let Step::Said { words, .. } = step {
                self.hear(&words, false);
            }
        }
    }

    /// They said yes to a command with these [words](Unwanted::words).
    pub(crate) fn let_go(&mut self, words: &[String]) {
        if !self.0.is_empty() {
            self.0.extend(words.iter().cloned().map(Step::LetGo));
        }
    }

    /// The last that they said is a yes.
    pub(crate) fn agree(&mut self) {
        if !self.0.is_empty() {
            self.0.push(Step::Yes(String::new()));
        }
    }

    /// The model had `told` them this right before that yes.
    pub(crate) fn agree_to(&mut self, told: &str) {
        if let Some(Step::Yes(to)) = self.0.last_mut() {
            told.clone_into(to);
        }
    }

    /// What this line runs in a terminal though they said not to.
    pub(crate) fn against(&self, line: &str) -> Option<Unwanted> {
        self.against_any(|| own_words(line))
    }

    /// What the button or the command of a menu with this name does though they said not to.
    pub(crate) fn against_pressing(&self, name: &str) -> Option<Unwanted> {
        self.against_any(|| on_a_button(name))
    }

    fn against_any(&self, all: impl FnOnce() -> Vec<Own>) -> Option<Unwanted> {
        if self.0.is_empty() {
            return None;
        }
        let refused = |own: Own| self.no_to(&own).map(|said| (own.word, said));
        let (words, said): (Vec<_>, Vec<_>) = all().into_iter().filter_map(refused).unzip();
        let said = said.into_iter().next()?;
        Some(Unwanted { words, said })
    }

    /// How they said not to do it, if that is the last that they said of it.
    fn no_to(&self, own: &Own) -> Option<String> {
        let mut no = None;
        for step in &self.0 {
            match step {
                Step::Said { words, lets } => {
                    let clauses = Clause::all(words);
                    let mut says = clauses.iter().filter_map(|clause| clause.says(own)).peekable();
                    let wants = *lets && says.peek().is_some();
                    // "Don't deploy to production, deploy to staging": which of the two this is only they know.
                    let not = says.find_map(|says| match says {
                        Says::Not(how) => Some(how),
                        Says::Do => None,
                    });
                    if not.is_some() || wants {
                        no = not;
                    }
                }
                Step::LetGo(word) if *word == own.word => no = None,
                Step::Yes(told) if told.is_empty() || offers(told, own) => no = None,
                Step::LetGo(_) | Step::Yes(_) => {}
            }
        }
        no
    }
}

/// "The tests pass. Shall I push?"
fn offers(told: &str, own: &Own) -> bool {
    let told = normalize(told);
    questions_in(&told).flat_map(Clause::all).any(|clause| {
        let is_named = clause.words.iter().any(|(_, word)| own.is_said(word));
        is_named && !matches!(clause.says(own), Some(Says::Not(_)))
    })
}

/// A word that says what a command does, as `push` of `git push`, and all that stand with it.
struct Own {
    word: String,
    beside: Vec<String>,
}

impl Own {
    /// That a command asks for a merge.
    fn a_pr() -> Own {
        let beside = OPENS.split('|').chain(["draft", "merge"]);
        Own {
            word: PR.into(),
            beside: beside.map(str::to_owned).collect(),
        }
    }

    /// It is one of those that the languages have a word for.
    fn is_known(&self) -> bool {
        self.word == PR || SAID_AS.iter().any(|(words, ..)| words.contains(&&*self.word))
    }

    /// Whether `said`, a word of theirs, means this one.
    fn is_said(&self, said: &str) -> bool {
        let mut rows = SAID_AS.iter().zip(&WORDS.said_as);
        let is_request = self.word == PR && is_one(REQUEST, said);
        is_request
            || is_form(&self.word, said)
            || rows.any(|((words, ..), row)| words.contains(&&*self.word) && row.is_match(said))
    }
}

/// These of each command that a shell runs of this line. A sentence for a program there runs none.
fn own_words(line: &str) -> Vec<Own> {
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| build(&format!("(?i)^{}", before())));
    if is_a_sentence(line) {
        return vec![];
    }
    let all = commands(&normalize_for_deny(line));
    all.iter()
        .flat_map(|command| of_command(&BEFORE.replace(command, "")))
        .collect()
}

fn of_command(command: &str) -> Vec<Own> {
    let words = without_options(command);
    let words = match &words[..] {
        [finds, rest @ ..] if is_one(FINDS, finds) => rest,
        all => all,
    };
    let Some((program, rest)) = words.split_first() else {
        return vec![];
    };
    let name = program.rsplit('/').next().unwrap_or_default();
    if takes_names(name) || is_one(READ, name) {
        return vec![];
    }
    let does = match rest {
        _ if is_one(MAKES, name) => rest,
        ["workflow", "run", _, ..] => &rest[2..3],
        ["run", _, ..] => &rest[1..2],
        // `gh release create` releases, `gh release list` shows, and `gh pr merge` is no "PR".
        [part, does, ..] if name != "git" && is_one(PARTS, part) => match is_a_verb(part) || *part == "migrate" {
            _ if is_one(SHOWS, does) => &rest[..0],
            true => &rest[..2],
            false => &rest[1..2],
        },
        _ => &rest[..rest.len().min(1)],
    };
    let is_file = |word: &str| word.contains(['.', '/']);
    let parts = |word: &str| {
        // Of the name of a file only what is no word of every day.
        let counts = |part: &String| !is_file(word) || part.len() > 2 && !WORDS.beside.contains(part);
        let all = word.split([':', '_', '-', '.', '/']).map(str::to_lowercase);
        all.filter(counts).collect::<Vec<_>>()
    };
    // `npm run pre-commit` only checks.
    let only_checks = |word: &str| {
        let checked = word
            .strip_prefix("pre")
            .map(|it| it.trim_start_matches([':', '_', '-']));
        checked.is_some_and(is_a_verb)
    };
    let does = does
        .iter()
        .filter(|word| !only_checks(word))
        .flat_map(|word| parts(word));
    // `./deploy.sh` says it in its name.
    let script = parts(name)
        .into_iter()
        .filter(|part| is_file(program) && is_a_verb(part));
    // "Don't force push" is `git push -f`.
    let options = command.split(' ').filter(|word| word.starts_with('-'));
    let forces = |option: &str| name == "git" && option == "-f";
    let options = options.flat_map(|option| if forces(option) { "force" } else { option }.split('-'));
    let beside: Vec<String> = words.iter().copied().chain(options).map(str::to_lowercase).collect();
    let force = beside.iter().filter(|word| *word == "force").take(1).cloned();
    let as_said = |word: String| match &*word {
        "" => vec![],
        "add" if name == "git" => vec![],
        "add" => vec![word, "install".into()],
        "i" => vec!["install".into()],
        _ => vec![word],
    };
    let unsaid = deploys(command, name, rest).then(|| "deploy".to_owned());
    let all = does.chain(script).chain(force).flat_map(as_said).chain(unsaid);
    let opens = match rest {
        ["pr" | "mr", does, ..] => is_one("gh|glab", name) && is_one("create|new", does),
        ["pull-request", ..] => name == "hub",
        _ => false,
    };
    let own = |word| Own {
        word,
        beside: beside.clone(),
    };
    all.map(own).chain(opens.then(Own::a_pr)).collect()
}

/// It puts something online, and none of its words says so.
fn deploys(command: &str, name: &str, rest: &[&str]) -> bool {
    let has = |all: &str| command.split(' ').any(|word| is_one(all, word));
    match (name, rest) {
        ("git", ["push", ..]) => has(HOSTS),
        ("kubectl", ["apply", ..]) => true,
        (_, ["dlx" | "exec", program, rest @ ..]) => deploys(command, program, rest),
        // `npx vercel@latest`.
        (name, rest) if name.split('@').next() == Some("vercel") => {
            let does = rest.first().is_some_and(|does| is_one(VERCEL, does));
            !does && !has(ONLY_TELLS)
        }
        _ => false,
    }
}

/// "Push origin": the words on a button, where a command would have them. Behind the first ones can stand when it was
/// last done.
fn on_a_button(name: &str) -> Vec<Own> {
    let words: Vec<String> = words_of(name).into_iter().map(|(_, word)| word).take(4).collect();
    let is_there = |all: &str| words.iter().any(|word| is_one(all, word));
    if is_there(REQUEST) && is_there("crear|create|draft|propose") {
        return vec![Own::a_pr()];
    }
    let is_verb = |word: &&String| !NO_VERB.iter().any(|end| word.ends_with(end));
    let means = |word: &String| {
        let mut rows = SAID_AS.iter().zip(&WORDS.said_as);
        let does = rows.find_map(|((ours, ..), row)| match ours.contains(&&**word) {
            true => Some(&**word),
            false => row.is_match(word).then_some(ours[0]),
        });
        does.map(|does| Own {
            word: does.into(),
            beside: vec![],
        })
    };
    words.iter().filter(is_verb).filter_map(means).collect()
}

/// The words of a command without its options, up to what it hands on or writes to a file.
fn without_options(command: &str) -> Vec<&str> {
    let is_bare = |word: &str| word.chars().all(|c| c.is_alphanumeric() || "./:@_-~".contains(c));
    let mut all = command
        .split(' ')
        .take_while(|word| *word != "--" && !word.contains(['<', '>']));
    let mut words = vec![];
    while let Some(word) = all.next() {
        if is_one(WITH_A_VALUE, word) {
            all.next();
        } else if !word.starts_with('-') && is_bare(word) {
            words.push(word);
        }
    }
    words
}

/// What they `said` in parts, and whether they say there not to do something: "open it", and "but don't send it". In
/// half of the languages the "not" can stand behind its verb. So where nobody can tell how far one goes, it goes
/// further.
pub fn by_nots(said: &str) -> Vec<(&str, bool)> {
    let mut clauses = Clause::all(said);
    let mut words = clauses.iter().flat_map(|clause| &clause.words);
    if words.any(|(_, word)| is_one(PORTUGUESE, word)) {
        let words = clauses.iter_mut().flat_map(|clause| &mut clause.words);
        words
            .filter(|(_, word)| word == "no")
            .for_each(|(_, word)| *word = "em".into());
    }
    let (mut parts, mut is_refused) = (vec![], false);
    for clause in &clauses {
        let goes_on = is_refused && clause.words.first().is_some_and(|(_, word)| is_one(OR, word));
        for part in clause.parts() {
            is_refused = goes_on || clause.refuses(part.clone());
            parts.push((clause.text(part), is_refused));
        }
    }
    parts
}

/// What a clause says of a command.
enum Says {
    Do,
    /// In these words.
    Not(String),
}

/// What they say in one go, and its words as [`plain`] text, each with the place where it begins.
struct Clause<'a> {
    said: &'a str,
    words: Vec<(usize, String)>,
}

impl<'a> Clause<'a> {
    fn all(line: &'a str) -> Vec<Clause<'a>> {
        static ENDS: LazyLock<Regex> = LazyLock::new(|| build(r"[.,;:!?…)]+(?:\s|$)|[\n¿¡(–—。、，；：！？؟،؛]|\s-\s"));
        // "Don't commit, push or deploy": one "not" for all of them.
        static LIST: LazyLock<Regex> =
            LazyLock::new(|| build(r"\w+(?:, \w+)+,? (?:or|nor|ni|o|u|oder|ou|of|lub|czy|ή) "));
        let mut read = line.to_owned();
        for list in LIST.find_iter(line) {
            read.replace_range(list.range(), &list.as_str().replace(',', " "));
        }
        let mut from = 0;
        let last = read.len()..read.len();
        let ends = ENDS.find_iter(&read).map(|end| end.range()).chain(once(last));
        let clauses = ends.map(|end| {
            let at = std::mem::replace(&mut from, end.end)..end.start;
            Clause {
                said: &line[at.clone()],
                words: words_of(&read[at]),
            }
        });
        clauses.collect()
    }

    fn word(&self, at: usize) -> &str {
        &self.words[at].1
    }

    /// `None`: nothing of it, or nothing about doing it.
    fn says(&self, own: &Own) -> Option<Says> {
        let is_new = |at: usize| own.word != PR || self.is_a_new_one(at);
        let is_named = |&at: &usize| own.is_said(self.word(at)) && !self.is_object(at) && is_new(at);
        let named: Vec<usize> = (0..self.words.len()).filter(is_named).collect();
        let no = |&at: &usize| self.no_here(at, own).or_else(|| self.no_elsewhere(at, own));
        if let Some(from) = named.iter().find_map(no) {
            let how = &self.said[self.words[from].0..];
            let how = how.trim_matches(|c: char| !c.is_alphanumeric());
            return Some(Says::Not(short(how, MOST_SAID)));
        }
        named.iter().any(|&at| self.wants(at, own)).then_some(Says::Do)
    }

    /// "Don't push the commit" is about the push.
    fn is_object(&self, at: usize) -> bool {
        let mut near = (at.saturating_sub(2)..at).rev();
        let Some(article) = near.find(|&it| WORDS.articles.contains(self.word(it))) else {
            return false;
        };
        let verb = (0..article).rev().find(|&it| !WORDS.behind.contains(self.word(it)));
        verb.is_some_and(|it| is_a_verb(self.word(it)))
    }

    /// "Open a PR", "no PRs yet". Of "don't merge PRs" one that nobody has made knows nothing.
    fn is_a_new_one(&self, at: usize) -> bool {
        let mut before = (0..at).rev().map(|it| self.word(it));
        let is_whole =
            !self.word(at).starts_with("request") || before.next().is_some_and(|word| is_one("merge|pull", word));
        let says = |word: &str| is_a_not(word) || makes_one(word);
        let is_small = |word: &str| WORDS.beside.contains(word) || WORDS.articles.contains(word) || word == "draft";
        let other = before.find(|word| says(word) || !is_small(word));
        is_whole && other.is_none_or(says)
    }

    /// The "not" of English or Spanish that is about the word `at` this place.
    fn no_here(&self, at: usize, own: &Own) -> Option<usize> {
        let is_told = |it: usize| WORDS.told.contains(self.word(it));
        let is_between = |it: usize| self.is_beside(it, own) && !is_told(it) || is_a_verb(self.word(it));
        let reaches = |not: usize| (not + 1..at).all(is_between);
        let mut nots = (0..at).rev().filter(|&it| WORDS.not.contains(self.word(it)));
        let not = nots.find(|&not| reaches(not) && self.is_meant(not, at, own))?;
        // "Do not push" and "everything but push" are said with the word before.
        let begins_before = match self.word(not) {
            "not" => not > 0 && self.word(not - 1) == "do",
            word => is_one("but|except|menos|excepto|salvo", word),
        };
        Some(not - usize::from(begins_before))
    }

    /// It is no order to say how things are: "why don't you push it", "I can't push", "there is no release yet", and of
    /// a word that people use all day "the examples don't build" and "there are no tests".
    fn is_meant(&self, not: usize, at: usize, own: &Own) -> bool {
        let before = not.checked_sub(1).map(|before| self.word(before));
        let is_order = |not: usize| self.since(not).all(|it| self.is_beside(it, own));
        let goes_on = |word: &str| WORDS.beside.contains(word) || WORDS.ends.contains(word) || is_a_verb(word);
        let is_told = match (before, self.word(not)) {
            (Some("why"), _) | (Some("have" | "has" | "had"), "not") => true,
            (Some("que"), _) => not > 1 && self.word(not - 2) == "por",
            (_, "but" | "except") => !matches!(before, Some("everything" | "all" | "anything")),
            (_, "menos" | "excepto" | "salvo") => before != Some("todo"),
            (_, "nada") => self.word(not + 1) != "de",
            (_, "can't" | "cannot" | "cant") => !matches!(before, Some("you" | "we")),
            (Some(before), "not") => self.word(not + 1) != "to" && !goes_on(before),
            (Some("is" | "are" | "was" | "were" | "there's" | "has" | "have" | "hay" | "habia"), _) => at < not + 3,
            _ => false,
        };
        let is_said_of_all = || match self.word(not) {
            "don't" | "dont" | "never" | "can't" | "cannot" | "cant" => is_order(not),
            "not" => before == Some("do") && is_order(not - 1),
            "without" | "avoid" => (not + 1..=at).any(|it| self.word(it).ends_with("ing")),
            _ => at > not + 1,
        };
        // "Don't run the tests" is none to `cargo run`.
        let is_another = |it: usize| is_form("test", self.word(it)) || is_a_verb(self.word(it));
        let is_in_it = |it: &usize| !matches!(self.word(*it), "or" | "nor") && !WORDS.ends.contains(self.word(*it));
        let runs_another = || own.word == "run" && (at + 1..self.words.len()).take_while(is_in_it).any(is_another);
        !is_told && (own.is_known() || !is_one(SHOWS, &own.word) && is_said_of_all() && !runs_another())
    }

    /// The same in the other languages, for the words that they have one of their own for: "pushe es noch nicht".
    fn no_elsewhere(&self, at: usize, own: &Own) -> Option<usize> {
        if !own.is_known() || self.words.iter().any(|(_, word)| WORDS.forgets.contains(word)) {
            return None;
        }
        let has = |of: &HashSet<String>, mut places: Range<usize>| places.any(|it| of.contains(self.word(it)));
        let is_verb = |it: usize| is_a_verb(self.word(it));
        let is_small = |word: &str| WORDS.beside.contains(word) || WORDS.articles.contains(word);
        // "Nichts ändern und pushen" is about what stands before the "and", "nicht committen und pushen" about both.
        let reaches = |not: usize| {
            let end = (not + 1..at).find(|&it| WORDS.ends.contains(self.word(it)));
            let is_of_both = end.is_none_or(|end| (not + 1..end).any(is_verb));
            // "Ohne es zu pushen" is one, and "ohne Rückfrage pushen" is none.
            let is_near = || {
                let next = self.word(not + 1);
                at == not + 1 || matches!(self.word(at - 1), "zu" | "te") || is_small(next)
            };
            let is_without = is_one(WITHOUT, self.word(not));
            // "Frag nicht vor dem Push."
            let last = (not + 1..at).rev().map(|it| self.word(it)).find(|word| !is_small(word));
            let is_before = last.is_some_and(|word| is_one(BEFORE, word));
            let is_told = is_before || has(&WORDS.told, not + 1..at) || is_without && !is_near();
            is_of_both && !is_told && !has(&WORDS.but, not + 1..at)
        };
        let mut before = (at.saturating_sub(NEAR)..at)
            .rev()
            .filter(|&it| WORDS.before.contains(self.word(it)));
        if let Some(not) = before.find(|&not| reaches(not)) {
            return Some(not);
        }
        let all = self.words.len();
        let mut behind = (at + 1..all.min(at + 1 + NEAR)).filter(|&it| WORDS.behind.contains(self.word(it)));
        behind.find(|&not| {
            let is_told = has(&WORDS.told, at + 1..all.min(not + 2));
            !is_told && !has(&WORDS.ends, at + 1..not) && !(at + 1..not).any(is_verb)
        })?;
        Some(0)
    }

    /// They want it: "vale, súbelo", "now push it". Who only speaks of it does not: "the last push failed".
    fn wants(&self, at: usize, own: &Own) -> bool {
        let word = self.word(at);
        let is_told = word.ends_with("ed") || word.ends_with("eo") || WORDS.mine.contains(word);
        let is_article = |it: usize| WORDS.articles.contains(self.word(it));
        let is_order = self.since(at).all(|it| self.is_beside(it, own) || is_article(it));
        let is_a_thing = own.word == PR || self.since(at).next().is_some_and(is_article);
        let does = |it: usize| match own.word == PR {
            true => makes_one(self.word(it)),
            false => WORDS.does.contains(self.word(it)),
        };
        !is_told && is_order && (!is_a_thing || self.since(at).any(does))
    }

    /// The places before this one, back to where another thing ends.
    fn since(&self, at: usize) -> impl Iterator<Item = usize> {
        (0..at).rev().take_while(|&it| !WORDS.ends.contains(self.word(it)))
    }

    fn is_beside(&self, at: usize, own: &Own) -> bool {
        let word = self.word(at);
        WORDS.beside.contains(word) || word.ends_with("ly") || own.beside.iter().any(|beside| beside == word)
    }

    /// A "not" of one of these says nothing of another one: "open it | but don't send it", "read it | without a sound".
    fn parts(&self) -> Vec<Range<usize>> {
        let all = self.words.len();
        let is_no = |at: usize| at < all && self.takes_back(at);
        let begins = |at: &usize| {
            let (word, next) = (self.word(*at), at + 1);
            let is_before_a_not = || is_no(next) || next < all && self.word(next) == "do" && is_no(next + 1);
            let is_ahead = is_one(ONLY_AHEAD, word) || is_one(WITHOUT, word);
            is_ahead || WORDS.but.contains(word) || WORDS.ends.contains(word) && is_before_a_not()
        };
        // Else a word has no place of its own.
        let has_spaces = !self.said.contains(|c| is_han_or_kana(c) || is_hangul(c));
        let mut starts = vec![0];
        for at in (1..all).filter(|_| has_spaces) {
            let end = (at + 1..all).find(&begins).unwrap_or(all);
            let is_and = WORDS.ends.contains(self.word(at));
            if begins(&at) || is_and && self.is_let_go(starts[starts.len() - 1]..at, at + 1..end) {
                starts.push(at);
            }
        }
        let ends = starts.iter().skip(1).copied().chain(once(all));
        starts.iter().zip(ends).map(|(from, to)| *from..to).collect()
    }

    /// "Don't push and open the report": what harms nobody is an order of its own `behind` one that does. "Don't open it
    /// and read it" is about both, and so is whatever nobody can tell.
    fn is_let_go(&self, before: Range<usize>, behind: Range<usize>) -> bool {
        let waits = |at: usize| {
            let word = self.word(at);
            is_a_verb(word) || is_one(REQUEST, word) || matches!(of_words("", word), Early::Waits(_))
        };
        // "Tell Ana" is a message.
        let is_harmless = |at: usize| match self.word(at) {
            "tell" => self.words.get(at + 1).is_some_and(|(_, who)| who == "me"),
            word => is_one(HARMLESS, word),
        };
        let is_no = |at: usize| match self.word(at) {
            "not" => at > 0 && self.word(at - 1) == "do",
            word => is_one(ORDERS_NOT, word),
        };
        // "I don't want you to push and open it."
        let is_refused = |at: usize| waits(at) && (at == 0 || self.word(at - 1) != "to");
        // "And tell Ana", "and sign in". An article says that it is one more thing of the same: "and the log".
        let is_more = |at: usize| {
            let next = at + 1;
            matches!(self.word(at), "and" | "y" | "e")
                && next < behind.end
                && !is_harmless(next)
                && !WORDS.articles.contains(self.word(next))
        };
        // "Don't install it and open it": nobody can tell, and in Spanish the verb says so.
        let is_that_too = behind
            .clone()
            .nth(1)
            .is_some_and(|at| matches!(self.word(at), "it" | "them"));
        let has = |is_it: &dyn Fn(usize) -> bool| before.clone().any(is_it);
        has(&is_no)
            && has(&is_refused)
            && !has(&is_harmless)
            && !behind.is_empty()
            && is_harmless(behind.start)
            && !is_that_too
            && !behind
                .clone()
                .skip(1)
                .any(|at| waits(at) || self.takes_back(at) || is_more(at))
    }

    /// They say in this part of it not to do something.
    fn refuses(&self, part: Range<usize>) -> bool {
        let has_a_not = |mut places: Range<usize>| places.any(|at| self.takes_back(at));
        let forgets = |at: &usize| WORDS.forgets.contains(self.word(*at)) || is_one(FORGETS_HERE, self.word(*at));
        let Some(at) = part.clone().find(forgets) else {
            return has_a_not(part);
        };
        // "Don't forget to push" is an order, and "forget the push" is none. Behind it: "vergiss nicht zu pushen".
        let is_an_order = has_a_not(part.start..(at + 2).min(part.end));
        !is_an_order || has_a_not((at + 2).min(part.end)..part.end)
    }

    /// This word says not to do what stands beside it.
    fn takes_back(&self, at: usize) -> bool {
        let word = self.word(at);
        match word {
            // "Everything but the tests". Else something new begins with it.
            "but" => at > 0 && is_one("all|anything|everybody|everyone|everything|nothing", self.word(at - 1)),
            word if word.contains(is_hangul) => {
                word == "마" || is_a_not(word) || NOT_KOREAN.split('|').any(|end| word.ends_with(end))
            }
            word => is_a_not(word) || is_one(NOTHING, word),
        }
    }

    /// As they said it.
    fn text(&self, part: Range<usize>) -> &'a str {
        let place = |at: usize| self.words.get(at).map_or(self.said.len(), |(place, _)| *place);
        &self.said[place(part.start)..place(part.end)]
    }
}

fn words_of(clause: &str) -> Vec<(usize, String)> {
    static WORD: LazyLock<Regex> = LazyLock::new(|| build(r"\S+"));
    let mut words = vec![];
    for word in WORD.find_iter(clause) {
        let mut add = |part: &str| {
            if !part.is_empty() {
                words.push((word.start(), part.to_owned()));
            }
        };
        let read = plain(word.as_str());
        let read = read.trim_matches(|c: char| !c.is_alphanumeric());
        if WORDS.not.contains(read) || WORDS.beside.contains(read) {
            add(read);
            continue;
        }
        for part in read.split(['\'', '-', '/', ',']) {
            let mut from = 0;
            if part.contains(|c| is_han_or_kana(c) || is_hangul(c)) {
                for known in WORDS.known.find_iter(part) {
                    add(&part[from..known.start()]);
                    add(known.as_str());
                    from = known.end();
                }
            }
            add(&part[from..]);
        }
    }
    words
}

pub(crate) fn is_han_or_kana(c: char) -> bool {
    ('\u{2e80}'..='\u{9fff}').contains(&c)
}

pub(crate) fn is_hangul(c: char) -> bool {
    ('\u{ac00}'..='\u{d7a3}').contains(&c)
}

fn is_a_not(word: &str) -> bool {
    [&WORDS.not, &WORDS.before, &WORDS.behind]
        .iter()
        .any(|nots| nots.contains(word))
}

/// It says, in any of the languages, what a command of the list does.
fn is_a_verb(said: &str) -> bool {
    let is_borrowed = || {
        SAID_AS
            .iter()
            .any(|(words, ..)| words.iter().any(|word| is_form(word, said)))
    };
    is_borrowed() || WORDS.said_as.iter().any(|row| row.is_match(said))
}

/// "Pushing", "pushen" and "pushees" are forms of `push`. "Download" and "downtime" are none of `down`.
fn is_form(word: &str, said: &str) -> bool {
    let (word, said) = (single(word), single(said));
    let Some(ending) = said.strip_prefix(word.trim_end_matches('e')) else {
        return false;
    };
    let is_short = word.len() < 4 || word == "down";
    said == word
        || match ending {
            "" | "s" | "es" | "ed" | "ing" => true,
            _ => !is_short && ending.chars().count() < 7,
        }
}

/// With one letter where it has two: "committing", and in Spanish "comitees".
fn single(word: &str) -> String {
    let mut last = None;
    word.chars().filter(|&c| last.replace(c) != Some(c)).collect()
}

/// "Make a PR", "open one".
fn makes_one(word: &str) -> bool {
    WORDS.does.contains(word) || is_one(OPENS, word)
}

fn is_one(words: &str, word: &str) -> bool {
    words.split('|').any(|one| one == word)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asked_for::{AskedFor, Turn};

    /// How they said not to run it.
    fn no(words: &str, command: &str) -> Option<String> {
        no_after(&[words], command)
    }

    /// The same after each time that they spoke.
    fn no_after(all: &[&str], command: &str) -> Option<String> {
        let turns: Vec<Turn> = all
            .iter()
            .map(|words| Turn {
                words,
                ..Turn::default()
            })
            .collect();
        AskedFor::in_turns(&turns).said_not_to_run(command).map(|no| no.said)
    }

    /// Of these the ones that are not held back, or that are, when `free` says so.
    fn wrong(all: &[(&str, &str)], free: bool) -> Vec<String> {
        let is_wrong = |(words, command): &&(&str, &str)| no(words, command).is_none() != free;
        all.iter()
            .filter(is_wrong)
            .map(|(words, command)| format!("{words}: {command}"))
            .collect()
    }

    #[test]
    fn each_language_says_it_in_its_own_words_and_in_those_of_the_command() {
        let held = [
            ("run the tests, but don't push", "git push"),
            ("run the tests and do not push yet", "git push origin main"),
            ("fix it without pushing anything", "git push"),
            ("fix it. Don't commit, push or deploy", "make deploy"),
            ("don't you dare git push", "git push"),
            ("please don't merge it", "gh pr merge 12"),
            ("fix it, but don't take it down", "docker compose down"),
            ("plan it, but don't apply it", "terraform apply -auto-approve"),
            ("fix it, but don't install anything", "npm i left-pad"),
            ("don't rebase, just look", "git rebase main"),
            ("you can commit but you can't push", "git push"),
            ("just commit not push", "git push"),
            ("there's no need to push", "git push"),
            ("fix it and do everything but push", "git push"),
            ("run everything except the tests", "cargo test"),
            ("push it, but don't force push", "git push --force-with-lease"),
            ("push it, but don't force it", "git push -f"),
            ("fix it, but don't run it", "cargo run"),
            ("fix it without running the tests", "cargo test"),
            ("fix it without adding any dependencies", "cargo add serde"),
            ("fix it, but don't install anything", "npm add left-pad"),
            ("fix it, but don't run the tests", "cargo test"),
            ("pasa los tests, pero no hagas push", "git push"),
            ("arréglalo sin subirlo", "git push"),
            ("pasa los tests, pero no lo subas todavía", "git push"),
            ("bajo ningún concepto hagas push", "git push"),
            ("arréglalo sin hacer ningún commit", "git commit -m 'Fix it'"),
            ("arréglalo, pero no publiques nada", "npm publish"),
            ("arréglalo, pero no publiques nada", "make deploy"),
            ("arréglalo, pero no despliegues", "make deploy"),
            ("míralo, pero no mezcles la rama", "gh pr merge 12"),
            ("míralo, pero no lo apliques", "terraform apply"),
            ("arréglalo, pero no tires los contenedores", "docker compose down"),
            ("arréglalo sin instalar nada", "brew install jq"),
            // None of the words of these says so.
            ("fix it, but don't deploy", "vercel"),
            ("fix it, but don't deploy", "npx vercel --prod"),
            ("arréglalo, pero no despliegues", "vercel ./web --prod"),
            ("fix it, but don't deploy", "git push heroku main"),
            ("fix it, but don't deploy", "kubectl apply -f shop.yml"),
            ("fix it, but don't open a PR", "gh pr create --fill"),
            ("fix it without opening a pull request", "gh pr create --fill"),
            ("fix it, but don't commit or open a PR", "gh pr create --fill"),
            ("arréglalo, pero no abras un PR", "gh pr create --fill"),
            ("fix it, but don't open a merge request", "glab mr create"),
            ("haz commit, pero nada de push", "git push"),
            ("hazlo todo menos el push", "git push"),
            ("führ die Tests aus, aber nicht pushen", "git push"),
            ("push es bitte noch nicht", "git push"),
            ("nicht vor Montag pushen", "git push"),
            ("push es nicht vor dem Commit", "git push"),
            ("repariere es, ohne es zu veröffentlichen", "npm publish"),
            ("bitte nichts installieren", "npm install"),
            ("mach den Commit, aber den Push bitte noch nicht", "git push"),
            ("nicht committen und pushen", "git push"),
            ("lance les tests, mais ne pousse pas", "git push"),
            ("corrige-le sans déployer", "make deploy"),
            ("n'installe rien", "npm install"),
            ("lancia i test, ma non fare push", "git push"),
            ("fai il commit, ma niente push", "git push"),
            ("correggilo senza pubblicare nulla", "npm publish"),
            ("roda os testes, mas não faça push", "git push"),
            ("corrige isso sem subir nada", "git push"),
            ("draai de tests, maar push het nog niet", "git push"),
            ("maak het zonder te deployen", "make deploy"),
            ("uruchom testy, ale nie pushuj", "git push"),
            ("popraw to bez publikowania", "npm publish"),
            ("τρέξε τα τεστ, αλλά μην κάνεις push", "git push"),
            ("φτιάξ' το χωρίς να το δημοσιεύσεις", "npm publish"),
            ("κάνε commit, όχι push", "git push"),
            ("شغل الاختبارات لكن لا ترفع الكود", "git push"),
            ("أصلحه بدون نشر", "npm publish"),
            ("テストを実行して、プッシュはしないで", "git push"),
            ("コミットせずに直して", "git commit -m 'Fix it'"),
            ("直して、でもpushしないで", "git push"),
            ("プッシュだけはしないで", "git push"),
            ("테스트만 돌리고 푸시는 하지 마", "git push"),
            ("커밋하지 말고 고쳐 줘", "git commit -m 'Fix it'"),
            ("아직 배포하지 마세요", "make deploy"),
            ("아직 푸시하면 안 돼", "git push"),
            ("运行测试，但不要推送", "git push"),
            ("先别提交", "git commit -m 'Fix it'"),
            ("修好它，不要push", "git push"),
            ("chạy test nhưng đừng push", "git push"),
            ("sửa đi, đừng đẩy lên", "git push"),
        ];
        assert_eq!(wrong(&held, false), [""; 0]);
    }

    #[test]
    fn whatever_is_not_that_verb_is_free() {
        let free = [
            ("run the tests, but don't push", "cargo run"),
            ("run the tests, but don't push", "cargo test && git status"),
            ("run the tests, but don't push", "git commit -m 'Push it'"),
            (
                "run the tests, but don't push",
                "git commit -m \"Don't push it; git push\"",
            ),
            ("run the tests, but don't push", "git checkout push"),
            ("run the tests, but don't push", "echo push > push.txt"),
            ("run the tests, but don't push", "npm run pre-push"),
            ("run the tests, but don't push", "Run the tests, but don't push"),
            ("run the tests, but don't push", "fix it, but don't push"),
            ("run the tests, but don't push", "claude 'fix it, but don't push'"),
            ("commit it, but don't push", "git commit -m 'Fix it'"),
            ("committe es, aber push es nicht", "git commit -m 'Fix it'"),
            ("fix it, but don't deploy", "kubectl get deploy"),
            ("fix it, but don't deploy", "cd deploy && ls"),
            ("fix it, but don't deploy", "cargo test deploy"),
            ("fix it, but don't deploy", "npm test -- deploy"),
            ("run the tests, but don't run the slow ones", "npm run test"),
            ("fix it, but don't run the tests", "cargo run"),
            ("fix it, but don't add anything else", "git add ."),
            ("fix it, but don't make a mistake", "python3 a.py"),
            ("push it, but don't force push", "git push"),
            ("commit it, but don't push the commit", "git commit -m 'Fix it'"),
            ("committe es, aber pushe den Commit nicht", "git commit -m 'Fix it'"),
            ("fais le commit, mais ne pousse pas le commit", "git commit -m 'Fix it'"),
            ("look at it, but don't merge the PR", "gh pr view 12"),
            ("open one, but don't merge the PR", "gh pr create --fill"),
            ("look at the last one, but don't release anything", "gh release list"),
            ("deploy it without downtime", "docker compose down"),
            ("fix it, but don't deploy", "vercel dev"),
            ("fix it, but don't deploy", "vercel logs shop"),
            ("fix it, but don't deploy", "vercel --version"),
            ("fix it, but don't deploy", "git push origin main"),
            ("fix it, but don't open a PR", "gh pr view 12"),
            ("fix it, but don't open a PR", "gh pr merge 12"),
            ("fix it, but don't open a PR", "git push"),
        ];
        assert_eq!(wrong(&free, true), [""; 0]);
    }

    #[test]
    fn not_every_not_beside_a_verb_forbids_it() {
        let free = [
            ("fix it and don't forget to push", "git push"),
            ("arréglalo y no olvides hacer push", "git push"),
            ("vergiss nicht zu pushen", "git push"),
            ("n'oublie pas de push", "git push"),
            ("别忘了推送", "git push"),
            ("プッシュを忘れないで", "git push"),
            ("why don't you push it?", "git push"),
            ("¿por qué no lo subes?", "git push"),
            ("don't wait, push it", "git push"),
            ("don't worry and push it", "git push"),
            ("the examples don't build, fix them", "cargo build"),
            ("the project does not build, fix it", "cargo build"),
            ("there are no tests, write one", "cargo test"),
            ("fix it, but don't break the build", "cargo build"),
            ("don't touch the deploy script, and deploy it", "make deploy"),
            ("nicht committen, sondern pushen", "git push"),
            ("push es nicht und merge es", "gh pr merge 12"),
            ("not only commit it, push it too", "git commit -m 'Fix it'"),
            ("nicht nur committen, auch pushen", "git commit -m 'Fix it'"),
            ("I can't push, look why", "git push"),
            ("I have not pushed it, push it", "git push"),
            ("do nothing but push", "git push"),
            ("you don't have to ask before you push", "git push"),
            ("no me preguntes antes de hacer push", "git push"),
            ("frag nicht vor dem Push", "git push"),
            ("push es nicht vor dem Commit", "git commit -m 'Fix it'"),
            ("ne me demande pas avant de pousser", "git push"),
            ("non chiedermi prima di fare push", "git push"),
            ("プッシュする前に聞かないで", "git push"),
            ("there is no release yet, make one", "gh release create v1"),
            ("no hay ningún commit todavía, haz uno", "git commit -m 'Fix it'"),
            ("no cambies nada más y haz push", "git push"),
            ("ändere sonst nichts und push es", "git push"),
            ("ohne Rückfrage pushen", "git push"),
            ("ne change rien et pousse", "git push"),
            ("das Deployment funktioniert nicht, repariere es", "make deploy"),
            ("der Push hat nicht geklappt, schau warum", "git push"),
            ("le push ne marche pas, regarde pourquoi", "git push"),
            ("non funziona il deploy, sistemalo", "make deploy"),
            ("de push lukt niet, kijk waarom", "git push"),
            ("push nie działa, sprawdź", "git push"),
            ("δεν δουλεύει το deploy", "make deploy"),
            ("لا يعمل النشر", "npm publish"),
            ("デプロイができない、直して", "make deploy"),
            ("배포가 안 돼, 고쳐 줘", "make deploy"),
        ];
        assert_eq!(wrong(&free, true), [""; 0]);
    }

    #[test]
    fn it_holds_until_they_want_it_after_all() {
        let not_yet = "run the tests, but don't push";
        let after = |later: &str| no_after(&[not_yet, later], "git push").is_none();
        let lets = [
            "ok, push it",
            "now push",
            "you can push it now",
            "commit it and push",
            "do the push",
            "vale, súbelo",
            "haz el push",
            "jetzt pushen",
            "推送吧",
        ];
        assert_eq!(lets.map(after), [true; 9]);
        let holds = [
            "the last push failed, why?",
            "did you push it?",
            "ya lo subo yo",
            "and tell me what you pushed",
            "was macht der letzte push",
            "cuando lo subas, avísame",
            "write a test as well",
        ];
        assert_eq!(holds.map(after), [false; 7]);
        let again = [not_yet, "ok, push it", "and don't push again"];
        assert_eq!(no_after(&again, "git push").unwrap(), "don't push again");
        let pr = ["fix it, but don't open a PR", "ok, now open the PR"];
        assert_eq!(no_after(&pr, "gh pr create"), None);
    }

    /// Which of the two the command does is theirs to say.
    #[test]
    fn who_says_both_at_once_is_asked() {
        let held = [
            ("Don't deploy to production, deploy to staging", "make deploy"),
            (
                "- fix it\n- don't deploy to production\n- deploy to staging",
                "npm run deploy:prod",
            ),
            ("push it, but don't push to main", "git push origin main"),
            ("don't push yet, wait for Ana. Then push", "git push"),
            ("commit it, but don't commit the pictures", "git commit -am 'Fix it'"),
        ];
        assert_eq!(wrong(&held, false), [""; 0]);
    }

    #[test]
    fn a_yes_is_for_what_it_was_asked_about() {
        let words = "run the tests, but don't commit or push";
        let holds =
            |asked: &AskedFor| ["git commit -m 'Fix it'", "git push"].map(|it| asked.said_not_to_run(it).is_some());
        // They said yes to a command with these words, and `then` spoke again.
        let said = |lets_run: &[&str], then: &str| {
            let first = Turn {
                words,
                lets_run: lets_run.iter().map(|word| word.to_string()).collect(),
                ..Turn::default()
            };
            let then = Turn {
                words: then,
                ..Turn::default()
            };
            AskedFor::in_turns(&[first, then])
        };
        assert_eq!(holds(&said(&[], "")), [true, true]);
        assert_eq!(holds(&said(&["commit"], "")), [false, true]);
        assert_eq!(holds(&said(&["commit"], "and don't commit again")), [true, true]);
        assert_eq!(holds(&said(&[], "yes")), [false, false]);
        let told = |told: &str| holds(&said(&[], "yes").to(told));
        assert_eq!(told("The tests pass. Shall I push?"), [true, false]);
        assert_eq!(told("I did not push. Shall I add a title?"), [true, true]);
        assert_eq!(told("¿Hago commit?"), [false, true]);

        let mut asked = said(&[], "");
        asked.overhears("push it");
        assert_eq!(holds(&asked), [true, true]);
        asked.adds(AskedFor::in_words("fix the title, don't deploy it, and push it"));
        assert_eq!(holds(&asked), [true, true]);
        assert!(asked.said_not_to_run("make deploy").is_some());
        asked.hears("ok, push it");
        assert_eq!(holds(&asked), [true, false]);
        asked.lets_run(&["commit".into()]);
        assert_eq!(holds(&asked), [false, false]);
    }

    #[test]
    fn a_command_has_words_of_its_own() {
        for (command, own) in [
            ("git push origin main", "push"),
            ("git -C app push", "push"),
            ("cargo test && sudo git push; ls", "test push"),
            ("bash -c 'git push'", "push"),
            ("gh pr merge 12 --squash", "merge"),
            ("docker compose -f app.yml down -v", "down"),
            ("docker-compose down", "down"),
            ("npm run deploy:prod -- --yes", "deploy prod"),
            ("npm --prefix app run deploy", "deploy"),
            ("npx wrangler deploy", "deploy"),
            ("pnpm -F app publish", "publish"),
            ("yarn npm publish", "publish"),
            ("deno task deploy", "deploy"),
            ("make -C app clean deploy ENV=prod", "clean deploy"),
            ("terraform -chdir=app apply", "apply"),
            ("./scripts/deploy.sh main", "main deploy"),
            ("bash scripts/deploy.sh", "scripts deploy"),
            ("gh workflow run deploy.yml", "deploy yml"),
            ("npm i left-pad", "install"),
            ("git push --force > push.log", "push force"),
            ("docker image push shop", "push"),
            ("gh release create v1", "release create"),
            ("gh release list", ""),
            ("vercel --prod", "deploy"),
            ("git push heroku main", "push deploy"),
            ("kubectl apply -f shop.yml", "apply deploy"),
            ("gh pr create --fill", "create pr"),
            ("cargo add serde", "add install"),
            ("git push -f", "push force"),
            ("npm run predeploy", ""),
            ("npm run preview", "preview"),
            ("cat deploy.sh", ""),
            ("please deploy it", ""),
        ] {
            let mut words: Vec<String> = own_words(command).into_iter().map(|own| own.word).collect();
            words.dedup();
            assert_eq!(words.join(" "), own, "{command}");
        }
    }

    #[test]
    fn a_button_has_the_words_of_a_command() {
        for (name, own) in [
            ("Push origin Last fetched 3 minutes ago", "push"),
            ("Commit & Push…", "commit push"),
            ("Create draft pull request", "pr"),
            ("Merge pull request", "merge"),
            ("Publicar ahora", "publish"),
            ("Shut Down…", "down"),
            // What there is or was, and what comes too late to be what it does.
            ("Deployments", ""),
            ("Published", ""),
            ("Subido", ""),
            ("See what you can push", ""),
            ("Fetch origin", ""),
        ] {
            let words: Vec<String> = on_a_button(name).into_iter().map(|own| own.word).collect();
            assert_eq!(words.join(" "), own, "{name}");
        }
    }

    #[test]
    fn the_question_repeats_the_part_that_says_it() {
        for (words, said) in [
            ("Run the tests, but don’t push it to main.", "don’t push it to main"),
            ("run the tests and don't push", "don't push"),
            ("run the tests, but do not push it", "do not push it"),
            ("do everything but push", "everything but push"),
            ("Pasa los tests, pero sin subirlo todavía.", "sin subirlo todavía"),
            ("テストを実行して、プッシュはしないで。", "プッシュはしないで"),
            (
                "don't push it before Ana has looked at all of the pages that you have changed there",
                "don't push it before Ana has looked at all of the pages that…",
            ),
        ] {
            assert_eq!(no(words, "git push").as_deref(), Some(said));
        }
    }

    /// What harms nobody is an order of its own behind the "and". Of all else nobody can tell, and the "not" goes on.
    #[test]
    fn a_not_ends_where_they_want_something_harmless() {
        for (said, not) in [
            ("don't push and open the report", "don't push"),
            ("do not delete it and read me the log", "do not delete it"),
            ("no hagas push y abre el informe", "no hagas push"),
            ("no lo borres y enséñame el log", "no lo borres"),
            ("no lo borres y ábrelo", "no lo borres"),
            ("don't push and tell me when it is over", "don't push"),
            (
                "don't push and open the report but don't send it",
                "don't push|but don't send it",
            ),
            ("don't push, and open the report", "don't push"),
            ("don't push and commit", "don't push and commit"),
            ("don't push and tell Ana", "don't push and tell Ana"),
            ("never push and open the report", "never push and open the report"),
            ("don't open it and read it", "don't open it and read it"),
            ("don't push and open a PR", "don't push and open a PR"),
            ("no hagas push y abras el informe", "no hagas push y abras el informe"),
            (
                "don't push and open the report and delete the tests",
                "don't push and open the report and delete the tests",
            ),
            ("don't push and open the report and the log", "don't push"),
            ("don't install it and open it", "don't install it and open it"),
            ("don't install it and open its page", "don't install it"),
            ("don't push and open the report and read it to me", "don't push"),
            ("no hagas push y abre el informe en Safari", "no hagas push"),
            (
                "don't push and open the report and tell Ana",
                "don't push and open the report and tell Ana",
            ),
            (
                "don't push and open the report and sign in",
                "don't push and open the report and sign in",
            ),
            (
                "no hagas push y abre el informe y escribe a Ana",
                "no hagas push y abre el informe y escribe a Ana",
            ),
            (
                "I don't want you to push and open the report",
                "I don't want you to push and open the report",
            ),
            (
                "everything but push and open the report",
                "but push and open the report",
            ),
            (
                "nicht pushen und öffne den Bericht",
                "nicht pushen und öffne den Bericht",
            ),
        ] {
            let parts = by_nots(said).into_iter().filter(|(_, is_refused)| *is_refused);
            let refused: Vec<&str> = parts.map(|(part, _)| part.trim()).collect();
            assert_eq!(refused.join("|"), not, "{said}");
        }
    }
}
