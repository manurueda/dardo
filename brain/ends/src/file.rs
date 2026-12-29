//! A file that is still on its way: what it is called once it is whole, and
//! what became of it.

use dardo_protocol::ends::Sign;

use crate::follow::Seen;

/// Browsers write a download under such a name, and give it its own once all
/// of it is there.
const ENDINGS: [&str; 5] = [".crdownload", ".opdownload", ".partial", ".part", ".download"];

/// Firefox puts so many letters before the ending, so that no two are called
/// the same: "report.Ab12Cd34.pdf.part".
const MADE_UP: usize = 8;

/// A file that is not whole yet, by its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// `None`: its browser has not given it one yet.
    pub name: Option<String>,
    /// Where the whole one may come to lie, the likeliest place first.
    pub whole: Vec<String>,
}

/// `None`: that is no such file.
pub fn part(path: &str) -> Option<Part> {
    let (folder, name) = path.rsplit_once('/')?;
    // Safari has a folder for each: "report.pdf.download/report.pdf".
    if let Some((above, of)) = folder.rsplit_once('/')
        && of.ends_with(".download")
    {
        return (name != "Info.plist").then(|| Part::called(above, vec![name]));
    }
    let bare = ENDINGS.iter().find_map(|ending| name.strip_suffix(ending))?;
    if is_unnamed(bare) {
        return Some(Part::called(folder, vec![]));
    }
    let own = without_made_up(bare);
    Some(Part::called(folder, own.as_deref().into_iter().chain([bare]).collect()))
}

impl Part {
    fn called(folder: &str, names: Vec<&str>) -> Part {
        Part {
            name: names.first().map(|name| (*name).to_owned()),
            whole: names.iter().map(|name| format!("{folder}/{name}")).collect(),
        }
    }
}

/// "Unconfirmed 640340", as Chrome says it in the language of the Mac, before
/// it knows where the file is to go.
fn is_unnamed(name: &str) -> bool {
    let is_number = |word: &str| word.len() >= 4 && word.bytes().all(|b| b.is_ascii_digit());
    !name.contains('.') && name.rsplit_once(' ').is_some_and(|(_, last)| is_number(last))
}

/// "report.Ab12Cd34.pdf" is "report.pdf". A day such as 20270102 stays.
fn without_made_up(name: &str) -> Option<String> {
    let is_made_up = |word: &str| {
        word.len() == MADE_UP
            && word
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            && !word.bytes().all(|b| b.is_ascii_digit())
    };
    let (rest, ending) = name.rsplit_once('.')?;
    let (own, word) = rest.rsplit_once('.')?;
    is_made_up(word).then(|| format!("{own}.{ending}"))
}

/// A file that a program has open to write in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    /// Its number on the disk, which stays when it is called otherwise.
    pub file: u64,
    pub path: String,
    pub size: u64,
}

/// What is at a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    There {
        file: u64,
        size: u64,
    },
    Gone,
    /// Nobody may look there.
    Unknown,
}

/// One that comes in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    file: u64,
    path: String,
    size: u64,
}

impl Download {
    pub fn new(file: u64, path: &str) -> Download {
        Download {
            file,
            path: path.to_owned(),
            size: 0,
        }
    }

    /// `open`: what its program writes now. That is all that is asked while it
    /// comes in: `at` only once nobody writes it any more.
    pub fn sees(&mut self, open: &[Open], at: impl Fn(&str) -> At) -> Seen {
        if let Some(now) = open.iter().find(|one| one.file == self.file) {
            (self.path, self.size) = (now.path.clone(), now.size);
            return match part(&self.path) {
                Some(_) => Seen::Works(Some(self.size)),
                // It has its own name, and its browser only writes down where
                // it came from.
                None => Seen::Is(Sign::Well),
            };
        }
        let left = at(&self.path);
        let whole = part(&self.path).map_or(vec![self.path.clone()], |part| part.whole);
        let whole: Vec<At> = whole.iter().map(|path| at(path)).collect();
        // Another number: it was put together on another disk first.
        let is_whole = |one: &At| match *one {
            At::There { file, .. } if file == self.file => true,
            At::There { size, .. } => left == At::Gone && size > 0 && size >= self.size,
            At::Gone | At::Unknown => false,
        };
        Seen::Is(match left {
            _ if whole.iter().any(is_whole) => Sign::Well,
            // It broke off, and browsers try once more by themselves.
            At::There { .. } => Sign::Still,
            _ if whole.is_empty() || whole.contains(&At::Unknown) || left == At::Unknown => Sign::Over,
            _ => Sign::Stopped,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn called(path: &str) -> (Option<String>, Vec<String>) {
        let part = part(path).unwrap_or_else(|| panic!("{path} is one"));
        (part.name, part.whole)
    }

    #[test]
    fn each_browser_has_a_name_of_its_own_for_what_is_not_whole() {
        for (path, name) in [
            ("/Downloads/report.pdf.crdownload", "report.pdf"),
            ("/Downloads/report.pdf.opdownload", "report.pdf"),
            ("/Downloads/report.pdf.part", "report.pdf"),
            ("/Downloads/report.pdf.download", "report.pdf"),
            ("/Downloads/report.pdf.download/report.pdf", "report.pdf"),
            ("/Downloads/Goal 2027.crdownload/x.pdf.crdownload", "x.pdf"),
            ("/Downloads/report.20270102.pdf.part", "report.20270102.pdf"),
            ("/Downloads/Chapter 12.mp4.crdownload", "Chapter 12.mp4"),
        ] {
            let whole = format!("/Downloads/{name}").replace("/x.pdf", "/Goal 2027.crdownload/x.pdf");
            assert_eq!(called(path), (Some(name.into()), vec![whole]), "{path}");
        }
        let both = vec!["/Downloads/report.pdf".into(), "/Downloads/report.Ab12Cd_4.pdf".into()];
        assert_eq!(
            called("/Downloads/report.Ab12Cd_4.pdf.part"),
            (Some("report.pdf".into()), both)
        );
        for path in [
            "/Downloads/report.pdf",
            "/Downloads/partial",
            "/Downloads/report.pdf.download/Info.plist",
            "report.part",
            "/x/download",
        ] {
            assert_eq!(part(path), None, "{path}");
        }
    }

    #[test]
    fn chrome_has_no_name_for_it_at_first_in_any_language() {
        for path in [
            "/Downloads/Unconfirmed 640340.crdownload",
            "/Downloads/Sin confirmar 640340.crdownload",
        ] {
            assert_eq!(called(path), (None, vec![]), "{path}");
        }
    }

    const PART: &str = "/Downloads/film.mp4.crdownload";
    const WHOLE: &str = "/Downloads/film.mp4";

    fn open(path: &str, size: u64) -> Vec<Open> {
        vec![Open {
            file: 7,
            path: path.into(),
            size,
        }]
    }

    /// What is on the disk once nobody writes there, with the number and the
    /// size of each file.
    fn once_closed(left: &[(&str, u64, u64)]) -> Seen {
        let mut film = Download::new(7, PART);
        film.sees(&open(PART, 900), |_| unreachable!("it is still on its way"));
        film.sees(&[], |path| {
            let one = left.iter().find(|(at, ..)| *at == path);
            one.map_or(At::Gone, |&(_, file, size)| At::There { file, size })
        })
    }

    #[test]
    fn it_is_over_once_the_file_has_its_own_name() {
        assert_eq!(once_closed(&[(WHOLE, 7, 1000)]), Seen::Is(Sign::Well));
        // Put together on another disk first.
        assert_eq!(once_closed(&[(WHOLE, 9, 1000)]), Seen::Is(Sign::Well));
        // Its browser still has it open to write down where it came from.
        let mut film = Download::new(7, PART);
        assert_eq!(film.sees(&open(WHOLE, 1000), |_| At::Unknown), Seen::Is(Sign::Well));
    }

    #[test]
    fn a_file_of_that_name_from_before_is_not_the_one() {
        // Smaller than what had come in: it lay there already.
        assert_eq!(once_closed(&[(WHOLE, 9, 100)]), Seen::Is(Sign::Stopped));
        // Firefox puts an empty one there at the beginning.
        assert_eq!(once_closed(&[(WHOLE, 9, 0), (PART, 7, 900)]), Seen::Is(Sign::Still));
        assert_eq!(once_closed(&[(WHOLE, 9, 1000), (PART, 7, 900)]), Seen::Is(Sign::Still));
    }

    #[test]
    fn one_that_was_called_off_is_not_over() {
        assert_eq!(once_closed(&[]), Seen::Is(Sign::Stopped));
    }

    #[test]
    fn one_that_broke_off_can_still_go_on() {
        assert_eq!(once_closed(&[(PART, 7, 900)]), Seen::Is(Sign::Still));
    }

    #[test]
    fn where_nobody_may_look_nobody_knows() {
        let mut film = Download::new(7, PART);
        assert_eq!(film.sees(&[], |_| At::Unknown), Seen::Is(Sign::Over));
        let of = |path: &str| if path == WHOLE { At::Unknown } else { At::Gone };
        assert_eq!(film.sees(&[], of), Seen::Is(Sign::Over));
        // Nobody knows what it would have been called.
        let mut unnamed = Download::new(7, "/Downloads/Unconfirmed 640340.crdownload");
        assert_eq!(unnamed.sees(&[], |_| At::Gone), Seen::Is(Sign::Over));
    }

    #[test]
    fn its_name_can_change_on_the_way() {
        let mut film = Download::new(7, "/Downloads/Unconfirmed 640340.crdownload");
        assert_eq!(film.sees(&open(PART, 10), |_| At::Unknown), Seen::Works(Some(10)));
        let whole = |path: &str| match path {
            WHOLE => At::There { file: 7, size: 1000 },
            _ => At::Gone,
        };
        assert_eq!(film.sees(&[], whole), Seen::Is(Sign::Well));
    }
}
