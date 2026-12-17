//! Talks to the Plex server: TV libraries, shows, episodes, images, and uploading cards.
use crate::library::{Episode, Series};
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

pub struct Plex {
    url: String,
    token: String,
    agent: ureq::Agent,
}

#[derive(Clone, Debug)]
pub struct Section {
    pub key: String,
    pub title: String,
}

fn err(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(401, _) => "Plex said the token isn't valid".into(),
        ureq::Error::Status(code, _) => format!("Plex answered {code}"),
        ureq::Error::Transport(t) => format!("couldn't reach Plex ({})", t.kind()),
    }
}

fn s(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn i(v: &Value, k: &str) -> Option<i64> {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_i64(),
        Some(Value::String(s)) => s.parse().ok(),
        _ => None,
    }
}

impl Plex {
    pub fn new(url: &str, token: &str) -> Plex {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(60))
            .user_agent(&format!("FlashTitleCards/{}", crate::paths::VERSION))
            .build();
        Plex { url: url.trim().trim_end_matches('/').to_string(), token: token.trim().to_string(), agent }
    }

    fn get(&self, path: &str) -> Result<Value, String> {
        let sep = if path.contains('?') { '&' } else { '?' };
        let url = format!("{}{path}{sep}X-Plex-Token={}", self.url, self.token);
        let resp = self
            .agent
            .get(&url)
            .set("Accept", "application/json")
            .set("X-Plex-Client-Identifier", "flash-title-cards")
            .set("X-Plex-Product", "Flash Title Cards")
            .call()
            .map_err(err)?;
        resp.into_json::<Value>().map_err(|e| format!("unexpected answer from Plex ({e})"))
    }

    /// The server's name (used by Test connection)
    pub fn test(&self) -> Result<String, String> {
        let v = self.get("/")?;
        let name = s(&v["MediaContainer"], "friendlyName");
        Ok(if name.is_empty() { "Plex".into() } else { name })
    }

    pub fn tv_sections(&self) -> Result<Vec<Section>, String> {
        let v = self.get("/library/sections")?;
        let dirs = v["MediaContainer"]["Directory"].as_array().cloned().unwrap_or_default();
        Ok(dirs
            .iter()
            .filter(|d| s(d, "type") == "show")
            .map(|d| Section { key: s(d, "key"), title: s(d, "title") })
            .collect())
    }

    /// Every show in a library, without episodes
    pub fn shows(&self, section: &Section) -> Result<Vec<Series>, String> {
        let v = self.get(&format!("/library/sections/{}/all?type=2&includeGuids=1", section.key))?;
        let items = v["MediaContainer"]["Metadata"].as_array().cloned().unwrap_or_default();
        Ok(items
            .iter()
            .map(|m| {
                let (tmdb_id, tvdb_id) = guids(m);
                let logo = m["Image"]
                    .as_array()
                    .and_then(|imgs| imgs.iter().find(|i| s(i, "type") == "clearLogo"))
                    .map(|i| s(i, "url"))
                    .unwrap_or_default();
                Series {
                    key: s(m, "ratingKey"),
                    title: s(m, "title"),
                    year: i(m, "year"),
                    library: section.title.clone(),
                    tmdb_id,
                    tvdb_id,
                    logo,
                    thumb: s(m, "thumb"),
                    episodes: Vec::new(),
                }
            })
            .collect())
    }

    pub fn episodes(&self, show_key: &str) -> Result<Vec<Episode>, String> {
        let v = self.get(&format!("/library/metadata/{show_key}/allLeaves"))?;
        let items = v["MediaContainer"]["Metadata"].as_array().cloned().unwrap_or_default();
        let mut out: Vec<Episode> = items
            .iter()
            .filter_map(|m| {
                Some(Episode {
                    key: s(m, "ratingKey"),
                    season: i(m, "parentIndex")?,
                    episode: i(m, "index")?,
                    absolute: i(m, "absoluteIndex"),
                    title: s(m, "title"),
                    thumb: s(m, "thumb"),
                    watched: i(m, "viewCount").unwrap_or(0) > 0,
                })
            })
            .collect();
        out.sort_by_key(|e| (e.season, e.episode));
        Ok(out)
    }

    /// Download one of the server's images (a thumb or logo path) to bytes
    pub fn image(&self, path: &str) -> Result<Vec<u8>, String> {
        let url = if path.starts_with("http") {
            path.to_string()
        } else {
            let sep = if path.contains('?') { '&' } else { '?' };
            format!("{}{path}{sep}X-Plex-Token={}", self.url, self.token)
        };
        let resp = self.agent.get(&url).call().map_err(err)?;
        let mut buf = Vec::new();
        resp.into_reader().take(80 * 1024 * 1024).read_to_end(&mut buf).map_err(|e| e.to_string())?;
        Ok(buf)
    }

    /// The episode's own picture, before any card was uploaded: the first poster in its list
    /// that Plex made from the video (not one we uploaded).
    pub fn original_frame(&self, episode_key: &str) -> Result<Option<Vec<u8>>, String> {
        let v = self.get(&format!("/library/metadata/{episode_key}/posters"))?;
        let items = v["MediaContainer"]["Metadata"].as_array().cloned().unwrap_or_default();
        for m in items {
            let key = s(&m, "key");
            let provider = s(&m, "provider");
            // uploaded posters have an upload:// rating key; Plex's own frames don't
            if s(&m, "ratingKey").starts_with("upload://") || provider == "local" {
                continue;
            }
            if !key.is_empty() {
                return self.image(&key).map(Some);
            }
        }
        Ok(None)
    }

    /// The picture Plex shows for the episode now (an uploaded one included)
    pub fn current_picture(&self, episode_key: &str) -> Result<Option<Vec<u8>>, String> {
        let v = self.get(&format!("/library/metadata/{episode_key}"))?;
        let thumb = v["MediaContainer"]["Metadata"].get(0).map(|m| s(m, "thumb")).unwrap_or_default();
        if thumb.is_empty() {
            return Ok(None);
        }
        self.image(&thumb).map(Some)
    }

    /// Whether a picture was ever uploaded to the episode (by this app or another)
    pub fn has_uploaded_picture(&self, episode_key: &str) -> bool {
        let Ok(v) = self.get(&format!("/library/metadata/{episode_key}/posters")) else { return true };
        v["MediaContainer"]["Metadata"]
            .as_array()
            .map(|items| items.iter().any(|m| s(m, "ratingKey").starts_with("upload://") || s(m, "provider") == "local"))
            .unwrap_or(false)
    }

    /// Choose Plex's own picture for the episode again (the first that wasn't uploaded)
    pub fn restore_original(&self, episode_key: &str) -> Result<(), String> {
        let v = self.get(&format!("/library/metadata/{episode_key}/posters"))?;
        let items = v["MediaContainer"]["Metadata"].as_array().cloned().unwrap_or_default();
        let own = items
            .iter()
            .map(|m| s(m, "ratingKey"))
            .find(|k| !k.is_empty() && !k.starts_with("upload://"))
            .ok_or("Plex has no picture of its own for this episode")?;
        let url = format!(
            "{}/library/metadata/{episode_key}/poster?url={}&X-Plex-Token={}",
            self.url,
            enc(&own),
            self.token
        );
        self.agent.put(&url).set("X-Plex-Client-Identifier", "flash-title-cards").call().map_err(err)?;
        Ok(())
    }

    /// Upload a card as the episode's picture
    pub fn upload(&self, episode_key: &str, image: &[u8]) -> Result<(), String> {
        let url = format!("{}/library/metadata/{episode_key}/posters?X-Plex-Token={}", self.url, self.token);
        self.agent
            .post(&url)
            .set("X-Plex-Client-Identifier", "flash-title-cards")
            .send_bytes(image)
            .map_err(err)?;
        Ok(())
    }
}

fn guids(m: &Value) -> (Option<i64>, Option<i64>) {
    let mut tmdb = None;
    let mut tvdb = None;
    for g in m["Guid"].as_array().cloned().unwrap_or_default() {
        let id = s(&g, "id");
        if let Some(n) = id.strip_prefix("tmdb://") {
            tmdb = n.parse().ok();
        } else if let Some(n) = id.strip_prefix("tvdb://") {
            tvdb = n.parse().ok();
        }
    }
    (tmdb, tvdb)
}

/// Percent-encode a value for a query string
fn enc(v: &str) -> String {
    let mut out = String::new();
    for b in v.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
