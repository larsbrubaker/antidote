//! Wasm platform services: the `SettingsStore` impl
//! (`localStorage["antidote_settings"]`) and the `ScoreReporter` impl (a
//! `gfg:score` DOM event on `window`).

use antidote_core::platform::{ScoreReporter, Settings, SettingsStore};
use std::sync::Arc;
use wasm_bindgen::JsValue;

const KEY: &str = "antidote_settings";

pub struct LocalStorageSettingsStore;

impl LocalStorageSettingsStore {
    pub fn new() -> Self {
        Self
    }

    /// Construct an `Arc<dyn SettingsStore>` — backed by `localStorage`
    /// when available, and by an in-memory store otherwise (e.g. when
    /// `localStorage` is disabled or unavailable).
    pub fn into_shared() -> Arc<dyn SettingsStore> {
        Arc::new(Self::new())
    }

    fn ls() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }
}

impl Default for LocalStorageSettingsStore {
    fn default() -> Self {
        Self::new()
    }
}

impl SettingsStore for LocalStorageSettingsStore {
    fn load(&self) -> Settings {
        let Some(ls) = Self::ls() else {
            return Settings::default();
        };
        let Ok(Some(s)) = ls.get_item(KEY) else {
            return Settings::default();
        };
        serde_json::from_str::<Settings>(&s).unwrap_or_default()
    }
    fn save(&self, settings: &Settings) {
        if let Some(ls) = Self::ls() {
            if let Ok(s) = serde_json::to_string(settings) {
                let _ = ls.set_item(KEY, &s);
            }
        }
    }
}

/// DOM event a hosting page may listen for on `window` to hear a finished
/// game's score.
const SCORE_EVENT: &str = "gfg:score";
/// The board the score belongs to; this game has one.
const SCORE_BOARD: &str = "score";

/// Announces a finished game to whatever page hosts the canvas:
///
/// ```js
/// window.dispatchEvent(new CustomEvent('gfg:score', { detail: { board: 'score', score: 1200 } }))
/// ```
///
/// That event is the whole contract. There is no URL, request or account
/// here; on a page with no listener (GitHub Pages, a local build) the event
/// goes nowhere and the game behaves exactly as it does without it.
pub struct WindowScoreReporter;

impl WindowScoreReporter {
    pub fn into_shared() -> Arc<dyn ScoreReporter> {
        Arc::new(Self)
    }
}

impl ScoreReporter for WindowScoreReporter {
    fn game_ended(&self, score: u64) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let detail = js_sys::Object::new();
        // A JS number holds every whole number up to 2^53 exactly; scores
        // (100 per virus) stay far below that.
        let fields = [
            ("board", JsValue::from_str(SCORE_BOARD)),
            ("score", JsValue::from_f64(score as f64)),
        ];
        for (key, value) in fields {
            if js_sys::Reflect::set(&detail, &JsValue::from_str(key), &value).is_err() {
                return;
            }
        }
        let init = web_sys::CustomEventInit::new();
        init.set_detail(&detail);
        if let Ok(event) = web_sys::CustomEvent::new_with_event_init_dict(SCORE_EVENT, &init) {
            // A listener that throws must not take the game down with it.
            let _ = window.dispatch_event(&event);
        }
    }
}
