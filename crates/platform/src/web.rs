//! Fetching documents, and new versions of the program.
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::{ERROR_FILE_TOO_LARGE, E_INVALIDARG};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;

pub fn get(url: &str) -> Result<String> {
    get_up_to(url, LIMIT)
}
/// The same for what may be longer.
pub fn get_up_to(url: &str, limit: usize) -> Result<String> {
    fetch(url, limit, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// What is longer than `limit` bytes is an error: a part of it could be taken for the whole. `so_far` hears how many there are.
pub fn fetch(url: &str, limit: usize, so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    let (code, out) = request(url, None, limit, so_far)?;
    if code != 200 {
        return Err(Error::new(status(code), format!("HTTP {code}")));
    }
    Ok(out)
}
/// Send a document in JSON. `heads` are lines for the head of the request. Returns the status and what came with it, whatever that
/// is. It never goes on to another address: these lines can hold a key.
pub fn post(url: &str, heads: &[(&str, &str)], body: &str) -> Result<(u32, String)> {
    let clean = |s: &str| !s.bytes().any(|b| b.is_ascii_control());
    if !heads.iter().all(|(k, v)| clean(k) && clean(v)) {
        return Err(E_INVALIDARG.into());
    }
    let mut all = String::from("Content-Type: application/json; charset=UTF-8\r\n");
    heads.iter().for_each(|(k, v)| all += &format!("{k}: {v}\r\n"));
    request(url, Some((&all, body.as_bytes())), LIMIT, |_| {}).map(|(code, b)| (code, String::from_utf8_lossy(&b).into_owned()))
}
/// Get a document, or send one. What comes with an error is only read after sending.
fn request(url: &str, send: Option<(&str, &[u8])>, limit: usize, mut so_far: impl FnMut(usize)) -> Result<(u32, Vec<u8>)> {
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        // A length of 0 tells WinHTTP to look for a terminating NUL, which wide does not have.
        if wide.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        // Nothing the shell fetches has a reason to travel unencrypted.
        if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err(E_INVALIDARG.into());
        }
        let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
        // SAFETY: the host pointer lies inside wide, which outlives this block.
        let after = u.lpszHostName.0.offset_from(wide.as_ptr()) as usize + u.dwHostNameLength as usize;
        let path = HSTRING::from_wide(&request_path(&wide[after..]));
        let agent = HSTRING::from(concat!("smooth-v2/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        // What is sent is worked on before the answer begins.
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, if send.is_some() { 40000 } else { 10000 })?;
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s.0, &host, u.nPort, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, if send.is_some() { w!("POST") } else { w!("GET") }, &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        match send {
            Some((heads, body)) => {
                let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
                WinHttpSetOption(Some(r.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never))?;
                let heads: Vec<u16> = heads.encode_utf16().collect();
                let n = body.len() as u32;
                WinHttpSendRequest(r.0, Some(&heads), Some(body.as_ptr() as _), n, n, 0)?;
            }
            None => WinHttpSendRequest(r.0, None, None, 0, 0, 0)?,
        }
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 && send.is_none() {
            return Ok((code, vec![]));
        }
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 {
                break;
            }
            if out.len() + n as usize > limit {
                return Err(ERROR_FILE_TOO_LARGE.into());
            }
            out.extend_from_slice(&b[..n as usize]);
            so_far(out.len());
        }
        Ok((code, out))
    }
}

/// What follows the host in a URL, as the path of a request: `:port` is dropped, a missing path
/// becomes `/` (also before a query), and the `#fragment` is never sent.
fn request_path(rest: &[u16]) -> Vec<u16> {
    let rest = rest.strip_prefix(&[b':' as u16]).map_or(rest, |r| {
        let n = r.iter().take_while(|c| (b'0' as u16..=b'9' as u16).contains(c)).count();
        &r[n..]
    });
    let rest = &rest[..rest.iter().position(|c| *c == b'#' as u16).unwrap_or(rest.len())];
    let mut out = vec![];
    if rest.first() != Some(&(b'/' as u16)) {
        out.push(b'/' as u16);
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn path(s: &str) -> String {
        String::from_utf16(&request_path(&s.encode_utf16().collect::<Vec<_>>())).unwrap()
    }
    #[test]
    fn a_missing_path_is_the_root() {
        assert_eq!(path(""), "/");
        assert_eq!(path("?ics=1"), "/?ics=1");
        assert_eq!(path(":8443"), "/");
        assert_eq!(path(":8443?x=1#f"), "/?x=1");
    }
    #[test]
    fn paths_stay_and_fragments_go() {
        assert_eq!(path("/a/b?x=1#frag"), "/a/b?x=1");
        assert_eq!(path(":443/cal.ics#top"), "/cal.ics");
    }
    #[test]
    fn only_https_is_fetched() {
        assert!(fetch("http://example.com/a", 10, |_| {}).is_err());
        assert!(fetch("", 10, |_| {}).is_err());
        assert!(post("http://example.com/a", &[], "{}").is_err());
        assert!(post("https://example.com/a", &[("Key", "a\r\nb")], "{}").is_err(), "one line is one line");
    }

    /// Asks Mozilla for 32 MB.
    #[test]
    #[ignore]
    fn the_model_for_translating_is_still_there() {
        for p in smooth_core::translate::PARTS {
            let b = fetch(p.url, p.size, |_| {}).unwrap();
            assert_eq!((b.len(), crate::util::sha256(&b).as_str()), (p.size, p.sum), "{}", p.name);
        }
    }
}
