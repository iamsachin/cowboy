use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelPricing {
    input_per_m_tok: f64,
    output_per_m_tok: f64,
    cache_read_per_m_tok: f64,
    /// 5-minute cache writes. 1-hour writes cost 2x input on every model.
    cache_creation_per_m_tok: f64,
}

pub struct CostResult {
    pub cost: f64,
    pub savings: f64,
}

/// Shared with the frontend. Source: https://platform.claude.com/docs/en/about-claude/pricing
// shortcut: standard rates only, add fast mode, web search and Haiku 5.5's >100k-token tier when logs show real use.
static MODEL_PRICING: LazyLock<HashMap<String, ModelPricing>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../packages/frontend/src/types/model-pricing.json"
    ))
    .expect("model-pricing.json is valid")
});

/// True if `model` is `key`, optionally with a prefix or a date/variant suffix.
/// A following version number means a different model: `claude-opus-5` must not price `claude-opus-5-5`.
fn matches_key(model: &str, key: &str) -> bool {
    let Some(pos) = model.find(key) else { return false };
    let rest = &model[pos + key.len()..];
    let version = rest.strip_prefix(['-', '.']).unwrap_or(rest);
    let digits = version.bytes().take_while(u8::is_ascii_digit).count();
    digits == 0 || (digits == 8 && rest.starts_with('-'))
}

/// Calculate cost for a token usage record. `cache_creation_tokens` includes `cache_creation_1h_tokens`.
/// Returns None if the model is not in the pricing table.
pub fn calculate_cost(
    model: &str,
    input_tokens: i64,
    output_tokens: i64,
    cache_read_tokens: i64,
    cache_creation_tokens: i64,
    cache_creation_1h_tokens: i64,
) -> Option<CostResult> {
    let pricing = MODEL_PRICING
        .iter()
        .find(|(key, _)| matches_key(model, key))
        .map(|(_, v)| v)?;
    let cache_creation_1h_tokens = cache_creation_1h_tokens.min(cache_creation_tokens);

    let cost = ((input_tokens as f64 * pricing.input_per_m_tok)
        + (output_tokens as f64 * pricing.output_per_m_tok)
        + (cache_read_tokens as f64 * pricing.cache_read_per_m_tok)
        + ((cache_creation_tokens - cache_creation_1h_tokens) as f64
            * pricing.cache_creation_per_m_tok)
        + (cache_creation_1h_tokens as f64 * pricing.input_per_m_tok * 2.0))
        / 1_000_000.0;

    // Savings = what cache reads would have cost at full input price minus actual cache read cost
    let savings = (cache_read_tokens as f64
        * (pricing.input_per_m_tok - pricing.cache_read_per_m_tok))
        / 1_000_000.0;

    Some(CostResult { cost, savings })
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i64 = 1_000_000;

    fn input_price(model: &str) -> Option<f64> {
        calculate_cost(model, M, 0, 0, 0, 0).map(|c| c.cost)
    }

    #[test]
    fn matches_the_right_model_version() {
        assert_eq!(input_price("claude-opus-5-6"), Some(4.0));
        assert_eq!(input_price("claude-opus-5-5"), Some(4.0));
        assert_eq!(input_price("claude-opus-5"), Some(5.0));
        assert_eq!(input_price("claude-opus-4-20250514"), Some(15.0));
        assert_eq!(input_price("claude-opus-4-6"), Some(5.0));
        assert_eq!(input_price("claude-opus-5-5[1m]"), Some(4.0));
        assert_eq!(input_price("us.anthropic.claude-haiku-4-5-20251001-v1:0"), Some(1.0));
    }

    #[test]
    fn unknown_versions_are_unpriced_not_guessed() {
        assert_eq!(input_price("claude-opus-5-99"), None);
        assert_eq!(input_price("claude-opus-4-9"), None);
        assert_eq!(input_price("claude-opus-5-5-1"), None);
        assert_eq!(input_price("<synthetic>"), None);
    }

    #[test]
    fn one_hour_cache_writes_cost_twice_input() {
        // Opus 5.5: 1M 5-minute writes at $5 + 1M 1-hour writes at $8
        let c = calculate_cost("claude-opus-5-5", 0, 0, 0, 2 * M, M).unwrap();
        assert!((c.cost - 13.0).abs() < 1e-9);
    }
}
