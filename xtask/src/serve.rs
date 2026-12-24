use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::{Component, Path, PathBuf},
    thread,
};

use crate::Result;

/// Serves a folder to this computer only. It is for development, not for hosting the game.
pub fn serve(folder: &Path, port: u16) -> Result<()> {
    if !folder.join("index.html").is_file() {
        return Err(format!(
            "{} is not built. Run `cargo xtask web` first.",
            folder.display()
        )
        .into());
    }
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    println!("http://127.0.0.1:{port}/");
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let folder = folder.to_path_buf();
        thread::spawn(move || {
            // A browser may hang up halfway, which is no reason to stop serving.
            let _ = answer(stream, &folder);
        });
    }
    Ok(())
}

/// Answers one request after the other on the same connection. Browsers on Windows sometimes fail to
/// open a new one while many tests run, so they should need few.
fn answer(stream: TcpStream, folder: &Path) -> std::io::Result<()> {
    // Small answers would otherwise wait for more to send.
    stream.set_nodelay(true)?;
    let mut lines = BufReader::new(&stream).lines();
    while let Some(request) = lines.next().transpose()? {
        // Read the headers to the end, or they would look like the next request.
        while lines
            .next()
            .transpose()?
            .is_some_and(|line| !line.is_empty())
        {}
        let file = file_for(&request, folder);
        let (status, kind, body) = match file.and_then(|path| Some((fs::read(&path).ok()?, path))) {
            Some((body, path)) => ("200 OK", content_type(&path), body),
            None => ("404 Not Found", "text/plain", b"Not found".to_vec()),
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\n\r\n",
            body.len()
        );
        (&stream).write_all(&[head.as_bytes(), &body].concat())?;
    }
    Ok(())
}

/// Finds the requested file, and refuses any path that leaves the folder.
fn file_for(request: &str, folder: &Path) -> Option<PathBuf> {
    let path = request.strip_prefix("GET /")?.split([' ', '?']).next()?;
    let path = Path::new(if path.is_empty() { "index.html" } else { path });
    path.components()
        .all(|part| matches!(part, Component::Normal(_)))
        .then(|| folder.join(path))
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("wasm") => "application/wasm",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requested(line: &str) -> Option<PathBuf> {
        file_for(line, Path::new("site"))
    }

    #[test]
    fn serves_the_page_for_the_root_address() {
        assert_eq!(
            requested("GET / HTTP/1.1"),
            Some(PathBuf::from("site/index.html"))
        );
        assert_eq!(
            requested("GET /a/b.js?v=1 HTTP/1.1"),
            Some(PathBuf::from("site/a/b.js"))
        );
    }

    #[test]
    fn answers_twice_on_one_connection() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a free port");
        let mut client = TcpStream::connect(listener.local_addr().expect("its address")).unwrap();
        let (stream, _) = listener.accept().expect("a connection");
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        let server = thread::spawn(move || answer(stream, folder));
        let request = "GET /Cargo.toml HTTP/1.1\r\nHost: here\r\n\r\n";
        client.write_all(request.repeat(2).as_bytes()).unwrap();
        client.shutdown(std::net::Shutdown::Write).unwrap();
        let answers = std::io::read_to_string(client).unwrap();
        assert_eq!(answers.matches("200 OK").count(), 2, "{answers}");
        server.join().unwrap().unwrap();
    }

    #[test]
    fn never_leaves_the_folder() {
        for line in [
            "GET /../Cargo.toml HTTP/1.1",
            "GET /a/../../Cargo.toml HTTP/1.1",
            "GET //etc/passwd HTTP/1.1",
            "POST / HTTP/1.1",
            "",
        ] {
            assert_eq!(requested(line), None, "{line}");
        }
    }
}
