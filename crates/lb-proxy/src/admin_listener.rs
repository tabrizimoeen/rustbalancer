use std::{convert::Infallible, io, time::Duration};

use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::{
    net::{TcpListener, TcpStream},
    time::timeout,
};

pub(crate) async fn accept(listener: Option<&TcpListener>) -> io::Result<TcpStream> {
    let Some(listener) = listener else {
        return std::future::pending().await;
    };
    loop {
        match listener.accept().await {
            Ok((socket, _)) => return Ok(socket),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::Interrupted
                        | io::ErrorKind::ConnectionAborted
                        | io::ErrorKind::ConnectionReset
                ) =>
            {
                continue;
            }
            Err(error) => return Err(error),
        }
    }
}

pub(crate) async fn serve(socket: TcpStream, app: lb_admin::App) {
    let service = service_fn(|request| async {
        Ok::<_, Infallible>(lb_admin::dispatch(&app, request).await)
    });
    let mut builder = hyper::server::conn::http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(Duration::from_secs(5))
        .keep_alive(false)
        .max_headers(32)
        .max_buf_size(16 * 1024);
    let connection = builder.serve_connection(TokioIo::new(socket), service);
    let _ = timeout(Duration::from_secs(10), connection).await;
}
