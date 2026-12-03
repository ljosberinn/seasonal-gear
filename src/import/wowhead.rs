use std::collections::{HashMap, HashSet};

use laravel::config::Section;
use laravel::container::singleton;
use laravel::http::client::Client;
use laravel::prelude::*;
use serde::Deserialize;

use crate::config::Gear;

pub struct WowheadClient {
    http: Client,
    base_url: String,
}

#[derive(Deserialize)]
struct AchievementName {
    id: i64,
    icon: Option<String>,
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
    /// Icon keys as wow.zamimg.com serves them, by achievement ID, from the data environment at
    /// `path` (such as `ptr-2`), which is the only place Wowhead knows a PTR's new achievements.
    /// Achievements Wowhead doesn't list are left out, since a missing icon shouldn't block a data
    /// refresh.
    pub async fn achievement_icons(&self, path: Option<&str>, achievement_ids: &[i64]) -> HashMap<i64, String> {
        let wanted: HashSet<i64> = achievement_ids.iter().copied().collect();
        let path = path.map(|path| format!("/{path}")).unwrap_or_default();

        let Some(response) = self
            .http
            .get(format!("{}{path}/data/achievement-names", self.base_url))
            .send()
            .await
            .ok()
            .filter(|response| response.successful())
        else {
            return HashMap::new();
        };
        let achievements: Vec<AchievementName> = response.json().unwrap_or_default();

        achievements
            .into_iter()
            .filter(|achievement| wanted.contains(&achievement.id))
            .filter_map(|achievement| {
                let icon = achievement.icon.filter(|icon| !icon.is_empty())?;

                Some((achievement.id, icon.to_lowercase()))
            })
            .collect()
    }
}
