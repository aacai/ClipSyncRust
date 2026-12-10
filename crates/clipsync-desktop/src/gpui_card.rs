//! Runs the GPUI clipboard window while the desktop host owns history and sync.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread;

use crate::gpui_protocol::{CardRequest, CardSearch, CardState};

pub struct GpuiCard {
    child: Child,
    pub search: CardSearch,
    requests: Receiver<CardRequest>,
    states: SyncSender<CardState>,
    sent: Option<CardState>,
    focus: bool,
}

impl GpuiCard {
    pub fn executable() -> Option<PathBuf> {
        let current = std::env::current_exe().ok()?;
        let dir = current.parent()?;
        [
            dir.join("clipsync-gpui-card"),
            dir.join("../gpui-card/debug/clipsync-gpui-card"),
        ]
        .into_iter()
        .find(|path| path.is_file())
    }

    pub fn start(binary: PathBuf) -> std::io::Result<Self> {
        let mut child = Command::new(binary)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().expect("GPUI child stdin");
        let stdout = child.stdout.take().expect("GPUI child stdout");

        let (requests_tx, requests) = mpsc::sync_channel(32);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Ok(request) = serde_json::from_str(&line) {
                    if requests_tx.send(request).is_err() {
                        break;
                    }
                }
            }
        });

        let (states, states_rx) = mpsc::sync_channel(1);
        thread::spawn(move || {
            for state in states_rx {
                if serde_json::to_writer(&mut stdin, &state).is_err()
                    || stdin.write_all(b"\n").and_then(|_| stdin.flush()).is_err()
                {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            search: CardSearch::default(),
            requests,
            states,
            sent: None,
            focus: false,
        })
    }

    pub fn is_open(&mut self) -> bool {
        match self.child.try_wait() {
            Ok(None) => true,
            Ok(Some(status)) => {
                if !status.success() {
                    crate::startup::note(&format!("GPUI 剪贴板进程退出：{status}"));
                }
                false
            }
            Err(error) => {
                crate::startup::note(&format!("无法读取 GPUI 剪贴板进程状态：{error}"));
                false
            }
        }
    }

    pub fn next_request(&self) -> Result<CardRequest, TryRecvError> {
        self.requests.try_recv()
    }

    pub fn focus(&mut self) {
        self.focus = true;
    }

    pub fn update(&mut self, mut state: CardState) {
        if !self.focus && self.sent.as_ref() == Some(&state) {
            return;
        }
        state.focus = self.focus;
        if self.states.try_send(state.clone()).is_ok() {
            self.focus = false;
            state.focus = false;
            self.sent = Some(state);
        }
    }
}

impl Drop for GpuiCard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
