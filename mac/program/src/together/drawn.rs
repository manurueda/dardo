//! A picture that they ask for: from their words to the strokes of the pointer, on a screen
//! that shows what those do.

use std::cell::RefCell;
use std::rc::Rc;

use dardo_app::testing::FakeMac;
use dardo_hands::Input;
use dardo_kernel::Job;
use dardo_kernel::testing::Reply;
use dardo_picture::Picture;
use dardo_protocol::Mode;
use dardo_protocol::brain::End;
use dardo_system::Point;

use super::shows;
use super::typed::{CLAUDE_CODE, in_editor};
use super::world::World;

const WIDTH: usize = 400;
const HEIGHT: usize = 200;
const GRAY: [u8; 3] = [192; 3];
const WHITE: [u8; 3] = [255; 3];
const BLACK: [u8; 3] = [0; 3];
/// The white part of the editor: x, y, w and h. Its colors are under it.
const PAPER: [usize; 4] = [140, 40, 240, 100];
const COLORS: [u32; 14] = [
    0x000000, 0x808080, 0x800000, 0x808000, 0x008000, 0x000080, 0x804000, 0xffffff, 0xc0c0c0, 0xff0000, 0xffff00,
    0x00ff00, 0x0000ff, 0x00ffff,
];

/// What is there when the pointer has gone from one place to another. The first of them is
/// where its button went down.
type Drags = fn(&mut Picture, [Point; 3]);

struct Page {
    screen: RefCell<Picture>,
    drags: Drags,
}

fn square(screen: &mut Picture, [x, y, w, h]: [usize; 4], color: [u8; 3]) {
    for y in y..y + h {
        let row = &mut screen.rgb[3 * (y * WIDTH + x)..][..3 * w];
        row.chunks_exact_mut(3).for_each(|pixel| pixel.copy_from_slice(&color));
    }
}

/// A pen, three points wide.
fn draws(screen: &mut Picture, [_, from, to]: [Point; 3]) {
    let steps = from.distance(to).ceil().max(1.0) as u32;
    for step in 0..=steps {
        let at = from.toward(to, f64::from(step) / f64::from(steps));
        square(screen, [at.x as usize - 1, at.y as usize - 1, 3, 3], BLACK);
    }
}

/// A card. It goes along from the third point on, as in a browser.
fn takes_away(screen: &mut Picture, [from, _, to]: [Point; 3]) {
    if from.distance(to) >= 3.0 {
        square(screen, PAPER, GRAY);
    }
}

impl Page {
    fn new(drags: Drags) -> Rc<Page> {
        let mut screen = Picture {
            width: WIDTH,
            height: HEIGHT,
            rgb: GRAY.repeat(WIDTH * HEIGHT),
        };
        square(&mut screen, PAPER, WHITE);
        for (n, color) in COLORS.into_iter().enumerate() {
            let (x, y) = (150 + 14 * (n % 7), 155 + 14 * (n / 7));
            let [_, red, green, blue] = color.to_be_bytes();
            square(&mut screen, [x - 1, y - 1, 11, 11], [64; 3]);
            square(&mut screen, [x, y, 10, 10], [red, green, blue]);
        }
        Rc::new(Page {
            screen: screen.into(),
            drags,
        })
    }

    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let screen = self.screen.borrow();
        [0, 1, 2].map(|part| screen.rgb[3 * (y * WIDTH + x) + part])
    }

    /// It is on the screen from now on, with whatever the pointer does to it.
    async fn is_shown(self: Rc<Page>, mac: Rc<FakeMac>) {
        // Where the button went down, where the pointer is, and the screen before each line.
        let (mut stroke, mut before) = (None, vec![]);
        let mut shown = None;
        let sent = mac.sent.clone();
        let next = || {
            let mut screen = self.screen.borrow_mut();
            for (input, _) in sent.sent() {
                match input {
                    Input::Down { at, .. } => stroke = Some([at; 2]),
                    Input::Drag(_, at) | Input::Draw(_, at) => {
                        let [began, from] = stroke.expect("the button is down");
                        if from == began {
                            before.push(screen.clone());
                        }
                        (self.drags)(&mut screen, [began, from, at]);
                        stroke = Some([began, at]);
                    }
                    Input::Up { .. } => stroke = None,
                    // The keys that take a step back.
                    Input::KeyDown("z") => {
                        before.pop().into_iter().for_each(|before| *screen = before);
                    }
                    _ => {}
                }
            }
            let jpeg = screen.to_jpeg(90);
            let is_new = shown.as_ref() != Some(&jpeg);
            shown = Some(jpeg.clone());
            (jpeg, is_new.then_some([0, 0, WIDTH as i64, HEIGHT as i64]))
        };
        shows(mac, (WIDTH as u32, HEIGHT as u32), next).await;
    }
}

/// "Draw me a house" where this page is in front.
async fn draws_on(page: &Rc<Page>, replies: &[&str]) -> World {
    let replies: Vec<Reply> = replies.iter().map(|reply| Reply::from(*reply)).collect();
    let world = World::new(in_editor(Mode::Drive, CLAUDE_CODE), "New note", replies).await;
    world.films(Job::spawn(page.clone().is_shown(world.mac.clone())));
    world.pass(1.0).await;
    world.types("Draw me a house");
    world.ends(1).await;
    // What the last line did is on the screen by then.
    world.pass(0.1).await;
    world
}

const HOUSE: &str = "draw \"M160 60L260 60L260 120L160 120Z\" fill=yellow\ndraw \"M280 60L340 120\"\n";

#[tokio::test(flavor = "local", start_paused = true)]
async fn a_picture_is_drawn_from_their_words_on() {
    let page = Page::new(draws);
    let world = draws_on(&page, &[&format!("{HOUSE}DONE A house.\n")]).await;
    assert_eq!(world.orders(), [("Draw me a house".to_owned(), End::Done)]);
    let places = [(160, 60), (210, 60), (260, 90), (200, 120), (160, 90), (310, 90)];
    assert_eq!(places.map(|(x, y)| page.at(x, y)), [BLACK; 6]);
    assert_eq!([page.at(200, 90), page.at(300, 60)], [WHITE; 2]);
}

/// What looks like a canvas is a card, and that stays.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_page_with_cards_stays_as_it_is() {
    let page = Page::new(takes_away);
    let house = format!("{HOUSE}DONE A house.\n");
    draws_on(&page, &[&house, "DONE There is no canvas.\n"]).await;
    assert_eq!(page.at(200, 90), WHITE, "the card was taken away");
}

/// There is no bucket. The colors say so, and the last line is still there.
#[tokio::test(flavor = "local", start_paused = true)]
async fn a_picture_that_gets_no_colors_keeps_its_lines() {
    let page = Page::new(draws);
    let house = format!("{HOUSE}click 20 100\npour\nDONE A house.\n");
    draws_on(&page, &[&house, "DONE It has no colors.\n"]).await;
    assert_eq!(page.at(310, 90), BLACK, "a line was taken back");
}
