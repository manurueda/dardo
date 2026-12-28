//! The microphone that the user has picked in their desktop, through PipeWire.
//! It gives the sound of any device as the brain wants it, and goes on with
//! another one when they pick that, or pull this one out.

use std::cell::{Cell, RefCell};
use std::io::Cursor;
use std::process;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use dardo_protocol::media::RATE;
use pipewire::channel::{self, Receiver, Sender};
use pipewire::properties::{PropertiesBox, properties};
use pipewire::spa::param::ParamType;
use pipewire::spa::param::audio::{AudioFormat, AudioInfoRaw};
use pipewire::spa::pod::serialize::PodSerializer;
use pipewire::spa::pod::{Object, Pod, Value};
use pipewire::spa::sys::{SPA_AUDIO_CHANNEL_FL, SPA_AUDIO_CHANNEL_FR};
use pipewire::spa::utils::{Direction, SpaTypes};
use pipewire::stream::{Stream, StreamBox, StreamFlags, StreamState};
use pipewire::{Error, keys};

use super::Format;
use super::channels::Channels;
use super::graph::Microphone;
use super::remote::{LONG, Remote, Turns};
use crate::microphone::{Bell, Inputs, Line, Lost};
use crate::ring::Ring;

/// The brain gets so many pieces of sound in a second. Waking up more often
/// is of no use.
const PIECES: usize = 25;
/// So much sound at once, as PipeWire writes it: the power of two that is
/// nearest to a piece. It would come every 21 ms.
const AT_ONCE: &str = "1024/24000";
/// A microphone is open within some hundredths of a second. One that is not by
/// then does not open any more.
const OPENS_WITHIN: Duration = Duration::from_secs(5);
/// The devices come a moment after PipeWire itself, when that has only begun.
const COMES_WITHIN: Duration = Duration::from_secs(2);

/// PipeWire has answered here once: when it does not any more, it has ended.
static HAS_ANSWERED: AtomicBool = AtomicBool::new(false);

pub struct PipeWire;

/// Whether there is one, or why nobody can hear. None is opened for it.
pub fn is_there() -> Result<(), Lost> {
    let turns = Turns::new().map_err(refused)?;
    let remote = connect(&turns, Instant::now() + OPENS_WITHIN)?;
    let has_one = || remote.graph.borrow().has_microphone();
    let is_there = turns.until(Instant::now() + COMES_WITHIN, || remote.is_gone() || has_one());
    (is_there && has_one()).then_some(()).ok_or(Lost::NoMicrophone)
}

/// Once PipeWire has told of all that is there.
fn connect(turns: &Turns, limit: Instant) -> Result<Remote, Lost> {
    let remote = Remote::connect(turns)
        .ok()
        .filter(|remote| remote.catches_up(turns, limit));
    let remote = remote.ok_or_else(|| match HAS_ANSWERED.load(Ordering::Relaxed) {
        true => Lost::Gone,
        false => Lost::Shut("Dardo hears through PipeWire, and that does not run here".into()),
    })?;
    HAS_ANSWERED.store(true, Ordering::Relaxed);
    Ok(remote)
}

pub struct Device {
    is_wireless: bool,
    is_current: Arc<AtomicBool>,
    close: Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = self.close.send(());
        // Nothing comes into the ring after this.
        let _ = self.thread.take().map(JoinHandle::join);
    }
}

impl Inputs for PipeWire {
    type Device = Device;

    fn open(&self, input: Option<&str>, bell: &Bell) -> Result<Line<Device>, Lost> {
        // Room for a second: whoever reads it is never that late.
        let ring = Arc::new(Ring::new(RATE as usize));
        let is_current = Arc::new(AtomicBool::new(true));
        let (close, closed) = channel::channel();
        let (told, opened) = mpsc::channel();
        let ear = Ear {
            input: input.map(String::from),
            ring: ring.clone(),
            bell: bell.clone(),
            is_current: is_current.clone(),
        };
        let listen = move || {
            let opens = |microphone| drop(told.send(Ok(microphone)));
            if let Err(why) = ear.listen(closed, opens) {
                let _ = told.send(Err(why));
            }
        };
        let thread = thread::Builder::new().name("pipewire".into()).spawn(listen);
        let mut device = Device {
            is_wireless: false,
            is_current,
            close,
            thread: Some(thread.map_err(|why| Lost::Shut(why.to_string()))?),
        };
        // It tells one of them in any case: whatever it waits for has an end.
        let Microphone { name, is_wireless } = opened.recv().unwrap_or(Err(Lost::Gone))?;
        device.is_wireless = is_wireless;
        Ok(Line {
            device,
            name,
            ring,
            rate: RATE,
        })
    }

    fn is_current(&self, device: &Device, _: Option<&str>) -> bool {
        device.is_current.load(Ordering::Acquire)
    }

    /// Nobody tells it here, and nobody cuts it off then.
    fn is_shut(&self, _: &Device) -> bool {
        false
    }

    /// WirePlumber has a microphone for each headset from 0.5 on, whether that
    /// listens or plays music. It gives zeros until the headset is called, and
    /// when that has hung up.
    fn is_wireless(&self, device: &Device) -> bool {
        device.is_wireless
    }
}

/// What goes to the thread that listens.
struct Ear {
    input: Option<String>,
    ring: Arc<Ring>,
    bell: Bell,
    is_current: Arc<AtomicBool>,
}

impl Ear {
    /// Until it is closed. `opens`: gets the one that is open.
    fn listen(self, closed: Receiver<()>, opens: impl FnOnce(Microphone)) -> Result<(), Lost> {
        let limit = Instant::now() + OPENS_WITHIN;
        let turns = Turns::new().map_err(refused)?;
        let is_closed = Rc::new(Cell::new(false));
        let close = is_closed.clone();
        let _closed = closed.attach(turns.inside(), move |()| close.set(true));

        let remote = connect(&turns, limit)?;
        // It says nothing of that by itself: a stream would wait until there
        // is one.
        if !remote.graph.borrow().has_microphone() {
            return Err(Lost::NoMicrophone);
        }

        let stream = StreamBox::new(&remote.core, "Dardo", self.properties()).map_err(refused)?;
        let state = Rc::new(RefCell::new(StreamState::Unconnected));
        let becomes = state.clone();
        let (ring, bell) = (self.ring.clone(), self.bell.clone());
        let listener = stream.add_local_listener_with_user_data(Channels::default());
        let listener = listener.state_changed(move |_, _, _, new| *becomes.borrow_mut() = new);
        let listener = listener.process(move |stream, channels| hear(stream, channels, &ring, &bell));
        let _listener = listener.register().map_err(refused)?;
        let format = format()?;
        let mut formats = [Pod::from_bytes(&format).ok_or(Lost::Strange)?];
        let flags = StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS;
        stream
            .connect(Direction::Input, None, flags, &mut formats)
            .map_err(refused)?;

        let source = || remote.graph.borrow().sources(stream.node_id()).next();
        let is_over = || is_closed.get() || remote.is_gone() || matches!(*state.borrow(), StreamState::Error(_));
        let is_open = || *state.borrow() == StreamState::Streaming && source().is_some();
        let is_in_time = turns.until(limit, || is_over() || is_open());
        let from = source();
        let microphone = from.and_then(|from| remote.graph.borrow().microphone(from).cloned());
        match (&*state.borrow(), &microphone) {
            _ if is_closed.get() => return Ok(()),
            _ if remote.is_gone() => return Err(Lost::Gone),
            // Nobody has linked it to anything, or only to what the computer
            // plays.
            (StreamState::Error(_), _) if from.is_none() => return Err(Lost::NoMicrophone),
            _ if from.is_some() && microphone.is_none() => return Err(Lost::NoMicrophone),
            (StreamState::Error(why), _) => return Err(Lost::Shut(why.clone())),
            _ if !is_in_time => return Err(Lost::Silent),
            _ => opens(microphone.unwrap_or_default()),
        }
        // When the device stops, so does this, linked as it is.
        while !is_over() && is_open() && source() == from {
            turns.next(LONG);
        }
        if !is_closed.get() {
            self.is_current.store(false, Ordering::Release);
            self.bell.changed();
        }
        while !is_closed.get() {
            turns.next(LONG);
        }
        Ok(())
    }

    fn properties(&self) -> PropertiesBox {
        let mut properties = properties! {
            *keys::MEDIA_TYPE => "Audio",
            *keys::MEDIA_CATEGORY => "Capture",
            *keys::APP_NAME => "Dardo",
            *keys::APP_ID => "ai.dardo.app",
            // Whoever looks for others knows it by that.
            *keys::APP_PROCESS_ID => process::id().to_string(),
            *keys::NODE_LATENCY => AT_ONCE,
        };
        // Without it, and while that one is not there, it is the one that they
        // have picked.
        if let Some(input) = &self.input {
            properties.insert("target.object", input.as_str());
        }
        properties
    }
}

fn refused(why: Error) -> Lost {
    Lost::Shut(why.to_string())
}

/// Two channels of `f32`, whatever the device gives. Whoever asks PipeWire for one gets the
/// average of them all, and in some laptops the second microphone takes away what the first
/// one hears.
const FORMAT: Format = Format {
    is_float: true,
    sample: size_of::<f32>(),
    frame: 2 * size_of::<f32>(),
};

fn format() -> Result<Vec<u8>, Lost> {
    let mut sound = AudioInfoRaw::new();
    sound.set_format(AudioFormat::F32LE);
    sound.set_rate(RATE);
    sound.set_channels(2);
    let mut position = sound.position();
    position[..2].copy_from_slice(&[SPA_AUDIO_CHANNEL_FL, SPA_AUDIO_CHANNEL_FR]);
    sound.set_position(position);
    let format = Value::Object(Object {
        type_: SpaTypes::ObjectParamFormat.as_raw(),
        id: ParamType::EnumFormat.as_raw(),
        properties: sound.into(),
    });
    let written = PodSerializer::serialize(Cursor::new(vec![]), &format);
    written.map(|(bytes, _)| bytes.into_inner()).map_err(|_| Lost::Strange)
}

fn hear(stream: &Stream, channels: &mut Channels, ring: &Ring, bell: &Bell) {
    while let Some(mut buffer) = stream.dequeue_buffer() {
        let Some(sound) = buffer.datas_mut().first_mut() else {
            continue;
        };
        let (from, size) = (sound.chunk().offset() as usize, sound.chunk().size() as usize);
        let bytes = sound.data().and_then(|bytes| bytes.get(from..)?.get(..size));
        ring.write(channels.heard(bytes.unwrap_or_default(), FORMAT));
    }
    if ring.waiting() >= RATE as usize / PIECES {
        bell.ring();
    }
}
