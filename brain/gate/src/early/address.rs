//! Whether a page may be asked for while the user still talks. To ask a site for
//! a page is a question to it, and some sites do something when they hear it:
//! they sign out, unsubscribe, buy. Nobody knows of any page yet that it only
//! shows itself.

/// `link`: `https://…`, as `open` takes it.
pub fn only_shows(_link: &str) -> bool {
    false
}
