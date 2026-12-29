//! What Dardo reads aloud, into a list: nobody hears it. macOS hands the sound
//! over on the main thread, where libtest runs nothing, so this is a program of
//! its own.
//!
//! One test alone: `cargo test -p dardo-voice --test aloud -- <name>`

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::{Arc, Mutex, PoisonError};
    use std::thread;
    use std::time::{Duration, Instant};
    use std::{env, panic};

    use dardo_protocol::media::RATE;
    use dardo_voice::{Kind, Reader, Reading, voices};
    use objc2_foundation::{NSDate, NSRunLoop};

    const TESTS: &[(&str, fn())] = &[
        (
            "a_text_becomes_sound_and_nobody_hears_it",
            a_text_becomes_sound_and_nobody_hears_it,
        ),
        ("nothing_comes_after_it_was_stopped", nothing_comes_after_it_was_stopped),
        (
            "a_voice_that_is_there_already_begins_sooner",
            a_voice_that_is_there_already_begins_sooner,
        ),
        (
            "nothing_is_read_in_the_wrong_language",
            nothing_is_read_in_the_wrong_language,
        ),
    ];

    /// What it has read, and when the first of it came.
    #[derive(Clone, Default)]
    struct Read(Arc<Mutex<(Vec<i16>, Option<Instant>)>>);

    impl Read {
        fn reader(&self) -> Reader {
            let read = self.clone();
            Reader::new(move |sound| {
                let mut read = read.0.lock().unwrap_or_else(PoisonError::into_inner);
                read.0.extend(sound);
                read.1.get_or_insert_with(Instant::now);
            })
        }

        fn count(&self) -> usize {
            self.0.lock().unwrap().0.len()
        }
    }

    fn in_english(text: &str) -> Reading {
        Reading {
            text: text.into(),
            language: "en".into(),
            voice: None,
            rate: 0.5,
        }
    }

    fn wait(until: impl Fn() -> bool) {
        let began = Instant::now();
        while !until() {
            assert!(began.elapsed() < Duration::from_secs(20), "it takes too long");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn a_text_becomes_sound_and_nobody_hears_it() {
        let read = Read::default();
        let reader = read.reader();
        reader.read(in_english("I have sent the message to Ada."));
        assert!(reader.is_busy());
        wait(|| !reader.is_busy());
        let first = read.count();
        let loudest = read
            .0
            .lock()
            .unwrap()
            .0
            .iter()
            .map(|sample| sample.unsigned_abs())
            .max();
        println!("{} ms of sound, at most {loudest:?}", first * 1_000 / RATE as usize);
        assert!(first > RATE as usize && loudest > Some(1_000));
        reader.read(in_english("And then I have sent it to Grace, too."));
        wait(|| !reader.is_busy());
        assert!(read.count() > first + RATE as usize, "it goes on with the next one");
    }

    fn nothing_comes_after_it_was_stopped() {
        let read = Read::default();
        let reader = read.reader();
        reader.read(in_english(&"And so it goes on and on. ".repeat(20)));
        reader.read(in_english("Nobody hears this."));
        wait(|| read.count() > 0);
        reader.stop();
        let count = read.count();
        wait(|| !reader.is_busy());
        assert_eq!(read.count(), count);
        reader.read(in_english("But this one."));
        wait(|| !reader.is_busy());
        assert!(read.count() > count);
    }

    fn a_voice_that_is_there_already_begins_sooner() {
        let read = Read::default();
        let reader = read.reader();
        reader.read(in_english(""));
        wait(|| !reader.is_busy());
        assert_eq!(read.count(), 0, "there is nothing to read");
        let since = Instant::now();
        reader.read(in_english("Done."));
        wait(|| !reader.is_busy());
        let first = read.0.lock().unwrap().1.unwrap();
        println!("the first sound after {:?}", first - since);
        assert!(first - since < Duration::from_secs(1));
    }

    fn nothing_is_read_in_the_wrong_language() {
        let read = Read::default();
        let reader = read.reader();
        let voices = voices();
        assert!(voices.iter().any(|voice| voice.kind > Kind::Small));
        // Nobody has a voice for the language of the Klingons.
        reader.read(Reading {
            language: "tlh".into(),
            ..in_english("nuqneH")
        });
        wait(|| !reader.is_busy());
        assert_eq!(read.count(), 0);
    }

    pub fn main() {
        let words: Vec<String> = env::args().skip(1).collect();
        let wanted = words.iter().find(|word| !word.starts_with('-')).cloned();
        let tests = thread::spawn(move || {
            for (name, test) in TESTS {
                if wanted.as_deref().is_none_or(|wanted| name.contains(wanted)) {
                    test();
                    println!("{name}: ok");
                }
            }
        });
        while !tests.is_finished() {
            NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.02));
            thread::sleep(Duration::from_millis(1));
        }
        if let Err(why) = tests.join() {
            panic::resume_unwind(why);
        }
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    mac::main();
}
