use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

const ENV: &str = "CORD_ISOLATED_TEST";
const TIMEOUT: Duration = Duration::from_secs(10);

/// Run `body` in a child process, so that a crash or a hang fails only the
/// calling test. `name` must be the name of the calling `#[test]` function.
pub fn isolated(name: &str, body: impl FnOnce()) {
    if std::env::var(ENV).as_deref() == Ok(name) {
        return body();
    }

    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture"])
        .env(ENV, name)
        .spawn()
        .unwrap();

    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "{name} failed in child: {status}");
            return;
        }
        if start.elapsed() > TIMEOUT {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{name} timed out after {TIMEOUT:?}");
        }
        sleep(Duration::from_millis(10));
    }
}
