//! SATURN 2026-12-20 wave C1 blockers: secret input without echo (PTY), private board temp files,
//! timeout escalation to SIGKILL for the adaptor group, and board-copy resend after toWorkers=false.
use std::fs;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_sidekick");
const FAKE_BIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/compat/fake-bin");

struct Home(PathBuf);

impl Home {
    fn new(tag: &str) -> Home {
        let t = std::env::temp_dir().join(format!("sk-c1-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        fs::create_dir_all(t.join("data/proj")).unwrap();
        fs::create_dir_all(t.join("home")).unwrap();
        fs::create_dir_all(t.join("remote")).unwrap();
        fs::create_dir_all(t.join("tg")).unwrap();
        fs::create_dir_all(t.join("userhome")).unwrap();
        let t = fs::canonicalize(&t).unwrap();
        let h = Home(t);
        h.config(r#"{"version":1,"role":"host","dataRoot":"DATA","queue":{"waitMinutes":0},"workers":[{"name":"w1","lan":"w1","maxJobs":1}]}"#);
        fs::create_dir_all(h.0.join("home/state/switch")).unwrap();
        fs::write(h.0.join("home/state/switch/w1"), "off\nmanual\n").unwrap();
        h
    }

    fn config(&self, body: &str) {
        let data = self.0.join("data").display().to_string();
        fs::write(self.0.join("home/config.json"), body.replace("DATA", &data)).unwrap();
    }

    fn sk(&self, args: &[&str]) -> Command {
        let mut c = Command::new(BIN);
        c.args(args)
            .current_dir(self.0.join("data/proj"))
            .env("SIDEKICK_HOME", self.0.join("home"))
            .env("HOME", self.0.join("userhome"))
            .env("FAKE_ROOT", self.0.join("remote"))
            .env("FAKE_TG", self.0.join("tg"))
            .env(
                "SIDEKICK_QUOTA_API_OPENROUTER",
                "https://openrouter.invalid",
            )
            .env("SIDEKICK_TELEGRAM_API", "https://telegram.invalid")
            .env(
                "PATH",
                format!("{FAKE_BIN}:{}", std::env::var("PATH").unwrap()),
            )
            .stdin(Stdio::null());
        c
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wait_timeout(child: &mut Child, what: &str, d: Duration) -> std::process::ExitStatus {
    let end = Instant::now() + d;
    loop {
        if let Some(st) = child.try_wait().unwrap() {
            return st;
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{what}: still running after {d:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

// ---------------------------------------------------------------------------------------------
// 1. Secret input on a PTY: no echo, one line is enough (no EOF wait).

struct Pty {
    master: fs::File,
    child: Child,
    out: Vec<u8>,
}

impl Pty {
    fn spawn(h: &Home, args: &[&str]) -> Pty {
        let mut master: libc::c_int = -1;
        let mut slave: libc::c_int = -1;
        // SAFETY: openpty fills both descriptors; null name/termp/winp are allowed.
        let rc = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert_eq!(rc, 0, "openpty: {}", std::io::Error::last_os_error());
        let mk = |fd: libc::c_int| -> Stdio {
            // SAFETY: dup a valid slave descriptor for the child stdio.
            let d = unsafe { libc::dup(fd) };
            assert!(d >= 0);
            // SAFETY: d is a fresh duplicate owned by this Stdio.
            unsafe { Stdio::from_raw_fd(d) }
        };
        let mut c = h.sk(args);
        c.stdin(mk(slave)).stdout(mk(slave)).stderr(mk(slave));
        let child = c.spawn().unwrap();
        // SAFETY: parent no longer needs the slave; child owns its dups.
        unsafe {
            libc::close(slave);
        }
        // SAFETY: master came from openpty and is owned by this File.
        let master = unsafe { fs::File::from_raw_fd(master) };
        Pty {
            master,
            child,
            out: Vec::new(),
        }
    }

    fn drain(&mut self, timeout_ms: i32) {
        let fd = self.master.as_raw_fd();
        let mut wait = timeout_ms;
        loop {
            let mut pfd = libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid pollfd on the pty master.
            let r = unsafe { libc::poll(&mut pfd, 1, wait) };
            if r <= 0 {
                break;
            }
            let mut buf = [0u8; 1024];
            // SAFETY: reads into a valid stack buffer from the pty master.
            let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            self.out.extend_from_slice(&buf[..n as usize]);
            wait = 0;
        }
    }

    fn wait_for(&mut self, needle: &str, d: Duration) {
        let end = Instant::now() + d;
        while Instant::now() < end {
            self.drain(20);
            if String::from_utf8_lossy(&self.out).contains(needle) {
                return;
            }
        }
        panic!(
            "no {needle:?} on pty; got {:?}",
            String::from_utf8_lossy(&self.out)
        );
    }

    fn send_line(&mut self, line: &str) {
        self.master.write_all(line.as_bytes()).unwrap();
        self.master.write_all(b"\n").unwrap();
        self.master.flush().unwrap();
    }

    fn finish(mut self, token: &str) -> String {
        let end = Instant::now() + Duration::from_secs(5);
        let status = loop {
            self.drain(20);
            if let Some(st) = self.child.try_wait().unwrap() {
                break st;
            }
            if Instant::now() >= end {
                let _ = self.child.kill();
                let _ = self.child.wait();
                panic!(
                    "secret reader waited for EOF: {:?}",
                    String::from_utf8_lossy(&self.out)
                );
            }
        };
        self.drain(20);
        let text = String::from_utf8_lossy(&self.out).into_owned();
        assert!(status.success(), "exit {status:?}, output {text:?}");
        assert!(
            !text.contains(token),
            "secret echoed on the terminal: {text:?}"
        );
        text
    }
}

fn pty_secret_ok(h: &Home, args: &[&str], prompt: &str, secret: &str) -> String {
    let mut p = Pty::spawn(h, args);
    p.wait_for(prompt, Duration::from_secs(5));
    p.send_line(secret);
    p.finish(secret)
}

#[test]
fn telegram_set_hides_token_on_tty_and_stops_after_one_line() {
    let h = Home::new("pty-tg");
    let out = pty_secret_ok(
        &h,
        &["telegram", "set"],
        "Bot token from @BotFather: ",
        "123:good",
    );
    assert!(
        out.contains("saved. Send any message to @fake_bot"),
        "{out:?}"
    );
    let kc = fs::read_dir(h.0.join("tg/kc"))
        .unwrap()
        .filter_map(Result::ok)
        .find(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("io.github.sidekick.")
        })
        .map(|e| fs::read_to_string(e.path()).unwrap())
        .unwrap_or_default();
    assert_eq!(kc, "123:good");
}

#[test]
fn quota_set_openrouter_hides_key_on_tty_and_stops_after_one_line() {
    let h = Home::new("pty-quota");
    fs::create_dir_all(h.0.join("remote/quota")).unwrap();
    fs::write(
        h.0.join("remote/quota/openrouter.json"),
        r#"{"data":{"label":"test"}}"#,
    )
    .unwrap();
    let key = "sk-or-v1-SECRET0123456789abcdef";
    let out = pty_secret_ok(
        &h,
        &["quota", "set", "openrouter"],
        "OpenRouter API key: ",
        key,
    );
    assert!(out.contains("saved. OpenRouter shows up"), "{out:?}");
    let kc = fs::read_to_string(h.0.join("tg/kc/io.github.sidekick.openrouter-api-key")).unwrap();
    assert_eq!(kc, key);
}

// ---------------------------------------------------------------------------------------------
// 1b. Secret reader: a signal after ECHO is off but before read ends promptly and restores ECHO.

fn full_pipe() -> (fs::File, fs::File) {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: fds is a valid two-element array for pipe.
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    // SAFETY: fds[0] is a fresh descriptor owned by this File.
    let read = unsafe { fs::File::from_raw_fd(fds[0]) };
    // SAFETY: fds[1] is a fresh descriptor owned by this File.
    let write = unsafe { fs::File::from_raw_fd(fds[1]) };
    let wfd = write.as_raw_fd();
    // SAFETY: fcntl reads the flags of a valid descriptor.
    let flags = unsafe { libc::fcntl(wfd, libc::F_GETFL) };
    assert!(flags >= 0);
    // SAFETY: fcntl sets O_NONBLOCK on a valid descriptor; flags are restored at the end.
    let rc = unsafe { libc::fcntl(wfd, libc::F_SETFL, flags | libc::O_NONBLOCK) };
    assert_eq!(rc, 0);
    let chunk = [b'x'; 4096];
    loop {
        // SAFETY: writes a valid buffer to the pipe until it is full.
        let n = unsafe { libc::write(wfd, chunk.as_ptr().cast(), chunk.len()) };
        if n <= 0 {
            break;
        }
    }
    // SAFETY: restore blocking mode so the child blocks writing its prompt to the full pipe.
    assert_eq!(unsafe { libc::fcntl(wfd, libc::F_SETFL, flags) }, 0);
    (read, write)
}

struct SecretTty {
    _master: fs::File,
    slave: fs::File,
    child: Child,
}

impl SecretTty {
    fn spawn(h: &Home, args: &[&str], stderr: Stdio) -> SecretTty {
        let mut master: libc::c_int = -1;
        let mut slave: libc::c_int = -1;
        // SAFETY: openpty fills both descriptors; null name/termp/winp are allowed.
        let rc = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert_eq!(rc, 0, "openpty: {}", std::io::Error::last_os_error());
        // SAFETY: dup a valid slave descriptor for the child's stdin.
        let stdin = unsafe { libc::dup(slave) };
        assert!(stdin >= 0);
        let mut c = h.sk(args);
        // SAFETY: stdin is a fresh duplicate owned by this Stdio.
        c.stdin(unsafe { Stdio::from_raw_fd(stdin) })
            .stdout(Stdio::null())
            .stderr(stderr);
        let child = c.spawn().unwrap();
        SecretTty {
            // SAFETY: master came from openpty and is owned by this File.
            _master: unsafe { fs::File::from_raw_fd(master) },
            // SAFETY: slave came from openpty and is owned by this File.
            slave: unsafe { fs::File::from_raw_fd(slave) },
            child,
        }
    }

    fn echo_on(&self) -> bool {
        // SAFETY: zeroed termios is a valid POD value for tcgetattr.
        let mut t: libc::termios = unsafe { std::mem::zeroed() };
        // SAFETY: t is a valid out pointer for tcgetattr on the slave tty.
        let rc = unsafe { libc::tcgetattr(self.slave.as_raw_fd(), &mut t) };
        rc == 0 && (t.c_lflag & libc::ECHO) != 0
    }

    fn wait_echo_off(&self, d: Duration) {
        let end = Instant::now() + d;
        loop {
            if !self.echo_on() {
                return;
            }
            if Instant::now() >= end {
                panic!("ECHO never turned off");
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

fn secret_signal(sig: libc::c_int, tag: &str) {
    let h = Home::new(tag);
    let (stderr_read, stderr_write) = full_pipe();
    let mut tty = SecretTty::spawn(&h, &["telegram", "set"], Stdio::from(stderr_write));
    tty.wait_echo_off(Duration::from_secs(5));
    let sent = Instant::now();
    // SAFETY: signals the child process we spawned; no memory is touched.
    assert_eq!(unsafe { libc::kill(tty.child.id() as libc::pid_t, sig) }, 0);
    let st = wait_timeout(
        &mut tty.child,
        "secret reader signal",
        Duration::from_secs(1),
    );
    assert_eq!(st.signal(), Some(sig), "status {st:?}");
    assert!(
        sent.elapsed() <= Duration::from_secs(1),
        "took {:?}",
        sent.elapsed()
    );
    assert!(tty.echo_on(), "ECHO still off after signal {sig}");
    drop(stderr_read);
}

#[test]
fn secret_reader_sigterm_before_read_exits_and_restores_echo() {
    secret_signal(libc::SIGTERM, "sigterm-secret");
}

#[test]
fn secret_reader_sigint_before_read_exits_and_restores_echo() {
    secret_signal(libc::SIGINT, "sigint-secret");
}

// ---------------------------------------------------------------------------------------------
// 2 + 3. Board adaptor temp dir/files and timeout kill escalation.

fn site_orca(h: &Home, script: &str) -> PathBuf {
    let bin = h.0.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let orca = bin.join("orca");
    fs::write(&orca, script).unwrap();
    fs::set_permissions(&orca, fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

fn board_cmd(h: &Home, bin: &Path, tmp: &Path, pidfile: &Path) -> Command {
    let mut c = h.sk(&["board", "--json"]);
    c.env("TMPDIR", tmp)
        .env("ORCA_PID", pidfile)
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", bin.display()),
        )
        .env("SIDEKICK_BOARD_TIMEOUT", "3")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}

#[test]
fn board_tmp_dir_is_0700_and_outputs_0600_while_adaptor_slows() {
    let h = Home::new("board-tmp");
    let bin = site_orca(&h, "#!/bin/sh\necho $$ > \"$ORCA_PID\"\nsleep 30\n");
    let tmp = h.0.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let mut child = board_cmd(&h, &bin, &tmp, &h.0.join("orca.pid"))
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(4);
    let mut seen = None;
    while Instant::now() < end {
        if let Ok(entries) = fs::read_dir(&tmp) {
            for e in entries.flatten() {
                let p = e.path();
                if !p
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("sidekick-board-")
                {
                    continue;
                }
                if let Ok(md) = fs::symlink_metadata(&p)
                    && md.is_dir()
                {
                    let dmode = md.permissions().mode() & 0o777;
                    let mut files = vec![];
                    if let Ok(inner) = fs::read_dir(&p) {
                        for f in inner.flatten() {
                            if let Ok(fm) = fs::symlink_metadata(f.path())
                                && fm.is_file()
                            {
                                files.push((f.path(), fm.permissions().mode() & 0o777));
                            }
                        }
                    }
                    if !files.is_empty() {
                        seen = Some((p.clone(), dmode, files));
                        break;
                    }
                }
            }
        }
        if seen.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let (dir, dmode, files) = seen.expect("board temp dir with adaptor output files not found");
    assert_eq!(dmode, 0o700, "temp dir {} mode {:o}", dir.display(), dmode);
    for (p, mode) in &files {
        assert_eq!(*mode, 0o600, "temp file {} mode {:o}", p.display(), mode);
    }
    let _ = wait_timeout(&mut child, "board", Duration::from_secs(5));
    let left: Vec<_> = fs::read_dir(&tmp).unwrap().flatten().collect();
    assert!(left.is_empty(), "temp dir not cleaned up");
}

#[test]
fn board_timeout_sigkills_term_ignoring_adaptor_group() {
    let h = Home::new("board-kill");
    let pidfile = h.0.join("orca.pid");
    let script = "#!/bin/sh\necho $$ > \"$ORCA_PID\"\ntrap '' TERM\nexec sleep 30\n";
    let bin = site_orca(&h, script);
    let tmp = h.0.join("tmp");
    fs::create_dir_all(&tmp).unwrap();
    let started = Instant::now();
    let mut child = board_cmd(&h, &bin, &tmp, &pidfile).spawn().unwrap();
    // Wait for the fake orca to write its pid before the adaptor timeout can kill it; a
    // redirection creates the file before the line is written, so parse until it is complete.
    let until = started + Duration::from_millis(2500);
    let pid: i32 = loop {
        if let Ok(text) = fs::read_to_string(&pidfile)
            && let Ok(pid) = text.trim().parse::<i32>()
        {
            break pid;
        }
        assert!(
            child.try_wait().unwrap().is_none(),
            "board exited before the adaptor timeout"
        );
        assert!(
            Instant::now() < until,
            "fake orca never wrote {} before the timeout",
            pidfile.display()
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(
        child.try_wait().unwrap().is_none(),
        "board finished before its timeout killed the adaptor"
    );
    // SAFETY: kill(pid, 0) only checks whether the process exists.
    let alive = unsafe { libc::kill(pid, 0) };
    assert_eq!(
        alive, 0,
        "adaptor child {pid} not running before the timeout"
    );
    let _ = wait_timeout(&mut child, "board", Duration::from_secs(5));
    assert!(
        started.elapsed() >= Duration::from_millis(2500),
        "board returned after {:?}, expected the 3 s timeout",
        started.elapsed()
    );
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        // SAFETY: kill(pid, 0) only checks whether the process exists.
        let alive = unsafe { libc::kill(pid, 0) } == 0;
        if !alive {
            break;
        }
        if Instant::now() >= end {
            // SAFETY: cleanup a dummy process this test started.
            unsafe {
                libc::kill(pid, libc::SIGKILL);
            }
            panic!("adaptor child {pid} still alive after board returned");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

// ---------------------------------------------------------------------------------------------
// 4. Board copy resend: true -> false -> true with unchanged content.

#[test]
fn status_resends_board_copy_after_to_workers_false() {
    let h = Home::new("board-resend");
    let cfg = |on: bool| {
        format!(
            r#"{{"version":1,"role":"host","dataRoot":"{}","queue":{{"waitMinutes":0}},"board":{{"toWorkers":{on}}},"workers":[{{"name":"w1","lan":"w1","maxJobs":1}}]}}"#,
            h.0.join("data").display()
        )
    };
    let st = h.0.join("home/state");
    fs::create_dir_all(&st).unwrap();
    let _ = fs::remove_file(st.join("switch/w1"));
    let copy = r#"{"readOnly":true,"cards":[]}"#;
    fs::write(st.join("board-worker.json"), copy).unwrap();
    let remote = h.0.join("remote/w1/.sidekick/board.json");
    let mark = st.join("board-sent/w1");

    h.config(&cfg(true));
    let ok = |args: &[&str]| {
        let o = h
            .sk(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    };
    ok(&["status", "--json"]);
    assert_eq!(fs::read_to_string(&remote).unwrap(), copy);
    assert!(mark.exists(), "sent mark missing after first push");

    h.config(&cfg(false));
    ok(&["status", "--json"]);
    assert!(
        !remote.exists(),
        "worker copy not removed when toWorkers=false"
    );
    assert!(!mark.exists(), "sent mark survived toWorkers=false");

    h.config(&cfg(true));
    ok(&["status", "--json"]);
    assert_eq!(
        fs::read_to_string(&remote).unwrap(),
        copy,
        "board copy not resent"
    );
    assert!(mark.exists());
}
