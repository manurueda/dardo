//! Measures how long the orders of `orders/speed.jsonl` take in any `dardo` that can serve, of
//! whatever version, on the clock of this computer. Claude, the ear and the Mac are played, and
//! always take as long as the order says. So what differs between two programs is their own.
//!
//! dardo-speed NAME=PROGRAM[,on] … [--rounds 10] [--orders ID,ID] [--burn 4] [--out FILE]
//!
//! `on`: with `works_while_talking`. The programs take turns, order by order, and each round begins
//! with another one of them. `--burn 4`: beside four busy threads for each core. What comes out is
//! CSV, a row for each play.

use std::io::{self, Write};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, ExitCode, Stdio};
use std::{env, fs, hint, process, thread};

use dardo_score::{Order, Player, Stages, read};

const ORDERS: &str = include_str!("../../orders/speed.jsonl");
const BURNS: &str = "--burns";

fn main() -> ExitCode {
    let done = match given_port() {
        Some(port) => passes_on(port),
        None if env::args().nth(1).as_deref() == Some(BURNS) => burns(),
        None => measures(),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Dardo has started this as its Claude Code, for which somebody answers there.
fn given_port() -> Option<u16> {
    let beside = env::current_exe().ok()?.with_extension("port");
    fs::read_to_string(beside).ok()?.trim().parse().ok()
}

/// All that Dardo says goes there, and all that comes from there goes to Dardo.
fn passes_on(port: u16) -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    if !args.iter().any(|arg| arg == "-p") {
        println!("2.1.0 (Claude Code)");
        return Ok(());
    }
    let mut there = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
    there.set_nodelay(true)?;
    writeln!(there, "{}", serde_json::to_string(&args)?)?;
    let mut back = there.try_clone()?;
    thread::spawn(move || io::copy(&mut back, &mut io::stdout()));
    io::copy(&mut io::stdin(), &mut there)?;
    there.shutdown(Shutdown::Write)
}

/// Keeps the cores busy until whoever started this is gone.
fn burns() -> io::Result<()> {
    let threads: usize = env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(1);
    for _ in 0..threads {
        thread::spawn(|| {
            loop {
                hint::spin_loop();
            }
        });
    }
    io::copy(&mut io::stdin(), &mut io::sink())?;
    process::exit(0)
}

struct Program {
    name: String,
    path: PathBuf,
    works_while_talking: bool,
}

#[derive(Default)]
struct Asked {
    programs: Vec<Program>,
    rounds: usize,
    orders: Vec<String>,
    burn: usize,
    out: Option<PathBuf>,
}

fn asked() -> Result<Asked, String> {
    let mut asked = Asked {
        rounds: 10,
        ..Asked::default()
    };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        let number = |text: String| text.parse().map_err(|e| format!("{text}: {e}"));
        match &*arg {
            "--rounds" => asked.rounds = number(value()?)?,
            "--burn" => asked.burn = number(value()?)?,
            "--orders" => asked.orders = value()?.split(',').map(str::to_owned).collect(),
            "--out" => asked.out = Some(value()?.into()),
            program => {
                let (name, path) = program.split_once('=').ok_or(format!("{program}: NAME=PROGRAM"))?;
                let (path, works_while_talking) = match path.strip_suffix(",on") {
                    Some(path) => (path, true),
                    None => (path, false),
                };
                asked.programs.push(Program {
                    name: name.into(),
                    path: path.into(),
                    works_while_talking,
                });
            }
        }
    }
    match asked.programs.is_empty() {
        true => Err("dardo-speed NAME=PROGRAM[,on] … [--rounds 10] [--orders ID,ID] [--burn 4] [--out FILE]".into()),
        false => Ok(asked),
    }
}

/// Other work on this computer, for as long as this is there.
struct Burner(Child);

impl Burner {
    fn starts(times: usize) -> io::Result<Burner> {
        let cores = thread::available_parallelism()?.get();
        let threads = (times * cores).to_string();
        let burner = Command::new(env::current_exe()?)
            .args([BURNS, &threads])
            .stdin(Stdio::piped())
            .spawn()?;
        Ok(Burner(burner))
    }
}

impl Drop for Burner {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn measures() -> io::Result<()> {
    let asked = asked().map_err(io::Error::other)?;
    let orders = read("orders/speed.jsonl", ORDERS).map_err(io::Error::other)?;
    let is_asked = |order: &Order| asked.orders.is_empty() || asked.orders.contains(&order.id);
    let orders: Vec<Order> = orders.into_iter().filter(is_asked).collect();
    let _burner = (asked.burn > 0).then(|| Burner::starts(asked.burn)).transpose()?;
    let mut out: Box<dyn Write> = match &asked.out {
        Some(file) => Box::new(fs::File::create(file)?),
        None => Box::new(io::stdout()),
    };
    writeln!(
        out,
        "system,burn,program,switch,order,round,{},why",
        Stages::NAMES.join(",")
    )?;
    for round in 0..asked.rounds {
        for (nth, order) in orders.iter().enumerate() {
            let first = (round + nth) % asked.programs.len();
            let turns = asked.programs.iter().cycle().skip(first).take(asked.programs.len());
            for program in turns {
                let switch = if program.works_while_talking { "on" } else { "off" };
                let begins = format!(
                    "{},{},{},{switch},{},{round}",
                    env::consts::OS,
                    asked.burn,
                    program.name,
                    order.id
                );
                let row = match plays(program, order)? {
                    Ok(stages) => {
                        let text = |number: Option<u64>| number.map(|number| number.to_string()).unwrap_or_default();
                        format!("{},", stages.numbers().map(text).join(","))
                    }
                    Err(why) => {
                        eprintln!("{} {switch}, {}: {why}", program.name, order.id);
                        let why = why.lines().next().unwrap_or_default().replace(',', ";");
                        format!("{}{why}", ",".repeat(Stages::NAMES.len()))
                    }
                };
                writeln!(out, "{begins},{row}")?;
                out.flush()?;
            }
        }
    }
    Ok(())
}

/// In a program that has just started, as each of the others gets it.
fn plays(program: &Program, order: &Order) -> io::Result<Result<Stages, String>> {
    let on = program
        .works_while_talking
        .then_some(("DARDO_WORKS_WHILE_TALKING", "1"));
    let myself = env::current_exe()?;
    let play = async {
        let player = Player::of_program(&program.path, &myself, on.as_slice()).await?;
        player.notes_words();
        let happened = player.tries(order).await?;
        if env::var_os("DARDO_SPEED_TELLS").is_some() {
            eprintln!("{} {:?}\n{happened}", program.name, on);
        }
        Ok(Stages::of(order, &happened))
    };
    dardo::runtime::between_questions(play)
}
