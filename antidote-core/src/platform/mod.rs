//! Platform-injected services. Both shells (native, wasm) implement these.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// Persistent per-device player state. Native saves a JSON file under
/// `dirs::data_dir()/antidote/settings.json`; wasm uses
/// `localStorage["antidote_settings"]`. Tests use [`InMemorySettingsStore`].
pub trait SettingsStore: Send + Sync {
    fn load(&self) -> Settings;
    fn save(&self, settings: &Settings);
}

/// Everything we persist about a player on this device. Versioned so we can
/// migrate the on-disk format later without losing data — `version: 1` is the
/// initial schema; bump on any breaking change and add a `From<SettingsVN>`
/// for the previous version.
///
/// Fits inside one localStorage / JSON-file blob; the whole struct is
/// (de)serialized as one unit by the platform store.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_version")]
    pub version: u32,
    /// Highest total score ever recorded on this device.
    #[serde(default)]
    pub best_score: u64,
    /// Furthest level ever started on this device. Zero in saves written
    /// before this was kept — read it through [`Settings::reached_level`],
    /// which falls back to what the older fields can tell.
    #[serde(default)]
    pub best_level: u32,
    /// Most-recent first. Capped at [`MAX_RECENT_SCORES`].
    #[serde(default)]
    pub recent_scores: Vec<ScoreEntry>,
    /// If `Some`, the main menu shows a "Resume" button that drops the
    /// player back into this level at this score with this many lives.
    /// Cleared on `Game over` and on `New game`.
    #[serde(default)]
    pub saved_session: Option<SavedSession>,
    /// Sound toggle. The game has no audio yet — the HUD's mute button
    /// persists intent so sound ships pre-muted for players who asked.
    #[serde(default)]
    pub muted: bool,
    /// First-run hint overlay: set once the player dismisses it (or lands
    /// their first cure); never shown again on this device.
    #[serde(default)]
    pub seen_hints: bool,
}

const CURRENT_VERSION: u32 = 1;
const MAX_RECENT_SCORES: usize = 8;

fn default_version() -> u32 {
    CURRENT_VERSION
}

/// One row in the local "recent scores" list — written when a session ends
/// (either GameOver or by completing a level and returning to the menu).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScoreEntry {
    pub score: u64,
    /// Highest level the player reached during this session.
    pub level: u32,
}

/// Snapshot of a session that the player can come back to from the main menu.
/// Coarse-grained on purpose: only the level header, not mid-level world
/// state. Resuming starts the saved level fresh from its initial spawn, with
/// the persisted lives / score carried over.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedSession {
    pub level: u32,
    pub total_score: u64,
    pub lives: u8,
}

impl Settings {
    /// The furthest level the player has got to, or 0 if they have not
    /// played. Saves from before `best_level` existed only know the levels
    /// in the recent-scores list and the resume snapshot.
    pub fn reached_level(&self) -> u32 {
        let recent = self.recent_scores.iter().map(|e| e.level).max();
        let saved = self.saved_session.as_ref().map(|s| s.level);
        self.best_level
            .max(recent.unwrap_or(0))
            .max(saved.unwrap_or(0))
    }

    /// Record a fresh score in the recent-scores list and bump `best_score`
    /// if it's a new high. Drops the oldest entry once we exceed
    /// [`MAX_RECENT_SCORES`].
    pub fn record_finished_session(&mut self, score: u64, level: u32) {
        if score > self.best_score {
            self.best_score = score;
        }
        self.best_level = self.best_level.max(level);
        self.recent_scores.insert(0, ScoreEntry { score, level });
        if self.recent_scores.len() > MAX_RECENT_SCORES {
            self.recent_scores.truncate(MAX_RECENT_SCORES);
        }
    }
}

/// Test-friendly fallback that holds settings in memory only.
#[derive(Default)]
pub struct InMemorySettingsStore {
    settings: std::sync::Mutex<Settings>,
}

impl SettingsStore for InMemorySettingsStore {
    fn load(&self) -> Settings {
        self.settings.lock().expect("settings mutex").clone()
    }
    fn save(&self, settings: &Settings) {
        *self.settings.lock().expect("settings mutex") = settings.clone();
    }
}

/// Told when a game ends, with that game's final score. This is how a host
/// page that keeps a score board hears about a finished game: the wasm shell
/// turns the call into a `gfg:score` DOM event on `window`, which a hosting
/// site may listen for. Nothing here names a site, opens a connection or
/// knows an account; where nobody listens the call does nothing, which is
/// what [`NoScoreReporter`] (the default, and what native uses) is.
///
/// Called once per finished game, the moment the game is over
/// (`Phase::GameOver`), never for a game still in progress. The score is the
/// run's `total_score`, the same number the local best-score record keeps,
/// and is reported even when it is 0.
pub trait ScoreReporter: Send + Sync {
    fn game_ended(&self, score: u64);
}

/// The do-nothing [`ScoreReporter`]: native, tests, and any shell that has
/// nobody to tell.
#[derive(Default)]
pub struct NoScoreReporter;

impl ScoreReporter for NoScoreReporter {
    fn game_ended(&self, _score: u64) {}
}

/// Convenience: an `Arc<dyn ScoreReporter>` that reports to nobody.
pub fn no_score_reporter() -> Arc<dyn ScoreReporter> {
    Arc::new(NoScoreReporter)
}

/// Convenience: an `Arc<dyn SettingsStore>` backed by an in-memory store.
pub fn in_memory_settings_store() -> Arc<dyn SettingsStore> {
    Arc::new(InMemorySettingsStore::default())
}
