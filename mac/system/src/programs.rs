//! What this Mac says of its programs.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::io::{Error, ErrorKind};
use std::mem::{offset_of, size_of};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::time::Duration;
use std::{fs, mem, ptr};

use dardo_ends::file::{At, Lies, Open};
use dardo_ends::follow::Exit;
use dardo_ends::table::{Row, Table, Terminal};
use dardo_ends::thing::Born;

use crate::runs::{Exits, Runs};

/// So many more can begin between one question and the next.
const ROOM: usize = 64;
/// `PROC_PIDFDVNODEPATHINFO` and `FWRITE` of the headers of macOS.
const PATH_OF_A_FILE: c_int = 2;
const TO_WRITE: u32 = 2;
/// Of a program that is in no terminal.
const NO_TERMINAL: u32 = u32::MAX;
/// So many ends come with one question.
const AT_ONCE: usize = 16;

/// The programs of this Mac.
pub struct Programs;

impl Runs for Programs {
    fn table(&self) -> Table {
        Table(pids().into_iter().filter_map(row).collect())
    }

    fn lives(&self, one: Born) -> bool {
        row(one.pid).is_some_and(|row| row.born == one)
    }

    fn words(&self, pid: i32) -> Vec<String> {
        begun_with(pid).unwrap_or_default()
    }

    fn folder(&self, pid: i32) -> Option<String> {
        let paths: libc::proc_vnodepathinfo = info(pid, libc::PROC_PIDVNODEPATHINFO, 0)?;
        text(&paths.pvi_cdir.vip_path)
    }

    fn worked(&self, pid: i32) -> Option<u64> {
        let task: libc::proc_taskinfo = info(pid, libc::PROC_PIDTASKINFO, 0)?;
        Some(task.pti_total_user + task.pti_total_system)
    }

    fn writes(&self, pid: i32) -> Vec<Open> {
        let files = open_files(pid).into_iter();
        let files = files.filter(|one| one.proc_fdtype == libc::PROX_FDTYPE_VNODE as u32);
        files.filter_map(|one| written(pid, one.proc_fd)).collect()
    }

    fn at(&self, path: &str) -> At {
        match fs::metadata(path) {
            Ok(there) => At::There {
                file: there.ino(),
                size: there.len(),
            },
            Err(why) if why.kind() == ErrorKind::NotFound => At::Gone,
            Err(_) => At::Unknown,
        }
    }

    fn lies(&self, file: u64, folder: &str) -> Lies {
        let Some(disk) = disk_of(folder) else {
            return Lies::Unknown;
        };
        let mut path = [0_u8; libc::PATH_MAX as usize];
        // SAFETY: `path` has the room that it says, and `disk` is what macOS
        // calls that disk.
        let long = unsafe { fsgetpath(path.as_mut_ptr().cast(), path.len(), &raw const disk.f_fsid, file) };
        if long <= 0 {
            return match Error::last_os_error().kind() {
                ErrorKind::NotFound => Lies::Nowhere,
                // Not every kind of disk can say it.
                _ => Lies::Unknown,
            };
        }
        let path = CStr::from_bytes_until_nul(&path)
            .ok()
            .and_then(|path| path.to_str().ok());
        path.map_or(Lies::Unknown, |path| Lies::At(path.to_owned()))
    }

    fn exits(&self) -> Box<dyn Exits> {
        Box::new(Ends::new())
    }
}

fn pids() -> Vec<i32> {
    // SAFETY: with no room for them it only says how many there are.
    let many = unsafe { libc::proc_listallpids(ptr::null_mut(), 0) };
    let mut pids = vec![0i32; usize::try_from(many).unwrap_or(0) + ROOM];
    let size = mem::size_of_val(&pids[..]) as c_int;
    // SAFETY: `pids` is as long as `size` says.
    let many = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), size) };
    pids.truncate(usize::try_from(many).unwrap_or(0));
    pids
}

/// What macOS says of one program under that name. `None`: it says nothing, as
/// of one that belongs to somebody else.
fn info<T>(pid: i32, what: c_int, of: u64) -> Option<T> {
    // SAFETY: each `T` here is a struct of numbers, for which all zeros is a value.
    let mut told: T = unsafe { mem::zeroed() };
    let size = size_of::<T>() as c_int;
    // SAFETY: `told` is as long as `size` says.
    let written = unsafe { libc::proc_pidinfo(pid, what, of, (&raw mut told).cast(), size) };
    (written == size).then_some(told)
}

fn row(pid: i32) -> Option<Row> {
    let Some(told) = info::<libc::proc_bsdinfo>(pid, libc::PROC_PIDTBSDINFO, 0) else {
        return row_of_somebody(pid);
    };
    let terminal = (told.e_tdev != 0 && told.e_tdev != NO_TERMINAL).then_some(Terminal {
        number: told.e_tdev,
        front: told.e_tpgid as i32,
    });
    let row = Row {
        born: Born {
            pid,
            at: told.pbi_start_tvsec * 1_000_000 + told.pbi_start_tvusec,
        },
        parent: told.pbi_ppid as i32,
        group: told.pbi_pgid as i32,
        terminal,
    };
    // One that has ended stays there until whoever began it has asked.
    (told.pbi_status != libc::SZOMB).then_some(row)
}

/// Of a program that belongs to somebody else, as `login` and `sudo`, macOS says
/// less: not since when it runs, nor in which terminal.
fn row_of_somebody(pid: i32) -> Option<Row> {
    // SAFETY: a struct of numbers, for which all zeros is a value.
    let mut told: libc::proc_bsdshortinfo = unsafe { mem::zeroed() };
    let (what, size) = (libc::PROC_PIDT_SHORTBSDINFO, size_of_val(&told) as c_int);
    // SAFETY: `told` is as long as `size` says.
    let written = unsafe { libc::proc_pidinfo(pid, what, 0, (&raw mut told).cast(), size) };
    let has_all =
        usize::try_from(written).is_ok_and(|written| written > offset_of!(libc::proc_bsdshortinfo, pbsi_status));
    let is_there = has_all && told.pbsi_status != libc::SZOMB;
    is_there.then_some(Row {
        born: Born { pid, at: 0 },
        parent: told.pbsi_ppid as i32,
        group: told.pbsi_pgid as i32,
        terminal: None,
    })
}

/// `KERN_PROCARGS2` gives how many words there are, the path of the program,
/// zeros, the words, and then what the shell had set. Of that nothing is read.
fn begun_with(pid: i32) -> Option<Vec<String>> {
    let mut most: c_int = 0;
    let limit = [libc::CTL_KERN, libc::KERN_ARGMAX];
    // SAFETY: `most` is the number that this asks for.
    unsafe { ask(&limit, (&raw mut most).cast(), size_of::<c_int>()) }?;
    let mut told = vec![0u8; usize::try_from(most).ok()?];
    let of = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    // SAFETY: `told` is as long as it says.
    let long = unsafe { ask(&of, told.as_mut_ptr().cast(), told.len()) }?;
    words_in(told.get(..long)?)
}

/// # Safety
///
/// `to` points to `size` bytes.
unsafe fn ask(what: &[c_int], to: *mut c_void, size: usize) -> Option<usize> {
    let mut what = what.to_vec();
    let mut size = size;
    // SAFETY: `what` is as long as it says, and `to` by the promise of the caller.
    let failed = unsafe {
        libc::sysctl(
            what.as_mut_ptr(),
            what.len() as u32,
            to,
            &raw mut size,
            ptr::null_mut(),
            0,
        )
    };
    (failed == 0).then_some(size)
}

fn words_in(told: &[u8]) -> Option<Vec<String>> {
    let (many, rest) = told.split_first_chunk::<4>()?;
    let many = usize::try_from(i32::from_ne_bytes(*many)).ok()?;
    let path = rest.iter().position(|byte| *byte == 0)?;
    let first = path + rest[path..].iter().position(|byte| *byte != 0)?;
    let words = rest[first..].split(|byte| *byte == 0).take(many);
    Some(words.map(|word| String::from_utf8_lossy(word).into_owned()).collect())
}

fn open_files(pid: i32) -> Vec<libc::proc_fdinfo> {
    let one = size_of::<libc::proc_fdinfo>();
    // SAFETY: with no room for them it only says how much they need.
    let needs = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, ptr::null_mut(), 0) };
    let Ok(needs) = usize::try_from(needs) else {
        return vec![];
    };
    // SAFETY: a struct of numbers, for which all zeros is a value.
    let nothing: libc::proc_fdinfo = unsafe { mem::zeroed() };
    let mut files = vec![nothing; needs / one + ROOM];
    let size = mem::size_of_val(&files[..]) as c_int;
    // SAFETY: `files` is as long as `size` says.
    let written = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, files.as_mut_ptr().cast(), size) };
    files.truncate(usize::try_from(written).unwrap_or(0) / one);
    files
}

/// `vnode_fdinfowithpath` in the headers of macOS.
#[repr(C)]
struct OpenFile {
    flags: u32,
    status: u32,
    offset: i64,
    kind: i32,
    guard: u32,
    file: libc::vnode_info_path,
}

/// `None`: that one is only read, or closed by now.
fn written(pid: i32, number: i32) -> Option<Open> {
    // SAFETY: a struct of numbers, for which all zeros is a value.
    let mut told: OpenFile = unsafe { mem::zeroed() };
    let size = size_of::<OpenFile>() as c_int;
    // SAFETY: `told` is as long as `size` says.
    let written = unsafe { libc::proc_pidfdinfo(pid, number, PATH_OF_A_FILE, (&raw mut told).cast(), size) };
    let is_written = written == size && told.flags & TO_WRITE != 0;
    let stat = &told.file.vip_vi.vi_stat;
    is_written.then_some(())?;
    Some(Open {
        file: stat.vst_ino,
        path: text(&told.file.vip_path)?,
        size: u64::try_from(stat.vst_size).unwrap_or(0),
    })
}

/// `None`: there is no such folder.
fn disk_of(folder: &str) -> Option<libc::statfs> {
    let folder = CString::new(folder).ok()?;
    // SAFETY: a struct of numbers and letters, for which all zeros is a value.
    let mut disk: libc::statfs = unsafe { mem::zeroed() };
    // SAFETY: `folder` ends with a zero, and `disk` is what that asks for.
    let failed = unsafe { libc::statfs(folder.as_ptr(), &raw mut disk) };
    (failed == 0).then_some(disk)
}

unsafe extern "C" {
    /// In `sys/fsgetpath.h`: where the file of that number lies.
    fn fsgetpath(path: *mut c_char, room: libc::size_t, disk: *const libc::fsid_t, file: u64) -> libc::ssize_t;
}

/// `None`: there is none.
fn text(path: &[[c_char; 32]; 32]) -> Option<String> {
    let bytes: Vec<u8> = path.as_flattened().iter().map(|byte| *byte as u8).collect();
    let path = CStr::from_bytes_until_nul(&bytes).ok()?.to_str().ok()?;
    (!path.is_empty()).then(|| path.to_owned())
}

/// Hears from macOS how programs end.
struct Ends {
    /// `None`: this Mac has no room for one more. Then nobody hears how they end,
    /// only that they are gone.
    from: Option<OwnedFd>,
    heard: HashMap<i32, Born>,
}

impl Ends {
    fn new() -> Ends {
        // SAFETY: it takes nothing.
        let queue = unsafe { libc::kqueue() };
        // SAFETY: it is open, and nobody else has it.
        let from = (queue >= 0).then(|| unsafe { OwnedFd::from_raw_fd(queue) });
        Ends {
            from,
            heard: HashMap::new(),
        }
    }
}

impl Exits for Ends {
    fn hear(&mut self, one: Born) {
        let Some(from) = &self.from else { return };
        if self.heard.insert(one.pid, one) == Some(one) {
            return;
        }
        let wants = libc::kevent {
            ident: one.pid as usize,
            filter: libc::EVFILT_PROC,
            flags: libc::EV_ADD | libc::EV_ONESHOT,
            fflags: libc::NOTE_EXIT | libc::NOTE_EXITSTATUS,
            data: 0,
            udata: ptr::null_mut(),
        };
        // SAFETY: it reads one event and writes none.
        unsafe { libc::kevent(from.as_raw_fd(), &raw const wants, 1, ptr::null_mut(), 0, ptr::null()) };
    }

    fn next(&mut self, within: Duration) -> Vec<(Born, Exit)> {
        let Some(from) = &self.from else {
            std::thread::sleep(within);
            return vec![];
        };
        // SAFETY: numbers and a pointer that nobody reads, for which all zeros is a value.
        let mut ended: [libc::kevent; AT_ONCE] = unsafe { mem::zeroed() };
        let within = libc::timespec {
            tv_sec: within.as_secs() as libc::time_t,
            tv_nsec: within.subsec_nanos().into(),
        };
        // SAFETY: `ended` has room for as many as it says.
        let many = unsafe {
            let room = ended.as_mut_ptr();
            libc::kevent(
                from.as_raw_fd(),
                ptr::null(),
                0,
                room,
                AT_ONCE as c_int,
                &raw const within,
            )
        };
        let ended = &ended[..usize::try_from(many).unwrap_or(0)];
        let how = |one: &libc::kevent| Exit::of(one.data as i32);
        let ended = ended.iter().map(|one| (one.ident as i32, how(one)));
        ended
            .filter_map(|(pid, exit)| Some((self.heard.remove(&pid)?, exit)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::process::{Child, Command, Stdio};
    use std::time::Instant;

    use super::*;
    use crate::Process;

    fn born(pid: u32) -> Born {
        let one = Process::of(pid as i32).unwrap();
        Born {
            pid: one.pid,
            at: one.started,
        }
    }

    fn shell(line: &str) -> Child {
        let mut shell = Command::new("/bin/sh");
        shell.args(["-c", line]).stdin(Stdio::piped()).spawn().unwrap()
    }

    #[test]
    fn the_table_has_this_program_and_who_began_it() {
        let own = born(std::process::id());
        let table = Programs.table();
        assert!(table.lives(own));
        let mut child = shell("read line");
        let begun = born(child.id());
        let table = Programs.table();
        assert!(Programs.lives(begun));
        assert!(
            !Programs.lives(Born { at: 7, ..begun }),
            "another one had that number before"
        );
        assert_eq!(table.above(begun.pid)[0], own.pid);
        // The first program of all belongs to somebody else.
        assert_eq!(table.above(begun.pid).last(), Some(&1));
        child.kill().unwrap();
        // It is there until somebody has asked how it ended, and lives no more.
        let since = Instant::now();
        while Programs.table().lives(begun) && since.elapsed() < Duration::from_secs(5) {}
        assert!(!Programs.table().lives(begun) && !Programs.lives(begun));
        child.wait().unwrap();
    }

    #[test]
    fn it_says_with_which_words_a_program_was_begun_and_where() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().canonicalize().unwrap();
        let mut child = Command::new("/bin/sh");
        child.args(["-c", "read line", "a word", ""]).current_dir(&folder);
        // What stands in what the shell had set is nobody's business.
        let mut child = child.env("A_KEY", "secret").stdin(Stdio::piped()).spawn().unwrap();
        let pid = child.id() as i32;
        assert_eq!(Programs.words(pid), ["/bin/sh", "-c", "read line", "a word", ""]);
        assert_eq!(Programs.folder(pid).as_deref(), folder.to_str());
        assert!(Programs.worked(pid).is_some());
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(Programs.words(pid).is_empty() && Programs.worked(pid).is_none());
        assert_eq!(Programs.folder(pid), None);
    }

    #[test]
    fn it_says_which_files_are_written_and_not_which_are_read() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().canonicalize().unwrap();
        let path = |name: &str| folder.join(name).to_str().unwrap().to_owned();
        fs::write(path("read"), "all of it").unwrap();
        let _read = fs::File::open(path("read")).unwrap();
        let mut file = fs::File::create(path("film.mp4.part")).unwrap();
        std::io::Write::write_all(&mut file, &[7; 4096]).unwrap();
        let own = std::process::id() as i32;
        let is_here = |one: &Open| one.path.starts_with(folder.to_str().unwrap());
        let written = || -> Vec<Open> { Programs.writes(own).into_iter().filter(is_here).collect() };
        let there = Open {
            file: file.metadata().unwrap().ino(),
            path: path("film.mp4.part"),
            size: 4096,
        };
        assert_eq!(written(), std::slice::from_ref(&there));
        // It is called otherwise while it is still open.
        fs::rename(path("film.mp4.part"), path("film.mp4")).unwrap();
        let (file_now, size) = (there.file, there.size);
        assert_eq!((written()[0].file, &written()[0].path), (file_now, &path("film.mp4")));
        drop(file);
        assert_eq!(written(), []);
        assert_eq!(Programs.at(&path("film.mp4")), At::There { file: file_now, size });
        assert_eq!(Programs.at(&path("film.mp4.part")), At::Gone);
    }

    #[test]
    fn a_file_is_found_by_its_number_until_it_is_deleted() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().canonicalize().unwrap();
        let path = |name: &str| folder.join(name).to_str().unwrap().to_owned();
        let [first, then, last] = ["Unconfirmed 640340.crdownload", "film.mp4", "below/The film.mp4"].map(path);
        fs::create_dir(path("below")).unwrap();
        fs::write(&first, "all of it").unwrap();
        let file = fs::metadata(&first).unwrap().ino();
        let lies = || Programs.lies(file, folder.to_str().unwrap());
        assert_eq!(lies(), Lies::At(first.clone()));
        fs::rename(&first, &then).unwrap();
        assert_eq!(lies(), Lies::At(then.clone()));
        fs::rename(&then, &last).unwrap();
        assert_eq!(lies(), Lies::At(last.clone()));
        // Another one of that name is another one.
        fs::write(&first, "all of it").unwrap();
        assert_eq!(lies(), Lies::At(last.clone()));
        fs::remove_file(&last).unwrap();
        assert_eq!(lies(), Lies::Nowhere);
        assert_eq!(Programs.lies(file, &path("no folder")), Lies::Unknown);
    }

    #[test]
    fn a_place_where_nobody_may_look_is_unknown() {
        assert_eq!(Programs.at("/var/root/film.mp4"), At::Unknown);
    }

    /// None of them was begun by whoever hears them here: they are begun by a shell.
    #[test]
    fn each_end_is_heard_at_once_and_as_it_was() {
        for (line, exit) in [
            ("exit 0", Exit::Well),
            ("exit 3", Exit::Badly),
            // Not INT: whatever a script begins in the background has no ears for it.
            ("kill -TERM $$", Exit::Stopped),
            ("kill -KILL $$", Exit::Stopped),
        ] {
            let mut above = shell(&format!("/bin/sh -c 'read line; {line}'; true"));
            let table = || Programs.table();
            let since = Instant::now();
            let below = loop {
                let below = table().below(&[born(above.id())]);
                if below.len() > 1 || since.elapsed() > Duration::from_secs(5) {
                    break below;
                }
            };
            let one = below[1];
            let mut exits = Programs.exits();
            exits.hear(one);
            exits.hear(one);
            assert_eq!(exits.next(Duration::ZERO), [], "{line}: it runs");
            let began = Instant::now();
            drop(above.stdin.take());
            assert_eq!(exits.next(Duration::from_secs(5)), [(one, exit)], "{line}");
            assert!(
                began.elapsed() < Duration::from_secs(1),
                "{line}: {:?}",
                began.elapsed()
            );
            above.wait().unwrap();
        }
    }

    #[test]
    fn one_that_is_gone_already_says_nothing() {
        let mut child = shell("exit 0");
        let one = Born {
            pid: child.id() as i32,
            at: 1,
        };
        child.wait().unwrap();
        let mut exits = Programs.exits();
        exits.hear(one);
        assert_eq!(exits.next(Duration::from_millis(50)), []);
    }

    #[test]
    fn the_words_are_read_up_to_the_last_of_them_and_no_further() {
        let told = [&2i32.to_ne_bytes()[..], b"/bin/sh\0\0\0\0sh\0one word\0A_KEY=secret\0"].concat();
        assert_eq!(words_in(&told).unwrap(), ["sh", "one word"]);
        assert_eq!(words_in(b"\0\0"), None);
        assert_eq!(words_in(&2i32.to_ne_bytes()), None);
    }
}
