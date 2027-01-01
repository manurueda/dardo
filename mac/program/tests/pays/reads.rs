//! A model that presses what its picture shows, or where the button of the page before stood.
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dardo_kernel::model::Turn;
use dardo_kernel::{Conversation, Frame, Model, ModelError, StreamTiming};
use dardo_picture::Picture;
use futures_util::StreamExt;
use futures_util::future::{LocalBoxFuture, ready};
use futures_util::stream::{self, LocalBoxStream};
use tokio::sync::mpsc::UnboundedSender;
use tokio::time::sleep;

use crate::model::{Colour, Mark, Marks};
use crate::page::Server;

/// So often it looks for what it does not find yet.
const LOOKS: u32 = 40;
/// A button, and nothing small of the same colour that is somebody else's.
const SIZE: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// As soon as a picture shows the page with the button.
    Picture,
    /// So many ms after the page showed it, where the button of the page before was.
    Shown(u64),
}

#[derive(Debug, Clone)]
pub struct Plan {
    /// The first line, in an app behind the windows of the user.
    pub opens: Option<String>,
    /// First the button of the page before, which leads there.
    pub goes: bool,
    pub when: When,
    /// Return, and no click.
    pub by_key: bool,
    pub page: u32,
}

#[derive(Default)]
pub struct State {
    plan: Option<Plan>,
    has_opened: bool,
    at: Option<(usize, usize)>,
    pub pressed: Option<Instant>,
    looks: u32,
    pub talk: Vec<String>,
}

pub struct Reads {
    pub server: Arc<Server>,
    pub now: RefCell<State>,
    /// Just before the press the app is told to sleep for so many ms.
    pub sleeps: RefCell<Option<(UnboundedSender<u64>, u64)>>,
}

impl Reads {
    pub fn new(server: Arc<Server>) -> Reads {
        Reads {
            server,
            now: RefCell::default(),
            sleeps: RefCell::default(),
        }
    }

    pub fn begin(&self, plan: Plan) {
        self.now.replace(State {
            plan: Some(plan),
            ..State::default()
        });
    }

    async fn reply(&self, told: String, frame: Option<Rc<Frame>>) -> String {
        let start = Instant::now();
        let app = frame.as_ref().and_then(|frame| frame.details().as_ref()?.app.clone());
        let writes = self.writes(frame).await;
        let end = told.char_indices().rev().take(500).last().map_or(0, |(at, _)| at);
        let took = start.elapsed().as_millis();
        self.now.borrow_mut().talk.push(format!(
            "{writes:?} in {took} ms, shown {app:?}, after {:?}",
            &told[end..]
        ));
        writes
    }

    async fn writes(&self, frame: Option<Rc<Frame>>) -> String {
        let Some(plan) = self.now.borrow().plan.clone() else {
            return "DONE Nobody asked for anything.\n".into();
        };
        let is_behind = plan.opens.is_some();
        if let Some(opens) = plan.opens.filter(|_| !self.now.borrow().has_opened) {
            self.now.borrow_mut().has_opened = true;
            return opens;
        }
        if self.now.borrow().pressed.is_some() {
            return "DONE It is open.\n".into();
        }
        let picture = frame.and_then(|frame| Picture::from_jpeg(&frame.jpeg).ok());
        let marks = picture.map(|picture| Marks::of(&picture));
        let largest = |colour| {
            let all = marks.iter().flat_map(|marks| marks.all(colour));
            all.filter(|mark| mark.width * mark.height > SIZE)
                .max_by_key(|mark| mark.width * mark.height)
                .copied()
        };
        let (button, is_there) = (
            largest(Colour::Magenta).map(|mark: Mark| mark.middle()),
            largest(Colour::Cyan).is_some(),
        );
        // Safari paints no page on GitHub's macOS 26. The page says where its button is,
        // and the picture is of the whole screen, a pixel for a point.
        let says = |page: u32| self.server.place(page).map(|at| (at.x as usize, at.y as usize));
        let (button, is_there) = match (button, says(plan.page)) {
            (None, Some(at)) if !is_behind => (Some(at), true),
            (None, None) if !is_behind && plan.goes => (says(plan.page - 1), false),
            _ => (button, is_there),
        };
        let before = self.now.borrow().at;
        if plan.goes && before.is_none() {
            let Some((x, y)) = button.filter(|_| !is_there) else {
                return self.again();
            };
            self.now.borrow_mut().at = Some((x, y));
            return format!("click {x} {y}\n");
        }
        let at = match (plan.when, before) {
            (When::Shown(after), Some(at)) => {
                let start = Instant::now();
                while self.server.told(&format!("shown/{}", plan.page)).is_none()
                    && start.elapsed() < Duration::from_secs(20)
                {
                    sleep(Duration::from_millis(3)).await;
                }
                sleep(Duration::from_millis(after)).await;
                at
            }
            _ => match button.filter(|_| is_there) {
                Some(at) => at,
                None => return self.again(),
            },
        };
        let sleeps = self.sleeps.borrow().clone();
        if let Some((tell, ms)) = sleeps {
            let _ = tell.send(ms);
            sleep(Duration::from_millis(150)).await;
        }
        self.now.borrow_mut().pressed = Some(Instant::now());
        if plan.by_key {
            "press return\n".into()
        } else {
            format!("click {} {}\n", at.0, at.1)
        }
    }

    fn again(&self) -> String {
        let looks = &mut self.now.borrow_mut().looks;
        *looks += 1;
        if *looks > LOOKS {
            "DONE I do not see it.\n".into()
        } else {
            format!("wait {}\n", 100 + *looks)
        }
    }
}

pub struct Asked(pub Rc<Reads>);

impl Model for Reads {
    fn name(&self) -> &'static str {
        "fake:reads"
    }

    fn stream<'a>(&'a self, turn: Turn<'a>) -> LocalBoxStream<'a, Result<String, ModelError>> {
        turn.timing.mark_headers();
        turn.timing.mark_token();
        stream::once(ready(Ok("done \"Only in a conversation\"\n".to_owned()))).boxed_local()
    }
}

impl Conversation for Asked {
    fn name(&self) -> &str {
        "fake:reads"
    }

    fn ready(&mut self) -> LocalBoxFuture<'_, Result<bool, ModelError>> {
        Box::pin(ready(Ok(true)))
    }

    /// Nobody asks for what was only begun.
    fn reads_ahead(&self) -> bool {
        false
    }

    fn ask<'a>(
        &'a mut self,
        text: &'a str,
        images: &'a [Rc<Frame>],
        timing: &'a StreamTiming,
    ) -> LocalBoxStream<'a, Result<String, ModelError>> {
        let (told, frame) = (text.to_owned(), images.last().cloned());
        stream::once(async move {
            let reply = self.0.reply(told, frame).await;
            timing.mark_headers();
            timing.mark_token();
            Ok(reply)
        })
        .boxed_local()
    }
}
