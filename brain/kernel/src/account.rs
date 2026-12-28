//! Who is signed in to a program that thinks. That is for the eyes of the user: no log, record, report or model gets it.

use std::fmt;

/// An account with the plan that pays.
#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    address: String,
    /// The same address can have a plan of its own and one of a company.
    company: String,
}

impl Account {
    /// `None`: that is no e-mail address, and nobody would know whose it is.
    pub fn new(address: &str, company: &str) -> Option<Account> {
        let address = address.trim();
        address.contains('@').then(|| Account {
            address: address.to_owned(),
            company: company.to_owned(),
        })
    }

    /// Only for a window of the user's.
    pub fn address(&self) -> &str {
        &self.address
    }
}

/// Whatever prints the value that holds it says no more than that there is one.
impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Account")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_that_is_printed_has_the_address() {
        let ana = Account::new(" ana@example.com\n", "Example").unwrap();
        assert_eq!(ana.address(), "ana@example.com");
        assert_eq!(format!("{ana:?} {:#?}", Some(&ana)), "Account Some(\n    Account,\n)");
    }

    #[test]
    fn the_same_address_can_have_two_plans() {
        let ana = |company| Account::new("ana@example.com", company);
        assert_eq!(ana("Example"), ana("Example"));
        assert_ne!(ana("Example"), ana("Another"));
        assert_ne!(ana("Example"), Account::new("nora@example.com", "Example"));
    }

    #[test]
    fn what_is_no_address_is_no_account() {
        for text in ["", " ", "ana", "null"] {
            assert_eq!(Account::new(text, "Example"), None, "{text:?}");
        }
    }
}
