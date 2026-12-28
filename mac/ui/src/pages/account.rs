//! Whose account pays for what the model thinks. Some have more than one, and see here which one
//! it is from now on.

use dardo_app::View;

use crate::page::{Row, Service, line};

/// `None`: nobody is signed in, or nobody knows who it is.
pub fn paid_by(view: &View) -> Option<Row> {
    let address = view.account.as_ref()?.address();
    Some(line(address).cut().served_by(Service::Claude).private())
}
