//! `flopdy serve <books> <site> <port>`: the demo server (post-office requirement 4).
//!
//! `GET /books`, `POST /answer` (at most 16 KB), `GET /reply/<id>/OPEN.HTM`,
//! `GET /reply/<id>/flopdy.img`, and static files from the site folder only. Plain `std::net`:
//! five routes do not need an HTTP dependency. One thread per connection, one answer at a time
//! (an answer needs a few hundred MB). Replies are kept in memory by the id of their Request.

#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::img::{Cache, FileEncoder, PictureSource};
use crate::ingest::PictureKind;
use crate::library::{Library, Request};
use crate::post::{self, json_string, AnswerError, DISK_KB};

pub const USAGE: &str = "usage: flopdy serve <books> <site> <port>";
/// Largest request body `POST /answer` takes.
pub const MAX_BODY: usize = 16 * 1024;
const MAX_HEAD: usize = 16 * 1024;
const KEEP_REPLIES: usize = 6;

pub struct Resp {
    pub status: u16,
    pub ctype: String,
    pub body: Vec<u8>,
    pub extra: Vec<(&'static str, String)>,
}

impl Resp {
    fn new(status: u16, ctype: &str, body: impl Into<Vec<u8>>) -> Resp {
        Resp { status, ctype: ctype.to_string(), body: body.into(), extra: vec![] }
    }
    fn json(status: u16, body: String) -> Resp {
        Resp::new(status, "application/json; charset=utf-8", body)
    }
    fn error(status: u16, msg: &str) -> Resp {
        Resp::json(status, format!("{{\"error\":{}}}", json_string(msg)))
    }
    fn not_found() -> Resp {
        Resp::error(404, "not found")
    }
}

struct Stored {
    open: Vec<u8>,
    image: Vec<u8>,
}

pub struct State {
    lib: Library,
    enc: Box<dyn PictureSource + Send + Sync>,
    formulas: HashMap<String, String>,
    site: PathBuf,
    books_json: String,
    replies: Mutex<(HashMap<String, Arc<Stored>>, VecDeque<String>)>,
    answering: Mutex<()>,
}

impl State {
    pub fn new(lib: Library, enc: Box<dyn PictureSource + Send + Sync>, formulas: HashMap<String, String>, site: &Path) -> std::io::Result<State> {
        let books_json = books_json(&lib);
        Ok(State {
            lib,
            enc,
            formulas,
            site: site.canonicalize()?,
            books_json,
            replies: Mutex::new((HashMap::new(), VecDeque::new())),
            answering: Mutex::new(()),
        })
    }
}

/// `GET /books`: books, chapters and Sections as JSON.
fn books_json(lib: &Library) -> String {
    let books: Vec<String> = lib
        .books
        .iter()
        .map(|b| {
            let chapters: Vec<String> = b
                .chapters
                .iter()
                .map(|c| {
                    let secs: Vec<String> = (c.from..=c.to)
                        .map(|n| {
                            let s = lib.section(n).expect("chapters stay inside the Library");
                            let count = |k| s.pictures.iter().filter(|p| p.kind == k).count();
                            format!(
                                "{{\"n\":{n},\"title\":{},\"words\":{},\"figures\":{},\"formulas\":{}}}",
                                json_string(&s.title),
                                s.words,
                                count(PictureKind::Figure),
                                count(PictureKind::Formula)
                            )
                        })
                        .collect();
                    format!("{{\"title\":{},\"from\":{},\"to\":{},\"sections\":[{}]}}", json_string(&c.title), c.from, c.to, secs.join(","))
                })
                .collect();
            format!("{{\"name\":{},\"chapters\":[{}]}}", json_string(b.name), chapters.join(","))
        })
        .collect();
    format!("{{\"total\":{},\"capacity_kb\":{DISK_KB},\"books\":[{}]}}", lib.len(), books.join(","))
}

fn reply_id(req: &Request) -> String {
    Sha256::digest(req.to_text().as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

fn answer(st: &State, body: &[u8]) -> Resp {
    if body.len() > MAX_BODY {
        return Resp::error(413, "the request is longer than 16 KB");
    }
    let req = Request::parse(&String::from_utf8_lossy(body));
    let id = reply_id(&req);
    let _one_at_a_time = st.answering.lock().unwrap_or_else(|e| e.into_inner());
    let assets = crate::bench::assets(&st.formulas);
    let reply = match post::answer(&st.lib, &req, st.enc.as_ref(), &assets) {
        Ok(r) => r,
        Err(e @ AnswerError::NothingPicked { .. }) => return Resp::error(400, &e.to_string()),
        Err(e) => return Resp::error(500, &e.to_string()),
    };
    let image = match reply.image() {
        Ok(i) => i,
        Err(e) => return Resp::error(500, &e.to_string()),
    };
    {
        let mut r = st.replies.lock().unwrap_or_else(|e| e.into_inner());
        if r.0.insert(id.clone(), Arc::new(Stored { open: reply.open_htm().to_vec(), image })).is_none() {
            r.1.push_back(id.clone());
        }
        while r.1.len() > KEEP_REPLIES {
            if let Some(old) = r.1.pop_front() {
                r.0.remove(&old);
            }
        }
    }
    let ranges = |v: &[usize]| crate::library::Ranges::from_numbers(v.iter().copied()).to_text();
    Resp::json(
        200,
        format!(
            "{{\"id\":\"{id}\",\"mode\":\"{}\",\"sent\":{},\"next\":{},\"sent_sections\":\"{}\",\"next_sections\":\"{}\",\"words\":{},\"figures\":{},\"drawings\":{},\"formulas\":{},\"formulas_text\":{},\"used_kb\":{:.1},\"capacity_kb\":{DISK_KB},\"open\":\"/reply/{id}/OPEN.HTM\",\"image\":\"/reply/{id}/flopdy.img\"}}",
            reply.mode.as_str(),
            reply.sent.len(),
            reply.next.len(),
            ranges(&reply.sent),
            ranges(&reply.next),
            reply.words,
            reply.figures,
            reply.drawings,
            reply.formulas,
            reply.formulas_text,
            reply.used_kb()
        ),
    )
}

fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("html") => "text/html; charset=utf-8",
        // the pages of the disks are windows-1252
        Some("htm") => "text/html; charset=windows-1252",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("txt") | Some("md") => "text/plain; charset=utf-8",
        Some("img") => "application/octet-stream",
        _ => "application/octet-stream",
    }
}

/// A file under the site folder, or `None`. Any `..`, backslash or NUL gives `None`, and the
/// canonical path must stay inside the folder (so a symlink cannot lead out).
pub fn static_file(site: &Path, url_path: &str) -> Option<PathBuf> {
    let p = percent_decode(url_path)?;
    if p.contains('\\') || p.contains('\0') || p.split('/').any(|seg| seg == "..") {
        return None;
    }
    let rel = p.trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    let full = site.join(rel).canonicalize().ok()?;
    (full.starts_with(site) && full.is_file()).then_some(full)
}

pub fn route(st: &State, method: &str, target: &str, body: &[u8]) -> Resp {
    let path = target.split(['?', '#']).next().unwrap_or("");
    match (method, path) {
        ("GET", "/books") => return Resp::json(200, st.books_json.clone()),
        ("POST", "/answer") => return answer(st, body),
        (_, "/answer") | (_, "/books") => return Resp::error(405, "wrong method"),
        _ => {}
    }
    if let Some(rest) = path.strip_prefix("/reply/") {
        if method != "GET" {
            return Resp::error(405, "wrong method");
        }
        let Some((id, file)) = rest.split_once('/') else { return Resp::not_found() };
        if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Resp::not_found();
        }
        let stored = st.replies.lock().unwrap_or_else(|e| e.into_inner()).0.get(id).cloned();
        return match (stored, file) {
            (Some(s), "OPEN.HTM") => Resp::new(200, "text/html; charset=windows-1252", s.open.clone()),
            (Some(s), "flopdy.img") => {
                let mut r = Resp::new(200, "application/octet-stream", s.image.clone());
                r.extra.push(("Content-Disposition", "attachment; filename=\"flopdy.img\"".to_string()));
                r
            }
            _ => Resp::not_found(),
        };
    }
    if method != "GET" {
        return Resp::error(405, "wrong method");
    }
    match static_file(&st.site, path).and_then(|f| std::fs::read(&f).ok().map(|b| (f, b))) {
        Some((f, bytes)) => Resp::new(200, content_type(&f), bytes),
        None => Resp::not_found(),
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Internal Server Error",
    }
}

/// Reads one request from the stream, answers it, closes.
pub fn handle(st: &State, mut s: TcpStream) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEAD {
            return write_resp(&mut s, Resp::error(400, "request head too long"));
        }
        let n = s.read(&mut chunk)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.lines();
    let mut first = lines.next().unwrap_or("").split_whitespace();
    let (Some(method), Some(target)) = (first.next(), first.next()) else {
        return write_resp(&mut s, Resp::error(400, "bad request line"));
    };
    let len = lines
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if len > MAX_BODY {
        return write_resp(&mut s, Resp::error(413, "the request is longer than 16 KB"));
    }
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < len {
        let n = s.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(len);
    write_resp(&mut s, route(st, method, target, &body))
}

fn write_resp(s: &mut TcpStream, r: Resp) -> std::io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n",
        r.status,
        reason(r.status),
        r.ctype,
        r.body.len()
    );
    for (k, v) in &r.extra {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    s.write_all(head.as_bytes())?;
    s.write_all(&r.body)?;
    s.flush()
}

/// `flopdy serve <books> <site> <port>`. Returns the exit code (it only returns on a start-up error).
pub fn cli(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.len() != 3 {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    }
    let Ok(port) = args[2].parse::<u16>() else {
        let _ = writeln!(err, "{USAGE}\nport must be a number from 0 to 65535");
        return 2;
    };
    let books = Path::new(&args[0]);
    let lib = match Library::load(books) {
        Ok(l) => l,
        Err(e) => {
            let _ = writeln!(err, "{}: {e}", books.display());
            return 1;
        }
    };
    let formulas = match crate::bench::load_formulas("3b") {
        Ok(f) => f,
        Err(e) => {
            let _ = writeln!(err, "error: formulas/gr10-maths.tsv: {e}");
            return 1;
        }
    };
    let cache = books.parent().map(|p| p.join("cache")).unwrap_or_else(|| "cache".into());
    let st = match State::new(lib, Box::new(FileEncoder { cache: Cache::new(cache) }), formulas, Path::new(&args[1])) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            let _ = writeln!(err, "{}: {e}", args[1]);
            return 1;
        }
    };
    let listener = match TcpListener::bind(("0.0.0.0", port)) {
        Ok(l) => l,
        Err(e) => {
            let _ = writeln!(err, "cannot listen on port {port}: {e}");
            return 1;
        }
    };
    let _ = writeln!(out, "Flopdy post office on http://localhost:{port}/ ({} Sections)", st.lib.len());
    let _ = out.flush();
    for conn in listener.incoming().flatten() {
        let st = Arc::clone(&st);
        std::thread::spawn(move || {
            let _ = handle(&st, conn);
        });
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::post::tests::{library, NoPictures};

    fn state(site: &Path) -> State {
        State::new(library(8), Box::new(NoPictures), HashMap::new(), site).unwrap()
    }

    fn site() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("site/disks")).unwrap();
        std::fs::write(d.path().join("site/index.html"), "<h1>hello</h1>").unwrap();
        std::fs::write(d.path().join("site/disks/OPEN.HTM"), "page").unwrap();
        std::fs::write(d.path().join("secret.txt"), "secret").unwrap();
        d
    }

    #[test]
    fn serve_books_lists_chapters_and_sections() {
        let d = site();
        let st = state(&d.path().join("site"));
        let r = route(&st, "GET", "/books", b"");
        let j = String::from_utf8(r.body).unwrap();
        assert_eq!(r.status, 200);
        assert!(j.starts_with("{\"total\":8,") && j.contains("\"name\":\"Test book\"") && j.contains("\"title\":\"Chapter 1\""), "{j}");
        // titles are JSON-escaped (`/` too, so a script can never be closed from a title)
        assert!(j.contains("Title 1 <b>&"), "{j}");
        assert!(j.contains("\"n\":8,"));
    }

    #[test]
    fn serve_answer_makes_a_reply_that_can_be_fetched() {
        let d = site();
        let st = state(&d.path().join("site"));
        let r = route(&st, "POST", "/answer", b"pick: 2-4\nmode: text\nhave: 3");
        let j = String::from_utf8(r.body).unwrap();
        assert_eq!(r.status, 200, "{j}");
        assert!(j.contains("\"sent\":2,\"next\":0,\"sent_sections\":\"2,4\"") && j.contains("\"mode\":\"text\""), "{j}");
        let id = &j[j.find("\"id\":\"").unwrap() + 6..][..16];
        let open = route(&st, "GET", &format!("/reply/{id}/OPEN.HTM"), b"");
        assert_eq!((open.status, open.ctype.as_str()), (200, "text/html; charset=windows-1252"));
        assert!(open.body.starts_with(b"<!doctype html>"));
        let img = route(&st, "GET", &format!("/reply/{id}/flopdy.img"), b"");
        assert_eq!((img.status, img.body.len()), (200, 1_474_560));
        assert!(img.extra.iter().any(|(k, v)| *k == "Content-Disposition" && v.contains("flopdy.img")));
        // the same request gives the same id
        let again = String::from_utf8(route(&st, "POST", "/answer", b"have: 3\nmode: text\npick: 2-4").body).unwrap();
        assert!(again.contains(id));
        for bad in [format!("/reply/{id}/other"), "/reply/0123456789abcdef/OPEN.HTM".to_string(), "/reply/xyz/OPEN.HTM".to_string(), format!("/reply/{id}")] {
            assert_eq!(route(&st, "GET", &bad, b"").status, 404, "{bad}");
        }
    }

    #[test]
    fn serve_answer_refuses_nothing_picked_and_long_requests() {
        let d = site();
        let st = state(&d.path().join("site"));
        let none = route(&st, "POST", "/answer", b"mode: full");
        assert_eq!(none.status, 400);
        assert!(String::from_utf8(none.body).unwrap().contains("picks nothing"));
        let big = vec![b'x'; MAX_BODY + 1];
        assert_eq!(route(&st, "POST", "/answer", &big).status, 413);
        assert_eq!(route(&st, "GET", "/answer", b"").status, 405);
        assert_eq!(route(&st, "DELETE", "/books", b"").status, 405);
    }

    #[test]
    fn serve_static_files_come_from_the_site_folder_only() {
        let d = site();
        let st = state(&d.path().join("site"));
        let ok = route(&st, "GET", "/", b"");
        assert_eq!((ok.status, ok.body), (200, b"<h1>hello</h1>".to_vec()));
        assert_eq!(route(&st, "GET", "/disks/OPEN.HTM?x=1", b"").ctype, "text/html; charset=windows-1252");
        for bad in [
            "/../secret.txt", "/%2e%2e/secret.txt", "/%2E%2E%2Fsecret.txt", "/disks/../../secret.txt", "/a/../index.html",
            "/..%2fsecret.txt", "/..\\secret.txt", "/%00", "/missing.html", "/disks", "/%ff",
        ] {
            assert_eq!(route(&st, "GET", bad, b"").status, 404, "{bad}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(d.path().join("secret.txt"), d.path().join("site/link.txt")).unwrap();
            assert_eq!(route(&st, "GET", "/link.txt", b"").status, 404, "a symlink cannot lead out of the folder");
        }
    }

    #[test]
    fn serve_over_a_real_socket() {
        let d = site();
        let st = Arc::new(state(&d.path().join("site")));
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let st2 = Arc::clone(&st);
        let t = std::thread::spawn(move || {
            for _ in 0..3 {
                let (c, _) = l.accept().unwrap();
                handle(&st2, c).unwrap();
            }
        });
        let ask = |raw: &str| {
            let mut c = TcpStream::connect(addr).unwrap();
            c.write_all(raw.as_bytes()).unwrap();
            let mut out = Vec::new();
            c.read_to_end(&mut out).unwrap();
            String::from_utf8_lossy(&out).into_owned()
        };
        let a = ask("GET / HTTP/1.1\r\nHost: x\r\n\r\n");
        assert!(a.starts_with("HTTP/1.1 200 OK") && a.contains("Content-Length: 14") && a.ends_with("<h1>hello</h1>"), "{a}");
        let body = "pick: 1-2\n";
        let b = ask(&format!("POST /answer HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}", body.len()));
        assert!(b.starts_with("HTTP/1.1 200 OK") && b.contains("\"sent\":2"), "{b}");
        let c = ask("POST /answer HTTP/1.1\r\nContent-Length: 99999\r\n\r\n");
        assert!(c.starts_with("HTTP/1.1 413"), "{c}");
        t.join().unwrap();
    }

    #[test]
    fn serve_cli_usage_and_bad_arguments() {
        let run = |a: &[&str]| {
            let (mut o, mut e) = (Vec::new(), Vec::new());
            let c = cli(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &mut o, &mut e);
            (c, String::from_utf8(e).unwrap())
        };
        assert_eq!(run(&[]).0, 2);
        assert!(run(&["a", "b", "notaport"]).1.contains("port must be a number"));
        let (c, e) = run(&["/definitely/missing", "site", "0"]);
        assert_eq!(c, 1);
        assert!(e.contains("/definitely/missing"), "{e}");
    }
}
