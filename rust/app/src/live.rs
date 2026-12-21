//! Streaming CLI output for the Tools page (`LiveRun` in Model.swift): stdout and stderr chunks
//! go to a callback as they arrive; Cancel sends SIGTERM to the child.
use crate::model::Paths;
use crate::strings::t;
use std::io::Read;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// A cancel token shared with the thread that runs the CLI (S5: Cancel button).
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn new() -> Cancel {
        Cancel(Arc::new(AtomicBool::new(false)))
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Live state of one run (Swift `LiveRun`): the log, whether it is running, and the exit code.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveRun {
    pub log: String,
    pub running: bool,
    pub exit: Option<i32>,
}

impl LiveRun {
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs the CLI with `args`, appends every stdout/stderr chunk to `log` and passes it to
    /// `on_chunk`. `cancel` sends SIGTERM to the child. Returns the exit code (-1 when the CLI is
    /// missing or fails to start; the signal number when killed by a signal, as Swift).
    pub fn run(
        &mut self,
        paths: &Paths,
        args: &[&str],
        cancel: &Cancel,
        mut on_chunk: impl FnMut(&str),
    ) -> i32 {
        self.log.clear();
        self.exit = None;
        self.running = true;
        let code = run_cli_streaming(paths, args, cancel, &mut |chunk| {
            self.log.push_str(chunk);
            on_chunk(chunk);
        });
        self.exit = Some(code);
        self.running = false;
        code
    }

    /// Demo (Swift `LiveRun.demo`): one line at a time with `step` between lines (400 ms in the app).
    pub fn demo(
        &mut self,
        lines: &[String],
        step: Duration,
        cancel: &Cancel,
        mut on_chunk: impl FnMut(&str),
    ) -> i32 {
        self.log.clear();
        self.exit = None;
        self.running = true;
        for l in lines {
            if cancel.cancelled() {
                break;
            }
            if !step.is_zero() {
                std::thread::sleep(step);
            }
            let chunk = format!("{l}\n");
            self.log.push_str(&chunk);
            on_chunk(&chunk);
        }
        self.exit = Some(0);
        self.running = false;
        0
    }
}

/// Runs the CLI with stdout and stderr merged into one stream of chunks; polls `cancel` (SIGTERM)
/// and the child every 20 ms. Returns the exit code (Swift `terminationStatus` for a signal).
pub fn run_cli_streaming(
    paths: &Paths,
    args: &[&str],
    cancel: &Cancel,
    on_chunk: &mut dyn FnMut(&str),
) -> i32 {
    let Some(exe) = paths.cli.as_deref() else {
        on_chunk(&t("The sidekick CLI was not found."));
        return -1;
    };
    let mut child = match Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            on_chunk(&e.to_string());
            return -1;
        }
    };
    let (tx, rx) = mpsc::channel::<String>();
    let reader = |pipe: Option<Box<dyn Read + Send>>, tx: mpsc::Sender<String>| {
        std::thread::spawn(move || {
            let Some(mut p) = pipe else { return };
            let mut buf = [0u8; 4096];
            loop {
                match p.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let s = String::from_utf8_lossy(&buf[..n]).into_owned();
                        if tx.send(s).is_err() {
                            break;
                        }
                    }
                }
            }
        })
    };
    let _out = reader(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        tx.clone(),
    );
    let _err = reader(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        tx.clone(),
    );
    drop(tx);
    let pid = child.id() as i32;
    let mut signalled = false;
    let status = loop {
        while let Ok(chunk) = rx.try_recv() {
            on_chunk(&chunk);
        }
        if !signalled && cancel.cancelled() {
            signalled = true;
            // SAFETY: kill(pid, SIGTERM) signals the child we spawned; ESRCH is harmless.
            unsafe {
                libc::kill(pid, libc::SIGTERM);
            }
        }
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {}
            Err(_) => break None,
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // Give the readers a moment to flush what was written before the child exited; a lingering
    // grandchild holding the pipes must not block the caller.
    let until = Instant::now() + Duration::from_millis(100);
    loop {
        match rx.recv_timeout(Duration::from_millis(10)) {
            Ok(chunk) => on_chunk(&chunk),
            Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < until => {}
            Err(_) => break,
        }
    }
    match status {
        Some(st) => st.code().unwrap_or_else(|| st.signal().unwrap_or(0)),
        None => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    fn setup(name: &str, script: &str) -> (PathBuf, Paths) {
        let base = std::env::temp_dir().join(format!("sk-live-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let home = base.join("home");
        let user = base.join("user");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&user).unwrap();
        let cli = base.join("sidekick");
        fs::write(&cli, script).unwrap();
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
        let mut p = Paths::new(
            Some(home.into_os_string()),
            None,
            Path::new("/nonexistent"),
            Path::new("/nonexistent"),
        );
        p.cli = Some(cli);
        (base, p)
    }

    #[test]
    fn run_streams_stdout_and_stderr_for_tools_sync() {
        let (base, p) = setup(
            "stream",
            "#!/bin/sh\necho \"out:$*\"\necho \"err line\" >&2\necho done\n",
        );
        let cancel = Cancel::new();
        let mut live = LiveRun::new();
        let mut chunks = String::new();
        let code = live.run(&p, &["tools", "sync", "macbook"], &cancel, |c| {
            chunks.push_str(c)
        });
        assert_eq!(code, 0);
        assert_eq!(live.exit, Some(0));
        assert!(!live.running);
        assert_eq!(live.log, chunks);
        assert!(live.log.contains("out:tools sync macbook"), "{}", live.log);
        assert!(live.log.contains("err line"), "{}", live.log);
        assert!(live.log.contains("done"), "{}", live.log);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn run_cancel_sends_sigterm_and_reports_exit_code() {
        let (base, p) = setup(
            "cancel",
            "#!/bin/sh\ntrap 'echo term; exit 130' TERM\necho started\nwhile :; do sleep 0.05; done\n",
        );
        let cancel = Cancel::new();
        let log = Arc::new(Mutex::new(String::new()));
        let log2 = log.clone();
        let c2 = cancel.clone();
        let p2 = p.clone();
        let handle = std::thread::spawn(move || {
            let mut live = LiveRun::new();
            let code = live.run(&p2, &["tools", "sync", "macbook"], &c2, |c| {
                log2.lock().unwrap().push_str(c);
            });
            (code, live)
        });
        let until = Instant::now() + Duration::from_secs(3);
        while !log.lock().unwrap().contains("started") && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(log.lock().unwrap().contains("started"));
        cancel.cancel();
        let (code, live) = handle.join().unwrap();
        assert_eq!(code, 130);
        assert_eq!(live.exit, Some(130));
        assert!(live.log.contains("term"), "{}", live.log);
        assert!(!live.running);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn run_missing_cli_and_demo_lines() {
        let (base, mut p) = setup("missing", "#!/bin/sh\n");
        p.cli = None;
        let cancel = Cancel::new();
        let mut live = LiveRun::new();
        let code = live.run(&p, &["tools", "sync", "x"], &cancel, |_| {});
        assert_eq!(code, -1);
        assert_eq!(live.log, t("The sidekick CLI was not found."));

        let lines: Vec<String> = ["macbook", "==> Fetching ffmpeg"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut seen = String::new();
        let code = live.demo(&lines, Duration::ZERO, &cancel, |c| seen.push_str(c));
        assert_eq!(code, 0);
        assert_eq!(live.log, "macbook\n==> Fetching ffmpeg\n");
        assert_eq!(seen, live.log);
        assert_eq!(live.exit, Some(0));
        let _ = fs::remove_dir_all(&base);
    }
}
