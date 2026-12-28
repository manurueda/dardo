//! Follows the programs that hear through a microphone, as Windows lists them for each
//! device. It could call whoever wants to know. Looking every two seconds is simpler, and
//! soon enough.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::process;
use std::ptr;
use std::sync::mpsc::{Sender, channel};
use std::thread;

use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use windows::Win32::Foundation::{E_INVALIDARG, HANDLE};
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, eCapture,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{HSTRING, Interface, PWSTR};

use super::{Look, News, follow, next};
use crate::inputs::Com;
use crate::whom::{Whom, hears_for_another, whom_on_windows};

/// They are followed for as long as this lives.
pub struct Others {
    news: Sender<News>,
}

impl Others {
    /// Whom the user talks to: at once, and each time that they are others.
    pub fn watch() -> (Others, UnboundedReceiver<Vec<Whom>>) {
        Others::watch_as(whom_in)
    }

    /// `who`: one that uses a microphone, if it counts.
    fn watch_as(who: impl Fn(u32) -> Option<Whom> + Send + 'static) -> (Others, UnboundedReceiver<Vec<Whom>>) {
        let (told, them) = unbounded_channel();
        let (news, changes) = channel();
        let work = move || {
            // Without it Windows tells of nobody.
            let _com = Com::start();
            follow(|| look(&who), |limit| next(&changes, limit), &told);
        };
        // Without a thread nobody tells of them, and everything else works.
        let _ = thread::Builder::new().name("others".into()).spawn(work);
        (Others { news }, them)
    }
}

impl Drop for Others {
    fn drop(&mut self) {
        let _ = self.news.send(News::Over);
    }
}

fn look(who: impl Fn(u32) -> Option<Whom>) -> Look {
    // There is never any news, so it has to look again.
    let mut look = Look {
        sure: false,
        ..Look::nobody()
    };
    for process in devices()
        .into_iter()
        .flat_map(|device| users(&device).unwrap_or_default())
    {
        look.add(true, true, || who(process));
    }
    look
}

/// The microphones that are there now. None is opened for it.
fn devices() -> Vec<IMMDevice> {
    // SAFETY: COM runs on this thread. What it gives is given back when it is dropped.
    let all = unsafe {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .and_then(|devices: IMMDeviceEnumerator| devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE))
    };
    let Ok(all) = all else { return vec![] };
    // SAFETY: as above. One that is pulled out meanwhile is left out.
    unsafe {
        (0..all.GetCount().unwrap_or(0))
            .filter_map(|at| all.Item(at).ok())
            .collect()
    }
}

/// The processes that hear through a device in this moment. The list is a new one each
/// time: one that is kept may not know of those that came later.
fn users(device: &IMMDevice) -> windows::core::Result<Vec<u32>> {
    // SAFETY: COM runs on this thread. What it gives is given back when it is dropped.
    unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let all = manager.GetSessionEnumerator()?;
        let user = |at| {
            let session = all.GetSession(at).ok()?;
            let hears = session.GetState().ok()? == AudioSessionStateActive;
            // Where several processes share one, it is the first of them.
            let process = session.cast::<IAudioSessionControl2>().ok()?.GetProcessId().ok()?;
            hears.then_some(process)
        };
        Ok((0..all.GetCount()?).filter_map(user).collect())
    }
}

/// `None`: it is this program itself, or nobody.
fn whom_in(process: u32) -> Option<Whom> {
    if process == process::id() {
        return None;
    }
    match file(process) {
        Ok(program) => {
            let owner = hears_for_another(&program).then(|| owner(process)).flatten();
            whom_on_windows(&owner.unwrap_or(program), description)
        }
        // One that has ended may still be in the list.
        Err(why) if why.code() == E_INVALIDARG => None,
        // It is one of the system or of another user, and Windows says no more of it.
        Err(_) => Some(Whom::SomeApp),
    }
}

/// The program that a page belongs to. The one that hears was started by another one of
/// Edge, and that one by the program.
fn owner(page: u32) -> Option<String> {
    let mut process = page;
    for _ in 0..4 {
        process = parent(process)?;
        let program = file(process).ok()?;
        if !hears_for_another(&program) {
            return Some(program);
        }
    }
    None
}

/// The one that started it.
fn parent(process: u32) -> Option<u32> {
    // SAFETY: the list is a new one, and nobody else closes it.
    let list = unsafe { OwnedHandle::from_raw_handle(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?.0) };
    let mut one = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: the list is open until the end of this, and there is room for one of it.
    unsafe {
        let list = HANDLE(list.as_raw_handle());
        Process32FirstW(list, &mut one).ok()?;
        while one.th32ProcessID != process {
            Process32NextW(list, &mut one).ok()?;
        }
    }
    Some(one.th32ParentProcessID)
}

/// Where the program of a process is.
fn file(process: u32) -> windows::core::Result<String> {
    let mut path = [0; 1_024];
    let mut length = path.len() as u32;
    // SAFETY: the process is asked for its name alone, and nobody else closes what this
    // opens. There is room for so many letters, and Windows says how many it wrote.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process)?;
        let _closes = OwnedHandle::from_raw_handle(process.0);
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length)?;
    }
    Ok(String::from_utf16_lossy(&path[..length as usize]))
}

/// What a program says of itself in its file, in the first language that it has there.
fn description(program: &str) -> Option<String> {
    let program = HSTRING::from(program);
    // SAFETY: a path goes in, and a length in bytes comes out.
    let length = unsafe { GetFileVersionInfoSizeW(&program, None) };
    if length == 0 {
        return None;
    }
    let mut says = vec![0; (length as usize).div_ceil(2)];
    // SAFETY: there is room for so many bytes.
    unsafe { GetFileVersionInfoW(&program, None, length, says.as_mut_ptr().cast()) }.ok()?;
    let &[language, letters, ..] = part(&says, r"\VarFileInfo\Translation")? else {
        return None;
    };
    let name = part(
        &says,
        &format!(r"\StringFileInfo\{language:04x}{letters:04x}\FileDescription"),
    )?;
    String::from_utf16(name.split(|letter| *letter == 0).next()?).ok()
}

/// What stands there under a name, and everything behind it.
fn part<'a>(says: &'a [u16], name: &str) -> Option<&'a [u16]> {
    let (mut start, mut length) = (ptr::null_mut(), 0);
    // SAFETY: Windows wrote this, and gives an address in it.
    let is_there = unsafe { VerQueryValueW(says.as_ptr().cast(), &HSTRING::from(name), &mut start, &mut length) };
    // Where nothing stands, there is something else behind it.
    let is_there = is_there.as_bool() && length > 0;
    let start = (start as usize).checked_sub(says.as_ptr() as usize)?;
    says.get(start / 2..).filter(|_| is_there)
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};

    use super::*;

    #[test]
    fn they_are_told_at_once_and_until_nobody_wants_to_know() {
        let (others, mut them) = Others::watch();
        let first = them.blocking_recv().unwrap();
        assert!(first.iter().all(|who| !who.to_string().is_empty()), "{first:?}");
        drop(others);
        while them.blocking_recv().is_some() {}
    }

    #[test]
    fn a_program_is_known_by_its_file_and_by_who_started_it() {
        // It waits for a key that never comes.
        let mut waits = Command::new("cmd");
        waits.args(["/c", "pause"]).stdin(Stdio::piped()).stdout(Stdio::null());
        let mut program = waits.spawn().unwrap();
        let process = program.id();
        assert!(file(process).unwrap().to_lowercase().ends_with(r"\cmd.exe"));
        assert_eq!(parent(process), Some(process::id()));
        assert!(matches!(whom_in(process), Some(Whom::App(name)) if !name.is_empty() && name != "cmd"));
        program.kill().unwrap();
        program.wait().unwrap();
        assert_eq!(whom_in(process::id()), None, "that is this one");
        assert_eq!((whom_in(0), parent(u32::MAX)), (None, None), "there is no such process");
    }

    #[test]
    fn a_file_says_what_it_is() {
        let system = std::env::var("SystemRoot").unwrap();
        let library = description(&format!(r"{system}\System32\kernel32.dll"));
        assert_eq!(library.as_deref(), Some("Windows NT BASE API Client DLL"));
        let test = std::env::current_exe().unwrap();
        assert_eq!(description(test.to_str().unwrap()), None, "it says nothing");
        assert_eq!(description(r"C:\none.exe"), None);
    }

    /// Call somebody, dictate or record meanwhile. It tells the program of
    /// each, and whom that makes.
    #[test]
    #[ignore = "tells for as long as it is let who uses a microphone of this computer"]
    fn who_uses_one_can_be_followed() {
        let (_others, mut them) = Others::watch_as(|process| {
            let file = file(process).unwrap_or_default();
            Some(Whom::App(format!("{file}: {:?}", whom_in(process))))
        });
        while let Some(them) = them.blocking_recv() {
            println!("{them:#?}");
        }
    }
}
