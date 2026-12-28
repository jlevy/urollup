//! Reviewed, versioned built-in list-price table for offline request valuation (`uro-wuby`).
//!
//! Every rate in this module is a first-party public API list price transcribed in exact
//! decimal USD per million tokens. No network requests are made at runtime, and no model
//! names are matched by fuzzy prefixes: every supported alias is listed explicitly.
//!
//! Provenance (reviewed 2026-12-12):
//! - Anthropic API pricing: <https://platform.claude.com/docs/en/about-claude/pricing>
//! - `OpenAI` API pricing: <https://developers.openai.com/api/docs/pricing> and
//!   <https://openai.com/api/pricing/>
//! - Google Gemini API pricing: <https://ai.google.dev/gemini-api/docs/pricing> and
//!   <https://cloud.google.com/vertex-ai/generative-ai/pricing>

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
pub const BUILTIN_REVIEWED_DATE: &str = "2026-12-12";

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
    effective_until: Option<&'static str>,
    input: &'static str,
    cache_read: &'static str,
    cache_write_5m: &'static str,
    cache_write_1h: &'static str,
    output: &'static str,
    long_context:
        Option<(u64, &'static str, &'static str, &'static str, &'static str, &'static str)>,
    fast_multiplier: Option<&'static str>,
    supports_us_residency: bool,
}

#[derive(Clone, Copy)]
enum OpenAiPriority {
    None,
    Multiplier(&'static str),
    Exact(&'static str, Option<&'static str>, &'static str),
}

#[derive(Clone, Copy)]
enum OpenAiDiscountTiers {
    None,
    BatchOnly,
    FlexAndBatch,
}

#[derive(Clone, Copy)]
struct OpenAiSpec {
    models: &'static [&'static str],
    effective_from: &'static str,
    effective_until: Option<&'static str>,
    input: &'static str,
    cache_read: Option<&'static str>,
    output: &'static str,
    long_context: Option<(u64, &'static str, Option<&'static str>, &'static str)>,
    priority: OpenAiPriority,
    discounts: OpenAiDiscountTiers,
}

#[derive(Clone, Copy)]
enum GeminiTiers {
    StandardOnly,
    StandardAndPriority,
    All,
}

#[derive(Clone, Copy)]
struct GeminiSpec {
    models: &'static [&'static str],
    effective_from: &'static str,
    effective_until: Option<&'static str>,
    input: &'static str,
    cache_read: Option<&'static str>,
    output: &'static str,
    long_context: Option<(&'static str, Option<&'static str>, &'static str)>,
    tiers: GeminiTiers,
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
    let until = spec.effective_until.map(ts);
    let usd = Name::new("USD");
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
    let long_rates = spec.long_context.map(|(threshold, input, read, w5, w1h, out)| {
        (
            threshold,
            TokenRates {
                uncached_input: Some(dec(input)),
                cache_read: Some(dec(read)),
                cache_write_5m: Some(dec(w5)),
                cache_write_1h: Some(dec(w1h)),
                cache_write_unspecified: Some(dec(w5)),
                output: Some(dec(out)),
                provider_only: None,
            },
        )
    });
    let us_factor = dec("1.1");
    let geos: &[(&str, Option<Decimal>)] = if spec.supports_us_residency {
        &[("global", None), ("not_available", None), ("us", Some(us_factor))]
    } else {
        &[("global", None), ("not_available", None)]
    };

    for &model in spec.models {
        for &(geo, factor) in geos {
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
                effective_until: until,
                input_over: None,
                currency: usd,
                rates: scaled_base,
            });
            if let Some((threshold, long)) = long_rates {
                let scaled_long = factor.map_or(long, |f| scale_rates(&long, f));
                rows.push(PriceRow {
                    key,
                    effective_from: from,
                    effective_until: until,
                    input_over: Some(threshold),
                    currency: usd,
                    rates: scaled_long,
                });
            }
            if let Some(fast_mult) = spec.fast_multiplier {
                let fast_factor = dec(fast_mult);
                let fast_key = PriceKey { speed: Name::new("fast"), ..key };
                rows.push(PriceRow {
                    key: fast_key,
                    effective_from: from,
                    effective_until: until,
                    input_over: None,
                    currency: usd,
                    rates: scale_rates(&scaled_base, fast_factor),
                });
                if let Some((threshold, long)) = long_rates {
                    let scaled_long = factor.map_or(long, |f| scale_rates(&long, f));
                    rows.push(PriceRow {
                        key: fast_key,
                        effective_from: from,
                        effective_until: until,
                        input_over: Some(threshold),
                        currency: usd,
                        rates: scale_rates(&scaled_long, fast_factor),
                    });
                }
            }
        }
    }
}

fn push_openai_tier(
    rows: &mut Vec<PriceRow>,
    model: &str,
    tier: &str,
    from: Timestamp,
    until: Option<Timestamp>,
    rates: &TokenRates,
    long_rates: Option<&(u64, TokenRates)>,
) {
    let usd = Name::new("USD");
    let key = PriceKey {
        provider: Name::new("openai"),
        channel: Name::new("api"),
        model: Name::new(model),
        tier: Name::new(tier),
        speed: Name::new("standard"),
        geography: Name::new("global"),
    };
    rows.push(PriceRow {
        key,
        effective_from: from,
        effective_until: until,
        input_over: None,
        currency: usd,
        rates: *rates,
    });
    if let Some(&(threshold, long)) = long_rates {
        rows.push(PriceRow {
            key,
            effective_from: from,
            effective_until: until,
            input_over: Some(threshold),
            currency: usd,
            rates: long,
        });
    }
}

fn push_openai(rows: &mut Vec<PriceRow>, spec: OpenAiSpec) {
    let from = ts(spec.effective_from);
    let until = spec.effective_until.map(ts);
    let base_rates = TokenRates {
        uncached_input: Some(dec(spec.input)),
        cache_read: spec.cache_read.map(dec),
        cache_write_5m: None,
        cache_write_1h: None,
        cache_write_unspecified: None,
        output: Some(dec(spec.output)),
        provider_only: None,
    };
    let long_rates = spec.long_context.map(|(threshold, input, read, out)| {
        (
            threshold,
            TokenRates {
                uncached_input: Some(dec(input)),
                cache_read: read.map(dec),
                cache_write_5m: None,
                cache_write_1h: None,
                cache_write_unspecified: None,
                output: Some(dec(out)),
                provider_only: None,
            },
        )
    });
    let priority_rates = match spec.priority {
        OpenAiPriority::None => None,
        OpenAiPriority::Multiplier(mult) => {
            let factor = dec(mult);
            Some((
                scale_rates(&base_rates, factor),
                long_rates.map(|(threshold, long)| (threshold, scale_rates(&long, factor))),
            ))
        }
        OpenAiPriority::Exact(input, read, out) => {
            assert!(
                spec.long_context.is_none(),
                "OpenAiPriority::Exact does not support long_context rows"
            );
            Some((
                TokenRates {
                    uncached_input: Some(dec(input)),
                    cache_read: read.map(dec),
                    cache_write_5m: None,
                    cache_write_1h: None,
                    cache_write_unspecified: None,
                    output: Some(dec(out)),
                    provider_only: None,
                },
                None,
            ))
        }
    };
    let discount_factor = dec("0.5");
    let discount_base = scale_rates(&base_rates, discount_factor);
    let discount_long =
        long_rates.map(|(threshold, long)| (threshold, scale_rates(&long, discount_factor)));

    for &model in spec.models {
        for tier in ["standard", "default"] {
            push_openai_tier(rows, model, tier, from, until, &base_rates, long_rates.as_ref());
        }
        if let Some((ref p_base, ref p_long)) = priority_rates {
            for tier in ["priority", "fast"] {
                push_openai_tier(rows, model, tier, from, until, p_base, p_long.as_ref());
            }
        }
        match spec.discounts {
            OpenAiDiscountTiers::None => {}
            OpenAiDiscountTiers::BatchOnly => {
                push_openai_tier(
                    rows,
                    model,
                    "batch",
                    from,
                    until,
                    &discount_base,
                    discount_long.as_ref(),
                );
            }
            OpenAiDiscountTiers::FlexAndBatch => {
                for tier in ["flex", "batch"] {
                    push_openai_tier(
                        rows,
                        model,
                        tier,
                        from,
                        until,
                        &discount_base,
                        discount_long.as_ref(),
                    );
                }
            }
        }
    }
}

fn push_gemini(rows: &mut Vec<PriceRow>, spec: GeminiSpec) {
    let from = ts(spec.effective_from);
    let until = spec.effective_until.map(ts);
    let usd = Name::new("USD");
    let base_rates = TokenRates {
        uncached_input: Some(dec(spec.input)),
        cache_read: spec.cache_read.map(dec),
        cache_write_5m: None,
        cache_write_1h: None,
        cache_write_unspecified: None,
        output: Some(dec(spec.output)),
        provider_only: None,
    };
    let long_rates = spec.long_context.map(|(input, read, out)| TokenRates {
        uncached_input: Some(dec(input)),
        cache_read: read.map(dec),
        cache_write_5m: None,
        cache_write_1h: None,
        cache_write_unspecified: None,
        output: Some(dec(out)),
        provider_only: None,
    });
    let tiers: &[(&str, Option<&str>)] = match spec.tiers {
        GeminiTiers::StandardOnly => &[("standard", None)],
        GeminiTiers::StandardAndPriority => &[("standard", None), ("priority", Some("1.8"))],
        GeminiTiers::All => &[
            ("standard", None),
            ("priority", Some("1.8")),
            ("flex", Some("0.5")),
            ("batch", Some("0.5")),
        ],
    };
    for &model in spec.models {
        for &(tier, mult) in tiers {
            let rates = mult.map_or(base_rates, |m| scale_rates(&base_rates, dec(m)));
            let key = PriceKey {
                provider: Name::new("google"),
                channel: Name::new("api"),
                model: Name::new(model),
                tier: Name::new(tier),
                speed: Name::new("standard"),
                geography: Name::new("global"),
            };
            rows.push(PriceRow {
                key,
                effective_from: from,
                effective_until: until,
                input_over: None,
                currency: usd,
                rates,
            });
            if let Some(long) = long_rates {
                let scaled_long = mult.map_or(long, |m| scale_rates(&long, dec(m)));
                rows.push(PriceRow {
                    key,
                    effective_from: from,
                    effective_until: until,
                    input_over: Some(200_000),
                    currency: usd,
                    rates: scaled_long,
                });
            }
        }
    }
}

fn anthropic_row_count(spec: &AnthropicSpec) -> usize {
    let geos = if spec.supports_us_residency { 3 } else { 2 };
    let bands = 1 + usize::from(spec.long_context.is_some());
    let speeds = 1 + usize::from(spec.fast_multiplier.is_some());
    spec.models.len() * geos * bands * speeds
}

fn openai_row_count(spec: &OpenAiSpec) -> usize {
    let bands = 1 + usize::from(spec.long_context.is_some());
    let standard = 2 * bands;
    let priority = match spec.priority {
        OpenAiPriority::None => 0,
        OpenAiPriority::Multiplier(_) => 2 * bands,
        OpenAiPriority::Exact(..) => 2,
    };
    let discounts = match spec.discounts {
        OpenAiDiscountTiers::None => 0,
        OpenAiDiscountTiers::BatchOnly => bands,
        OpenAiDiscountTiers::FlexAndBatch => 2 * bands,
    };
    spec.models.len() * (standard + priority + discounts)
}

fn gemini_row_count(spec: &GeminiSpec) -> usize {
    let tiers = match spec.tiers {
        GeminiTiers::StandardOnly => 1,
        GeminiTiers::StandardAndPriority => 2,
        GeminiTiers::All => 4,
    };
    let bands = 1 + usize::from(spec.long_context.is_some());
    spec.models.len() * tiers * bands
}

fn builtin_rows() -> Vec<PriceRow> {
    // --- Anthropic Claude (USD per 1M tokens) ---
    let anthropic_specs = [
        // Claude Opus 5.5 ($4 in / $0.20 cache read / $20 out; 2x fast mode)
        AnthropicSpec {
            models: &["claude-opus-5-5"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "4",
            cache_read: "0.2",
            cache_write_5m: "5",
            cache_write_1h: "8",
            output: "20",
            long_context: None,
            fast_multiplier: Some("2"),
            supports_us_residency: true,
        },
        // Claude Opus 5 & 4.8 ($5 in / $0.50 cache read / $25 out; 2x fast mode)
        AnthropicSpec {
            models: &["claude-opus-5", "claude-opus-4-8"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "5",
            cache_read: "0.5",
            cache_write_5m: "6.25",
            cache_write_1h: "10",
            output: "25",
            long_context: None,
            fast_multiplier: Some("2"),
            supports_us_residency: true,
        },
        // Claude Opus 4.7 ($5 in / $0.50 cache read / $25 out; flat 1M, 6x fast mode)
        AnthropicSpec {
            models: &["claude-opus-4-7"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "5",
            cache_read: "0.5",
            cache_write_5m: "6.25",
            cache_write_1h: "10",
            output: "25",
            long_context: None,
            fast_multiplier: Some("6"),
            supports_us_residency: true,
        },
        // Claude Sonnet 5 ($2 in / $0.20 cache read / $10 out)
        AnthropicSpec {
            models: &["claude-sonnet-5"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "2",
            cache_read: "0.2",
            cache_write_5m: "2.5",
            cache_write_1h: "4",
            output: "10",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: true,
        },
        // Claude Sonnet 5.5 prior to 2026-10-07 ($2 in / $0.20 cache read / $10 out)
        AnthropicSpec {
            models: &["claude-sonnet-5-5"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: Some("2026-10-07T00:00:00Z"),
            input: "2",
            cache_read: "0.2",
            cache_write_5m: "2.5",
            cache_write_1h: "4",
            output: "10",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: true,
        },
        // Claude Sonnet 5.5 from 2026-10-07 ($2 in / $0.10 cache read [0.05x] / $10 out)
        AnthropicSpec {
            models: &["claude-sonnet-5-5"],
            effective_from: "2026-10-07T00:00:00Z",
            effective_until: None,
            input: "2",
            cache_read: "0.1",
            cache_write_5m: "2.5",
            cache_write_1h: "4",
            output: "10",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: true,
        },
        // Claude Haiku 5.5 ($0.10 in / $0.50 out <=100K; $0.50 in / $2.50 out >100K)
        AnthropicSpec {
            models: &["claude-haiku-5-5"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "0.1",
            cache_read: "0.01",
            cache_write_5m: "0.125",
            cache_write_1h: "0.2",
            output: "0.5",
            long_context: Some((100_000, "0.5", "0.05", "0.625", "1", "2.5")),
            fast_multiplier: None,
            supports_us_residency: true,
        },
        // Claude Fable 5 ($10 in / $1 cache read / $50 out)
        AnthropicSpec {
            models: &["claude-fable-5"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "10",
            cache_read: "1",
            cache_write_5m: "12.5",
            cache_write_1h: "20",
            output: "50",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: true,
        },
        // Claude Fable 5.1 ($10 in / $0.25 cache read / $50 out)
        AnthropicSpec {
            models: &["claude-fable-5-1"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "10",
            cache_read: "0.25",
            cache_write_5m: "12.5",
            cache_write_1h: "20",
            output: "50",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: true,
        },
        // Claude Fable 5.2 ($8 in / $0.20 cache read / $40 out; 2x fast mode)
        AnthropicSpec {
            models: &["claude-fable-5-2"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "8",
            cache_read: "0.2",
            cache_write_5m: "10",
            cache_write_1h: "16",
            output: "40",
            long_context: None,
            fast_multiplier: Some("2"),
            supports_us_residency: true,
        },
        // Claude Mythos 5 ($10 in / $1 cache read / $50 out)
        AnthropicSpec {
            models: &["claude-mythos-5"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "10",
            cache_read: "1",
            cache_write_5m: "12.5",
            cache_write_1h: "20",
            output: "50",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: true,
        },
        // Claude Mythos 5.1 ($10 in / $0.25 cache read / $50 out)
        AnthropicSpec {
            models: &["claude-mythos-5-1"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "10",
            cache_read: "0.25",
            cache_write_5m: "12.5",
            cache_write_1h: "20",
            output: "50",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: true,
        },
        // Claude Mythos 5.2 ($8 in / $0.20 cache read / $40 out; 2x fast mode)
        AnthropicSpec {
            models: &["claude-mythos-5-2"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "8",
            cache_read: "0.2",
            cache_write_5m: "10",
            cache_write_1h: "16",
            output: "40",
            long_context: None,
            fast_multiplier: Some("2"),
            supports_us_residency: true,
        },
        // Claude Opus 4.6 beta >200K tier (2026-02-01..2026-03-13; $5/$25 <=200K, $10/$37.50 >200K)
        AnthropicSpec {
            models: &["claude-opus-4-6"],
            effective_from: "2026-02-01T00:00:00Z",
            effective_until: Some("2026-03-13T00:00:00Z"),
            input: "5",
            cache_read: "0.5",
            cache_write_5m: "6.25",
            cache_write_1h: "10",
            output: "25",
            long_context: Some((200_000, "10", "1", "12.5", "20", "37.5")),
            fast_multiplier: Some("6"),
            supports_us_residency: true,
        },
        // Claude Opus 4.6 flat 1M from 2026-03-13 ($5 in / $25 out; 6x fast mode)
        AnthropicSpec {
            models: &["claude-opus-4-6"],
            effective_from: "2026-03-13T00:00:00Z",
            effective_until: None,
            input: "5",
            cache_read: "0.5",
            cache_write_5m: "6.25",
            cache_write_1h: "10",
            output: "25",
            long_context: None,
            fast_multiplier: Some("6"),
            supports_us_residency: true,
        },
        // Claude Opus 4.5 ($5 in / $25 out; no fast mode, no US data-residency surcharge)
        AnthropicSpec {
            models: &["claude-opus-4-5", "claude-opus-4-5-20251101"],
            effective_from: "2025-11-01T00:00:00Z",
            effective_until: None,
            input: "5",
            cache_read: "0.5",
            cache_write_5m: "6.25",
            cache_write_1h: "10",
            output: "25",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: false,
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
            effective_until: None,
            input: "15",
            cache_read: "1.5",
            cache_write_5m: "18.75",
            cache_write_1h: "30",
            output: "75",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: false,
        },
        // Claude Sonnet 4.6 beta >200K tier (2026-02-01..2026-03-13; $3/$15 <=200K, $6/$22.50 >200K)
        AnthropicSpec {
            models: &["claude-sonnet-4-6"],
            effective_from: "2026-02-01T00:00:00Z",
            effective_until: Some("2026-03-13T00:00:00Z"),
            input: "3",
            cache_read: "0.3",
            cache_write_5m: "3.75",
            cache_write_1h: "6",
            output: "15",
            long_context: Some((200_000, "6", "0.6", "7.5", "12", "22.5")),
            fast_multiplier: None,
            supports_us_residency: true,
        },
        // Claude Sonnet 4.6 flat 1M from 2026-03-13 ($3 in / $15 out flat across 1M context)
        AnthropicSpec {
            models: &["claude-sonnet-4-6"],
            effective_from: "2026-03-13T00:00:00Z",
            effective_until: None,
            input: "3",
            cache_read: "0.3",
            cache_write_5m: "3.75",
            cache_write_1h: "6",
            output: "15",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: true,
        },
        // Claude Sonnet 4.5, 4 ($3 in / $15 out <=200K; $6 in / $22.50 out >200K)
        AnthropicSpec {
            models: &[
                "claude-sonnet-4-5",
                "claude-sonnet-4-5-20250929",
                "claude-sonnet-4",
                "claude-sonnet-4-20250514",
                "claude-sonnet-4-0",
            ],
            effective_from: "2025-05-01T00:00:00Z",
            effective_until: None,
            input: "3",
            cache_read: "0.3",
            cache_write_5m: "3.75",
            cache_write_1h: "6",
            output: "15",
            long_context: Some((200_000, "6", "0.6", "7.5", "12", "22.5")),
            fast_multiplier: None,
            supports_us_residency: false,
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
            effective_until: None,
            input: "3",
            cache_read: "0.3",
            cache_write_5m: "3.75",
            cache_write_1h: "6",
            output: "15",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: false,
        },
        // Claude Haiku 4.5 ($1 in / $5 out)
        AnthropicSpec {
            models: &["claude-haiku-4-5", "claude-haiku-4-5-20251001"],
            effective_from: "2025-10-01T00:00:00Z",
            effective_until: None,
            input: "1",
            cache_read: "0.1",
            cache_write_5m: "1.25",
            cache_write_1h: "2",
            output: "5",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: false,
        },
        // Claude Haiku 3.5 ($0.80 in / $4 out)
        AnthropicSpec {
            models: &["claude-3-5-haiku-20241022", "claude-3-5-haiku-latest"],
            effective_from: "2024-10-01T00:00:00Z",
            effective_until: None,
            input: "0.8",
            cache_read: "0.08",
            cache_write_5m: "1",
            cache_write_1h: "1.6",
            output: "4",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: false,
        },
        // Claude 3 Haiku ($0.25 in / $0.03 cache read / $0.30 5m write / $0.50 1h write / $1.25 out)
        AnthropicSpec {
            models: &["claude-3-haiku-20240307"],
            effective_from: "2024-03-01T00:00:00Z",
            effective_until: None,
            input: "0.25",
            cache_read: "0.03",
            cache_write_5m: "0.3",
            cache_write_1h: "0.5",
            output: "1.25",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: false,
        },
        // Claude 3 Opus ($15 in / $75 out)
        AnthropicSpec {
            models: &["claude-3-opus-20240229", "claude-3-opus-latest"],
            effective_from: "2024-03-01T00:00:00Z",
            effective_until: None,
            input: "15",
            cache_read: "1.5",
            cache_write_5m: "18.75",
            cache_write_1h: "30",
            output: "75",
            long_context: None,
            fast_multiplier: None,
            supports_us_residency: false,
        },
    ];

    // --- OpenAI / Codex (USD per 1M tokens) ---
    let openai_specs = [
        // GPT-5 & GPT-5.1 / Codex ($1.25 in / $0.125 cached / $10 out)
        OpenAiSpec {
            models: &[
                "gpt-5",
                "gpt-5-2025-08-07",
                "gpt-5-codex",
                "gpt-5.1",
                "gpt-5.1-2025-11-13",
                "gpt-5.1-codex",
                "gpt-5.1-codex-max",
            ],
            effective_from: "2025-08-01T00:00:00Z",
            effective_until: None,
            input: "1.25",
            cache_read: Some("0.125"),
            output: "10",
            long_context: None,
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-5.2 / 5.3 Codex ($1.75 in / $0.175 cached / $14 out)
        OpenAiSpec {
            models: &[
                "gpt-5.2",
                "gpt-5.2-2025-12-11",
                "gpt-5.2-chat-latest",
                "gpt-5.2-codex",
                "gpt-5.3-chat-latest",
                "gpt-5.3-codex",
            ],
            effective_from: "2025-12-01T00:00:00Z",
            effective_until: None,
            input: "1.75",
            cache_read: Some("0.175"),
            output: "14",
            long_context: None,
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-5.4 ($2.50 in / $0.25 cached / $15 out <=272K; 2x in/cached, 1.5x out >272K).
        // `gpt-5.4-codex` is retained as a defensive alias for `gpt-5.4`.
        OpenAiSpec {
            models: &["gpt-5.4", "gpt-5.4-2026-03-05", "gpt-5.4-codex"],
            effective_from: "2026-03-01T00:00:00Z",
            effective_until: None,
            input: "2.5",
            cache_read: Some("0.25"),
            output: "15",
            long_context: Some((272_000, "5", Some("0.5"), "22.5")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-5.4 mini ($0.75 in / $0.075 cached / $4.50 out)
        OpenAiSpec {
            models: &["gpt-5.4-mini", "gpt-5.4-mini-2026-03-17"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "0.75",
            cache_read: Some("0.075"),
            output: "4.5",
            long_context: None,
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-5.4 nano ($0.20 in / $0.02 cached / $1.25 out; no Priority/Fast tier)
        OpenAiSpec {
            models: &["gpt-5.4-nano", "gpt-5.4-nano-2026-03-17"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "0.2",
            cache_read: Some("0.02"),
            output: "1.25",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-5.4 pro ($30 in / no cache discount / $180 out <=272K; $60 / $270 >272K)
        OpenAiSpec {
            models: &["gpt-5.4-pro", "gpt-5.4-pro-2026-03-05"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "30",
            cache_read: None,
            output: "180",
            long_context: Some((272_000, "60", None, "270")),
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // GPT-5 pro ($15 in / no cache discount / $120 out)
        OpenAiSpec {
            models: &["gpt-5-pro", "gpt-5-pro-2025-10-06"],
            effective_from: "2025-10-01T00:00:00Z",
            effective_until: None,
            input: "15",
            cache_read: None,
            output: "120",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // GPT-5.2 pro ($21 in / no cache discount / $168 out)
        OpenAiSpec {
            models: &["gpt-5.2-pro", "gpt-5.2-pro-2025-12-11"],
            effective_from: "2025-12-01T00:00:00Z",
            effective_until: None,
            input: "21",
            cache_read: None,
            output: "168",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // GPT-5.5 & GPT-5.6 Sol ($5 in / $0.50 cached / $30 out <=272K; 2x in/cached, 1.5x out >272K)
        OpenAiSpec {
            models: &[
                "gpt-5.5",
                "gpt-5.5-2026-04-23",
                "gpt-5.5-instant",
                "gpt-5.5-chat-latest",
                "gpt-5.6",
                "gpt-5.6-sol",
                "gpt-5.6-sol-2026-07-09",
            ],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "5",
            cache_read: Some("0.5"),
            output: "30",
            long_context: Some((272_000, "10", Some("1"), "45")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-5.6 Terra ($2 in / $0.20 cached / $12 out <=272K; 2x in/cached, 1.5x out >272K)
        OpenAiSpec {
            models: &["gpt-5.6-terra", "gpt-5.6-terra-2026-07-09"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "2",
            cache_read: Some("0.2"),
            output: "12",
            long_context: Some((272_000, "4", Some("0.4"), "18")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-5.6 Luna ($0.20 in / $0.02 cached / $1.20 out <=272K; $0.40/$0.04/$1.80 >272K)
        OpenAiSpec {
            models: &["gpt-5.6-luna", "gpt-5.6-luna-2026-07-09"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "0.2",
            cache_read: Some("0.02"),
            output: "1.2",
            long_context: Some((272_000, "0.4", Some("0.04"), "1.8")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-6 Astra ($10 in / $1 cached / $50 out <=272K; 2x in/cached, 1.5x out >272K)
        OpenAiSpec {
            models: &["gpt-6-astra", "gpt-6-astra-2026-09-03"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "10",
            cache_read: Some("1"),
            output: "50",
            long_context: Some((272_000, "20", Some("2"), "75")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-6.2 Astra ($8 in / $0.40 cached / $40 out <=272K; 2x in/cached, 1.5x out >272K)
        OpenAiSpec {
            models: &[
                "gpt-6.2-astra",
                "gpt-6.2-astra-2026-11-17",
                "gpt-6.2-astra-healthcare",
                "gpt-6.2-astra-law",
            ],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "8",
            cache_read: Some("0.4"),
            output: "40",
            long_context: Some((272_000, "16", Some("0.8"), "60")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-6.3 Astra ($8 in / $0.40 cached / $40 out <=272K; 2x in/cached, 1.5x out >272K)
        OpenAiSpec {
            models: &["gpt-6.3-astra"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "8",
            cache_read: Some("0.4"),
            output: "40",
            long_context: Some((272_000, "16", Some("0.8"), "60")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-6.3 Astra Fast (2x rates: $16 / $0.80 / $80 <=272K; $32 / $1.60 / $120 >272K)
        OpenAiSpec {
            models: &["gpt-6.3-astra-fast"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "16",
            cache_read: Some("0.8"),
            output: "80",
            long_context: Some((272_000, "32", Some("1.6"), "120")),
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::None,
        },
        // GPT-6 Sol ($2 in / $0.20 cached / $10 out <=272K; 2x in/cached, 1.5x out >272K)
        OpenAiSpec {
            models: &["gpt-6-sol", "gpt-6-sol-2026-09-22"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "2",
            cache_read: Some("0.2"),
            output: "10",
            long_context: Some((272_000, "4", Some("0.4"), "15")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-6.1 & 6.2 Sol ($2 in / $0.10 cached / $10 out <=272K; 2x in/cached, 1.5x out >272K)
        OpenAiSpec {
            models: &[
                "gpt-6.1-sol",
                "gpt-6.1-sol-2026-09-29",
                "gpt-6.2-sol",
                "gpt-6.2-sol-2026-11-17",
                "gpt-6.2-sol-healthcare",
            ],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "2",
            cache_read: Some("0.1"),
            output: "10",
            long_context: Some((272_000, "4", Some("0.2"), "15")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-6.1 Terra ($1 in / $0.05 cached / $5 out <=272K; $2/$0.10/$7.50 >272K)
        OpenAiSpec {
            models: &["gpt-6.1-terra", "gpt-6.1-terra-2026-10-26"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "1",
            cache_read: Some("0.05"),
            output: "5",
            long_context: Some((272_000, "2", Some("0.1"), "7.5")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-6 Luna ($0.10 in / $0.01 cached / $0.50 out <=272K; $0.20/$0.02/$0.75 >272K)
        OpenAiSpec {
            models: &["gpt-6-luna", "gpt-6-luna-2026-09-22"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "0.1",
            cache_read: Some("0.01"),
            output: "0.5",
            long_context: Some((272_000, "0.2", Some("0.02"), "0.75")),
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // Codex auto-review: proxy estimate matching `gpt-5.6-luna` ($0.20 / $0.02 / $1.20)
        OpenAiSpec {
            models: &["codex-auto-review"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "0.2",
            cache_read: Some("0.02"),
            output: "1.2",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::None,
        },
        // Codex mini latest ($1.50 in / $0.375 cached / $6 out)
        OpenAiSpec {
            models: &["codex-mini-latest"],
            effective_from: "2025-05-01T00:00:00Z",
            effective_until: None,
            input: "1.5",
            cache_read: Some("0.375"),
            output: "6",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::None,
        },
        // GPT-5 mini & Codex mini ($0.25 in / $0.025 cached / $2 out; 1.8x priority)
        OpenAiSpec {
            models: &["gpt-5-mini", "gpt-5-mini-2025-08-07", "gpt-5.1-codex-mini"],
            effective_from: "2025-08-01T00:00:00Z",
            effective_until: None,
            input: "0.25",
            cache_read: Some("0.025"),
            output: "2",
            long_context: None,
            priority: OpenAiPriority::Multiplier("1.8"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // GPT-5 nano ($0.05 in / $0.005 cached / $0.40 out; no Priority/Fast tier)
        OpenAiSpec {
            models: &["gpt-5-nano", "gpt-5-nano-2025-08-07"],
            effective_from: "2025-08-01T00:00:00Z",
            effective_until: None,
            input: "0.05",
            cache_read: Some("0.005"),
            output: "0.4",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // o1 ($15 in / $7.50 cached / $60 out)
        OpenAiSpec {
            models: &["o1", "o1-2024-12-17"],
            effective_from: "2024-12-01T00:00:00Z",
            effective_until: None,
            input: "15",
            cache_read: Some("7.5"),
            output: "60",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // o3 launch pricing before 2025-06-10 cut ($10 in / $2.50 cached / $40 out)
        OpenAiSpec {
            models: &["o3", "o3-2025-04-16"],
            effective_from: "2025-04-01T00:00:00Z",
            effective_until: Some("2025-06-10T00:00:00Z"),
            input: "10",
            cache_read: Some("2.5"),
            output: "40",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // o3 from 2025-06-10 ($2 in / $0.50 cached / $8 out; 1.75x priority)
        OpenAiSpec {
            models: &["o3", "o3-2025-04-16"],
            effective_from: "2025-06-10T00:00:00Z",
            effective_until: None,
            input: "2",
            cache_read: Some("0.5"),
            output: "8",
            long_context: None,
            priority: OpenAiPriority::Multiplier("1.75"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // o3-pro ($20 in / no cache discount / $80 out)
        OpenAiSpec {
            models: &["o3-pro", "o3-pro-2025-06-10"],
            effective_from: "2025-06-01T00:00:00Z",
            effective_until: None,
            input: "20",
            cache_read: None,
            output: "80",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // o3-mini ($1.10 in / $0.55 cached / $4.40 out)
        OpenAiSpec {
            models: &["o3-mini", "o3-mini-2025-01-31"],
            effective_from: "2025-01-01T00:00:00Z",
            effective_until: None,
            input: "1.1",
            cache_read: Some("0.55"),
            output: "4.4",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // o3-deep-research ($10 in / $2.50 cached / $40 out)
        OpenAiSpec {
            models: &["o3-deep-research"],
            effective_from: "2025-06-01T00:00:00Z",
            effective_until: None,
            input: "10",
            cache_read: Some("2.5"),
            output: "40",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // o4-mini ($1.10 in / $0.275 cached / $4.40 out; exact priority $2 / $0.50 / $8)
        OpenAiSpec {
            models: &["o4-mini", "o4-mini-2025-04-16"],
            effective_from: "2025-04-01T00:00:00Z",
            effective_until: None,
            input: "1.1",
            cache_read: Some("0.275"),
            output: "4.4",
            long_context: None,
            priority: OpenAiPriority::Exact("2", Some("0.5"), "8"),
            discounts: OpenAiDiscountTiers::FlexAndBatch,
        },
        // o4-mini-deep-research ($2 in / $0.50 cached / $8 out)
        OpenAiSpec {
            models: &["o4-mini-deep-research"],
            effective_from: "2025-06-01T00:00:00Z",
            effective_until: None,
            input: "2",
            cache_read: Some("0.5"),
            output: "8",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // GPT-4.1 ($2 in / $0.50 cached / $8 out; 1.75x priority)
        OpenAiSpec {
            models: &["gpt-4.1", "gpt-4.1-2025-04-14"],
            effective_from: "2025-04-01T00:00:00Z",
            effective_until: None,
            input: "2",
            cache_read: Some("0.5"),
            output: "8",
            long_context: None,
            priority: OpenAiPriority::Multiplier("1.75"),
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // GPT-4.1 mini ($0.40 in / $0.10 cached / $1.60 out; 1.75x priority)
        OpenAiSpec {
            models: &["gpt-4.1-mini", "gpt-4.1-mini-2025-04-14"],
            effective_from: "2025-04-01T00:00:00Z",
            effective_until: None,
            input: "0.4",
            cache_read: Some("0.1"),
            output: "1.6",
            long_context: None,
            priority: OpenAiPriority::Multiplier("1.75"),
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // GPT-4.1 nano ($0.10 in / $0.025 cached / $0.40 out; 2x priority)
        OpenAiSpec {
            models: &["gpt-4.1-nano", "gpt-4.1-nano-2025-04-14"],
            effective_from: "2025-04-01T00:00:00Z",
            effective_until: None,
            input: "0.1",
            cache_read: Some("0.025"),
            output: "0.4",
            long_context: None,
            priority: OpenAiPriority::Multiplier("2"),
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // GPT-4o ($2.50 in / $1.25 cached / $10 out; 1.7x priority)
        OpenAiSpec {
            models: &["gpt-4o", "gpt-4o-2024-08-06", "gpt-4o-2024-11-20"],
            effective_from: "2024-08-01T00:00:00Z",
            effective_until: None,
            input: "2.5",
            cache_read: Some("1.25"),
            output: "10",
            long_context: None,
            priority: OpenAiPriority::Multiplier("1.7"),
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // GPT-4o mini ($0.15 in / $0.075 cached / $0.60 out; exact priority $0.25 / $0.125 / $1)
        OpenAiSpec {
            models: &["gpt-4o-mini", "gpt-4o-mini-2024-07-18"],
            effective_from: "2024-07-01T00:00:00Z",
            effective_until: None,
            input: "0.15",
            cache_read: Some("0.075"),
            output: "0.6",
            long_context: None,
            priority: OpenAiPriority::Exact("0.25", Some("0.125"), "1"),
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
        // GPT-4o 2024-05-13 ($5 in / no cache discount / $15 out)
        OpenAiSpec {
            models: &["gpt-4o-2024-05-13"],
            effective_from: "2024-05-01T00:00:00Z",
            effective_until: None,
            input: "5",
            cache_read: None,
            output: "15",
            long_context: None,
            priority: OpenAiPriority::None,
            discounts: OpenAiDiscountTiers::BatchOnly,
        },
    ];

    // --- Google Gemini / Antigravity (USD per 1M tokens) ---
    let gemini_specs = [
        // Gemini 2.0 Flash ($0.10 in / $0.025 cached [75% discount] / $0.40 out)
        GeminiSpec {
            models: &["gemini-2.0-flash", "gemini-2.0-flash-001"],
            effective_from: "2025-02-01T00:00:00Z",
            effective_until: None,
            input: "0.1",
            cache_read: Some("0.025"),
            output: "0.4",
            long_context: None,
            tiers: GeminiTiers::StandardOnly,
        },
        // Gemini 2.0 Flash Lite ($0.075 in / no cache discount / $0.30 out)
        GeminiSpec {
            models: &["gemini-2.0-flash-lite", "gemini-2.0-flash-lite-001"],
            effective_from: "2025-02-01T00:00:00Z",
            effective_until: None,
            input: "0.075",
            cache_read: None,
            output: "0.3",
            long_context: None,
            tiers: GeminiTiers::StandardOnly,
        },
        // Gemini 2.5 Pro ($1.25 in / $0.125 cached / $10 out <=200K; $2.50 / $0.25 / $15 >200K)
        GeminiSpec {
            models: &[
                "gemini-2.5-pro",
                "gemini-2.5-pro-preview-06-05",
                "gemini-2.5-pro-preview-05-06",
                "gemini-2.5-pro-preview-03-25",
                "gemini-2.5-pro-exp-03-25",
            ],
            effective_from: "2025-03-25T00:00:00Z",
            effective_until: None,
            input: "1.25",
            cache_read: Some("0.125"),
            output: "10",
            long_context: Some(("2.5", Some("0.25"), "15")),
            tiers: GeminiTiers::All,
        },
        // Gemini 2.5 Flash ($0.30 in / $0.03 cached / $2.50 out)
        GeminiSpec {
            models: &[
                "gemini-2.5-flash",
                "gemini-2.5-flash-preview-09-2025",
                "gemini-2.5-flash-preview-05-20",
                "gemini-2.5-flash-preview-04-17",
            ],
            effective_from: "2025-04-17T00:00:00Z",
            effective_until: None,
            input: "0.3",
            cache_read: Some("0.03"),
            output: "2.5",
            long_context: None,
            tiers: GeminiTiers::All,
        },
        // Gemini 2.5 Flash Lite ($0.10 in / $0.01 cached / $0.40 out)
        GeminiSpec {
            models: &[
                "gemini-2.5-flash-lite",
                "gemini-2.5-flash-lite-preview-06-17",
                "gemini-2.5-flash-lite-preview-09-2025",
            ],
            effective_from: "2025-06-01T00:00:00Z",
            effective_until: None,
            input: "0.1",
            cache_read: Some("0.01"),
            output: "0.4",
            long_context: None,
            tiers: GeminiTiers::All,
        },
        // Gemini 3 / 3.1 Pro ($2 in / $0.20 cached / $12 out <=200K; $4 / $0.40 / $18 >200K)
        GeminiSpec {
            models: &[
                "gemini-3-pro",
                "gemini-3-pro-preview",
                "gemini-3.1-pro",
                "gemini-3.1-pro-preview",
                "gemini-3.1-pro-preview-customtools",
            ],
            effective_from: "2025-11-01T00:00:00Z",
            effective_until: None,
            input: "2",
            cache_read: Some("0.2"),
            output: "12",
            long_context: Some(("4", Some("0.4"), "18")),
            tiers: GeminiTiers::All,
        },
        // Gemini 3 Flash ($0.50 in / $0.05 cached / $3 out)
        GeminiSpec {
            models: &["gemini-3-flash", "gemini-3-flash-preview"],
            effective_from: "2025-11-01T00:00:00Z",
            effective_until: None,
            input: "0.5",
            cache_read: Some("0.05"),
            output: "3",
            long_context: None,
            tiers: GeminiTiers::All,
        },
        // Gemini 3.1 Flash Lite ($0.25 in / $0.025 cached / $1.50 out)
        GeminiSpec {
            models: &["gemini-3.1-flash-lite", "gemini-3.1-flash-lite-preview"],
            effective_from: "2026-03-01T00:00:00Z",
            effective_until: None,
            input: "0.25",
            cache_read: Some("0.025"),
            output: "1.5",
            long_context: None,
            tiers: GeminiTiers::All,
        },
        // Gemini 3.5 Flash ($1.50 in / $0.15 cached / $9 out)
        GeminiSpec {
            models: &["gemini-3.5-flash"],
            effective_from: "2026-05-01T00:00:00Z",
            effective_until: None,
            input: "1.5",
            cache_read: Some("0.15"),
            output: "9",
            long_context: None,
            tiers: GeminiTiers::All,
        },
        // Gemini 3.5 Flash Lite ($0.30 in / $0.03 cached / $2.50 out)
        GeminiSpec {
            models: &["gemini-3.5-flash-lite"],
            effective_from: "2026-07-01T00:00:00Z",
            effective_until: None,
            input: "0.3",
            cache_read: Some("0.03"),
            output: "2.5",
            long_context: None,
            tiers: GeminiTiers::All,
        },
        // Gemini 3.6 / 3.7 / 3.8 Flash intro (2026-01-01..2027-01-01; $0.75 / $0.075 / $3.75)
        GeminiSpec {
            models: &["gemini-3.8-flash", "gemini-3.7-flash", "gemini-3.6-flash"],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: Some("2027-01-01T00:00:00Z"),
            input: "0.75",
            cache_read: Some("0.075"),
            output: "3.75",
            long_context: None,
            tiers: GeminiTiers::All,
        },
        // Gemini 3.6 / 3.7 / 3.8 Flash standard (2027-01-01+; $1.50 / $0.15 / $7.50)
        GeminiSpec {
            models: &["gemini-3.8-flash", "gemini-3.7-flash", "gemini-3.6-flash"],
            effective_from: "2027-01-01T00:00:00Z",
            effective_until: None,
            input: "1.5",
            cache_read: Some("0.15"),
            output: "7.5",
            long_context: None,
            tiers: GeminiTiers::All,
        },
        // Gemini 4 Carbon & Argon intro (2026-01-01..2026-12-01; $2 / $0.10 / $10)
        GeminiSpec {
            models: &[
                "gemini-4-carbon",
                "gemini-4-carbon-low",
                "gemini-4-carbon-medium",
                "gemini-4-carbon-high",
                "gemini-4-carbon-xhigh",
                "gemini-4-argon",
                "gemini-4-argon-low",
                "gemini-4-argon-medium",
                "gemini-4-argon-high",
                "gemini-4-argon-xhigh",
            ],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: Some("2026-12-01T00:00:00Z"),
            input: "2",
            cache_read: Some("0.1"),
            output: "10",
            long_context: None,
            tiers: GeminiTiers::StandardAndPriority,
        },
        // Gemini 4 Carbon & Argon standard (2026-12-01+; $4 / $0.20 / $20)
        GeminiSpec {
            models: &[
                "gemini-4-carbon",
                "gemini-4-carbon-low",
                "gemini-4-carbon-medium",
                "gemini-4-carbon-high",
                "gemini-4-carbon-xhigh",
                "gemini-4-argon",
                "gemini-4-argon-low",
                "gemini-4-argon-medium",
                "gemini-4-argon-high",
                "gemini-4-argon-xhigh",
            ],
            effective_from: "2026-12-01T00:00:00Z",
            effective_until: None,
            input: "4",
            cache_read: Some("0.2"),
            output: "20",
            long_context: None,
            tiers: GeminiTiers::StandardAndPriority,
        },
        // Gemini 4 Neon ($3 in / $0.15 cached / $15 out)
        GeminiSpec {
            models: &[
                "gemini-4-neon",
                "gemini-4-neon-low",
                "gemini-4-neon-medium",
                "gemini-4-neon-high",
                "gemini-4-neon-xhigh",
            ],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "3",
            cache_read: Some("0.15"),
            output: "15",
            long_context: None,
            tiers: GeminiTiers::StandardAndPriority,
        },
        // Gemini 4 Hydrogen ($1.50 in / $0.075 cached / $7.50 out)
        GeminiSpec {
            models: &[
                "gemini-4-hydrogen",
                "gemini-4-hydrogen-low",
                "gemini-4-hydrogen-medium",
                "gemini-4-hydrogen-high",
                "gemini-4-hydrogen-xhigh",
            ],
            effective_from: "2026-01-01T00:00:00Z",
            effective_until: None,
            input: "1.5",
            cache_read: Some("0.075"),
            output: "7.5",
            long_context: None,
            tiers: GeminiTiers::StandardAndPriority,
        },
    ];
    let capacity = anthropic_specs.iter().map(anthropic_row_count).sum::<usize>()
        + openai_specs.iter().map(openai_row_count).sum::<usize>()
        + gemini_specs.iter().map(gemini_row_count).sum::<usize>();
    let mut rows = Vec::with_capacity(capacity);
    for spec in anthropic_specs {
        push_anthropic(&mut rows, spec);
    }
    for spec in openai_specs {
        push_openai(&mut rows, spec);
    }
    for spec in gemini_specs {
        push_gemini(&mut rows, spec);
    }
    debug_assert_eq!(rows.len(), capacity);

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
        assert!(!is_table_stale(Some("2026-12-12".parse().unwrap())));
        assert!(!is_table_stale(Some("2027-03-12".parse().unwrap())));
        assert!(is_table_stale(Some("2027-03-13".parse().unwrap())));
    }

    #[test]
    fn builtin_table_prices_2026_claude_openai_and_gemini_models_exactly() {
        let table = builtin_price_table();
        let date: Timestamp = "2026-11-01T00:00:00Z".parse().unwrap();

        // Claude Haiku 5.5: <=100K ($0.10 in / $0.01 read / $0.50 out) vs >100K ($0.50 / $0.05 / $2.50).
        let haiku_key = PriceKey {
            provider: Name::new("anthropic"),
            channel: Name::new("api"),
            model: Name::new("claude-haiku-5-5"),
            tier: Name::new("standard"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let short_haiku = TokenMeasures {
            uncached_input: Some(50_000),
            cache_read: Some(50_000),
            cache_write_5m: Some(0),
            cache_write_1h: Some(0),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let p_short = price_component(table, haiku_key, Some(date), &short_haiku).unwrap();
        assert_eq!(p_short.unmatched, None);
        assert_eq!(p_short.tokens.known_amount.to_string(), "0.0105"); // $0.005 + $0.0005 + $0.005

        let long_haiku = TokenMeasures {
            uncached_input: Some(100_001),
            cache_read: Some(0),
            cache_write_5m: Some(0),
            cache_write_1h: Some(0),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let p_long = price_component(table, haiku_key, Some(date), &long_haiku).unwrap();
        assert_eq!(p_long.unmatched, None);
        assert_eq!(p_long.tokens.known_amount.to_string(), "0.0750005"); // $0.0500005 + $0.025

        // Claude Opus 5.5 ($4 in / $0.20 read / $5 5m write / $20 out).
        let opus55 = PriceKey { model: Name::new("claude-opus-5-5"), ..haiku_key };
        let opus_usage = TokenMeasures {
            uncached_input: Some(100_000),
            cache_read: Some(1_000_000),
            cache_write_5m: Some(100_000),
            cache_write_1h: Some(0),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let p_opus = price_component(table, opus55, Some(date), &opus_usage).unwrap();
        assert_eq!(p_opus.tokens.known_amount.to_string(), "1.3"); // $0.4 + $0.2 + $0.5 + $0.2

        // Claude Fable 5.2 ($8 in / $0.20 read / $40 out).
        let fable52 = PriceKey { model: Name::new("claude-fable-5-2"), ..haiku_key };
        let fable_usage = TokenMeasures {
            uncached_input: Some(100_000),
            cache_read: Some(1_000_000),
            cache_write_5m: Some(0),
            cache_write_1h: Some(0),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let p_fable = price_component(table, fable52, Some(date), &fable_usage).unwrap();
        assert_eq!(p_fable.tokens.known_amount.to_string(), "1.4"); // $0.8 + $0.2 + $0.4

        // GPT-6.2 Astra ($8 in / $0.40 cached / $40 out <=272K; 2x/1.5x >272K) & codex-auto-review.
        let astra_key = PriceKey {
            provider: Name::new("openai"),
            channel: Name::new("api"),
            model: Name::new("gpt-6.2-astra"),
            tier: Name::new("standard"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let codex_short = TokenMeasures {
            uncached_input: Some(100_000),
            cache_read: Some(100_000),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let p_astra = price_component(table, astra_key, Some(date), &codex_short).unwrap();
        assert_eq!(p_astra.tokens.known_amount.to_string(), "1.24"); // $0.8 + $0.04 + $0.4

        let review_key = PriceKey { model: Name::new("codex-auto-review"), ..astra_key };
        let p_review = price_component(table, review_key, Some(date), &codex_short).unwrap();
        assert_eq!(p_review.tokens.known_amount.to_string(), "0.034"); // $0.02 + $0.002 + $0.012

        // Gemini 4 Neon & Hydrogen ($3/$0.15/$15 and $1.50/$0.075/$7.50).
        let neon_key = PriceKey {
            provider: Name::new("google"),
            channel: Name::new("api"),
            model: Name::new("gemini-4-neon-high"),
            tier: Name::new("standard"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let p_neon = price_component(table, neon_key, Some(date), &codex_short).unwrap();
        assert_eq!(p_neon.tokens.known_amount.to_string(), "0.465"); // $0.3 + $0.015 + $0.15

        let hydro_key = PriceKey { model: Name::new("gemini-4-hydrogen-xhigh"), ..neon_key };
        let p_hydro = price_component(table, hydro_key, Some(date), &codex_short).unwrap();
        assert_eq!(p_hydro.tokens.known_amount.to_string(), "0.2325"); // $0.15 + $0.0075 + $0.075
    }

    #[test]
    fn builtin_table_handles_real_world_geo_tiers_long_context_and_default_write_ttl() {
        use crate::accounting::pricing::request::price_request;
        use crate::accounting::pricing::totals::CostTotals;
        use crate::ledger::entities::{
            ModelBasis, ModelName, Pricing, PricingContext, ServiceTier, TierBasis,
        };
        use crate::ledger::identity::{IdPrefix, IdentityKey, KeyComponent};
        use crate::ledger::reconcile::{
            LatestRevision, ObservationRole, OwnerEvidence, ReconcileInput, RequestObservation,
            reconcile,
        };
        use crate::sources::evidence::{EvidenceRef, SourceTable};

        let table = builtin_price_table();
        let date: Timestamp = "2026-09-01T00:00:00Z".parse().unwrap();

        // A3: Claude inference_geo = "not_available" matches standard global rates.
        let na_key = PriceKey {
            provider: Name::new("anthropic"),
            channel: Name::new("api"),
            model: Name::new("claude-sonnet-4-6"),
            tier: Name::new("standard"),
            speed: Name::new("standard"),
            geography: Name::new("not_available"),
        };
        // A4: Claude Sonnet 4.6 stays flat $3/$15 across >200K input (no long-context surcharge).
        let sonnet_46_usage = TokenMeasures {
            uncached_input: Some(250_000),
            cache_read: Some(0),
            cache_write_5m: Some(0),
            cache_write_1h: Some(0),
            output: Some(1_000),
            ..TokenMeasures::default()
        };
        let s46 = price_component(table, na_key, Some(date), &sonnet_46_usage).unwrap();
        assert_eq!(s46.unmatched, None);
        assert_eq!(s46.tokens.known_amount.to_string(), "0.765"); // $0.75 + $0.015

        // A3 & A4: Codex service_tier = "default" and "fast", plus GPT-5.4 <=272K and >272K.
        let gpt54_default = PriceKey {
            provider: Name::new("openai"),
            channel: Name::new("api"),
            model: Name::new("gpt-5.4"),
            tier: Name::new("default"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let short_usage = TokenMeasures {
            uncached_input: Some(100_000),
            cache_read: Some(100_000),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let g54_short = price_component(table, gpt54_default, Some(date), &short_usage).unwrap();
        assert_eq!(g54_short.unmatched, None);
        assert_eq!(g54_short.tokens.known_amount.to_string(), "0.425"); // $0.25 + $0.025 + $0.15

        let long_usage = TokenMeasures {
            uncached_input: Some(300_000),
            cache_read: Some(0),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let g54_long = price_component(table, gpt54_default, Some(date), &long_usage).unwrap();
        assert_eq!(g54_long.unmatched, None);
        assert_eq!(g54_long.tokens.known_amount.to_string(), "1.725"); // $1.50 + $0.225

        let gpt54_fast = PriceKey { tier: Name::new("fast"), ..gpt54_default };
        let g54_fast = price_component(table, gpt54_fast, Some(date), &short_usage).unwrap();
        assert_eq!(g54_fast.unmatched, None);
        assert_eq!(g54_fast.tokens.known_amount.to_string(), "0.85"); // 2x priority/fast

        // A4: Gemini 2.5 Pro 90% cache-read discount ($0.125 <=200K, $0.25 >200K).
        let gem_key = PriceKey {
            provider: Name::new("google"),
            channel: Name::new("api"),
            model: Name::new("gemini-2.5-pro"),
            tier: Name::new("standard"),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let gem_usage = TokenMeasures {
            uncached_input: Some(0),
            cache_read: Some(1_000_000),
            output: Some(0),
            ..TokenMeasures::default()
        };
        let gem = price_component(table, gem_key, Some(date), &gem_usage).unwrap();
        assert_eq!(gem.tokens.known_amount.to_string(), "0.25"); // >200K: $0.25/M

        // A10: Fully populated PricingContext with nonzero cache_write_unspecified records
        // "cache_write_lifetime" in ModelPrice::assumed and counts as default-assumed.
        let source_table = SourceTable::from_ordered(vec![
            IdentityKey::new(IdPrefix::Source, "test-src", vec![KeyComponent::text("src")])
                .derive_id()
                .unwrap(),
        ]);
        let mut obs = RequestObservation::new(EvidenceRef { source: 0, offset: 0, length: 1 });
        obs.timestamp = Some(date.into());
        obs.owner = OwnerEvidence::None;
        obs.model =
            Some(ModelName { name: Name::new("claude-sonnet-4-6"), basis: ModelBasis::Served });
        obs.pricing = Some(Pricing::new(PricingContext {
            provider: Some(Name::new("anthropic")),
            billing_channel: Some(Name::new("api")),
            service_tier: Some(ServiceTier {
                name: Name::new("standard"),
                basis: TierBasis::Request,
            }),
            speed: Some(Name::new("standard")),
            inference_geo: Some(Name::new("global")),
            conflicted: false,
        }));
        obs.usage = Some(
            TokenMeasures {
                uncached_input: Some(1_000),
                cache_read: Some(0),
                cache_write_unspecified: Some(2_000),
                output: Some(500),
                ..TokenMeasures::default()
            }
            .into(),
        );
        obs.role = ObservationRole::Original;
        let ledger = reconcile(
            ReconcileInput { source_table, requests: vec![obs], ..ReconcileInput::default() },
            &LatestRevision,
        )
        .expect("reconciles");
        let req = ledger.requests.values().next().expect("one request");
        let priced =
            price_request(req, table, default_pricing_policy(Agent::Claude), None).unwrap();
        assert_eq!(priced.models.len(), 1);
        assert_eq!(priced.models[0].assumed, vec!["cache_write_lifetime"]);
        let mut totals = CostTotals::default();
        totals.add(&priced).unwrap();
        assert_eq!(totals.priced_requests, 0);
        assert_eq!(totals.default_assumed_requests, 1);
    }

    #[test]
    fn anthropic_2026_12_refresh_transitions_fast_residency_and_legacy_models() {
        use crate::accounting::pricing::table::UnpricedReason;

        let table = builtin_price_table();
        let key = |model: &str, speed: &str, geo: &str| PriceKey {
            provider: Name::new("anthropic"),
            channel: Name::new("api"),
            model: Name::new(model),
            tier: Name::new("standard"),
            speed: Name::new(speed),
            geography: Name::new(geo),
        };
        let std_usage = TokenMeasures {
            uncached_input: Some(1_000_000),
            cache_read: Some(1_000_000),
            cache_write_5m: Some(0),
            cache_write_1h: Some(0),
            output: Some(1_000_000),
            ..TokenMeasures::default()
        };

        // Sonnet 5.5 cache read transition: $0.20 on 2026-10-06 -> $0.10 on 2026-10-07.
        let before_cut: Timestamp = "2026-10-06T23:59:59Z".parse().unwrap();
        let on_cut: Timestamp = "2026-10-07T00:00:00Z".parse().unwrap();
        let s55_before = price_component(
            table,
            key("claude-sonnet-5-5", "standard", "global"),
            Some(before_cut),
            &std_usage,
        )
        .unwrap();
        let s55_after = price_component(
            table,
            key("claude-sonnet-5-5", "standard", "global"),
            Some(on_cut),
            &std_usage,
        )
        .unwrap();
        assert_eq!(s55_before.tokens.known_amount.to_string(), "12.2"); // $2 + $0.20 + $10
        assert_eq!(s55_after.tokens.known_amount.to_string(), "12.1"); // $2 + $0.10 + $10
        // Sonnet 5 stays at $0.20 cache read on 2026-10-07.
        let s5 = price_component(
            table,
            key("claude-sonnet-5", "standard", "global"),
            Some(on_cut),
            &std_usage,
        )
        .unwrap();
        assert_eq!(s5.tokens.known_amount.to_string(), "12.2");

        // 2x fast mode on Opus 5.5, Opus 5, Opus 4.8, Fable 5.2, Mythos 5.2.
        let nov: Timestamp = "2026-11-01T00:00:00Z".parse().unwrap();
        for (model, expected) in [
            ("claude-opus-5-5", "48.4"),   // 2x ($4 + $0.2 + $20)
            ("claude-opus-5", "61"),       // 2x ($5 + $0.5 + $25)
            ("claude-opus-4-8", "61"),     // 2x ($5 + $0.5 + $25)
            ("claude-fable-5-2", "96.4"),  // 2x ($8 + $0.2 + $40)
            ("claude-mythos-5-2", "96.4"), // 2x ($8 + $0.2 + $40)
        ] {
            let p = price_component(table, key(model, "fast", "global"), Some(nov), &std_usage)
                .unwrap();
            assert_eq!(p.unmatched, None, "model {model} fast");
            assert_eq!(p.tokens.known_amount.to_string(), expected, "model {model} fast");
        }

        // Opus 4.7: flat 1M, 6x fast mode, US residency 1.1x.
        let opus47_fast =
            price_component(table, key("claude-opus-4-7", "fast", "global"), Some(nov), &std_usage)
                .unwrap();
        assert_eq!(opus47_fast.tokens.known_amount.to_string(), "183"); // 6x ($5 + $0.5 + $25)
        let opus47_us =
            price_component(table, key("claude-opus-4-7", "standard", "us"), Some(nov), &std_usage)
                .unwrap();
        assert_eq!(opus47_us.tokens.known_amount.to_string(), "33.55"); // 1.1x $30.50

        // Mythos 5 & 5.1 standard rates and no fast mode.
        let mythos5 = price_component(
            table,
            key("claude-mythos-5", "standard", "global"),
            Some(nov),
            &std_usage,
        )
        .unwrap();
        assert_eq!(mythos5.tokens.known_amount.to_string(), "61"); // $10 + $1 + $50
        let mythos51 = price_component(
            table,
            key("claude-mythos-5-1", "standard", "global"),
            Some(nov),
            &std_usage,
        )
        .unwrap();
        assert_eq!(mythos51.tokens.known_amount.to_string(), "60.25"); // $10 + $0.25 + $50
        let mythos5_fast =
            price_component(table, key("claude-mythos-5", "fast", "global"), Some(nov), &std_usage)
                .unwrap();
        assert_eq!(mythos5_fast.unmatched, Some(UnpricedReason::NoMatchingRate));

        // Opus 4.5 has NO fast mode and NO US residency surcharge.
        let opus45_fast =
            price_component(table, key("claude-opus-4-5", "fast", "global"), Some(nov), &std_usage)
                .unwrap();
        assert_eq!(opus45_fast.unmatched, Some(UnpricedReason::NoMatchingRate));
        let opus45_us =
            price_component(table, key("claude-opus-4-5", "standard", "us"), Some(nov), &std_usage)
                .unwrap();
        assert_eq!(opus45_us.unmatched, Some(UnpricedReason::NoMatchingRate));

        // Opus 4.6 & Sonnet 4.6 historical >200K beta tier (2026-03-01) vs flat (2026-03-13).
        let beta_date: Timestamp = "2026-03-01T00:00:00Z".parse().unwrap();
        let flat_date: Timestamp = "2026-03-13T00:00:00Z".parse().unwrap();
        let over_200k = TokenMeasures {
            uncached_input: Some(250_000),
            cache_read: Some(0),
            cache_write_5m: Some(0),
            cache_write_1h: Some(0),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let o46_beta = price_component(
            table,
            key("claude-opus-4-6", "standard", "global"),
            Some(beta_date),
            &over_200k,
        )
        .unwrap();
        assert_eq!(o46_beta.tokens.known_amount.to_string(), "2.875"); // 0.25*$10 + 0.01*$37.5
        let o46_flat = price_component(
            table,
            key("claude-opus-4-6", "standard", "global"),
            Some(flat_date),
            &over_200k,
        )
        .unwrap();
        assert_eq!(o46_flat.tokens.known_amount.to_string(), "1.5"); // 0.25*$5 + 0.01*$25
        let s46_beta = price_component(
            table,
            key("claude-sonnet-4-6", "standard", "global"),
            Some(beta_date),
            &over_200k,
        )
        .unwrap();
        assert_eq!(s46_beta.tokens.known_amount.to_string(), "1.725"); // 0.25*$6 + 0.01*$22.5
        let s46_flat = price_component(
            table,
            key("claude-sonnet-4-6", "standard", "global"),
            Some(flat_date),
            &over_200k,
        )
        .unwrap();
        assert_eq!(s46_flat.tokens.known_amount.to_string(), "0.9"); // 0.25*$3 + 0.01*$15

        // Claude 3 Haiku ($0.25 in / $0.03 read / $0.30 5m write / $0.50 1h write / $1.25 out).
        let haiku3_usage = TokenMeasures {
            uncached_input: Some(1_000_000),
            cache_read: Some(1_000_000),
            cache_write_5m: Some(1_000_000),
            cache_write_1h: Some(1_000_000),
            output: Some(1_000_000),
            ..TokenMeasures::default()
        };
        let haiku3 = price_component(
            table,
            key("claude-3-haiku-20240307", "standard", "global"),
            Some(nov),
            &haiku3_usage,
        )
        .unwrap();
        assert_eq!(haiku3.tokens.known_amount.to_string(), "2.33"); // $0.25+$0.03+$0.30+$0.50+$1.25
        let opus3 = price_component(
            table,
            key("claude-3-opus-20240229", "standard", "global"),
            Some(nov),
            &std_usage,
        )
        .unwrap();
        assert_eq!(opus3.tokens.known_amount.to_string(), "91.5"); // $15 + $1.5 + $75
    }

    #[test]
    fn openai_2026_12_refresh_tiers_cuts_long_context_pro_and_snapshots() {
        use crate::accounting::pricing::table::UnpricedReason;

        let table = builtin_price_table();
        let key = |model: &str, tier: &str| PriceKey {
            provider: Name::new("openai"),
            channel: Name::new("api"),
            model: Name::new(model),
            tier: Name::new(tier),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let unit = TokenMeasures {
            uncached_input: Some(1_000_000),
            cache_read: Some(1_000_000),
            output: Some(1_000_000),
            ..TokenMeasures::default()
        };
        let nov: Timestamp = "2026-11-01T00:00:00Z".parse().unwrap();

        // Non-2x priority rates (and matching `fast` alias).
        for (model, expected) in [
            ("gpt-5-mini", "4.095"), // 1.8x ($0.25 + $0.025 + $2) = $0.45 + $0.045 + $3.60
            ("o3", "18.375"),        // 1.75x ($2 + $0.5 + $8) = $3.50 + $0.875 + $14.00
            ("o4-mini", "10.5"),     // exact $2 + $0.50 + $8
            ("gpt-4.1", "18.375"),   // 1.75x ($2 + $0.5 + $8)
            ("gpt-4.1-mini", "3.675"), // 1.75x ($0.4 + $0.1 + $1.6) = $0.70 + $0.175 + $2.80
            ("gpt-4o", "23.375"),    // 1.7x ($2.5 + $1.25 + $10) = $4.25 + $2.125 + $17.00
            ("gpt-4o-mini", "1.375"), // exact $0.25 + $0.125 + $1.00
        ] {
            for tier in ["priority", "fast"] {
                let p = price_component(table, key(model, tier), Some(nov), &unit).unwrap();
                assert_eq!(p.unmatched, None, "{model} {tier}");
                assert_eq!(p.tokens.known_amount.to_string(), expected, "{model} {tier}");
            }
        }

        // gpt-5-nano and gpt-5.4-nano reject priority.
        for model in ["gpt-5-nano", "gpt-5.4-nano"] {
            let p = price_component(table, key(model, "priority"), Some(nov), &unit).unwrap();
            assert_eq!(p.unmatched, Some(UnpricedReason::NoMatchingRate), "{model}");
        }

        // o3 historical price cut: $10/$2.50/$40 on 2025-05-01 -> $2/$0.50/$8 on 2025-06-10.
        let may_2025: Timestamp = "2025-05-01T00:00:00Z".parse().unwrap();
        let jun_2025: Timestamp = "2025-06-10T00:00:00Z".parse().unwrap();
        let o3_old = price_component(table, key("o3", "standard"), Some(may_2025), &unit).unwrap();
        assert_eq!(o3_old.tokens.known_amount.to_string(), "52.5"); // $10 + $2.5 + $40
        let o3_old_prio =
            price_component(table, key("o3", "priority"), Some(may_2025), &unit).unwrap();
        assert_eq!(o3_old_prio.unmatched, Some(UnpricedReason::NoMatchingRate));
        let o3_new = price_component(table, key("o3", "standard"), Some(jun_2025), &unit).unwrap();
        assert_eq!(o3_new.tokens.known_amount.to_string(), "10.5"); // $2 + $0.5 + $8

        // >272K long-context bands on gpt-5.6-luna, gpt-6.1-terra, gpt-6-luna.
        let long_usage = TokenMeasures {
            uncached_input: Some(300_000),
            cache_read: Some(100_000),
            output: Some(100_000),
            ..TokenMeasures::default()
        };
        for (model, expected) in [
            ("gpt-5.6-luna", "0.304"), // 0.3*$0.4 + 0.1*$0.04 + 0.1*$1.8
            ("gpt-6.1-terra", "1.36"), // 0.3*$2 + 0.1*$0.1 + 0.1*$7.5
            ("gpt-6-luna", "0.137"),   // 0.3*$0.2 + 0.1*$0.02 + 0.1*$0.75
        ] {
            let p = price_component(table, key(model, "standard"), Some(nov), &long_usage).unwrap();
            assert_eq!(p.tokens.known_amount.to_string(), expected, "{model}");
        }

        // Batch tier (0.5x) and BatchOnly rejecting flex.
        let batch_41 = price_component(table, key("gpt-4.1", "batch"), Some(nov), &unit).unwrap();
        assert_eq!(batch_41.tokens.known_amount.to_string(), "5.25"); // 0.5x ($2 + $0.5 + $8)
        let flex_41 = price_component(table, key("gpt-4.1", "flex"), Some(nov), &unit).unwrap();
        assert_eq!(flex_41.unmatched, Some(UnpricedReason::NoMatchingRate));

        // gpt-5.4-mini and gpt-5.4-pro (no cache_read rate: Some(0) prices cleanly, >0 is unpriced).
        let mini54 =
            price_component(table, key("gpt-5.4-mini", "standard"), Some(nov), &unit).unwrap();
        assert_eq!(mini54.tokens.known_amount.to_string(), "5.325"); // $0.75 + $0.075 + $4.50
        let pro_zero_cache = TokenMeasures {
            uncached_input: Some(100_000),
            cache_read: Some(0),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let pro54 =
            price_component(table, key("gpt-5.4-pro", "standard"), Some(nov), &pro_zero_cache)
                .unwrap();
        assert_eq!(pro54.unmatched, None);
        assert_eq!(pro54.tokens.known_amount.to_string(), "4.8"); // $3 + $1.8
        assert_eq!(pro54.tokens.unpriced_tokens, 0);
        assert!(pro54.tokens.unknown_usage.is_empty());
        let pro_nonzero_cache = TokenMeasures {
            uncached_input: Some(100_000),
            cache_read: Some(500),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let pro54_cached =
            price_component(table, key("gpt-5.4-pro", "standard"), Some(nov), &pro_nonzero_cache)
                .unwrap();
        assert_eq!(pro54_cached.tokens.unpriced_tokens, 500);

        // Dated snapshot alias.
        let sol62 = price_component(
            table,
            key("gpt-6.2-sol-2026-11-17", "standard"),
            Some(nov),
            &TokenMeasures {
                uncached_input: Some(100_000),
                cache_read: Some(100_000),
                output: Some(10_000),
                ..TokenMeasures::default()
            },
        )
        .unwrap();
        assert_eq!(sol62.tokens.known_amount.to_string(), "0.31"); // $0.2 + $0.01 + $0.1
    }

    #[test]
    fn gemini_2026_12_refresh_transitions_tiers_and_2_0_models() {
        use crate::accounting::pricing::table::UnpricedReason;

        let table = builtin_price_table();
        let key = |model: &str, tier: &str| PriceKey {
            provider: Name::new("google"),
            channel: Name::new("api"),
            model: Name::new(model),
            tier: Name::new(tier),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let unit = TokenMeasures {
            uncached_input: Some(1_000_000),
            cache_read: Some(1_000_000),
            output: Some(1_000_000),
            ..TokenMeasures::default()
        };

        // Gemini 4 Carbon & Argon intro-to-std transition on 2026-12-01.
        let nov30: Timestamp = "2026-11-30T23:59:59Z".parse().unwrap();
        let dec01: Timestamp = "2026-12-01T00:00:00Z".parse().unwrap();
        for model in ["gemini-4-carbon", "gemini-4-argon-high"] {
            let intro = price_component(table, key(model, "standard"), Some(nov30), &unit).unwrap();
            assert_eq!(intro.tokens.known_amount.to_string(), "12.1", "{model} intro");
            let std = price_component(table, key(model, "standard"), Some(dec01), &unit).unwrap();
            assert_eq!(std.tokens.known_amount.to_string(), "24.2", "{model} std");
            // StandardAndPriority supports priority (1.8x) but not flex/batch.
            let prio = price_component(table, key(model, "priority"), Some(dec01), &unit).unwrap();
            assert_eq!(prio.tokens.known_amount.to_string(), "43.56", "{model} prio");
            let flex = price_component(table, key(model, "flex"), Some(dec01), &unit).unwrap();
            assert_eq!(flex.unmatched, Some(UnpricedReason::NoMatchingRate), "{model} flex");
        }

        // Gemini 3.8 Flash intro-to-std transition on 2027-01-01 + priority/flex/batch tiers.
        let dec31: Timestamp = "2026-12-31T23:59:59Z".parse().unwrap();
        let jan01: Timestamp = "2027-01-01T00:00:00Z".parse().unwrap();
        let f38_intro =
            price_component(table, key("gemini-3.8-flash", "standard"), Some(dec31), &unit)
                .unwrap();
        assert_eq!(f38_intro.tokens.known_amount.to_string(), "4.575"); // $0.75 + $0.075 + $3.75
        let f38_std =
            price_component(table, key("gemini-3.8-flash", "standard"), Some(jan01), &unit)
                .unwrap();
        assert_eq!(f38_std.tokens.known_amount.to_string(), "9.15"); // $1.50 + $0.15 + $7.50
        let f38_prio =
            price_component(table, key("gemini-3.8-flash", "priority"), Some(jan01), &unit)
                .unwrap();
        assert_eq!(f38_prio.tokens.known_amount.to_string(), "16.47"); // 1.8x $9.15
        for tier in ["flex", "batch"] {
            let p =
                price_component(table, key("gemini-3.8-flash", tier), Some(jan01), &unit).unwrap();
            assert_eq!(p.tokens.known_amount.to_string(), "4.575", "3.8-flash {tier}");
        }

        // Gemini 3.5 Flash Lite, 3.1 Flash Lite, 3.1 Pro customtools.
        let f35_lite =
            price_component(table, key("gemini-3.5-flash-lite", "standard"), Some(dec01), &unit)
                .unwrap();
        assert_eq!(f35_lite.tokens.known_amount.to_string(), "2.83"); // $0.30 + $0.03 + $2.50
        let f31_lite =
            price_component(table, key("gemini-3.1-flash-lite", "standard"), Some(dec01), &unit)
                .unwrap();
        assert_eq!(f31_lite.tokens.known_amount.to_string(), "1.775"); // $0.25 + $0.025 + $1.50
        let p31_ct = price_component(
            table,
            key("gemini-3.1-pro-preview-customtools", "standard"),
            Some(dec01),
            &TokenMeasures {
                uncached_input: Some(100_000),
                cache_read: Some(0),
                output: Some(10_000),
                ..TokenMeasures::default()
            },
        )
        .unwrap();
        assert_eq!(p31_ct.tokens.known_amount.to_string(), "0.32"); // $0.20 + $0.12

        // Gemini 2.0 Flash 75% cache discount ($0.025) & Gemini 2.0 Flash Lite (no caching).
        let f20 = price_component(table, key("gemini-2.0-flash", "standard"), Some(dec01), &unit)
            .unwrap();
        assert_eq!(f20.tokens.known_amount.to_string(), "0.525"); // $0.10 + $0.025 + $0.40
        let f20_lite_zero = price_component(
            table,
            key("gemini-2.0-flash-lite", "standard"),
            Some(dec01),
            &TokenMeasures {
                uncached_input: Some(1_000_000),
                cache_read: Some(0),
                output: Some(1_000_000),
                ..TokenMeasures::default()
            },
        )
        .unwrap();
        assert_eq!(f20_lite_zero.tokens.known_amount.to_string(), "0.375"); // $0.075 + $0.30
        assert_eq!(f20_lite_zero.tokens.unpriced_tokens, 0);
        let f20_lite_cached =
            price_component(table, key("gemini-2.0-flash-lite", "standard"), Some(dec01), &unit)
                .unwrap();
        assert_eq!(f20_lite_cached.tokens.unpriced_tokens, 1_000_000);
    }

    #[test]
    fn builtin_rows_have_contiguous_effective_dates_and_open_ended_base_bands() {
        use std::collections::BTreeMap;

        let mut groups: BTreeMap<(PriceKey, Option<u64>), Vec<PriceRow>> = BTreeMap::new();
        for row in builtin_rows() {
            groups.entry((row.key, row.input_over)).or_default().push(row);
        }
        assert!(!groups.is_empty());
        for ((key, input_over), mut group) in groups {
            group.sort_by_key(|row| row.effective_from);
            for pair in group.windows(2) {
                assert_eq!(
                    pair[0].effective_until,
                    Some(pair[1].effective_from),
                    "date gap or overlap in {key:?} band {input_over:?}",
                );
            }
            if input_over.is_none() {
                assert_eq!(
                    group.last().expect("non-empty group").effective_until,
                    None,
                    "base band for {key:?} must remain open-ended",
                );
            }
        }
    }

    #[test]
    fn builtin_table_prices_gpt_6_3_astra_standard_long_context_and_fast() {
        let table = builtin_price_table();
        let date: Timestamp = "2026-12-20T00:00:00Z".parse().unwrap();
        let key = |model: &str, tier: &str| PriceKey {
            provider: Name::new("openai"),
            channel: Name::new("api"),
            model: Name::new(model),
            tier: Name::new(tier),
            speed: Name::new("standard"),
            geography: Name::new("global"),
        };
        let short = TokenMeasures {
            uncached_input: Some(100_000),
            cache_read: Some(100_000),
            output: Some(10_000),
            ..TokenMeasures::default()
        };
        let long = TokenMeasures {
            uncached_input: Some(300_000),
            cache_read: Some(100_000),
            output: Some(100_000),
            ..TokenMeasures::default()
        };

        // Standard <=272K: 0.1*$8 + 0.1*$0.40 + 0.01*$40 = $1.24
        let std_short =
            price_component(table, key("gpt-6.3-astra", "standard"), Some(date), &short).unwrap();
        assert_eq!(std_short.unmatched, None);
        assert_eq!(std_short.tokens.known_amount.to_string(), "1.24");

        // Standard >272K: 0.3*$16 + 0.1*$0.80 + 0.1*$60 = $4.80 + $0.08 + $6.00 = $10.88
        let std_long =
            price_component(table, key("gpt-6.3-astra", "standard"), Some(date), &long).unwrap();
        assert_eq!(std_long.unmatched, None);
        assert_eq!(std_long.tokens.known_amount.to_string(), "10.88");

        // Priority and fast tiers (2x): $2.48 short, $21.76 long
        for tier in ["priority", "fast"] {
            let p_short =
                price_component(table, key("gpt-6.3-astra", tier), Some(date), &short).unwrap();
            assert_eq!(p_short.tokens.known_amount.to_string(), "2.48", "{tier} short");
            let p_long =
                price_component(table, key("gpt-6.3-astra", tier), Some(date), &long).unwrap();
            assert_eq!(p_long.tokens.known_amount.to_string(), "21.76", "{tier} long");
        }

        // Explicit `gpt-6.3-astra-fast` model name (2x rates)
        let explicit_short =
            price_component(table, key("gpt-6.3-astra-fast", "standard"), Some(date), &short)
                .unwrap();
        assert_eq!(explicit_short.tokens.known_amount.to_string(), "2.48");
        let explicit_long =
            price_component(table, key("gpt-6.3-astra-fast", "standard"), Some(date), &long)
                .unwrap();
        assert_eq!(explicit_long.tokens.known_amount.to_string(), "21.76");
    }
}
