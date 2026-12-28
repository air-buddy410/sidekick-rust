//! `sidekick clean run <worker>` through the tests/compat fakes: paths with spaces, paths born between two dry runs,
//! old run folders (and what a job writes into one meanwhile), and a failed automatic cleanup that shows up in `health`.
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fake_bin() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compat/fake-bin")
}

/// A temp home with one worker `w1`, whose HOME is `<tmp>/remote/w1`; removed on drop.
struct Home(PathBuf);

impl Home {
    fn new(tag: &str) -> Home {
        let t = std::env::temp_dir().join(format!("sk-clean-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&t);
        for d in [
            "data/proj",
            "home/state",
            "remote/w1/.fm",
            "remote/w1/.config/mole",
        ] {
            fs::create_dir_all(t.join(d)).unwrap();
        }
        let h = Home(fs::canonicalize(&t).unwrap());
        h.conf("");
        fs::write(h.w1(".config/mole/whitelist"), "").unwrap();
        h.list(".fm/list", &["Library/Caches/z"]);
        // the fake Mole; each dry run then moves the first line of ~/.fm/next to the list, as a temp folder born
        // between two dry runs
        h.bin(
            "mo",
            &format!(
                "#!/bin/bash\n'{}/mo' \"$@\"; r=$?\n[ \"$*\" = 'clean --dry-run' ] && [ -s ~/.fm/next ] && \
                 {{ head -1 ~/.fm/next >> ~/.fm/list; sed -i '' 1d ~/.fm/next; }}\nexit $r\n",
                fake_bin().display()
            ),
        );
        h
    }

    /// config.json with the worker `w1`, plus `more` (`,"key":value`).
    fn conf(&self, more: &str) {
        fs::write(
            self.0.join("home/config.json"),
            format!(
                r#"{{"version":1,"role":"host","dataRoot":"{}"{more},"workers":[{{"name":"w1","lan":"w1"}}]}}"#,
                self.0.join("data").display()
            ),
        )
        .unwrap();
    }

    /// A program ahead of the fakes and the real ones on PATH.
    fn bin(&self, name: &str, script: &str) {
        let f = self.0.join("bin").join(name);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(&f, script).unwrap();
        fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn w1(&self, p: &str) -> PathBuf {
        self.0.join("remote/w1").join(p)
    }

    /// Lines of a fake Mole list: `paths` under the worker's HOME, 1 KB each.
    fn list(&self, f: &str, paths: &[&str]) {
        let l: String = paths
            .iter()
            .map(|p| format!("{}  # 1KB\n", self.w1(p).display()))
            .collect();
        fs::write(self.w1(f), l).unwrap();
    }

    fn sk(&self, args: &[&str]) -> Output {
        self.sk_in("proj", args)
    }

    /// `sidekick` run from the project folder `proj`.
    fn sk_in(&self, proj: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_sidekick"))
            .args(args)
            .current_dir(self.0.join("data").join(proj))
            .env("SIDEKICK_HOME", self.0.join("home"))
            .env("FAKE_ROOT", self.0.join("remote"))
            .env(
                "PATH",
                format!(
                    "{}:{}:{}",
                    self.0.join("bin").display(),
                    fake_bin().display(),
                    std::env::var("PATH").unwrap()
                ),
            )
            .output()
            .unwrap()
    }

    fn last(&self) -> Value {
        let f = self.0.join("home/state/clean/w1.json");
        serde_json::from_str::<Value>(&fs::read_to_string(f).unwrap()).unwrap()["last"].clone()
    }

    fn cleaned(&self) -> bool {
        self.w1(".fm/log").exists()
    }

    /// `health` warns that a cleanup failed.
    fn warns(&self) -> bool {
        let o = self.sk(&["health", "w1", "--json"]);
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        let w = v["workers"][0]["warn"].as_array().unwrap();
        w.contains(&"clean".into())
    }

    /// The run folders that hold `name`, whatever they are called now.
    fn holding(&self, name: &str) -> usize {
        let d = fs::read_dir(self.w1(".sidekick/work")).unwrap();
        d.flatten().filter(|e| e.path().join(name).exists()).count()
    }

    /// Every run folder, dated 2020.
    fn age_slots(&self) -> Vec<PathBuf> {
        let d = fs::read_dir(self.w1(".sidekick/work")).unwrap();
        d.flatten().map(|e| e.path()).inspect(|p| age(p)).collect()
    }

    /// `du` first runs `job` (sh, `$d` = the folder it measures): what happens while a run folder is being removed.
    fn during_du(&self, job: &str) {
        self.bin(
            "du",
            &format!("#!/bin/sh\nfor d; do :; done\n{job}\nexec /usr/bin/du \"$@\"\n"),
        );
    }

    /// A run folder holding `inside`, last changed in 2020 when `old`.
    fn slot(&self, name: &str, inside: &[&str], old: bool) -> PathBuf {
        let d = self.w1(".sidekick/work").join(name);
        fs::create_dir_all(&d).unwrap();
        for i in inside {
            fs::create_dir_all(d.join(i)).unwrap();
            fs::write(d.join(i).join("f"), "x").unwrap();
        }
        if old {
            age(&d);
        }
        d
    }

    fn pid(&self, name: &str, pid: u32) -> PathBuf {
        let f = self.w1(".sidekick/work").join(format!("{name}.pid"));
        fs::write(&f, format!("{pid}\n")).unwrap();
        f
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Dates `p` 2020.
fn age(p: &Path) {
    let t = Command::new("touch")
        .args(["-t", "202001010000"])
        .arg(p)
        .status();
    assert!(t.unwrap().success());
}

fn dead_pid() -> u32 {
    let mut c = Command::new("true").spawn().unwrap();
    c.wait().unwrap();
    c.id()
}

#[test]
fn a_path_with_spaces_is_protected_whole() {
    let h = Home::new("space");
    h.list(".fm/list", &["Library/Caches/z", "My Project/a b/out"]);
    let o = h.sk(&["clean", "run", "w1"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let w = fs::read_to_string(h.w1(".config/mole/whitelist")).unwrap();
    let p = h.w1("My Project/a b/out").display().to_string();
    assert!(w.lines().any(|l| l == p), "{w}");
    assert!(h.cleaned());
}

#[test]
fn paths_born_between_dry_runs_are_protected_up_to_three_times() {
    let h = Home::new("born");
    h.list(".fm/list", &["p0"]);
    h.list(".fm/next", &["p1", "p2"]);
    let o = h.sk(&["clean", "run", "w1"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(h.cleaned());

    let h = Home::new("born4");
    h.list(".fm/list", &["p0"]);
    h.list(".fm/next", &["p1", "p2", "p3", "p4"]);
    let o = h.sk(&["clean", "run", "w1"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("still listed after protecting"));
    assert!(!h.cleaned(), "Mole must not run");
}

#[test]
fn old_run_folders_go_and_everything_in_doubt_stays() {
    let h = Home::new("work");
    let gone = [
        h.slot("old", &["node_modules"], true),
        h.slot("empty", &[], true),
        // renamed by a cleanup that was cut off
        h.slot("+12-left", &["node_modules"], true),
    ];
    let target = h.w1("elsewhere");
    fs::create_dir_all(target.join("node_modules")).unwrap();
    let link = h.w1(".sidekick/work/link");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let stay = [
        h.slot("recent", &["node_modules"], false),
        h.slot("results", &["node_modules", "out"], true),
        h.slot("live", &["node_modules"], true),
        h.pid("live", std::process::id()),
        h.slot("open", &["node_modules"], true),
        h.slot("a b", &["node_modules"], true),
        link,
        target.join("node_modules"),
        // a pid file may belong to a job that is just starting; `run` removes its own
        h.pid("old", dead_pid()),
        h.pid("orphan", dead_pid()),
        // not a name Sidekick gives
        h.slot("+other", &["node_modules"], true),
    ];
    let _open = fs::File::open(stay[4].join("node_modules/f")).unwrap();
    // Mole fails: the old folders go all the same
    fs::write(h.w1(".fm/dryrc"), "1").unwrap();
    assert_eq!(h.sk(&["clean", "run", "w1"]).status.code(), Some(1));
    for p in &gone {
        assert!(!p.exists(), "{} is still there", p.display());
    }
    for p in &stay {
        assert!(p.exists(), "{} was removed", p.display());
    }
    let l = h.last();
    assert_eq!(
        (&l["work"]["removed"], &l["work"]["kept"]),
        (&3.into(), &4.into())
    );
    assert!(l["work"]["bytes"].as_i64().unwrap() > 0);
    assert!(l["error"].as_str().unwrap().contains("incomplete"), "{l}");
}

/// The next job sends with `rsync --delete`, so whatever is in the folder of that name by then is gone. Whatever the
/// project is called: its folder never has the name a cleanup gives.
#[test]
fn a_file_that_lands_in_a_run_folder_while_it_goes_survives_the_next_job() {
    for proj in ["proj", ".sk-rm-demo", "+1-demo"] {
        let h = Home::new("late");
        h.conf(r#","run":{"minDiskGB":0}"#);
        fs::create_dir_all(h.0.join("data").join(proj)).unwrap();
        let ok = |args: &[&str]| {
            let o = h.sk_in(proj, args);
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        };
        ok(&["run", "--", "sh", "-c", "mkdir node_modules"]);
        assert_eq!(h.holding("node_modules"), 1, "not run on the worker");
        let slot = h.age_slots().remove(0);
        // a job that has made its folder and not sent yet
        h.during_du(&format!(
            "echo x > \"$d/late\"; mkdir -p '{}'",
            slot.display()
        ));
        ok(&["clean", "run", "w1"]);
        assert_eq!(h.last()["work"]["kept"], 1);
        assert!(slot.exists(), "the job's own folder");
        ok(&["run", "true"]);
        let jobs = fs::read_to_string(h.0.join("home/state/jobs.jsonl")).unwrap();
        let on_w1 = |l: &str| l.contains(r#""cmd":"true""#) && l.contains(r#""machine":"w1""#);
        assert!(jobs.lines().any(on_w1), "{jobs}");
        assert_eq!(h.holding("late"), 1, "{proj}: the next job deleted it");
        // nor does a later cleanup take it, however old the folder is by then
        h.age_slots();
        ok(&["clean", "run", "w1"]);
        assert_eq!(h.holding("late"), 1, "{proj}: {}", h.last());
    }
}

#[test]
fn a_job_that_takes_the_slot_while_it_goes_loses_nothing() {
    let h = Home::new("reused");
    let old = h.slot("old", &["node_modules"], true);
    h.during_du(
        "mkdir -p ~/.sidekick/work/old; echo x > ~/.sidekick/work/old/out; echo x > \"$d/late\"",
    );
    assert!(h.sk(&["clean", "run", "w1"]).status.success());
    assert!(old.join("out").exists(), "{}", h.last());
    assert_eq!(h.holding("late"), 1);
}

/// `syncExclude` holds rsync patterns; only an entry that is a plain name is ever removed.
#[test]
fn a_sync_exclude_pattern_or_path_removes_nothing() {
    let h = Home::new("names");
    h.conf(r#","syncExclude":["../aman","*.tmp","node_modules"]"#);
    let aman = h.slot("aman", &["out"], false);
    let old = h.slot("old", &["node_modules"], false);
    fs::write(old.join("hasil.tmp"), "x").unwrap();
    age(&old);
    assert!(h.sk(&["clean", "run", "w1"]).status.success());
    assert!(aman.join("out/f").exists());
    assert_eq!(h.holding("hasil.tmp"), 1, "{}", h.last());
    // a later cleanup finds it again and leaves its name alone, or the name would grow each time
    let names = h.age_slots();
    assert!(h.sk(&["clean", "run", "w1"]).status.success());
    assert!(names.iter().all(|p| p.exists()), "{names:?}");
    assert_eq!(h.holding("hasil.tmp"), 1, "{}", h.last());
}

/// `rsync -a` dates the slot like the source folder; what counts is when its last job ended.
#[test]
fn a_slot_used_today_stays_however_old_the_project_is() {
    let h = Home::new("age");
    h.conf(r#","run":{"minDiskGB":0}"#);
    for job in ["mkdir node_modules", "true"] {
        age(&h.0.join("data/proj"));
        let o = h.sk(&["run", "sh", "-c", job]);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(h.holding("node_modules"), 1, "not run on the worker");
    }
    assert!(h.sk(&["clean", "run", "w1"]).status.success());
    assert_eq!(h.holding("node_modules"), 1, "{}", h.last());
}

#[test]
fn run_folders_that_could_not_be_checked_fail_the_cleanup() {
    let h = Home::new("ssh");
    h.bin(
        "ssh",
        &format!(
            "#!/bin/bash\ncase \"$*\" in *'bash -s -- node_modules'*) exit 255 ;; esac\nexec '{}/ssh' \"$@\"\n",
            fake_bin().display()
        ),
    );
    let auto = || h.sk(&["clean", "run", "--auto", "w1"]).status.code();
    assert_eq!(auto(), Some(1), "{}", h.last());
    assert_eq!(h.last()["error"], "old run folders not checked (exit 255)");
    assert!(h.warns() && h.cleaned());
    // Mole fails as well: its own error is the one shown
    fs::write(h.w1(".fm/dryrc"), "1").unwrap();
    assert_eq!(auto(), Some(1));
    let l = h.last();
    assert!(l["error"].as_str().unwrap().contains("incomplete"), "{l}");
}

/// A job in the worker's running.json holds a slot, so the exclusive claim fails before anything is removed.
#[test]
fn no_run_folder_goes_while_a_job_is_recorded_on_the_worker() {
    let h = Home::new("busy");
    let old = h.slot("old", &["node_modules"], true);
    let pid = std::process::id().to_string();
    let o = h.sk(&["claim", "w1", "--label", "job", "--pid", &pid]);
    assert!(o.status.success());
    let r = fs::read_to_string(h.w1(".sidekick/running.json")).unwrap();
    assert!(r.contains(r#""label":"job""#), "{r}");
    assert_eq!(h.sk(&["clean", "run", "w1"]).status.code(), Some(4));
    assert!(old.exists());
    let id = String::from_utf8_lossy(&o.stdout).trim().to_string();
    assert!(h.sk(&["release", &id]).status.success());
    assert!(h.sk(&["clean", "run", "w1"]).status.success());
    assert!(!old.exists());
}

#[test]
fn no_run_folder_goes_when_lsof_does_not_work() {
    let h = Home::new("lsof");
    h.bin("lsof", "#!/bin/sh\nexit 1\n");
    let clean = |how: &[&str]| {
        h.sk(&[&["clean", "run", "w1"][..], how].concat())
            .status
            .code()
    };
    // nothing to check is not a failure
    assert_eq!(clean(&[]), Some(0), "no work folder");
    fs::create_dir_all(h.w1(".sidekick/work")).unwrap();
    assert_eq!(clean(&[]), Some(0), "an empty work folder");
    let old = h.slot("old", &["node_modules"], true);
    // automatic, then by hand: the second failure keeps the warning of the first
    for how in [&["--auto"][..], &[]] {
        assert_eq!(clean(how), Some(1), "{how:?} {}", h.last());
        let l = h.last();
        assert_eq!(l["error"], "old run folders not checked (exit 1)");
        assert_eq!(l["work"]["kept"], 1);
        assert!(old.exists() && h.warns(), "{how:?} {l}");
    }
    fs::remove_file(h.0.join("bin/lsof")).unwrap();
    assert_eq!(clean(&[]), Some(0), "{}", h.last());
    assert!(!old.exists() && !h.warns(), "{}", h.last());
}

#[test]
fn a_failed_automatic_cleanup_is_a_warning_until_one_works() {
    let h = Home::new("warn");
    let why = || {
        let o = h.sk(&["clean", "check", "w1"]);
        String::from_utf8_lossy(&o.stdout)
            .contains("  last cleanup failed: dry run incomplete (exit 1); nothing deleted")
    };
    assert!(!h.warns(), "never cleaned");
    fs::write(h.w1(".fm/dryrc"), "1").unwrap();
    h.sk(&["clean", "run", "w1"]);
    assert!(!h.warns(), "a failure by hand is seen in the terminal");
    h.sk(&["clean", "run", "--auto", "w1"]);
    assert!(h.warns(), "{}", h.last());
    assert_eq!(h.sk(&["clean", "run", "w1"]).status.code(), Some(1));
    assert_eq!((h.warns(), why()), (true, true), "{}", h.last());
    fs::remove_file(h.w1(".fm/dryrc")).unwrap();
    assert!(h.sk(&["clean", "run", "w1"]).status.success());
    assert_eq!((h.warns(), why()), (false, false), "{}", h.last());
}
