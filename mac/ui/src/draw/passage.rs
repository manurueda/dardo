//! From some tiles to the one that they open, and back: their names go to the list, and the sheet
//! grows out of its tile. What is there in the end has its place from the beginning, for the
//! keyboard, a click and VoiceOver. One sees it once these parts have arrived, and nothing has to
//! be put back when something comes between: whatever hides it ends by itself.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSAccessibility, NSBitmapImageRep, NSView, NSViewLayerContentsRedrawPolicy};
use objc2_foundation::{
    NSArray, NSObjectNSDelayedPerforming, NSPoint, NSRect, NSRunLoopCommonModes, NSSize, ns_string,
};
use objc2_quartz_core::{CACurrentMediaTime, CAMediaTiming};

use super::drawn::{Draw, Drawn};
use super::faces::State;
use super::look::Theme;
use super::mirror::{is_from_right, seen, turn};
use super::moving::{PACE, layer_of, place_of, play, travel};
use super::plates::{ROUND, draw_plate};
use super::shapes::area;
use super::still;
use super::tile::{self, NAME, SIZE};
use crate::page::Tile;

/// All of it, in seconds.
const LASTS: f64 = 0.48;
/// From when to when something goes that has no place any more, and something comes that had none.
const GOES: [f64; 2] = [0.0, 0.13];
const COMES: [f64; 2] = [0.2, 0.44];
/// The next picture over the last one.
const FADES: [f64; 2] = [0.0, 0.3];
/// The words of the sheet rise by so much as they come.
const RISES: f64 = 8.0;
/// So wide is the picture of a plate that grows. What is between its corners gets longer.
const STRIP: f64 = 48.0;
/// So long at most nobody sees what is there, should nobody take the parts away.
const HIDDEN: f64 = 2.0 * LASTS;

/// Where the tiles are and their names in the list, and the one that opens or closes.
pub struct Ways<'a> {
    pub tiles: &'a [Tile],
    pub on_the_grid: Vec<NSRect>,
    pub in_the_list: Vec<NSRect>,
    pub sheet: NSRect,
    pub at: usize,
    pub opens: bool,
    /// On the first tile and on the sheet, when both have one.
    pub pictures: Option<[Retained<NSBitmapImageRep>; 2]>,
}

/// One thing that is seen on the way.
struct Part {
    view: Retained<NSView>,
    /// Where it comes from and where it goes, in the view that it is in.
    places: [NSRect; 2],
    /// How much of it one sees then, and from when to when that changes.
    shows: [f64; 2],
    when: [f64; 2],
}

pub struct Passage {
    over: Retained<Over>,
    /// Which one opens or closes.
    at: usize,
}

#[derive(Default)]
struct Ivars {
    parts: RefCell<Vec<Part>>,
    /// What is there in their place when they have arrived.
    waits: RefCell<Vec<Retained<NSView>>>,
}

define_class!(
    /// It lies over everything, and nobody can touch it.
    // SAFETY: nothing else of what NSView does is changed.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct Over;

    impl Over {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(hitTest:))]
        fn hit(&self, _: NSPoint) -> *const NSView {
            std::ptr::null()
        }

        /// Everything changes places at once, when the parts have had their time.
        #[unsafe(method(arrive))]
        fn arrive(&self) {
            // Another passage waits for the same views, and has taken its place.
            if !self.is_there() {
                return;
            }
            let rest = self.rest();
            if rest > 0.0 {
                return self.arrive_after(rest);
            }
            self.end();
        }
    }
);

impl Over {
    fn new(mtm: MainThreadMarker) -> Retained<Over> {
        let view = Over::alloc(mtm).set_ivars(Ivars::default());
        // SAFETY: `init` of an NSView.
        let view: Retained<Over> = unsafe { msg_send![super(view), init] };
        view.setWantsLayer(true);
        view.setClipsToBounds(true);
        // What it shows is there already.
        view.setAccessibilityElement(false);
        view.setAccessibilityHidden(true);
        view
    }

    fn is_there(&self) -> bool {
        // SAFETY: nobody takes it away meanwhile.
        unsafe { self.superview() }.is_some()
    }
    fn end(&self) {
        self.removeFromSuperview();
        let Ivars { parts, waits } = self.ivars();
        parts.take();
        let layers = waits.take().into_iter().filter_map(|view| view.layer());
        layers.for_each(|layer| layer.removeAnimationForKey(ns_string!("opacity")));
    }

    /// Until the parts have arrived. They begin when the Mac has drawn them, which can take a while.
    fn rest(&self) -> f64 {
        // SAFETY: it is only read.
        let plays = self
            .layer()
            .and_then(|layer| unsafe { layer.animationForKey(ns_string!("opacity")) });
        match plays.map(|plays| plays.beginTime()) {
            Some(began) if began > 0.0 => began + LASTS - CACurrentMediaTime(),
            Some(_) => LASTS,
            None => 0.0,
        }
    }

    fn arrive_after(&self, seconds: f64) {
        // SAFETY: it takes nothing. The common modes: also while a menu is open.
        unsafe {
            let modes = NSArray::from_slice(&[NSRunLoopCommonModes]);
            self.performSelector_withObject_afterDelay_inModes(sel!(arrive), None, seconds, &modes);
        }
    }
}

impl Part {
    fn new(draw: Draw, places: [NSRect; 2], mtm: MainThreadMarker) -> Part {
        let view = Drawn::new(places[1].size, 0.0, mtm);
        view.show(draw);
        Part::of(view.into_super(), places)
    }

    /// It grows and shrinks. What a view draws does not: AppKit has that on a layer of its own.
    fn picture(picture: Option<&NSBitmapImageRep>, places: [NSRect; 2], mtm: MainThreadMarker) -> Part {
        let view = Over::new(mtm);
        view.setLayerContentsRedrawPolicy(NSViewLayerContentsRedrawPolicy::Never);
        if let (Some(layer), Some(picture)) = (view.layer(), picture) {
            layer.setContentsScale(picture.pixelsWide() as f64 / picture.size().width);
            if let Some(image) = picture.CGImage() {
                // SAFETY: an image can be the contents of a layer.
                unsafe { layer.setContents(Some((*image).as_ref())) };
            }
        }
        Part::of(view.into_super(), places)
    }

    fn of(view: Retained<NSView>, places: [NSRect; 2]) -> Part {
        view.setWantsLayer(true);
        view.setAccessibilityElement(false);
        Part {
            view,
            places,
            shows: [1.0; 2],
            when: [0.0, LASTS],
        }
    }

    /// There at last, or only at first.
    fn seen(self, at_last: bool) -> Part {
        match at_last {
            true => self.fades([0.0, 1.0], COMES),
            false => self.fades([1.0, 0.0], GOES),
        }
    }

    fn fades(self, shows: [f64; 2], when: [f64; 2]) -> Part {
        Part { shows, when, ..self }
    }

    /// `before`: the same part of a passage that has not arrived yet, which goes back from where it is.
    fn go(&self, before: Option<&Part>) {
        let was = before.and_then(|part| part.view.layer()).and_then(|layer| {
            // SAFETY: it is only read.
            let now = unsafe { layer.presentationLayer() }?;
            Some((place_of(&now), f64::from(now.opacity())))
        });
        self.view.setFrame(self.places[0]);
        let from = self.view.layer().map(|layer| place_of(&layer));
        self.view.setFrame(self.places[1]);
        self.view.setAlphaValue(self.shows[1]);
        let (Some(layer), Some(from)) = (self.view.layer(), from) else {
            return;
        };
        let (from, showed) = was.unwrap_or((from, self.shows[0]));
        travel(&layer, from, LASTS);
        let [begins, ends] = self.when;
        let steps = [
            (0.0, showed),
            (begins, showed),
            (ends, self.shows[1]),
            (LASTS, self.shows[1]),
        ];
        play(&layer, "opacity", &steps, None);
    }
}

impl Passage {
    /// `waits`: what is there in the place of these parts when they have arrived. `before`: one
    /// that may be on its way still.
    pub fn new(
        ways: Ways,
        on: &NSView,
        waits: Vec<Retained<NSView>>,
        before: Option<Passage>,
        mtm: MainThreadMarker,
    ) -> Passage {
        let wide = on.bounds().size.width;
        let over = Over::new(mtm);
        over.setFrame(on.bounds());
        on.addSubview(&over);
        let at = ways.at;
        let (mut parts, on_the_picture) = parts(ways, &over, mtm);
        for part in &mut parts {
            part.places = part.places.map(|place| seen(on, wide, place));
            over.addSubview(&part.view);
        }
        turn(&over, is_from_right(on));
        parts.extend(on_the_picture);
        let same = before.as_ref().filter(|before| before.at == at);
        let same = same.map(|before| before.over.ivars().parts.borrow());
        for (place, part) in parts.iter().enumerate() {
            part.go(same.as_ref().and_then(|parts| parts.get(place)));
        }
        if let Some(before) = &before {
            before.over.removeFromSuperview();
        }
        over.setAlphaValue(0.0);
        if let Some(layer) = over.layer() {
            play(&layer, "opacity", &[(0.0, 1.0), (HIDDEN, 1.0)], None);
        }
        for view in &waits {
            if let Some(layer) = layer_of(view) {
                play(&layer, "opacity", &[(0.0, 0.0), (HIDDEN, 0.0)], None);
            }
        }
        over.ivars().waits.replace(waits);
        over.ivars().parts.replace(parts);
        over.arrive_after(LASTS);
        Passage { over, at }
    }
    /// At once, wherever its parts are: one wants to see something else already.
    pub fn end(self) {
        self.over.end();
    }
}

/// In the order in which they lie on each other, and what is on the picture.
fn parts(ways: Ways, over: &Over, mtm: MainThreadMarker) -> (Vec<Part>, Vec<Part>) {
    let Ways {
        tiles,
        on_the_grid,
        in_the_list,
        sheet,
        at,
        opens,
        pictures,
    } = ways;
    let way = |[tiles, sheet]: [NSRect; 2]| if opens { [tiles, sheet] } else { [sheet, tiles] };
    let under = |place: usize| {
        let (tile, there) = (tiles[place].clone(), on_the_grid[place]);
        let draw = move |whole: NSRect| {
            let theme = Theme::now();
            if place != at {
                draw_plate(whole, ROUND, theme.is_strong);
            }
            tile::draw_under(&tile, whole, theme);
        };
        Part::new(Box::new(draw), [there; 2], mtm).seen(!opens)
    };
    let others = (0..tiles.len()).filter(|place| *place != at);
    let mut parts: Vec<Part> = others.map(under).collect();
    // The plate of the one that opens becomes the sheet, below its words.
    let plate = plate_as_high_as(sheet.size.height, over);
    let plate = Part::picture(plate.as_deref(), way([on_the_grid[at], sheet]), mtm);
    keep_corners(&plate.view, NSSize::new(STRIP, sheet.size.height));
    parts.push(plate);
    parts.push(under(at));
    let mark = |whole: NSRect| tile::draw_mark(whole, Theme::now());
    parts.push(Part::new(Box::new(mark), [in_the_list[at]; 2], mtm).seen(opens));
    let names = tiles.iter().zip(on_the_grid.iter().zip(&in_the_list)).enumerate();
    let names = names.map(|(place, (tile, (there, listed)))| {
        let (tile, is_on) = (tile.clone(), opens && place == at);
        let draw = move |whole: NSRect| {
            let state = State {
                is_on,
                is_near: false,
                is_down: false,
                is_enabled: true,
                theme: Theme::now(),
            };
            tile::draw_name(&tile, whole, state);
        };
        let named = |from: NSPoint| area(from.x, from.y, SIZE.width, NAME.height);
        let there = NSPoint::new(there.min().x, there.min().y + tile::LINE - NAME.height / 2.0);
        Part::new(Box::new(draw), way([named(there), named(listed.origin)]), mtm)
    });
    parts.extend(names);
    let mut on_it = vec![];
    if let Some([small, large]) = pictures {
        let on_the_sheet = area(
            sheet.min().x + still::EDGE,
            sheet.min().y + still::EDGE,
            still::OPEN.width,
            still::OPEN.height,
        );
        let on_the_tile = NSRect::new(on_the_sheet.origin, still::TILE);
        let frame = Over::new(mtm);
        still::frame(&frame, Theme::of(over));
        let places = way([still::TILE, still::OPEN].map(still::whole));
        let [small, large] = [small, large].map(|picture| Part::picture(Some(&picture), places, mtm));
        let [below, above] = if opens { [&small, &large] } else { [&large, &small] };
        frame.addSubview(&below.view);
        frame.addSubview(&above.view);
        let [small, large] = match opens {
            true => [small, large.fades([0.0, 1.0], FADES)],
            false => [small.fades([0.0, 1.0], FADES), large],
        };
        parts.push(Part::of(frame.into_super(), way([on_the_tile, on_the_sheet])));
        on_it = vec![small, large];
    }
    (parts, on_it)
}

/// A strip of a plate, with both its sides. `on`: whose look it has.
fn plate_as_high_as(height: f64, on: &NSView) -> Option<Retained<NSBitmapImageRep>> {
    let view = Drawn::new(NSSize::new(STRIP, height), 0.0, on.mtm());
    view.show(Box::new(|whole| draw_plate(whole, ROUND, Theme::now().is_strong)));
    view.setFrame(area(0.0, 0.0, STRIP, height));
    on.addSubview(&view);
    let picture = view.bitmapImageRepForCachingDisplayInRect(view.bounds());
    if let Some(picture) = &picture {
        view.cacheDisplayInRect_toBitmapImageRep(view.bounds(), picture);
    }
    view.removeFromSuperview();
    picture
}

/// The corners of such a picture stay as round as they are, however large it gets.
fn keep_corners(view: &NSView, size: NSSize) {
    let Some(layer) = view.layer() else { return };
    let [across, down] = [size.width, size.height].map(|length| (ROUND + 2.0) / length);
    layer.setContentsCenter(area(across, down, 1.0 - 2.0 * across, 1.0 - 2.0 * down));
}

/// The words of the sheet come when it is nearly there.
pub fn rise(view: &NSView) {
    let Some(layer) = layer_of(view) else { return };
    let [begins, ends] = COMES;
    play(
        &layer,
        "opacity",
        &[(0.0, 0.0), (begins, 0.0), (ends, 1.0), (LASTS, 1.0)],
        None,
    );
    let steps = [(0.0, RISES), (begins, RISES), (LASTS, 0.0)];
    play(&layer, "transform.translation.y", &steps, Some(PACE));
}
