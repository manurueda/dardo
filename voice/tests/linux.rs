//! What only a real PipeWire shows. It needs no sound card: whoever plays a
//! tone there can be a microphone to all others.
//!
//! `linux/scripts/voice.sh` runs these one after the other on a Linux machine,
//! with folders of their own, and says in DARDO_VOICE_E2E where these are.
//! Nothing of the sound of that computer is heard or changed.
#![cfg(all(target_os = "linux", feature = "pipewire"))]

use std::f64::consts::TAU;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use dardo_protocol::media::RATE;
use dardo_voice::{Heard, Lost, Microphone, Others, Whom};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::error::TryRecvError;

/// `None`: nobody has made room for these tests.
fn folder() -> Option<PathBuf> {
    let folder = env::var_os("DARDO_VOICE_E2E");
    if folder.is_none() {
        eprintln!("skipped: run linux/scripts/voice.sh");
    }
    folder.map(PathBuf::from)
}

/// It ends when this is dropped, as something does that is pulled out.
struct Program(Child);

impl Program {
    fn start(name: &str, arguments: &[&str]) -> Program {
        let mut program = Command::new(name);
        program.args(arguments).stdin(Stdio::null()).stdout(Stdio::null());
        Program(program.spawn().unwrap_or_else(|why| panic!("{name}: {why}")))
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// What a program of PipeWire says, and nothing when it fails.
fn says(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output().unwrap();
    match output.status.success() {
        true => String::from_utf8_lossy(&output.stdout).into(),
        false => String::new(),
    }
}

fn wait_for(what: &str, mut happened: impl FnMut() -> bool) {
    let too_late = Instant::now() + Duration::from_secs(20);
    while !happened() {
        assert!(Instant::now() < too_late, "still waiting for {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

/// The next thing that is told.
fn next<T>(told: &mut UnboundedReceiver<T>) -> T {
    let too_late = Instant::now() + Duration::from_secs(20);
    loop {
        match told.try_recv() {
            Ok(told) => return told,
            Err(TryRecvError::Disconnected) => panic!("nobody tells any more"),
            Err(TryRecvError::Empty) => thread::sleep(Duration::from_millis(1)),
        }
        assert!(Instant::now() < too_late, "nobody tells anything");
    }
}

fn pipewire() -> Program {
    let pipewire = Program::start("pipewire", &[]);
    wait_for("PipeWire", || !says("pw-cli", &["info", "0"]).is_empty());
    pipewire
}

/// PipeWire, and WirePlumber, which links whoever listens to a microphone. The
/// latter ends first.
fn sound() -> (Program, Program) {
    let pipewire = pipewire();
    let wireplumber = Program::start("wireplumber", &[]);
    wait_for("WirePlumber", || {
        says("pw-metadata", &["-n", "default"]).contains("Found \"default\"")
    });
    (wireplumber, pipewire)
}

fn is_there(node: &str) -> bool {
    says("pw-cli", &["ls", "Node"]).contains(&format!("node.name = \"{node}\""))
}

/// Whoever plays it is a microphone that hears it, for a minute.
struct Tone {
    name: &'static str,
    file: PathBuf,
}

impl Tone {
    /// `channels`: 0 for one that is silent, and -1 for one that is upside down.
    fn new(name: &'static str, hertz: u32, channels: &[i16]) -> Tone {
        let file = folder().unwrap().join(format!("{name}.wav"));
        fs::write(&file, wav(hertz, channels)).unwrap();
        Tone { name, file }
    }

    /// Until this ends.
    fn plays(&self) -> Program {
        let name = self.name;
        let properties =
            format!("{{ media.class = Audio/Source, node.name = {name}, node.description = \"The {name}\" }}");
        let file = self.file.to_str().unwrap();
        let microphone = Program::start("pw-cat", &["--playback", "--target", "0", "-P", &properties, file]);
        wait_for(name, || is_there(name));
        microphone
    }
}

/// Half as loud as it could be.
fn wav(hertz: u32, channels: &[i16]) -> Vec<u8> {
    const RATE: u32 = 48_000;
    let (a_sample, count) = (channels.len() as u32 * 2, 60 * RATE);
    let mut file = b"RIFF".to_vec();
    file.extend((36 + count * a_sample).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    file.extend((channels.len() as u16).to_le_bytes());
    file.extend([RATE, RATE * a_sample].map(u32::to_le_bytes).as_flattened());
    file.extend([a_sample as u16, 16].map(u16::to_le_bytes).as_flattened());
    file.extend(b"data");
    file.extend((count * a_sample).to_le_bytes());
    for at in 0..count {
        let turns = f64::from(at) * f64::from(hertz) / f64::from(RATE);
        let sample = (16_384.0 * (turns * TAU).sin()) as i16;
        file.extend(channels.iter().flat_map(|channel| (channel * sample).to_le_bytes()));
    }
    file
}

/// The next that is no sound: what was on its way still comes before.
fn next_news(heard: &mut UnboundedReceiver<Heard>) -> Heard {
    loop {
        match next(heard) {
            Heard::Sound { .. } => {}
            other => return other,
        }
    }
}

/// Until this one is open.
fn opens(heard: &mut UnboundedReceiver<Heard>, name: &str) {
    let since = Instant::now();
    assert_eq!(next_news(heard), Heard::Opened(name.into()));
    assert_eq!(next(heard), Heard::Hears);
    println!("{name}: open after {:?}", since.elapsed());
}

/// It hears this tone, and as fast as it is played.
fn hears(heard: &mut UnboundedReceiver<Heard>, hertz: u32) {
    let mut sound: Vec<i16> = vec![];
    let (begin, since) = (Instant::now(), RATE as usize / 2);
    while sound.len() < since + 2 * RATE as usize {
        match next(heard) {
            Heard::Sound { samples, .. } => sound.extend_from_slice(&samples),
            other => panic!("{other:?} after {} samples", sound.len()),
        }
    }
    let (took, all) = (begin.elapsed().as_secs_f64(), sound.len() as f64 / f64::from(RATE));
    // The first moment can be one of silence.
    let sound = &sound[since..];
    let ups = sound.windows(2).filter(|pair| pair[0] < 0 && pair[1] >= 0).count();
    let pitch = ups as f64 * f64::from(RATE) / sound.len() as f64;
    let peak = sound.iter().map(|sample| sample.unsigned_abs()).max().unwrap();
    println!("{pitch:.1} Hz of {hertz}, {all:.2} s in {took:.2} s, as loud as {peak}");
    assert!((pitch - f64::from(hertz)).abs() < 5.0);
    assert!((took - all).abs() < 0.3);
    assert!(peak > 6_000);
}

fn is_lost(heard: &mut UnboundedReceiver<Heard>) -> Lost {
    match next_news(heard) {
        Heard::Lost(why) => why,
        other => panic!("{other:?}"),
    }
}

/// `voice.sh` gives this one a process of its own: one in which PipeWire has
/// answered before says that it is gone.
#[test]
fn without_pipewire_it_says_so() {
    if folder().is_none() {
        return;
    }
    let since = Instant::now();
    let (_microphone, mut heard) = Microphone::open(None, Arc::default());
    let why = is_lost(&mut heard);
    assert!(matches!(&why, Lost::Shut(why) if why.contains("PipeWire")), "{why:?}");
    assert!(
        since.elapsed() < Duration::from_secs(2),
        "at once: {:?}",
        since.elapsed()
    );
    assert_eq!(Microphone::is_there(), Err(why));

    // And nobody listens. Once PipeWire is there, that is known, too.
    let (_others, mut them) = Others::watch();
    assert_eq!(next(&mut them), []);
    let _sound = sound();
    let _desk = Tone::new("Desk", 440, &[1]).plays();
    let _recorder = record("{}");
    assert_eq!(next(&mut them), [Whom::App("pw-record".into())]);
}

#[test]
fn it_hears_what_the_user_has_picked_and_goes_on_with_another_one() {
    if folder().is_none() {
        return;
    }
    let _sound = sound();
    let desk = Tone::new("Desk", 440, &[1]);
    // Its microphone is at the second input.
    let headset = Tone::new("Headset", 880, &[0, 1]);
    let camera = Tone::new("Camera", 660, &[1]);
    let desk = desk.plays();
    let (_microphone, mut heard) = Microphone::open(None, Arc::default());
    opens(&mut heard, "The Desk");
    hears(&mut heard, 440);
    // It is pulled out, and another one comes.
    drop(desk);
    let headset = headset.plays();
    opens(&mut heard, "The Headset");
    hears(&mut heard, 880);
    // The user picks another one in the settings of their desktop.
    let camera = camera.plays();
    let picks = |name: &str| {
        let value = format!("{{ \"name\": \"{name}\" }}");
        says(
            "pw-metadata",
            &["0", "default.configured.audio.source", &value, "Spa:String:JSON"],
        )
    };
    assert!(!picks("Camera").is_empty());
    opens(&mut heard, "The Camera");
    hears(&mut heard, 660);
    drop(camera);
    opens(&mut heard, "The Headset");
    hears(&mut heard, 880);
    drop(headset);
    assert_eq!(is_lost(&mut heard), Lost::NoMicrophone);
}

/// The average of the two is silence, and that is what PipeWire makes of them.
#[test]
fn it_hears_a_laptop_with_two_microphones_that_are_upside_down_to_each_other() {
    if folder().is_none() {
        return;
    }
    let _sound = sound();
    let _laptop = Tone::new("Laptop", 550, &[1, -1]).plays();
    let (_microphone, mut heard) = Microphone::open(None, Arc::default());
    opens(&mut heard, "The Laptop");
    hears(&mut heard, 550);
}

/// WirePlumber has one like this for each headset from 0.5 on. It is there while they hear music,
/// and what the headset hears comes into it once that has answered.
#[test]
fn a_headset_hears_once_it_has_answered_and_is_called_again_when_it_hangs_up() {
    if folder().is_none() {
        return;
    }
    let _sound = sound();
    let _headset = Program::start(
        "pw-loopback",
        &[
            "--capture-props",
            "{ node.name = Link, media.class = Stream/Input/Audio/Internal, node.autoconnect = false, \
             audio.channels = 1, audio.position = [ MONO ] }",
            "--playback-props",
            "{ node.name = bluez_input.Headset, node.description = \"The Headset\", media.class = Audio/Source, \
             audio.channels = 1, audio.position = [ MONO ], priority.session = 2010 }",
        ],
    );
    wait_for("the headset", || is_there("bluez_input.Headset"));
    let far = Tone::new("Far", 440, &[1]).plays();
    let (_microphone, mut heard) = Microphone::open(None, Arc::default());
    let opened = Heard::Opened("The Headset".into());
    assert_eq!(next(&mut heard), opened);
    // For half a second.
    for _ in 0..12 {
        let silence = next(&mut heard);
        assert!(matches!(silence, Heard::Sound { level: 0.0, .. }), "{silence:?}");
    }
    let mut answers = Command::new("pw-link");
    answers.args(["Far:capture_MONO", "Link:input_MONO"]);
    assert!(answers.status().unwrap().success());
    assert_eq!(next_news(&mut heard), Heard::Hears);
    hears(&mut heard, 440);
    drop(far);
    assert_eq!(next_news(&mut heard), opened, "it is called again");
}

/// A loudspeaker is none, although it says what it plays to whoever asks.
#[test]
fn without_a_microphone_it_says_that_there_is_none() {
    if folder().is_none() {
        return;
    }
    let _sound = sound();
    for with_a_loudspeaker in [false, true] {
        if with_a_loudspeaker {
            loudspeaker();
        }
        let (_microphone, mut heard) = Microphone::open(None, Arc::default());
        assert_eq!(is_lost(&mut heard), Lost::NoMicrophone, "{with_a_loudspeaker}");
        assert_eq!(Microphone::is_there(), Err(Lost::NoMicrophone), "{with_a_loudspeaker}");
    }
    let _desk = Tone::new("Desk", 440, &[1]).plays();
    assert_eq!(Microphone::is_there(), Ok(()));
}

#[test]
fn it_does_not_wait_for_ever() {
    if folder().is_none() {
        return;
    }
    let desk = Tone::new("Desk", 440, &[1]);
    // Nobody links it to the microphone.
    let pipewire = pipewire();
    let plays = desk.plays();
    let since = Instant::now();
    let (_microphone, mut heard) = Microphone::open(None, Arc::default());
    assert_eq!(is_lost(&mut heard), Lost::Silent);
    println!("silent after {:?}", since.elapsed());
    assert!(since.elapsed() < Duration::from_secs(8));
    drop((plays, pipewire));

    // PipeWire ends.
    let sound = sound();
    let _desk = desk.plays();
    let (_microphone, mut heard) = Microphone::open(None, Arc::default());
    opens(&mut heard, "The Desk");
    drop(sound);
    let since = Instant::now();
    assert_eq!(is_lost(&mut heard), Lost::Gone);
    println!("gone after {:?}", since.elapsed());
}

/// Records with the microphone of the user, or with what these properties say.
fn record(properties: &str) -> Program {
    let file = folder().unwrap().join("recorded.wav");
    Program::start("pw-record", &["-P", properties, file.to_str().unwrap()])
}

/// It lasts as long as PipeWire does.
fn loudspeaker() {
    let properties = "{ factory.name = support.null-audio-sink, node.name = Speaker, media.class = Audio/Sink, \
                      object.linger = true, audio.position = [ FL FR ] }";
    says("pw-cli", &["create-node", "adapter", properties]);
    wait_for("the loudspeaker", || is_there("Speaker"));
}

#[test]
fn it_tells_who_else_hears_a_microphone_and_nobody_else() {
    if folder().is_none() {
        return;
    }
    let sound = sound();
    let _desk = Tone::new("Desk", 440, &[1]).plays();
    loudspeaker();
    let (_others, mut them) = Others::watch();
    assert_eq!(next(&mut them), []);

    // Dardo itself, a level, and what the computer plays: nobody.
    let (_microphone, mut heard) = Microphone::open(None, Arc::default());
    opens(&mut heard, "The Desk");
    let _level = record("{ stream.monitor = true, node.name = Level }");
    let _played = record("{ stream.capture.sink = true, node.name = Played }");
    wait_for("both of them", || is_there("Level") && is_there("Played"));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(them.try_recv(), Err(TryRecvError::Empty));

    let recorder = record("{}");
    assert_eq!(next(&mut them), [Whom::App("pw-record".into())]);
    drop(recorder);
    assert_eq!(next(&mut them), []);
    let _recorder = record("{ application.name = Zoom }");
    assert_eq!(next(&mut them), [Whom::App("Zoom".into())]);
    // With PipeWire everybody ends.
    drop(sound);
    assert_eq!(next(&mut them), []);
}
