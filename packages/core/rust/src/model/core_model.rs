use serde_json::Value;

use super::serialize::*;

#[cfg(debug_assertions)]
use serde::Serialize;

use stremio_core::{
    models::{
        addon_details::AddonDetails,
        board_catalogs::BoardCatalogs,
        calendar::Calendar,
        catalog_with_filters::CatalogWithFilters,
        catalogs_with_extra::CatalogsWithExtra,
        continue_watching_preview::ContinueWatchingPreview,
        ctx::Ctx,
        data_export::DataExport,
        installed_addons_with_filters::InstalledAddonsWithFilters,
        library_with_filters::{ContinueWatchingFilter, LibraryWithFilters, NotRemovedFilter},
        link::Link,
        live_tv_continue_watching::LiveTvContinueWatching,
        live_tv_guide::LiveTvGuide,
        local_search::LocalSearch,
        meta_details::MetaDetails,
        player::Player,
        streaming_server::StreamingServer,
    },
    runtime::Effects,
    types::{
        addon::Descriptor, api::LinkAuthKey, events::DismissedEventsBucket, library::LibraryBucket,
        notifications::NotificationsBucket, profile::Profile, remote_config::RemoteConfigBucket,
        resource::MetaItemPreview, search_history::SearchHistoryBucket,
        server_urls::ServerUrlsBucket, streams::StreamsBucket,
    },
    Model,
};

use super::SerializeModel;
use crate::env::CoreEnv;

#[derive(Model, Clone)]
#[cfg_attr(debug_assertions, derive(Serialize))]
#[model(CoreEnv)]
pub struct CoreModel {
    pub ctx: Ctx,
    pub auth_link: Link<LinkAuthKey>,
    pub data_export: DataExport,
    pub continue_watching_preview: ContinueWatchingPreview,
    pub board: CatalogsWithExtra,
    pub board_catalogs: BoardCatalogs,
    pub discover: CatalogWithFilters<MetaItemPreview>,
    pub library: LibraryWithFilters<NotRemovedFilter>,
    pub continue_watching: LibraryWithFilters<ContinueWatchingFilter>,
    pub calendar: Calendar,
    pub live_tv_guide: LiveTvGuide,
    pub live_tv_continue_watching: LiveTvContinueWatching,
    pub search: CatalogsWithExtra,
    /// Pre-loaded results for local search
    pub local_search: LocalSearch,
    pub meta_details: MetaDetails,
    pub remote_addons: CatalogWithFilters<Descriptor>,
    pub installed_addons: InstalledAddonsWithFilters,
    pub addon_details: AddonDetails,
    pub streaming_server: StreamingServer,
    pub player: Player,
}

impl CoreModel {
    pub fn new(
        profile: Profile,
        library: LibraryBucket,
        streams: StreamsBucket,
        server_urls: ServerUrlsBucket,
        notifications: NotificationsBucket,
        search_history: SearchHistoryBucket,
        dismissed_events: DismissedEventsBucket,
        remote_config: Option<RemoteConfigBucket>,
    ) -> (CoreModel, Effects) {
        let (continue_watching_preview, continue_watching_preview_effects) =
            ContinueWatchingPreview::new(&library, &notifications);
        let (discover, discover_effects) = CatalogWithFilters::<MetaItemPreview>::new(&profile);
        let (library_, library_effects) =
            LibraryWithFilters::<NotRemovedFilter>::new(&library, &notifications);
        let (continue_watching, continue_watching_effects) =
            LibraryWithFilters::<ContinueWatchingFilter>::new(&library, &notifications);
        let (remote_addons, remote_addons_effects) =
            CatalogWithFilters::<Descriptor>::new(&profile);
        let (installed_addons, installed_addons_effects) =
            InstalledAddonsWithFilters::new(&profile);
        let (streaming_server, streaming_server_effects) =
            StreamingServer::new::<CoreEnv>(&profile);
        let (local_search, local_search_effects) = LocalSearch::new::<CoreEnv>();
        let model = CoreModel {
            ctx: Ctx::new(
                profile,
                library,
                streams,
                server_urls,
                notifications,
                search_history,
                dismissed_events,
            )
            .with_remote_config::<CoreEnv>(remote_config),
            auth_link: Default::default(),
            data_export: Default::default(),
            local_search,
            continue_watching_preview,
            board: Default::default(),
            board_catalogs: Default::default(),
            discover,
            library: library_,
            continue_watching,
            calendar: Default::default(),
            live_tv_guide: Default::default(),
            live_tv_continue_watching: Default::default(),
            search: Default::default(),
            meta_details: Default::default(),
            remote_addons,
            installed_addons,
            addon_details: Default::default(),
            streaming_server,
            player: Player {
                collect_seek_logs: true,
                ..Default::default()
            },
        };
        (
            model,
            continue_watching_preview_effects
                .join(discover_effects)
                .join(library_effects)
                .join(continue_watching_effects)
                .join(remote_addons_effects)
                .join(installed_addons_effects)
                .join(streaming_server_effects)
                .join(local_search_effects),
        )
    }
    pub fn get_state(&self, field: &CoreModelField) -> Value {
        match field {
            CoreModelField::Ctx => serialize_ctx(&self.ctx),
            CoreModelField::AuthLink => {
                serde_json::to_value(&self.auth_link).expect("Value from AuthLink")
            }
            CoreModelField::DataExport => serialize_data_export(&self.data_export),
            CoreModelField::ContinueWatchingPreview => serialize_continue_watching_preview(
                &self.continue_watching_preview,
                &self.ctx.streams,
                self.streaming_server.base_url.as_ref(),
                &self.ctx.profile.settings,
            ),
            CoreModelField::Board => catalogs_with_extra::CatalogsWithExtra::new(
                &self.board,
                &self.ctx,
                &self.streaming_server,
            )
            .serialize_model()
            .expect("Value from model::CatalogsWithExtra"),
            CoreModelField::BoardCatalogs => {
                serialize_board_catalogs(&self.board_catalogs, &self.ctx)
            }
            CoreModelField::Discover => {
                serialize_discover(&self.discover, &self.ctx, &self.streaming_server)
            }
            CoreModelField::Library => serialize_library(
                &self.library,
                &self.ctx,
                self.streaming_server.base_url.as_ref(),
                "library".to_owned(),
            ),
            CoreModelField::ContinueWatching => serialize_library(
                &self.continue_watching,
                &self.ctx,
                self.streaming_server.base_url.as_ref(),
                "continuewatching".to_owned(),
            ),
            CoreModelField::Search => catalogs_with_extra::CatalogsWithExtra::new(
                &self.search,
                &self.ctx,
                &self.streaming_server,
            )
            .serialize_model()
            .expect("Value from model::CatalogsWithExtra"),
            CoreModelField::Calendar => serialize_calendar(&self.calendar),
            CoreModelField::LiveTvGuide => serialize_live_tv_guide(
                &self.live_tv_guide,
                self.streaming_server.base_url.as_ref(),
                &self.ctx.profile.settings,
            ),
            CoreModelField::LiveTvContinueWatching => serialize_live_tv_continue_watching(
                &self.live_tv_continue_watching,
                self.streaming_server.base_url.as_ref(),
                &self.ctx.profile.settings,
            ),
            CoreModelField::LocalSearch => serialize_local_search(&self.local_search),
            CoreModelField::MetaDetails => serialize_meta_details::<CoreEnv>(
                &self.meta_details,
                &self.ctx,
                &self.streaming_server,
            ),
            CoreModelField::RemoteAddons => serialize_remote_addons(&self.remote_addons, &self.ctx),
            CoreModelField::InstalledAddons => serialize_installed_addons(&self.installed_addons),
            CoreModelField::AddonDetails => {
                serde_json::to_value(&self.addon_details).expect("Value from AddonDetails")
            }
            CoreModelField::StreamingServer => serialize_streaming_server(&self.streaming_server),
            CoreModelField::Player => {
                serialize_player::<CoreEnv>(&self.player, &self.ctx, &self.streaming_server)
            }
        }
    }
}
