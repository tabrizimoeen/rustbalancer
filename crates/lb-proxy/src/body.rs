use std::{
    error::Error,
    future::Future,
    io,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

use bytes::Bytes;
use http::header;
use http_body::{Body, Frame, SizeHint};
use http_body_util::{BodyExt, Full, combinators::UnsyncBoxBody};
use hyper::body::Incoming;
use lb_metrics::{Transfer, TransferPart};
use tokio::{
    sync::OwnedSemaphorePermit,
    time::{Instant, Sleep, sleep_until},
};

pub(crate) type BoxError = Box<dyn Error + Send + Sync>;
pub(crate) type ProxyBody = UnsyncBoxBody<Bytes, BoxError>;

pub(crate) fn full(message: &'static str) -> ProxyBody {
    Full::new(Bytes::from_static(message.as_bytes()))
        .map_err(|never| match never {})
        .boxed_unsync()
}

pub(crate) fn bounded(
    body: Incoming,
    end: Instant,
    permit: Arc<OwnedSemaphorePermit>,
    transfer: &Arc<Transfer>,
) -> ProxyBody {
    let part = transfer.part(body.is_end_stream());
    TimedBody {
        body,
        timer: Box::pin(sleep_until(end)),
        _permit: permit,
        expired: false,
        part,
    }
    .boxed_unsync()
}

struct TimedBody {
    body: Incoming,
    timer: Pin<Box<Sleep>>,
    _permit: Arc<OwnedSemaphorePermit>,
    expired: bool,
    part: TransferPart,
}

impl Body for TimedBody {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        if self.expired || self.body.is_end_stream() {
            self.part.complete();
            return Poll::Ready(None);
        }
        if self.timer.as_mut().poll(cx).is_ready() {
            self.expired = true;
            self.part.timed_out();
            return Poll::Ready(Some(Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "HTTP stream deadline elapsed",
            )
            .into())));
        }
        let result = Pin::new(&mut self.body).poll_frame(cx);
        if matches!(&result, Poll::Ready(None)) || self.body.is_end_stream() {
            self.part.complete();
        }
        if matches!(&result, Poll::Ready(Some(Err(_)))) {
            self.part.failed();
        }
        result.map(|frame| {
            frame.map(|result| {
                result
                    .map(|mut frame| {
                        if let Some(trailers) = frame.trailers_mut() {
                            crate::headers::sanitize(trailers, false, false);
                            trailers.remove(header::CONTENT_LENGTH);
                            trailers.remove(header::HOST);
                        }
                        frame
                    })
                    .map_err(Into::into)
            })
        })
    }

    fn is_end_stream(&self) -> bool {
        self.expired || self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}
