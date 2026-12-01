#![allow(dead_code)]
use serde_json::Value;
use std::{
    io::{Read, Write},
    net::TcpListener,
    process::{Command, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
pub struct Server {
    pub url: String,
    pub requests: Arc<Mutex<Vec<Value>>>,
    pub authorizations: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}
impl Server {
    pub fn new(replies: Vec<(u16, Value)>) -> Self {
        Self::with_headers(replies, String::new())
    }
    pub fn with_headers(replies: Vec<(u16, Value)>, response_headers: String) -> Self {
        Self::configured(replies, response_headers, false)
    }
    pub fn truncated_first(replies: Vec<(u16, Value)>) -> Self {
        Self::configured(replies, String::new(), true)
    }
    fn configured(
        replies: Vec<(u16, Value)>,
        response_headers: String,
        truncate_first: bool,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(vec![]));
        let stop = Arc::new(AtomicBool::new(false));
        let r = requests.clone();
        let authorizations = Arc::new(Mutex::new(vec![]));
        let a = authorizations.clone();
        let s = stop.clone();
        let handle = thread::spawn(move || {
            let mut replies = replies.into_iter();
            let mut first_response = true;
            'accept: while !s.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(2));
                    continue;
                };
                // Accepted sockets inherit nonblocking mode on macOS, unlike Linux.
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut bytes = vec![];
                let mut buf = [0; 4096];
                let split = loop {
                    let n = stream.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        eprintln!("fixture: ignoring a connection closed before HTTP headers");
                        continue 'accept;
                    }
                    bytes.extend_from_slice(&buf[..n]);
                    if let Some(p) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                        break p + 4;
                    }
                };
                let headers = String::from_utf8_lossy(&bytes[..split]);
                let authorization = headers
                    .lines()
                    .find_map(|l| {
                        l.split_once(':')
                            .filter(|(k, _)| k.eq_ignore_ascii_case("authorization"))
                            .map(|(_, v)| v.trim().to_owned())
                    })
                    .unwrap_or_default();
                let len = headers
                    .lines()
                    .find_map(|l| {
                        l.to_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap())
                    })
                    .unwrap_or(0);
                while bytes.len() < split + len {
                    let n = stream.read(&mut buf).unwrap();
                    if n == 0 {
                        break;
                    }
                    bytes.extend_from_slice(&buf[..n]);
                }
                a.lock().unwrap().push(authorization);
                r.lock()
                    .unwrap()
                    .push(serde_json::from_slice(&bytes[split..]).unwrap());
                let (status, body) = replies.next().unwrap_or((
                    500,
                    serde_json::json!({"errors":[{"message":"unexpected request"}]}),
                ));
                let body = body.to_string();
                let length = body.len()
                    + if first_response && truncate_first {
                        10
                    } else {
                        0
                    };
                first_response = false;
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} Response\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{response_headers}\r\n{body}",
                    length
                );
            }
        });
        Self {
            url,
            requests,
            authorizations,
            stop,
            handle: Some(handle),
        }
    }
    pub fn run(&self, args: &[&str]) -> Output {
        self.run_input(args, None, true)
    }
    pub fn run_input(&self, args: &[&str], input: Option<&str>, key: bool) -> Output {
        let dir = tempfile::tempdir().unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_lnr"));
        c.args(args)
            .env_remove("LINEAR_API_KEY")
            .env("XDG_CONFIG_HOME", dir.path())
            .env("XDG_CACHE_HOME", dir.path().join("cache"))
            .env("LNR_API_URL", &self.url)
            .env("NO_PROXY", "127.0.0.1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::piped());
        if key {
            c.env("LINEAR_API_KEY", "secret-test-key");
        }
        let mut child = c.spawn().unwrap();
        if let Some(input) = input {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(input.as_bytes())
                .unwrap();
        } else {
            drop(child.stdin.take());
        }
        child.wait_with_output().unwrap()
    }
    pub fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.handle.take().unwrap().join().unwrap();
    }
}
pub fn value(o: &Output) -> Value {
    serde_json::from_slice(&o.stdout).unwrap_or_else(|_| {
        panic!(
            "stdout={} stderr={}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    })
}
pub fn page(nodes: Value, more: bool, cursor: Option<&str>) -> Value {
    serde_json::json!({"nodes":nodes,"pageInfo":{"hasNextPage":more,"endCursor":cursor}})
}
/// Write a file-store config with the given (slug, key) workspaces; the first is the default.
#[cfg(unix)]
pub fn stored_workspaces(config: &std::path::Path, workspaces: &[(&str, &str)]) {
    use std::os::unix::fs::PermissionsExt;
    let dir = config.join("lnr");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let slugs: Vec<_> = workspaces
        .iter()
        .map(|(slug, _)| format!("{slug:?}"))
        .collect();
    std::fs::write(
        dir.join("config.toml"),
        format!(
            "default = {:?}\nworkspaces = [{}]\n",
            workspaces[0].0,
            slugs.join(", ")
        ),
    )
    .unwrap();
    let keys: serde_json::Map<_, _> = workspaces
        .iter()
        .map(|(slug, key)| (slug.to_string(), Value::from(*key)))
        .collect();
    let path = dir.join("credentials.json");
    std::fs::write(&path, Value::Object(keys).to_string()).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
}
/// Run against a config directory; `store` sets LNR_CREDENTIAL_STORE when given.
pub fn run_in(
    server: &Server,
    config: &std::path::Path,
    args: &[&str],
    env_key: bool,
    store: Option<&str>,
) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lnr"));
    c.args(args)
        .env_remove("LINEAR_API_KEY")
        .env_remove("LNR_CREDENTIAL_STORE")
        .env("XDG_CONFIG_HOME", config)
        .env("XDG_CACHE_HOME", config.join("cache"))
        .env("LNR_API_URL", &server.url)
        .env("NO_PROXY", "127.0.0.1")
        .stdin(Stdio::null());
    if env_key {
        c.env("LINEAR_API_KEY", "secret-test-key");
    }
    if let Some(store) = store {
        c.env("LNR_CREDENTIAL_STORE", store);
    }
    c.output().unwrap()
}
