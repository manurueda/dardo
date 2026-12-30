//! Programs that a test begins and ends.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use dardo_ends::file::{At, Lies, Open};
use dardo_ends::follow::Exit;
use dardo_ends::table::{Row, Table, Terminal};
use dardo_ends::thing::Born;

use crate::runs::{Exits, Runs};

/// All its clones are the same one. Whatever nobody put on its disk is not there.
#[derive(Clone, Default)]
pub struct FakeRuns(Arc<(Mutex<Inside>, Condvar)>);

#[derive(Default)]
struct Inside {
    rows: Vec<Row>,
    words: HashMap<i32, Vec<String>>,
    folders: HashMap<i32, String>,
    worked: HashMap<i32, u64>,
    writes: HashMap<i32, Vec<Open>>,
    disk: HashMap<String, At>,
    ended: Vec<(Born, Exit)>,
    /// How often somebody asked for each file that a program writes.
    looks: usize,
}

impl FakeRuns {
    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.0.0.lock().unwrap()
    }

    /// Two that began one after the other did so at different moments.
    pub fn born(pid: i32) -> Born {
        Born {
            pid,
            at: 1_000 + pid as u64,
        }
    }

    /// A program that `parent` began, in no terminal.
    pub fn begin(&self, pid: i32, parent: i32, words: &[&str]) -> Born {
        self.begin_in(pid, parent, pid, None, words)
    }

    /// One in a terminal, whose number and group in front these are.
    pub fn begin_in(&self, pid: i32, parent: i32, group: i32, terminal: Option<[i32; 2]>, words: &[&str]) -> Born {
        let born = FakeRuns::born(pid);
        let terminal = terminal.map(|[number, front]| Terminal {
            number: number as u32,
            front,
        });
        let row = Row {
            born,
            parent,
            group,
            terminal,
        };
        let mut inside = self.inside();
        // Which group is in front holds for all that are in that terminal.
        let its = terminal.map(|one| one.number);
        for other in &mut inside.rows {
            if other.terminal.is_some_and(|one| Some(one.number) == its) {
                other.terminal = terminal;
            }
        }
        inside.rows.push(row);
        inside
            .words
            .insert(pid, words.iter().map(|word| (*word).into()).collect());
        born
    }

    /// `front`: the group that has its terminal from then on, as the shell does
    /// once its line is through.
    pub fn end(&self, pid: i32, exit: Exit, front: Option<i32>) {
        let mut inside = self.inside();
        let at = inside.rows.iter().position(|row| row.born.pid == pid);
        let gone = inside.rows.remove(at.expect("it runs"));
        inside.writes.remove(&pid);
        inside.ended.push((gone.born, exit));
        for row in &mut inside.rows {
            if let (Some(its), Some(left), Some(front)) = (&mut row.terminal, gone.terminal, front)
                && its.number == left.number
            {
                its.front = front;
            }
        }
        self.0.1.notify_all();
    }

    pub fn works_in(&self, pid: i32, folder: &str) {
        self.inside().folders.insert(pid, folder.into());
    }

    pub fn works(&self, pid: i32, so_much: u64) {
        self.inside().worked.insert(pid, so_much);
    }

    /// It has the file with that number open, under that path and with so much in it.
    pub fn write(&self, pid: i32, file: u64, path: &str, size: u64) {
        let mut inside = self.inside();
        let files = inside.writes.entry(pid).or_default();
        files.retain(|one| one.file != file);
        files.push(Open {
            file,
            path: path.into(),
            size,
        });
    }

    pub fn close(&self, pid: i32, file: u64) {
        let mut inside = self.inside();
        inside.writes.entry(pid).or_default().retain(|one| one.file != file);
    }

    pub fn put(&self, path: &str, at: At) {
        self.inside().disk.insert(path.into(), at);
    }

    pub fn looks(&self) -> usize {
        self.inside().looks
    }
}

impl Runs for FakeRuns {
    fn table(&self) -> Table {
        Table(self.inside().rows.clone())
    }

    fn lives(&self, one: Born) -> bool {
        self.table().lives(one)
    }

    fn words(&self, pid: i32) -> Vec<String> {
        self.inside().words.get(&pid).cloned().unwrap_or_default()
    }

    fn folder(&self, pid: i32) -> Option<String> {
        self.inside().folders.get(&pid).cloned()
    }

    fn worked(&self, pid: i32) -> Option<u64> {
        self.inside().worked.get(&pid).copied()
    }

    fn writes(&self, pid: i32) -> Vec<Open> {
        let mut inside = self.inside();
        inside.looks += 1;
        inside.writes.get(&pid).cloned().unwrap_or_default()
    }

    fn at(&self, path: &str) -> At {
        self.inside().disk.get(path).copied().unwrap_or(At::Gone)
    }

    fn lies(&self, file: u64, _: &str) -> Lies {
        let inside = self.inside();
        let is_it = |at: &At| matches!(at, At::There { file: its, .. } if *its == file);
        let one = inside.disk.iter().find(|(_, at)| is_it(at));
        one.map_or(Lies::Nowhere, |(path, _)| Lies::At(path.clone()))
    }

    fn exits(&self) -> Box<dyn Exits> {
        Box::new(Heard {
            runs: self.clone(),
            of: vec![],
        })
    }
}

struct Heard {
    runs: FakeRuns,
    of: Vec<Born>,
}

impl Exits for Heard {
    fn hear(&mut self, one: Born) {
        if self.runs.table().lives(one) && !self.of.contains(&one) {
            self.of.push(one);
        }
    }

    fn next(&mut self, within: Duration) -> Vec<(Born, Exit)> {
        let (inside, stirs) = &*self.runs.0;
        let of = &mut self.of;
        let nobody = |inside: &mut Inside| !inside.ended.iter().any(|(one, _)| of.contains(one));
        let (inside, _) = stirs
            .wait_timeout_while(inside.lock().unwrap(), within, nobody)
            .unwrap();
        let ended: Vec<(Born, Exit)> = inside
            .ended
            .iter()
            .filter(|(one, _)| of.contains(one))
            .copied()
            .collect();
        of.retain(|one| !ended.iter().any(|(gone, _)| gone == one));
        ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the real one does.
    #[test]
    fn an_end_is_heard_once_by_whoever_waits_for_that_one() {
        let runs = FakeRuns::default();
        let shell = runs.begin_in(10, 1, 10, Some([3, 10]), &["-zsh"]);
        let tests = runs.begin_in(20, 10, 20, Some([3, 20]), &["cargo", "test"]);
        assert_eq!(runs.table().before(shell), Some(vec![tests]));
        let (mut one, mut other) = (runs.exits(), runs.exits());
        one.hear(tests);
        other.hear(shell);
        runs.end(20, Exit::Badly, Some(10));
        assert_eq!(one.next(Duration::ZERO), [(tests, Exit::Badly)]);
        assert_eq!((one.next(Duration::ZERO), other.next(Duration::ZERO)), (vec![], vec![]));
        assert_eq!(runs.table().before(shell), Some(vec![]));
        // One that is gone says nothing.
        one.hear(tests);
        assert_eq!(one.next(Duration::ZERO), []);
    }
}
