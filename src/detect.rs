//! Runtime detector: tokenize -> aggregate per-token posteriors -> mixture.

use crate::model::LangModel;
use crate::schema::{
    Detection,
    LangScore,
};
use crate::tokenizer::Encoder;
use anyhow::Result;
use rayon::prelude::*;
use std::cell::RefCell;
use std::path::Path;

/// Default second-language share needed to flag input as multilingual.
pub const DEFAULT_MULTILINGUAL_THRESHOLD: f32 = 0.15;

thread_local! {
    /// Per-thread reusable accumulator, so `detect` allocates no scratch on the
    /// hot path (matters under `detect_batch`'s rayon fan-out).
    static ACC: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
}

/// A loaded detector: a tokenizer plus its trained posterior table.
///
/// [`Detector`] is `Sync`: detection takes `&self` and holds no mutable state
/// (the aggregation scratch is thread-local). Callers can pick their own
/// concurrency model:
/// - single-threaded — call [`detect`](Detector::detect) directly;
/// - caller-managed threads — wrap in `Arc<Detector>` and call `detect`
///   concurrently;
/// - built-in — call [`detect_batch`](Detector::detect_batch) for a rayon fan-out.
pub struct Detector {
    encoder: Encoder,
    model: LangModel,
    multilingual_threshold: f32,
    max_input_bytes: Option<usize>,
}

impl Detector {
    /// Build from an already-loaded encoder and model.
    pub fn new(encoder: Encoder, model: LangModel) -> Self {
        Self {
            encoder,
            model,
            multilingual_threshold: DEFAULT_MULTILINGUAL_THRESHOLD,
            max_input_bytes: None,
        }
    }

    /// Load a tokenizer and model from disk.
    pub fn load(tokenizer_path: impl AsRef<Path>, model_path: impl AsRef<Path>) -> Result<Self> {
        let encoder = Encoder::from_file(tokenizer_path)?;
        let model = LangModel::load(model_path)?;
        Ok(Self::new(encoder, model))
    }

    /// Override the multilingual flag threshold (second-language share).
    pub fn with_multilingual_threshold(mut self, threshold: f32) -> Self {
        self.multilingual_threshold = threshold;
        self
    }

    /// Only tokenize the first `bytes` of each input (rounded down to a char
    /// boundary). Tokenization cost scales with length, so for long text a
    /// prefix bounds latency with negligible accuracy loss on the dominant
    /// language. Off by default (whole input is used).
    ///
    /// Note: this makes the mixture reflect the prefix, so a minority language
    /// appearing only past the cutoff will be missed — leave it off if you need
    /// faithful full-document mixtures.
    pub fn with_max_input_bytes(mut self, bytes: usize) -> Self {
        self.max_input_bytes = Some(bytes);
        self
    }

    /// Detect the language mixture of `text`.
    pub fn detect(&self, text: &str) -> Result<Detection> {
        let text = match self.max_input_bytes {
            Some(n) if text.len() > n => &text[..text.floor_char_boundary(n)],
            _ => text,
        };
        let ids = self.encoder.encode(text)?;
        Ok(self.detect_ids(&ids))
    }

    /// Detect a batch of inputs in parallel across rayon workers — a
    /// convenience for callers that want built-in parallelism. Tokenization
    /// dominates cost and is embarrassingly parallel, so throughput scales with
    /// cores. Order of results matches `texts`. Callers who manage their own
    /// threads can instead share the detector and call [`detect`](Self::detect).
    pub fn detect_batch(&self, texts: &[&str]) -> Result<Vec<Detection>> {
        texts.par_iter().map(|t| self.detect(t)).collect()
    }

    /// Borrow the tokenizer — e.g. to pre-encode inputs once and reuse the ids.
    pub fn encoder(&self) -> &Encoder {
        &self.encoder
    }

    /// Score pre-tokenized ids. Exposed for callers that tokenize once and
    /// reuse the ids, and for testing.
    pub fn detect_ids(&self, ids: &[u32]) -> Detection {
        score(&self.model, self.multilingual_threshold, ids)
    }
}

/// Aggregate per-token posteriors into a language mixture. Kept free-standing
/// so it can be tested without a real tokenizer. Uses a thread-local scratch
/// accumulator to stay allocation-free on the hot path (bar the output vec).
fn score(model: &LangModel, multilingual_threshold: f32, ids: &[u32]) -> Detection {
    ACC.with(|cell| {
        let mut acc = cell.borrow_mut();
        acc.clear();
        acc.resize(model.langs.len(), 0.0);

        let mut weight_sum = 0.0f32;
        let mut scored = 0usize;

        for &id in ids {
            let t = id as usize;
            // Guard: model may have been trained against a smaller vocab, or be
            // hand-built (skipping `LangModel::validate`); never index blindly.
            if t >= model.token_weight.len() || t >= model.token_post.len() {
                continue;
            }
            let w = model.token_weight[t];
            let post = &model.token_post[t];
            // False for a NaN too, and for the huge value a damaged file can
            // hold, which would outweigh all other tokens.
            let usable = w > 0.0 && w <= 1.0;
            if !usable || post.is_empty() {
                continue;
            }
            weight_sum += w;
            scored += 1;
            for &(lang, p) in post {
                if !(0.0..=1.0).contains(&p) {
                    continue;
                }
                if let Some(slot) = acc.get_mut(lang as usize) {
                    *slot += w * p;
                }
            }
        }

        let mut languages: Vec<LangScore> = acc
            .iter()
            .enumerate()
            .filter(|(_, &v)| v > 0.0)
            .map(|(i, &v)| LangScore {
                lang: model.langs[i].clone(),
                score: v / weight_sum,
            })
            .collect();
        languages.sort_by(|a, b| b.score.total_cmp(&a.score));
        // Empty when nothing scored, or when a damaged model gave the scored
        // tokens no usable probability.
        if languages.is_empty() {
            return Detection::undetermined();
        }

        let top = languages[0].score;
        let second = languages.get(1).map_or(0.0, |s| s.score);

        Detection {
            language: languages[0].lang.clone(),
            confidence: top,
            margin: top - second,
            is_multilingual: second >= multilingual_threshold,
            languages,
            scored_tokens: scored,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        LangModel,
        MODEL_VERSION,
    };

    /// Toy model over vocab {1 => fr, 2 => en}; token 0 is noise.
    fn toy_model() -> LangModel {
        LangModel {
            version: MODEL_VERSION,
            langs: vec!["en".into(), "fr".into()],
            top_k: 1,
            vocab_size: 3,
            token_post: vec![
                vec![],         // 0: no signal
                vec![(1, 1.0)], // 1: pure fr
                vec![(0, 1.0)], // 2: pure en
            ],
            token_weight: vec![0.0, 1.0, 1.0],
        }
    }

    #[test]
    fn mixture_is_weighted_share() {
        // 8 fr tokens + 2 en tokens => 80/20.
        let ids = [1, 1, 1, 1, 1, 1, 1, 1, 2, 2];
        let d = score(&toy_model(), DEFAULT_MULTILINGUAL_THRESHOLD, &ids);
        assert_eq!(d.language, "fr");
        assert!((d.confidence - 0.8).abs() < 1e-6, "conf {}", d.confidence);
        assert_eq!(d.scored_tokens, 10);
        assert!(d.is_multilingual);
        let en = d.languages.iter().find(|l| l.lang == "en").unwrap();
        assert!((en.score - 0.2).abs() < 1e-6, "en {}", en.score);
    }

    #[test]
    fn noise_only_is_undetermined() {
        let d = score(&toy_model(), DEFAULT_MULTILINGUAL_THRESHOLD, &[0, 0, 0]);
        assert_eq!(d.language, crate::schema::UNDETERMINED);
        assert_eq!(d.scored_tokens, 0);
        assert!(!d.is_multilingual);
    }

    #[test]
    fn monolingual_not_flagged() {
        let d = score(&toy_model(), DEFAULT_MULTILINGUAL_THRESHOLD, &[1, 1, 1, 1]);
        assert_eq!(d.language, "fr");
        assert!((d.confidence - 1.0).abs() < 1e-6);
        assert!(!d.is_multilingual);
    }

    #[test]
    fn score_tolerates_corrupt_model_without_panicking() {
        let mut m = toy_model();
        m.token_post[1] = vec![(99, 1.0)]; // LangId past langs.len(): must be skipped
        let d = score(&m, DEFAULT_MULTILINGUAL_THRESHOLD, &[1, 2, 2]);
        assert_eq!(d.language, "en"); // bad-lang token skipped, en still wins
                                      // Token id beyond the table length must also not panic.
        let d = score(&m, DEFAULT_MULTILINGUAL_THRESHOLD, &[9999]);
        assert_eq!(d.language, crate::schema::UNDETERMINED);
        // Nothing but the bad LangId leaves no language at all.
        let d = score(&m, DEFAULT_MULTILINGUAL_THRESHOLD, &[1]);
        assert_eq!(d, Detection::undetermined());
    }

    #[test]
    fn a_token_with_no_usable_probability_is_undetermined() {
        for p in [0.0, -1.0, 1.7e38, f32::NAN, f32::INFINITY] {
            let mut m = toy_model();
            m.token_post[1] = vec![(1, p)];
            let d = score(&m, DEFAULT_MULTILINGUAL_THRESHOLD, &[1]);
            assert_eq!(d, Detection::undetermined(), "probability {p}");
        }
    }

    #[test]
    fn an_out_of_range_number_leaves_the_other_tokens_scored() {
        for bad in [1.7e38, f32::NAN, f32::INFINITY] {
            let mut m = toy_model();
            m.token_weight[1] = bad;
            let d = score(&m, DEFAULT_MULTILINGUAL_THRESHOLD, &[1]);
            assert_eq!(d, Detection::undetermined(), "weight {bad}");
            let d = score(&m, DEFAULT_MULTILINGUAL_THRESHOLD, &[1, 2]);
            assert_eq!(
                (d.language.as_str(), d.confidence, d.scored_tokens),
                ("en", 1.0, 1),
                "weight {bad}"
            );

            let mut m = toy_model();
            m.token_post[1] = vec![(0, bad)];
            let d = score(&m, DEFAULT_MULTILINGUAL_THRESHOLD, &[1, 2]);
            assert_eq!(d.language, "en", "probability {bad}");
            assert!(d.confidence <= 1.0, "probability {bad}: {}", d.confidence);
        }
    }
}
