//! Offline training: turn a labeled corpus into a [`LangModel`].
//!
//! Corpus layout is one subdirectory per language, named by its code, holding
//! one or more UTF-8 text files (any extension). Every file is read line by
//! line, so sentence-per-line corpora (Leipzig, Tatoeba) and free text both
//! work.
//!
//! ```text
//! corpus/
//!   en/  news.txt  wiki.txt
//!   fr/  news.txt
//!   ja/  wiki.txt
//! ```
//!
//! Algorithm (Naive-Bayes bag-of-subwords):
//!   1. Count token frequencies per language, capped for balance.
//!   2. `P(token | lang)` via add-k smoothing.
//!   3. `P(lang | token) ∝ P(token | lang)` (uniform language prior).
//!   4. Keep the top-K languages per token; store a discriminative weight
//!      (`1 - normalized entropy`) so shared function-subwords count for less.

use crate::model::{
    LangId,
    LangModel,
    Posterior,
    MODEL_VERSION,
};
use crate::tokenizer::Encoder;
use anyhow::{
    bail,
    ensure,
    Context,
    Result,
};
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs;
use std::io::{
    BufRead,
    BufReader,
};
use std::path::{
    Path,
    PathBuf,
};

/// Knobs for [`train`].
#[derive(Debug, Clone)]
pub struct TrainConfig {
    /// Languages kept per token in the final table.
    pub top_k: usize,
    /// Per-language cap on counted tokens, to balance corpus sizes.
    pub max_tokens_per_lang: u64,
    /// Add-k Laplace smoothing applied to `P(token | lang)`.
    pub add_k: f64,
    /// Drop tokens seen fewer than this many times across all languages.
    pub min_token_count: u64,
}

impl Default for TrainConfig {
    fn default() -> Self {
        Self {
            top_k: 4,
            max_tokens_per_lang: 5_000_000,
            add_k: 0.5,
            min_token_count: 2,
        }
    }
}

/// Per-language accumulation during counting.
struct LangCounts {
    code: String,
    counts: HashMap<u32, u64>,
    total: u64,
}

/// Train a [`LangModel`] from `corpus_root` using `encoder`.
///
/// `on_language` is invoked once per language as its count finishes, with the
/// code and its token total, so the caller controls progress reporting (the
/// library itself does no I/O to stdout/stderr). It is called from rayon
/// workers, hence the `Sync` bound. Pass `|_, _| {}` for no reporting.
///
/// # Errors
///
/// Refuses an `add_k` that is negative, not finite, or so large that smoothing
/// the vocabulary with it overflows. Also fails when the corpus cannot be read
/// or tokenized, or when its language count is out of range.
pub fn train<F>(
    corpus_root: impl AsRef<Path>,
    encoder: &Encoder,
    cfg: &TrainConfig,
    on_language: F,
) -> Result<LangModel>
where
    F: Fn(&str, u64) + Sync,
{
    ensure!(
        cfg.add_k.is_finite() && cfg.add_k >= 0.0,
        "add_k must be a finite number of zero or more, got {}",
        cfg.add_k
    );
    let vocab_size = encoder.vocab_size();
    // Overflow here leaves NaN probabilities; fail before the long count.
    ensure!(
        (cfg.add_k * vocab_size as f64).is_finite(),
        "add_k {:e} is too large to train with",
        cfg.add_k
    );
    let mut langs = count_corpus(corpus_root.as_ref(), encoder, cfg, &on_language)?;

    // Drop empty languages so ids stay dense and valid.
    langs.retain(|l| l.total > 0);
    langs.sort_by(|a, b| a.code.cmp(&b.code));
    let num_langs = langs.len();
    // Need >= 2 langs (with 1, entropy weights are all 0 -> an all-`und` model),
    // and the count must fit LangId so `li as LangId` never truncates.
    if !(2..=LangId::MAX as usize).contains(&num_langs) {
        bail!("language count {num_langs} must be in 2..={}", LangId::MAX);
    }

    // Which tokens are worth modeling.
    let mut token_totals: HashMap<u32, u64> = HashMap::new();
    for l in &langs {
        for (&tok, &c) in &l.counts {
            *token_totals.entry(tok).or_default() += c;
        }
    }

    let mut token_post: Vec<Posterior> = vec![Vec::new(); vocab_size];
    let mut token_weight: Vec<f32> = vec![0.0; vocab_size];
    let denom: Vec<f64> = langs
        .iter()
        .map(|l| l.total as f64 + cfg.add_k * vocab_size as f64)
        .collect();
    let h_max = (num_langs as f64).ln();

    // Build each token's posterior independently across rayon workers, then
    // scatter the results into the dense tables.
    let built: Vec<(u32, Posterior, f32)> = token_totals
        .par_iter()
        .filter_map(|(&tok, &total_c)| {
            if total_c < cfg.min_token_count || (tok as usize) >= vocab_size {
                return None;
            }

            // P(token | lang) for every language, then normalize to P(lang | token).
            let mut posterior: Vec<(usize, f64)> = Vec::with_capacity(num_langs);
            let mut sum = 0.0f64;
            for (li, l) in langs.iter().enumerate() {
                let c = l.counts.get(&tok).copied().unwrap_or(0);
                let p = (c as f64 + cfg.add_k) / denom[li];
                posterior.push((li, p));
                sum += p;
            }
            for entry in &mut posterior {
                entry.1 /= sum;
            }

            // Discriminative weight from entropy of the full posterior.
            let entropy: f64 = posterior
                .iter()
                .map(|&(_, p)| if p > 0.0 { -p * p.ln() } else { 0.0 })
                .sum();
            let weight = if h_max > 0.0 {
                (1.0 - entropy / h_max) as f32
            } else {
                0.0
            };

            // Keep top-K languages and renormalize their share.
            posterior.sort_by(|a, b| b.1.total_cmp(&a.1));
            posterior.truncate(cfg.top_k);
            let top_sum: f64 = posterior.iter().map(|&(_, p)| p).sum();
            let entry: Posterior = posterior
                .iter()
                .map(|&(li, p)| (li as LangId, (p / top_sum) as f32))
                .collect();

            Some((tok, entry, weight))
        })
        .collect();

    for (tok, entry, weight) in built {
        token_post[tok as usize] = entry;
        token_weight[tok as usize] = weight;
    }

    let model = LangModel {
        version: MODEL_VERSION,
        langs: langs.into_iter().map(|l| l.code).collect(),
        top_k: cfg.top_k,
        vocab_size,
        token_post,
        token_weight,
    };
    // Never hand out a model that `LangModel::load` would refuse.
    model.validate().context("trained model is invalid")?;
    Ok(model)
}

/// Walk the corpus and count token frequencies per language, one language per
/// rayon worker. Tokenization dominates training cost, so this scales roughly
/// linearly with cores while the number of languages exceeds the core count.
fn count_corpus<F: Fn(&str, u64) + Sync>(
    root: &Path,
    encoder: &Encoder,
    cfg: &TrainConfig,
    on_language: &F,
) -> Result<Vec<LangCounts>> {
    let mut dirs: Vec<(String, PathBuf)> = Vec::new();
    for entry in
        fs::read_dir(root).with_context(|| format!("read corpus dir {}", root.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            let code = entry.file_name().to_string_lossy().into_owned();
            dirs.push((code, path));
        }
    }

    dirs.par_iter()
        .map(|(code, path)| {
            let mut lang = LangCounts {
                code: code.clone(),
                counts: HashMap::new(),
                total: 0,
            };
            count_lang_dir(path, encoder, cfg, &mut lang)?;
            on_language(&lang.code, lang.total);
            Ok(lang)
        })
        .collect()
}

fn count_lang_dir(
    dir: &Path,
    encoder: &Encoder,
    cfg: &TrainConfig,
    lang: &mut LangCounts,
) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        if lang.total >= cfg.max_tokens_per_lang {
            break;
        }
        let path = entry?.path();
        if path.is_dir() {
            count_lang_dir(&path, encoder, cfg, lang)?;
            continue;
        }
        let file = fs::File::open(&path).with_context(|| format!("open {}", path.display()))?;
        for line in BufReader::new(file).lines() {
            let line = line?;
            let text = line.trim();
            if text.is_empty() {
                continue;
            }
            for id in encoder.encode(text)? {
                *lang.counts.entry(id).or_default() += 1;
                lang.total += 1;
            }
            if lang.total >= cfg.max_tokens_per_lang {
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{
        AtomicBool,
        Ordering,
    };
    use tokenizers::models::bpe::BPE;

    /// Train on two tiny languages, with a tokenizer that knows `a` and `b`.
    /// `name` keeps the scratch directories of concurrent tests apart.
    fn train_toy(
        name: &str,
        add_k: f64,
        on_language: impl Fn(&str, u64) + Sync,
    ) -> Result<LangModel> {
        let dir = std::env::temp_dir().join(format!("langr-{name}-{}", std::process::id()));
        for (code, text) in [("en", "aaaa"), ("fr", "bbbb")] {
            fs::create_dir_all(dir.join("corpus").join(code)).unwrap();
            fs::write(dir.join("corpus").join(code).join("sample.txt"), text).unwrap();
        }
        let vocab = [("a".to_string(), 0), ("b".to_string(), 1)];
        let bpe = BPE::builder()
            .vocab_and_merges(vocab, Vec::new())
            .build()
            .unwrap();
        let tokenizer = dir.join("tokenizer.json");
        tokenizers::Tokenizer::new(bpe)
            .save(&tokenizer, false)
            .unwrap();
        let encoder = Encoder::from_file(&tokenizer).unwrap();

        let cfg = TrainConfig {
            add_k,
            ..TrainConfig::default()
        };
        let model = train(dir.join("corpus"), &encoder, &cfg, on_language);
        fs::remove_dir_all(&dir).unwrap();
        model
    }

    #[test]
    fn train_accepts_an_add_k_of_zero_or_more() {
        for add_k in [0.0, 0.5] {
            let model = train_toy("accepts", add_k, |_, _| {}).unwrap();
            assert_eq!(model.modeled_tokens(), 2, "{add_k}");
        }
    }

    #[test]
    fn train_refuses_an_add_k_that_is_negative_or_not_finite() {
        // A large negative one makes every probability look valid again.
        for add_k in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.5, -1e9] {
            let err = train_toy("negative", add_k, |_, _| {}).unwrap_err();
            assert!(err.to_string().contains("add_k"), "{add_k}: {err}");
        }
    }

    #[test]
    fn train_refuses_a_huge_add_k_before_counting_the_corpus() {
        let counted = AtomicBool::new(false);
        let err = train_toy("huge", f64::MAX, |_, _| {
            counted.store(true, Ordering::Relaxed)
        })
        .unwrap_err();
        assert!(err.to_string().contains("add_k"), "{err}");
        assert!(!counted.load(Ordering::Relaxed));
    }
}
