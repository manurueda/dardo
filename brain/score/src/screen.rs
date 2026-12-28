//! The screen of the drawn Mac, as the brain gets it. A picture is one gray, and another one for each state of the Mac:
//! nobody reads it. What is new comes once the screen has drawn it. The last one comes again each second, as from the
//! app for the Mac: after a stop the brain waits for one that is from after that.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::convert::Infallible;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use dardo_kernel::wire::Wire;
use dardo_picture::Picture;
use dardo_protocol::brain::FrameMeta;
use dardo_protocol::ev;
use tokio::sync::Notify;
use tokio::time::{Instant, timeout_at};

pub const WIDTH: u32 = 320;
pub const HEIGHT: u32 = 200;

const AGAIN: Duration = Duration::from_secs(1);
/// Two pictures differ by more bytes than this. Then the brain knows by their length that the screen is another one.
/// Else it compares their pixels on another thread, and what comes first in the same millisecond would be luck.
const APART: usize = 5000;
/// So many differ by that. The next ones have the same lengths and other grays.
const LENGTHS: usize = 64;

pub struct Screen {
    wire: Rc<Wire>,
    /// So many states there were until now.
    states: Cell<usize>,
    /// Those that are not to be seen yet, and when they are.
    coming: RefCell<VecDeque<(Instant, usize)>>,
    news: Notify,
    shown: Cell<u32>,
}

impl Screen {
    pub fn new(wire: Rc<Wire>) -> Screen {
        Screen {
            wire,
            states: Cell::default(),
            coming: RefCell::default(),
            news: Notify::new(),
            shown: Cell::default(),
        }
    }

    /// Something on the Mac is not as it was. One sees that after so long.
    pub fn changes(&self, after: Duration) {
        self.states.set(self.states.get() + 1);
        self.coming
            .borrow_mut()
            .push_back((Instant::now() + after, self.states.get()));
        self.news.notify_one();
    }

    pub async fn shows(&self) -> Infallible {
        let mut last = picture(0);
        self.show(&last, true);
        let mut again = Instant::now() + AGAIN;
        loop {
            let next = self.coming.borrow().front().copied();
            let next = next.filter(|(at, _)| *at <= again);
            let until = next.map_or(again, |(at, _)| at);
            if timeout_at(until, self.news.notified()).await.is_ok() {
                // It may be there before what this waits for.
                continue;
            }
            if let Some((_, state)) = next {
                self.coming.borrow_mut().pop_front();
                last = picture(state);
            }
            self.show(&last, next.is_some());
            again = Instant::now() + AGAIN;
        }
    }

    fn show(&self, picture: &[u8], is_new: bool) {
        self.shown.set(self.shown.get() + 1);
        let whole = [0, 0, WIDTH, HEIGHT];
        self.wire.show(self.shown.get(), picture);
        let details = FrameMeta {
            seq: self.shown.get().into(),
            display: Some(1),
            region: Some(whole.map(f64::from)),
            changed_rect: Some(if is_new { whole.map(i64::from).into() } else { vec![] }),
            captured: Some(self.wire.clock.now()),
            ..FrameMeta::default()
        };
        self.wire.tell(ev::FRAME_META, &details);
    }
}

fn picture(state: usize) -> Vec<u8> {
    // The next one is much brighter or much darker, and 256 of them are all grays there are. The first one is not
    // black, which hides something.
    let mut jpeg = drawn((40 + state * 97) % GRAYS).to_vec();
    // Whoever reads a JPEG stops at its end.
    jpeg.resize(jpeg.len() + state % LENGTHS * APART, 0);
    jpeg
}

const GRAYS: usize = 256;

/// One of a gray. It takes longer to draw one than to play a second of an order, and all Macs show the same.
fn drawn(gray: usize) -> &'static [u8] {
    static DRAWN: [OnceLock<Vec<u8>>; GRAYS] = [const { OnceLock::new() }; GRAYS];
    DRAWN[gray].get_or_init(|| {
        let (width, height) = (WIDTH as usize, HEIGHT as usize);
        let rgb = vec![gray as u8; width * height * 3];
        Picture { width, height, rgb }.to_jpeg(80)
    })
}

#[cfg(test)]
mod tests {
    use dardo_kernel::connection::Message;
    use dardo_kernel::job::unless;
    use dardo_picture::{Gray, VISIBLY};
    use dardo_protocol::brain::{ClientEvent, Incoming};
    use dardo_protocol::media::decode;
    use tokio::sync::mpsc::unbounded_channel;
    use tokio::time::sleep;

    use super::*;

    #[test]
    fn another_state_is_another_picture_at_first_sight() {
        let all: Vec<Vec<u8>> = (0..=LENGTHS + 1).map(picture).collect();
        for two in all.windows(2) {
            // `ANOTHER_SCREEN` in `eyes.rs` of `brain/live`.
            assert!(two[0].len().abs_diff(two[1].len()) > 4096);
        }
        // Whoever compares the pixels all the same sees it, too.
        let gray = |state: usize| Gray::from_jpeg(&all[state]).unwrap();
        for (one, other) in [(0, 1), (1, 2), (0, LENGTHS)] {
            let (one, other) = (gray(one), gray(other));
            assert_eq!((one.width, one.height), (320, 200));
            assert_eq!(one.changed(&other, one.whole(), VISIBLY), 1.0);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn what_is_new_comes_in_its_time_and_the_last_one_again_each_second() {
        let (told, mut heard) = unbounded_channel();
        let screen = Screen::new(Rc::new(Wire::new(told)));
        let start = Instant::now();
        let changes = async {
            sleep(Duration::from_millis(1300)).await;
            screen.changes(Duration::from_millis(350));
            sleep(Duration::from_millis(100)).await;
            screen.changes(Duration::from_millis(350));
            sleep(Duration::from_millis(1700)).await;
        };
        unless(changes, screen.shows()).await.unwrap_err();
        let mut pictures = vec![];
        let mut told = vec![];
        while let Ok(message) = heard.try_recv() {
            match message {
                Message::Media(media) => pictures.push(decode(&media).unwrap().3.to_vec()),
                Message::Text(text) => match Incoming::parse(&text).unwrap().event {
                    ClientEvent::FrameMeta(details) => {
                        let ms = (details.captured.unwrap() * 1000.0).round();
                        told.push((details.seq, ms, !details.changed_rect.unwrap().is_empty()));
                    }
                    other => panic!("{other:?}"),
                },
            }
        }
        assert_eq!(start.elapsed().as_millis(), 3100);
        let expected = [
            (1, 0.0, true),
            (2, 1000.0, false),
            (3, 1650.0, true),
            (4, 1750.0, true),
            (5, 2750.0, false),
        ];
        assert_eq!(told, expected);
        assert_eq!(pictures, [0, 0, 1, 2, 2].map(picture));
    }
}
