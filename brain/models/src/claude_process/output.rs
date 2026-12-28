//! What Claude Code writes, line by line. It is read as soon as it is there, also while
//! nobody waits for a line: what it says of the user's plan comes after the answer. That
//! is kept only while somebody wants to know it.

use dardo_kernel::LimitsNow;
use serde_json::{Value, from_slice};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::ChildStdout;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::limits::{Told, now};

/// Until it writes no more, also when nobody has the lines any more: nothing may hold up
/// one that was told to end.
pub fn lines(output: ChildStdout, limits: LimitsNow) -> UnboundedReceiver<Value> {
    let (lines, read) = unbounded_channel();
    let plan = limits.this_plan();
    tokio::spawn(async move {
        let (mut output, mut line, mut told) = (BufReader::new(output), vec![], Told::default());
        while output.read_until(b'\n', &mut line).await.is_ok_and(|n| n > 0) {
            if let Ok(said) = from_slice(&line) {
                // Later than that it is about an account that pays no more.
                let is_theirs = !plan.is_over();
                if !is_theirs || !limits.is_followed() {
                    told = Told::default();
                } else if let Some(known) = told.hears(&said, now()) {
                    limits.say(known);
                }
                // Whoever waits for the answer has the line only after that.
                if is_theirs && let Some(yes) = told.has_answered(&said) {
                    limits.answers(yes);
                }
                let _ = lines.send(said);
            }
            line.clear();
        }
    });
    read
}
