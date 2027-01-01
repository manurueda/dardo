//! One element of whatever app, asked for alone. Which one it is says
//! [`crate::uia::alone`].
//!
//! Nobody stands still for an app that hangs: every question has a thread of its
//! own. Windows gives up on such an app after a while, and so the thread ends, too.

use std::cell::{Cell, OnceCell};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use dardo_console::anew::{Page, newest};
use dardo_console::backend::{Answer, NoAnswer};
use dardo_console::plan::Mapping;
use dardo_console::privacy::{AxNode, DIALOG_NODES};
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationElement, IUIAutomationTreeWalker,
    TreeScope, TreeScope_Children, TreeScope_Element,
};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::USER_DEFAULT_SCREEN_DPI;

use super::{err, flag, known, parts, request, request_among};
use crate::uia::alone::{Outwards, clicked, focused, is_pressed, page_of_chrome};
use crate::uia::{Patterns, UiaElement, control, property};
use crate::win::probe;

/// How far out from an element the desktop is looked for: a page has many groups
/// in each other. What is further out may be a dialog that nobody saw.
const DEPTH: usize = 100;
/// Elements of a dialog that are read for what it asks. With the last one its text says that there is more.
const PARTS: usize = DIALOG_NODES + 1;
/// For what more there is to say of a box, however slow its app is: the brain waits for it.
const MORE: Duration = Duration::from_millis(300);

/// Asked about a page for the first time, Firefox has said all of it after this long, also of a heavy one.
const READY: Duration = Duration::from_millis(500);

/// Since when a program is asked about its pages: its process, and when that began.
static ASKED: Mutex<BTreeMap<(u32, Option<u64>), Instant>> = Mutex::new(BTreeMap::new());
/// What of a program has the keys, in its words, and since when it says so.
static SAID: Mutex<BTreeMap<(u32, Option<u64>), (String, Instant)>> = Mutex::new(BTreeMap::new());

/// The programs that were seen to look anew at a place.
static LOOKED: Mutex<BTreeSet<u32>> = Mutex::new(BTreeSet::new());

#[derive(Clone, Copy)]
pub(super) enum Question {
    /// What a click there presses. A pixel of the screens.
    At(POINT),
    /// What has the keys.
    Focus,
}

/// In the pixels of the picture. `within`: nobody waits for it any longer.
pub(super) fn ask(question: Question, picture: Mapping, within: Duration) -> Answer {
    let (tell, answer) = mpsc::channel();
    let asks = move || {
        let says = |node: Option<AxNode>| drop(tell.send(node));
        // Without an answer not a word: it may be anything.
        if let Ok(found) = look(question, picture, within, &|node| says(Some(node))) {
            says(found);
        }
    };
    let _ = thread::Builder::new().spawn(asks);
    answer
}

/// `first` hears what is known before more is asked.
fn look(
    question: Question,
    picture: Mapping,
    within: Duration,
    first: &dyn Fn(AxNode),
) -> Result<Option<AxNode>, NoAnswer> {
    let eyes = Eyes::open(within).map_err(|_| NoAnswer)?;
    let Some(around) = eyes.around(question)? else {
        return Ok(None);
    };
    let start_time = probe::memo_start_time();
    let in_picture = |node: AxNode| AxNode {
        rect: picture.to_picture(node.rect.map(|side| side as f64)),
        ..node
    };
    let node = match question {
        Question::At(_) => clicked(&around, &start_time, &|node| first(in_picture(node.clone()))),
        Question::Focus => focused(&around, &start_time),
    }?;
    Ok(node.map(in_picture))
}

/// `None`: there is none. Windows says so with an error that is none.
fn there<T>(got: windows::core::Result<T>) -> Result<Option<T>, NoAnswer> {
    match got {
        Ok(one) => Ok(Some(one)),
        Err(nothing) if nothing.code().is_ok() => Ok(None),
        Err(_) => Err(NoAnswer),
    }
}

/// UI Automation for one question, that waits for no app for long.
struct Eyes {
    uia: IUIAutomation2,
    walker: IUIAutomationTreeWalker,
    /// What an element is, without its names.
    kind: IUIAutomationCacheRequest,
    named: IUIAutomationCacheRequest,
    /// And with what is right in it.
    whole: IUIAutomationCacheRequest,
    /// Out of an element through all that its app has. The other one leaves out what is no control, as `<p>`.
    raw: IUIAutomationTreeWalker,
    /// `named` and `whole` among all of that.
    boxed: IUIAutomationCacheRequest,
    in_box: IUIAutomationCacheRequest,
    end: Instant,
}

impl Eyes {
    fn open(within: Duration) -> Result<Eyes, String> {
        let end = Instant::now() + within;
        // SAFETY: COM is there for every thread once `win::init` has run.
        let uia: IUIAutomation2 =
            unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }.map_err(err("CUIAutomation8"))?;
        // SAFETY: settings of the object that was just made.
        let walker = unsafe {
            // Of one call into an app.
            let within = within.as_millis() as u32;
            uia.SetConnectionTimeout(within).map_err(err("timeout"))?;
            uia.SetTransactionTimeout(within).map_err(err("timeout"))?;
            uia.ControlViewWalker().map_err(err("walker"))?
        };
        let with_children = TreeScope(TreeScope_Element.0 | TreeScope_Children.0);
        let kind = [&property::KIND[..], &property::TAKES].concat();
        let named = [&kind[..], &property::NAMES].concat();
        let sometimes = [&property::DIALOG[..], &property::HEADING].concat();
        // SAFETY: it only makes a condition.
        let all = unsafe { uia.RawViewCondition() }.map_err(err("raw view"))?;
        Ok(Eyes {
            kind: request(&uia, TreeScope_Element, &kind)?,
            named: request(&uia, TreeScope_Element, &named)?,
            whole: request(&uia, with_children, &named)?,
            // SAFETY: it only makes a walker.
            raw: unsafe { uia.RawViewWalker() }.map_err(err("raw walker"))?,
            boxed: request_among(&uia, &all, TreeScope_Element, &named, &sometimes)?,
            in_box: request_among(&uia, &all, with_children, &named, &sometimes)?,
            uia,
            walker,
            end,
        })
    }

    /// What the question is about first, and all that it is in, as far as a password
    /// field. `None`: there is none, or it is in more than anybody looks through. An error:
    /// one of them does not answer, and nobody knows what is around it.
    fn around(&self, question: Question) -> Result<Option<Around<'_>>, NoAnswer> {
        // SAFETY: calls on the client of this thread.
        let first = unsafe {
            match question {
                Question::At(place) => self.uia.ElementFromPointBuildCache(place, &self.kind),
                Question::Focus => self.uia.GetFocusedElementBuildCache(&self.kind),
            }
        };
        let Some(first) = there(first)? else {
            return Ok(None);
        };
        let Some(mut all) = self.outwards(first)? else {
            return Ok(None);
        };
        let mut kinds: Vec<_> = all.iter().map(kind).collect();
        if let Question::At(POINT { x, y }) = question
            && let Some(shown) = page_of_chrome(&kinds)
        {
            let mut page = Asked {
                eyes: self,
                program: kinds[0].process_id,
            };
            let now = newest(&mut page, shown, [x, y], &all[0])?;
            if !page.is_same(&now, &all[0]) {
                let Some(new) = self.outwards(now)? else {
                    return Ok(None);
                };
                kinds = new.iter().map(kind).collect();
                all = new;
            }
        }
        Ok(Some(Around {
            kinds,
            all,
            boxes: OnceCell::new(),
            cut: Cell::new(false),
            eyes: self,
        }))
    }

    /// This one and all that it is in, as [around](Eyes::around) has it.
    fn outwards(&self, first: IUIAutomationElement) -> Result<Option<Vec<IUIAutomationElement>>, NoAnswer> {
        let mut all = vec![first];
        while !known(&all[all.len() - 1]).is_password {
            // SAFETY: an element from this thread's client.
            let outer = unsafe { self.walker.GetParentElementBuildCache(&all[all.len() - 1], &self.kind) };
            match there(outer)? {
                // The desktop is in nothing.
                None => break,
                Some(_) if Instant::now() >= self.end => return Err(NoAnswer),
                Some(_) if all.len() >= DEPTH => return Ok(None),
                Some(outer) => all.push(outer),
            }
        }
        Ok(Some(all))
    }

    /// This one and the boxes that it is in. `cut`: one of them did not answer in time.
    fn boxes(&self, of: &IUIAutomationElement, most: usize, cut: &Cell<bool>) -> Vec<IUIAutomationElement> {
        let told = |got| {
            there(got).unwrap_or_else(|_| {
                cut.set(true);
                None
            })
        };
        // SAFETY: an element from this thread's client.
        let itself = told(unsafe { of.BuildUpdatedCache(&self.boxed) });
        let end = self.soon();
        let mut boxes = Vec::from_iter(itself);
        while boxes.len() < most
            && let Some(of) = boxes.last()
        {
            // SAFETY: the same.
            let outer = told(unsafe { self.raw.GetParentElementBuildCache(of, &self.boxed) });
            if Instant::now() >= end {
                cut.set(true);
                break;
            }
            let Some(outer) = outer else { break };
            boxes.push(outer);
        }
        boxes
    }

    /// When nobody waits any longer for [more](MORE).
    fn soon(&self) -> Instant {
        self.end.min(Instant::now() + MORE)
    }

    /// With its names, and with what is in it until `left` is used up. `asks`: `whole` or `in_box`.
    fn whole(
        &self,
        of: &IUIAutomationElement,
        asks: &IUIAutomationCacheRequest,
        end: Instant,
        left: &mut usize,
    ) -> Option<UiaElement> {
        // SAFETY: an element from this thread's client.
        let of = unsafe { of.BuildUpdatedCache(asks) }.ok()?;
        let mut whole = known(&of);
        for part in parts(&of) {
            if *left == 0 {
                break;
            }
            if Instant::now() >= end {
                return None;
            }
            *left -= 1;
            let itself = known(&part);
            // Nothing is in a text with a name, and what is in a password field is
            // asked for by nobody.
            let is_text = itself.control_type == control::TEXT && !itself.name.is_empty();
            let is_all = itself.is_password || is_text;
            whole.children.push(match is_all {
                true => itself,
                false => self.whole(&part, asks, end, left)?,
            });
        }
        Some(whole)
    }
}

/// A page of Chrome.
struct Asked<'a> {
    eyes: &'a Eyes,
    program: u32,
}

impl Page for Asked<'_> {
    type Part = IUIAutomationElement;

    fn at(&mut self, [x, y]: [i32; 2]) -> Option<IUIAutomationElement> {
        // SAFETY: a call on the client of this thread.
        let found = unsafe {
            self.eyes
                .uia
                .ElementFromPointBuildCache(POINT { x, y }, &self.eyes.kind)
        };
        there(found).ok()?
    }

    fn area(&mut self, part: &IUIAutomationElement) -> Option<[i32; 4]> {
        Some(known(part).rect.map(|side| side as i32))
    }

    fn is_same(&mut self, one: &IUIAutomationElement, other: &IUIAutomationElement) -> bool {
        // SAFETY: two elements of this thread's client.
        unsafe { self.eyes.uia.CompareElements(one, other) }.is_ok_and(|same| same.as_bool())
    }

    fn is_pressed(&mut self, part: &IUIAutomationElement) -> bool {
        let all = self.eyes.outwards(part.clone()).ok().flatten().unwrap_or_default();
        is_pressed(&Vec::from_iter(all.iter().map(kind)))
    }

    fn has_looked(&mut self, now: bool) -> bool {
        let Ok(mut looked) = LOOKED.lock() else {
            return false;
        };
        if now {
            looked.insert(self.program);
        }
        looked.contains(&self.program)
    }
}

/// With what a click on it does.
fn kind(of: &IUIAutomationElement) -> UiaElement {
    let has = |id| flag(of, id) == Some(true);
    UiaElement {
        patterns: Patterns {
            invoke: has(property::HAS_INVOKE),
            toggle: has(property::HAS_TOGGLE),
            selection_item: has(property::HAS_SELECTION_ITEM),
            value: has(property::HAS_VALUE) && flag(of, property::VALUE_IS_READ_ONLY) == Some(false),
            ..Patterns::default()
        },
        takes_keys: has(property::TAKES_KEYS),
        ..known(of)
    }
}

struct Around<'a> {
    eyes: &'a Eyes,
    all: Vec<IUIAutomationElement>,
    kinds: Vec<UiaElement>,
    boxes: OnceCell<Vec<IUIAutomationElement>>,
    /// Somebody gave no answer to one of these questions.
    cut: Cell<bool>,
}

impl Around<'_> {
    fn heard<T>(&self, got: Option<T>) -> Option<T> {
        self.cut.set(self.cut.get() || got.is_none());
        got
    }
}

impl Outwards for Around<'_> {
    fn dense(&self) -> f64 {
        // SAFETY: it only asks the system for a number.
        f64::from(unsafe { GetDpiForSystem() }) / f64::from(USER_DEFAULT_SCREEN_DPI)
    }

    fn kinds(&self) -> &[UiaElement] {
        &self.kinds
    }

    fn named(&self, nth: usize) -> Option<UiaElement> {
        // SAFETY: an element from this thread's client.
        let named = unsafe { self.all.get(nth)?.BuildUpdatedCache(&self.eyes.named) };
        self.heard(named.ok().as_ref().map(known))
    }

    fn whole(&self, nth: usize) -> Option<UiaElement> {
        let mut left = PARTS;
        let whole = self
            .eyes
            .whole(self.all.get(nth)?, &self.eyes.whole, self.eyes.end, &mut left);
        self.heard(whole)
    }

    fn boxes(&self, most: usize) -> Vec<UiaElement> {
        let boxes = self
            .boxes
            .get_or_init(|| self.eyes.boxes(&self.all[0], most, &self.cut));
        boxes.iter().map(kind).collect()
    }

    fn in_box(&self, nth: usize) -> Option<UiaElement> {
        let mut left = PARTS;
        let whole = self.eyes.whole(
            self.boxes.get()?.get(nth)?,
            &self.eyes.in_box,
            self.eyes.soon(),
            &mut left,
        );
        self.heard(whole)
    }

    fn inside(&self) -> Option<UiaElement> {
        let (raw, cache) = (&self.eyes.raw, &self.eyes.kind);
        // SAFETY: an element from this thread's client.
        let inside = unsafe { raw.GetFirstChildElementBuildCache(&self.all[0], cache) };
        self.heard(there(inside).ok())?.as_ref().map(kind)
    }

    fn is_cut(&self) -> bool {
        self.cut.get()
    }

    fn is_new(&self) -> bool {
        let Some(pid) = self.kinds.first().map(|kind| kind.process_id) else {
            return false;
        };
        let Ok(mut asked) = ASKED.lock() else { return false };
        let since = asked.entry((pid, probe::start_time(pid))).or_insert_with(Instant::now);
        since.elapsed() < READY
    }

    fn has_just_got_them(&self, says: &str) -> bool {
        let Some(pid) = self.kinds.first().map(|kind| kind.process_id) else {
            return false;
        };
        let Ok(mut said) = SAID.lock() else { return false };
        let now = || (says.to_owned(), Instant::now());
        let last = said.entry((pid, probe::start_time(pid))).or_insert_with(now);
        if last.0 != says {
            *last = now();
        }
        last.1.elapsed() < READY
    }
}
