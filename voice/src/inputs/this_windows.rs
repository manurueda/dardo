//! The microphones as WASAPI has them. One that is open has a thread of its own, and all
//! that is done with it is done there: Windows wants back what it lends on the thread that
//! took it, and nobody else has to wait for a device.

use std::marker::PhantomData;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use std::{iter, ptr, slice};

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{E_ACCESSDENIED, ERROR_NOT_FOUND, HANDLE};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_E_DEVICE_IN_USE, AUDCLNT_E_DEVICE_INVALIDATED,
    AUDCLNT_E_ENDPOINT_CREATE_FAILED, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, DEVICE_STATE_ACTIVE,
    IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX,
    WAVEFORMATEXTENSIBLE, eCapture, eConsole,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, STGM_READ,
};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
use windows::core::{Error, HRESULT, HSTRING};

use super::Format;
use super::channels::Channels;
use crate::microphone::{Bell, Inputs, Line, Lost};
use crate::ring::Ring;

/// The brain gets so many pieces of sound in a second. Waking up more often
/// is of no use.
const PIECES: u32 = 25;

/// Windows keeps so much sound for a thread that is late: 100 ms, in tenths of a
/// microsecond. No sound comes later for it. The documentation wants a zero here, and then
/// it is about 20 ms, while whoever writes down what they say takes all that the processor
/// has. Chrome asks for this much, and the examples of Microsoft give no zero either.
const KEPT: i64 = 1_000_000;

/// So often it asks which microphone the user has picked. One that is gone wakes nobody,
/// so it waits no longer than that either.
const LOOKS: Duration = Duration::from_secs(1);

/// It tells of its microphones within some milliseconds. When its sound service
/// hangs it never does, and whoever only types would wait for that, too.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

const NO_SUCH_DEVICE: HRESULT = ERROR_NOT_FOUND.to_hresult();

/// The format that says further on what it is: `WAVE_FORMAT_EXTENSIBLE`.
const SAYS_MORE: u16 = 0xFFFE;

/// What Windows says when something goes wrong.
impl From<Error> for Lost {
    fn from(why: Error) -> Lost {
        match why.code() {
            NO_SUCH_DEVICE => Lost::NoMicrophone,
            AUDCLNT_E_DEVICE_INVALIDATED | AUDCLNT_E_ENDPOINT_CREATE_FAILED => Lost::Gone,
            // With the switch for desktop apps off, no microphone opens. Firefox and
            // Chrome know it by this, too. With the switch on again, Windows Server 2025
            // let in a new program, and went on refusing the one that it had refused.
            E_ACCESSDENIED => Lost::Shut(
                "Windows lets no desktop app hear: allow it in Settings > Privacy & security > Microphone, \
                 then start Dardo again"
                    .into(),
            ),
            AUDCLNT_E_DEVICE_IN_USE => Lost::Shut("another app keeps it for itself: close that one".into()),
            _ => Lost::Shut(why.to_string()),
        }
    }
}

pub struct Wasapi;

/// Whether there is one, or why nobody can hear. None is opened for it.
pub fn is_there() -> Result<(), Lost> {
    answers(ANSWERS_WITHIN, || {
        let _com = Com::start()?;
        find(&devices()?, None).map(drop)
    })
}

/// What `look` finds. It has a thread of its own: whoever asks may have COM in
/// another way on theirs, and gives up on a Windows that does not answer.
fn answers(limit: Duration, look: impl FnOnce() -> windows::core::Result<()> + Send + 'static) -> Result<(), Lost> {
    let (told, found) = channel();
    let look = move || drop(told.send(look()));
    let thread = thread::Builder::new().name("microphones".into()).spawn(look);
    thread.map_err(|why| Lost::Shut(why.to_string()))?;
    match found.recv_timeout(limit) {
        Ok(found) => Ok(found?),
        Err(RecvTimeoutError::Disconnected) => Err(Lost::Gone),
        Err(RecvTimeoutError::Timeout) => Err(Lost::Shut(
            "Windows does not say whether there is a microphone: \
             restart the computer, then start Dardo again"
                .into(),
        )),
    }
}

/// Its thread hears for as long as this lives.
pub struct Device {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Inputs for Wasapi {
    type Device = Device;

    fn open(&self, input: Option<&str>, bell: &Bell) -> Result<Line<Device>, Lost> {
        let shared = Arc::new(Shared::new()?);
        let (told, opened) = channel();
        let (input, bell, shares) = (input.map(HSTRING::from), bell.clone(), shared.clone());
        let work = move || match Sound::open(input, shares) {
            Ok(mut sound) => {
                let _ = told.send(Ok((sound.name.clone(), sound.ring.clone(), sound.rate)));
                // Whatever is wrong with it, whoever has it opens another one.
                let _ = sound.hear(&bell);
                if !sound.shared.is_closed.load(Ordering::Acquire) {
                    sound.shared.is_over.store(true, Ordering::Release);
                    bell.changed();
                }
            }
            Err(why) => {
                let _ = told.send(Err(why));
            }
        };
        let thread = thread::Builder::new().name("sound".into()).spawn(work);
        let device = Device {
            shared,
            thread: Some(thread.map_err(|why| Lost::Shut(why.to_string()))?),
        };
        let (name, ring, rate) = opened.recv().unwrap_or(Err(Lost::Gone))?;
        Ok(Line {
            device,
            name,
            ring,
            rate,
        })
    }

    /// Its thread asks Windows, and has said so.
    fn is_current(&self, device: &Device, _: Option<&str>) -> bool {
        !device.shared.is_over.load(Ordering::Acquire)
    }

    /// That is about the lid of a Mac.
    fn is_shut(&self, _: &Device) -> bool {
        false
    }

    /// When a headset hangs up, Windows calls it again by itself.
    fn is_wireless(&self, _: &Device) -> bool {
        false
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        self.shared.is_closed.store(true, Ordering::Release);
        // SAFETY: the event is there for as long as this has a part in it.
        let _ = unsafe { SetEvent(self.shared.event()) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Between a device and its thread.
struct Shared {
    /// Windows has sound, or nobody wants any more.
    event: OwnedHandle,
    is_closed: AtomicBool,
    /// It is gone, or the user has picked another one.
    is_over: AtomicBool,
}

impl Shared {
    fn new() -> windows::core::Result<Shared> {
        // SAFETY: the event is a new one, and nobody else closes it.
        let event = unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, false, false, None)?.0) };
        Ok(Shared {
            event,
            is_closed: AtomicBool::new(false),
            is_over: AtomicBool::new(false),
        })
    }

    fn event(&self) -> HANDLE {
        HANDLE(self.event.as_raw_handle())
    }
}

/// COM, for as long as this lives, on the one thread that has it. What is of COM goes
/// before this does.
pub struct Com(PhantomData<*const ()>);

impl Com {
    pub fn start() -> windows::core::Result<Com> {
        // SAFETY: it ends once, and on this thread: nothing can take it to another one.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(Com(PhantomData))
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: it was started, on this thread.
        unsafe { CoUninitialize() };
    }
}

/// One that is open, on its thread.
struct Sound {
    name: String,
    rate: u32,
    format: Format,
    channels: Channels,
    ring: Arc<Ring>,
    /// So many samples are worth waking somebody for.
    piece: usize,
    devices: IMMDeviceEnumerator,
    input: Option<HSTRING>,
    id: HSTRING,
    client: IAudioClient,
    sound: IAudioCaptureClient,
    /// These are the last to go: the client sets the event, and all of it is of COM.
    shared: Arc<Shared>,
    _com: Com,
}

impl Sound {
    fn open(input: Option<HSTRING>, shared: Arc<Shared>) -> Result<Sound, Lost> {
        let com = Com::start()?;
        let devices = devices()?;
        let device = find(&devices, input.as_ref())?;
        let (id, name) = (id(&device)?, name(&device).unwrap_or_default());
        // It does not say that this is for speech. For that, Windows works on the sound of a
        // microphone whose maker does not. In Windows Server 2025 the first 110 ms were
        // silent then, what it took for noise was gone, and what was left had 16 kHz.
        // SAFETY: as above.
        let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }?;
        // SAFETY: Windows gives one of its own, which `Mix` gives back.
        let mix = Mix(unsafe { client.GetMixFormat() }?);
        let (format, rate) = mix.format().ok_or(Lost::Strange)?;
        // SAFETY: the format is there until the end of this, and the event for longer than
        // the client.
        let sound = unsafe {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                KEPT,
                0,
                mix.0,
                None,
            )?;
            client.SetEventHandle(shared.event())?;
            let sound = client.GetService()?;
            client.Start()?;
            sound
        };
        Ok(Sound {
            name,
            rate,
            format,
            channels: Channels::default(),
            // Room for a second: whoever reads it is never that late.
            ring: Arc::new(Ring::new(rate as usize)),
            piece: (rate / PIECES) as usize,
            devices,
            input,
            id,
            client,
            sound,
            shared,
            _com: com,
        })
    }

    /// Until it is closed, or the user has picked another one. An error: it is gone, or
    /// its format is another one now.
    fn hear(&mut self, bell: &Bell) -> windows::core::Result<()> {
        let mut looked = Instant::now();
        while !self.shared.is_closed.load(Ordering::Acquire) {
            // SAFETY: the event is there for as long as this is.
            unsafe { WaitForSingleObject(self.shared.event(), LOOKS.as_millis() as u32) };
            self.read()?;
            if self.ring.waiting() >= self.piece {
                bell.ring();
            }
            if looked.elapsed() >= LOOKS {
                if id(&find(&self.devices, self.input.as_ref())?)? != self.id {
                    break;
                }
                looked = Instant::now();
            }
        }
        Ok(())
    }

    /// All that there is by now.
    fn read(&mut self) -> windows::core::Result<()> {
        // SAFETY: Windows lends each piece until it is given back, and says how long it is.
        // It goes on lending it when the device goes meanwhile: the next call says so.
        unsafe {
            while self.sound.GetNextPacketSize()? > 0 {
                let (mut piece, mut frames, mut flags) = (ptr::null_mut(), 0, 0);
                self.sound.GetBuffer(&mut piece, &mut frames, &mut flags, None, None)?;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || piece.is_null() {
                    self.ring.write(iter::repeat_n(0.0, frames as usize));
                } else {
                    let piece = slice::from_raw_parts(piece, frames as usize * self.format.frame);
                    self.ring.write(self.channels.heard(piece, self.format));
                }
                self.sound.ReleaseBuffer(frames)?;
            }
        }
        Ok(())
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        // SAFETY: it is still there, on its thread.
        let _ = unsafe { self.client.Stop() };
    }
}

/// How a device gives its sound, which Windows leaves to us to give back.
struct Mix(*mut WAVEFORMATEX);

impl Mix {
    /// And how many samples in a second. `None`: nobody reads that here.
    fn format(&self) -> Option<(Format, u32)> {
        /// Of what follows on the short form.
        const MORE: usize = size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>();
        // SAFETY: Windows has written it there, and says how much follows on it.
        let (is, kind) = unsafe {
            let is = *self.0;
            let kind = match is.wFormatTag {
                SAYS_MORE if usize::from(is.cbSize) >= MORE => (*self.0.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat.data1,
                kind => kind.into(),
            };
            (is, kind)
        };
        let format = Format::new(kind, is.wBitsPerSample, is.nBlockAlign)?;
        (is.nSamplesPerSec > 0).then_some((format, is.nSamplesPerSec))
    }
}

impl Drop for Mix {
    fn drop(&mut self) {
        // SAFETY: Windows gave it to be freed like this, and nothing reads it any more.
        unsafe { CoTaskMemFree(Some(self.0.cast())) };
    }
}

/// All that Windows has.
fn devices() -> windows::core::Result<IMMDeviceEnumerator> {
    // SAFETY: whoever calls it has COM on this thread, or Windows says that it has none. What
    // it gives is given back when it is dropped.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

/// The one that was asked for. While that is not there, the one that the user has picked in
/// the settings: for Windows this is the one that hears commands, and not the one for calls.
fn find(devices: &IMMDeviceEnumerator, input: Option<&HSTRING>) -> windows::core::Result<IMMDevice> {
    // SAFETY: what Windows gives is given back when it is dropped.
    unsafe {
        let is_there = |device: &IMMDevice| device.GetState().is_ok_and(|state| state == DEVICE_STATE_ACTIVE);
        let wanted = input.and_then(|id| devices.GetDevice(id).ok()).filter(is_there);
        wanted.map_or_else(|| devices.GetDefaultAudioEndpoint(eCapture, eConsole), Ok)
    }
}

/// It stays the same after a restart.
fn id(device: &IMMDevice) -> windows::core::Result<HSTRING> {
    // SAFETY: Windows gives a text of its own, to be freed like this.
    unsafe {
        let text = device.GetId()?;
        let id = text.to_hstring();
        CoTaskMemFree(Some(text.0.cast()));
        Ok(id)
    }
}

/// As the settings call it.
fn name(device: &IMMDevice) -> windows::core::Result<String> {
    // SAFETY: what Windows gives is given back when it is dropped.
    let name = unsafe { device.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName) }?;
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::microphone::{Heard, Microphone};

    /// That is so where GitHub tests this.
    #[test]
    fn without_a_microphone_it_says_so_and_ends() {
        let is_there = Microphone::is_there();
        if is_there.is_ok() {
            return println!("this computer has one, and it is not opened for a test");
        }
        assert_eq!(is_there, Err(Lost::NoMicrophone));
        for input in [
            None,
            Some("{0.0.1.00000000}.{00000000-0000-0000-0000-000000000000}"),
            Some("none"),
        ] {
            let (microphone, mut heard) = Microphone::open(input, Arc::default());
            assert_eq!(
                heard.blocking_recv(),
                Some(Heard::Lost(Lost::NoMicrophone)),
                "{input:?}"
            );
            drop(microphone);
            assert_eq!(heard.blocking_recv(), None);
        }
    }

    #[test]
    fn whoever_gets_no_answer_does_not_wait_for_ever() {
        let (_told, never) = channel::<()>();
        let look = move || {
            let _ = never.recv();
            Ok(())
        };
        let Err(Lost::Shut(why)) = answers(Duration::from_millis(10), look) else {
            panic!("nobody has answered");
        };
        assert!(why.ends_with("then start Dardo again"), "{why}");
    }

    #[test]
    fn when_windows_lets_nobody_hear_it_says_where_to_allow_it_and_what_to_do_then() {
        let Lost::Shut(why) = Lost::from(Error::from(E_ACCESSDENIED)) else {
            panic!("another reason");
        };
        assert!(
            why.ends_with("Settings > Privacy & security > Microphone, then start Dardo again"),
            "{why}"
        );
    }

    /// Talk to it meanwhile. Pick another one in the settings, pull it out, and turn off
    /// the microphone for desktop apps.
    #[test]
    #[ignore = "opens the microphone of this computer for as long as it is let"]
    fn what_it_hears_can_be_followed() {
        let (_microphone, mut heard) = Microphone::open(None, Arc::default());
        while let Some(heard) = heard.blocking_recv() {
            match heard {
                Heard::Sound { level, .. } => println!("{}", "#".repeat((level * 60.0) as usize)),
                other => println!("{other:?}"),
            }
        }
    }
}
