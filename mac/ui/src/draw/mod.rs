//! The one renderer: a page on the screen. AppKit moves the keyboard, the mouse
//! and VoiceOver through it, and all of its looks are ours.

mod arrows;
mod aside;
mod beside;
mod button;
mod control;
mod dart;
mod drawn;
mod faces;
mod field;
mod glass;
mod ground;
mod icon;
mod keys;
mod letter;
mod lines;
mod list;
mod look;
mod make;
mod marks;
mod menu;
mod minds;
mod mirror;
mod photo;
mod phrase;
mod pictured;
mod plates;
mod private;
mod round;
mod row;
mod services;
mod sheet;
mod signs;
mod stepper;
mod symbols;
mod target;
mod tile;
mod ways;
mod well;
mod words;

use dardo_stage::shapes;

pub use arrows::{Arrow, arrow};
pub use aside::Aside;
pub use beside::{font as bar_font, picture as with_beside};
pub use field::editor;
pub use glass::{Glass, pane, plate_of};
pub use icon::{Dart, SIDE as ICON, Sign, icon};
pub use list::List;
pub use mirror::{is_from_right, seen, turn};
pub use plates::ROUND;
pub use private::private_in;
pub use round::SIDE as RING;
pub use sheet::{Floor, Sheet};
pub use target::{Act, Target};
