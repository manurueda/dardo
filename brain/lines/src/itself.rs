//! Dardo as one more app: how its elements say whose they are, what `open` calls a window of it ("Dardo settings", "el
//! historial de Dardo", "Dardoの設定"), and where its files are.

use std::sync::LazyLock;

use dardo_language::{Texts, Written};
use dardo_text::pattern::{IGNORE_CASE, Pattern, group};
use dardo_text::text::{len, strip};
use dardo_text::unicode::{casefold, lower_without_marks};

use crate::called::{Fit, fit, plain, words};
use crate::kind::named;
use crate::links::decoded;
use crate::settings::SETTINGS;

/// What people call it, in small letters.
pub const NAME: &str = "dardo";

/// How the Mac calls the app. Its elements say so also where it runs without its bundle.
pub const BUNDLE: &str = "io.github.manurueda.dardo";

/// The identifier of a control of ours that only shows something, as a page in the list of the settings does. Its
/// name is in the language of the user.
pub const ONLY_SHOWS: &str = "only-shows";

/// The file with what they told it to remember, which they read and change by hand. It holds for the next request as soon
/// as it has changed.
pub const KNOWS: &str = "knows.md";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Settings,
    History,
    /// What they told it to remember: all of it, or what it knows by this name.
    Knows(Option<String>),
    MyWords,
    /// Those that the user says.
    Shortcuts,
    /// Under its icon in the menu bar.
    Menu,
    /// What its newest versions can do.
    News,
    /// What the user has to do, as they told it.
    ToDo,
    /// What Dardo is doing, step by step.
    Steps,
    /// The page of whoever thinks, where the user signs in. Only a card that says so has it.
    SignIn,
}

impl Part {
    /// It is no window: it lies over all of them, and no picture has it.
    pub fn is_no_window(&self) -> bool {
        matches!(self, Part::News | Part::ToDo | Part::Steps | Part::SignIn)
    }
}

/// The word for each in English and in Spanish, in small letters without accents.
static PARTS: [(&[&str], Part); 10] = [
    (&SETTINGS, Part::Settings),
    (&["history", "historial"], Part::History),
    (&["memory", "memoria"], Part::Knows(None)),
    // "My" says whose they are.
    (&["words", "palabras"], Part::MyWords),
    (&["shortcuts", "atajos"], Part::Shortcuts),
    (&["menu"], Part::Menu),
    (&["news", "novedades"], Part::News),
    (&["list", "lista"], Part::ToDo),
    (&["steps", "pasos"], Part::Steps),
    // Nobody but a card says it so.
    (&["sign"], Part::SignIn),
];

/// What the blue key under the icon calls the settings, in every language that it has, and how that is said beside a name
/// where it is another form. Only `open` goes by it: the gate reads [`windows`], and asks no less for it.
#[rustfmt::skip]
const OPTIONS: &[&str] = &[
    "options", "opciones", "Optionen", "opzioni", "opções", "opcions", "opties", "opcje", "opcije", "opțiuni",
    "opțiunile", "možnosti", "alternativ", "alternativer", "muligheder", "valinnat", "opciók", "seçenekler",
    "seçenekleri", "opsi", "pilihan", "tùy chọn", "επιλογές", "επιλογών", "параметры", "опції", "خيارات", "الخيارات",
    "אפשרויות", "آپشنز", "विकल्प", "पर्याय", "অপশন", "ਵਿਕਲਪ", "વિકલ્પો", "ବିକଳ୍ପ", "விருப்பங்கள்", "விருப்பங்களைக்",
    "ఆప్షన్‌లు", "ಆಯ್ಕೆಗಳು", "ಆಯ್ಕೆಗಳನ್ನು", "ഓപ്ഷനുകൾ", "ตัวเลือก", "オプション", "옵션", "选项", "選項",
];

/// The words of its windows. In what is none, nothing can be changed.
pub fn windows() -> impl Iterator<Item = &'static str> {
    let windows = PARTS.iter().filter(|(_, part)| !part.is_no_window());
    windows.flat_map(|(words, _)| words.iter().copied())
}

/// Dardo alone is its settings. `None`: it is the name of something else.
pub fn part_of(name: &str) -> Option<Part> {
    if is_spoken_to(name) {
        return known(name);
    }
    // "Dardo's settings".
    let is_dardo = |name: &str| name.strip_suffix(" s").unwrap_or(name) == NAME;
    let is_called = |words: &[&str]| named(name, words).is_some_and(|name| is_dardo(&name));
    let part = PARTS
        .iter()
        .find(|(words, _)| is_called(words))
        .map(|(_, part)| part.clone());
    let are_options = || is_called(&["options", "opciones"]);
    let is_settings = || are_options() || is_dardo(&lower_without_marks(strip(name)));
    part.or_else(|| is_settings().then_some(Part::Settings))
        .or_else(|| known(name))
        .or_else(|| by_its_title(name))
}
/// "The print settings, Dardo" are those of the app in front: it is only called by its name. "Your settings, Dardo" are
/// its own.
fn is_spoken_to(name: &str) -> bool {
    const YOURS: [&str; 3] = ["your", "tu", "tus"];
    let name = lower_without_marks(name);
    let is_yours = name
        .split_whitespace()
        .next()
        .is_some_and(|first| YOURS.contains(&first));
    let before = name
        .trim_end_matches(|sign: char| !sign.is_alphanumeric())
        .strip_suffix(NAME);
    let is_called = |before: &str| before.contains([',', '،', '、', '，']);
    !is_yours && before.is_some_and(is_called)
}

/// "What Dardo knows", and "lo que sabe Dardo de Marta" with her name as it is written. What it
/// knows about "me" is all of it.
fn known(name: &str) -> Option<Part> {
    static KNOWN: LazyLock<Pattern> = LazyLock::new(|| {
        let dardo = format!("(?:{NAME} (?:knows|sabe)|sabe {NAME})");
        let of = "(?: (?:about|of|de|del|sobre))?";
        Pattern::new(
            &format!(r"(?:(?:what|lo que|qu[eé]) )?{dardo}(?:{of} (?:me|m[ií]|([^ ].*)))?"),
            IGNORE_CASE,
        )
    });
    let found = KNOWN.whole(strip(name))?;
    let card = Some(group(&found, 1)).filter(|card| !card.is_empty());
    Some(Part::Knows(card.map(str::to_owned)))
}

/// What `open` takes for the card of that name.
pub fn knows_about(card: &str) -> String {
    format!("Dardo knows about {card}")
}

/// In the other languages a window is called as its title is: "die Einstellungen von Dardo", "Dardoの設定".
fn by_its_title(name: &str) -> Option<Part> {
    /// "Of", where nothing is between it and the words beside it.
    const OF: [char; 3] = ['の', '的', '의'];
    /// The letters of "τις" and "του" together. Whoever says more means something else.
    const BESIDE: usize = 6;
    /// And no "the" or "of" has more than these.
    const LITTLE: usize = 3;
    let name = lower_without_marks(name);
    let (before, after) = name.split_once(NAME)?;
    let is_part_of_a_word = |letter: Option<char>| letter.is_some_and(|letter| letter.is_ascii_alphanumeric());
    if is_part_of_a_word(before.chars().next_back()) || is_part_of_a_word(after.chars().next()) {
        return None;
    }
    let (said, beside) = match (plain(before).is_empty(), plain(after).is_empty()) {
        (false, true) => (before, BESIDE),
        (true, false) => (
            after.trim_start_matches(|sign: char| OF.contains(&sign) || !sign.is_alphanumeric()),
            0,
        ),
        _ => return None,
    };
    let fits = |title: &str, is_right: fn(Fit) -> bool| {
        // In Arabic a name has no article when it says whose it is.
        let bare = lower_without_marks(title);
        let bare = bare.strip_prefix("ال").unwrap_or(&bare);
        let fits =
            |title: &str| fit(title, said).is_some_and(is_right) && len(&plain(said)) <= len(&plain(title)) + beside;
        fits(title) || fits(bare)
    };
    let mut titles = Written::all().flat_map(|language| titles(language.texts()));
    let titled = titles.find(|(title, _)| fits(title, |_| true)).map(|(_, part)| part);
    // One letter from "alternativ" is "una alternativa a Dardo", and "alternativ till Dardo" is another app, too.
    let is_another = before.split_whitespace().any(|word| matches!(word, "til" | "till"));
    // Nearly every app has some: "the options of Word" have a word too many, whoever is asked for them.
    let is_whole = |title: &str| {
        words(said)
            .iter()
            .all(|word| words(title).contains(word) || len(word) <= LITTLE)
    };
    let is_options = |title: &&str| fits(title, Fit::is_exact) && is_whole(title);
    let are_options = || !is_another && OPTIONS.iter().any(is_options);
    titled.or_else(|| are_options().then_some(Part::Settings))
}

fn titles(texts: &Texts) -> [(&'static str, Part); 7] {
    let window = &texts.window;
    [
        (window.settings, Part::Settings),
        (window.history, Part::History),
        (window.knows, Part::Knows(None)),
        (window.my_words, Part::MyWords),
        (window.shortcuts, Part::Shortcuts),
        (window.news, Part::News),
        (texts.list.title, Part::ToDo),
    ]
}

/// Whether a text names a folder where Dardo keeps what is its own, or something in there, by its path: what it may do
/// without asking, and what it has recorded. What it knows of them it names by the file alone. The address of a page never
/// does, whatever stands in it.
pub fn names_a_file(text: &str) -> bool {
    // It ends where no address goes on: at a space, a quote, or a sign of the terminal.
    static ADDRESS: LazyLock<Pattern> = LazyLock::new(|| Pattern::plain(r#"(https?|file):[^\s"'<>|`]*"#));
    // Whole parts of a path: ".dardorc" and ".Dardo.app.installing" are something else, and a full stop can end the
    // sentence. A terminal has a backslash before the space.
    static FOLDER: LazyLock<Pattern> = LazyLock::new(|| {
        Pattern::plain(r"(?<![\w.-])(?:(?:application\\* support|\.config)[/\\]+dardo|\.dardo)(?!\.*[\w-])")
    });
    static ALONE: LazyLock<Pattern> = LazyLock::new(|| {
        let name = KNOWS.replace('.', r"\.");
        Pattern::plain(&format!(r"(?<![\w.-]){name}(?!\.*[\w-])"))
    });
    let text = ADDRESS.replace(&casefold(text), |found| match group(found, 1) {
        // A code can stand for a capital.
        "file" => decoded(group(found, 0)).map_or_else(|| group(found, 0).into(), |link| casefold(&link)),
        _ => String::new(),
    });
    let text = text.replace(['"', '\''], "");
    // Every line that types is read here, and hardly any goes on.
    text.contains(NAME) && (FOLDER.is_in(&text) || FOLDER.is_in(&straight(&text)))
        || text.contains(KNOWS) && ALONE.is_in(&text)
}

/// The same paths by the shortest way: "./" and a second slash lead nowhere, and "trains/../" back to where it was.
fn straight(text: &str) -> String {
    fn name(part: &str) -> &str {
        part.trim_end_matches(['/', '\\'])
    }
    let mut way: Vec<&str> = vec![];
    for part in text.split_inclusive(['/', '\\']) {
        match (name(part), way.last().copied().map(name)) {
            ("" | ".", Some(_)) => {}
            ("..", Some(last)) if last != ".." => {
                way.pop();
            }
            _ => way.push(part),
        }
    }
    way.concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_window_of_dardo_has_a_name() {
        for (names, part) in [
            (
                &[
                    "Dardo",
                    " dardo ",
                    "Dardo settings",
                    "Dardo's settings",
                    "Dardo’s Settings",
                    "the settings of Dardo",
                    "Dardo preferences",
                    "Ajustes de Dardo",
                    "los ajustes de Dardo",
                    "la configuración de Dardo",
                ][..],
                Part::Settings,
            ),
            (
                &[
                    "Dardo history",
                    "Dardo's History",
                    "Historial de Dardo",
                    "el historial de Dardo",
                ],
                Part::History,
            ),
            (
                &[
                    "Dardo knows",
                    "what Dardo knows",
                    "what Dardo knows about me",
                    "Dardo's memory",
                    "lo que sabe Dardo",
                    "lo que Dardo sabe",
                    "lo que sabe Dardo de mí",
                    "la memoria de Dardo",
                ],
                Part::Knows(None),
            ),
            (
                &[
                    "My words in Dardo",
                    "Dardo my words",
                    "Dardo's words",
                    "mis palabras de Dardo",
                ],
                Part::MyWords,
            ),
            (
                &["Dardo shortcuts", "my shortcuts in Dardo", "los atajos de Dardo"],
                Part::Shortcuts,
            ),
            (&["Dardo menu", "the Dardo menu", "el menú de Dardo"], Part::Menu),
            (&["Dardo news", "Dardo's news", "las novedades de Dardo"], Part::News),
            (
                &[
                    "Dardo list",
                    "my list in Dardo",
                    "la lista de Dardo",
                    "mi lista de Dardo",
                ],
                Part::ToDo,
            ),
            (&["Dardo steps", "Dardo's steps", "los pasos de Dardo"], Part::Steps),
            (&["Dardo sign in"], Part::SignIn),
        ] {
            for name in names {
                assert_eq!(part_of(name).as_ref(), Some(&part), "{name}");
            }
        }
    }

    /// Also one that begins as if somebody asked about it.
    #[test]
    fn a_card_is_opened_by_its_name() {
        for card in [
            "Marta Soler",
            "About me",
            "Sobre verde",
            "De la Fuente",
            "3,5 kg",
            "\u{5de0}",
        ] {
            let part = Part::Knows(Some(card.into()));
            assert_eq!(part_of(&knows_about(card)), Some(part), "{card}");
        }
    }

    /// As the pages of the windows and of the README tell people to say it.
    #[test]
    fn in_every_language_a_window_is_called_as_its_title_is() {
        for (names, part) in [
            (
                &[
                    "les réglages de Dardo",
                    "die Einstellungen von Dardo",
                    "Dardo-Einstellungen",
                    "le impostazioni di Dardo",
                    "as definições do Dardo",
                    "os ajustes do Dardo",
                    "de instellingen van Dardo",
                    "ustawienia Dardo",
                    "τις ρυθμίσεις του Dardo",
                    "إعدادات Dardo",
                    "Dardoの設定",
                    "Dardo의 설정",
                    "Dardo 설정",
                    "Dardo 的设置",
                    "Dardo设置",
                    "cài đặt của Dardo",
                ][..],
                Part::Settings,
            ),
            (
                &[
                    "l’historique de Dardo",
                    "den Verlauf von Dardo",
                    "la cronologia di Dardo",
                    "o histórico do Dardo",
                    "de geschiedenis van Dardo",
                    "historię Dardo",
                    "το ιστορικό του Dardo",
                    "سجل Dardo",
                    "Dardoの履歴",
                    "Dardo의 기록",
                    "Dardo 的历史记录",
                    "Dardo 的歷史記錄",
                    "lịch sử của Dardo",
                ],
                Part::History,
            ),
            (&["Dardo: Was er weiß", "Dardo 知っていること"], Part::Knows(None)),
            (&["les raccourcis de Dardo", "die Kürzel von Dardo"], Part::Shortcuts),
            (&["le mie parole di Dardo", "Dardo 的我的词汇"], Part::MyWords),
            (&["les nouveautés de Dardo", "Dardoの新機能"], Part::News),
            (&["ma liste dans Dardo", "Dardoの自分のリスト"], Part::ToDo),
        ] {
            for name in names {
                assert_eq!(part_of(name).as_ref(), Some(&part), "{name}");
            }
        }
    }

    /// The button that opens them calls them so.
    #[test]
    fn its_options_are_its_settings_in_every_language_of_the_button() {
        for name in [
            "Dardo options",
            "Dardo's options",
            "Dardo’s options",
            "the options of Dardo",
            "the Dardo options",
            "my Dardo options",
            "opciones de Dardo",
            "las opciones de Dardo",
            "mis opciones de Dardo",
            "la página de opciones de Dardo",
            "les options de Dardo",
            "die Optionen von Dardo",
            "Dardo-Optionen",
            "le opzioni di Dardo",
            "as opções do Dardo",
            "de opties van Dardo",
            "opcje Dardo",
            "τις επιλογές του Dardo",
            "خيارات Dardo",
            "các tùy chọn của Dardo",
            "alternativ för Dardo",
            "Dardo 的选项",
            "Dardo的選項",
            "Dardoのオプション",
            "Dardo의 옵션",
        ] {
            assert_eq!(part_of(name), Some(Part::Settings), "{name}");
        }
        for language in Written::all() {
            let button = plain(language.texts().menu_box.see_options);
            let mut its = OPTIONS.iter().filter(|word| button.contains(&plain(word)));
            assert!(its.next().is_some(), "{button}");
        }
        for word in OPTIONS {
            assert_eq!(part_of(&format!("Dardo {word}")), Some(Part::Settings), "{word}");
            assert_eq!(part_of(word), None, "{word}");
        }
    }

    #[test]
    fn the_options_of_anything_else_are_not_its_own() {
        for name in [
            "the options",
            "las opciones",
            "Figma options",
            "Mail's options",
            "las opciones de Figma",
            "die Optionen von Mail",
            "System options",
            "las opciones del sistema",
            "the options of this Mac",
            "Dardo Pro options",
            "the options of Dardo Pro",
            "Dardos options",
            "the options of the Dardo folder",
            "an option for Dardo",
            // Somebody looks for another app.
            "an alternative to Dardo",
            "Dardo alternatives",
            "una alternativa a Dardo",
            "eine Alternative zu Dardo",
            "alternativ till Dardo",
            "alternativer til Dardo",
            // It is only called by its name, and nearly every app, page and shop has some.
            "the options, Dardo",
            "print options, Dardo",
            "System options, Dardo",
            "las opciones de la página, Dardo",
            "opciones de pago, Dardo",
            "options de Word, Dardo",
            "die Optionen, Dardo",
            "τις επιλογές, Dardo",
            "الخيارات، Dardo",
            "选项，Dardo",
            "options, please Dardo",
            "opciones, oye Dardo",
            // A speech model leaves out some of these commas.
            "print options Dardo",
            "opciones de Word Dardo",
            "die Word-Optionen Dardo",
        ] {
            assert_eq!(part_of(name), None, "{name}");
        }
    }

    /// "Open the print settings, Dardo" calls it by its name, and means those of the app in front.
    #[test]
    fn what_it_is_asked_for_by_its_name_is_not_its_own() {
        for name in [
            "the settings, Dardo",
            "the print settings, Dardo",
            "los ajustes de Word, Dardo",
            "die Einstellungen, Dardo",
            "设置，Dardo",
            "the history, Dardo",
            "el historial, Dardo",
            "the menu, Dardo",
            "la lista, Dardo",
            "the news, Dardo",
        ] {
            assert_eq!(part_of(name), None, "{name}");
        }
        for name in ["the settings of Dardo", "your settings, Dardo", "tus ajustes, Dardo"] {
            assert_eq!(part_of(name), Some(Part::Settings), "{name}");
        }
    }

    /// The gate asks as much as before.
    #[test]
    fn the_word_of_the_button_is_none_of_a_window() {
        assert!(!windows().any(|word| OPTIONS.contains(&word)));
    }

    #[test]
    fn what_it_knows_of_somebody_opens_by_the_name() {
        for (name, card) in [
            ("Dardo knows Marta", "Marta"),
            ("what Dardo knows about Marta", "Marta"),
            ("Dardo knows my words", "my words"),
            ("Dardo knows C++", "C++"),
            ("lo que sabe Dardo de Marta Núñez", "Marta Núñez"),
            ("Qué sabe Dardo sobre la factura", "la factura"),
            ("Dardo sabe Lince", "Lince"),
            ("lo que sabe Dardo de mi hermana", "mi hermana"),
        ] {
            assert_eq!(part_of(name), Some(Part::Knows(Some(card.into()))), "{name}");
        }
    }

    #[test]
    fn everything_else_has_its_own() {
        for name in [
            "",
            "Settings",
            "System Settings",
            "Bluetooth settings",
            "history",
            "my words",
            // An app of the Mac.
            "Shortcuts",
            "menu",
            "news",
            // It may be on the page that they look at.
            "my list",
            "steps",
            "Dardo Pro",
            "Dardo Pro settings",
            "Réglages Dardo Pro",
            "Dardo Pro Einstellungen",
            "die alten Einstellungen von Dardo",
            "Dardos Einstellungen",
            "Einstellungen",
            "設定",
            "the Dardo folder",
            "Ana's settings",
            "memory",
            "she knows Marta",
            "what Dardo Pro knows",
            "https://dardo.example/settings",
        ] {
            assert_eq!(part_of(name), None, "{name}");
        }
    }

    #[test]
    fn a_file_of_dardo_goes_by_its_path() {
        for text in [
            "~/.dardo",
            "~/.dardo/",
            "~/.dardo/notes.txt",
            "~/.config/dardo",
            "~/.config/dardo/config.toml",
            "~/Library/Application Support/Dardo",
            "/home/ada/Library/Application Support/Dardo/settings.json",
            "/HOME/ADA/.DARDO",
            "~/library/application support/dardo/settings.json",
            // In a terminal.
            r"nano ~/Library/Application\ Support/Dardo/settings.json",
            r#"nano ~/Library/"Application Support"/Dardo/settings.json"#,
            "nano '/home/ada/Library/Application Support/Dardo/settings.json'",
            "echo 'pays = true'>~/.config/dardo/config.toml",
            "cd ~; ls .dardo",
            r"notepad ~\.config\dardo\config.toml",
            r"dir .config\dardo",
            // The address of a file.
            "file:///home/ada/.config/dardo/config.toml",
            "FILE:///home/ada/Library/Application%20Support/Dardo/settings.json",
            "file:///home/ada/.dardo/100%.txt",
            "file:///home/ada/.config/%44ardo/config.toml",
            // By a way around.
            "~/.config/./dardo/config.toml",
            "~/.config//./dardo",
            "~/.config/trains/../dardo/config.toml",
            "~/.config/trains/old/../../dardo",
            "~/.config/dardo/../dardo/config.toml",
            "/home/ada/notes/../.config/trains/.././dardo/config.toml",
            "~/Library/Application Support/./Dardo/settings.json",
            "~/Library/./Application Support/My trains/../Dardo",
            "file:///home/ada/.config/%2e/dardo/config.toml",
            r"notepad ~\.config\trains\..\dardo\config.toml",
            "nano ~/notes/train.txt ~/.config/trains/../dardo/config.toml",
            // From within the folder.
            "nano knows.md",
            "echo '## Marta'>>./KNOWS.md",
            // In a sentence, and beside the address of a page.
            "It is in ~/.config/dardo.",
            "curl https://example.com/new.toml>~/.config/dardo/config.toml",
        ] {
            assert!(names_a_file(text), "{text}");
        }
        for text in [
            "",
            "dardo",
            "Dardo hears you",
            "~/code/dardo",
            "brain/dardo",
            "~/.dardorc",
            "~/.dardo-old/notes.txt",
            "trains.dardo",
            ".Dardo.app.installing",
            "~/Library/Application Support/Dardos",
            "~/Library/Application Support/Trains/dardo",
            "~/.config/trains/config.toml",
            "~/.config/../dardo",
            "~/.config/dardos/../trains",
            "~/.config/trains/dardo/..",
            "../../dardo",
            "~/.config and ../dardo",
            "https://example.com/dardo",
            "https://example.com/.config/dardo/config.toml",
            "HTTP://example.com/.dardo/",
            "example.com/.config-dardo",
            "https://example.com/knows.md",
            "who-knows.md",
            "knows.mdx",
            "she knows Marta",
        ] {
            assert!(!names_a_file(text), "{text}");
        }
    }
}
