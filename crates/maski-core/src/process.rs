//! Running other programs with a time limit and without ever going through a shell.
use crate::agents::Env;
use crate::error::{Error, Result};
use parking_lot::Mutex;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub struct Output {
    pub ok: bool,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

/// Finds a program on the injected PATH.
pub fn which(env: &Env, name: &str) -> Option<PathBuf> {
    let path = env.vars.get("PATH").or_else(|| env.vars.get("Path"))?;
    let names: Vec<String> =
        if cfg!(windows) { ["exe", "cmd", "bat"].map(|e| format!("{name}.{e}")).into() } else { vec![name.into()] };
    std::env::split_paths(path).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// A script that Windows hands to `cmd.exe`, which stops reading an argument at the first line break.
pub fn is_batch(program: &Path) -> bool {
    program.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
}

pub fn run(cmd: &mut Command, limit: Duration, cancel: Option<&AtomicBool>) -> Result<Output> {
    run_with(cmd, None, limit, cancel)
}

/// Output is read on separate threads, so a chatty program cannot block on a full pipe.
pub fn run_with(
    cmd: &mut Command,
    input: Option<String>,
    limit: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<Output> {
    let name = Path::new(cmd.get_program()).file_name().unwrap_or_default().to_string_lossy().to_string();
    #[cfg(unix)]
    {
        // Its own group, so children it started are stopped together with it.
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() });
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| Error::new("process.notStarted", format!("{name}: {e}")))?;
    if let Some((mut pipe, text)) = child.stdin.take().zip(input) {
        // Dropping the pipe at the end tells the program that nothing more is coming.
        std::thread::spawn(move || pipe.write_all(text.as_bytes()));
    }
    let out = collect(child.stdout.take().expect("piped"));
    let err = collect(child.stderr.take().expect("piped"));
    let start = Instant::now();
    let mut stopped = None;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if stopped.is_none() {
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                stopped = Some("process.cancelled");
            } else if start.elapsed() > limit {
                stopped = Some("process.timedOut");
            }
            if stopped.is_some() {
                kill(&mut child);
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    if let Some(code) = stopped {
        return Err(Error::new(code, name));
    }
    // The pipes stay open while a helper it left behind is running, so waiting for their end could take forever.
    // As long as text keeps arriving it is still the program's own output being read.
    let (mut quiet, mut seen) = (Instant::now(), 0);
    while !(out.is_finished() && err.is_finished()) && start.elapsed() < limit {
        let now = out.len() + err.len();
        if now != seen {
            (quiet, seen) = (Instant::now(), now);
        } else if quiet.elapsed() > Duration::from_millis(400) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let stdout = out.take();
    let stderr = String::from_utf8_lossy(&err.take()).trim().to_string();
    Ok(Output { ok: status.success(), stdout, stderr })
}

/// What a pipe has delivered so far, read on its own thread.
struct Collected {
    bytes: Arc<Mutex<Vec<u8>>>,
    reader: std::thread::JoinHandle<()>,
}

impl Collected {
    fn is_finished(&self) -> bool {
        self.reader.is_finished()
    }

    fn len(&self) -> usize {
        self.bytes.lock().len()
    }

    fn take(&self) -> Vec<u8> {
        std::mem::take(&mut *self.bytes.lock())
    }
}

fn collect(mut pipe: impl Read + Send + 'static) -> Collected {
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let into = bytes.clone();
    let reader = std::thread::spawn(move || {
        let mut part = [0u8; 16 * 1024];
        while let Ok(n @ 1..) = pipe.read(&mut part) {
            into.lock().extend_from_slice(&part[..n]);
        }
    });
    Collected { bytes, reader }
}

fn kill(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("/bin/kill").args(["-KILL", "--", &format!("-{}", child.id())]).status();
    }
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).status();
    }
    let _ = child.kill();
}

/// Apps started from Finder get a bare PATH, so agents installed by a shell profile are invisible.
/// Asks the login shell once for the real one, and for the variables that move agent folders.
pub fn login_path(env: &mut Env) {
    if cfg!(windows) {
        return;
    }
    let shell = env.vars.get("SHELL").cloned().unwrap_or_else(|| "/bin/zsh".into());
    let mut cmd = Command::new(shell);
    cmd.args(["-ilc", "printf '\\0__maski__\\0'; /usr/bin/env -0"]);
    let told = run(&mut cmd, Duration::from_secs(4), None).map(|o| login_vars(&o.stdout)).unwrap_or_default();
    let mut asked = None;
    for (k, v) in told {
        if k == "PATH" {
            asked = Some(v);
        } else if crate::agents::MOVED.iter().any(|(_, var)| *var == k) {
            env.vars.entry(k).or_insert(v);
        }
    }
    let mut parts: Vec<PathBuf> =
        std::env::split_paths(&asked.unwrap_or_else(|| env.vars.get("PATH").cloned().unwrap_or_default())).collect();
    for extra in [".local/bin", ".bun/bin", ".cargo/bin", ".npm-global/bin", ".opencode/bin", ".grok/bin"] {
        parts.push(env.home.join(extra));
    }
    parts.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from));
    let mut seen = std::collections::HashSet::new();
    parts.retain(|p| seen.insert(p.clone()));
    if let Ok(joined) = std::env::join_paths(parts) {
        env.vars.insert("PATH".into(), joined.to_string_lossy().into());
    }
}

/// Profiles may print anything before the mark; after it come `NAME=value` pairs ending in a zero byte.
fn login_vars(out: &[u8]) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(out);
    let Some((_, vars)) = text.rsplit_once("\0__maski__\0") else { return Vec::new() };
    vars.split('\0').filter_map(|v| v.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_hangs_is_stopped_with_its_children() {
        let start = Instant::now();
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "sleep 30 & sleep 30"]);
        assert_eq!(run(&mut c, Duration::from_millis(200), None).err().unwrap().code, "process.timedOut");
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_helper_left_running_does_not_hold_the_result() {
        let start = Instant::now();
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "echo done; sleep 30 & exit 0"]);
        assert_eq!(run(&mut c, Duration::from_secs(10), None).unwrap().stdout, b"done\n");
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn a_noisy_profile_does_not_hide_the_variables() {
        let vars = login_vars(b"Welcome back!\n\0__maski__\0PATH=/a:/b c\0NOTE=two\nlines\0EMPTY=\0");
        let own = |k: &str, v: &str| (k.to_string(), v.to_string());
        assert_eq!(vars, [own("PATH", "/a:/b c"), own("NOTE", "two\nlines"), own("EMPTY", "")]);
        assert!(login_vars(b"no mark").is_empty());
    }

    #[test]
    fn large_output_does_not_block() {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", "head -c 3000000 /dev/zero; echo oops >&2; exit 3"]);
        let o = run(&mut c, Duration::from_secs(20), None).unwrap();
        assert_eq!((o.ok, o.stdout.len(), o.stderr.as_str()), (false, 3_000_000, "oops"));
    }
}
