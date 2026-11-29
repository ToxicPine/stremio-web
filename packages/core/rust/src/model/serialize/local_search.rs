use itertools::Itertools;
use serde::Serialize;
use serde_json::Value;

use stremio_core::deep_links::LocalSearchItemDeepLinks;
use stremio_core::models::local_search::{LocalSearch, Searchable};

use crate::model::DeepLinksExt;

mod model {
    use super::*;

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct LocalSearch<'a> {
        /// The results of the search autocompletion
        pub items: Vec<LocalSearchItem<'a>>,
    }

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct LocalSearchItem<'a> {
        pub query: &'a String,
        pub deep_links: LocalSearchItemDeepLinks,
    }
}
pub fn serialize_local_search(local_search: &LocalSearch) -> Value {
    serde_json::to_value(&model::LocalSearch {
        items: local_search
            .search_results
            .to_owned()
            .iter()
            .map(|Searchable { name, .. }| model::LocalSearchItem {
                query: name,
                deep_links: LocalSearchItemDeepLinks::from(name).into_web_deep_links(),
            })
            .unique_by(|i| i.query)
            .collect(),
    })
    .expect("Value from model::LocalSearch")
}
