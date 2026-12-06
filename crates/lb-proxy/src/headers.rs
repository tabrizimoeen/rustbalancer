use http::{HeaderMap, HeaderValue, header};

fn tokens(headers: &HeaderMap, name: header::HeaderName) -> impl Iterator<Item = &str> {
    headers
        .get_all(name)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(',').map(str::trim))
}

pub(crate) fn websocket(headers: &HeaderMap) -> bool {
    let mut upgrades = tokens(headers, header::UPGRADE);
    tokens(headers, header::CONNECTION).any(|name| name.eq_ignore_ascii_case("upgrade"))
        && upgrades
            .next()
            .is_some_and(|value| value.eq_ignore_ascii_case("websocket"))
        && upgrades.next().is_none()
}

pub(crate) fn sanitize(headers: &mut HeaderMap, upgrade: bool, keep_te: bool) {
    let nominated: Vec<_> = tokens(headers, header::CONNECTION)
        .filter_map(|name| header::HeaderName::from_bytes(name.as_bytes()).ok())
        .collect();
    let trailers = keep_te
        && !nominated.contains(&header::TE)
        && tokens(headers, header::TE).any(|value| value.eq_ignore_ascii_case("trailers"));
    for name in nominated {
        headers.remove(name);
    }
    for name in [
        header::CONNECTION,
        header::UPGRADE,
        header::TE,
        header::TRANSFER_ENCODING,
        header::TRAILER,
        header::PROXY_AUTHENTICATE,
        header::PROXY_AUTHORIZATION,
        header::HeaderName::from_static("keep-alive"),
        header::HeaderName::from_static("proxy-connection"),
    ] {
        headers.remove(name);
    }
    if trailers {
        headers.insert(header::TE, HeaderValue::from_static("trailers"));
    }
    if upgrade {
        headers.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
        headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
    }
}
