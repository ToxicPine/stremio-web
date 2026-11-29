use std::sync::RwLock;

use enclose::enclose;
use futures::{future, try_join, FutureExt, StreamExt, TryFutureExt};
use once_cell::sync::Lazy;
use serde::Serialize;
use serde_json::Value;
use tracing::error;

use stremio_core::{
    constants::{
        DISMISSED_EVENTS_STORAGE_KEY, LIBRARY_RECENT_STORAGE_KEY, LIBRARY_STORAGE_KEY,
        NOTIFICATIONS_STORAGE_KEY, PROFILE_STORAGE_KEY, REMOTE_CONFIG_STORAGE_KEY,
        SEARCH_HISTORY_STORAGE_KEY, STREAMING_SERVER_URLS_STORAGE_KEY, STREAMS_STORAGE_KEY,
    },
    models::common::Loadable,
    runtime::{msg::Action, Env, EnvError, Runtime, RuntimeAction, RuntimeEvent},
    types::{
        events::DismissedEventsBucket,
        library::LibraryBucket,
        notifications::NotificationsBucket,
        profile::Profile,
        remote_config::RemoteConfigBucket,
        resource::{Stream, StreamSource},
        search_history::SearchHistoryBucket,
        server_urls::ServerUrlsBucket,
        streams::StreamsBucket,
    },
};

use crate::{
    env::CoreEnv,
    event::WebEvent,
    model::{CoreModel, CoreModelField},
};

#[allow(clippy::type_complexity)]
static RUNTIME: Lazy<RwLock<Option<Loadable<Runtime<CoreEnv, CoreModel>, EnvError>>>> =
    Lazy::new(Default::default);

#[derive(Debug, Clone, Serialize)]
pub enum DispatchError {
    #[serde(rename_all = "camelCase")]
    Action { error: String, json: String },
    #[serde(rename_all = "camelCase")]
    Field { error: String, json: Option<String> },
    #[serde(rename_all = "camelCase")]
    State(State),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GetStateError {
    #[serde(rename_all = "camelCase")]
    Field { error: String, json: Option<String> },
    #[serde(rename_all = "camelCase")]
    State(State),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// No runtime has been set yet.
    /// Please, initialize core first!
    RuntimeNotSet,
    /// Runtime is Loading or Error
    RuntimeNotReady,
    ModelReadFailed,
}

pub async fn initialize_runtime(emit_to_ui: impl Fn(Value) + 'static) -> Result<(), Value> {
    if RUNTIME.read().expect("runtime read failed").is_some() {
        return Err(serde_json::json!({"message": "Core initialization has already started"}));
    };

    *RUNTIME.write().expect("runtime write failed") = Some(Loadable::Loading);
    let env_init_result = CoreEnv::init().await;
    match env_init_result {
        Ok(_) => {
            let storage_result = try_join!(
                CoreEnv::get_storage::<Profile>(PROFILE_STORAGE_KEY),
                CoreEnv::get_storage::<LibraryBucket>(LIBRARY_RECENT_STORAGE_KEY),
                CoreEnv::get_storage::<LibraryBucket>(LIBRARY_STORAGE_KEY),
                CoreEnv::get_storage::<StreamsBucket>(STREAMS_STORAGE_KEY),
                CoreEnv::get_storage::<ServerUrlsBucket>(STREAMING_SERVER_URLS_STORAGE_KEY),
                CoreEnv::get_storage::<NotificationsBucket>(NOTIFICATIONS_STORAGE_KEY),
                CoreEnv::get_storage::<SearchHistoryBucket>(SEARCH_HISTORY_STORAGE_KEY),
                CoreEnv::get_storage::<DismissedEventsBucket>(DISMISSED_EVENTS_STORAGE_KEY),
                CoreEnv::get_storage::<RemoteConfigBucket>(REMOTE_CONFIG_STORAGE_KEY)
                    .or_else(|_| future::ok(None)),
            );
            match storage_result {
                Ok((
                    profile,
                    recent_bucket,
                    other_bucket,
                    streams_bucket,
                    server_urls_bucket,
                    notifications_bucket,
                    search_history_bucket,
                    dismissed_events_bucket,
                    remote_config_bucket,
                )) => {
                    let profile = profile.unwrap_or_default();
                    let mut library = LibraryBucket::new(profile.uid(), vec![]);
                    if let Some(recent_bucket) = recent_bucket {
                        library.merge_bucket(recent_bucket);
                    };
                    if let Some(other_bucket) = other_bucket {
                        library.merge_bucket(other_bucket);
                    };
                    let streams_bucket =
                        streams_bucket.unwrap_or_else(|| StreamsBucket::new(profile.uid()));
                    let server_urls_bucket =
                        server_urls_bucket
                            .unwrap_or(ServerUrlsBucket::new::<CoreEnv>(profile.uid()));
                    let notifications_bucket = notifications_bucket
                        .unwrap_or(NotificationsBucket::new::<CoreEnv>(profile.uid(), vec![]));
                    let search_history_bucket =
                        search_history_bucket.unwrap_or(SearchHistoryBucket::new(profile.uid()));
                    let dismissed_events_bucket = dismissed_events_bucket
                        .unwrap_or(DismissedEventsBucket::new(profile.uid()));
                    let (model, effects) = CoreModel::new(
                        profile,
                        library,
                        streams_bucket,
                        server_urls_bucket,
                        notifications_bucket,
                        search_history_bucket,
                        dismissed_events_bucket,
                        remote_config_bucket,
                    );
                    let (runtime, rx) = Runtime::<CoreEnv, _>::new(
                        model,
                        effects.into_iter().collect::<Vec<_>>(),
                        1000,
                    );
                    CoreEnv::exec_concurrent(rx.for_each(move |event| {
                        if let RuntimeEvent::CoreEvent(event) = &event {
                            CoreEnv::exec_concurrent(CoreEnv::get_location_hash().then(
                                enclose!((event) move |location_hash| async move {
                                    let runtime = RUNTIME.read().expect("runtime read failed");
                                    let runtime = runtime
                                        .as_ref()
                                        .expect("runtime is not ready")
                                        .as_ref()
                                        .expect("runtime is not ready");
                                    let model = runtime.model().expect("model read failed");
                                    let path = location_hash.split('#').last().map(|path| path.to_owned()).unwrap_or_default();
                                    CoreEnv::emit_to_analytics(
                                        &WebEvent::CoreEvent(Box::new(event.to_owned())),
                                        &model,
                                        &path
                                    );
                                }),
                            ));
                        };
                        emit_to_ui(serde_json::to_value(&event).expect("serialize core event"));
                        future::ready(())
                    }));
                    *RUNTIME.write().expect("runtime write failed") =
                        Some(Loadable::Ready(runtime));
                    Ok(())
                }
                Err(error) => {
                    *RUNTIME.write().expect("runtime write failed") =
                        Some(Loadable::Err(error.to_owned()));
                    Err(serde_json::to_value(&error).expect("Storage: JsValue from Event"))
                }
            }
        }
        Err(error) => {
            *RUNTIME.write().expect("runtime write failed") = Some(Loadable::Err(error.to_owned()));
            Err(serde_json::to_value(&error).expect("JsValue from Event"))
        }
    }
}

pub fn get_state(field: Value) -> Result<Value, Value> {
    let field_json = Some(field.to_string());

    let field: CoreModelField = serde_json::from_value(field).map_err(|err| {
        json_error(GetStateError::Field {
            error: err.to_string(),
            json: field_json,
        })
    })?;
    let runtime = RUNTIME.read().expect("runtime read failed");
    let runtime = runtime
        .as_ref()
        .ok_or_else(|| json_error(GetStateError::State(State::RuntimeNotSet)))?
        .ready()
        .ok_or_else(|| json_error(GetStateError::State(State::RuntimeNotReady)))?;

    let model = runtime
        .model()
        .map_err(|_| json_error(GetStateError::State(State::ModelReadFailed)))?;
    Ok(model.get_state(&field))
}

pub fn dispatch(action: Value, field: Value, location_hash: String) -> Result<(), Value> {
    let action_json = action.to_string();

    let field_json = Some(field.to_string());

    let action: Action = serde_json::from_value(action).map_err(|err| {
        json_error(DispatchError::Action {
            error: err.to_string(),
            json: action_json,
        })
    })?;
    let field: Option<CoreModelField> = serde_json::from_value(field).map_err(|err| {
        json_error(DispatchError::Field {
            error: err.to_string(),
            json: field_json,
        })
    })?;

    let runtime_action: RuntimeAction<CoreEnv, CoreModel> = RuntimeAction { action, field };
    let location_hash = Some(location_hash);
    Ok(
        dispatch_internal(runtime_action, location_hash).map_err(|state_err| {
            error!(?state_err, "Failed to dispatch action due to");

            json_error(DispatchError::State(state_err))
        })?,
    )
}

fn dispatch_internal(
    runtime_action: RuntimeAction<CoreEnv, CoreModel>,
    location_hash: Option<String>,
) -> Result<(), State> {
    let runtime = RUNTIME.read().expect("runtime read failed");
    let runtime = runtime.as_ref().ok_or(State::RuntimeNotSet)?;

    let runtime = runtime.ready().ok_or(State::RuntimeNotReady)?;

    {
        let model = runtime.model().map_err(|_| State::ModelReadFailed)?;
        let path = location_hash
            .and_then(|location_hash| location_hash.split('#').last().map(|path| path.to_owned()))
            .unwrap_or_default();
        CoreEnv::emit_to_analytics(
            &WebEvent::CoreAction(Box::new(runtime_action.action.to_owned())),
            &model,
            &path,
        );
    }

    let _ = runtime.dispatch(runtime_action);

    Ok(())
}

pub fn analytics(event: Value, location_hash: String) -> Result<(), Value> {
    let event = serde_json::from_value(event).map_err(|err| json_error(err.to_string()))?;
    let runtime = RUNTIME.read().expect("runtime read failed");
    let runtime = runtime
        .as_ref()
        .ok_or_else(|| json_error(GetStateError::State(State::RuntimeNotSet)))?
        .ready()
        .ok_or_else(|| json_error(GetStateError::State(State::RuntimeNotReady)))?;
    let model = runtime
        .model()
        .map_err(|_| json_error(GetStateError::State(State::ModelReadFailed)))?;
    let path = location_hash
        .split('#')
        .last()
        .unwrap_or_default()
        .to_owned();
    CoreEnv::emit_to_analytics(&WebEvent::UIEvent(event), &model, &path);
    Ok(())
}

fn json_error(error: impl Serialize) -> Value {
    serde_json::to_value(error).expect("serialize bridge error")
}

pub fn request(request: crate::contract::CoreRequest) -> Result<Value, Value> {
    use crate::contract::CoreRequest;
    match request {
        CoreRequest::GetState { field } => get_state(field),
        CoreRequest::Dispatch {
            action,
            field,
            location_hash,
        } => {
            dispatch(action, field, location_hash)?;
            Ok(Value::Null)
        }
        CoreRequest::Analytics {
            event,
            location_hash,
        } => {
            analytics(event, location_hash)?;
            Ok(Value::Null)
        }
        CoreRequest::DecodeStream { stream } => Ok(Stream::<StreamSource>::decode(&stream)
            .ok()
            .and_then(|stream| serde_json::to_value(stream).ok())
            .unwrap_or(Value::Null)),
        CoreRequest::EncodeStream { stream } => {
            Ok(serde_json::from_value::<Stream<StreamSource>>(stream)
                .ok()
                .and_then(|stream| stream.encode().ok())
                .map(Value::String)
                .unwrap_or(Value::Null))
        }
    }
}

#[cfg(feature = "native")]
pub fn reset() {
    *RUNTIME
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    RUNTIME.clear_poison();
}
