//! IPC between the macOS settings window (`VIMEK --settings`) and the resident process
//! over a per-user Unix domain socket (`~/Library/Application Support/VIMEK/resident.sock`),
//! plus `flock`-based single-instance lockfiles.

use std::io::{self, Read};
#[cfg(unix)]
use std::io::Write;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(unix)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(unix)]
use std::time::Duration;

const MAX_IPC_PAYLOAD: usize = 512 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Settings = 1,
    Language = 2,
    OpenSettings = 3,
    ConvertClipboard = 4,
    Quit = 5,
    ForgetApps = 6,
    InsightsFlush = 7,
    InsightsForget = 8,
}

impl Command {
    pub fn from_raw(raw: u8) -> Option<Command> {
        Some(match raw {
            1 => Command::Settings,
            2 => Command::Language,
            3 => Command::OpenSettings,
            4 => Command::ConvertClipboard,
            5 => Command::Quit,
            6 => Command::ForgetApps,
            7 => Command::InsightsFlush,
            8 => Command::InsightsForget,
            _ => return None,
        })
    }
}

pub fn socket_path() -> PathBuf {
    if let Some(p) = std::env::var_os("VIMEK_RESIDENT_SOCKET") {
        return PathBuf::from(p);
    }
    crate::system::app_support_dir().join("resident.sock")
}

pub fn resident_lock_path() -> PathBuf {
    crate::system::app_support_dir().join("resident.lock")
}

pub fn settings_lock_path() -> PathBuf {
    crate::system::app_support_dir().join("settings.lock")
}

/// Encodes `(command, payload)` into a length-prefixed binary frame.
pub fn encode_message(command: Command, payload: &str) -> io::Result<Vec<u8>> {
    let bytes = payload.as_bytes();
    if bytes.len() > MAX_IPC_PAYLOAD {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "IPC payload too large",
        ));
    }
    let total = (1 + bytes.len()) as u32;
    let mut buf = Vec::with_capacity(4 + total as usize);
    buf.extend_from_slice(&total.to_le_bytes());
    buf.push(command as u8);
    buf.extend_from_slice(bytes);
    Ok(buf)
}

/// Decodes a length-prefixed IPC frame from `reader`.
pub fn read_message<R: Read>(reader: &mut R) -> io::Result<(Command, String)> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf)?;
    let total = u32::from_le_bytes(len_buf) as usize;
    if total == 0 || total > MAX_IPC_PAYLOAD + 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "IPC frame out of bounds",
        ));
    }
    let mut body = vec![0u8; total];
    reader.read_exact(&mut body)?;
    let cmd = Command::from_raw(body[0])
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "unknown IPC command"))?;
    let payload = String::from_utf8(body[1..].to_vec())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid UTF-8 IPC payload"))?;
    Ok((cmd, payload))
}

/// Sends a command to the running resident VIMEK process. Returns `false` if none answers.
pub fn send(command: Command, payload: &str) -> bool {
    send_to(&socket_path(), command, payload)
}

pub fn send_to(path: &Path, command: Command, payload: &str) -> bool {
    #[cfg(unix)]
    {
        let Ok(frame) = encode_message(command, payload) else {
            return false;
        };
        let Ok(mut stream) = UnixStream::connect(path) else {
            return false;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::io::AsRawFd;
            let mut uid: libc::uid_t = u32::MAX;
            let mut gid: libc::gid_t = u32::MAX;
            let rc = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
            let my_uid = unsafe { libc::geteuid() };
            if rc != 0 || uid != my_uid {
                return false;
            }
        }
        if stream.write_all(&frame).is_err() {
            return false;
        }
        let mut ack = [0u8; 1];
        stream.read_exact(&mut ack).is_ok() && ack[0] == 1
    }
    #[cfg(not(unix))]
    {
        let _ = (path, command, payload);
        false
    }
}

/// Exclusive process lockfile held for the lifetime of the guard.
pub struct InstanceLock {
    #[allow(dead_code)]
    file: std::fs::File,
}

impl InstanceLock {
    /// Tries to acquire an exclusive non-blocking lock on `path`. Returns `None` if another
    /// live process holds the lock.
    pub fn try_acquire(path: &Path) -> Option<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let file = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(path)
            .ok()?;
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
            if rc != 0 {
                return None;
            }
        }
        Some(Self { file })
    }
}

#[cfg(unix)]
static SERVER_STOP: AtomicBool = AtomicBool::new(false);

/// Starts the resident Unix domain socket server on a background thread.
pub fn start_server(handler: fn(Command, String)) {
    #[cfg(unix)]
    {
        let path = socket_path();
        SERVER_STOP.store(false, Ordering::Release);
        let _ = std::thread::Builder::new()
            .name("vimek-ipc".into())
            .spawn(move || run_server(&path, handler));
    }
    #[cfg(not(unix))]
    let _ = handler;
}

pub fn stop_server() {
    #[cfg(unix)]
    {
        SERVER_STOP.store(true, Ordering::Release);
        let path = socket_path();
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(unix)]
fn run_server(path: &Path, handler: fn(Command, String)) {
    use std::os::unix::fs::PermissionsExt;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
        let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
    }
    let _ = std::fs::remove_file(path);
    let Ok(listener) = UnixListener::bind(path) else {
        return;
    };
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    let _ = listener.set_nonblocking(true);

    while !SERVER_STOP.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                // macOS/BSD inherits O_NONBLOCK from the listener; switch back to blocking
                // so read/write timeouts apply and partial writes don't fail with WouldBlock.
                if stream.set_nonblocking(false).is_err() {
                    continue;
                }
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
                #[cfg(target_os = "macos")]
                {
                    use std::os::unix::io::AsRawFd;
                    let mut uid: libc::uid_t = u32::MAX;
                    let mut gid: libc::gid_t = u32::MAX;
                    let rc = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
                    let my_uid = unsafe { libc::geteuid() };
                    if rc != 0 || uid != my_uid {
                        continue;
                    }
                }
                if let Ok((cmd, payload)) = read_message(&mut stream) {
                    handler(cmd, payload);
                    let _ = stream.write_all(&[1u8]);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn encodes_and_decodes_every_command() {
        let cmds = [
            (Command::Settings, r#"{"vietnamese":true}"#),
            (Command::Language, "1"),
            (Command::OpenSettings, "typing"),
            (Command::ConvertClipboard, ""),
            (Command::Quit, ""),
            (Command::ForgetApps, ""),
            (Command::InsightsFlush, ""),
            (Command::InsightsForget, "req-1"),
        ];
        for (cmd, payload) in cmds {
            let wire = encode_message(cmd, payload).unwrap();
            let mut cursor = Cursor::new(wire);
            let (dec_cmd, dec_payload) = read_message(&mut cursor).unwrap();
            assert_eq!(dec_cmd, cmd);
            assert_eq!(dec_payload, payload);
        }
    }

    #[test]
    fn rejects_invalid_and_oversized_frames() {
        let mut bad_tag = Cursor::new(vec![1, 0, 0, 0, 99]);
        assert!(read_message(&mut bad_tag).is_err());

        let huge = "a".repeat(MAX_IPC_PAYLOAD + 1);
        assert!(encode_message(Command::Settings, &huge).is_err());
    }
}
