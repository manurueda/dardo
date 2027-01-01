//! A made-up accessibility bus.

use std::collections::HashMap;
use std::thread::sleep;
use std::time::{Duration, Instant};

use dardo_console::privacy::{ProcessProbe, TargetBinding};

use super::roles::{ROLE_PAGE_TAB, ROLE_PASSWORD_TEXT, has_state, state};
use super::{NodeInfo, ObjRef, Source};

/// A scripted AT-SPI bus: two applications, one of them the target.
#[derive(Default)]
pub struct FakeBus {
    pub pids: HashMap<String, u32>,
    pub nodes: HashMap<ObjRef, (NodeInfo, Vec<ObjRef>, Option<String>)>,
    /// What an element says it is in, when that one does not tell of it.
    pub parents: HashMap<ObjRef, ObjRef>,
    /// The last one that got the keys.
    pub keys: Option<ObjRef>,
    /// They say that a click does something.
    pub pressable: Vec<ObjRef>,
    /// So long it takes to say what an element is.
    pub takes: Duration,
    /// Once it is asked whether a click does something, it says nothing more.
    pub tires: bool,
    pub is_tired: bool,
    /// Who draws every window, and the applications that were told of a reader.
    pub toolkit: &'static str,
    pub is_new: bool,
    pub lacks_it_since_now: bool,
    pub woken: Vec<ObjRef>,
    pub is_waking: bool,
    pub sleeps_on: bool,
    /// As Chrome does, it says what it found the last time where that is, and looks anew only then.
    pub found_last: Option<ObjRef>,
    pub looks_at: Option<(ObjRef, Instant)>,
    pub has_looked: bool,
    pub text_reads: Vec<ObjRef>,
    pub info_reads: Vec<ObjRef>,
    pub acted: Vec<(String, ObjRef)>,
}

pub fn obj(bus: &str, path: &str) -> ObjRef {
    ObjRef {
        bus: bus.into(),
        path: path.into(),
    }
}

pub fn showing() -> Vec<u32> {
    vec![
        (1 << state::ENABLED) | (1 << state::SENSITIVE) | (1 << state::SHOWING),
        0,
    ]
}

/// So long [one that says what it found the last time](FakeBus::found_last) takes to look.
const LOOKS: Duration = Duration::from_millis(5);

/// The target of the fixture.
pub const APP: TargetBinding = TargetBinding { pid: 10, start_time: 7 };

/// The processes of the fixture.
pub fn alive() -> Alive {
    Alive(HashMap::from([(10, 7), (20, 9)]))
}

impl FakeBus {
    /// One more element of the target.
    pub fn put(&mut self, path: &str, role: u32, name: &str, place: [i32; 4], inside: &[&str]) {
        let inside = inside.iter().map(|path| obj(":1.5", path)).collect();
        self.add(obj(":1.5", path), "", role, name, place, inside, None);
    }

    /// Puts it into the window of the target, on top of what is there.
    pub fn show(&mut self, path: &str) {
        let inside = &mut self.nodes.get_mut(&obj(":1.5", "/w")).unwrap().1;
        inside.insert(0, obj(":1.5", path));
    }

    pub fn change(&mut self, path: &str, change: impl FnOnce(&mut NodeInfo)) {
        change(&mut self.nodes.get_mut(&obj(":1.5", path)).unwrap().0);
    }

    pub fn set(&mut self, path: &str, state: u32) {
        self.change(path, |info| info.states[0] |= 1 << state);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &mut self,
        o: ObjRef,
        role_name: &str,
        role: u32,
        name: &str,
        ext: [i32; 4],
        kids: Vec<ObjRef>,
        text: Option<&str>,
    ) {
        let mut interfaces = vec![
            "org.a11y.atspi.Accessible".to_string(),
            "org.a11y.atspi.Component".to_string(),
        ];
        if text.is_some() {
            interfaces.push("org.a11y.atspi.Text".into());
            interfaces.push("org.a11y.atspi.EditableText".into());
        }
        let info = NodeInfo {
            role,
            role_name: role_name.into(),
            name: name.into(),
            description: String::new(),
            states: if role_name == "application" {
                vec![0, 0]
            } else {
                showing()
            },
            interfaces,
            extents: Some(ext),
            in_window: None,
        };
        self.nodes.insert(o, (info, kids, text.map(str::to_string)));
    }

    /// Target app `:1.5` (pid 10): window > [Name entry, password, Go button, hidden panel > secret button,
    /// a plug embedded from the other app, a plug on the target's second connection `:1.7`].
    /// Other app `:1.9` (pid 20): one button.
    pub fn fixture() -> FakeBus {
        let mut b = FakeBus::default();
        b.pids.insert(":1.5".into(), 10);
        b.pids.insert(":1.7".into(), 10);
        b.pids.insert(":1.9".into(), 20);
        let root = "/org/a11y/atspi/accessible/root";
        b.add(
            obj(":1.5", root),
            "application",
            75,
            "gtk_fixture",
            [0, 0, 0, 0],
            vec![obj(":1.5", "/w")],
            None,
        );
        b.add(
            obj(":1.5", "/w"),
            "frame",
            23,
            "Dardo Fixture",
            [100, 100, 400, 300],
            vec![
                obj(":1.5", "/name"),
                obj(":1.5", "/pw"),
                obj(":1.5", "/go"),
                obj(":1.5", "/hidden"),
                obj(":1.9", "/b"),
                obj(":1.7", "/plug"),
            ],
            None,
        );
        b.add(
            obj(":1.7", "/plug"),
            "push button",
            43,
            "Plug",
            [110, 210, 80, 30],
            vec![],
            None,
        );
        b.add(
            obj(":1.5", "/name"),
            "text",
            61,
            "Name",
            [110, 110, 200, 24],
            vec![],
            Some("Ada"),
        );
        b.add(
            obj(":1.5", "/pw"),
            "password text",
            ROLE_PASSWORD_TEXT,
            "Password",
            [110, 140, 200, 24],
            vec![obj(":1.5", "/pw/inner")],
            Some("hunter2"),
        );
        b.add(
            obj(":1.5", "/pw/inner"),
            "label",
            29,
            "inner",
            [110, 140, 10, 10],
            vec![],
            None,
        );
        b.add(
            obj(":1.5", "/go"),
            "push button",
            43,
            "Go",
            [110, 170, 80, 30],
            vec![],
            None,
        );
        b.add(
            obj(":1.5", "/hidden"),
            "panel",
            39,
            "Hidden",
            [0, 0, 10, 10],
            vec![obj(":1.5", "/secret")],
            None,
        );
        b.nodes.get_mut(&obj(":1.5", "/hidden")).unwrap().0.states = vec![1 << state::ENABLED, 0];
        b.add(
            obj(":1.5", "/secret"),
            "push button",
            43,
            "Secret",
            [0, 0, 10, 10],
            vec![],
            None,
        );
        b.add(
            obj(":1.9", root),
            "application",
            75,
            "other",
            [0, 0, 0, 0],
            vec![obj(":1.9", "/b")],
            None,
        );
        b.add(
            obj(":1.9", "/b"),
            "push button",
            43,
            "Other app",
            [0, 0, 50, 20],
            vec![],
            None,
        );
        b
    }
}

impl FakeBus {
    /// As Chrome says it, whichever of its elements is asked.
    fn at_last(&mut self, o: &ObjRef, place: [i32; 2]) -> Option<ObjRef> {
        let has_looked = |(_, since): &mut (ObjRef, Instant)| since.elapsed() >= LOOKS;
        if let Some((found, _)) = self.looks_at.take_if(has_looked) {
            self.found_last = Some(found);
        }
        let is_there = |bus: &FakeBus, one: &ObjRef| {
            let area = bus.nodes.get(one).and_then(|(info, ..)| info.extents);
            area.is_some_and(|[left, top, w, h]| {
                (left..left + w).contains(&place[0]) && (top..top + h).contains(&place[1])
            })
        };
        let mut here = o.clone();
        while let Ok(Some(outer)) = self.parent(&here) {
            here = outer;
        }
        while let Some(inner) = self.nodes[&here].1.iter().find(|one| is_there(self, one)) {
            here = inner.clone();
        }
        self.looks_at = Some((here.clone(), Instant::now()));
        self.found_last
            .clone()
            .filter(|last| is_there(self, last))
            .or(Some(here))
    }
}

impl Source for FakeBus {
    fn apps(&mut self) -> Result<Vec<ObjRef>, String> {
        let root = "/org/a11y/atspi/accessible/root";
        let mut apps: Vec<ObjRef> = self
            .pids
            .keys()
            .map(|b| obj(b, root))
            .filter(|o| self.nodes.contains_key(o))
            .collect();
        apps.sort_by(|a, b| a.bus.cmp(&b.bus));
        Ok(apps)
    }
    fn pid(&mut self, bus: &str) -> Option<u32> {
        self.pids.get(bus).copied()
    }
    fn info(&mut self, o: &ObjRef) -> Result<NodeInfo, String> {
        self.info_reads.push(o.clone());
        sleep(self.takes);
        if self.is_tired {
            return Err("busy".into());
        }
        self.nodes.get(o).map(|n| n.0.clone()).ok_or("gone".into())
    }
    fn children(&mut self, o: &ObjRef) -> Result<Vec<ObjRef>, String> {
        self.nodes.get(o).map(|n| n.1.clone()).ok_or("gone".into())
    }
    fn parent(&mut self, o: &ObjRef) -> Result<Option<ObjRef>, String> {
        let around = self.nodes.iter().find(|(_, node)| node.1.contains(o));
        Ok(self.parents.get(o).or(around.map(|(around, _)| around)).cloned())
    }
    /// As GTK 3 does: the first one that is there, and of a tab its page. And as Chrome: a page that has no place yet.
    fn at(&mut self, o: &ObjRef, [x, y]: [i32; 2], in_window: bool) -> Option<ObjRef> {
        if self.found_last.is_some() {
            return self.at_last(o, [x, y]);
        }
        let (info, inside, _) = self.nodes.get(o)?;
        let is_there = |child: &&ObjRef| {
            let told = self.nodes.get(*child).map(|(info, ..)| match in_window {
                true => info.in_window,
                false => info.extents,
            });
            let area = told.flatten();
            area == Some([0; 4])
                || area.is_some_and(|[left, top, w, h]| (left..left + w).contains(&x) && (top..top + h).contains(&y))
        };
        match info.role {
            ROLE_PAGE_TAB => inside.first().cloned(),
            _ => inside.iter().find(is_there).cloned(),
        }
    }
    fn last_focused(&mut self) -> Option<ObjRef> {
        self.keys.clone()
    }

    fn with_the_keys(&mut self, window: &ObjRef) -> Option<ObjRef> {
        let inside = self.nodes.get(window)?.1.clone();
        inside.into_iter().find_map(|one| {
            let has_them = has_state(&self.nodes.get(&one)?.0.states, state::FOCUSED);
            if has_them { Some(one) } else { self.with_the_keys(&one) }
        })
    }
    fn until(&mut self, _: Instant) {}

    fn is_cut(&self) -> bool {
        self.is_tired
    }

    fn toolkit(&mut self, _: &ObjRef) -> String {
        self.toolkit.into()
    }

    fn is_new(&mut self, _: &ObjRef) -> bool {
        self.is_new
    }

    fn lacks_it_since_now(&mut self, _: &ObjRef) -> bool {
        self.lacks_it_since_now
    }

    fn is_empty(&mut self, o: &ObjRef) -> bool {
        self.nodes[o].1.is_empty()
    }

    fn wake(&mut self, app: &ObjRef) -> bool {
        self.woken.push(app.clone());
        !self.sleeps_on
    }

    fn is_waking(&mut self, _: &ObjRef) -> bool {
        self.is_waking
    }
    fn has_looked(&mut self, _: &ObjRef, now: bool) -> bool {
        self.has_looked |= now;
        self.has_looked
    }

    fn text(&mut self, o: &ObjRef, _max: i32) -> Option<String> {
        self.text_reads.push(o.clone());
        self.nodes.get(o).and_then(|n| n.2.clone())
    }
    fn can_press(&mut self, o: &ObjRef) -> bool {
        self.is_tired = self.tires;
        self.pressable.contains(o)
    }

    fn do_action(&mut self, o: &ObjRef, _preferred: &[&str]) -> Result<(), String> {
        self.acted.push(("press".into(), o.clone()));
        Ok(())
    }
    fn grab_focus(&mut self, o: &ObjRef) -> Result<(), String> {
        self.acted.push(("focus".into(), o.clone()));
        Ok(())
    }
    fn insert_text(&mut self, o: &ObjRef, text: &str) -> Result<(), String> {
        self.acted.push((format!("insert {text}"), o.clone()));
        Ok(())
    }
}

pub struct Alive(pub HashMap<u32, u64>);

impl ProcessProbe for Alive {
    fn start_time(&self, pid: u32) -> Option<u64> {
        self.0.get(&pid).copied()
    }
}
