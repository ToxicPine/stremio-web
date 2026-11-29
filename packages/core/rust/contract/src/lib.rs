use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Platform configuration. The browser and Android use the same wire contract.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "types", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CoreOptions {
    pub app_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "types", ts(optional))]
    pub shell_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "types", ts(optional))]
    pub platform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "types", ts(optional))]
    pub os: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "types", ts(optional))]
    pub notification_templates: Option<Vec<String>>,
}

/// JSON stays at the Stremio model boundary; transport details stay out of apps.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "types", derive(ts_rs::TS))]
#[serde(tag = "method", content = "args", rename_all = "camelCase")]
pub enum CoreRequest {
    GetState {
        field: Value,
    },
    Dispatch {
        action: Value,
        field: Value,
        #[serde(rename = "locationHash")]
        location_hash: String,
    },
    Analytics {
        event: Value,
        #[serde(rename = "locationHash")]
        location_hash: String,
    },
    DecodeStream {
        stream: String,
    },
    EncodeStream {
        stream: Value,
    },
}
