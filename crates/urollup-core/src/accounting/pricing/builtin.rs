//! Reviewed, versioned built-in list-price table for offline request valuation (`uro-wuby`).
//!
//! Every rate in this module is a first-party public API list price transcribed in exact
//! decimal USD per million tokens. No network requests are made at runtime, and no model
//! names are matched by fuzzy prefixes: every supported alias is listed explicitly.
//!
//! Provenance (reviewed 2026-12-06):
//! - Anthropic API pricing: <https://docs.anthropic.com/en/docs/about-claude/pricing>
//! - `OpenAI` API pricing: <https://openai.com/api/pricing/> and
//!   <https://platform.openai.com/docs/pricing>
//! - Google Gemini API pricing: <https://ai.google.dev/gemini-api/docs/pricing>

use std::sync::OnceLock;

use jiff::Timestamp;
use jiff::civil::Date;

use super::TokenRates;
use super::request::PricingDefaults;
use super::table::{PriceKey, PriceRow, PriceTable};
use crate::accounting::money::Decimal;
use crate::ledger::names::Name;
use crate::selection::Agent;

/// Identifier for this reviewed built-in list-price table revision.
pub const BUILTIN_TABLE_VERSION: &str = "urollup-2026.12";

/// ISO calendar date when the built-in table rates were last reviewed against provider docs.
pub const BUILTIN_REVIEWED_DATE: &str = "2026-12-06";

/// Days past [`BUILTIN_REVIEWED_DATE`] after which a newer request marks the table stale.
///
/// Staleness is evaluated deterministically from the latest request timestamp in the query
/// rather than the host wall clock so reports over a frozen snapshot are reproducible.
pub const STALE_AFTER_DAYS: i64 = 90;

/// Returns the parsed review date of the built-in price table.
pub fn builtin_reviewed_date() -> Date {
    BUILTIN_REVIEWED_DATE.parse().expect("valid builtin review date literal")
}

/// Returns whether a request dated `latest_request` makes the built-in table stale.
pub fn is_table_stale(latest_request: Option<Date>) -> bool {
    let Some(latest) = latest_request else {
        return false;
    };
    let reviewed = builtin_reviewed_date();
    latest.since(reviewed).is_ok_and(|span| i64::from(span.get_days()) > STALE_AFTER_DAYS)
}

/// Explicit, documented valuation defaults per coding agent when a log omits pricing
/// dimensions. Every dimension filled from these defaults is recorded as default-assumed
/// rather than proven billing evidence.
pub fn default_pricing_policy(agent: Agent) -> PricingDefaults {
    let provider = match agent {
        Agent::Claude => "anthropic",
        Agent::Codex => "openai",
        Agent::Antigravity => "google",
        Agent::Pi => "unknown",
    };
    PricingDefaults {
        provider: Name::new(provider),
        channel: Name::new("api"),
        tier: Name::new("standard"),
        speed: Name::new("standard"),
        geography: Name::new("global"),
    }
}

/// Returns the validated, process-cached built-in list-price table.
pub fn builtin_price_table() -> &'static PriceTable {
    static TABLE: OnceLock<PriceTable> = OnceLock::new();
    TABLE.get_or_init(|| {
        PriceTable::new(builtin_rows()).expect("built-in price table rows must be valid")
    })
}

fn dec(text: &str) -> Decimal {
    text.parse().expect("valid built-in decimal rate")
}

fn ts(text: &str) -> Timestamp {
    text.parse().expect("valid built-in effective timestamp")
}

#[derive(Clone, Copy)]
struct AnthropicSpec {
    models: &'static [&'static str],
    effective_from: &'static str,
    input: &'static str,
    cache_read: &'static str,
    cache_write_5m: &'static str,
    cache_write_1h: &'static str,
    output: &'static str,
    long_context: Option<(&'static str, &'static str, &'static str, &'static str, &'static str)>,
    fast_multiplier: Option<&'static str>,
}

#[derive(Clone, Copy)]
struct OpenAiSpec {
    models: &'static [&'static str],
    effective_from: &'static str,
    input: &'static str,
    cache_read: &'static str,
    output: &'static str,
    supports_tiers: bool,
}

#[derive(Clone, Copy)]
struct GeminiSpec {
    models: &'static [&'static str],
    effective_from: &'static str,
    input: &'static str,
    cache_read: &'static str,
    output: &'static str,
    long_context: Option<(&'static str, &'static str, &'static str)>,
}

fn scale_rates(rates: &TokenRates, factor: Decimal) -> TokenRates {
    let mul = |value: Option<Decimal>| {
        value.map(|rate| rate.checked_mul(factor).expect("built-in multiplier fits Decimal"))
    };
    TokenRates {
        uncached_input: mul(rates.uncached_input),
        cache_read: mul(rates.cache_read),
        cache_write_5m: mul(rates.cache_write_5m),
        cache_write_1h: mul(rates.cache_write_1h),
        cache_write_unspecified: mul(rates.cache_write_unspecified),
        output: mul(rates.output),
        provider_only: mul(rates.provider_only),
    }
}

fn push_anthropic(rows: &mut Vec<PriceRow>, spec: AnthropicSpec) {
    let from = ts(spec.effective_from);
    // Anthropic's default ephemeral cache TTL is 5 minutes; unspecified flat cache writes
    // in older logs map to the documented 5m write rate under Anthropic's published policy.
    let base_rates = TokenRates {
        uncached_input: Some(dec(spec.input)),
        cache_read: Some(dec(spec.cache_read)),
        cache_write_5m: Some(dec(spec.cache_write_5m)),
        cache_write_1h: Some(dec(spec.cache_write_1h)),
        cache_write_unspecified: Some(dec(spec.cache_write_5m)),
        output: Some(dec(spec.output)),
        provider_only: None,
    };
    let long_rates = spec.long_context.map(|(input, read, w5, w1h, out)| TokenRates {
        uncached_input: Some(dec(input)),
        cache_read: Some(dec(read)),
        cache_write_5m: Some(dec(w5)),
        cache_write_1h: Some(dec(w1h)),
        cache_write_unspecified: Some(dec(w5)),
        output: Some(dec(out)),
        provider_only: None,
    });
    let us_factor = dec("1.1");

    for &model in spec.models {
        for (geo, factor) in [("global", None), ("us", Some(us_factor))] {
            let scaled_base = factor.map_or(base_rates, |f| scale_rates(&base_rates, f));
            let key = PriceKey {
                provider: Name::new("anthropic"),
                channel: Name::new("api"),
                model: Name::new(model),
                tier: Name::new("standard"),
                speed: Name::new("standard"),
                geography: Name::new(geo),
            };
            rows.push(PriceRow {
                key,
                effective_from: from,
                effective_until: None,
                input_over: None,
                currency: "USD".to_owned(),
                rates: scaled_base,
            });
            if let Some(long) = long_rates {
                let scaled_long = factor.map_or(long, |f| scale_rates(&long, f));
                rows.push(PriceRow {
                    key,
                    effective_from: from,
                    effective_until: None,
                    input_over: Some(200_000),
                    currency: "USD".to_owned(),
                    rates: scaled_long,
                });
            }
            if let Some(fast_mult) = spec.fast_multiplier {
                let fast_factor = dec(fast_mult);
                let fast_key = PriceKey { speed: Name::new("fast"), ..key };
                rows.push(PriceRow {
                    key: fast_key,
                    effective_from: from,
                    effective_until: None,
                    input_over: None,
                    currency: "USD".to_owned(),
                    rates: scale_rates(&scaled_base, fast_factor),
                });
                if let Some(long) = long_rates {
                    let scaled_long = factor.map_or(long, |f| scale_rates(&long, f));
                    rows.push(PriceRow {
                        key: fast_key,
                        effective_from: from,
                        effective_until: None,
                        input_over: Some(200_000),
                        currency: "USD".to_owned(),
                        rates: scale_rates(&scaled_long, fast_factor),
                    });
                }
            }
        }
    }
}

fn push_openai(rows: &mut Vec<PriceRow>, spec: OpenAiSpec) {
    let from = ts(spec.effective_from);
    let base_rates = TokenRates {
        uncached_input: Some(dec(spec.input)),
        cache_read: Some(dec(spec.cache_read)),
        cache_write_5m: None,
        cache_write_1h: None,
        cache_write_unspecified: None,
        output: Some(dec(spec.output)),
        provider_only: None,
    };
    let tiers: &[(&str, Option<&str>)] = if spec.supports_tiers {
        &[("standard", None), ("priority", Some("2")), ("flex", Some("0.5"))]
    } else {
        &[("standard", None)]
    };
    for &model in spec.models {
        for &(tier, mult) in tiers {
            let rates = mult.map_or(base_rates, |m| scale_rates(&base_rates, dec(m)));
            rows.push(PriceRow {
                key: PriceKey {
                    provider: Name::new("openai"),
                    channel: Name::new("api"),
                    model: Name::new(model),
                    tier: Name::new(tier),
                    speed: Name::new("standard"),
                    geography: Name::new("global"),
                },
                effective_from: from,
                effective_until: None,
                input_over: None,
                currency: "USD".to_owned(),
                rates,
            });
        }
    }
}

fn push_gemini(rows: &mut Vec<PriceRow>, spec: GeminiSpec) {
    let from = ts(spec.effective_from);
    let base_rates = TokenRates {
        uncached_input: Some(dec(spec.input)),
        cache_read: Some(dec(spec.cache_read)),
        cache_write_5m: None,
        cache_write_1h: None,
        cache_write_unspecified: None,
        output: Some(dec(spec.output)),
        provider_only: None,
    };
    for &model in spec.models {
        let key = PriceKey {
            provider: Name::new("google"),
            channel: Name::new("api"),
            model: Name::new(model),
            tier: Name::new("standard"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        rows.push(PriceRow {
            key,
            effective_from: from,
            effective_until: None,
            input_over: None,
            currency: "USD".to_owned(),
            rates: base_rates,
        });
        if let Some((input, read, out)) = spec.long_context {
            rows.push(PriceRow {
                key,
                effective_from: from,
                effective_until: None,
                input_over: Some(200_000),
                currency: "USD".to_owned(),
                rates: TokenRates {
                    uncached_input: Some(dec(input)),
                    cache_read: Some(dec(read)),
                    cache_write_5m: None,
                    cache_write_1h: None,
                    cache_write_unspecified: None,
                    output: Some(dec(out)),
                    provider_only: None,
                },
            });
        }
    }
}

fn builtin_rows() -> Vec<PriceRow> {
    let mut rows = Vec::new();

    // --- Anthropic Claude (USD per 1M tokens) ---
    let anthropic_specs = [
        // Claude Opus 4.6 & 4.5 ($5 in / $25 out; 0.1x cache read, 1.25x 5m write, 2x 1h write)
        AnthropicSpec {
            models: &["claude-opus-4-6", "claude-opus-4-5", "claude-opus-4-5-20251101"],
            effective_from: "2025-11-01T00:00:00Z",
            input: "5",
            cache_read: "0.5",
            cache_write_5m: "6.25",
            cache_write_1h: "10",
            output: "25",
            long_context: None,
            fast_multiplier: Some("6"),
        },
        // Claude Opus 4.1 & 4 ($15 in / $75 out)
        AnthropicSpec {
            models: &[
                "claude-opus-4-1",
                "claude-opus-4-1-20250805",
                "claude-opus-4",
                "claude-opus-4-20250514",
                "claude-opus-4-0",
            ],
            effective_from: "2025-05-01T00:00:00Z",
            input: "15",
            cache_read: "1.5",
            cache_write_5m: "18.75",
            cache_write_1h: "30",
            output: "75",
            long_context: None,
            fast_multiplier: None,
        },
        // Claude Sonnet 4.6, 4.5, 4 ($3 in / $15 out <=200K; $6 in / $22.50 out >200K)
        AnthropicSpec {
            models: &[
                "claude-sonnet-4-6",
                "claude-sonnet-4-5",
                "claude-sonnet-4-5-20250929",
                "claude-sonnet-4",
                "claude-sonnet-4-20250514",
                "claude-sonnet-4-0",
            ],
            effective_from: "2025-05-01T00:00:00Z",
            input: "3",
            cache_read: "0.3",
            cache_write_5m: "3.75",
            cache_write_1h: "6",
            output: "15",
            long_context: Some(("6", "0.6", "7.5", "12", "22.5")),
            fast_multiplier: None,
        },
        // Claude Sonnet 3.7 & 3.5 ($3 in / $15 out)
        AnthropicSpec {
            models: &[
                "claude-3-7-sonnet-20250219",
                "claude-3-7-sonnet-latest",
                "claude-3-5-sonnet-20241022",
                "claude-3-5-sonnet-20240620",
                "claude-3-5-sonnet-latest",
            ],
            effective_from: "2024-06-01T00:00:00Z",
            input: "3",
            cache_read: "0.3",
            cache_write_5m: "3.75",
            cache_write_1h: "6",
            output: "15",
            long_context: None,
            fast_multiplier: None,
        },
        // Claude Haiku 4.5 ($1 in / $5 out)
        AnthropicSpec {
            models: &["claude-haiku-4-5", "claude-haiku-4-5-20251001"],
            effective_from: "2025-10-01T00:00:00Z",
            input: "1",
            cache_read: "0.1",
            cache_write_5m: "1.25",
            cache_write_1h: "2",
            output: "5",
            long_context: None,
            fast_multiplier: None,
        },
        // Claude Haiku 3.5 ($0.80 in / $4 out)
        AnthropicSpec {
            models: &["claude-3-5-haiku-20241022", "claude-3-5-haiku-latest"],
            effective_from: "2024-10-01T00:00:00Z",
            input: "0.8",
            cache_read: "0.08",
            cache_write_5m: "1",
            cache_write_1h: "1.6",
            output: "4",
            long_context: None,
            fast_multiplier: None,
        },
    ];
    for spec in anthropic_specs {
        push_anthropic(&mut rows, spec);
    }

    // --- OpenAI / Codex (USD per 1M tokens) ---
    let openai_specs = [
        // GPT-5 & GPT-5.1 / Codex ($1.25 in / $0.125 cached / $10 out)
        OpenAiSpec {
            models: &[
                "gpt-5",
                "gpt-5-2025-08-07",
                "gpt-5-codex",
                "gpt-5.1",
                "gpt-5.1-codex",
                "gpt-5.1-codex-max",
            ],
            effective_from: "2025-08-01T00:00:00Z",
            input: "1.25",
            cache_read: "0.125",
            output: "10",
            supports_tiers: true,
        },
        // GPT-5.2 / 5.3 / 5.4 / Codex ($1.75 in / $0.175 cached / $14 out)
        OpenAiSpec {
            models: &["gpt-5.2", "gpt-5.2-codex", "gpt-5.3-codex", "gpt-5.4", "gpt-5.4-codex"],
            effective_from: "2025-12-01T00:00:00Z",
            input: "1.75",
            cache_read: "0.175",
            output: "14",
            supports_tiers: true,
        },
        // GPT-5 mini & Codex mini ($0.25 in / $0.025 cached / $2 out)
        OpenAiSpec {
            models: &["gpt-5-mini", "gpt-5-mini-2025-08-07", "gpt-5.1-codex-mini"],
            effective_from: "2025-08-01T00:00:00Z",
            input: "0.25",
            cache_read: "0.025",
            output: "2",
            supports_tiers: true,
        },
        // GPT-5 nano ($0.05 in / $0.005 cached / $0.40 out)
        OpenAiSpec {
            models: &["gpt-5-nano", "gpt-5-nano-2025-08-07"],
            effective_from: "2025-08-01T00:00:00Z",
            input: "0.05",
            cache_read: "0.005",
            output: "0.4",
            supports_tiers: true,
        },
        // o3 ($2 in / $0.50 cached / $8 out)
        OpenAiSpec {
            models: &["o3", "o3-2025-04-16"],
            effective_from: "2025-04-01T00:00:00Z",
            input: "2",
            cache_read: "0.5",
            output: "8",
            supports_tiers: true,
        },
        // o4-mini ($1.10 in / $0.275 cached / $4.40 out)
        OpenAiSpec {
            models: &["o4-mini", "o4-mini-2025-04-16"],
            effective_from: "2025-04-01T00:00:00Z",
            input: "1.1",
            cache_read: "0.275",
            output: "4.4",
            supports_tiers: true,
        },
        // GPT-4.1 ($2 in / $0.50 cached / $8 out)
        OpenAiSpec {
            models: &["gpt-4.1", "gpt-4.1-2025-04-14"],
            effective_from: "2025-04-01T00:00:00Z",
            input: "2",
            cache_read: "0.5",
            output: "8",
            supports_tiers: false,
        },
        // GPT-4.1 mini ($0.40 in / $0.10 cached / $1.60 out)
        OpenAiSpec {
            models: &["gpt-4.1-mini", "gpt-4.1-mini-2025-04-14"],
            effective_from: "2025-04-01T00:00:00Z",
            input: "0.4",
            cache_read: "0.1",
            output: "1.6",
            supports_tiers: false,
        },
        // GPT-4o ($2.50 in / $1.25 cached / $10 out)
        OpenAiSpec {
            models: &["gpt-4o", "gpt-4o-2024-08-06", "gpt-4o-2024-11-20"],
            effective_from: "2024-08-01T00:00:00Z",
            input: "2.5",
            cache_read: "1.25",
            output: "10",
            supports_tiers: false,
        },
    ];
    for spec in openai_specs {
        push_openai(&mut rows, spec);
    }

    // --- Google Gemini / Antigravity (USD per 1M tokens) ---
    let gemini_specs = [
        // Gemini 2.5 Pro ($1.25 in / $0.3125 cached / $10 out <=200K; $2.50 / $0.625 / $15 >200K)
        GeminiSpec {
            models: &[
                "gemini-2.5-pro",
                "gemini-2.5-pro-preview-06-05",
                "gemini-2.5-pro-preview-05-06",
            ],
            effective_from: "2025-05-01T00:00:00Z",
            input: "1.25",
            cache_read: "0.3125",
            output: "10",
            long_context: Some(("2.5", "0.625", "15")),
        },
        // Gemini 2.5 Flash ($0.30 in / $0.075 cached / $2.50 out)
        GeminiSpec {
            models: &["gemini-2.5-flash", "gemini-2.5-flash-preview-05-20"],
            effective_from: "2025-05-01T00:00:00Z",
            input: "0.3",
            cache_read: "0.075",
            output: "2.5",
            long_context: None,
        },
        // Gemini 2.5 Flash Lite ($0.10 in / $0.025 cached / $0.40 out)
        GeminiSpec {
            models: &["gemini-2.5-flash-lite"],
            effective_from: "2025-06-01T00:00:00Z",
            input: "0.1",
            cache_read: "0.025",
            output: "0.4",
            long_context: None,
        },
        // Gemini 3 / 3.1 Pro ($2 in / $0.20 cached / $12 out <=200K; $4 / $0.40 / $18 >200K)
        GeminiSpec {
            models: &[
                "gemini-3-pro",
                "gemini-3-pro-preview",
                "gemini-3.1-pro",
                "gemini-3.1-pro-preview",
            ],
            effective_from: "2025-11-01T00:00:00Z",
            input: "2",
            cache_read: "0.2",
            output: "12",
            long_context: Some(("4", "0.4", "18")),
        },
        // Gemini 3 Flash ($0.50 in / $0.05 cached / $3 out)
        GeminiSpec {
            models: &["gemini-3-flash", "gemini-3-flash-preview"],
            effective_from: "2025-11-01T00:00:00Z",
            input: "0.5",
            cache_read: "0.05",
            output: "3",
            long_context: None,
        },
    ];
    for spec in gemini_specs {
        push_gemini(&mut rows, spec);
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounting::pricing::price_component;
    use crate::ledger::tokens::TokenMeasures;

    #[test]
    fn builtin_table_validates_and_prices_major_models_exactly() {
        let table = builtin_price_table();
        let date: Timestamp = "2026-09-01T00:00:00Z".parse().unwrap();

        // Claude Sonnet 4.5 <= 200K: 1000 in ($0.003) + 10000 cache read ($0.003) + 2000 5m write ($0.0075) + 500 out ($0.0075) = $0.021
        let claude_key = PriceKey {
            provider: Name::new("anthropic"),
            channel: Name::new("api"),
            model: Name::new("claude-sonnet-4-5"),
            tier: Name::new("standard"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let claude_usage = TokenMeasures {
            uncached_input: Some(1_000),
            cache_read: Some(10_000),
            cache_write_5m: Some(2_000),
            cache_write_1h: Some(0),
            cache_write_unspecified: None,
            output: Some(500),
            reasoning: None,
            provider_only: None,
        };
        let priced = price_component(table, claude_key, Some(date), &claude_usage).unwrap();
        assert_eq!(priced.unmatched, None);
        assert_eq!(priced.currency.as_deref(), Some("USD"));
        assert_eq!(priced.tokens.known_amount.to_string(), "0.021");
        assert!(priced.tokens.unknown_usage.is_empty());

        // Claude Sonnet 4.5 > 200K band: 250_000 in ($1.50) + 1000 out ($0.0225) = $1.5225
        let long_usage = TokenMeasures {
            uncached_input: Some(250_000),
            cache_read: Some(0),
            cache_write_unspecified: Some(0),
            output: Some(1_000),
            ..TokenMeasures::default()
        };
        let long_priced = price_component(table, claude_key, Some(date), &long_usage).unwrap();
        assert_eq!(long_priced.tokens.known_amount.to_string(), "1.5225");

        // Codex GPT-5.2 priority tier (2x: $3.50 in, $0.35 read, $28 out) without cache_write fields
        let codex_key = PriceKey {
            provider: Name::new("openai"),
            channel: Name::new("api"),
            model: Name::new("gpt-5.2-codex"),
            tier: Name::new("priority"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let codex_usage = TokenMeasures {
            uncached_input: Some(100_000),
            cache_read: Some(100_000),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let codex_priced = price_component(table, codex_key, Some(date), &codex_usage).unwrap();
        assert_eq!(codex_priced.unmatched, None);
        assert_eq!(codex_priced.tokens.known_amount.to_string(), "0.665");
        assert!(codex_priced.tokens.unknown_usage.is_empty());

        // Gemini 2.5 Pro > 200K without cache_write fields: 250_000 in ($0.625) + 10_000 out ($0.15) = $0.775
        let gemini_key = PriceKey {
            provider: Name::new("google"),
            channel: Name::new("api"),
            model: Name::new("gemini-2.5-pro"),
            tier: Name::new("standard"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let gemini_usage = TokenMeasures {
            uncached_input: Some(250_000),
            cache_read: Some(0),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let gemini_priced = price_component(table, gemini_key, Some(date), &gemini_usage).unwrap();
        assert_eq!(gemini_priced.unmatched, None);
        assert_eq!(gemini_priced.tokens.known_amount.to_string(), "0.775");
        assert!(gemini_priced.tokens.unknown_usage.is_empty());
    }

    #[test]
    fn staleness_is_deterministic_from_latest_request_date() {
        assert!(!is_table_stale(None));
        assert!(!is_table_stale(Some("2026-12-06".parse().unwrap())));
        assert!(!is_table_stale(Some("2027-03-06".parse().unwrap())));
        assert!(is_table_stale(Some("2027-03-07".parse().unwrap())));
    }
}
