//! The page of the field that has the keys, for a rule that has to know who reads what is sent there.

use dardo_protocol::brain::{AxElement, AxPage};

use crate::element::{Element, address};

/// What its app says of it. The address can hold a key: nobody shows it, writes it into a prompt or logs it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    /// Of the outermost page.
    pub address: String,
    /// The field is in a frame of that page, and a frame can show any other.
    pub is_framed: bool,
    pub field: Element,
    /// All that stands in the field, as it stands there. `None`: nobody can tell.
    pub written: Option<String>,
    /// What else there is in each group around the field, the nearest first and the page itself last. `None`: it holds
    /// more than anybody read.
    pub around: Vec<Option<Vec<Element>>>,
}

impl Page {
    /// `None`: it has no address, or it is one that nobody can read as it is.
    pub fn read(told: AxPage) -> Option<Page> {
        let address = address(Some(told.address));
        let read = |group: Vec<AxElement>| group.into_iter().filter_map(Element::read).collect();
        (!address.is_empty()).then(|| Page {
            address,
            is_framed: told.framed == Some(true),
            field: Element::read(told.field).unwrap_or_default(),
            written: told.written,
            around: told.around.into_iter().map(|group| group.map(read)).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(label: &str) -> AxElement {
        AxElement {
            role: "AXButton".into(),
            label: Some(label.into()),
            ..AxElement::default()
        }
    }

    #[test]
    fn a_page_is_read_as_its_app_tells_it_or_not_at_all() {
        let told = |address: &str| AxPage {
            address: address.into(),
            field: named("Ask any\u{200b}thing"),
            written: Some("two \n lines".into()),
            around: vec![Some(vec![]), Some(vec![named("Send"), AxElement::default()]), None],
            ..AxPage::default()
        };
        let page = Page::read(told("https://chat.example/new")).unwrap();
        assert_eq!((&*page.address, page.is_framed), ("https://chat.example/new", false));
        assert_eq!(
            (page.field.name(), page.written.as_deref()),
            ("Ask anything", Some("two \n lines"))
        );
        let names = |group: &Vec<Element>| group.iter().map(|on| on.name().to_owned()).collect::<Vec<_>>();
        let around: Vec<_> = page.around.iter().map(|group| group.as_ref().map(names)).collect();
        assert_eq!(around, [Some(vec![]), Some(vec!["Send".to_owned()]), None]);
        for address in ["", "https://chat.example/a b", "https://chat.example/\u{200b}"] {
            assert_eq!(Page::read(told(address)), None, "{address}");
        }
    }
}
