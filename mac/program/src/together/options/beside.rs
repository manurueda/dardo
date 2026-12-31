//! The list of the pages, and what stands under it.

use dardo_app::REPOSITORY;
use dardo_ui::testing::options::Is;
use dardo_ui::testing::{Shown, Todo, Window};
use dardo_update::Update;
use dardo_update::testing::release;
use futures_util::FutureExt;

use super::{Proof, Windows, at_home};

const PAGES: [(&str, Window); 8] = [
    ("General", Window::General),
    ("Voice", Window::Voice),
    ("Before it acts", Window::BeforeItActs),
    ("Privacy", Window::Privacy),
    ("What it knows", Window::Knows),
    ("History", Window::History),
    ("What you can say", Window::Say),
    ("What’s new", Window::News),
];

const OPENS: &str = "That page is there";

pub(super) const PROOFS: &[Proof] = &[
    (
        &[
            (Is::Page, PAGES[0].0, OPENS),
            (Is::Page, PAGES[1].0, OPENS),
            (Is::Page, PAGES[2].0, OPENS),
            (Is::Page, PAGES[3].0, OPENS),
            (Is::Page, PAGES[4].0, OPENS),
            (Is::Page, PAGES[5].0, OPENS),
            (Is::Page, PAGES[6].0, OPENS),
            (Is::Page, PAGES[7].0, OPENS),
        ],
        || each_page().boxed_local(),
    ),
    (
        &[
            (Is::Row, "1.2.3", "Its home on GitHub opens"),
            (Is::Row, "1.2.3, up to date", "The same"),
            (Is::Row, "{} is out, get it", "The page with the newer one opens"),
        ],
        || which_version().boxed_local(),
    ),
];

async fn each_page() {
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::General).await;
    for _ in 0..2 {
        for (name, page) in PAGES {
            windows.press(name).await;
            assert_eq!(windows.shown, Shown::Window(page));
            assert_eq!(windows.at().title(), name);
        }
    }
}

async fn which_version() {
    let mut windows = Windows::new(at_home(), []).await;
    windows.opens(Window::General).await;
    let newer = release("9.0.1");
    let looks = [
        (None, "1.2.3".to_owned(), REPOSITORY.to_owned()),
        (Some(Update::UpToDate), "1.2.3, up to date".into(), REPOSITORY.into()),
        (
            Some(Update::Out(newer.clone())),
            format!("{} is out, get it", newer.version),
            newer.page.to_string(),
        ),
    ];
    for (update, says, page) in looks {
        if let Some(update) = update {
            windows.updates.tell(update);
            windows.pass(0.1).await;
        }
        windows.press(&says).await;
        let last = windows.asked.last();
        assert!(matches!(last, Some(Todo::Browse(to)) if *to == page), "{says}");
    }
}
