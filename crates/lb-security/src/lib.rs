use std::{
    fs::File,
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Instant,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use http::{HeaderMap, header};
use ring::digest::{Digest, SHA256, digest};
use subtle::ConstantTimeEq;
use thiserror::Error;
use tokio_rustls::{TlsAcceptor, rustls};

const MAX_PEM_BYTES: u64 = 1024 * 1024;
const NANOS_PER_TOKEN: u128 = 1_000_000_000;
pub const ADMIN_HEALTH_PATH: &str = "/_rustbalancer/health";

#[derive(Debug, Error)]
pub enum SecurityError {
    #[error("cannot read TLS material at {path}: {source}")]
    ReadPem { path: PathBuf, source: io::Error },
    #[error("TLS material at {0} exceeds one MiB")]
    PemTooLarge(PathBuf),
    #[error("no private key found at {0}")]
    MissingKey(PathBuf),
    #[error("TLS configuration rejected: {0}")]
    Tls(#[from] rustls::Error),
    #[error("admin token environment variable {0} must contain 32 to 256 bearer-token characters")]
    AdminToken(String),
}

pub fn load_tls(cert: &Path, key: &Path) -> Result<TlsAcceptor, SecurityError> {
    let cert_pem = read_pem(cert)?;
    let key_pem = read_pem(key)?;
    let certificates = rustls_pemfile::certs(&mut cert_pem.as_slice())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|source| SecurityError::ReadPem {
            path: cert.into(),
            source,
        })?;
    let private_key = rustls_pemfile::private_key(&mut key_pem.as_slice())
        .map_err(|source| SecurityError::ReadPem {
            path: key.into(),
            source,
        })?
        .ok_or_else(|| SecurityError::MissingKey(key.into()))?;
    #[allow(
        deprecated,
        reason = "The selected ring provider supports conventional TLS on the supported targets"
    )]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut tls = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(certificates, private_key)?;
    tls.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(TlsAcceptor::from(Arc::new(tls)))
}

fn read_pem(path: &Path) -> Result<Vec<u8>, SecurityError> {
    let read_error = |source| SecurityError::ReadPem {
        path: path.into(),
        source,
    };
    let reader = BufReader::new(File::open(path).map_err(read_error)?);
    let mut bytes = Vec::new();
    reader
        .take(MAX_PEM_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(read_error)?;
    if bytes.len() as u64 > MAX_PEM_BYTES {
        return Err(SecurityError::PemTooLarge(path.into()));
    }
    Ok(bytes)
}

pub struct AdminAuth(Digest);

impl AdminAuth {
    pub fn from_env(name: &str) -> Result<Self, SecurityError> {
        let value = std::env::var(name).map_err(|_| SecurityError::AdminToken(name.into()))?;
        Self::from_token(&value).ok_or_else(|| SecurityError::AdminToken(name.into()))
    }

    fn from_token(token: &str) -> Option<Self> {
        valid_token(token).then(|| Self(digest(&SHA256, token.as_bytes())))
    }

    pub fn permits(&self, headers: &HeaderMap) -> bool {
        self.permits_scheme(headers, false)
    }

    pub fn permits_browser(&self, headers: &HeaderMap) -> bool {
        self.permits_scheme(headers, true)
    }

    fn permits_scheme(&self, headers: &HeaderMap, allow_basic: bool) -> bool {
        let mut values = headers.get_all(header::AUTHORIZATION).iter();
        let Some(value) = values.next().and_then(|value| value.to_str().ok()) else {
            return false;
        };
        if values.next().is_some() {
            return false;
        }
        let Some((scheme, token)) = value.split_once(' ') else {
            return false;
        };
        let token = token.trim_start_matches(' ');
        if scheme.eq_ignore_ascii_case("bearer") {
            return self.matches_token(token);
        }
        if allow_basic && scheme.eq_ignore_ascii_case("basic") && token.len() <= 352 {
            let mut decoded = [0; 264];
            if let Ok(n) = STANDARD.decode_slice(token, &mut decoded)
                && let Ok(value) = std::str::from_utf8(&decoded[..n])
                && let Some(password) = value.strip_prefix("admin:")
            {
                return self.matches_token(password);
            }
        }
        false
    }

    fn matches_token(&self, token: &str) -> bool {
        if !valid_token(token) {
            return false;
        }
        let presented = digest(&SHA256, token.as_bytes());
        bool::from(self.0.as_ref().ct_eq(presented.as_ref()))
    }
}

fn valid_token(token: &str) -> bool {
    let base = token.trim_end_matches('=');
    (32..=256).contains(&token.len())
        && !base.is_empty()
        && base
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._~+/".contains(&byte))
}

struct Bucket {
    updated: Instant,
    credit: u128,
}

pub struct RateLimiter {
    capacity: u128,
    per_second: u32,
    bucket: Mutex<Bucket>,
}

impl RateLimiter {
    pub fn new(per_second: u32, burst: u32) -> Self {
        let capacity = u128::from(burst) * NANOS_PER_TOKEN;
        Self {
            capacity,
            per_second,
            bucket: Mutex::new(Bucket {
                updated: Instant::now(),
                credit: capacity,
            }),
        }
    }

    pub fn admit(&self) -> bool {
        self.admit_at(Instant::now())
    }

    fn admit_at(&self, now: Instant) -> bool {
        let mut bucket = self
            .bucket
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let elapsed = now.saturating_duration_since(bucket.updated).as_nanos();
        // Competing threads may acquire the lock in a different order from their timestamps.
        bucket.updated = bucket.updated.max(now);
        bucket.credit = (bucket.credit + elapsed * u128::from(self.per_second)).min(self.capacity);
        if bucket.credit >= NANOS_PER_TOKEN {
            bucket.credit -= NANOS_PER_TOKEN;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use http::HeaderValue;

    use super::*;

    #[test]
    fn admits_burst_and_refills_without_clock_rewind() {
        let limiter = RateLimiter::new(2, 2);
        let t = Instant::now();
        assert!(limiter.admit_at(t));
        assert!(limiter.admit_at(t));
        assert!(!limiter.admit_at(t));
        assert!(!limiter.admit_at(t + Duration::from_millis(499)));
        assert!(!limiter.admit_at(t));
        assert!(limiter.admit_at(t + Duration::from_millis(500)));
        assert!(!limiter.admit_at(t + Duration::from_millis(500)));
        assert!(limiter.admit_at(t + Duration::from_secs(1)));
    }

    #[test]
    fn requires_exact_bearer_token_and_rejects_duplicate_headers() {
        let auth = AdminAuth::from_token("a".repeat(32).as_str()).unwrap();
        let mut headers = HeaderMap::new();
        assert!(!auth.permits(&headers));
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {}", "b".repeat(32))).unwrap(),
        );
        assert!(!auth.permits(&headers));
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("bearer {}", "a".repeat(32))).unwrap(),
        );
        assert!(auth.permits(&headers));
        headers.append(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer invalid"),
        );
        assert!(!auth.permits(&headers));
    }
}
