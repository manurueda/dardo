//! Only for whoever reads the benchmark: its program again and again on one computer, alone or beside busy threads.
//! `often.txt` says how: `lanes`, `busy` (threads for each core), `minutes`, `rounds`, and one line `do PROGRAM SLOW` for
//! each run. SLOW is what DARDO_SLOW says in that run, or `-`.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs, hint, thread};

const PLAN: &str = include_str!("often.txt");

fn number(name: &str) -> usize {
    let line = PLAN.lines().find_map(|line| line.strip_prefix(name));
    line.and_then(|rest| rest.trim().parse().ok()).unwrap_or(0)
}

/// The newest one of that name beside this one.
fn program(name: &str) -> PathBuf {
    let here = env::current_exe().unwrap();
    let all = fs::read_dir(here.parent().unwrap()).unwrap().flatten().map(|file| file.path());
    let is_it = |path: &PathBuf| {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let end = path.extension().map(|end| end.to_string_lossy().into_owned());
        stem.starts_with(&format!("{name}-")) && matches!(end.as_deref(), None | Some("exe"))
    };
    let made = |path: &PathBuf| fs::metadata(path).and_then(|data| data.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    all.filter(is_it).max_by_key(made).expect("it was built")
}

fn says(text: &str) {
    let mut out = io::stderr().lock();
    let _ = writeln!(out, "{text}");
}

#[test]
fn often() {
    let (lanes, busy, minutes) = (number("lanes").max(1), number("busy"), number("minutes").max(1));
    let cores = thread::available_parallelism().unwrap().get();
    says(&format!("PLAN {cores} cores, {lanes} lanes, {busy} busy threads for each core, {minutes} minutes"));
    let runs = PLAN.lines().filter_map(|line| line.strip_prefix("do ")?.split_once(' '));
    let runs: Vec<(&str, &str)> = runs.collect();
    let all = (0..number("rounds").max(1)).flat_map(|_| runs.clone());
    let (left, is_over) = (Mutex::new(all.collect::<VecDeque<_>>()), AtomicBool::new(false));
    let began = Instant::now();
    thread::scope(|scope| {
        for _ in 0..busy * cores {
            scope.spawn(|| {
                while !is_over.load(Ordering::Relaxed) {
                    hint::spin_loop();
                }
            });
        }
        let lanes: Vec<_> = (0..lanes)
            .map(|lane| {
                let left = &left;
                scope.spawn(move || {
                    // Not all of them in the same moment of a run.
                    thread::sleep(Duration::from_secs(lane as u64 * 7));
                    while began.elapsed() < Duration::from_secs(minutes as u64 * 60) {
                        let Some((name, slow)) = left.lock().unwrap().pop_front() else { break };
                        let mut run = Command::new(program(name));
                        run.args(["--nocapture", "--include-ignored"]);
                        if slow != "-" {
                            run.env("DARDO_SLOW", slow);
                        }
                        let start = Instant::now();
                        let done = run.output().unwrap();
                        let text = [done.stdout, done.stderr].map(|text| String::from_utf8_lossy(&text).into_owned());
                        let text = text.join("\n");
                        let is_told = |line: &&str| {
                            ["computes", "WALL", "WHAT", "FAILED", "panicked", "test result", "for more than", "nobody ", "too long"]
                                .iter()
                                .any(|word| line.contains(word))
                                || line.contains(" off: ")
                                || line.contains(" on: ")
                        };
                        let mut told = format!(
                            "RUN {name} {slow} busy={busy} lane={lane} after {} s: {} in {} s\n",
                            began.elapsed().as_secs(),
                            if done.status.success() { "GREEN" } else { "RED" },
                            start.elapsed().as_secs()
                        );
                        // How near each order came to what it may compute.
                        let mut shares: Vec<(f64, &str)> = text
                            .lines()
                            .filter_map(|line| {
                                let (who, numbers) = line.rsplit_once(": ")?;
                                let (least, most) = numbers.split_once(" ms, and at most ")?;
                                Some((least.parse::<f64>().ok()? / most.trim().parse::<f64>().ok()?, who))
                            })
                            .collect();
                        shares.sort_by(|one, other| other.0.total_cmp(&one.0));
                        for (share, who) in shares.iter().take(3) {
                            told += &format!("  SHARE {share:.2} {who}\n");
                        }
                        for line in text.lines().filter(is_told) {
                            told += &format!("  [{name} {slow}] {line}\n");
                        }
                        says(told.trim_end());
                    }
                })
            })
            .collect();
        lanes.into_iter().for_each(|lane| lane.join().unwrap());
        is_over.store(true, Ordering::Relaxed);
    });
    says(&format!("PLAN over after {} s, {} not run", began.elapsed().as_secs(), left.lock().unwrap().len()));
}

#[test]
fn often_lints() {
    if number("lints") == 0 {
        return;
    }
    let all: [&[&str]; 2] = [
        &["fmt", "--all", "--check"],
        &["clippy", "--locked", "--all-targets", "-p", "dardo-score", "--", "-D", "warnings"],
    ];
    for args in all {
        let done = Command::new("cargo").args(args).output().unwrap();
        let text = [done.stdout, done.stderr].map(|text| String::from_utf8_lossy(&text).into_owned()).join("\n");
        says(&format!("LINT cargo {}: {}", args[0], if done.status.success() { "GREEN" } else { "RED" }));
        if !done.status.success() {
            text.lines().filter(|line| !line.contains("Compiling") && !line.contains("Checking")).take(90).for_each(says);
        }
    }
}
