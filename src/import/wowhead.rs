use std::collections::HashMap;

use indexmap::IndexSet;
use laravel::config::Section;
use laravel::container::singleton;
use laravel::http::client::Client;
use laravel::prelude::*;
use laravel::stream::{self, StreamExt};

use crate::config::Gear;

pub struct WowheadClient {
    http: Client,
    base_url: String,
}

#[singleton]
async fn wowhead_client(gear: Section<Gear>) -> laravel::Result<WowheadClient> {
    Ok(WowheadClient {
        http: Client::new()
            .user_agent(&gear.user_agent)
            .connect_timeout(10.seconds())
            .timeout(30.seconds()),
        base_url: gear.wowhead_base_url.trim_end_matches('/').to_owned(),
    })
}

impl WowheadClient {
    /// Icon keys as wow.zamimg.com serves them, by achievement ID. Achievements Wowhead doesn't
    /// answer for are left out, since a missing icon shouldn't block a data refresh.
    pub async fn achievement_icons(&self, achievement_ids: &[i64]) -> HashMap<i64, String> {
        let ids: IndexSet<i64> = achievement_ids.iter().copied().collect();

        stream::iter(ids)
            .map(|id| async move {
                let response = self
                    .http
                    .get(format!("{}/tooltip/achievement/{id}", self.base_url))
                    .send()
                    .await
                    .ok()
                    .filter(|response| response.successful())?;
                let tooltip: serde_json::Value = response.json().ok()?;
                let icon = tooltip.get("icon")?.as_str().filter(|icon| !icon.is_empty())?;

                Some((id, icon.to_lowercase()))
            })
            .buffer_unordered(8)
            .filter_map(|icon| async move { icon })
            .collect()
            .await
    }
}
