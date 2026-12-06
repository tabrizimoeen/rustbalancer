use std::time::Duration;

use lb_config::HttpConfig;
use lb_security::{AdminAuth, RateLimiter, SecurityError, load_tls};
use tokio::sync::Semaphore;
use tokio_rustls::TlsAcceptor;

pub(crate) struct Security {
    pub tls: Option<Tls>,
    pub rate_limit: Option<RateLimiter>,
    pub admin: Option<AdminAuth>,
}

pub(crate) struct Tls {
    pub acceptor: TlsAcceptor,
    pub handshakes: Semaphore,
    pub timeout: Duration,
}

impl Security {
    pub fn load(config: &HttpConfig) -> Result<Self, SecurityError> {
        let tls = config
            .tls
            .as_ref()
            .map(|settings| {
                Ok::<_, SecurityError>(Tls {
                    acceptor: load_tls(&settings.certificate_file, &settings.private_key_file)?,
                    handshakes: Semaphore::new(settings.max_handshakes),
                    timeout: settings.handshake_timeout,
                })
            })
            .transpose()?;
        let admin = config
            .admin
            .as_ref()
            .map(|settings| AdminAuth::from_env(&settings.token_env))
            .transpose()?;
        let rate_limit = config
            .rate_limit
            .map(|settings| RateLimiter::new(settings.requests_per_second, settings.burst));
        Ok(Self {
            tls,
            rate_limit,
            admin,
        })
    }
}
