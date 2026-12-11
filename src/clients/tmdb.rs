//! TMDB: episode stills, for when Plex has no picture for an episode (or you prefer TMDB's).
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

pub struct Tmdb {
    key: String,
    agent: ureq::Agent,
}

impl Tmdb {
    pub fn new(key: &str) -> Tmdb {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(60))
            .build();
        Tmdb { key: key.trim().to_string(), agent }
    }

    fn get(&self, path: &str) -> Result<Value, String> {
        let sep = if path.contains('?') { '&' } else { '?' };
        let url = format!("https://api.themoviedb.org/3{path}{sep}api_key={}", self.key);
        self.agent
            .get(&url)
            .call()
            .map_err(|e| match e {
                ureq::Error::Status(401, _) => "TMDB said the API key isn't valid".to_string(),
                ureq::Error::Status(404, _) => "not found on TMDB".to_string(),
                ureq::Error::Status(c, _) => format!("TMDB answered {c}"),
                ureq::Error::Transport(_) => "couldn't reach TMDB".to_string(),
            })?
            .into_json()
            .map_err(|e| e.to_string())
    }

    pub fn test(&self) -> Result<(), String> {
        self.get("/configuration").map(|_| ())
    }

    /// Find the show's TMDB id by name and year
    pub fn find_show(&self, title: &str, year: Option<i64>) -> Result<Option<i64>, String> {
        let q: String = title
            .bytes()
            .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
            .collect();
        let mut path = format!("/search/tv?query={q}");
        if let Some(y) = year {
            path.push_str(&format!("&first_air_date_year={y}"));
        }
        let v = self.get(&path)?;
        Ok(v["results"].as_array().and_then(|r| r.first()).and_then(|r| r["id"].as_i64()))
    }

    /// The best-rated still for an episode, as image bytes
    pub fn episode_still(&self, show: i64, season: i64, episode: i64) -> Result<Option<Vec<u8>>, String> {
        let v = self.get(&format!("/tv/{show}/season/{season}/episode/{episode}/images"))?;
        let mut stills = v["stills"].as_array().cloned().unwrap_or_default();
        stills.sort_by(|a, b| {
            let va = a["vote_average"].as_f64().unwrap_or(0.0);
            let vb = b["vote_average"].as_f64().unwrap_or(0.0);
            vb.partial_cmp(&va).unwrap_or(std::cmp::Ordering::Equal)
        });
        let Some(path) = stills.first().and_then(|s| s["file_path"].as_str()) else { return Ok(None) };
        let resp = self
            .agent
            .get(&format!("https://image.tmdb.org/t/p/original{path}"))
            .call()
            .map_err(|_| "couldn't download the TMDB still".to_string())?;
        let mut buf = Vec::new();
        resp.into_reader().take(80 * 1024 * 1024).read_to_end(&mut buf).map_err(|e| e.to_string())?;
        Ok(Some(buf))
    }
}
