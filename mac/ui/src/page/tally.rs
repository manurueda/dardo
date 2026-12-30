//! A row of the plate with what was used: of whose plan, or today.

use super::{Kind, Row, Service, bare, control};

/// Counts at the end of a line, and for a plan a bar under it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tally {
    /// Whose plan it is: its sign is before the words, and those are as dark as any. The name of a day is pale.
    pub service: Option<Service>,
    /// The address of an account, the name of the service, or a day.
    pub of: String,
    /// It is an address: for the user alone, and not for the model that sees the screen.
    pub is_private: bool,
    pub counts: Vec<Count>,
    pub plan: Option<Plan>,
    /// The counts and the bar as one sentence, for who hears it. Empty: there are none.
    pub heard: String,
    /// What one hears of it only after a while.
    pub more: String,
}

/// "1.2M IN". What a price is needs no word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    pub number: String,
    pub of: &'static str,
}

/// How much of it is used, and when it begins anew.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub percent: u32,
    pub renews: &'static str,
    pub at: String,
}

/// Under the pointer it says the sentence as well.
pub fn tally(tally: Tally) -> Row {
    let tip = [&*tally.heard, &*tally.more];
    let tip: Vec<&str> = tip.into_iter().filter(|part| !part.is_empty()).collect();
    let tip = tip.join("\n");
    bare(control::unnamed(Kind::Tally(tally))).hinted(tip)
}
