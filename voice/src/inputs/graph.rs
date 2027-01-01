//! What PipeWire says is there: the microphones, the programs that take sound,
//! and what is linked to what. All of it goes by the numbers that PipeWire has
//! for it.

use std::collections::BTreeMap;

use crate::whom::Whom;

/// The second is one that a program makes, for example of another one without
/// its noise. The third can play, too.
const MICROPHONES: [&str; 3] = ["Audio/Source", "Audio/Source/Virtual", "Audio/Duplex"];

#[derive(Debug, Default)]
pub struct Graph {
    microphones: BTreeMap<u32, Microphone>,
    /// From what gives sound to what takes it.
    links: BTreeMap<u32, (u32, u32)>,
    streams: BTreeMap<u32, Stream>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Microphone {
    /// As the desktop shows it.
    pub name: String,
    pub is_wireless: bool,
}

/// A program that takes sound.
#[derive(Debug, Default)]
pub struct Stream {
    /// `None`: nobody who counts.
    pub who: Option<Whom>,
    pub runs: bool,
}

impl Graph {
    /// Something is there now, and `says` what PipeWire says of it.
    pub fn add<'a>(&mut self, id: u32, says: impl Fn(&str) -> Option<&'a str>) {
        let node = |key: &str| says(key)?.parse().ok();
        if let (Some(from), Some(to)) = (node("link.output.node"), node("link.input.node")) {
            self.links.insert(id, (from, to));
        } else if says("media.class").is_some_and(|class| MICROPHONES.contains(&class)) {
            let mut names = ["node.description", "node.nick", "node.name"]
                .into_iter()
                .flat_map(&says);
            let microphone = Microphone {
                name: names.next().unwrap_or_default().into(),
                // WirePlumber gives that name to each of them (`monitors/bluez.lua`).
                is_wireless: says("node.name").is_some_and(|name| name.starts_with("bluez_input.")),
            };
            self.microphones.insert(id, microphone);
        }
    }

    pub fn remove(&mut self, id: u32) {
        self.microphones.remove(&id);
        self.links.remove(&id);
        self.streams.remove(&id);
    }

    pub fn stream(&mut self, id: u32) -> &mut Stream {
        self.streams.entry(id).or_default()
    }

    pub fn has_microphone(&self) -> bool {
        !self.microphones.is_empty()
    }

    /// `None`: it is none, but what the computer plays, for example.
    pub fn microphone(&self, id: u32) -> Option<&Microphone> {
        self.microphones.get(&id)
    }

    /// What gives its sound to this one.
    pub fn sources(&self, stream: u32) -> impl Iterator<Item = u32> {
        let to_it = move |(from, to): &(u32, u32)| (*to == stream).then_some(*from);
        self.links.values().filter_map(to_it)
    }

    /// Who hears a microphone now, each of them once.
    pub fn them(&self) -> Vec<Whom> {
        let hears = |id: u32| self.sources(id).any(|source| self.microphone(source).is_some());
        let streams = self.streams.iter().filter(|(id, stream)| stream.runs && hears(**id));
        let mut them: Vec<Whom> = streams.filter_map(|(_, stream)| stream.who.clone()).collect();
        them.sort();
        them.dedup();
        them
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: u32 = 40;
    const SPEAKER: u32 = 41;
    const ZOOM: u32 = 60;

    fn add(graph: &mut Graph, id: u32, all: &[(&str, &'static str)]) {
        graph.add(id, |key| {
            all.iter().find(|(known, _)| *known == key).map(|(_, value)| *value)
        });
    }

    /// A microphone, a loudspeaker, and Zoom, which is linked to nothing yet.
    fn graph() -> Graph {
        let mut graph = Graph::default();
        add(
            &mut graph,
            DESK,
            &[
                ("media.class", "Audio/Source"),
                ("node.name", "alsa_input.usb-1"),
                ("node.description", "Desk"),
            ],
        );
        add(
            &mut graph,
            SPEAKER,
            &[("media.class", "Audio/Sink"), ("node.name", "speaker")],
        );
        *graph.stream(ZOOM) = Stream {
            who: Some(Whom::App("Zoom".into())),
            runs: true,
        };
        graph
    }

    fn link(graph: &mut Graph, id: u32, from: &'static str, to: &'static str) {
        add(graph, id, &[("link.output.node", from), ("link.input.node", to)]);
    }

    #[test]
    fn a_microphone_has_the_name_that_the_desktop_shows() {
        let mut graph = graph();
        let name = |graph: &Graph, id| graph.microphone(id).map(|microphone| microphone.name.clone());
        assert_eq!(
            [DESK, SPEAKER].map(|id| name(&graph, id)),
            [Some("Desk".to_owned()), None]
        );
        add(
            &mut graph,
            42,
            &[("media.class", "Audio/Source/Virtual"), ("node.name", "quiet")],
        );
        assert_eq!(name(&graph, 42).as_deref(), Some("quiet"), "it has no better one");
        for id in [DESK, 42] {
            assert!(graph.has_microphone());
            graph.remove(id);
        }
        assert!(!graph.has_microphone(), "nobody hears with a loudspeaker");
    }

    #[test]
    fn a_headset_without_a_wire_is_known() {
        let mut graph = graph();
        add(
            &mut graph,
            42,
            &[
                ("media.class", "Audio/Source"),
                ("node.name", "bluez_input.00_11_22_33_44_55"),
                ("node.description", "Headset"),
            ],
        );
        let is_wireless = |id| graph.microphone(id).unwrap().is_wireless;
        assert_eq!([DESK, 42].map(is_wireless), [false, true]);
    }

    #[test]
    fn who_is_linked_to_a_microphone_hears() {
        let mut graph = graph();
        assert!(graph.them().is_empty());
        link(&mut graph, 70, "41", "60");
        assert_eq!(graph.sources(ZOOM).collect::<Vec<_>>(), [SPEAKER]);
        assert!(graph.them().is_empty(), "it hears what the computer plays");
        link(&mut graph, 71, "40", "60");
        let zoom = [Whom::App("Zoom".into())];
        assert_eq!(graph.them(), zoom);
        graph.stream(ZOOM).runs = false;
        assert!(graph.them().is_empty(), "it waits");
        graph.stream(ZOOM).runs = true;
        graph.remove(DESK);
        assert!(graph.them().is_empty(), "it was pulled out");
    }

    #[test]
    fn who_hears_twice_is_told_once_and_who_does_not_count_never() {
        let mut graph = graph();
        for (id, who) in [
            (61, Some(Whom::App("Zoom".into()))),
            (62, Some(Whom::App("Firefox".into()))),
            (63, None),
        ] {
            *graph.stream(id) = Stream { who, runs: true };
        }
        // Of a microphone with two channels there are two links.
        for (id, to) in [(70, "60"), (71, "60"), (72, "61"), (73, "62"), (74, "63")] {
            link(&mut graph, id, "40", to);
        }
        let them = ["Firefox", "Zoom"].map(|name| Whom::App(name.into()));
        assert_eq!(graph.them(), them);
        for id in [60, 61] {
            graph.remove(id);
        }
        assert_eq!(graph.them(), them[..1]);
    }
}
