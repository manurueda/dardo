//! A line that somebody typed in a terminal, from its first program to its
//! last: "cargo build && cargo test".

use dardo_protocol::ends::Sign;

use crate::follow::{Exit, Seen, ended};
use crate::table::Table;
use crate::thing::Born;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    shell: Born,
    /// Those of now, and how each of them ended once it has.
    programs: Vec<(Born, Option<Exit>)>,
}

impl Command {
    pub fn new(shell: Born, programs: &[Born]) -> Command {
        Command {
            shell,
            programs: programs.iter().map(|one| (*one, None)).collect(),
        }
    }

    /// Whoever hears how a program ends has to listen to these.
    pub fn programs(&self) -> Vec<Born> {
        self.programs.iter().map(|(one, _)| *one).collect()
    }

    pub fn hears(&mut self, one: Born, exit: Exit) {
        let mut all = self.programs.iter_mut();
        if let Some((_, how)) = all.find(|(program, _)| *program == one) {
            *how = Some(exit);
        }
    }

    /// `worked`: how much these have worked by now, in any measure. `is_work`:
    /// it does something and ends, and is no editor.
    pub fn sees(
        &mut self,
        table: &Table,
        worked: impl Fn(&[Born]) -> Option<u64>,
        is_work: impl Fn(Born) -> bool,
    ) -> Seen {
        // Also in the background, where the user can put it.
        let left: Vec<Born> = self.programs().into_iter().filter(|one| table.lives(*one)).collect();
        if !left.is_empty() {
            return Seen::Works(worked(&left));
        }
        let how: Vec<Option<Exit>> = self.programs.iter().map(|(_, exit)| *exit).collect();
        match table.before(self.shell) {
            Some(next) if next.iter().any(|one| is_work(*one)) => {
                *self = Command::new(self.shell, &next);
                Seen::Works(worked(&next))
            }
            // Its window was closed, and all in it ended with that.
            None if how.contains(&None) => Seen::Is(Sign::Stopped),
            _ => Seen::Is(ended(&how)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::{Row, Terminal};

    fn born(pid: i32) -> Born {
        Born { pid, at: 1000 }
    }

    const SHELL: i32 = 12;

    /// The shell, and these that it has begun. The first is the group.
    fn table(front: &[i32], back: &[i32]) -> Table {
        let group = front.first().copied().unwrap_or(SHELL);
        let one = |pid, parent, own| Row {
            born: born(pid),
            parent,
            group: own,
            terminal: Some(Terminal {
                number: 1,
                front: group,
            }),
        };
        let shell = one(SHELL, 1, SHELL);
        let front = front.iter().map(|pid| one(*pid, SHELL, group));
        let back = back.iter().map(|pid| one(*pid, SHELL, *pid));
        Table([shell].into_iter().chain(front).chain(back).collect())
    }

    /// An editor has a number from 90 on.
    fn sees(command: &mut Command, table: &Table) -> Seen {
        command.sees(table, |all| Some(all.len() as u64), |one| one.pid < 90)
    }

    fn cargo() -> Command {
        Command::new(born(SHELL), &[born(20)])
    }

    const WORKS: Seen = Seen::Works(Some(1));

    #[test]
    fn it_is_over_when_its_shell_waits_for_the_user_again() {
        for (exit, sign) in [
            (Some(Exit::Well), Sign::Well),
            (Some(Exit::Badly), Sign::Badly),
            (Some(Exit::Stopped), Sign::Stopped),
            (None, Sign::Over),
        ] {
            let mut command = cargo();
            assert_eq!(sees(&mut command, &table(&[20], &[])), WORKS);
            exit.into_iter().for_each(|exit| command.hears(born(20), exit));
            assert_eq!(sees(&mut command, &table(&[], &[])), Seen::Is(sign), "{exit:?}");
        }
    }

    #[test]
    fn the_next_program_of_the_same_line_belongs_to_it() {
        let mut command = cargo();
        command.hears(born(20), Exit::Badly);
        assert_eq!(sees(&mut command, &table(&[30], &[])), WORKS);
        assert_eq!(command.programs(), [born(30)]);
        command.hears(born(30), Exit::Well);
        assert_eq!(sees(&mut command, &table(&[], &[])), Seen::Is(Sign::Well));
        // An editor comes after it, and the work is done.
        let mut command = cargo();
        command.hears(born(20), Exit::Well);
        assert_eq!(sees(&mut command, &table(&[90], &[])), Seen::Is(Sign::Well));
    }

    #[test]
    fn in_the_background_it_goes_on() {
        let mut command = cargo();
        assert_eq!(sees(&mut command, &table(&[], &[20])), WORKS);
        assert_eq!(sees(&mut command, &table(&[90], &[20])), WORKS);
        assert_eq!(command.programs(), [born(20)]);
    }

    #[test]
    fn its_window_can_be_closed() {
        let mut command = cargo();
        assert_eq!(sees(&mut command, &Table::default()), Seen::Is(Sign::Stopped));
        command.hears(born(20), Exit::Well);
        assert_eq!(sees(&mut command, &Table::default()), Seen::Is(Sign::Well));
    }

    #[test]
    fn with_pipes_all_of_them_count() {
        let mut command = Command::new(born(SHELL), &[born(20), born(21)]);
        assert_eq!(sees(&mut command, &table(&[20, 21], &[])), Seen::Works(Some(2)));
        command.hears(born(20), Exit::Badly);
        assert_eq!(sees(&mut command, &table(&[21], &[])), WORKS);
        command.hears(born(21), Exit::Well);
        assert_eq!(sees(&mut command, &table(&[], &[])), Seen::Is(Sign::Over));
    }
}
