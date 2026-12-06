//! The check against a server on this machine that answers once.

use celesta_update::{CheckError, Outcome, Version, check_at, fetch_releases_within, user_agent};
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const FIXTURE: &[u8] = include_bytes!("fixtures/releases.json");

/// A server that answers its first request with `status` and `body`, and
/// hands back the request's head.
fn serve_once(status: &str, body: Vec<u8>) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/releases", listener.local_addr().unwrap());
    let status = status.to_owned();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let head = read_head(&mut stream);
        let _ = sender.send(head);
        let mut response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        response.extend_from_slice(&body);
        let _ = stream.write_all(&response);
    });
    (url, receiver)
}

fn read_head(stream: &mut TcpStream) -> String {
    let mut head = Vec::new();
    let mut byte = [0; 1];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
        head.push(byte[0]);
    }
    String::from_utf8_lossy(&head).into_owned()
}

fn version(text: &str) -> Version {
    text.parse().unwrap()
}

#[test]
fn sends_only_the_documented_headers() {
    let (url, request) = serve_once("200 OK", FIXTURE.to_vec());
    check_at(&url, &version("0.11.0"), false).unwrap();
    let head = request.recv().unwrap().to_ascii_lowercase();
    assert!(head.starts_with("get /releases "), "{head}");
    assert!(
        head.contains(&format!(
            "user-agent: {}\r\n",
            user_agent().to_ascii_lowercase()
        )),
        "{head}"
    );
    assert!(
        head.contains("accept: application/vnd.github+json\r\n"),
        "{head}"
    );
    assert!(
        head.contains("x-github-api-version: 2022-11-28\r\n"),
        "{head}"
    );
    assert!(!head.contains("authorization:"), "{head}");
    assert!(!head.contains("cookie:"), "{head}");
}

#[test]
fn a_newer_release_is_available() {
    let (url, _request) = serve_once("200 OK", FIXTURE.to_vec());
    match check_at(&url, &version("0.11.0"), false).unwrap() {
        Outcome::Available(release) => assert_eq!(release.version, version("0.12.0")),
        Outcome::UpToDate => panic!("0.12.0 is newer"),
    }
}

#[test]
fn up_to_date() {
    let (url, _request) = serve_once("200 OK", FIXTURE.to_vec());
    assert!(matches!(
        check_at(&url, &version("0.12.0"), false).unwrap(),
        Outcome::UpToDate
    ));
}

#[test]
fn an_error_status_is_reported() {
    let (url, _request) = serve_once("403 Forbidden", b"{\"message\":\"rate limited\"}".to_vec());
    assert!(matches!(
        check_at(&url, &version("0.11.0"), false),
        Err(CheckError::Status(403))
    ));
}

#[test]
fn a_closed_port_is_a_request_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/releases", listener.local_addr().unwrap());
    drop(listener);
    assert!(matches!(
        check_at(&url, &version("0.11.0"), false),
        Err(CheckError::Request(_))
    ));
}

#[test]
fn an_oversized_body_is_refused() {
    let mut body = b"[".to_vec();
    body.resize(5 * 1024 * 1024, b' ');
    body.push(b']');
    let (url, _request) = serve_once("200 OK", body);
    assert!(matches!(
        check_at(&url, &version("0.11.0"), false),
        Err(CheckError::Body(_))
    ));
}

#[test]
fn a_silent_server_times_out() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/releases", listener.local_addr().unwrap());
    // Accepts, reads the request, and never answers.
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_head(&mut stream);
        thread::sleep(Duration::from_secs(30));
    });
    let started = Instant::now();
    let result = fetch_releases_within(&url, Duration::from_millis(300));
    assert!(matches!(result, Err(CheckError::Request(_))), "{result:?}");
    assert!(started.elapsed() < Duration::from_secs(5));
}
