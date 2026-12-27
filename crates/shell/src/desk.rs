//! Talks to the service of the FuryCube F75 app: a Python program that takes a question a line and gives an answer
//! a line. It runs only while somebody asks.
use serde_json::Value;
use smooth_core::i18n::{said, tr};
use smooth_platform::util::thread;
use smooth_platform::Post;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// A question, and what came back.
pub type Answer = (Value, Result<Value, String>);

const IDLE: Duration = Duration::from_secs(20);
/// Over the radio some things take their time.
const PATIENCE: Duration = Duration::from_secs(60);

struct Service {
    child: Child,
    to: Option<ChildStdin>,
    from: Receiver<String>,
}
impl Service {
    fn start(script: &str) -> std::io::Result<Service> {
        // The same places the app itself looks in.
        let own = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Python\pythoncore-3.14-64\python.exe");
        let mut c = if own.exists() { Command::new(own) } else { Command::new("py.exe") };
        if !c.get_program().to_string_lossy().ends_with("python.exe") {
            c.arg("-3.14");
        }
        let dir = Path::new(script).parent().unwrap_or(Path::new("."));
        let mut child = c.arg(script).current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn()?;
        let (tx, from) = channel();
        if let Some(out) = child.stdout.take() {
            thread("desk answers", move || {
                for l in BufReader::new(out).lines().map_while(Result::ok) {
                    if tx.send(l).is_err() {
                        break;
                    }
                }
            });
        }
        Ok(Service { to: child.stdin.take(), child, from })
    }
    fn ask(&mut self, q: &Value) -> Option<Value> {
        let to = self.to.as_mut()?;
        writeln!(to, "{q}").and_then(|_| to.flush()).ok()?;
        serde_json::from_str(&self.from.recv_timeout(PATIENCE).ok()?).ok()
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        // It ends by itself when nobody can ask any more. What it has started for good stays.
        self.to = None;
        if let Err(RecvTimeoutError::Timeout) = self.from.recv_timeout(Duration::from_secs(3)) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

/// Questions come with the path of the service.
pub fn start(post: Post<Answer>) -> Sender<(String, Value)> {
    let (tx, rx) = channel::<(String, Value)>();
    thread("desk", move || {
        let mut service: Option<Service> = None;
        loop {
            let next = if service.is_some() { rx.recv_timeout(IDLE) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            let (script, q) = match next {
                Ok(x) => x,
                Err(RecvTimeoutError::Timeout) => {
                    service = None;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if service.is_none() {
                service = Service::start(&script).ok();
            }
            let r = match service.as_mut().and_then(|s| s.ask(&q)) {
                Some(mut v) if v["ok"] == true => Ok(v["data"].take()),
                Some(v) => Err(v["error"].as_str().map_or(tr("Unknown error"), said).to_string()),
                None => {
                    service = None;
                    Err(tr("The keyboard service does not answer").into())
                }
            };
            post((q, r));
        }
    });
    tx
}
