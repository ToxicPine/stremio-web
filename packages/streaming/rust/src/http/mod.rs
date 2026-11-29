//! Stremio-compatible HTTP surface, usable on the host and Android loopback.
use crate::{
    MediaError,
    engine::{Engine, torrent_id},
};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, RawQuery, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    net::Ipv4Addr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncSeekExt},
    net::TcpListener,
    runtime::Runtime,
};
use tokio_util::{io::ReaderStream, sync::CancellationToken};

type ApiResult = Result<Response, (StatusCode, Json<Value>)>;
mod egress;
fn failed(error: impl ToString) -> (StatusCode, Json<Value>) {
    (
        StatusCode::BAD_GATEWAY,
        Json(json!({"error":error.to_string()})),
    )
}
fn native_error(error: impl ToString) -> MediaError {
    MediaError::Failed {
        reason: error.to_string(),
    }
}

struct Host {
    engine: Arc<Engine>,
    origin: String,
    authority: String,
    web_origin: String,
    client: reqwest::Client,
    allowed_origins: Vec<String>,
}

pub async fn bind(
    engine: Arc<Engine>,
    port: u16,
) -> anyhow::Result<(
    String,
    impl std::future::Future<Output = std::io::Result<()>>,
)> {
    bind_with_origins(engine, port, vec![]).await
}

pub async fn bind_with_origins(
    engine: Arc<Engine>,
    port: u16,
    allowed_origins: Vec<String>,
) -> anyhow::Result<(
    String,
    impl std::future::Future<Output = std::io::Result<()>>,
)> {
    bind_scoped(engine, port, allowed_origins, None).await
}

async fn bind_scoped(
    engine: Arc<Engine>,
    port: u16,
    allowed_origins: Vec<String>,
    token: Option<String>,
) -> anyhow::Result<(
    String,
    impl std::future::Future<Output = std::io::Result<()>>,
)> {
    for origin in &allowed_origins {
        let url = url::Url::parse(origin)?;
        if !matches!(url.scheme(), "http" | "https")
            || url.origin().ascii_serialization() != *origin
        {
            anyhow::bail!("Invalid allowed web origin");
        }
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    let authority = listener.local_addr()?.to_string();
    let web_origin = format!("http://{authority}");
    let origin = match &token {
        Some(token) => format!("{web_origin}/{token}/"),
        None => format!("{web_origin}/"),
    };
    let host = Arc::new(Host {
        engine,
        origin: origin.clone(),
        authority,
        web_origin,
        client: egress::client()?,
        allowed_origins,
    });
    let router = Router::new()
        .route("/settings", get(settings).post(set_settings))
        .route(
            "/heartbeat",
            get(|| async { Json(json!({"success":true})) }),
        )
        .route("/casting", get(|| async { Json(json!([])) }))
        .route(
            "/network-info",
            get(|| async { Json(json!({"availableInterfaces":[]})) }),
        )
        .route(
            "/device-info",
            get(|| async { Json(json!({"availableHardwareAccelerations":[]})) }),
        )
        .route("/create", post(create_blob))
        .route("/{hash}/create", post(create_magnet))
        .route("/{hash}/stats.json", get(stats))
        .route("/{hash}/{index}/stats.json", get(file_stats))
        .route("/{hash}/{index}", get(stream).head(stream))
        .route("/proxy/{parameters}/{*path}", get(proxy).head(proxy))
        .route("/proxy/{parameters}/", get(proxy).head(proxy))
        .fallback(|| async {
            (
                StatusCode::NOT_IMPLEMENTED,
                Json(json!({"error":"This streaming operation is not supported"})),
            )
        })
        .layer(DefaultBodyLimit::max(34 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(host.clone(), browser_access))
        .with_state(host);
    let router = match token {
        Some(token) => Router::new().nest(&format!("/{token}"), router),
        None => router,
    };
    // Dropping this future closes the listener; the native owner cancels it
    // before stopping its torrent session and runtime.
    let future = async move { axum::serve(listener, router).await };
    Ok((origin, future))
}

async fn browser_access(State(host): State<Arc<Host>>, request: Request, next: Next) -> Response {
    let authority = host.authority.as_str();
    let localhost = authority.replace("127.0.0.1", "localhost");
    let request_host = request
        .headers()
        .get("host")
        .and_then(|v| v.to_str().ok())
        .or_else(|| request.uri().authority().map(|v| v.as_str()));
    if request_host != Some(authority) && request_host != Some(localhost.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let origin = request
        .headers()
        .get("origin")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    if let Some(origin) = &origin {
        if origin != &host.web_origin && !host.allowed_origins.contains(origin) {
            return StatusCode::FORBIDDEN.into_response();
        }
    } else if request
        .headers()
        .get("sec-fetch-site")
        .and_then(|v| v.to_str().ok())
        == Some("cross-site")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = if request.method() == Method::OPTIONS {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(request).await
    };
    if let Some(origin) = origin {
        if let Ok(origin) = HeaderValue::from_str(&origin) {
            response
                .headers_mut()
                .insert("access-control-allow-origin", origin);
            response
                .headers_mut()
                .append("vary", HeaderValue::from_static("Origin"));
            response.headers_mut().insert(
                "access-control-allow-methods",
                HeaderValue::from_static("GET, HEAD, POST, OPTIONS"),
            );
            response.headers_mut().insert(
                "access-control-allow-headers",
                HeaderValue::from_static("Content-Type, Range, If-Range"),
            );
        }
    }
    response
}

async fn settings(State(host): State<Arc<Host>>) -> Json<Value> {
    Json(json!({"baseUrl":host.origin,"options":[],"values":{
        "appPath":host.engine.directory,"cacheRoot":host.engine.directory,
        "serverVersion":env!("CARGO_PKG_VERSION"),"remoteHttps":null,
        "transcodeProfile":null,"cacheSize":null,"proxyStreamsEnabled":true,
        "btMaxConnections":80,"btHandshakeTimeout":20000,"btRequestTimeout":30000,
        "btDownloadSpeedSoftLimit":0,"btDownloadSpeedHardLimit":0,"btMinPeersForStable":0
    }}))
}

// This engine advertises no mutable service options. Acknowledge idempotent
// core writes, but never pretend an unsupported setting has been applied.
async fn set_settings(
    State(host): State<Arc<Host>>,
    Json(patch): Json<serde_json::Map<String, Value>>,
) -> ApiResult {
    let Json(current) = settings(State(host)).await;
    for (key, value) in patch {
        let expected = current["values"].get(&key).ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({"error":format!("Unknown setting: {key}")})),
            )
        })?;
        let equal = &value == expected
            || (value.is_number() && expected.is_number() && value.as_f64() == expected.as_f64())
            || (key == "remoteHttps" && value == "" && expected.is_null());
        if !equal {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(json!({"error":format!("{key} is fixed in this build")})),
            ));
        }
    }
    Ok(Json(json!({"success":true})).into_response())
}

#[derive(Deserialize)]
struct Blob {
    blob: String,
}
async fn create_blob(State(host): State<Arc<Host>>, Json(blob): Json<Blob>) -> ApiResult {
    let bytes = hex::decode(blob.blob).map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"Invalid torrent data"})),
        )
    })?;
    let details = host.engine.add_bytes(bytes).await.map_err(failed)?;
    Ok(Json(json!({"infoHash":details.info_hash})).into_response())
}
async fn create_magnet(
    State(host): State<Arc<Host>>,
    Path(hash): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    torrent_id(&hash).map_err(failed)?;
    let trackers = body
        .get("peerSearch")
        .and_then(|v| v.get("sources"))
        .and_then(Value::as_array)
        .map(|v| {
            v.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let details = host
        .engine
        .torrent(&hash, &trackers)
        .await
        .map_err(failed)?;
    Ok(Json(json!({"infoHash":details.info_hash})).into_response())
}

/// Inclusive single-byte ranges, including suffix and open-ended requests.
pub fn byte_range(header: Option<&str>, length: u64) -> Result<(u64, u64, bool), ()> {
    let Some(header) = header else {
        return Ok((0, length, false));
    };
    let value = header.strip_prefix("bytes=").ok_or(())?;
    if value.contains(',') || length == 0 {
        return Err(());
    }
    let (start, end) = value.split_once('-').ok_or(())?;
    let (start, end) = if start.is_empty() {
        let suffix = end.parse::<u64>().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        (length.saturating_sub(suffix), length - 1)
    } else {
        let start = start.parse::<u64>().map_err(|_| ())?;
        let end = if end.is_empty() {
            length - 1
        } else {
            end.parse::<u64>().map_err(|_| ())?.min(length - 1)
        };
        (start, end)
    };
    if start >= length || end < start {
        return Err(());
    }
    Ok((start, end - start + 1, true))
}

async fn stream(
    State(host): State<Arc<Host>>,
    Path((hash, index)): Path<(String, i32)>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    method: Method,
) -> ApiResult {
    let mut trackers = vec![];
    let mut must_include = vec![];
    for (key, value) in url::form_urlencoded::parse(query.as_deref().unwrap_or("").as_bytes()) {
        match key.as_ref() {
            "tr" => trackers.push(value.into_owned()),
            "f" => must_include.push(value.into_owned()),
            _ => {}
        }
    }
    let (index, details) = host
        .engine
        .select_file(&hash, index, &trackers, &must_include)
        .await
        .map_err(failed)?;
    let file = details
        .files
        .as_ref()
        .and_then(|files| files.get(index))
        .ok_or_else(|| failed("Torrent file is missing"))?;
    let length = file.length;
    let etag = format!("\"{}-{index}\"", details.info_hash);
    let range = if headers
        .get("if-range")
        .is_some_and(|value| value != etag.as_str())
    {
        None
    } else {
        headers.get("range").map(|v| v.to_str().unwrap_or(""))
    };
    let (start, count, partial) = match byte_range(range, length) {
        Ok(range) => range,
        Err(()) => {
            return Ok(Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header("content-range", format!("bytes */{length}"))
                .body(Body::empty())
                .unwrap());
        }
    };
    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        host.engine
            .activate_file(&hash, index)
            .await
            .map_err(failed)?;
        let mut reader = host
            .engine
            .api
            .api_stream(torrent_id(&hash).map_err(failed)?, index)
            .await
            .map_err(failed)?;
        reader
            .seek(std::io::SeekFrom::Start(start))
            .await
            .map_err(failed)?;
        Body::from_stream(ReaderStream::with_capacity(reader.take(count), 64 * 1024))
    };
    let mut response = Response::builder()
        .status(if partial {
            StatusCode::PARTIAL_CONTENT
        } else {
            StatusCode::OK
        })
        .header("accept-ranges", "bytes")
        .header("etag", etag)
        .header("content-length", count)
        .header(
            "content-type",
            mime_guess::from_path(&file.name)
                .first_or_octet_stream()
                .as_ref(),
        );
    if partial {
        response = response.header(
            "content-range",
            format!("bytes {start}-{}/{length}", start + count - 1),
        );
    }
    Ok(response.body(body).map_err(failed)?)
}

async fn stats(State(host): State<Arc<Host>>, Path(hash): Path<String>) -> ApiResult {
    statistics(&host, &hash, None).await
}
async fn file_stats(
    State(host): State<Arc<Host>>,
    Path((hash, index)): Path<(String, usize)>,
) -> ApiResult {
    statistics(&host, &hash, Some(index)).await
}
async fn statistics(host: &Host, hash: &str, index: Option<usize>) -> ApiResult {
    if host
        .engine
        .api
        .mgr_handle(torrent_id(hash).map_err(failed)?)
        .is_err()
    {
        return Ok(Json(Value::Null).into_response());
    }
    let details = host
        .engine
        .api
        .api_torrent_details(torrent_id(hash).map_err(failed)?)
        .map_err(failed)?;
    let stats = host.engine.stats(hash).map_err(failed)?;
    let mut offset = 0;
    let files=details.files.as_ref().map(|files|files.iter().map(|file|{let value=json!({"name":file.name,"path":file.name,"length":file.length,"offset":offset});offset+=file.length;value}).collect::<Vec<_>>()).unwrap_or_default();
    let selected = index.and_then(|index| details.files.as_ref()?.get(index));
    let progress = index
        .and_then(|index| stats.file_progress.get(index))
        .copied();
    let live = stats.live.as_ref();
    let peers = live.map(|v| &v.snapshot.peer_stats);
    let paused = host
        .engine
        .api
        .mgr_handle(torrent_id(hash).map_err(failed)?)
        .map_err(failed)?
        .is_paused();
    Ok(Json(json!({"name":details.name.unwrap_or_default(),"infoHash":hash,"files":files,"sources":[],
        "opts":{"connections":80,"dht":true,"growler":{"flood":0,"pulse":null},"handshakeTimeout":20000,"path":host.engine.directory,"peerSearch":{"max":80,"min":0,"sources":[]},"swarmCap":{"maxSpeed":null,"minPeers":null},"timeout":30000,"tracker":true,"virtual":false},
        "downloadSpeed":live.map(|v|v.download_speed.as_bytes()).unwrap_or(0),"uploadSpeed":live.map(|v|v.upload_speed.as_bytes()).unwrap_or(0),
        "downloaded":stats.progress_bytes,"uploaded":stats.uploaded_bytes,"unchoked":0,"peers":peers.map(|p|p.live).unwrap_or(0),"queued":peers.map(|p|p.queued).unwrap_or(0),"unique":peers.map(|p|p.seen).unwrap_or(0),"connectionTries":peers.map(|p|p.connecting).unwrap_or(0),"peerSearchRunning":!paused && !stats.finished,
        "streamLen":selected.map(|file|file.length),"streamName":selected.map(|file|&file.name),"streamProgress":progress.zip(selected).map(|(bytes,file)|if file.length==0{1.0}else{bytes as f64/file.length as f64}),
        "swarmConnections":peers.map(|p|p.live).unwrap_or(0),"swarmPaused":paused,"swarmSize":stats.total_bytes
    })).into_response())
}

fn hop_header(name: &str) -> bool {
    matches!(
        name,
        "connection"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "te"
            | "trailer"
            | "transfer-encoding"
            | "upgrade"
            | "host"
    )
}
async fn proxy(
    State(host): State<Arc<Host>>,
    uri: axum::http::Uri,
    headers: HeaderMap,
    method: Method,
) -> ApiResult {
    let remainder = uri
        .path()
        .strip_prefix("/proxy/")
        .ok_or_else(|| failed("Invalid proxy request"))?;
    let (parameters, path) = remainder
        .split_once('/')
        .ok_or_else(|| failed("Invalid proxy path"))?;
    let fields = url::form_urlencoded::parse(parameters.as_bytes()).collect::<Vec<_>>();
    let origin = fields
        .iter()
        .find(|(key, _)| key == "d")
        .map(|(_, value)| value.as_ref())
        .ok_or_else(|| failed("Missing proxy destination"))?;
    let mut destination = url::Url::parse(origin).map_err(failed)?;
    egress::check_url(&destination).map_err(failed)?;
    destination.set_path(&format!("/{path}"));
    destination.set_query(uri.query());
    let mut request = host.client.request(method.clone(), destination);
    for name in [
        "range",
        "if-range",
        "if-none-match",
        "if-modified-since",
        "accept",
    ] {
        if let Some(value) = headers.get(name) {
            request = request.header(name, value);
        }
    }
    for (key, value) in &fields {
        if key == "h" {
            let (name, value) = value
                .split_once(':')
                .ok_or_else(|| failed("Invalid proxy header"))?;
            if !hop_header(&name.to_ascii_lowercase()) {
                request = request.header(name, value);
            }
        }
    }
    let upstream = request.send().await.map_err(failed)?;
    let status = upstream.status();
    let mut response = Response::builder().status(status);
    for (name, value) in upstream.headers() {
        if !hop_header(name.as_str()) && name != "set-cookie" {
            response = response.header(name, value);
        }
    }
    for (key, value) in &fields {
        if key == "r" {
            let (name, value) = value
                .split_once(':')
                .ok_or_else(|| failed("Invalid response header"))?;
            if !hop_header(&name.to_ascii_lowercase()) && !name.eq_ignore_ascii_case("set-cookie") {
                response = response.header(name, value);
            }
        }
    }
    Ok(response
        .body(if method == Method::HEAD {
            Body::empty()
        } else {
            Body::from_stream(upstream.bytes_stream())
        })
        .map_err(failed)?)
}

#[derive(uniffi::Object)]
pub struct StreamingService {
    runtime: Mutex<Option<Runtime>>,
    engine: Arc<Engine>,
    cancel: CancellationToken,
    url: String,
}
#[uniffi::export]
impl StreamingService {
    #[uniffi::constructor]
    pub fn new(directory: String, port: u16) -> Result<Arc<Self>, MediaError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(native_error)?;
        let cancel = CancellationToken::new();
        let stop = cancel.clone();
        let (engine,url)=runtime.block_on(async {
            let engine=Engine::new(PathBuf::from(directory),true).await?;
            let mut token = [0u8; 32];
            getrandom::fill(&mut token).map_err(|error| anyhow::anyhow!("Service token: {error}"))?;
            let (url,server)=bind_scoped(engine.clone(),port,vec![],Some(hex::encode(token))).await?;
            tokio::spawn(async move{tokio::select!{result=server=>{if let Err(error)=result{eprintln!("Streaming HTTP server stopped: {error}");}},_=stop.cancelled()=>{}}});
            Ok::<_,anyhow::Error>((engine,url))
        }).map_err(native_error)?;
        Ok(Arc::new(Self {
            runtime: Mutex::new(Some(runtime)),
            engine,
            cancel,
            url,
        }))
    }
    pub fn url(&self) -> String {
        self.url.clone()
    }
    pub fn add_torrent(&self, torrent: Vec<u8>) -> Result<String, MediaError> {
        let runtime = self.runtime.lock().map_err(native_error)?;
        let runtime = runtime
            .as_ref()
            .ok_or_else(|| native_error("Streaming service is closed"))?;
        let details = runtime
            .block_on(self.engine.add_bytes(torrent))
            .map_err(native_error)?;
        Ok(details.info_hash)
    }
    pub fn shutdown(&self) {
        self.cancel.cancel();
        if let Some(runtime) = self
            .runtime
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
        {
            runtime.block_on(self.engine.close());
            runtime.shutdown_timeout(Duration::from_secs(3));
        }
    }
}
impl Drop for StreamingService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod range_tests {
    use super::*;
    #[test]
    fn ranges() {
        assert_eq!(byte_range(None, 100), Ok((0, 100, false)));
        assert_eq!(byte_range(Some("bytes=10-19"), 100), Ok((10, 10, true)));
        assert_eq!(byte_range(Some("bytes=95-"), 100), Ok((95, 5, true)));
        assert_eq!(byte_range(Some("bytes=-10"), 100), Ok((90, 10, true)));
        assert_eq!(byte_range(Some("bytes=0-999"), 100), Ok((0, 100, true)));
        assert!(byte_range(Some("bytes=100-"), 100).is_err());
        assert!(byte_range(Some("bytes=20-10"), 100).is_err());
        assert!(byte_range(Some("bytes=0-1,4-5"), 100).is_err());
    }
}
