//! The signs of the other services that can think for Dardo, each in one colour. That of Grok is
//! `docs/readme/pictures/ais/grok.svg`, and the others are as Simple Icons keeps them (CC0). When an owner wants
//! theirs gone, its line goes, and its key has a letter.

/// A line for each: the `id` of its provider, its colour, or `ink` for that of the letters around it, and its lines
/// in a square of 24, as `draw/signs.rs` takes them.
const LOGOS: &str = include_str!("../../pictures/ais.txt");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Logo {
    /// `None`: that of the letters around it.
    pub colour: Option<u32>,
    pub lines: &'static str,
}

impl Logo {
    pub fn of(provider: &str) -> Option<Logo> {
        let (_, logo) = all().find(|(id, _)| *id == provider)?;
        Some(logo)
    }
}

/// Each with whose it is.
pub fn all() -> impl Iterator<Item = (&'static str, Logo)> {
    LOGOS.lines().filter_map(|line| {
        let mut parts = line.splitn(3, ' ');
        let (id, colour, lines) = (parts.next()?, parts.next()?, parts.next()?);
        let colour = u32::from_str_radix(colour, 16).ok();
        Some((id, Logo { colour, lines }))
    })
}

#[cfg(test)]
mod tests {
    use dardo_providers::find;

    use super::*;

    #[test]
    fn each_is_of_somebody_who_can_think() {
        let ids: Vec<&str> = all().map(|(id, _)| id).collect();
        assert_eq!(ids.len(), LOGOS.lines().count());
        for (place, id) in ids.iter().enumerate() {
            assert!(find(id).is_some_and(|provider| provider.can_talk()), "{id}");
            assert!(!ids[..place].contains(id), "{id} is there twice");
        }
    }
}
