//! What `open` opens while they still talk: a page of the settings, a window of Dardo, the draft of a mail, a page of the
//! web that only shows itself, a folder, a document, an app. It is a list of what may: a file of a kind that is not on it
//! waits, for some do something by being opened.

use std::sync::LazyLock;

use dardo_lines::itself::part_of;
use dardo_lines::links::{is_link, link_error};
use dardo_lines::paths::is_path;
use dardo_lines::settings::page_of;
use dardo_text::text::{lower, strip};
use dardo_text::unicode::without_marks;
use regex::Regex;

use super::address::acts;
use super::{Way, address};
use crate::linear::any_word;
use crate::words::{as_read, has, risky};

/// How the names of documents end that their app only shows. What is missing does more: a page (`html`, `svg`,
/// `webarchive`) runs what is in it, `ics` and `vcf` go into a calendar and an address book, a song goes into the library,
/// an archive unpacks, a file with macros (`docm`, `xlsm`) runs them, and one of the old kinds (`doc`, `xls`, `ppt`) does
/// not even say whether it has some. A book (`epub`) goes into the library, on all their devices. A film (`mov`, `mp4`)
/// begins by itself in some players, and while they still talk the microphone would hear it, too.
#[rustfmt::skip]
const DOCUMENTS: &[&str] = &[
    "pdf", "txt", "text", "md", "markdown", "rtf", "rtfd", "docx", "odt", "pages",
    "xlsx", "ods", "csv", "tsv", "numbers", "pptx", "odp", "key",
    "png", "jpg", "jpeg", "heic", "heif", "gif", "tif", "tiff", "webp", "bmp",
    "log", "json", "xml", "yaml", "yml", "toml",
];

/// Folders for programs, in small letters. What is in them has no ending, and is no plain text.
const FOR_PROGRAMS: [&str; 4] = ["bin", "sbin", "libexec", "macos"];

/// Words in the name of an app that may do its work by being opened, "back up" also as "backup" and "back-up". Siri
/// listens, and would take their words for a request, and what they dictate somewhere else is none. By the programs in the
/// last row others get into this computer as long as they are open.
///
/// No list of names is ever complete: whether a program that does not run yet may be started, the app for the Mac decides by
/// its id. That is so for one that somebody made from a script, too, and its name says so at best.
#[rustfmt::skip]
const DOES_ITS_WORK: &[&str] = &[
    "siri", "screen saver", "install", "installer", "uninstall", "uninstaller", "update", "updater", "autoupdate",
    "back up", "erase", "reset", "restart", "reboot", "shut down", "log out", "sign out", "lock", "sleep", "migration",
    "run", "record", "recorder", "recording", "dictation", "sync",
    "teamviewer", "anydesk", "rustdesk", "remote desktop",
];

/// What chats are called: the one of a Mac has a name in each language. The last chat comes up with them and counts as read,
/// and the other side sees that. The app for the Mac goes by their ids as well.
const CHATS: &str = "whatsapp|messenger|telegram|signal|slack|discord|teams|instagram|wechat|kakaotalk|viber|google ?chat|\
     messages|mensajes|missatges|mensagens|messaggi|mesaje|nachrichten|berichten|meddelanden|beskeder|meldinger|viestit|\
     wiadomosci|zpravy|spravy|uzenetek|poruke|mesajlar|μηνυματα|сообщения|повідомлення|הודעות|الرسائل|संदेश|ข้อความ|\
     tin nhan|pesan|mesej|信息|訊息|メッセージ|메시지";

/// `None`: it waits. `said`: what they have said for this order.
pub(super) fn way(name: &str, to_read: bool, said: &str) -> Option<Way> {
    let name = strip(name);
    match () {
        () if is_link(name) => of_link(name, to_read, said),
        // Before the settings: "~/settings/tidy.command" has their word in it, and is none of their pages.
        () if is_path(name) => is_only_shown(name).then_some(Way::Opens),
        () if page_of(name).is_some() || part_of(name).is_some() => Some(Way::Opens),
        () => (is_harmless(name) && !is_a_chat(name)).then_some(Way::Opens),
    }
}

/// `name`: of an app, a window or a tab. It has the name of a chat in it, as a word of its own.
pub(super) fn is_a_chat(name: &str) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| any_word(CHATS));
    has(&WORDS, &as_read(name))
}

fn of_link(link: &str, to_read: bool, said: &str) -> Option<Way> {
    let (scheme, _) = link.split_once(':')?;
    let is_right = link_error(link).is_none();
    match lower(scheme).as_str() {
        // It is a draft, and nobody sends it.
        "mailto" if is_right => Some(Way::Opens),
        "http" | "https" if is_right && (address::only_shows(link) || address::is_named(link, said)) => {
            Some(if to_read { Way::Looks } else { Way::Opens })
        }
        _ => None,
    }
}

/// What lies at this path is a folder or a document. Without an ending it is a folder or a plain text, unless it lies among
/// programs. The app for the Mac opens none of those by its path, wherever it lies.
fn is_only_shown(path: &str) -> bool {
    let mut parts = path.split('/').filter(|part| !part.is_empty());
    // Keys and settings lie where a name begins with a dot, and after ".." the path says nothing of where it ends.
    if parts.clone().any(|part| part.starts_with('.')) {
        return false;
    }
    match parts.next_back().map(|last| last.rsplit_once('.')) {
        Some(Some((_, ending))) => DOCUMENTS.contains(&lower(ending).as_str()),
        Some(None) => !parts.any(|folder| FOR_PROGRAMS.contains(&lower(folder).as_str())),
        None => true,
    }
}

/// The name of an app or a folder, with no word in it for something that cannot be taken back.
fn is_harmless(name: &str) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| any_word(&DOES_ITS_WORK.join("|").replace(' ', r"[\s-]*")));
    // Of "notes/plan.pdf" nobody knows where it begins, so it is neither.
    let is_a_name = !name.contains(['/', '\\']);
    let read = as_read(name);
    // Who makes an app from a script calls it by what it does: "Call the office".
    let says_an_act = || acts(&without_marks(&read));
    is_a_name && !risky(name) && !has(&WORDS, &read) && !says_an_act()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where nobody named anything.
    fn way(name: &str, to_read: bool) -> Option<Way> {
        super::way(name, to_read, "")
    }

    #[test]
    fn what_shows_itself_and_does_no_more_opens() {
        for name in [
            "Notes",
            "Visual Studio Code",
            "Downloads",
            "la carpeta Música",
            "メモ",
            // Pages of the settings, whatever words they are called by.
            "Bluetooth settings",
            "Ajustes de Bluetooth",
            "Login Items settings",
            // Windows of Dardo.
            "Dardo",
            "el historial de Dardo",
            "mailto:ana@example.org?subject=Night%20trains",
            " MAILTO:ana@example.org ",
            // Folders and plain texts.
            "~",
            "/",
            "~/recipes",
            "~/my recipes/",
            "/trains/readme",
            " ~/recipes/bread.md ",
            // The folder itself, and a document in it.
            "~/bin",
            "~/bin/trains.md",
        ] {
            assert_eq!(way(name, false), Some(Way::Opens), "{name}");
        }
        for ending in DOCUMENTS {
            let capitals = ending.to_uppercase();
            for path in [
                format!("~/trains/plan.{ending}"),
                format!("/trains/v1.2/Plan.{capitals}"),
            ] {
                assert_eq!(way(&path, false), Some(Way::Opens), "{path}");
            }
        }
    }

    #[test]
    fn a_path_that_leads_to_more_than_a_document_waits() {
        for path in [
            // What is hidden, also where its name has the word for the settings in it.
            "~/.keys/notes.txt",
            "~/.keys/settings",
            "~/trains/.plan.pdf",
            // It ends somewhere else than it says.
            "~/recipes/../trains.txt",
            "~/./trains.txt",
            "~/..",
            // It does something by being opened.
            "~/cake.html",
            "~/cake.svg",
            "~/cake.webarchive",
            "~/trains.ics",
            "~/Theo.vcf",
            "~/night-train.mp3",
            "~/night-train.mov",
            "~/night-train.MP4",
            "~/night-train.m4v",
            "~/night-train.mkv",
            "~/night-train.webm",
            "~/recipes.zip",
            "~/letter.docm",
            "~/costs.xlsm",
            "~/letter.doc",
            "~/costs.xls",
            "~/trains.ppt",
            "~/bread.epub",
            "~/planner.dmg",
            "~/tidy.command",
            "~/settings/tidy.command",
            "~/dardo/tidy.command/settings.sh",
            "~/Planner.app",
            "~/Planner.app/",
            "~/bin/tidy",
            "/opt/trains/bin/plan/",
            "/usr/sbin/tidy",
            "/Applications/Planner.app/Contents/MacOS/Planner",
            // Nobody knows such a kind.
            "~/sums.v2",
            "~/plan.",
        ] {
            assert_eq!(way(path, false), None, "{path}");
        }
    }

    /// Which pages are known is said in `address`.
    #[test]
    fn a_page_opens_when_it_is_known_or_they_have_named_it() {
        for (link, said, opens) in [
            (" HTTPS://en.wikipedia.org/wiki/Night_train", "", true),
            ("https://example.org/", "Open example and", true),
            ("https://example.org/", "Open the page and", false),
            ("https://example.org/recipes", "Open the recipes of example and", false),
        ] {
            for (to_read, way) in [(false, Way::Opens), (true, Way::Looks)] {
                assert_eq!(super::way(link, to_read, said), opens.then_some(way), "{link}: {said}");
            }
        }
        for link in [
            // Something is wrong in it.
            "https://ana@example.org/",
            "https://example.org/a b",
            "https:example.org",
            "mailto:ana@example.org?cc=theo@example.org",
            "mailto:ana@example.org,theo@example.org",
            // It calls, or nobody knows what it does.
            "facetime:ana@example.org",
            "tel:+12025550143",
            "file:///trains/plan.pdf",
            "x-apple.systempreferences:com.apple.Sound-Settings.extension",
            "localhost:3000",
        ] {
            for to_read in [false, true] {
                assert_eq!(way(link, to_read), None, "{link}");
            }
        }
    }

    #[test]
    fn a_chat_does_not_come_up() {
        for name in [
            "WhatsApp",
            "Microsoft Teams",
            "slack - trains",
            "Google Chat",
            "Telegram Lite",
            "Messages",
            "Wiadomości",
            "Сообщения",
            "Μηνύματα",
            "Tin nhắn",
            "ข้อความ",
            "メッセージ",
        ] {
            assert!(is_a_chat(name), "{name}");
            assert_eq!(way(name, false), None, "{name}");
        }
        // Only as a word of its own.
        for name in ["Google Chrome", "Signals of old railways", "Slackline", "Steamship"] {
            assert!(!is_a_chat(name), "{name}");
            assert_eq!(way(name, false), Some(Way::Opens), "{name}");
        }
        // A page of the settings is no chat.
        assert_eq!(way("Slack settings", false), Some(Way::Opens));
    }

    #[test]
    fn an_app_that_may_do_its_work_by_being_opened_waits() {
        for words in DOES_ITS_WORK {
            let (joined, hyphen) = (words.replace(' ', ""), words.replace(' ', "-"));
            for name in [
                words.to_string(),
                format!("Rail {joined}"),
                format!("{} 2", hyphen.to_uppercase()),
                format!("rail_{joined}"),
            ] {
                assert_eq!(way(&name, false), None, "{name}");
            }
        }
        for name in [
            "Send to Ana",
            "Delete old notes",
            "Pagar el tren",
            // With an accent, and with a letter that only looks like the one in Siri.
            "Résèt",
            "Ѕiri",
            "Voice recording",
            "Chrome Remote Desktop",
            // It says what it does, in any of the languages of an address.
            "Call the office",
            "Llama a la estación",
            "Schalte das Licht aus",
            "Turn the radio on",
            // By its id.
            "com.apple.siri.launcher",
            // Nobody knows where these begin.
            "notes/plan.pdf",
            "C:\\trains\\tidy.bat",
        ] {
            assert_eq!(way(name, false), None, "{name}");
        }
        // Only whole words count.
        for name in [
            "Runes",
            "Clock",
            "Sleepy trains",
            "Blockades",
            "Dictionary",
            "Remote trains",
            // It shows another computer, and lets nobody into this one.
            "Screen Sharing",
        ] {
            assert_eq!(way(name, false), Some(Way::Opens), "{name}");
        }
    }
}
