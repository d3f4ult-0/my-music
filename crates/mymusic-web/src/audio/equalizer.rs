use gloo_storage::{LocalStorage, Storage};
use mymusic_core::EqualizerSettings;
use std::cell::RefCell;
use wasm_bindgen::JsCast;
use web_sys::{AudioContext, AudioContextState, BiquadFilterNode, BiquadFilterType, HtmlAudioElement};

const EQ_STORAGE_KEY: &str = "mymusic_equalizer_v1";

struct EqEngine {
    ctx: Option<AudioContext>,
    bass_node: Option<BiquadFilterNode>,
    filter_nodes: Vec<BiquadFilterNode>,
    connected_el: Option<HtmlAudioElement>,
    settings: EqualizerSettings,
}

impl Default for EqEngine {
    fn default() -> Self {
        let settings = LocalStorage::get::<String>(EQ_STORAGE_KEY)
            .ok()
            .and_then(|s| serde_json::from_str::<EqualizerSettings>(&s).ok())
            .unwrap_or_default();
        Self {
            ctx: None,
            bass_node: None,
            filter_nodes: Vec::new(),
            connected_el: None,
            settings,
        }
    }
}

thread_local! {
    static EQ: RefCell<EqEngine> = RefCell::new(EqEngine::default());
}

pub fn get_eq_settings() -> EqualizerSettings {
    EQ.with(|eq| eq.borrow().settings.clone())
}

fn persist_and_apply(eq: &mut EqEngine) {
    if let Ok(json) = serde_json::to_string(&eq.settings) {
        let _ = LocalStorage::set(EQ_STORAGE_KEY, &json);
    }

    let now = eq.ctx.as_ref().map(|c| c.current_time()).unwrap_or(0.0);
    if let Some(bass) = &eq.bass_node {
        let g = if eq.settings.enabled { eq.settings.bass_boost } else { 0.0 };
        let _ = bass.gain().set_target_at_time(g, now, 0.015);
    }
    for (idx, node) in eq.filter_nodes.iter().enumerate() {
        let target = if eq.settings.enabled {
            eq.settings.bands.get(idx).map(|b| b.gain).unwrap_or(0.0)
        } else {
            0.0
        };
        let _ = node.gain().set_target_at_time(target, now, 0.015);
    }
}

pub fn connect_audio_element(audio: &HtmlAudioElement) {
    EQ.with(|cell| {
        let mut eq = cell.borrow_mut();
        if let Some(existing) = &eq.connected_el {
            if existing.is_same_node(Some(audio.unchecked_ref())) {
                return;
            }
        }

        let Ok(ctx) = AudioContext::new() else {
            return;
        };
        let Ok(source) = ctx.create_media_element_source(audio) else {
            return;
        };
        let Ok(bass) = ctx.create_biquad_filter() else {
            return;
        };
        bass.set_type(BiquadFilterType::Lowshelf);
        bass.frequency().set_value(80.0);
        bass.gain().set_value(if eq.settings.enabled {
            eq.settings.bass_boost
        } else {
            0.0
        });

        let mut filters = Vec::new();
        let len = eq.settings.bands.len();
        for (idx, band) in eq.settings.bands.iter().enumerate() {
            if let Ok(filter) = ctx.create_biquad_filter() {
                if idx == 0 {
                    filter.set_type(BiquadFilterType::Lowshelf);
                } else if idx + 1 == len {
                    filter.set_type(BiquadFilterType::Highshelf);
                } else {
                    filter.set_type(BiquadFilterType::Peaking);
                    filter.q().set_value(1.0);
                }
                filter.frequency().set_value(band.frequency);
                filter.gain().set_value(if eq.settings.enabled { band.gain } else { 0.0 });
                filters.push(filter);
            }
        }

        let Ok(_) = source.connect_with_audio_node(&bass) else {
            return;
        };

        let mut last: web_sys::AudioNode = bass.clone().into();
        for f in &filters {
            if last.connect_with_audio_node(f).is_ok() {
                last = f.clone().into();
            }
        }
        let dest = ctx.destination();
        let _ = last.connect_with_audio_node(&dest);

        eq.ctx = Some(ctx);
        eq.bass_node = Some(bass);
        eq.filter_nodes = filters;
        eq.connected_el = Some(audio.clone());
    });
}

pub fn ensure_audio_context_running() {
    EQ.with(|cell| {
        if let Some(ctx) = &cell.borrow().ctx {
            if ctx.state() == AudioContextState::Suspended {
                let _ = ctx.resume();
            }
        }
    });
}

pub fn set_eq_enabled(enabled: bool) {
    EQ.with(|cell| {
        let mut eq = cell.borrow_mut();
        eq.settings.enabled = enabled;
        persist_and_apply(&mut eq);
    });
}

pub fn set_eq_band_gain(index: usize, gain: f32) {
    EQ.with(|cell| {
        let mut eq = cell.borrow_mut();
        eq.settings.set_band_gain(index, gain);
        persist_and_apply(&mut eq);
    });
}

pub fn set_eq_bass_boost(boost: f32) {
    EQ.with(|cell| {
        let mut eq = cell.borrow_mut();
        eq.settings.set_bass_boost(boost);
        persist_and_apply(&mut eq);
    });
}

pub fn apply_eq_preset(name: &str) {
    EQ.with(|cell| {
        let mut eq = cell.borrow_mut();
        eq.settings.apply_preset(name);
        persist_and_apply(&mut eq);
    });
}

pub fn reset_eq_flat() {
    EQ.with(|cell| {
        let mut eq = cell.borrow_mut();
        eq.settings.reset_flat();
        persist_and_apply(&mut eq);
    });
}
