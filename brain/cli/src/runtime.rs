//! What the commands that wait for something run on: one thread, until their
//! work is over or somebody ends the program.

use std::io;

use dardo_kernel::job::unless;
use tokio::runtime::{Builder, LocalOptions};
use tokio::signal;

/// `None`: somebody ended it. What the work left in files or other programs
/// is gone by then.
pub fn run<T>(work: impl Future<Output = T>) -> io::Result<Option<T>> {
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build_local(LocalOptions::default())?;
    let done = runtime.block_on(unless(told_to_stop(), work));
    // A blocking call may go on for a while, and nobody needs it now.
    runtime.shutdown_background();
    Ok(done.ok())
}

async fn told_to_stop() {
    #[cfg(unix)]
    let ended = signal::unix::signal(signal::unix::SignalKind::terminate());
    // Somebody closed the window it runs in. Windows gives it five seconds then.
    #[cfg(windows)]
    let ended = signal::windows::ctrl_close();
    match ended {
        Ok(mut ended) => drop(unless(ended.recv(), signal::ctrl_c()).await),
        Err(_) => drop(signal::ctrl_c().await),
    }
}
