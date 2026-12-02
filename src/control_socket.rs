//! Opt-in, same-user Unix socket; one bounded JSON request/response per connection.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::Duration,
};
pub struct Request {
    pub lines: Vec<String>,
    pub reply: SyncSender<Value>,
}
pub struct Server {
    path: PathBuf,
    inode: (u64, u64),
    stop: Arc<AtomicBool>,
    pub requests: Receiver<Request>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    commands: Option<Vec<String>>,
}
impl Server {
    pub fn bind(path: &Path) -> Result<Self> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let metadata = std::fs::metadata(parent)?;
        ensure!(
            metadata.permissions().mode() & 0o077 == 0,
            "Control socket requires a private directory (permissions 700)"
        );
        let listener = UnixListener::bind(path).with_context(|| {
            format!(
                "Bind control socket {}; choose an unused path",
                path.display()
            )
        })?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        let metadata = std::fs::symlink_metadata(path)?;
        let inode = (metadata.dev(), metadata.ino());
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let active = Arc::new(AtomicUsize::new(0));
        let (tx, requests) = mpsc::sync_channel(8);
        std::thread::Builder::new()
            .name("command-socket".into())
            .spawn(move || {
                while !thread_stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            if active.load(Ordering::Relaxed) >= 8 {
                                continue;
                            }
                            active.fetch_add(1, Ordering::Relaxed);
                            let active = active.clone();
                            let tx = tx.clone();
                            let stop = thread_stop.clone();
                            std::thread::spawn(move || {
                                let _ = serve(stream, &tx, &stop);
                                active.fetch_sub(1, Ordering::Relaxed);
                            });
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(10))
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            path: path.to_owned(),
            inode,
            stop,
            requests,
        })
    }
}
fn serve(mut stream: UnixStream, tx: &SyncSender<Request>, stop: &AtomicBool) -> Result<()> {
    // Darwin inherits O_NONBLOCK on accept; wait for the client's first bytes.
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let result = (|| -> Result<Value> {
        let mut bytes = Vec::new();
        BufReader::new((&stream).take(1_048_577)).read_until(b'\n', &mut bytes)?;
        ensure!(
            bytes.len() <= 1_048_576 && bytes.last() == Some(&b'\n'),
            "Request must be a JSON line up to 1 MiB"
        );
        let wire: Wire = serde_json::from_slice(&bytes)?;
        let lines = match (wire.command, wire.commands) {
            (Some(line), None) => vec![line],
            (None, Some(lines)) => lines,
            _ => anyhow::bail!("Supply command or commands"),
        };
        ensure!(lines.len() <= 4096, "At most 4096 commands");
        let (reply, rx) = mpsc::sync_channel(1);
        tx.try_send(Request { lines, reply })
            .context("Command queue is full or closed")?;
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(value) => return Ok(value),
                Err(mpsc::RecvTimeoutError::Timeout) if !stop.load(Ordering::Relaxed) => {}
                _ => anyhow::bail!("Viewer closed"),
            }
        }
    })();
    let value = result.unwrap_or_else(|e| json!({"ok":false,"error":format!("{e:#}")}));
    let mut response = serde_json::to_vec(&value)?;
    response.push(b'\n');
    stream.write_all(&response)?;
    Ok(())
}
use std::io::Read;
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if std::fs::symlink_metadata(&self.path).is_ok_and(|m| (m.dev(), m.ino()) == self.inode) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nonblocking_accepted_stream_waits_for_delayed_input() {
        let (server, mut client) = UnixStream::pair().unwrap();
        server.set_nonblocking(true).unwrap();
        let (tx, rx) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let worker = std::thread::spawn(move || serve(server, &tx, &stop));
        std::thread::sleep(Duration::from_millis(30));
        client.write_all(b"{\"command\":\"help\"}\n").unwrap();
        let request = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        request
            .reply
            .send(json!({"ok":true,"result":"ready"}))
            .unwrap();
        let mut response = String::new();
        BufReader::new(client).read_line(&mut response).unwrap();
        assert!(response.contains("ready"));
        worker.join().unwrap().unwrap();
    }
    #[test]
    fn private_socket_roundtrip_and_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        let path = dir.path().join("viewer.sock");
        let server = Server::bind(&path).unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let p = path.clone();
        let client = std::thread::spawn(move || {
            let mut s = UnixStream::connect(p).unwrap();
            s.write_all(b"{\"command\":\"state\"}\n").unwrap();
            let mut line = String::new();
            BufReader::new(s).read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        });
        let request = server
            .requests
            .recv_timeout(Duration::from_secs(3))
            .unwrap();
        assert_eq!(request.lines, ["state"]);
        request.reply.send(json!({"ok":true,"result":7})).unwrap();
        assert_eq!(client.join().unwrap()["result"], 7);
        assert!(Server::bind(&path).is_err());
        drop(server);
        assert!(!path.exists());
    }
}
