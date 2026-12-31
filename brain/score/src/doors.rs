//! How a brain that is a program of its own reaches its ear and its Claude: a Whisper server,
//! and a Claude Code that only passes on what is said (`bin/speed.rs`). Behind both doors are
//! the stand-ins of every other play, so what is answered, and after how long, says the order.

use std::io;
use std::rc::Rc;

use dardo_kernel::{Frame, StreamTiming};
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::{TcpListener, TcpStream};
use tokio::select;
use tokio::task::spawn_local;

use crate::claude::Claude;
use crate::voice::Voice;

/// The model that all of them are.
pub const MODEL: &str = "claude-code:claude-sonnet-5-6";

/// Hears for as long as somebody waits for this.
pub async fn ear(door: TcpListener, voice: Rc<Voice>) -> io::Result<()> {
    loop {
        let (stream, _) = door.accept().await?;
        let voice = voice.clone();
        spawn_local(async move { hears(stream, &voice).await });
    }
}

async fn hears(mut stream: TcpStream, voice: &Voice) -> io::Result<()> {
    let body = body(&mut stream).await?;
    let words = match samples(&body) {
        Some(samples) => voice.hears_a_recording(&samples).await,
        // It is only asked whether it is there.
        None => String::new(),
    };
    let said = json!({"text": words}).to_string();
    let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length:";
    let answer = format!("{head} {}\r\n\r\n{said}", said.len());
    stream.write_all(answer.as_bytes()).await?;
    stream.shutdown().await
}

/// What stands behind the head of a request.
async fn body(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut all = vec![];
    let begins = loop {
        if let Some(at) = place(&all, b"\r\n\r\n") {
            break at;
        }
        if stream.read_buf(&mut all).await? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
    };
    let head = String::from_utf8_lossy(&all[..begins]).to_lowercase();
    let length = |line: &str| line.strip_prefix("content-length:")?.trim().parse::<usize>().ok();
    let length = head.lines().find_map(length).unwrap_or(0);
    let mut body = all.split_off(begins);
    let mut rest = vec![0; length.saturating_sub(body.len())];
    stream.read_exact(&mut rest).await?;
    body.append(&mut rest);
    Ok(body)
}

/// Behind the first `what` in it.
fn place(all: &[u8], what: &[u8]) -> Option<usize> {
    let at = all.windows(what.len()).position(|here| here == what)?;
    Some(at + what.len())
}

/// Of the WAV that is somewhere in a form.
fn samples(form: &[u8]) -> Option<Vec<i16>> {
    let wav = &form[place(form, b"WAVE")?..];
    let sound = &wav[place(wav, b"data")?..];
    let (length, sound) = sound.split_first_chunk::<4>()?;
    let length = sound.len().min(u32::from_le_bytes(*length) as usize);
    let (pairs, _) = sound[..length].as_chunks::<2>();
    Some(pairs.iter().map(|pair| i16::from_le_bytes(*pair)).collect())
}

/// Answers each Claude Code that is started, for as long as somebody waits for this.
pub async fn claude(door: TcpListener, claude: Rc<Claude>) -> io::Result<()> {
    loop {
        let (stream, _) = door.accept().await?;
        stream.set_nodelay(true)?;
        spawn_local(answers(stream, claude.clone()));
    }
}

/// The first line that comes says how it was started, and each of the others is one of Dardo's.
async fn answers(stream: TcpStream, claude: Rc<Claude>) -> io::Result<()> {
    let (from, mut to) = stream.into_split();
    let mut lines = BufReader::new(from).lines();
    let Some(started) = lines.next_line().await? else {
        return Ok(());
    };
    let args: Vec<String> = serde_json::from_str(&started)?;
    let system = args.iter().skip_while(|arg| *arg != "--system-prompt").nth(1);
    let system = system.cloned().unwrap_or_default();
    let mut talk = claude.talks(MODEL, Box::new(move |_| system.clone()));
    while let Some(line) = lines.next_line().await? {
        let said: Value = serde_json::from_str(&line)?;
        if said["type"] != "user" {
            says(&mut to, &agrees(&said)).await?;
            continue;
        }
        let _ = talk.ready().await;
        let (text, pictures) = content(&said["message"]["content"]);
        let begins = json!({"type": "system", "subtype": "init", "tools": [], "mcp_servers": []});
        says(&mut to, &begins).await?;
        says(
            &mut to,
            &event(&json!({"type": "message_start", "message": {"usage": {}}})),
        )
        .await?;
        let picture = Rc::new(Frame::new(vec![], 1, 1, 0.0));
        let (pictures, timing) = (vec![picture; pictures], StreamTiming::start());
        let mut pieces = talk.ask(&text, &pictures, &timing);
        let is_whole = loop {
            select! {
                piece = pieces.next() => match piece {
                    Some(Ok(piece)) => {
                        let delta = json!({"type": "text_delta", "text": piece});
                        let delta = json!({"type": "content_block_delta", "index": 0, "delta": delta});
                        says(&mut to, &event(&delta)).await?;
                    }
                    Some(Err(_)) | None => break true,
                },
                line = lines.next_line() => match line? {
                    // They have gone on, and nobody wants the rest.
                    Some(_) => break false,
                    None => return Ok(()),
                },
            }
        };
        drop(pieces);
        if is_whole {
            let ends = json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {}});
            says(&mut to, &event(&ends)).await?;
            says(&mut to, &event(&json!({"type": "message_stop"}))).await?;
        }
        let how = if is_whole { "success" } else { "error_during_execution" };
        says(
            &mut to,
            &json!({"type": "result", "subtype": how, "is_error": !is_whole, "result": ""}),
        )
        .await?;
    }
    Ok(())
}

/// The words of a message, and how many pictures it has.
fn content(content: &Value) -> (String, usize) {
    let parts = content.as_array().map_or(&[][..], |parts| parts);
    let texts = parts.iter().filter_map(|part| part["text"].as_str());
    let text = content.as_str().map(str::to_owned);
    let text = text.unwrap_or_else(|| texts.collect::<Vec<_>>().join("\n\n"));
    let pictures = parts.iter().filter(|part| part["type"] == "image");
    (text, pictures.count())
}

/// To whatever Dardo wants to know of the program itself.
fn agrees(asked: &Value) -> Value {
    let answer = json!({"subtype": "success", "request_id": asked["request_id"], "response": {}});
    json!({"type": "control_response", "response": answer})
}

fn event(event: &Value) -> Value {
    json!({"type": "stream_event", "event": event})
}

async fn says(to: &mut OwnedWriteHalf, line: &Value) -> io::Result<()> {
    to.write_all(format!("{line}\n").as_bytes()).await
}
