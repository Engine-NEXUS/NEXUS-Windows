//! Wake-word front-end parameters shared by the runtime and the trainer.
//!
//! The classifier is trained on audio shaped by the trainer's high-pass /
//! gate / AGC (`scripts/train_local_wakeword.py`) but used to be served audio
//! shaped by a *different* chain (different AGC target and cap, a minimum 2.5×
//! gain on everything, loud speech multiplied and clipped). The numbers now
//! live in `resources/oww/dsp_spec.json`, read by both sides. `legacy` is the
//! previous runtime behaviour; `aligned` is the trainer's chain; `quiet` is the
//! trainer's chain with a finer gate, so a quiet voice reaches the classifier.
//! [`profile_in_use`] says which one runs. Compare with `wake_eval --dsp`.

use serde::Deserialize;

const SPEC_JSON: &str = include_str!("../resources/oww/dsp_spec.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspProfile {
    Legacy,
    Aligned,
    Quiet,
}

impl DspProfile {
    /// "aligned" and "quiet" (any case); anything else → Legacy.
    pub fn from_label(label: &str) -> Self {
        match label.trim().to_ascii_lowercase().as_str() {
            "aligned" => DspProfile::Aligned,
            "quiet" => DspProfile::Quiet,
            _ => DspProfile::Legacy,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DspProfile::Legacy => "legacy",
            DspProfile::Aligned => "aligned",
            DspProfile::Quiet => "quiet",
        }
    }
}

/// Which chain the live engine runs for a stored `wakeDspProfile`.
///
/// `quiet` hears a call that `legacy` cuts away (45 computer-voice calls at peak 0.03: 43 against 10), but also passes more
/// other words on (13 to 15 of 130 against 0 to 6). Those must be read by the second check, so without one
/// (`second_check` false: "off", or "tiered", which wakes sure calls unread) the old chain stays.
///
/// "legacy" in a settings file is only the old default, written there by saving; no screen ever offered the choice. It
/// means "you decide", like "auto" and an empty value. "original" keeps the old chain on purpose. Pure.
pub fn profile_in_use(stored: &str, second_check: bool) -> DspProfile {
    match stored.trim().to_ascii_lowercase().as_str() {
        "original" => DspProfile::Legacy,
        "aligned" => DspProfile::Aligned,
        "quiet" => DspProfile::Quiet,
        _ if second_check => DspProfile::Quiet,
        _ => DspProfile::Legacy,
    }
}

/// Resolved front-end parameters for one stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DspParams {
    pub highpass_hz: f32,
    /// Chunks below this RMS (after the high-pass) never reach the classifier.
    pub silence_rms: f32,
    pub target_rms: f32,
    pub max_gain: f32,
    /// Minimum gain applied to every chunk that reaches the classifier.
    pub floor_gain: f32,
}

/// A complete parameter set (`aligned`, `quiet`).
#[derive(Deserialize)]
struct Chain {
    highpass_hz: f32,
    silence_rms: f32,
    target_rms: f32,
    max_gain: f32,
    floor_gain: f32,
}
#[derive(Deserialize)]
struct Legacy {
    target_rms: f32,
    max_gain: f32,
}
#[derive(Deserialize)]
struct Spec {
    aligned: Chain,
    quiet: Chain,
    legacy: Legacy,
}

fn spec() -> Spec {
    // The file is compiled in and covered by tests; a malformed edit fails the build's tests.
    serde_json::from_str(SPEC_JSON).expect("resources/oww/dsp_spec.json is valid")
}

impl DspParams {
    /// Parameters for `profile`. `legacy` borrows the per-device calibration
    /// (high-pass cutoff, silence gate, pre-gain as the minimum gain) exactly as
    /// the runtime always did.
    pub fn resolve(profile: DspProfile, acoustic: &crate::acoustic_profile::AcousticProfile) -> Self {
        let s = spec();
        let whole = |c: Chain| DspParams {
            highpass_hz: c.highpass_hz,
            silence_rms: c.silence_rms,
            target_rms: c.target_rms,
            max_gain: c.max_gain,
            floor_gain: c.floor_gain,
        };
        match profile {
            DspProfile::Aligned => whole(s.aligned),
            DspProfile::Quiet => whole(s.quiet),
            DspProfile::Legacy => DspParams {
                highpass_hz: acoustic.highpass_cutoff_hz,
                silence_rms: acoustic.silence_rms_threshold,
                target_rms: s.legacy.target_rms,
                max_gain: s.legacy.max_gain,
                floor_gain: acoustic.pre_gain.max(1.0),
            },
        }
    }
}

/// Gain applied to a chunk of RMS `rms`: quiet speech is lifted toward
/// `target_rms` (capped at `max_gain`), nothing gets less than `floor_gain`.
/// Pure; the Python trainer implements the same formula.
pub fn agc_gain(rms: f32, p: &DspParams) -> f32 {
    if rms < p.target_rms {
        (p.target_rms / rms.max(1e-9)).min(p.max_gain).max(p.floor_gain)
    } else {
        p.floor_gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acoustic_profile::AcousticProfile;

    fn profile_with(pre_gain: f32) -> AcousticProfile {
        AcousticProfile { pre_gain, ..AcousticProfile::default() }
    }

    #[test]
    fn test_spec_parses_and_labels() {
        let _ = spec();
        assert_eq!(DspProfile::from_label("Aligned "), DspProfile::Aligned);
        assert_eq!(DspProfile::from_label("legacy"), DspProfile::Legacy);
        assert_eq!(DspProfile::from_label("nonsense"), DspProfile::Legacy);
        for l in ["legacy", "aligned", "quiet"] {
            assert_eq!(DspProfile::from_label(l).label(), l);
        }
    }

    /// The finer filter lets more other words through, so it only runs while the second check reads every call.
    #[test]
    fn the_quiet_chain_runs_only_with_a_second_check() {
        for stored in ["legacy", "", "auto", "Legacy "] {
            assert_eq!(profile_in_use(stored, true), DspProfile::Quiet, "{stored:?}: the old default is not a choice");
            assert_eq!(profile_in_use(stored, false), DspProfile::Legacy, "{stored:?}: nobody reads the words");
        }
        for check in [true, false] {
            assert_eq!(profile_in_use("original", check), DspProfile::Legacy, "asked for by name");
            assert_eq!(profile_in_use("aligned", check), DspProfile::Aligned);
        }
    }

    /// A voice at a tenth of the usual level (0.0015) reaches the classifier at its trained level or close to it.
    #[test]
    fn the_quiet_chain_lets_a_quiet_voice_in_and_keeps_the_trainer_level() {
        let ac = AcousticProfile::default();
        let (q, a) = (DspParams::resolve(DspProfile::Quiet, &ac), DspParams::resolve(DspProfile::Aligned, &ac));
        assert!(q.silence_rms < 0.0015 && a.silence_rms > 0.0015);
        assert!((0.0015 * agc_gain(0.0015, &q) - q.target_rms).abs() < 1e-6);
        assert_eq!((q.target_rms, q.highpass_hz, q.floor_gain), (a.target_rms, a.highpass_hz, a.floor_gain));
    }

    /// The same golden table is checked by scripts/test_wake_dsp.py against the
    /// Python implementation the trainer uses.
    #[test]
    fn test_agc_matches_golden_tables() {
        let _s = spec();
        let a = DspParams::resolve(DspProfile::Aligned, &AcousticProfile::default());
        // Golden tables are deserialized locally in the test (not in the production Spec).
        let spec_json: serde_json::Value = serde_json::from_str(SPEC_JSON).unwrap();
        for pair in spec_json["golden_agc_aligned"].as_array().unwrap() {
            let rms = pair[0].as_f64().unwrap() as f32;
            let want = pair[1].as_f64().unwrap() as f32;
            assert!((agc_gain(rms, &a) - want).abs() < 1e-3, "aligned rms {rms}");
        }
        let q = DspParams::resolve(DspProfile::Quiet, &AcousticProfile::default());
        for pair in spec_json["golden_agc_quiet"].as_array().unwrap() {
            let (rms, want) = (pair[0].as_f64().unwrap() as f32, pair[1].as_f64().unwrap() as f32);
            assert!((agc_gain(rms, &q) - want).abs() < 1e-3, "quiet rms {rms}");
        }
        let l = DspParams::resolve(DspProfile::Legacy, &profile_with(2.5));
        for pair in spec_json["golden_agc_legacy_pre_gain_2_5"].as_array().unwrap() {
            let rms = pair[0].as_f64().unwrap() as f32;
            let want = pair[1].as_f64().unwrap() as f32;
            assert!((agc_gain(rms, &l) - want).abs() < 1e-3, "legacy rms {rms}");
        }
    }

    /// `legacy` must reproduce the formula that was inline in detect_chunk.
    #[test]
    fn test_legacy_is_the_old_inline_formula() {
        for pre_gain in [1.0f32, 1.5, 2.5] {
            let p = DspParams::resolve(DspProfile::Legacy, &profile_with(pre_gain));
            for rms in [0.0006f32, 0.003, 0.01, 0.03, 0.0349, 0.035, 0.1, 0.4] {
                let pg = pre_gain.max(1.0);
                let old = if rms < 0.035 {
                    ((0.035 / rms).min(30.0)).max(pg)
                } else if pg > 1.0 {
                    pg
                } else {
                    1.0
                };
                assert!((agc_gain(rms, &p) - old).abs() < 1e-5, "pre_gain {pre_gain}, rms {rms}");
            }
        }
    }

    /// Aligned never amplifies speech that is already at target, unlike legacy.
    #[test]
    fn test_aligned_leaves_loud_speech_alone() {
        let a = DspParams::resolve(DspProfile::Aligned, &profile_with(2.5));
        assert_eq!(agc_gain(0.2, &a), 1.0);
        assert_eq!(a.highpass_hz, 80.0);
        let l = DspParams::resolve(DspProfile::Legacy, &profile_with(2.5));
        assert_eq!(agc_gain(0.2, &l), 2.5);
    }
}
