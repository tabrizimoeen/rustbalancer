use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};

const BIN: &str = env!("CARGO_BIN_EXE_load-balancer");
const ENV: &str = "RUSTBALANCER_TEST_ADMIN_TOKEN";
const SECRET: &str = "synthetic-integration-test-key-123456";
const CONFIG: &str = "[http]\nlisten = '127.0.0.1:0'\n[admin]\ntoken_env = 'RUSTBALANCER_TEST_ADMIN_TOKEN'\n[[routes]]\npath_prefix = '/'\nupstream = '127.0.0.1:1'\n";
const HEALTH: &str = "/_rustbalancer/health";
const STATUS: &str = "/_rustbalancer/api/status";
const ROUTES: &str = "/_rustbalancer/api/routes";
const RELOAD: &str = "/_rustbalancer/api/reload";
const METRICS: &str = "/_rustbalancer/metrics";

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(path: &Path) -> (Process, SocketAddr, Option<SocketAddr>) {
    let mut process = Process(
        Command::new(BIN)
            .arg("--config")
            .arg(path)
            .arg("run-http")
            .env(ENV, SECRET)
            .env("RUST_LOG", "info")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let stdout = process.0.stdout.take().unwrap();
    let (ready, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut admin = None;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if !line.contains("listener ready") {
                continue;
            }
            let (_, rest) = line.split_once("\"listen\":\"").unwrap();
            let address: SocketAddr = rest.split('"').next().unwrap().parse().unwrap();
            if line.contains("management listener ready") {
                admin = Some(address);
            } else if line.contains("HTTP listener ready") {
                ready.send((address, admin)).unwrap();
            }
        }
    });
    let (address, admin) = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
    (process, address, admin)
}

fn exchange(address: SocketAddr, method: &str, path: &str, headers: &str) -> String {
    let mut socket = TcpStream::connect_timeout(&address, Duration::from_secs(2)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(
        socket,
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\n{headers}Connection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    socket.read_to_string(&mut response).unwrap();
    response
}

fn code(response: &str, code: &str) {
    assert!(
        response.starts_with(&format!("HTTP/1.1 {code} ")),
        "{response}"
    );
}

fn bearer() -> String {
    format!("Authorization: Bearer {SECRET}\r\n")
}

#[test]
fn cli_validates_tokens_and_legacy_health_requires_authentication() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("admin.toml");
    std::fs::write(&path, CONFIG).unwrap();
    let rejected = Command::new(BIN)
        .arg("--config")
        .arg(&path)
        .arg("check-http")
        .env_remove(ENV)
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains(ENV));

    let (_process, address, admin) = start(&path);
    assert!(admin.is_none());
    let denied = exchange(address, "GET", HEALTH, "");
    code(&denied, "401");
    assert!(
        denied
            .to_ascii_lowercase()
            .contains("www-authenticate: bearer")
    );
    assert!(
        denied
            .to_ascii_lowercase()
            .contains("cache-control: no-store")
    );
    code(&exchange(address, "GET", HEALTH, &bearer()), "200");
    code(&exchange(address, "POST", HEALTH, &bearer()), "405");
    code(
        &exchange(address, "GET", "/_rustbalancer/", &bearer()),
        "404",
    );
}

fn local_upstream() -> (SocketAddr, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let task = std::thread::spawn(move || {
        for mut stream in listener.incoming().take(4).map(Result::unwrap) {
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(&stream);
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).unwrap();
                if header == "\r\n" || header.is_empty() {
                    break;
                }
            }
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .unwrap();
        }
    });
    (address, task)
}

#[test]
fn dashboard_is_isolated_and_reload_retains_the_last_valid_routes() {
    let (upstream, upstream_task) = local_upstream();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("admin.toml");
    let initial = format!(
        "[http]\nlisten = '127.0.0.1:0'\n[admin]\nlisten = '127.0.0.1:0'\ntoken_env = '{ENV}'\n[[routes]]\npath_prefix = '/old'\nupstream = '{upstream}'\n",
    );
    std::fs::write(&path, &initial).unwrap();
    let (_process, address, admin) = start(&path);
    let admin = admin.unwrap();
    assert_ne!(address.port(), admin.port());
    code(
        &exchange(address, "GET", "/_rustbalancer/", &bearer()),
        "404",
    );
    code(&exchange(admin, "GET", "/old", &bearer()), "404");
    code(&exchange(admin, "GET", STATUS, ""), "401");
    code(&exchange(admin, "GET", METRICS, ""), "401");

    let basic = format!(
        "Authorization: Basic {}\r\n",
        STANDARD.encode(format!("admin:{SECRET}"))
    );
    let dashboard = exchange(admin, "GET", "/_rustbalancer/", &basic);
    code(&dashboard, "200");
    assert!(dashboard.contains("dashboard.js") && dashboard.contains("content-security-policy:"));
    assert!(!dashboard.contains(SECRET));
    code(&exchange(admin, "GET", METRICS, &basic), "401");
    code(
        &exchange(admin, "GET", "/_rustbalancer/dashboard.js", &basic),
        "200",
    );
    code(&exchange(admin, "POST", RELOAD, &basic), "403");

    let action = format!("{basic}X-RustBalancer-Reload: 1\r\n");
    code(&exchange(address, "GET", "/old", ""), "200");
    let before = exchange(admin, "GET", STATUS, &bearer());
    assert!(before.contains("\"generation\":1") && before.contains("\"requests\":1"));
    std::fs::write(&path, "malformed").unwrap();
    code(&exchange(admin, "POST", RELOAD, &action), "422");
    code(&exchange(address, "GET", "/old", ""), "200");

    std::fs::write(
        &path,
        initial.replace("[http]", "[http]\nmax_connections = 64"),
    )
    .unwrap();
    let mismatch = exchange(admin, "POST", RELOAD, &action);
    code(&mismatch, "422");
    assert!(mismatch.contains("restart required"));
    code(&exchange(address, "GET", "/old", ""), "200");

    let pool = initial.replace("/old", "/new").replace(
        &format!("upstream = '{upstream}'"),
        &format!("upstreams = ['{upstream}', '127.0.0.1:1']"),
    );
    std::fs::write(&path, pool).unwrap();
    let changed = exchange(admin, "POST", RELOAD, &action);
    code(&changed, "200");
    assert!(changed.contains("\"generation\":2"));
    code(&exchange(address, "GET", "/old", ""), "404");
    code(&exchange(address, "GET", "/new", ""), "200");
    assert!(exchange(admin, "GET", ROUTES, &bearer()).contains("\"path_prefix\":\"/new\""));
    let routes = exchange(admin, "GET", ROUTES, &bearer());
    assert!(routes.contains(&format!("\"upstreams\":[\"{upstream}\",\"127.0.0.1:1\"]")));
    let metrics = exchange(admin, "GET", METRICS, &bearer());
    code(&metrics, "200");
    assert!(metrics.contains("rustbalancer_http_requests_total 5"));
    assert!(metrics.contains("rustbalancer_http_header_seconds_count{} 5"));
    assert!(
        metrics.contains(
            "rustbalancer_http_header_seconds_count{backend_slot=\"0\",protocol=\"http1\"}"
        )
    );
    assert!(
        metrics.contains(
            "rustbalancer_http_header_seconds_count{backend_slot=\"1\",protocol=\"http1\"}"
        )
    );
    assert!(metrics.contains("rustbalancer_http_reloads_total{result=\"success\"} 1"));
    assert!(metrics.contains("rustbalancer_http_reloads_total{result=\"failure\"} 2"));
    upstream_task.join().unwrap();
}
