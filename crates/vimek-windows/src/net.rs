//! HTTPS over WinHTTP (no extra library): data sharing and update checks.

use std::io::Write;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

/// A URL split for WinHTTP: (secure, host, port, path with query).
pub fn split_url(url: &str) -> Option<(bool, String, u16, String)> {
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return None;
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (authority, if secure { 443 } else { 80 }),
    };
    if host.is_empty() {
        return None;
    }
    Some((secure, host.into(), port, path))
}

struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// Sends one request and streams the response body into `sink`, refusing more than `max_bytes`.
/// Returns the HTTP status, `None` on a network error or an oversized body. Redirects are followed
/// (never from HTTPS to HTTP). `headers`: extra header lines, each ending in `\r\n`.
pub fn request(method: &str, url: &str, headers: &str, body: &[u8], max_bytes: u64, sink: &mut dyn Write) -> Option<u16> {
    send(method, url, headers, body, max_bytes, sink, true)
}

fn send(method: &str, url: &str, headers: &str, body: &[u8], max_bytes: u64, sink: &mut dyn Write, follow: bool) -> Option<u16> {
    let (secure, host, port, path) = split_url(url)?;
    unsafe {
        let agent = HSTRING::from(format!("VIMEK/{}", env!("CARGO_PKG_VERSION")));
        let session = Handle(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        if session.0.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(session.0, 5_000, 5_000, 15_000, 15_000);
        let connect = Handle(WinHttpConnect(session.0, &HSTRING::from(host), port, 0));
        if connect.0.is_null() {
            return None;
        }
        let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            &HSTRING::from(method),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ));
        if request.0.is_null() {
            return None;
        }
        if !follow {
            // A redirect would resend the headers (an install token) to another address.
            let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
            WinHttpSetOption(Some(request.0 as *const _), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never)).ok()?;
        }
        let header_wide: Vec<u16> = headers.encode_utf16().collect();
        let header_arg = (!header_wide.is_empty()).then_some(header_wide.as_slice());
        let body_ptr = (!body.is_empty()).then_some(body.as_ptr() as *const core::ffi::c_void);
        WinHttpSendRequest(request.0, header_arg, body_ptr, body.len() as u32, body.len() as u32, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let mut code = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let mut index = 0u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut code as *mut u32 as *mut _),
            &mut size,
            &mut index,
        )
        .ok()?;
        let mut total = 0u64;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            WinHttpReadData(request.0, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut read).ok()?;
            if read == 0 {
                break;
            }
            total += u64::from(read);
            if total > max_bytes {
                return None;
            }
            sink.write_all(&buf[..read as usize]).ok()?;
        }
        u16::try_from(code).ok()
    }
}

/// GET into memory.
pub fn get(url: &str, headers: &str, max_bytes: u64) -> Option<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    let status = request("GET", url, headers, &[], max_bytes, &mut out)?;
    Some((status, out))
}

/// POST JSON, never following a redirect; the status only.
pub fn post_json(url: &str, headers: &str, body: &str) -> Option<u16> {
    let headers = format!("Content-Type: application/json\r\n{headers}");
    send("POST", url, &headers, body.as_bytes(), 64 * 1024, &mut std::io::sink(), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(
            split_url("https://api.github.com/repos/a/b/releases/latest"),
            Some((true, "api.github.com".into(), 443, "/repos/a/b/releases/latest".into()))
        );
        assert_eq!(split_url("http://127.0.0.1:9000"), Some((false, "127.0.0.1".into(), 9000, "/".into())));
        assert_eq!(split_url("ftp://x"), None);
    }
}
