//! Whose account pays for what the model thinks, and how much of its plan is used. Some have more than one, and see
//! here which one it is from now on.

use dardo_app::View;

use super::limits::used_now;
use crate::own::Own;
use crate::page::{Row, Service, Tally, tally};

/// `None`: nobody is signed in, or nobody knows who it is, nor how much was used.
pub fn paid_by(view: &View, own: &Own) -> Option<Row> {
    let used = used_now(view, own);
    let service = Some(Service::Claude);
    Some(tally(match &view.account {
        Some(account) => Tally {
            service,
            of: account.address().into(),
            is_private: true,
            ..used.unwrap_or_default()
        },
        None => Tally {
            service,
            of: Service::Claude.name().into(),
            ..used?
        },
    }))
}
