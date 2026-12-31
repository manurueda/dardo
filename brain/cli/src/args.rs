//! The command line.

use crate::given::{Given, Settings};

pub const HELP: &str = "\
The brain of Dardo, the voice and screen agent for your computer.

usage: dardo <command> [options]

  serve           a brain for a front end of your own, at ws://127.0.0.1:PORT/v1/session
    --port PORT                 8765 unless you say another
  models          who can think for Dardo and what each one needs, or the models of NAME
    --vision                    only those that take images
    --tools                     only those that call tools (openrouter, vercel)
    --refresh                   a new list and not the one of the last day (openrouter, vercel)
  use             who thinks from now on: NAME or NAME:MODEL. Without a name you are asked,
                  also for the address, the model and the key of a server of your own
    --at ADDRESS                where NAME is
    --effort EFFORT             how much it is to think, such as high: dardo models NAME says
  key             save the key of NAME: you are asked for it, and it is not shown
    --forget                    take it away again
  speech-model    speech-to-text on this computer: list, install MODEL or remove MODEL
  notes           what the model should know in one app only: list, add APP TEXT, remove APP or clear
  tried           what you asked for lately, where it looks as if that had not worked
    --since TIME                only of that time until now, as in 2h, 30m or 7d
    --json                      for a program: a line for each
  doctor          what works on this computer and what to fix
    --ping                      ask the model for a word
  mcp             tools for other agents, over stdio

Settings come from ~/.config/dardo/config.toml, ./dardo.toml, DARDO_* and these options:
  --config FILE  --provider SPEC  --decider SPEC  --stt SPEC  --stt-language CODE  --runs-dir FOLDER
A SPEC is vendor:model, such as claude-code:claude-sonnet-5-6, which thinks for
whoever names no provider. A key counts only for a service that you name.";

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Version,
    Serve(Serve),
    SpeechModel(SpeechModel),
    Notes(Notes),
    Models(Models),
    Use(Use),
    Key(Key),
    Tried(Tried),
    Doctor(Doctor),
    Mcp,
}

#[derive(Debug, PartialEq)]
pub struct Serve {
    pub settings: Settings,
    pub port: u16,
}

#[derive(Debug, PartialEq)]
pub enum SpeechModel {
    List,
    /// `None`: the one Dardo suggests.
    Install(Option<String>),
    Remove(String),
}

#[derive(Debug, PartialEq)]
pub struct Notes {
    pub settings: Settings,
    pub change: Change,
}

/// To the notes about apps.
#[derive(Debug, PartialEq)]
pub enum Change {
    None,
    Add { app: String, text: String },
    Remove { app: String },
    Clear,
}

#[derive(Debug, PartialEq)]
pub struct Models {
    pub settings: Settings,
    /// Whose. `None`: who has any.
    pub of: Option<String>,
    pub vision: bool,
    pub tools: bool,
    pub refresh: bool,
}

#[derive(Debug, PartialEq)]
pub struct Use {
    pub settings: Settings,
    /// `vendor:model`, or a vendor alone. `None`: they are asked for one.
    pub spec: Option<String>,
    pub at: Option<String>,
    /// How much it is to think, as its maker writes it. `None`: as before.
    pub effort: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Key {
    pub settings: Settings,
    pub name: String,
    pub forget: bool,
}

#[derive(Debug, PartialEq)]
pub struct Tried {
    pub settings: Settings,
    /// In milliseconds.
    pub since: Option<i64>,
    pub json: bool,
}

#[derive(Debug, PartialEq)]
pub struct Doctor {
    pub settings: Settings,
    pub ping: bool,
}

pub const USE_TAKES: &str = "use takes who thinks from now on, such as openai: see dardo models";

/// The error is a sentence for whoever typed it.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some((command, rest)) = args.split_first() else {
        return Ok(Command::Help);
    };
    Ok(match command.as_str() {
        "help" | "-h" | "--help" => Command::Help,
        "--version" => Command::Version,
        "serve" => {
            let mut given = options(command, rest, &["port"], &[])?;
            Command::Serve(Serve {
                port: match given.option("port") {
                    Some(port) => port.parse().map_err(|_| format!("port must be 0-65535, got {port}"))?,
                    None => 8765,
                },
                settings: given.settings(),
            })
        }
        "speech-model" => Command::SpeechModel(match &Given::read(rest, &[], &[])?.words()[..] {
            [] | ["list"] => SpeechModel::List,
            ["install"] => SpeechModel::Install(None),
            ["install", model] => SpeechModel::Install(Some(model.to_string())),
            ["remove", model] => SpeechModel::Remove(model.to_string()),
            _ => return Err("speech-model takes list, install MODEL or remove MODEL".into()),
        }),
        "notes" => {
            let given = Given::read(rest, &[], &[])?;
            let change = match given.words()[..] {
                [] | ["list"] => Change::None,
                ["add", app, text] => Change::Add {
                    app: app.into(),
                    text: text.into(),
                },
                ["remove", app] => Change::Remove { app: app.into() },
                ["clear"] => Change::Clear,
                _ => return Err("notes takes list, add APP TEXT, remove APP or clear".into()),
            };
            Command::Notes(Notes {
                change,
                settings: given.settings(),
            })
        }
        "models" => {
            // `--vendor NAME` is not in the help. Version 0.5.0 took no other form, and people have
            // it in their scripts.
            let mut given = Given::read(rest, &["vendor"], &["vision", "tools", "refresh"])?;
            let vendor = given.option("vendor");
            let of = match (&given.words()[..], vendor) {
                ([], vendor) => vendor,
                ([name], None) => Some(name.to_string()),
                _ => return Err("models takes one name, such as openrouter".into()),
            };
            Command::Models(Models {
                of,
                vision: given.flag("vision"),
                tools: given.flag("tools"),
                refresh: given.flag("refresh"),
                settings: given.settings(),
            })
        }
        "use" => {
            let mut given = Given::read(rest, &["at", "effort"], &[])?;
            let (at, effort) = (given.option("at"), given.option("effort"));
            let spec = match (&given.words()[..], &at, &effort) {
                ([spec], ..) => Some(spec.to_string()),
                ([], None, None) => None,
                _ => return Err(USE_TAKES.into()),
            };
            Command::Use(Use {
                spec,
                at,
                effort,
                settings: given.settings(),
            })
        }
        "key" => {
            let mut given = Given::read(rest, &[], &["forget"])?;
            let name = match &given.words()[..] {
                [name] => name.to_string(),
                [] => return Err("key takes whose it is, such as openai: see dardo models".into()),
                // Nor is it said again here.
                _ => return Err("key takes whose it is and nothing else: the key itself you are asked for".into()),
            };
            Command::Key(Key {
                name,
                forget: given.flag("forget"),
                settings: given.settings(),
            })
        }
        "tried" => {
            let mut given = options(command, rest, &["since"], &["json"])?;
            Command::Tried(Tried {
                since: given.option("since").map(|time| milliseconds(&time)).transpose()?,
                json: given.flag("json"),
                settings: given.settings(),
            })
        }
        "doctor" => {
            let mut given = options(command, rest, &[], &["ping"])?;
            Command::Doctor(Doctor {
                ping: given.flag("ping"),
                settings: given.settings(),
            })
        }
        "mcp" => {
            takes_none(command, rest)?;
            Command::Mcp
        }
        other => return Err(format!("there is no command {other:?}: see dardo --help")),
    })
}

/// What was typed after a command that takes nothing but options.
fn options(command: &str, rest: &[String], options: &[&str], flags: &[&str]) -> Result<Given, String> {
    let given = Given::read(rest, options, flags)?;
    takes_none(command, &given.words())?;
    Ok(given)
}

/// Whoever typed a word that does nothing meant something with it.
fn takes_none(command: &str, words: &[impl AsRef<str>]) -> Result<(), String> {
    match words.first() {
        Some(word) => Err(format!("{command} does not take {:?}: see dardo --help", word.as_ref())),
        None => Ok(()),
    }
}

/// `2h`, `30m`, `7d`.
fn milliseconds(time: &str) -> Result<i64, String> {
    let of = |unit: char, minutes: i64| {
        let count: u32 = time.strip_suffix(unit)?.parse().ok()?;
        Some(i64::from(count) * minutes * 60_000)
    };
    let read = of('m', 1).or_else(|| of('h', 60)).or_else(|| of('d', 24 * 60));
    read.ok_or_else(|| format!("since takes a time as in 2h, 30m or 7d, got {time}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> Result<Command, String> {
        let args: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        parse(&args)
    }

    #[test]
    fn a_brain_may_get_settings_of_its_own() {
        let line = "serve --port 8767 --provider claude-code:m --stt-language=es --runs-dir runs --config my.toml";
        let options = "provider = 'claude-code:m'\nstt_language = 'es'\nruns_dir = 'runs'\nlog_sessions = true";
        let settings = Settings {
            file: Some("my.toml".into()),
            options: options.parse().unwrap(),
        };
        assert_eq!(parsed(line), Ok(Command::Serve(Serve { settings, port: 8767 })));
        let settings = Settings::default();
        assert_eq!(parsed("serve"), Ok(Command::Serve(Serve { settings, port: 8765 })));
    }

    #[test]
    fn a_note_may_look_like_an_option() {
        let args = ["notes", "add", "--", "Mail", "--sign with Sam"].map(str::to_owned);
        let Ok(Command::Notes(notes)) = parse(&args) else {
            panic!("not notes")
        };
        let (app, text) = ("Mail".into(), "--sign with Sam".into());
        assert_eq!(notes.change, Change::Add { app, text });
    }

    #[test]
    fn whoever_thinks_and_their_key_are_named_after_the_command() {
        let settings = Settings::default;
        let (spec, at) = ("vllm:my/model".to_owned(), Some("http://localhost:8000/v1".to_owned()));
        for (line, command) in [
            (
                "models",
                Command::Models(Models {
                    settings: settings(),
                    of: None,
                    vision: false,
                    tools: false,
                    refresh: false,
                }),
            ),
            (
                "models vercel --vision --tools",
                Command::Models(Models {
                    settings: settings(),
                    of: Some("vercel".into()),
                    vision: true,
                    tools: true,
                    refresh: false,
                }),
            ),
            (
                "use vllm:my/model --at http://localhost:8000/v1",
                Command::Use(Use {
                    settings: settings(),
                    spec: Some(spec),
                    at,
                    effort: None,
                }),
            ),
            (
                "use claude-code --effort high",
                Command::Use(Use {
                    settings: settings(),
                    spec: Some("claude-code".into()),
                    at: None,
                    effort: Some("high".into()),
                }),
            ),
            (
                "use --config my.toml",
                Command::Use(Use {
                    settings: Settings {
                        file: Some("my.toml".into()),
                        ..settings()
                    },
                    spec: None,
                    at: None,
                    effort: None,
                }),
            ),
            (
                "key openai --forget",
                Command::Key(Key {
                    settings: settings(),
                    name: "openai".into(),
                    forget: true,
                }),
            ),
        ] {
            assert_eq!(parsed(line), Ok(command), "{line}");
        }
    }

    /// It is in scripts and in what people wrote down.
    #[test]
    fn whose_models_they_want_may_be_said_as_it_was_before() {
        for options in ["", " --vision --tools", " --refresh"] {
            let now = parsed(&format!("models vercel{options}"));
            for vendor in ["--vendor vercel", "--vendor=vercel"] {
                assert_eq!(parsed(&format!("models {vendor}{options}")), now);
                assert_eq!(parsed(&format!("models{options} {vendor}")), now);
            }
        }
        let one = Err("models takes one name, such as openrouter".into());
        assert_eq!(parsed("models openrouter --vendor vercel"), one);
        assert_eq!(parsed("models --vendor"), Err("--vendor needs a value".into()));
        assert!(!HELP.contains("--vendor"));
    }

    #[test]
    fn a_time_is_so_many_minutes_hours_or_days() {
        for (time, minutes) in [("30m", 30), ("2h", 120), ("7d", 7 * 24 * 60)] {
            let Ok(Command::Tried(tried)) = parsed(&format!("tried --since {time} --json")) else {
                panic!("{time}")
            };
            assert_eq!((tried.since, tried.json), (Some(minutes * 60_000), true));
        }
        for time in ["2", "h", "-2h", "2 h", "two", "1.5h"] {
            let args = ["tried".into(), format!("--since={time}")];
            let why = format!("since takes a time as in 2h, 30m or 7d, got {time}");
            assert_eq!(parse(&args), Err(why));
        }
    }

    #[test]
    fn what_a_command_does_not_take_is_named() {
        for (line, why) in [
            ("run", "there is no command \"run\": see dardo --help"),
            ("serve --pointer x", "there is no option --pointer: see dardo --help"),
            // Nor a short form of one.
            ("models vercel --vis", "there is no option --vis: see dardo --help"),
            (
                "models vercel --vision=no",
                "there is no option --vision=no: see dardo --help",
            ),
            ("serve --port", "--port needs a value"),
            ("serve --port 70000", "port must be 0-65535, got 70000"),
            (
                "speech-model remove",
                "speech-model takes list, install MODEL or remove MODEL",
            ),
            ("notes add Mail", "notes takes list, add APP TEXT, remove APP or clear"),
            ("models vercel free", "models takes one name, such as openrouter"),
            ("use openai vllm", USE_TAKES),
            // Of whom would that be?
            ("use --at http://localhost:8000/v1", USE_TAKES),
            ("use --effort high", USE_TAKES),
            ("use vllm --at", "--at needs a value"),
            ("key", "key takes whose it is, such as openai: see dardo models"),
            (
                "key openai sk-abc",
                "key takes whose it is and nothing else: the key itself you are asked for",
            ),
            ("serve 8767", "serve does not take \"8767\": see dardo --help"),
            ("tried 2h", "tried does not take \"2h\": see dardo --help"),
            (
                "doctor --ping -- again",
                "doctor does not take \"again\": see dardo --help",
            ),
            ("mcp --port 1", "mcp does not take \"--port\": see dardo --help"),
        ] {
            assert_eq!(parsed(line), Err(why.into()));
        }
        for line in ["", "help", "--help"] {
            assert_eq!(parsed(line), Ok(Command::Help));
        }
        assert_eq!(parsed("mcp"), Ok(Command::Mcp));
        assert_eq!(
            parsed("speech-model install"),
            Ok(Command::SpeechModel(SpeechModel::Install(None)))
        );
    }
}
