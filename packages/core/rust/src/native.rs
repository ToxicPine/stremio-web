use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use futures::{
    channel::{mpsc, oneshot},
    executor::LocalPool,
    StreamExt,
};

use crate::{
    contract::{CoreOptions, CoreRequest},
    env, runtime,
};

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum BridgeError {
    #[error("{reason}")]
    Failed { reason: String },
}

impl BridgeError {
    pub(crate) fn message(error: impl ToString) -> Self {
        Self::Failed {
            reason: error.to_string(),
        }
    }
}

#[derive(uniffi::Record)]
pub struct HttpRequest {
    pub url: String,
    pub method: String,
    pub headers: std::collections::HashMap<String, String>,
    pub body: Option<String>,
}

#[derive(uniffi::Record)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Only platform services cross into Kotlin. Models and actions stay in Rust.
#[uniffi::export(callback_interface)]
pub trait Host: Send + Sync {
    fn get_storage(&self, key: String) -> Result<Option<String>, BridgeError>;
    fn set_storage(&self, key: String, value: Option<String>) -> Result<(), BridgeError>;
    fn fetch(&self, request: HttpRequest) -> Result<HttpResponse, BridgeError>;
    fn emit(&self, event: String);
}

type Reply = oneshot::Sender<Result<String, BridgeError>>;
enum Command {
    Initialize(CoreOptions, Reply),
    Request(CoreRequest, Reply),
}

// The upstream runtime/environment have process-wide state. Own exactly one
// actor; never let a second client silently replace the first client's host.
static ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(uniffi::Object)]
pub struct Core {
    sender: mpsc::UnboundedSender<Command>,
    closed: AtomicBool,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
    stop: Mutex<Option<oneshot::Sender<()>>>,
}

#[uniffi::export]
impl Core {
    #[uniffi::constructor]
    pub fn new(host: Box<dyn Host>) -> Result<Arc<Self>, BridgeError> {
        if ACTIVE.swap(true, Ordering::AcqRel) {
            return Err(BridgeError::message(
                "A Stremio core session is already active",
            ));
        }
        let (sender, mut receiver) = mpsc::unbounded();
        let (stop, stopped) = oneshot::channel();
        let thread = std::thread::Builder::new()
            .name("stremio-core".into())
            .spawn(move || {
                struct Session;
                impl Drop for Session {
                    fn drop(&mut self) {
                        runtime::reset();
                        env::uninstall();
                        ACTIVE.store(false, Ordering::Release);
                    }
                }
                let _session = Session;
                // Upstream Env futures are !Send. Build and poll them on this one
                // thread rather than adding unsafe Send implementations.
                let mut pool = LocalPool::new();
                env::install(Arc::from(host), pool.spawner());
                let actor = async move {
                    let mut initialized = false;
                    while let Some(command) = receiver.next().await {
                        match command {
                            Command::Initialize(options, reply) => {
                                let result = if initialized {
                                    Err(BridgeError::message(
                                        "Core initialization has already started",
                                    ))
                                } else {
                                    initialized = true;
                                    env::configure(options);
                                    runtime::initialize_runtime(|event| {
                                        env::host().emit(event.to_string())
                                    })
                                    .await
                                    .map(|_| "null".to_owned())
                                    .map_err(BridgeError::message)
                                };
                                let _ = reply.send(result);
                            }
                            Command::Request(request, reply) => {
                                let result = if initialized {
                                    env::set_location(&request);
                                    runtime::request(request)
                                        .map(|value| value.to_string())
                                        .map_err(BridgeError::message)
                                } else {
                                    Err(BridgeError::message(
                                        "Initialize core before making requests",
                                    ))
                                };
                                let _ = reply.send(result);
                            }
                        }
                    }
                };
                pool.run_until(futures::future::select(Box::pin(actor), stopped));
                // Dropping the pool cancels timers and runtime event listeners.
                drop(pool);
            })
            .map_err(|error| {
                ACTIVE.store(false, Ordering::Release);
                BridgeError::message(error)
            })?;
        Ok(Arc::new(Self {
            sender,
            closed: AtomicBool::new(false),
            thread: Mutex::new(Some(thread)),
            stop: Mutex::new(Some(stop)),
        }))
    }

    pub async fn initialize(&self, options: String) -> Result<(), BridgeError> {
        let options = serde_json::from_str(&options).map_err(BridgeError::message)?;
        let (reply, result) = oneshot::channel();
        self.send(Command::Initialize(options, reply))?;
        result.await.map_err(BridgeError::message)??;
        Ok(())
    }

    pub async fn request(&self, request: String) -> Result<String, BridgeError> {
        let request = serde_json::from_str(&request).map_err(BridgeError::message)?;
        let (reply, result) = oneshot::channel();
        self.send(Command::Request(request, reply))?;
        result.await.map_err(BridgeError::message)?
    }

    pub fn shutdown(&self) {
        if !self.closed.swap(true, Ordering::AcqRel) {
            if let Some(stop) = self.stop.lock().expect("core cancellation").take() {
                let _ = stop.send(());
            }
        }
        if let Some(thread) = self.thread.lock().expect("core thread").take() {
            let _ = thread.join();
        }
    }
}

impl Core {
    fn send(&self, command: Command) -> Result<(), BridgeError> {
        if self.closed.load(Ordering::Acquire) {
            return Err(BridgeError::message("Stremio core session is closed"));
        }
        self.sender
            .unbounded_send(command)
            .map_err(BridgeError::message)
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.shutdown();
    }
}
