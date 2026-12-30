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
    /// It comes into that one.
    folder: String,
    /// Where the whole one may come to lie, the likeliest place first.
    whole: Vec<String>,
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
            folder: folder.to_owned(),
            whole: names.iter().map(|name| format!("{folder}/{name}")).collect(),
        }
    }
}

/// "Unconfirmed 640340", as Chrome says it in the language of the Mac, before
/// it knows where the file is to go.
fn is_unnamed(name: &str) -> bool {
    let is_number = |word: &str| !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit());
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

/// Where a file lies, by its number: that stays when it is called otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lies {
    At(String),
    /// It was deleted.
    Nowhere,
    /// Its disk does not say, or nobody may ask.
    Unknown,
}

/// One that comes in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    file: u64,
    path: String,
    size: u64,
    /// Whatever its program wrote when it was at work last.
    all: Vec<u64>,
}

impl Download {
    pub fn new(file: u64, path: &str) -> Download {
        Download {
            file,
            path: path.to_owned(),
            size: 0,
            all: vec![],
        }
    }

    /// What it is called, once it is whole.
    pub fn name(&self) -> Option<&str> {
        let is_whole = part(&self.path).is_none();
        self.path.rsplit('/').next().filter(|_| is_whole)
    }

    /// `open`: what its program writes now. That is all that is asked while it
    /// comes in: `at` and `lies` only once nobody writes it any more. `lies`
    /// gets a folder of the same disk with the number.
    pub fn sees(&mut self, open: &[Open], at: impl Fn(&str) -> At, lies: impl Fn(u64, &str) -> Lies) -> Seen {
        if let Some(now) = open.iter().find(|one| one.file == self.file) {
            (self.path, self.size) = (now.path.clone(), now.size);
            self.all = open.iter().map(|one| one.file).collect();
            return match part(&self.path) {
                Some(_) => Seen::Works(Some(self.size)),
                // It has its own name, and its browser only writes down where
                // it came from.
                None => Seen::Is(Sign::Well),
            };
        }
        let Some(Part { folder, whole, .. }) = part(&self.path) else {
            return Seen::Is(Sign::Well);
        };
        let lies = lies(self.file, &folder);
        if let Lies::At(path) = lies {
            self.path = path;
            return Seen::Is(match part(&self.path) {
                // Whatever its browser calls it now: nobody has to guess that.
                None => Sign::Well,
                Some(_) if is_thrown_away(&self.path) => Sign::Stopped,
                // It broke off, and browsers try once more by themselves.
                Some(_) => Sign::Still,
            });
        }
        let left = at(&self.path);
        let there: Vec<At> = whole.iter().map(|path| at(path)).collect();
        // Another number: it was put together on another disk first.
        let is_whole = |one: &At| match *one {
            At::There { file, .. } if file == self.file => true,
            At::There { size, .. } => left == At::Gone && size > 0 && size >= self.size,
            At::Gone | At::Unknown => false,
        };
        if let Some(one) = there.iter().position(is_whole) {
            self.path.clone_from(&whole[one]);
            return Seen::Is(Sign::Well);
        }
        // One that has a name comes back under the same.
        let was_deleted = whole.is_empty() && lies == Lies::Nowhere;
        if was_deleted && let Some(anew) = self.anew(open, &folder) {
            (self.file, self.path, self.size) = (anew.file, anew.path.clone(), anew.size);
            return Seen::Works(Some(self.size));
        }
        Seen::Is(match left {
            At::There { file, .. } => {
                // Another one that its browser has put in its place.
                self.file = file;
                Sign::Still
            }
            // Nobody knows what it would have been called. But whoever gives a
            // file its name does not delete it.
            _ if was_deleted => Sign::Stopped,
            _ if whole.is_empty() || there.contains(&At::Unknown) || left == At::Unknown => Sign::Over,
            _ => Sign::Stopped,
        })
    }

    /// Some servers cannot go on where it broke off. Then its browser deletes
    /// what there is and begins again, in another file.
    fn anew<'a>(&self, open: &'a [Open], folder: &str) -> Option<&'a Open> {
        let is_new = |one: &Open| !self.all.is_empty() && !self.all.contains(&one.file);
        let comes_there = |one: &Open| part(&one.path).is_some_and(|part| part.folder == folder);
        open.iter().find(|one| is_new(one) && comes_there(one))
    }
}

/// Each disk has a folder for that: ".Trash", and ".Trashes" on all but the
/// first.
fn is_thrown_away(path: &str) -> bool {
    path.split('/').any(|folder| matches!(folder, ".Trash" | ".Trashes"))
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
            "/Downloads/Unconfirmed 84.crdownload",
        ] {
            assert_eq!(called(path), (None, vec![]), "{path}");
        }
    }

    const PART: &str = "/Downloads/film.mp4.crdownload";
    const WHOLE: &str = "/Downloads/film.mp4";
    /// As Chrome calls it from its first byte to its last.
    const UNNAMED: &str = "/Downloads/Unconfirmed 640340.crdownload";

    fn open(path: &str, size: u64) -> Vec<Open> {
        vec![Open {
            file: 7,
            path: path.into(),
            size,
        }]
    }

    /// What is on the disk, with the number and the size of each file.
    type Left<'a> = [(&'a str, u64, u64)];

    fn at(left: &Left) -> impl Fn(&str) -> At {
        |path| {
            let one = left.iter().find(|(at, ..)| *at == path);
            one.map_or(At::Gone, |&(_, file, size)| At::There { file, size })
        }
    }

    fn lies(left: &Left) -> impl Fn(u64, &str) -> Lies {
        |file, folder| {
            assert_eq!(folder, "/Downloads");
            let one = left.iter().find(|(_, its, _)| *its == file);
            one.map_or(Lies::Nowhere, |(at, ..)| Lies::At((*at).into()))
        }
    }

    fn does_not_say(_: u64, _: &str) -> Lies {
        Lies::Unknown
    }

    /// What there is to see once nobody writes there, and what it is called.
    fn once_closed(was: &str, left: &Left) -> (Seen, Option<String>) {
        let mut film = Download::new(7, was);
        let nobody_asks = |_: &str| unreachable!("it is still on its way");
        film.sees(&open(was, 900), nobody_asks, |_, _| {
            unreachable!("it is still on its way")
        });
        let seen = film.sees(&[], at(left), lies(left));
        (seen, film.name().map(str::to_owned))
    }

    /// The same for one with a name, also on a disk that says nothing of its
    /// numbers.
    fn film_once_closed(left: &Left) -> Seen {
        let mut film = Download::new(7, PART);
        film.size = 900;
        let seen = film.sees(&[], at(left), does_not_say);
        assert_eq!(once_closed(PART, left).0, seen);
        seen
    }

    #[test]
    fn it_is_over_once_the_file_has_its_own_name() {
        assert_eq!(film_once_closed(&[(WHOLE, 7, 1000)]), Seen::Is(Sign::Well));
        // Put together on another disk first.
        assert_eq!(film_once_closed(&[(WHOLE, 9, 1000)]), Seen::Is(Sign::Well));
        // Its browser still has it open to write down where it came from.
        let mut film = Download::new(7, PART);
        assert_eq!(film.name(), None);
        assert_eq!(
            film.sees(&open(WHOLE, 1000), |_| At::Unknown, does_not_say),
            Seen::Is(Sign::Well)
        );
        assert_eq!(film.name(), Some("film.mp4"));
    }

    /// Chrome says it only at the end, and any browser takes another one where
    /// a file is called like that.
    #[test]
    fn its_number_finds_it_by_whatever_name_it_gets() {
        for (was, is) in [
            (UNNAMED, "film.mp4"),
            (PART, "film (1).mp4"),
            ("/Downloads/report.Ab12Cd34.pdf.part", "report(1).pdf"),
            ("/Downloads/report.pdf.download/report.pdf", "report-2.pdf"),
        ] {
            let left = [
                (WHOLE, 3, 5000),
                ("/Downloads/report.pdf", 4, 5000),
                (&*format!("/Downloads/{is}"), 7, 1000),
            ];
            let left = if was == UNNAMED { &left[2..] } else { &left[..] };
            assert_eq!(once_closed(was, left), (Seen::Is(Sign::Well), Some(is.into())), "{was}");
        }
        // Where the disk does not say it, by the likeliest name.
        let mut film = Download::new(7, PART);
        let left = [(WHOLE, 9, 1000)];
        assert_eq!(film.sees(&[], at(&left), does_not_say), Seen::Is(Sign::Well));
        assert_eq!(film.name(), Some("film.mp4"));
    }

    #[test]
    fn a_file_of_that_name_from_before_is_not_the_one() {
        // Smaller than what had come in: it lay there already.
        assert_eq!(film_once_closed(&[(WHOLE, 9, 100)]), Seen::Is(Sign::Stopped));
        // Firefox puts an empty one there at the beginning.
        assert_eq!(
            film_once_closed(&[(WHOLE, 9, 0), (PART, 7, 900)]),
            Seen::Is(Sign::Still)
        );
        assert_eq!(
            film_once_closed(&[(WHOLE, 9, 1000), (PART, 7, 900)]),
            Seen::Is(Sign::Still)
        );
    }

    #[test]
    fn one_that_was_called_off_is_not_over() {
        assert_eq!(film_once_closed(&[]), Seen::Is(Sign::Stopped));
        assert_eq!(once_closed(UNNAMED, &[]), (Seen::Is(Sign::Stopped), None));
        // Safari keeps what there is of it until somebody throws that away.
        let safari = "/Downloads/film.mp4.download/film.mp4";
        let thrown_away = [("/Ada/.Trash/film.mp4.download/film.mp4", 7, 900)];
        assert_eq!(once_closed(safari, &thrown_away).0, Seen::Is(Sign::Stopped));
        // It was whole before.
        let thrown_away = [("/Volumes/Films/.Trashes/501/film.mp4", 7, 900)];
        assert_eq!(once_closed(safari, &thrown_away).0, Seen::Is(Sign::Well));
    }

    #[test]
    fn one_that_broke_off_can_still_go_on() {
        assert_eq!(film_once_closed(&[(PART, 7, 900)]), Seen::Is(Sign::Still));
    }

    /// The server sent it again from its beginning.
    #[test]
    fn one_that_begins_again_is_the_same() {
        let other = Open {
            file: 3,
            path: "/Downloads/Unconfirmed 72119.crdownload".into(),
            size: 5000,
        };
        let anew = Open {
            file: 8,
            path: "/Downloads/Unconfirmed 98425.crdownload".into(),
            size: 10,
        };
        let elsewhere = Open {
            path: "/Films/Unconfirmed 1234.crdownload".into(),
            ..anew.clone()
        };
        let mut film = Download::new(7, UNNAMED);
        let sees = |film: &mut Download, open: &[Open], left: &Left| film.sees(open, at(left), lies(left));
        // After a restart of whoever follows it nobody knows which one is new.
        assert_eq!(
            sees(&mut film, &[other.clone(), anew.clone()], &[]),
            Seen::Is(Sign::Stopped)
        );
        let both = [other.clone(), open(UNNAMED, 900).remove(0)];
        assert_eq!(sees(&mut film, &both, &[]), Seen::Works(Some(900)));
        assert_eq!(
            sees(&mut film, &[other.clone(), elsewhere], &[]),
            Seen::Is(Sign::Stopped)
        );
        assert_eq!(sees(&mut film, &[other.clone(), anew], &[]), Seen::Works(Some(10)));
        let left = [(WHOLE, 8, 1000)];
        assert_eq!(sees(&mut film, &[other], &left), Seen::Is(Sign::Well));
        // Or it has put another one in its place.
        let mut film = Download::new(7, UNNAMED);
        assert_eq!(sees(&mut film, &[], &[(UNNAMED, 8, 900)]), Seen::Is(Sign::Still));
        assert_eq!(sees(&mut film, &[], &left), Seen::Is(Sign::Well));
    }

    #[test]
    fn where_nobody_may_look_nobody_knows() {
        let mut film = Download::new(7, PART);
        assert_eq!(film.sees(&[], |_| At::Unknown, does_not_say), Seen::Is(Sign::Over));
        let of = |path: &str| if path == WHOLE { At::Unknown } else { At::Gone };
        assert_eq!(film.sees(&[], of, does_not_say), Seen::Is(Sign::Over));
        // Nobody knows what it would have been called.
        let mut unnamed = Download::new(7, UNNAMED);
        assert_eq!(unnamed.sees(&[], |_| At::Gone, does_not_say), Seen::Is(Sign::Over));
        assert_eq!(unnamed.name(), None);
    }

    #[test]
    fn its_name_can_change_on_the_way() {
        let mut film = Download::new(7, UNNAMED);
        let is_open = open(PART, 10);
        assert_eq!(
            film.sees(&is_open, |_| At::Unknown, does_not_say),
            Seen::Works(Some(10))
        );
        let left = [(WHOLE, 7, 1000)];
        assert_eq!(film.sees(&[], at(&left), does_not_say), Seen::Is(Sign::Well));
        // Also while nobody has it open.
        let mut film = Download::new(7, UNNAMED);
        let left = [("/Downloads/Unconfirmed 98425.crdownload", 7, 10)];
        assert_eq!(film.sees(&[], at(&left), lies(&left)), Seen::Is(Sign::Still));
        let left = [(WHOLE, 7, 1000)];
        assert_eq!(film.sees(&[], at(&left), lies(&left)), Seen::Is(Sign::Well));
    }
}
