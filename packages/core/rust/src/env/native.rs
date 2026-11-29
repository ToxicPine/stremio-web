use std::{
    cell::RefCell,
    sync::{Arc, RwLock},
    time::Duration,
};

use chrono::{DateTime, Utc};
use futures::{
    channel::oneshot,
    executor::{LocalSpawner, ThreadPool},
    task::LocalSpawnExt,
    Future, FutureExt,
};
use http::{Method, Request};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use stremio_core::{
    models::{ctx::Ctx, streaming_server::StreamingServer},
    runtime::{Env, EnvError, EnvFuture, TryEnvFuture},
    types::remote_config::ClientInfo,
};

use super::analytics;
use crate::{
    contract::{CoreOptions, CoreRequest},
    native::{Host, HttpRequest},
};

thread_local! {
    static HOST: RefCell<Option<Arc<dyn Host>>> = RefCell::new(None);
    static SPAWNER: RefCell<Option<LocalSpawner>> = RefCell::new(None);
    static OPTIONS: RefCell<Option<CoreOptions>> = RefCell::new(None);
    static LOCATION: RefCell<String> = RefCell::new(String::new());
}
pub(super) static INSTALLATION_ID: Lazy<RwLock<Option<String>>> = Lazy::new(Default::default);
// Blocking platform HTTP never occupies the core actor or the JavaScript thread.
static HTTP: Lazy<ThreadPool> = Lazy::new(|| {
    ThreadPool::builder()
        .pool_size(4)
        .name_prefix("stremio-http-")
        .create()
        .expect("HTTP pool")
});

pub(crate) fn install(host: Arc<dyn Host>, spawner: LocalSpawner) {
    HOST.with(|value| *value.borrow_mut() = Some(host));
    SPAWNER.with(|value| *value.borrow_mut() = Some(spawner));
}
pub(crate) fn uninstall() {
    HOST.with(|value| value.borrow_mut().take());
    SPAWNER.with(|value| value.borrow_mut().take());
    OPTIONS.with(|value| value.borrow_mut().take());
}
pub(crate) fn host() -> Arc<dyn Host> {
    HOST.with(|value| value.borrow().as_ref().expect("core host").clone())
}
pub(crate) fn configure(options: CoreOptions) {
    OPTIONS.with(|value| *value.borrow_mut() = Some(options));
}
pub(crate) fn set_location(request: &CoreRequest) {
    if let CoreRequest::Dispatch { location_hash, .. }
    | CoreRequest::Analytics { location_hash, .. } = request
    {
        LOCATION.with(|location| *location.borrow_mut() = location_hash.clone());
    }
}
pub(super) fn app_version() -> String {
    OPTIONS.with(|options| {
        options
            .borrow()
            .as_ref()
            .expect("core options")
            .app_version
            .clone()
    })
}
pub(super) fn shell_version() -> Option<String> {
    OPTIONS.with(|options| {
        options
            .borrow()
            .as_ref()
            .and_then(|options| options.shell_version.clone())
    })
}
pub(super) fn system_language() -> Option<String> {
    None
}

pub enum CoreEnv {}
impl CoreEnv {
    pub fn init() -> TryEnvFuture<()> {
        async {
            Self::migrate_storage_schema().await?;
            let installation_id = Self::get_storage::<String>("installation_id")
                .await?
                .unwrap_or_else(|| hex::encode(Self::random_buffer(10)));
            *INSTALLATION_ID.write().expect("installation id") = Some(installation_id.clone());
            Self::set_storage("installation_id", Some(&installation_id)).await?;
            Self::exec_concurrent(async {
                loop {
                    futures_timer::Delay::new(Duration::from_secs(30)).await;
                    Self::send_next_analytics_batch().await;
                }
            });
            Ok(())
        }
        .boxed_local()
    }
    pub fn get_location_hash() -> EnvFuture<'static, String> {
        futures::future::ready(LOCATION.with(|location| location.borrow().clone())).boxed_local()
    }
    pub fn random_buffer(len: usize) -> Vec<u8> {
        let mut buffer = vec![0; len];
        getrandom::getrandom(&mut buffer).expect("system random");
        buffer
    }
}
impl Env for CoreEnv {
    fn fetch<IN: Serialize, OUT: for<'de> Deserialize<'de> + 'static>(
        request: Request<IN>,
    ) -> TryEnvFuture<OUT> {
        let (parts, body) = request.into_parts();
        let body = serde_json::to_string(&body);
        let host = host();
        async move {
            let body = body.map_err(EnvError::from)?;
            let request = HttpRequest {
                url: parts.uri.to_string(),
                method: parts.method.to_string(),
                headers: parts
                    .headers
                    .iter()
                    .map(|(key, value)| {
                        (
                            key.to_string(),
                            value.to_str().unwrap_or_default().to_owned(),
                        )
                    })
                    .collect(),
                body: (body != "null"
                    && parts.method != Method::GET
                    && parts.method != Method::HEAD)
                    .then_some(body),
            };
            let (sender, receiver) = oneshot::channel();
            HTTP.spawn_ok(async move {
                let _ = sender.send(host.fetch(request));
            });
            let response = receiver
                .await
                .map_err(|error| EnvError::Fetch(error.to_string()))?
                .map_err(|error| EnvError::Fetch(error.to_string()))?;
            if ![200, 201].contains(&response.status) {
                return Err(EnvError::Fetch(format!(
                    "Unexpected HTTP status code {}",
                    response.status
                )));
            }
            let mut deserializer = serde_json::Deserializer::from_str(&response.body);
            serde_path_to_error::deserialize(&mut deserializer)
                .map_err(|error| EnvError::Fetch(error.to_string()))
        }
        .boxed_local()
    }
    fn get_storage<T: for<'de> Deserialize<'de> + 'static>(key: &str) -> TryEnvFuture<Option<T>> {
        let result = host()
            .get_storage(key.to_owned())
            .map_err(|error| EnvError::StorageReadError(error.to_string()))
            .and_then(|value| {
                value
                    .map(|value| serde_json::from_str(&value))
                    .transpose()
                    .map_err(EnvError::from)
            });
        futures::future::ready(result).boxed_local()
    }
    fn set_storage<T: Serialize>(key: &str, value: Option<&T>) -> TryEnvFuture<()> {
        let result = value
            .map(serde_json::to_string)
            .transpose()
            .map_err(EnvError::from)
            .and_then(|value| {
                host()
                    .set_storage(key.to_owned(), value)
                    .map_err(|error| EnvError::StorageWriteError(error.to_string()))
            });
        futures::future::ready(result).boxed_local()
    }
    fn exec_concurrent<F: Future<Output = ()> + 'static>(future: F) {
        SPAWNER.with(|spawner| {
            spawner
                .borrow()
                .as_ref()
                .expect("core executor")
                .spawn_local(future)
                .expect("spawn core task")
        });
    }
    fn exec_sequential<F: Future<Output = ()> + 'static>(future: F) {
        Self::exec_concurrent(future);
    }
    fn now() -> DateTime<Utc> {
        Utc::now()
    }
    fn flush_analytics() -> EnvFuture<'static, ()> {
        analytics::flush()
    }
    fn client_info() -> ClientInfo {
        OPTIONS.with(|options| {
            let options = options.borrow();
            let options = options.as_ref().expect("core options");
            ClientInfo {
                platform: options.platform.clone().unwrap_or_else(|| "android".into()),
                os: options.os.clone(),
                app_version: Some(options.app_version.clone()),
                shell_version: options.shell_version.clone(),
                installation_id: INSTALLATION_ID.read().expect("installation id").clone(),
                notification_templates: options.notification_templates.clone().unwrap_or_default(),
            }
        })
    }
    fn analytics_context(ctx: &Ctx, server: &StreamingServer, path: &str) -> serde_json::Value {
        analytics::context(ctx, server, path)
    }
    #[cfg(debug_assertions)]
    fn log(message: String) {
        tracing::info!("{message}");
    }
}
