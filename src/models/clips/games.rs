use arc_swap::ArcSwap;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, LazyLock},
    time::Duration,
};

use crate::models::error::WayclipError;

const BUNDLED_GAMES_JSON: &str = include_str!("../../../assets/games.json");
const REMOTE_GAMES_URL: &str = "https://games.wayclip.com/games.json";

static REGISTRY: LazyLock<ArcSwap<GameRegistry>> =
    LazyLock::new(|| ArcSwap::from_pointee(GameRegistry::load_initial()));

/// Represents a single game
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Game {
    /// Lowercase identifier: the_finals
    pub slug: String,
    /// Display name: THE FINALS
    pub name: String,
    /// Steam App ID
    #[serde(default)]
    pub steam_appid: Option<u32>,
    /// IGDB ID
    #[serde(default)]
    pub igdb_id: Option<u32>,
    /// Discord app ID
    #[serde(default)]
    pub discord_id: Option<String>,
    /// Discord icon hash
    #[serde(default)]
    pub icon_hash: Option<String>,
}

impl Game {
    /// Creates a new game instance generating a slug from the given name
    pub fn new(name: impl Into<String>, steam_appid: Option<u32>) -> Self {
        let name = name.into();
        let slug = Self::slugify(&name);
        Self {
            slug,
            name,
            steam_appid,
            igdb_id: None,
            discord_id: None,
            icon_hash: None,
        }
    }

    /// Square logo URL, derived from the Discord application icon hash
    pub fn icon_url(&self) -> Option<String> {
        let discord_id = self.discord_id.as_ref()?;
        let icon_hash = self.icon_hash.as_ref()?;
        Some(format!(
            "https://cdn.discordapp.com/app-icons/{discord_id}/{icon_hash}.png?size=256"
        ))
    }

    /// Create slug
    pub fn slugify(name: &str) -> String {
        let mut out = String::with_capacity(name.len());
        let mut last_dash = true;

        for c in name.chars() {
            if c.is_ascii_alphanumeric() {
                out.push(c.to_ascii_lowercase());
                last_dash = false;
            } else if !last_dash {
                out.push('_');
                last_dash = true;
            }
        }
        if out.ends_with('_') {
            out.pop();
        }
        out
    }
}

/// Game entry format (compacted)
#[derive(Deserialize)]
struct GameEntry {
    #[serde(rename = "i", alias = "igdb_id", default)]
    igdb_id: Option<u32>,
    #[serde(rename = "n", alias = "name")]
    name: String,
    #[serde(rename = "k", alias = "slug", default)]
    slug: Option<String>,
    #[serde(rename = "s", alias = "steam_appid", default)]
    steam_appid: Option<u32>,
    #[serde(rename = "d", alias = "discord_id", default)]
    discord_id: Option<String>,
    #[serde(rename = "h", alias = "icon_hash", default)]
    icon_hash: Option<String>,
    #[serde(rename = "e", alias = "exes", default)]
    exes: Vec<String>,
}

#[derive(Default, Deserialize)]
struct UserGamesConfig {
    #[serde(default)]
    games: Vec<GameEntry>,
}

/// Lookups via hashmaps
#[derive(Default)]
pub struct GameRegistry {
    by_slug: HashMap<String, usize>,
    by_exe: HashMap<String, usize>,
    by_steam_appid: HashMap<u32, usize>,
    all: Vec<Game>,
}

impl GameRegistry {
    /// Returns the global registry instance
    pub fn global() -> Arc<Self> {
        REGISTRY.load_full()
    }

    fn load_initial() -> Self {
        Self::load_disk_cache().unwrap_or_else(Self::load_fallback)
    }

    fn load_fallback() -> Self {
        Self::build_from_json(BUNDLED_GAMES_JSON).unwrap_or_default()
    }

    /// Build from JSON
    /// User overrides in ~/.config/wayclip/games.toml
    pub fn build_from_json(raw_json: &str) -> Result<Self, WayclipError> {
        let mut entries: Vec<GameEntry> = serde_json::from_str(raw_json)
            .map_err(|e| WayclipError::Validation(e.to_string().into()))?;

        if let Some(config_path) = dirs::config_dir().map(|p| p.join("wayclip/games.toml"))
            && let Ok(raw) = fs::read_to_string(config_path)
            && let Ok(cfg) = toml::from_str::<UserGamesConfig>(&raw)
        {
            entries.extend(cfg.games);
        }

        // Pairing
        let mut paired: Vec<(Game, Vec<String>)> = entries
            .into_iter()
            .map(|entry| {
                let slug = entry.slug.unwrap_or_else(|| Game::slugify(&entry.name));
                (
                    Game {
                        slug,
                        name: entry.name,
                        steam_appid: entry.steam_appid,
                        igdb_id: entry.igdb_id,
                        discord_id: entry.discord_id,
                        icon_hash: entry.icon_hash,
                    },
                    entry.exes,
                )
            })
            .collect();

        // Sorting alphabetically by name
        paired.sort_by(|a, b| a.0.name.to_lowercase().cmp(&b.0.name.to_lowercase()));

        let mut all = Vec::with_capacity(paired.len());
        let mut by_slug = HashMap::with_capacity(paired.len());
        let mut by_exe = HashMap::with_capacity(paired.len() * 2);
        let mut by_steam_appid = HashMap::with_capacity(paired.len());

        for (idx, (game, exes)) in paired.into_iter().enumerate() {
            for exe in exes {
                by_exe.insert(normalize_exe(&exe), idx);
            }
            if let Some(appid) = game.steam_appid {
                by_steam_appid.insert(appid, idx);
            }
            by_slug.insert(game.slug.clone(), idx);
            all.push(game);
        }

        Ok(Self {
            by_slug,
            by_exe,
            by_steam_appid,
            all,
        })
    }

    fn cache_paths() -> Option<(PathBuf, PathBuf)> {
        let dir = dirs::cache_dir()?.join("wayclip");
        Some((dir.join("games.json"), dir.join("games.json.etag")))
    }

    fn load_disk_cache() -> Option<Self> {
        let (cache_file, _) = Self::cache_paths()?;
        let raw = fs::read_to_string(cache_file).ok()?;
        Self::build_from_json(&raw).ok()
    }

    /// Fetch remote `games.json` and use ETags
    pub async fn fetch_and_update() -> Result<bool, WayclipError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()?;

        let mut req = client.get(REMOTE_GAMES_URL);
        let paths = Self::cache_paths();

        if let Some((_, ref etag_path)) = paths
            && let Ok(etag) = fs::read_to_string(etag_path)
        {
            req = req.header(reqwest::header::IF_NONE_MATCH, etag.trim());
        }

        let resp = req.send().await?;

        // 304 Not Modified -> data is up to date
        if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
            log::debug!("Games registry already up to date (304)");
            return Ok(false);
        }

        if !resp.status().is_success() {
            return Err(WayclipError::Error(
                format!("Failed to download games registry: HTTP {}", resp.status()).into(),
            ));
        }

        let new_etag = resp
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        let raw_json = resp.text().await?;
        let new_registry = Self::build_from_json(&raw_json)?;

        if let Some((cache_path, etag_path)) = paths {
            if let Some(parent) = cache_path.parent() {
                fs::create_dir_all(parent).ok();
            }
            let tmp_path = cache_path.with_extension("tmp");
            if fs::write(&tmp_path, &raw_json).is_ok() {
                fs::rename(&tmp_path, &cache_path).ok();
            }
            if let Some(etag) = new_etag {
                fs::write(etag_path, etag).ok();
            }
        }

        log::debug!(
            "Loaded updated games registry with {} titles",
            new_registry.all.len()
        );
        REGISTRY.store(Arc::new(new_registry));

        Ok(true)
    }

    /// Spawn background worker to sync games
    pub fn spawn_periodic_updater(interval: Duration) {
        tokio::spawn(async move {
            if let Err(e) = Self::fetch_and_update().await {
                log::debug!("Games update check skipped/failed: {e}");
            }
            let mut timer = tokio::time::interval(interval);
            loop {
                timer.tick().await;
                if let Err(e) = Self::fetch_and_update().await {
                    log::warn!("Games update error: {e}");
                }
            }
        });
    }

    /// Find a game by executable name
    pub fn by_exe(&self, exe: &str) -> Option<Game> {
        self.all
            .get(*self.by_exe.get(&normalize_exe(exe))?)
            .cloned()
    }

    /// Finds game by Steam AppID
    pub fn by_steam_appid(&self, appid: u32) -> Option<Game> {
        self.all.get(*self.by_steam_appid.get(&appid)?).cloned()
    }

    /// Finds a game by slug
    pub fn by_slug(&self, slug: &str) -> Option<Game> {
        self.all.get(*self.by_slug.get(slug)?).cloned()
    }

    /// Returns all games alphabetically
    pub fn all(&self) -> &[Game] {
        &self.all
    }

    /// Substring search
    pub fn search(&self, query: &str, limit: usize) -> Vec<Game> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return self.all.iter().take(limit).cloned().collect();
        }

        let q_slug = Game::slugify(&q);

        self.all
            .iter()
            .filter(|g| {
                (!q_slug.is_empty() && g.slug.contains(&q_slug))
                    || g.slug.contains(&q)
                    || g.name.to_lowercase().contains(&q)
            })
            .take(limit)
            .cloned()
            .collect()
    }
}

fn normalize_exe(raw: &str) -> String {
    let mut s = raw.trim().to_ascii_lowercase();
    if let Some(stripped_len) = s
        .strip_suffix(".exe")
        .map(|x| x.len())
        .or_else(|| s.strip_suffix("-bin").map(|x| x.len()))
    {
        s.truncate(stripped_len);
    }
    s
}
