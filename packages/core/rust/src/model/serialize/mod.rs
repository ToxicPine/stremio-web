pub mod board_catalogs;
pub mod calendar;
pub mod catalogs_with_extra;
pub mod continue_watching_preview;
pub mod ctx;
pub mod data_export;
pub mod discover;
pub mod installed_addons;
pub mod library;
pub mod live_tv_continue_watching;
pub mod live_tv_guide;
pub mod local_search;
pub mod meta_details;
pub mod player;
pub mod remote_addons;
pub mod streaming_server;

pub use self::{
    board_catalogs::serialize_board_catalogs, calendar::serialize_calendar,
    continue_watching_preview::serialize_continue_watching_preview, ctx::serialize_ctx,
    data_export::serialize_data_export, discover::serialize_discover,
    installed_addons::serialize_installed_addons, library::serialize_library,
    live_tv_continue_watching::serialize_live_tv_continue_watching,
    live_tv_guide::serialize_live_tv_guide, local_search::serialize_local_search,
    meta_details::serialize_meta_details, player::serialize_player,
    remote_addons::serialize_remote_addons, streaming_server::serialize_streaming_server,
};
