use futures::{Future, FutureExt};
use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;
use serde_json::json;
use url::Url;

use stremio_core::{
    analytics::Analytics,
    models::{ctx::Ctx, streaming_server::StreamingServer},
    runtime::{
        msg::{Action, ActionCtx, Event},
        EnvFuture,
    },
    types::{api::AuthRequest, resource::StreamSource},
};

use super::{app_version, shell_version, system_language, CoreEnv, INSTALLATION_ID};
use crate::{
    event::{UIEvent, WebEvent},
    model::CoreModel,
};

thread_local! {
    static VISIT_ID: String = hex::encode(CoreEnv::random_buffer(10));
    static ANALYTICS: Analytics<CoreEnv> = Analytics::default();
}
static PLAYER_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^/player/([^/]*)(?:/([^/]*)/([^/]*)/([^/]*)/([^/]*)/([^/]*))?$")
        .expect("Player Regex failed to build")
});

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AnalyticsContext {
    app_type: String,
    app_version: String,
    server_version: Option<String>,
    shell_version: Option<String>,
    system_language: Option<String>,
    app_language: String,
    #[serde(rename = "installationID")]
    installation_id: String,
    #[serde(rename = "visitID")]
    visit_id: String,
    #[serde(rename = "url")]
    path: String,
}

impl CoreEnv {
    pub fn emit_to_analytics(event: &WebEvent, model: &CoreModel, path: &str) {
        let (name, data) = match event {
            WebEvent::UIEvent(UIEvent::LocationPathChanged { prev_path }) => (
                "stateChange".to_owned(),
                json!({ "previousURL": sanitize_location_path(prev_path) }),
            ),
            WebEvent::UIEvent(UIEvent::Search {
                query,
                responses_count,
            }) => (
                "search".to_owned(),
                json!({ "query": query, "rows": responses_count }),
            ),
            WebEvent::UIEvent(UIEvent::Share { url }) => {
                ("share".to_owned(), json!({ "url": url }))
            }
            WebEvent::UIEvent(UIEvent::StreamClicked { stream }) => (
                "streamClicked".to_owned(),
                json!({
                    "type": match &stream.source {
                        StreamSource::Url { .. } => "Url",
                        StreamSource::YouTube { .. } => "YouTube",
                        StreamSource::Torrent { .. } => "Torrent",
                        StreamSource::Rar { .. } => "Rar",
                        StreamSource::Zip { .. } => "Zip",
                        StreamSource::Zip7 { .. } => "7zip",
                        StreamSource::Tgz { .. } => "Tgz",
                        StreamSource::Tar { .. } => "Tar",
                        StreamSource::Nzb { .. } => "Nzb",
                        StreamSource::External { .. } => "External",
                        StreamSource::PlayerFrame { .. } => "PlayerFrame"
                    }
                }),
            ),
            WebEvent::CoreEvent(core_event) => match core_event.as_ref() {
                Event::UserAuthenticated { auth_request } => (
                    "login".to_owned(),
                    json!({
                        "type": match auth_request {
                            AuthRequest::Login { facebook, .. } if *facebook => "facebook",
                            AuthRequest::Login { .. } => "login",
                            AuthRequest::Facebook { .. } => "authWithFacebook",
                            AuthRequest::Apple { .. } => "authWithApple",
                            AuthRequest::LoginWithToken { .. } => "loginWithToken",
                            AuthRequest::Register { .. } => "register",
                        },
                    }),
                ),
                Event::AddonInstalled { transport_url, id } => (
                    "installAddon".to_owned(),
                    json!({
                        "addonTransportUrl": transport_url,
                        "addonID": id
                    }),
                ),
                Event::AddonUninstalled { transport_url, id } => (
                    "removeAddon".to_owned(),
                    json!({
                        "addonTransportUrl": transport_url,
                        "addonID": id
                    }),
                ),
                Event::PlayerPlaying { load_time, context } => (
                    "playerPlaying".to_owned(),
                    json!({
                        "loadTime": load_time,
                        "player": context
                    }),
                ),
                Event::PlayerStopped { context } => {
                    ("playerStopped".to_owned(), json!({ "player": context }))
                }
                Event::PlayerEnded {
                    context,
                    is_binge_enabled,
                    is_playing_next_video,
                } => (
                    "playerEnded".to_owned(),
                    json!({
                       "player": context,
                       "isBingeEnabled": is_binge_enabled,
                       "isPlayingNextVideo": is_playing_next_video
                    }),
                ),
                Event::TraktPlaying { context } => {
                    ("traktPlaying".to_owned(), json!({ "player": context }))
                }
                Event::TraktPaused { context } => {
                    ("traktPaused".to_owned(), json!({ "player": context }))
                }
                _ => return,
            },
            WebEvent::CoreAction(core_action) => match core_action.as_ref() {
                Action::Ctx(ActionCtx::AddToLibrary(meta_preview)) => {
                    let library_item = model.ctx.library.items.get(&meta_preview.id);
                    (
                        "addToLib".to_owned(),
                        json!({
                            "libItemID":  &meta_preview.id,
                            "libItemType": &meta_preview.r#type,
                            "libItemName": &meta_preview.name,
                            "wasTemp": library_item.map(|library_item| library_item.temp).unwrap_or_default(),
                            "isReadded": library_item.map(|library_item| library_item.removed).unwrap_or_default(),
                        }),
                    )
                }
                Action::Ctx(ActionCtx::RemoveFromLibrary(id)) => {
                    match model.ctx.library.items.get(id) {
                        Some(library_item) => (
                            "removeFromLib".to_owned(),
                            json!({
                                "libItemID":  &library_item.id,
                                "libItemType": &library_item.r#type,
                                "libItemName": &library_item.name,
                            }),
                        ),
                        _ => return,
                    }
                }
                Action::Ctx(ActionCtx::Logout) => ("logout".to_owned(), serde_json::Value::Null),
                _ => return,
            },
        };
        ANALYTICS.with(|analytics| {
            analytics.emit(name, data, &model.ctx, &model.streaming_server, path)
        });
    }

    pub fn send_next_analytics_batch() -> impl Future<Output = ()> {
        ANALYTICS.with(|analytics| analytics.send_next_batch())
    }
}

pub(super) fn flush() -> EnvFuture<'static, ()> {
    ANALYTICS.with(|analytics| analytics.flush()).boxed_local()
}

pub(super) fn context(
    ctx: &Ctx,
    streaming_server: &StreamingServer,
    path: &str,
) -> serde_json::Value {
    serde_json::to_value(AnalyticsContext {
        app_type: "stremio-web".to_owned(),
        app_version: app_version(),
        server_version: streaming_server
            .settings
            .as_ref()
            .ready()
            .map(|settings| settings.server_version.to_owned()),
        shell_version: shell_version(),
        system_language: system_language(),
        app_language: ctx.profile.settings.interface_language.to_owned(),
        installation_id: INSTALLATION_ID
            .read()
            .expect("installation id read failed")
            .as_ref()
            .expect("installation id not available")
            .to_owned(),
        visit_id: VISIT_ID.with(Clone::clone),
        path: sanitize_location_path(path),
    })
    .expect("AnalyticsContext to JSON")
}

fn sanitize_location_path(path: &str) -> String {
    match Url::parse(&format!("stremio://{}", path)) {
        Ok(url) => {
            let query = url
                .query()
                .map(|query| format!("?{}", query))
                .unwrap_or_default();
            let path = match PLAYER_REGEX.captures(url.path()) {
                Some(captures) => {
                    match (
                        captures.get(3),
                        captures.get(4),
                        captures.get(5),
                        captures.get(6),
                    ) {
                        (Some(match_3), Some(match_4), Some(match_5), Some(match_6)) => {
                            format!(
                                "/player/***/***/{cap_3}/{cap_4}/{cap_5}/{cap_6}",
                                cap_3 = match_3.as_str(),
                                cap_4 = match_4.as_str(),
                                cap_5 = match_5.as_str(),
                                cap_6 = match_6.as_str(),
                            )
                        }
                        _ => "/player/***".to_owned(),
                    }
                }
                _ => url.path().to_owned(),
            };
            format!("{}{}", path, query)
        }
        _ => path.to_owned(),
    }
}
