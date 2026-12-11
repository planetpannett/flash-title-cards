//! Sonarr: which series are monitored.
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct SonarrSeries {
    pub title: String,
    pub tvdb_id: Option<i64>,
    pub monitored: bool,
}

pub struct Sonarr {
    url: String,
    key: String,
    agent: ureq::Agent,
}

impl Sonarr {
    pub fn new(url: &str, key: &str) -> Sonarr {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(60))
            .build();
        Sonarr { url: url.trim().trim_end_matches('/').to_string(), key: key.trim().to_string(), agent }
    }

    pub fn series(&self) -> Result<Vec<SonarrSeries>, String> {
        let v: Value = self
            .agent
            .get(&format!("{}/api/v3/series", self.url))
            .set("X-Api-Key", &self.key)
            .call()
            .map_err(|e| match e {
                ureq::Error::Status(401, _) => "Sonarr said the API key isn't valid".to_string(),
                ureq::Error::Status(c, _) => format!("Sonarr answered {c}"),
                ureq::Error::Transport(_) => "couldn't reach Sonarr".to_string(),
            })?
            .into_json()
            .map_err(|e| e.to_string())?;
        Ok(v.as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|s| SonarrSeries {
                title: s["title"].as_str().unwrap_or("").to_string(),
                tvdb_id: s["tvdbId"].as_i64(),
                monitored: s["monitored"].as_bool().unwrap_or(false),
            })
            .collect())
    }
}
