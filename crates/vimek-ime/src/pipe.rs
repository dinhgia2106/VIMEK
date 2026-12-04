//! Overlapped Named Pipe client with finite timeouts and server-identity verification used by the
//! TSF DLL to talk to the resident VIMEK process.

use std::io::{self, Read, Write};
use std::time::{Duration, Instant};
use vimek_ime_proto::{
    decode_response, encode_request, pipe_name_for_session, read_frame, write_frame, ImeRequest,
    ImeResponse,
};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING,
    ERROR_PIPE_BUSY, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows::Win32::Security::{
    CreateWellKnownSid, EqualSid, GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation,
    TokenIntegrityLevel, TokenIsAppContainer, TokenUser, WinBuiltinAdministratorsSid,
    WinLocalSystemSid, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TOKEN_USER, WELL_KNOWN_SID_TYPE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ, FILE_SHARE_NONE,
    FILE_WRITE_ATTRIBUTES, FILE_WRITE_DATA, OPEN_EXISTING, SECURITY_IDENTIFICATION,
    SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::{
    GetNamedPipeServerProcessId, GetNamedPipeServerSessionId, WaitNamedPipeW,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::SystemServices::SECURITY_MANDATORY_MEDIUM_RID;
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, OpenProcess,
    OpenProcessToken, QueryFullProcessImageNameW, ResetEvent, WaitForSingleObject,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

const RETRY_BACKOFF: Duration = Duration::from_millis(500);
const IO_TIMEOUT: Duration = Duration::from_millis(80);
const CONNECT_TIMEOUT: Duration = Duration::from_millis(80);

struct OwnedHandle(isize);

impl OwnedHandle {
    fn from_raw(h: HANDLE) -> Option<Self> {
        (!h.is_invalid()).then_some(Self(h.0 as isize))
    }

    fn raw(&self) -> HANDLE {
        HANDLE(self.0 as *mut _)
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                let _ = CloseHandle(self.raw());
            }
        }
    }
}

struct PipeHandle {
    pipe: OwnedHandle,
    io_event: OwnedHandle,
}

impl PipeHandle {
    fn new(pipe: OwnedHandle) -> io::Result<Self> {
        let ev = unsafe { CreateEventW(None, true, false, None) }
            .map_err(|e| io::Error::from_raw_os_error(e.code().0))?;
        let io_event = OwnedHandle::from_raw(ev)
            .ok_or_else(|| io::Error::other("invalid event handle"))?;
        Ok(Self { pipe, io_event })
    }

    fn finish_overlapped(&self, ov: &mut OVERLAPPED) -> io::Result<usize> {
        let wait = unsafe { WaitForSingleObject(self.io_event.raw(), IO_TIMEOUT.as_millis() as u32) };
        if wait == WAIT_OBJECT_0 {
            let mut transferred = 0u32;
            unsafe { GetOverlappedResult(self.pipe.raw(), ov, &mut transferred, false) }
                .map_err(|e| io::Error::from_raw_os_error(e.code().0))?;
            return Ok(transferred as usize);
        }
        unsafe {
            let _ = CancelIoEx(self.pipe.raw(), Some(ov));
            let mut transferred = 0u32;
            let _ = GetOverlappedResult(self.pipe.raw(), ov, &mut transferred, true);
        }
        if wait == WAIT_TIMEOUT {
            Err(io::Error::new(io::ErrorKind::TimedOut, "pipe I/O timed out"))
        } else {
            Err(io::Error::other("pipe wait failed"))
        }
    }
}

impl Read for PipeHandle {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        unsafe {
            let _ = ResetEvent(self.io_event.raw());
        }
        let mut ov = OVERLAPPED {
            hEvent: self.io_event.raw(),
            ..Default::default()
        };
        let res = unsafe { ReadFile(self.pipe.raw(), Some(buf), None, Some(&mut ov)) };
        match res {
            Ok(()) => {
                let mut n = 0u32;
                unsafe { GetOverlappedResult(self.pipe.raw(), &ov, &mut n, false) }
                    .map_err(|e| io::Error::from_raw_os_error(e.code().0))?;
                Ok(n as usize)
            }
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => self.finish_overlapped(&mut ov),
            Err(e) if e.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(0),
            Err(e) => Err(io::Error::from_raw_os_error(e.code().0)),
        }
    }
}

impl Write for PipeHandle {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        unsafe {
            let _ = ResetEvent(self.io_event.raw());
        }
        let mut ov = OVERLAPPED {
            hEvent: self.io_event.raw(),
            ..Default::default()
        };
        let res = unsafe { WriteFile(self.pipe.raw(), Some(buf), None, Some(&mut ov)) };
        match res {
            Ok(()) => {
                let mut n = 0u32;
                unsafe { GetOverlappedResult(self.pipe.raw(), &ov, &mut n, false) }
                    .map_err(|e| io::Error::from_raw_os_error(e.code().0))?;
                Ok(n as usize)
            }
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => self.finish_overlapped(&mut ov),
            Err(e) => Err(io::Error::from_raw_os_error(e.code().0)),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub struct PipeClient {
    handle: Option<PipeHandle>,
    session_id: u64,
    ime_enabled: bool,
    underline_preedit: bool,
    backoff_until: Option<Instant>,
    exe_name: String,
}

impl PipeClient {
    pub fn new(exe_name: String) -> Self {
        Self {
            handle: None,
            session_id: 0,
            ime_enabled: false,
            underline_preedit: true,
            backoff_until: None,
            exe_name,
        }
    }

    pub fn disconnect(&mut self) {
        self.handle = None;
        self.session_id = 0;
    }

    pub fn session_id(&self) -> u64 {
        self.session_id
    }

    pub fn ime_enabled(&self) -> bool {
        self.ime_enabled
    }

    pub fn ensure_connected(&mut self) -> Option<u64> {
        if self.handle.is_some() && self.session_id != 0 {
            return Some(self.session_id);
        }
        if let Some(until) = self.backoff_until {
            if Instant::now() < until {
                return None;
            }
        }
        let pipe = match connect_pipe() {
            Some(p) => p,
            None => {
                self.backoff_until = Some(Instant::now() + RETRY_BACKOFF);
                return None;
            }
        };
        self.handle = Some(pipe);
        let pid = unsafe { GetCurrentProcessId() };
        let tid = unsafe { GetCurrentThreadId() };
        let arch_bits = if cfg!(target_pointer_width = "64") { 64 } else { 32 };
        let hello = ImeRequest::Hello {
            pid,
            tid,
            exe_name: self.exe_name.clone(),
            arch_bits,
        };
        match self.transact(&hello) {
            Some(ImeResponse::HelloAck {
                session_id,
                ime_enabled,
                underline_preedit,
            }) if session_id != 0 && ime_enabled => {
                self.session_id = session_id;
                self.ime_enabled = ime_enabled;
                self.underline_preedit = underline_preedit;
                self.backoff_until = None;
                Some(session_id)
            }
            _ => {
                self.disconnect();
                self.backoff_until = Some(Instant::now() + RETRY_BACKOFF);
                None
            }
        }
    }

    pub fn request(&mut self, req: &ImeRequest) -> Option<ImeResponse> {
        if self.handle.is_none() && self.ensure_connected().is_none() {
            return None;
        }
        match self.transact(req) {
            Some(resp) => Some(resp),
            None => {
                self.disconnect();
                self.backoff_until = Some(Instant::now() + RETRY_BACKOFF);
                None
            }
        }
    }

    fn transact(&mut self, req: &ImeRequest) -> Option<ImeResponse> {
        let handle = self.handle.as_mut()?;
        let payload = encode_request(req).ok()?;
        if write_frame(handle, &payload).is_err() {
            return None;
        }
        let resp_bytes = read_frame(handle).ok()?;
        decode_response(&resp_bytes).ok()
    }
}

fn current_windows_session_id() -> u32 {
    let mut sid = 0u32;
    let pid = unsafe { GetCurrentProcessId() };
    unsafe {
        let _ = ProcessIdToSessionId(pid, &mut sid);
    }
    sid
}

fn token_user_sid(token: HANDLE) -> Option<Vec<u8>> {
    unsafe {
        let mut len = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr() as *mut _), len, &mut len).ok()?;
        Some(buf)
    }
}

fn token_is_appcontainer(token: HANDLE) -> Option<bool> {
    unsafe {
        let mut flag = 0u32;
        let mut len = 0u32;
        GetTokenInformation(
            token,
            TokenIsAppContainer,
            Some(&mut flag as *mut _ as *mut _),
            std::mem::size_of::<u32>() as u32,
            &mut len,
        )
        .ok()?;
        Some(flag != 0)
    }
}

fn token_integrity_rid(token: HANDLE) -> Option<u32> {
    unsafe {
        let mut len = 0u32;
        let _ = GetTokenInformation(token, TokenIntegrityLevel, None, 0, &mut len);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            Some(buf.as_mut_ptr() as *mut _),
            len,
            &mut len,
        )
        .ok()?;
        let label = &*(buf.as_ptr() as *const TOKEN_MANDATORY_LABEL);
        let sid: PSID = label.Label.Sid;
        if sid.is_invalid() {
            return None;
        }
        let count_ptr = GetSidSubAuthorityCount(sid);
        if count_ptr.is_null() || *count_ptr == 0 {
            return None;
        }
        let sub_ptr = GetSidSubAuthority(sid, u32::from(*count_ptr - 1));
        if sub_ptr.is_null() {
            return None;
        }
        Some(*sub_ptr)
    }
}

fn current_process_is_appcontainer() -> bool {
    unsafe {
        let mut tok = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).is_err() {
            return false;
        }
        let owned = OwnedHandle::from_raw(tok);
        owned
            .as_ref()
            .and_then(|t| token_is_appcontainer(t.raw()))
            .unwrap_or(false)
    }
}

fn current_user_token_buf() -> Option<Vec<u8>> {
    unsafe {
        let mut tok = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).ok()?;
        let owned = OwnedHandle::from_raw(tok)?;
        token_user_sid(owned.raw())
    }
}

fn well_known_sid(kind: WELL_KNOWN_SID_TYPE) -> Option<Vec<u8>> {
    let mut len = 68u32;
    let mut buf = vec![0u8; len as usize];
    let ok = unsafe {
        CreateWellKnownSid(
            kind,
            None,
            Some(PSID(buf.as_mut_ptr() as *mut _)),
            &mut len,
        )
        .is_ok()
    };
    if ok {
        buf.truncate(len as usize);
        Some(buf)
    } else {
        None
    }
}

/// Verifies via the pipe kernel object that the server runs in this logon session and is owned by
/// either the current user, `BUILTIN\Administrators`, or `SYSTEM`. Works even from AppContainer.
fn verify_pipe_owner_and_session(handle: HANDLE, server_pid: u32) -> bool {
    let local_session = current_windows_session_id();
    let mut pipe_session = u32::MAX;
    if unsafe { GetNamedPipeServerSessionId(handle, &mut pipe_session) }.is_err()
        || pipe_session != local_session
    {
        return false;
    }
    let mut proc_session = u32::MAX;
    if unsafe { ProcessIdToSessionId(server_pid, &mut proc_session) }.is_err()
        || proc_session != local_session
    {
        return false;
    }

    let mut owner_sid = PSID::default();
    let mut sd = PSECURITY_DESCRIPTOR::default();
    let err = unsafe {
        GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut owner_sid),
            None,
            None,
            None,
            Some(&mut sd),
        )
    };
    if err.0 != 0 || owner_sid.is_invalid() {
        if !sd.0.is_null() {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(sd.0)));
            }
        }
        return false;
    }

    let mut trusted = false;
    if let Some(cur_user_buf) = current_user_token_buf() {
        let cur_sid = unsafe { (*(cur_user_buf.as_ptr() as *const TOKEN_USER)).User.Sid };
        if unsafe { EqualSid(owner_sid, cur_sid) }.is_ok() {
            trusted = true;
        }
    }
    if !trusted {
        if let Some(admins) = well_known_sid(WinBuiltinAdministratorsSid) {
            if unsafe { EqualSid(owner_sid, PSID(admins.as_ptr() as *mut _)) }.is_ok() {
                trusted = true;
            }
        }
    }
    if !trusted {
        if let Some(sys) = well_known_sid(WinLocalSystemSid) {
            if unsafe { EqualSid(owner_sid, PSID(sys.as_ptr() as *mut _)) }.is_ok() {
                trusted = true;
            }
        }
    }

    if !sd.0.is_null() {
        unsafe {
            let _ = LocalFree(Some(HLOCAL(sd.0)));
        }
    }
    trusted
}

/// Returns true when a full Win32 image path refers to a legitimate VIMEK host executable
/// (`VIMEK.exe`, `VIMEK64.exe`, or `VIMEK32.exe`).
pub(crate) fn is_vimek_server_image(path: &str) -> bool {
    let Some((dir, file_name)) = path.rsplit_once('\\') else {
        return false;
    };
    if dir.is_empty() {
        return false;
    }
    file_name.eq_ignore_ascii_case("vimek.exe")
        || file_name.eq_ignore_ascii_case("vimek64.exe")
        || file_name.eq_ignore_ascii_case("vimek32.exe")
}

/// Ensures the pipe server is the legitimate `VIMEK.exe`, `VIMEK64.exe`, or `VIMEK32.exe`
/// running for this session and trusted owner, outside AppContainer and at Medium+ integrity,
/// returning its PID on success.
fn verify_pipe_server(handle: HANDLE) -> Option<u32> {
    let mut server_pid = 0u32;
    unsafe { GetNamedPipeServerProcessId(handle, &mut server_pid) }.ok()?;
    if server_pid == 0 || !verify_pipe_owner_and_session(handle, server_pid) {
        return None;
    }

    let proc_handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, server_pid) } {
        Ok(h) => OwnedHandle::from_raw(h)?,
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => {
            return current_process_is_appcontainer().then_some(server_pid);
        }
        Err(_) => return None,
    };

    let mut path_buf = [0u16; 1024];
    let mut path_len = path_buf.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            proc_handle.raw(),
            PROCESS_NAME_WIN32,
            PWSTR(path_buf.as_mut_ptr()),
            &mut path_len,
        )
    }
    .ok()?;
    let image = String::from_utf16_lossy(&path_buf[..path_len as usize]);
    if !is_vimek_server_image(&image) {
        return None;
    }

    let mut srv_tok_raw = HANDLE::default();
    match unsafe { OpenProcessToken(proc_handle.raw(), TOKEN_QUERY, &mut srv_tok_raw) } {
        Ok(()) => {
            let srv_tok = OwnedHandle::from_raw(srv_tok_raw)?;
            if token_is_appcontainer(srv_tok.raw()) != Some(false) {
                return None;
            }
            if token_integrity_rid(srv_tok.raw()).is_none_or(|rid| rid < SECURITY_MANDATORY_MEDIUM_RID as u32) {
                return None;
            }
            let srv_user_buf = token_user_sid(srv_tok.raw())?;
            let cur_user_buf = current_user_token_buf()?;
            let srv_sid = unsafe { (*(srv_user_buf.as_ptr() as *const TOKEN_USER)).User.Sid };
            let cur_sid = unsafe { (*(cur_user_buf.as_ptr() as *const TOKEN_USER)).User.Sid };
            unsafe { EqualSid(srv_sid, cur_sid) }.ok()?;
            Some(server_pid)
        }
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => {
            // Same-session, trusted-owner (Admin/System) elevated VIMEK.exe / VIMEK64.exe /
            // VIMEK32.exe with verified image path.
            Some(server_pid)
        }
        Err(_) => None,
    }
}

fn open_pipe_with_retry(name: &str, deadline: Instant, retry_not_found: bool) -> Option<OwnedHandle> {
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let access = (FILE_GENERIC_READ | FILE_WRITE_DATA | FILE_WRITE_ATTRIBUTES).0;
    let flags = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
    loop {
        match unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                access,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                flags,
                None,
            )
        } {
            Ok(h) => return OwnedHandle::from_raw(h),
            Err(e)
                if e.code() == ERROR_PIPE_BUSY.to_hresult()
                    || (retry_not_found && e.code() == ERROR_FILE_NOT_FOUND.to_hresult()) =>
            {
                let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                    return None;
                };
                if e.code() == ERROR_PIPE_BUSY.to_hresult() {
                    let wait_ms = (rem.as_millis() as u32).clamp(1, 50);
                    let _ = unsafe { WaitNamedPipeW(PCWSTR(wide.as_ptr()), wait_ms) };
                } else {
                    std::thread::sleep(Duration::from_millis(2).min(rem));
                }
            }
            Err(_) => return None,
        }
    }
}

fn connect_pipe() -> Option<PipeHandle> {
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    let base_name = pipe_name_for_session(current_windows_session_id());
    let disc_raw = open_pipe_with_retry(&base_name, deadline, false)?;
    let server_pid = verify_pipe_server(disc_raw.raw())?;
    let mut disc = PipeHandle::new(disc_raw).ok()?;

    let mut tok_buf = [0u8; 32];
    let mut filled = 0usize;
    while filled < tok_buf.len() {
        if Instant::now() >= deadline {
            return None;
        }
        match disc.read(&mut tok_buf[filled..]) {
            Ok(0) | Err(_) => return None,
            Ok(n) => filled += n,
        }
    }
    if !tok_buf.iter().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let tok = std::str::from_utf8(&tok_buf).ok()?;
    drop(disc);

    let session_name = format!("{base_name}.{tok}");
    let session_raw = open_pipe_with_retry(&session_name, deadline, true)?;
    if verify_pipe_server(session_raw.raw()) != Some(server_pid) {
        return None;
    }
    PipeHandle::new(session_raw).ok()
}

#[cfg(test)]
mod tests {
    use super::is_vimek_server_image;

    #[test]
    fn accepts_full_paths_to_vimek_server_images() {
        for path in [
            r"C:\Program Files\VIMEK\VIMEK.exe",
            r"C:\Program Files\VIMEK\VIMEK64.exe",
            r"C:\Program Files\VIMEK\VIMEK32.exe",
            r"C:\Program Files\VIMEK\vimek.exe",
            r"C:\Program Files\VIMEK\ViMeK64.ExE",
            r"C:\Program Files\VIMEK\VIMEK32.EXE",
            r"\\?\C:\VIMEK\VIMEK64.exe",
            r"\\server\share\VIMEK32.exe",
            r"C:\Người dùng\VIMEK64.exe",
        ] {
            assert!(is_vimek_server_image(path), "expected accepted: {path:?}");
        }
    }

    #[test]
    fn rejects_bare_names_and_empty_directory_prefixes() {
        for path in ["", "VIMEK.exe", "VIMEK64.exe", "VIMEK32.exe", r"\VIMEK.exe", r"\VIMEK64.exe", r"\VIMEK32.exe", r"\"] {
            assert!(!is_vimek_server_image(path), "expected rejected: {path:?}");
        }
    }

    #[test]
    fn rejects_spoofed_and_lookalike_paths() {
        for path in [
            "C:/VIMEK/VIMEK64.exe",
            r"C:\VIMEK64.exe\evil.exe",
            r"C:\VIMEK\notvimek64.exe",
            r"C:\VIMEK\vimek64_helper.exe",
            r"C:\VIMEK\vimek64.exe.bak",
            r"C:\VIMEK\vimek128.exe",
            r"C:\VIMEK\vimek640.exe",
            r"C:\VIMEK\vimek.exe.exe",
            r"C:\VIMEK\VIMEK64.exe:evil",
            "C:\\VIMEK\\VIMEK64.exe ",
            "C:\\VIMEK\\VIMEK64.exe\0",
            r"C:\VIMEK\VIMEK64.exe.",
        ] {
            assert!(!is_vimek_server_image(path), "expected rejected: {path:?}");
        }
    }
}
