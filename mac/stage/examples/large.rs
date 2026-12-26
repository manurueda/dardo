//! A film of a long request, painted by the stage itself over pictures of a desk. No
//! window is shown.
//!
//! `cargo run -p dardo-stage --features testing --example large -- OUT SCRIPT LOOK WAY WHAT`
//!
//! SCRIPT has a line for each thing that happens: when, in thousandths of a second,
//! what, and its words, with a tab between them. The pictures that it names are beside
//! it, as `NAME.png` and, blurred, `NAME-blurred.png`. The first one is `display`, with how
//! large that is, the language and how large the letters are: `large` or `extra`. LOOK is
//! `dark` or `light`, WAY is `light`, `glass` or `aside`. WHAT is `film:NAME:FROM:TO`, which
//! `ffmpeg` writes, or `stills:NAME:AT,AT…`, with `NAME-AT` as the name of each; one can ask
//! for many.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    story::paint();
}

#[cfg(target_os = "macos")]
mod story {
    use std::collections::BTreeMap;
    use std::env::args;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    use dardo_language::Written;
    use dardo_lines::testing::line;
    use dardo_protocol::Label;
    use dardo_protocol::brain::{PlanUpdated, StepWhy};
    use dardo_stage::testing::{Dress, Way, WholeFilm};
    use dardo_stage::{Asks, Choices, Landing, Stage, TextSize};
    use dardo_system::testing::FakeDesk;
    use dardo_system::{Desk, Mapping, Point, Rect};

    const FRAMES: u64 = 60;
    const SCALE: f64 = 2.0;

    /// When, what, and its words.
    type Event = (u64, String, Vec<String>);

    /// What was told so far.
    struct World {
        stage: Stage,
        plan: PlanUpdated,
        /// The words of the two buttons.
        answers: [&'static str; 2],
        /// From where to where the pointer goes, since when and for how long.
        pointer: (Point, Point, u64, u64),
        /// The pictures of the desk: what it is now, and what the film has.
        behind: [Shown; 2],
        folder: PathBuf,
        start: Instant,
    }

    /// The name of a picture, and of the one that is there.
    #[derive(Default)]
    struct Shown {
        wanted: String,
        there: String,
    }

    pub fn paint() {
        let mut args = args().skip(1);
        let mut next = || args.next().expect("OUT SCRIPT LOOK WAY WHAT…");
        let (out, script, look, way) = (PathBuf::from(next()), PathBuf::from(next()), next(), next());
        let wanted: Vec<String> = args.collect();
        let events = read(&fs::read_to_string(&script).expect("no script"));
        fs::create_dir_all(&out).expect("no folder");
        for what in wanted {
            let parts: Vec<&str> = what.split(':').collect();
            let ms = |n: usize| parts[n].parse::<u64>().expect("a number of milliseconds");
            let folder = script.parent().expect("it is in a folder").join(&look);
            match parts[0] {
                "film" => {
                    let file = out.join(format!("{}-{look}.mp4", parts[1]));
                    film(&events, &folder, &look, &way, ms(2)..ms(3), &file);
                }
                "stills" => {
                    let moments = parts[2].split(',').map(|at| at.parse().expect("milliseconds"));
                    let moments: Vec<u64> = moments.collect();
                    let file = |at: u64| out.join(format!("{}-{at}-{look}.png", parts[1]));
                    stills(&events, &folder, &look, &way, &moments, file);
                }
                other => panic!("{other} is neither a film nor stills"),
            }
        }
    }

    fn read(script: &str) -> Vec<Event> {
        let event = |line: &str| {
            let mut parts = line.split('\t').map(str::to_owned);
            let at = parts.next()?.parse().ok()?;
            Some((at, parts.next()?, parts.collect()))
        };
        script.lines().filter_map(event).collect()
    }

    /// The display: the first thing that a script says.
    fn begin(
        events: &[Event],
        folder: &Path,
        look: &str,
        way: &str,
        start: Instant,
    ) -> (World, WholeFilm, tokio_scene::Seen) {
        let number = |text: &String| text.parse::<f64>().expect("a number");
        let (_, _, size) = events
            .iter()
            .find(|(_, what, _)| what == "display")
            .expect("no display");
        let area = Rect::new(0.0, 0.0, number(&size[0]), number(&size[1]));
        let speaks = size.get(2).map_or("es", String::as_str);
        let choices = Choices {
            shown_in: Some(Written::of(speaks).expect("nobody has written that language")),
            text_size: match size.get(3).map(String::as_str) {
                Some("large") => TextSize::Large,
                Some("extra") => TextSize::ExtraLarge,
                _ => TextSize::Standard,
            },
            ..Choices::default()
        };
        let (stage, seen) = Stage::new(choices, start);
        let way = Way {
            dress: if way == "glass" { Dress::Glass } else { Dress::Light },
            is_aside: way == "aside",
        };
        let mut film = WholeFilm::new(area, look == "dark", choices.text_size, SCALE, way);
        if let Ok(pointer) = fs::read(folder.join("pointer.png")) {
            let (_, _, size) = events
                .iter()
                .find(|(_, what, _)| what == "arrow")
                .expect("how large is the pointer?");
            film.pointer(&pointer, number(&size[0]), number(&size[1]));
        }
        let world = World {
            stage,
            plan: PlanUpdated::default(),
            answers: if speaks == "en" { ["No", "Yes"] } else { ["No", "Sí"] },
            pointer: (Point::default(), Point::default(), 0, 0),
            behind: Default::default(),
            folder: folder.to_owned(),
            start,
        };
        (world, film, seen)
    }

    /// Paints the frames that are `seen`, and tells `take` when each is there.
    fn run(
        events: &[Event],
        (folder, look, way): (&Path, &str, &str),
        until: u64,
        seen: impl Fn(u64) -> bool,
        mut take: impl FnMut(&WholeFilm),
    ) {
        let start = Instant::now();
        let (mut world, mut film, scene) = begin(events, folder, look, way, start);
        let mut left = events.iter().peekable();
        for frame in 0.. {
            let ms = frame * 1000 / FRAMES;
            if ms > until {
                return;
            }
            while let Some((at, what, words)) = left.next_if(|(at, ..)| *at <= ms) {
                world.tell(*at, what, words);
            }
            let is_seen = seen(frame);
            if is_seen {
                world.lay(&mut film);
            }
            let scene = scene.borrow().clone();
            film.step(
                &scene,
                world.pointer_at(ms),
                start + Duration::from_micros(frame * 1_000_000 / FRAMES),
                is_seen,
            );
            if is_seen {
                take(&film);
            }
        }
    }

    fn stills(events: &[Event], folder: &Path, look: &str, way: &str, moments: &[u64], file: impl Fn(u64) -> PathBuf) {
        let last = moments.iter().copied().max().unwrap_or_default();
        let names = moments.iter().map(|at| (at * FRAMES / 1000, file(*at)));
        let names: BTreeMap<u64, PathBuf> = names.collect();
        let mut files = names.values();
        run(
            events,
            (folder, look, way),
            last,
            |frame| names.contains_key(&frame),
            |film| {
                let file = files.next().expect("one for each that is seen");
                fs::write(file, film.png()).expect("the picture cannot be written");
            },
        );
    }

    fn film(events: &[Event], folder: &Path, look: &str, way: &str, part: std::ops::Range<u64>, file: &Path) {
        let mut ffmpeg: Option<Child> = None;
        let first = part.start * FRAMES / 1000;
        run(
            events,
            (folder, look, way),
            part.end,
            |frame| frame >= first,
            |film| {
                let ffmpeg = ffmpeg.get_or_insert_with(|| written(film.size(), file));
                film.write(ffmpeg.stdin.as_mut().expect("it reads"))
                    .expect("ffmpeg has stopped");
            },
        );
        if let Some(mut ffmpeg) = ffmpeg {
            drop(ffmpeg.stdin.take());
            assert!(
                ffmpeg.wait().expect("ffmpeg was there").success(),
                "ffmpeg could not write it"
            );
        }
    }

    fn written((wide, high): (usize, usize), file: &Path) -> Child {
        let colours = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p";
        let mut ffmpeg = Command::new("/opt/homebrew/bin/ffmpeg");
        ffmpeg.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgr0"]);
        ffmpeg.args([
            "-s",
            &format!("{wide}x{high}"),
            "-r",
            &FRAMES.to_string(),
            "-i",
            "-",
            "-vf",
            colours,
        ]);
        ffmpeg.args([
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "17",
            "-tune",
            "animation",
        ]);
        // One can jump to each half second at once.
        ffmpeg.args([
            "-g",
            "30",
            "-threads",
            "4",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
        ]);
        ffmpeg.args(["-color_trc", "bt709", "-movflags", "+faststart", "-an"]);
        ffmpeg.arg(file).stdin(Stdio::piped()).spawn().expect("no ffmpeg")
    }

    impl World {
        fn pointer_at(&self, ms: u64) -> Point {
            let (from, to, since, lasts) = self.pointer;
            let share = match lasts {
                0 => 1.0,
                _ => (ms.saturating_sub(since) as f64 / lasts as f64).min(1.0),
            };
            from.toward(to, share * share * (3.0 - 2.0 * share))
        }

        /// What is behind it now. Most of those before nobody has seen.
        fn lay(&mut self, film: &mut WholeFilm) {
            let puts: [fn(&mut WholeFilm, &[u8]); 2] = [WholeFilm::behind, WholeFilm::through_glass];
            for (one, put) in self.behind.iter_mut().zip(puts) {
                if one.wanted != one.there {
                    let file = self.folder.join(format!("{}.png", one.wanted));
                    put(
                        film,
                        &fs::read(&file).unwrap_or_else(|_| panic!("no {}", file.display())),
                    );
                    one.there.clone_from(&one.wanted);
                }
            }
        }

        fn tell(&mut self, ms: u64, what: &str, words: &[String]) {
            let now = self.start + Duration::from_millis(ms);
            let text = words.first().map_or("", String::as_str);
            let number = |n: usize| words[n].parse::<f64>().unwrap_or_else(|_| panic!("{what}: {words:?}"));
            let stage = &mut self.stage;
            match what {
                "display" | "arrow" => {}
                "desk" => text.clone_into(&mut self.behind[0].wanted),
                "blurred" => text.clone_into(&mut self.behind[1].wanted),
                // The hand of the user, or the system when the agent clicks: at once.
                "pointer" => {
                    let to = Point::new(number(0), number(1));
                    let lasts = words.get(2).map_or(0, |_| number(2) as u64);
                    self.pointer = (self.pointer_at(ms), to, ms, lasts);
                }
                "fly" => stage.fly(Point::new(number(0), number(1)), now),
                "aim" => stage.preview(Point::new(number(0), number(1)), now),
                "microphone" => stage.microphone(text == "on", now),
                "level" => stage.level(number(0)),
                "heard" => stage.transcript(text, now),
                "say" => stage.say(text, now),
                "typing" => stage.typing(text, now),
                "label" => {
                    let label = match text {
                        "working" => Label::Working,
                        "thinking" => Label::Thinking,
                        "asking" => Label::Asking,
                        "paused" => Label::Paused,
                        _ => Label::Listening,
                    };
                    stage.label(label, now);
                }
                "ask" => {
                    let [no, yes] = self.answers;
                    let asks = Asks {
                        about: text.to_owned(),
                        no,
                        yes,
                        is_theirs: false,
                    };
                    stage.ask(asks, None::<Duration>, now);
                }
                "answered" => stage.answered_aloud(now),
                "yes" => stage.answered(true, now),
                "done" => stage.done(now),
                "title" => text.clone_into(&mut self.plan.title),
                "steps" => {
                    self.plan.steps = words
                        .iter()
                        .map(|step| step.trim_start_matches('+').to_owned())
                        .collect();
                    let added = words.iter().enumerate().filter(|(_, step)| step.starts_with('+'));
                    self.plan.added = added.map(|(place, _)| place).collect();
                }
                "skipped" | "failed" => {
                    let why = StepWhy {
                        step: number(0) as usize,
                        why: words[1].clone(),
                    };
                    match what {
                        "skipped" => self.plan.skipped.push(why),
                        _ => self.plan.failed.push(why),
                    }
                }
                // So many are over. With all that was said before.
                "at" => {
                    self.plan.done = number(0) as usize;
                    stage.plan(&self.plan, now);
                }
                "open" => stage.unfold(true, now),
                "fold" => stage.unfold(false, now),
                "answer" => {
                    let desk = FakeDesk::new();
                    let display = desk.displays()[0];
                    let picture = Mapping {
                        width: display.area.w as u32,
                        height: display.area.h as u32,
                        display: display.id,
                        area: display.area,
                    };
                    let line = line(&format!("answer \"{text}\""));
                    let landing = Landing::find(&desk, &line, Some(picture), None, None, |_| Vec::new());
                    stage.draw(landing, now).expect("an answer");
                }
                other => panic!("nobody knows {other}"),
            }
        }
    }

    mod tokio_scene {
        pub type Seen = tokio::sync::watch::Receiver<dardo_stage::Scene>;
    }
}
