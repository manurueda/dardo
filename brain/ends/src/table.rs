//! Which programs are in front in the terminals, by the table of all that
//! runs.

use std::collections::HashSet;

use crate::thing::Born;

/// One program in that table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub born: Born,
    pub parent: i32,
    /// Programs with pipes between them are one group.
    pub group: i32,
    /// `None`: it is in none, or the system does not say so of a program that
    /// belongs to somebody else, such as `sudo`.
    pub terminal: Option<Terminal>,
}

/// The terminal that a program is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Terminal {
    pub number: u32,
    /// The group that has the keyboard there.
    pub front: i32,
}

/// What is in front in one terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Front {
    /// Who began it and waits for it. `None`: the app of the terminal did.
    pub shell: Option<Born>,
    /// Those that the shell began: one, or several with pipes between them.
    pub programs: Vec<Born>,
    /// What these have begun is in the same group.
    pub group: Vec<Born>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table(pub Vec<Row>);

impl Table {
    fn row(&self, pid: i32) -> Option<&Row> {
        self.0.iter().find(|row| row.born.pid == pid)
    }

    pub fn lives(&self, one: Born) -> bool {
        self.row(one.pid).is_some_and(|row| row.born == one)
    }

    /// Whoever began it, and so on up to the first program of all.
    pub fn above(&self, pid: i32) -> Vec<i32> {
        let mut above = vec![];
        let mut at = self.row(pid);
        // The table was not read in one moment, and a number can come twice.
        while let Some(row) = at.filter(|row| row.parent > 0 && !above.contains(&row.parent)) {
            above.push(row.parent);
            at = self.row(row.parent);
        }
        above
    }

    /// These and all that they have begun.
    pub fn below(&self, all: &[Born]) -> Vec<Born> {
        let mut known: HashSet<i32> = all.iter().map(|one| one.pid).collect();
        let mut below: Vec<Born> = all.iter().copied().filter(|one| self.lives(*one)).collect();
        loop {
            let is_new = |row: &&Row| known.contains(&row.parent) && !known.contains(&row.born.pid);
            let new: Vec<Born> = self.0.iter().filter(is_new).map(|row| row.born).collect();
            if new.is_empty() {
                return below;
            }
            known.extend(new.iter().map(|one| one.pid));
            below.extend(new);
        }
    }

    /// What is in front in each terminal. That can be the shell itself.
    pub fn fronts(&self) -> Vec<Front> {
        let mut seen = HashSet::new();
        let terminals = self.0.iter().filter_map(|row| row.terminal);
        terminals
            .filter(|one| seen.insert(*one))
            .filter_map(|one| self.front(one))
            .collect()
    }

    fn front(&self, terminal: Terminal) -> Option<Front> {
        let is_there = |row: &&Row| row.terminal.is_none_or(|its| its.number == terminal.number);
        let mut group: Vec<&Row> = self
            .0
            .iter()
            .filter(|row| row.group == terminal.front)
            .filter(is_there)
            .collect();
        group.sort_by_key(|row| (row.born.pid != terminal.front, row.born.at));
        let is_in = |pid| group.iter().any(|row| row.born.pid == pid);
        let begun_by = group.iter().map(|row| row.parent).find(|parent| !is_in(*parent))?;
        let programs = group.iter().filter(|row| row.parent == begun_by).map(|row| row.born);
        let shell = self.row(begun_by).filter(|row| row.terminal == Some(terminal));
        Some(Front {
            shell: shell.map(|row| row.born),
            programs: programs.collect(),
            group: group.iter().map(|row| row.born).collect(),
        })
    }

    /// What that shell waits for. `None`: it is gone. Empty: it waits for the
    /// user.
    pub fn before(&self, shell: Born) -> Option<Vec<Born>> {
        let row = self.row(shell.pid).filter(|row| row.born == shell)?;
        let terminal = row.terminal.filter(|terminal| terminal.front != row.group);
        let front = terminal.and_then(|terminal| self.front(terminal));
        let is_its = |front: &Front| front.shell == Some(shell);
        Some(front.filter(is_its).map_or(vec![], |front| front.programs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn born(pid: i32) -> Born {
        Born { pid, at: 1000 }
    }

    /// `front`: the group in front in terminal 1. 0: it is in no terminal.
    fn row(pid: i32, parent: i32, group: i32, front: i32) -> Row {
        Row {
            born: born(pid),
            parent,
            group,
            terminal: (front > 0).then_some(Terminal { number: 1, front }),
        }
    }

    /// The app of a terminal, `login`, which belongs to the system, a shell,
    /// and in front of it a group.
    fn with(front: i32, more: &[Row]) -> Table {
        let mut rows = vec![row(10, 1, 10, 0), row(11, 10, 11, 0), row(12, 11, 12, front)];
        rows.extend(more);
        Table(rows)
    }

    #[test]
    fn a_command_is_what_its_shell_waits_for() {
        let cargo = with(20, &[row(20, 12, 20, 20), row(21, 20, 20, 20), row(30, 12, 30, 20)]);
        let front = Front {
            shell: Some(born(12)),
            programs: vec![born(20)],
            group: vec![born(20), born(21)],
        };
        assert_eq!(cargo.fronts(), [front]);
        assert_eq!(cargo.before(born(12)), Some(vec![born(20)]));
        assert_eq!(cargo.above(21), [20, 12, 11, 10, 1]);
        // What it began left the group, as a test that has one of its own.
        let own = with(20, &[row(20, 12, 20, 20), row(21, 20, 21, 20)]);
        assert_eq!(own.below(&[born(20)]), [born(20), born(21)]);
    }

    #[test]
    fn a_shell_that_waits_for_the_user_waits_for_no_program() {
        let shell = with(12, &[]);
        assert_eq!(shell.before(born(12)), Some(vec![]));
        assert_eq!(shell.fronts()[0].programs, [born(12)], "it is what is in front");
        assert_eq!(shell.before(born(13)), None);
        let later = Born { pid: 12, at: 2000 };
        assert_eq!(shell.before(later), None, "another one has its number");
        assert!(!shell.lives(later) && shell.lives(born(12)));
    }

    #[test]
    fn programs_with_pipes_between_them_are_one_line() {
        let line = with(20, &[row(20, 12, 20, 20), row(21, 12, 20, 20), row(22, 20, 20, 20)]);
        assert_eq!(line.before(born(12)), Some(vec![born(20), born(21)]));
    }

    #[test]
    fn a_program_of_the_system_counts_too() {
        // Nobody says of `sudo` in which terminal it is.
        let sudo = with(20, &[row(20, 12, 20, 0), row(21, 20, 20, 0)]);
        assert_eq!(sudo.before(born(12)), Some(vec![born(20)]));
    }

    #[test]
    fn a_program_that_the_app_of_the_terminal_began_has_no_shell() {
        let alone = Table(vec![row(10, 1, 10, 0), row(20, 10, 20, 20)]);
        let front = &alone.fronts()[0];
        assert_eq!((front.shell, &*front.programs), (None, &[born(20)][..]));
    }

    #[test]
    fn a_shell_in_a_shell_waits_for_its_own() {
        let inner = with(20, &[row(15, 12, 15, 20), row(20, 15, 20, 20)]);
        assert_eq!(inner.before(born(15)), Some(vec![born(20)]));
        assert_eq!(inner.before(born(12)), Some(vec![]));
    }
}
