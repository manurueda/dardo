//! Where the icon of Dardo in the menu bar is, for what hangs from it.

use dardo_app::Wish;

use super::App;
use crate::place::below;

impl App {
    /// The app wants to know it now, or no longer. Meanwhile it can go anywhere, and nobody tells.
    pub(super) fn follow_icon(&self) {
        let is_sought = self.view.borrow().seeks_icon;
        if is_sought == self.looks_for_icon.borrow().is_some() {
            return;
        }
        if !is_sought {
            self.icon_is_at.take();
        }
        let looks = is_sought.then(|| self.each(1.0, App::tell_icon));
        if let Some(over) = self.looks_for_icon.replace(looks) {
            over.invalidate();
        }
    }

    /// Once, and again when it is somewhere else.
    pub(super) fn tell_icon(&self) {
        let displays = self.host.displays();
        let icon = self.icon.as_ref().and_then(|icon| icon.place(&displays));
        let place = icon.and_then(|(icon, _)| below(icon, &displays));
        if self.icon_is_at.replace(Some(place)) != Some(place) {
            self.wish(Wish::Icon(place));
        }
    }

    /// The box opens where that hangs.
    pub(super) fn takes_its_place(&self) {
        if self.view.borrow().seeks_icon {
            self.wish(Wish::BoxOpens);
        }
    }
}
