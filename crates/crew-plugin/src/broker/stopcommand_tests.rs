//! A stop ends the command that is running: the runner, and each way to it that a task has.
use super::selfcheck::{after_task, outcome, run};
use super::selfrepair::{take_one_pass, Failure};
use super::session::Session;
use super::sysrun::{run_until, run_with};
use crate::PluginEvent;

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A command that says where it is, leaves a process behind it and goes on: 15 s, so that a stop
/// nobody hears fails the test instead of hanging it.
struct Going {
    mark: PathBuf,
}

impl Going {
    fn new(tag: &str) -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let name = format!("crew-stopcommand-{tag}-{}-{n}", std::process::id());
        let mark = std::env::temp_dir().join(name);
        let _ = std::fs::remove_file(&mark);
        Self { mark }
    }

    fn cmd(&self) -> String {
        let m = self.mark.display();
        format!("sleep 15 & echo going; echo $! > '{m}.part'; mv '{m}.part' '{m}'; wait")
    }

    /// Set `flag` once the command is running.
    fn stops(&self, flag: &Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
        let (mark, flag) = (self.mark.clone(), Arc::clone(flag));
        std::thread::spawn(move || {
            let until = Instant::now() + Duration::from_secs(14);
            while !mark.exists() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(10));
            }
            flag.store(true, Ordering::Relaxed);
        })
    }

    /// The process the command left behind is gone too (it may take a moment to be reaped).
    fn is_gone(&self) -> bool {
        let pid = std::fs::read_to_string(&self.mark).expect("the command ran");
        let alive = || {
            let mut kill = Command::new("/bin/kill");
            let kill = kill.args(["-0", pid.trim()]).stderr(Stdio::null());
            kill.status().unwrap().success()
        };
        let until = Instant::now() + Duration::from_secs(5);
        while alive() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        !alive()
    }
}

impl Drop for Going {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.mark);
    }
}

/// What smith says goes into the list.
fn into(said: &mut Vec<String>) -> impl FnMut(PluginEvent) -> anyhow::Result<()> + '_ {
    |ev| {
        if let PluginEvent::Message { text, .. } = ev {
            said.push(text);
        }
        Ok(())
    }
}

#[test]
fn a_stop_kills_the_command_and_what_it_left_behind() {
    let going = Going::new("runner");
    let flag = Arc::new(AtomicBool::new(false));
    let stopper = going.stops(&flag);
    let why = run_until(&going.cmd(), &flag).unwrap_err();
    stopper.join().unwrap();
    assert_eq!(
        why,
        "its task was stopped; command killed; it had printed:\ngoing"
    );
    assert!(going.is_gone(), "its child runs on");
}

#[test]
fn a_command_whose_task_is_already_stopped_is_not_started() {
    let going = Going::new("never");
    let cmd = format!("touch '{}'", going.mark.display());
    let limit = Duration::from_secs(10);
    let why = run_with(&cmd, limit, &AtomicBool::new(true)).unwrap_err();
    assert!(why.ends_with("not started"), "{why}");
    assert!(super::runlate::was_stopped(&why), "{why}");
    assert!(!going.mark.exists(), "it ran");
}

/// The way an agent's own `sys:run` takes: the session's tools, with the task's flag.
#[test]
fn a_stop_reaches_the_command_an_agent_runs() {
    let session = Session::default();
    let going = Going::new("tool");
    let stopper = going.stops(&session.cancel);
    let tools = session.tools_with_sys(true).unwrap();
    let args = serde_json::json!({ "cmd": going.cmd() }).to_string();
    let why = tools.call("sys", "run", &args).unwrap_err();
    stopper.join().unwrap();
    assert!(
        why.starts_with("its task was stopped; command killed"),
        "{why}"
    );
    assert!(going.is_gone(), "its child runs on");
}

/// One line, no pass, nothing for the next session to remember.
#[test]
fn a_stop_reaches_the_projects_own_check() {
    let _env = super::testenv::mock("never asked");
    let going = Going::new("check");
    let dot = super::selfcheck::base_dir().join(".crew");
    std::fs::create_dir_all(&dot).unwrap();
    std::fs::write(dot.join("check"), going.cmd()).unwrap();
    let session = Session::default();
    let stopper = going.stops(&session.cancel);
    let mut said = Vec::new();
    let mut repair = |_: &str| panic!("a pass after a stop");
    after_task(&session, 1, true, &mut repair, &mut into(&mut said)).unwrap();
    stopper.join().unwrap();
    assert_eq!(said, [format!("check: {} \u{2014} stopped", going.cmd())]);
    let known = super::recall::lock(&session.recall).latest("check: ");
    assert!(known.is_none(), "{known:?}");
}

/// The check fails, the pass is done, and the stop comes in the check after it.
#[test]
fn a_stop_reaches_the_check_after_a_repair_pass() {
    let session = Session::default();
    let going = Going::new("second");
    let cmd = going.cmd();
    let o = outcome(Ok("exit 1\nerror: broken\n".into()));
    let failure = Failure {
        task: 1,
        cmd: &cmd,
        o: &o,
        seen: None,
        passed_before: false,
        dir: None,
    };
    let stopper = going.stops(&session.cancel);
    let mut said = Vec::new();
    take_one_pass(&session, &failure, &mut |_| Ok(()), &mut into(&mut said)).unwrap();
    stopper.join().unwrap();
    let last = said.last().unwrap();
    let want =
        format!("check: {cmd} \u{2014} stopped\n(so it is not known whether the pass fixed it)");
    assert_eq!(*last, want);
}

#[test]
fn a_check_nobody_stops_still_ends_by_itself() {
    let session = Session::default();
    assert_eq!(run(&session, "echo hi"), Ok("exit 0\nhi\n".into()));
}
