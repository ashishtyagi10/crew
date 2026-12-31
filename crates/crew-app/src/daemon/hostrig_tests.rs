//! A real endpoint whose owner never answers, and a client for it: whatever
//! comes back went through the door, on its own connection's thread.
use super::*;
use crate::ipc::{spawn_with, IpcHandle, IpcStream};
use crate::ipc_types::{Reply, Request, PROTOCOL_V as V};
use crate::ipcwire::call;
use crew_term::{
    read_event, write_input, HeadlessTerm, PaneEvent, PaneInput, TermModel, PANE_STREAM_V,
};
use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

pub(super) const LONG: Duration = Duration::from_secs(20);

pub(super) struct Rig {
    pub(super) path: PathBuf,
    _end: IpcHandle,
}

pub(super) fn rig(tag: &str) -> Rig {
    let path = std::env::temp_dir().join(format!("crewh{}-{tag}.sock", std::process::id()));
    let door = Some(std::sync::Arc::new(Hosts::default()) as _);
    let _end = spawn_with(path.clone(), door).unwrap();
    Rig { path, _end }
}

impl Rig {
    pub(super) fn ask(&self, req: &Request) -> Reply {
        call(&self.path, req).expect("an answer")
    }

    pub(super) fn open_sized(&self, argv: &[&str], cwd: Option<String>, cols: u16) -> Reply {
        self.ask(&Request::HostOpen {
            v: V,
            argv: argv.iter().map(|a| a.to_string()).collect(),
            label: None,
            cwd,
            cols,
            rows: 12,
        })
    }

    pub(super) fn sh(&self, script: &str) -> String {
        match self.open_sized(&["/bin/sh", "-c", script], None, 60) {
            Reply::Done { pane } => pane,
            other => panic!("not opened: {other:?}"),
        }
    }

    pub(super) fn list(&self) -> Vec<HostCard> {
        match self.ask(&Request::HostList { v: V }) {
            Reply::Hosted { panes } => panes,
            other => panic!("not a list: {other:?}"),
        }
    }

    pub(super) fn close(&self, pane: &str) -> Reply {
        self.ask(&Request::HostClose {
            v: V,
            pane: pane.into(),
        })
    }

    /// Say hello for `pane`, with `more` in the same write.
    pub(super) fn hello(&self, pane: &str, stream: u32, more: &[u8]) -> (Reply, Client) {
        let mut to = IpcStream::connect(&self.path).unwrap();
        to.set_read_timeout(Some(LONG)).unwrap();
        let pane = pane.to_string();
        let mut hello = serde_json::to_vec(&Request::Attach { v: V, pane, stream }).unwrap();
        hello.push(b'\n');
        hello.extend_from_slice(more);
        to.write_all(&hello).unwrap();
        let mut from = BufReader::new(to.try_clone().unwrap());
        let mut line = String::new();
        from.read_line(&mut line).unwrap();
        let core = HeadlessTerm::new(GridSize { cols: 60, rows: 12 });
        (
            serde_json::from_str(&line).unwrap(),
            Client { to, from, core },
        )
    }

    pub(super) fn attach(&self, pane: &str, more: &[u8]) -> Client {
        let (reply, client) = self.hello(pane, PANE_STREAM_V, more);
        assert_eq!(reply, Reply::Attached { pane: pane.into() });
        client
    }
}

pub(super) struct Client {
    pub(super) to: IpcStream,
    from: BufReader<IpcStream>,
    core: HeadlessTerm,
}

impl Client {
    pub(super) fn next(&mut self) -> Option<PaneEvent> {
        let ev = read_event(&mut self.from).expect("a frame");
        match &ev {
            Some(PaneEvent::Snapshot { size, snap }) => {
                self.core = HeadlessTerm::new(*size);
                self.core.feed(&snap.bytes);
            }
            Some(PaneEvent::Output(b)) => self.core.feed(b),
            _ => {}
        }
        ev
    }

    pub(super) fn screen(&self) -> String {
        let mut cells = self.core.cells(false);
        cells.sort_by_key(|c| (c.row, c.col));
        cells.iter().map(|c| c.c).collect()
    }

    pub(super) fn read_to(&mut self, want: &str) {
        while !self.screen().contains(want) {
            let ev = self.next();
            let ended = matches!(ev, None | Some(PaneEvent::Exited));
            assert!(!ended, "no {want:?} in {:?}", self.screen());
        }
    }

    /// The same connection as a terminal of the app's.
    pub(super) fn terminal(self, pid: Option<u32>) -> PtyTerm {
        let size = GridSize { cols: 60, rows: 12 };
        PtyTerm::remote(self.from, self.to, size, pid).unwrap()
    }

    pub(super) fn keys(&mut self, s: &str) {
        write_input(&mut self.to, &PaneInput::Keys(s.into())).unwrap();
    }
}

pub(super) fn running(pid: u32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

pub(super) fn wait_for(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + LONG;
    while !done() {
        assert!(Instant::now() < end, "waited for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}
