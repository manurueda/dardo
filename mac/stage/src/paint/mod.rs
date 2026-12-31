//! What is on the screen, as layers. Here nothing is decided: the layers copy
//! what the scene, the motion and the layout say.

mod again;
mod answers;
mod asking;
mod band;
mod bar;
mod beam;
mod bitmap;
mod burning;
mod button;
mod cancel;
mod canvas;
mod cap;
mod capped;
mod capsule;
mod companion;
mod consenting;
mod copied;
mod desk;
mod drawings;
mod drawn;
mod entry;
mod far;
mod figure;
mod fuse;
mod glass;
mod hanging;
#[cfg(any(test, feature = "testing"))]
mod icon;
mod kept;
mod keyed;
mod lines;
#[cfg(any(test, feature = "testing"))]
mod logo;
mod looping;
mod mirror;
mod offering;
mod outline;
mod page;
mod parts;
mod pay_card;
mod pictogram;
#[cfg(any(test, feature = "testing"))]
mod picture;
mod pixels;
mod place;
#[cfg(any(test, feature = "testing"))]
mod played;
mod rendered;
mod ribbon;
mod rings;
mod room;
mod round;
mod row;
mod runner;
mod speech;
mod spot;
mod strip;
mod swap;
mod telling;
mod text;
mod title;
mod typeset;
mod underlined;
mod words;

pub(crate) use again::{Again, fits};
pub use asking::shows_all;
pub(crate) use bar::Bar;
#[cfg(any(test, feature = "testing"))]
pub(crate) use bitmap::bitmap;
pub(crate) use canvas::{Canvas, at_once, colour, cover, cut, dye, locate, warm};
pub(crate) use cap::SIDE as CAP;
pub(crate) use capped::Capped;
pub(crate) use companion::Companion;
pub(crate) use consenting::Consenting;
pub(crate) use copied::copied;
pub(crate) use drawings::Drawings;
pub(crate) use entry::{Entry, SIGN, WORDS, is_from_right};
pub(crate) use glass::{Around, Glass, Pane};
#[cfg(any(test, feature = "testing"))]
pub(crate) use icon::{ICON, icon};
pub(crate) use keyed::keyed;
#[cfg(any(test, feature = "testing"))]
pub(crate) use logo::logo;
pub use mirror::{mirrored, upright};
pub(crate) use outline::Outline;
#[cfg(test)]
pub(crate) use outline::holds;
pub(crate) use page::{Inks, begins, page};
pub(crate) use parts::sign;
pub use pay_card::shows_message;
pub(crate) use pictogram::Pictogram;
#[cfg(test)]
pub(crate) use picture::{coloured, covered, painted};
#[cfg(any(test, feature = "testing"))]
pub(crate) use picture::{picture, png, scale_shadows};
#[cfg(any(test, feature = "testing"))]
pub(crate) use place::grown;
pub(crate) use place::{laid, point, rect};
#[cfg(any(test, feature = "testing"))]
pub(crate) use played::Played;
pub(crate) use rendered::Sheet;
pub(crate) use rings::Rings;
pub(crate) use row::row;
pub(crate) use runner::Runner;
pub(crate) use spot::Button;
pub(crate) use strip::{STRIP, Strip};
#[cfg(feature = "testing")]
pub(crate) use text::LAID;
pub use text::{Setting, Text, letters_as_they_are, spoken};
pub(crate) use title::title;
pub(crate) use typeset::Typeset;
pub(crate) use underlined::underlines;
pub(crate) use words::{Style, Words};
