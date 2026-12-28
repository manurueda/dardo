//! The real program in a real terminal, on a computer where nobody was chosen yet.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

use dardo_console::typing::takes_a_server_of_their_own;

#[test]
#[ignore = "it needs a keyring that nobody uses: .github/keyring-linux.sh"]
fn a_server_of_their_own_is_taken_by_answering() {
    let program = Path::new(env!("CARGO_BIN_EXE_dardo-linux"));
    takes_a_server_of_their_own(program, |program, words| {
        let words = words.iter().map(|word| format!(" '{word}'"));
        let line = format!("'{}'{}", program.display(), words.collect::<String>());
        let mut script = Command::new("script");
        // It makes a terminal, and one that shows what is typed.
        script.args([
            "--quiet",
            "--return",
            "--echo",
            "always",
            "--command",
            &line,
            "/dev/null",
        ]);
        script
    });
}
