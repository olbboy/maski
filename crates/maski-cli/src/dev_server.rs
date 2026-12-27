//! `POST /api/<method>` with a JSON body, on the loopback address only.
use maski_core::{Error, Maski, Result, api};
use serde_json::{Value, json};
use std::io::Read;
use std::sync::Arc;
use tiny_http::{Header, Request, Response, Server};

pub fn serve(m: &Arc<Maski>, port: u16) -> Result<()> {
    let server = Server::http(("127.0.0.1", port)).map_err(|e| Error::new("dev.notStarted", e.to_string()))?;
    eprintln!("maski dev server: http://127.0.0.1:{port}");
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Ok(r) = server.recv() {
                    handle(m, r, port);
                }
            });
        }
    });
    Ok(())
}

fn handle(m: &Arc<Maski>, mut r: Request, port: u16) {
    let header = |name: &str| {
        let found = r.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name));
        found.map(|h| h.value.as_str().to_string()).unwrap_or_default()
    };
    // A web page can reach loopback. The custom header forces a preflight this server never answers,
    // and the host check stops a name that was rebound to 127.0.0.1.
    let host = header("host");
    let local = [format!("127.0.0.1:{port}"), format!("localhost:{port}")].contains(&host);
    let (status, body) = if !local || header("x-maski") != "1" || r.method().as_str() != "POST" {
        (403, json!({"code": "dev.refused", "detail": ""}))
    } else {
        let mut text = String::new();
        let read = r.as_reader().take(64 << 20).read_to_string(&mut text);
        let params = read.ok().and_then(|_| serde_json::from_str::<Value>(&text).ok()).unwrap_or(json!({}));
        let method = r.url().trim_start_matches("/api/").to_string();
        match api::call(m, &method, &params) {
            Ok(v) => (200, v),
            Err(e) => (400, json!(e)),
        }
    };
    let json = Header::from_bytes("content-type", "application/json").expect("static header");
    let _ = r.respond(Response::from_string(body.to_string()).with_status_code(status).with_header(json));
}
