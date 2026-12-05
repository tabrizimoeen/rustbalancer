use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    process::{Child, Command, Stdio},
    time::Duration,
};

const BIN: &str = env!("CARGO_BIN_EXE_load-balancer");
const ENV: &str = "RUSTBALANCER_TEST_ADMIN_TOKEN";
const SECRET: &str = "synthetic-integration-test-key-123456";
const CONFIG: &str = "[http]\nlisten = '127.0.0.1:0'\n[admin]\ntoken_env = 'RUSTBALANCER_TEST_ADMIN_TOKEN'\n[[routes]]\npath_prefix = '/'\nupstream = '127.0.0.1:1'\n";

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn exchange(address: SocketAddr, method: &str, auth: &str) -> String {
    let mut socket = TcpStream::connect_timeout(&address, Duration::from_secs(2)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    write!(socket, "{method} /_rustbalancer/health HTTP/1.1\r\nHost: localhost\r\n{auth}Connection: close\r\n\r\n").unwrap();
    let mut response = String::new();
    socket.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn cli_validates_tokens_and_admin_route_requires_authentication() {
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

    let mut process = Process(
        Command::new(BIN)
            .arg("--config")
            .arg(&path)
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
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line.contains("HTTP listener ready") {
                let (_, remainder) = line.split_once("\"listen\":\"").unwrap();
                ready
                    .send(
                        remainder
                            .split('"')
                            .next()
                            .unwrap()
                            .parse::<SocketAddr>()
                            .unwrap(),
                    )
                    .unwrap();
                break;
            }
        }
    });
    let address = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
    let denied = exchange(address, "GET", "");
    assert!(denied.starts_with("HTTP/1.1 401"));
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
    let authenticated = format!("Authorization: Bearer {SECRET}\r\n");
    assert!(exchange(address, "GET", &authenticated).starts_with("HTTP/1.1 200"));
    assert!(exchange(address, "POST", &authenticated).starts_with("HTTP/1.1 405"));
}
