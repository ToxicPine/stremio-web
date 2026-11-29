use stremio_core::deep_links::{
    AddonsDeepLinks, CalendarDeepLinks, CalendarItemDeepLinks, DiscoverDeepLinks, LibraryDeepLinks,
    LibraryItemDeepLinks, LiveTvGuideDeepLinks, LocalSearchItemDeepLinks, MetaItemDeepLinks,
    SearchHistoryItemDeepLinks, StreamDeepLinks, VideoDeepLinks,
};

pub trait DeepLinksExt {
    fn into_web_deep_links(self) -> Self;
}

impl DeepLinksExt for AddonsDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            addons: self.addons.replace("stremio://", "#"),
        }
    }
}

impl DeepLinksExt for CalendarDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            calendar: self.calendar.replace("stremio://", "#"),
        }
    }
}

impl DeepLinksExt for CalendarItemDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            meta_details_streams: self.meta_details_streams.replace("stremio://", "#"),
        }
    }
}

impl DeepLinksExt for DiscoverDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            discover: self.discover.replace("stremio://", "#"),
        }
    }
}

impl DeepLinksExt for LibraryDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            library: self.library.replace("stremio://", "#"),
        }
    }
}

impl DeepLinksExt for LibraryItemDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            meta_details_videos: self
                .meta_details_videos
                .map(|meta_details_videos| meta_details_videos.replace("stremio://", "#")),
            meta_details_streams: self
                .meta_details_streams
                .map(|meta_details_streams| meta_details_streams.replace("stremio://", "#")),
            player: self.player.map(|player| player.replace("stremio://", "#")),
            external_player: self.external_player,
        }
    }
}

impl DeepLinksExt for LiveTvGuideDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            live_tv_guide: self.live_tv_guide.replace("stremio://", "#"),
        }
    }
}

impl DeepLinksExt for LocalSearchItemDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            search: self.search.replace("stremio://", "#"),
        }
    }
}

impl DeepLinksExt for MetaItemDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            meta_details_videos: self
                .meta_details_videos
                .map(|meta_details_videos| meta_details_videos.replace("stremio://", "#")),
            meta_details_streams: self
                .meta_details_streams
                .map(|meta_details_streams| meta_details_streams.replace("stremio://", "#")),
            player: self.player.map(|player| player.replace("stremio://", "#")),
        }
    }
}

impl DeepLinksExt for SearchHistoryItemDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            search: self.search.replace("stremio://", "#"),
        }
    }
}

impl DeepLinksExt for StreamDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            player: self.player.replace("stremio://", "#"),
            external_player: self.external_player,
        }
    }
}

impl DeepLinksExt for VideoDeepLinks {
    fn into_web_deep_links(self) -> Self {
        Self {
            meta_details_videos: self.meta_details_videos.replace("stremio://", "#"),
            meta_details_streams: self.meta_details_streams.replace("stremio://", "#"),
            player: self.player.map(|player| player.replace("stremio://", "#")),
            external_player: self.external_player,
        }
    }
}
