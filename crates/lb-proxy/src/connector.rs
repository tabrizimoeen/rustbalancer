use std::{
    future::Future,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

use http::Uri;
use hyper_util::client::legacy::connect::HttpConnector;
use lb_metrics::Metrics;
use tower::Service;

#[derive(Clone)]
pub(crate) struct ObservedConnector {
    pub inner: HttpConnector,
    pub metrics: Arc<Metrics>,
}

impl Service<Uri> for ObservedConnector {
    type Response = <HttpConnector as Service<Uri>>::Response;
    type Error = <HttpConnector as Service<Uri>>::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }
    fn call(&mut self, uri: Uri) -> Self::Future {
        let mut dial = self.metrics.dial();
        let future = self.inner.call(uri);
        Box::pin(async move {
            let result = future.await;
            dial.finish(result.is_ok());
            result
        })
    }
}
