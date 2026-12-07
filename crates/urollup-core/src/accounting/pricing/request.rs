//! Apply explicit default policies to recorded request context without changing evidence.

use jiff::Timestamp;

use super::table::{PriceKey, PriceTable, UnpricedReason};
use super::{ComponentPrice, PricingError, TokenPrice, TokenRates, price_component, price_tokens};
use crate::ledger::entities::{CompactTimestamp, Pricing, PricingContext, Request, TierBasis};
use crate::ledger::names::Name;
use crate::ledger::tokens::TokenMeasures;

/// Caller-selected documented defaults. Their use is recorded on every estimate.
/// These describe a list-price valuation, never proof of the user's billing channel.
#[derive(Clone, Copy, Debug)]
pub struct PricingDefaults {
    /// Provider used when the log records none.
    pub provider: Name,
    /// Valuation channel used when the log records none.
    pub channel: Name,
    /// Default service tier.
    pub tier: Name,
    /// Default inference speed.
    pub speed: Name,
    /// Default inference geography.
    pub geography: Name,
}

/// One request's model-specific estimate. Model components are never charged again
/// through the parent request total.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelPrice {
    /// Exact recorded model; no placeholder substitution or prefix matching.
    pub model: Option<Name>,
    /// Dimensions resolved from the explicit valuation policy, not native evidence.
    pub assumed: Vec<&'static str>,
    /// Matched cost and coverage for this model's disjoint usage.
    pub price: ComponentPrice,
}

/// Request valuation retains missing usage and supports an explicit counterfactual date.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestPrice {
    /// True when no original usage revision was recorded; not a zero-cost request.
    pub missing_usage: bool,
    /// Individual model estimates, with separate currencies and coverage.
    pub models: Vec<ModelPrice>,
}

/// Price one request, using its date unless the caller explicitly selects a price date.
/// The caller remains responsible for selection/ownership and labeling the date policy.
pub fn price_request(
    request: &Request,
    table: &PriceTable,
    defaults: PricingDefaults,
    price_date: Option<Timestamp>,
) -> Result<RequestPrice, PricingError> {
    let Some(selected) = &request.usage else {
        return Ok(RequestPrice { missing_usage: true, models: Vec::new() });
    };
    let date =
        price_date.or_else(|| request.last_seen.or(request.first_seen).map(CompactTimestamp::get));
    let context = request.pricing.map(Pricing::context).cloned().unwrap_or_default();
    let price = |model, usage| price_model(table, defaults, &context, date, model, usage);
    let models = if selected.revision.model_usage.is_empty() {
        vec![price(request.model.as_ref().map(|model| model.name), selected.revision.usage.into())?]
    } else {
        selected
            .revision
            .model_usage
            .iter()
            .map(|component| {
                price(component.model.as_ref().map(|model| model.name), component.usage.into())
            })
            .collect::<Result<Vec<_>, _>>()?
    };
    Ok(RequestPrice { missing_usage: false, models })
}

fn price_model(
    table: &PriceTable,
    defaults: PricingDefaults,
    context: &PricingContext,
    date: Option<Timestamp>,
    model: Option<Name>,
    usage: TokenMeasures,
) -> Result<ModelPrice, PricingError> {
    let model_name = match (context.conflicted, model) {
        (false, Some(name)) => name,
        (conflicted, _) => {
            return Ok(ModelPrice {
                model,
                assumed: Vec::new(),
                price: ComponentPrice {
                    currency: None,
                    tokens: price_tokens(&usage, &TokenRates::default())?,
                    unmatched: Some(if conflicted {
                        UnpricedReason::ConflictingContext
                    } else {
                        UnpricedReason::MissingModel
                    }),
                    assumed_cache_write_lifetime: false,
                },
            });
        }
    };
    // Claude Code emits `<synthetic>` placeholder messages with zero billed tokens.
    // Treat explicitly zero-token `<synthetic>` records (including complete zero
    // cache-write counts) as priced ($0) without fabricating a currency or rate, while
    // leaving any nonzero or partially reported `<synthetic>` record unpriced.
    let zero_cache_writes = usage.cache_write_unspecified == Some(0)
        || (usage.cache_write_5m == Some(0) && usage.cache_write_1h == Some(0));
    if model_name.as_str() == "<synthetic>"
        && usage.uncached_input == Some(0)
        && usage.cache_read == Some(0)
        && zero_cache_writes
        && usage.output == Some(0)
        && usage.total() == Ok(Some(0))
        && usage.reasoning.unwrap_or(0) == 0
    {
        return Ok(ModelPrice {
            model,
            assumed: Vec::new(),
            price: ComponentPrice {
                currency: None,
                tokens: TokenPrice::default(),
                unmatched: None,
                assumed_cache_write_lifetime: false,
            },
        });
    }
    let mut assumed = Vec::new();
    let provider = context.provider.unwrap_or_else(|| {
        assumed.push("provider");
        defaults.provider
    });
    let channel = context.billing_channel.unwrap_or_else(|| {
        assumed.push("billing_channel");
        defaults.channel
    });
    let tier = if let Some(tier) = context.service_tier {
        if tier.basis == TierBasis::ThreadSetting {
            assumed.push("service_tier");
        }
        tier.name
    } else {
        assumed.push("service_tier");
        defaults.tier
    };
    let speed = context.speed.unwrap_or_else(|| {
        assumed.push("speed");
        defaults.speed
    });
    let geography = context.inference_geo.unwrap_or_else(|| {
        assumed.push("inference_geo");
        defaults.geography
    });
    let key = PriceKey { provider, channel, tier, speed, geography, model: model_name };
    let price = price_component(table, key, date, &usage)?;
    if price.assumed_cache_write_lifetime {
        assumed.push("cache_write_lifetime");
    }
    Ok(ModelPrice { model, assumed, price })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounting::pricing::builtin::{builtin_price_table, default_pricing_policy};
    use crate::accounting::pricing::table::UnpricedReason;
    use crate::accounting::pricing::totals::CostTotals;
    use crate::ledger::entities::{ModelBasis, ModelName};
    use crate::ledger::identity::{IdPrefix, IdentityKey, KeyComponent};
    use crate::ledger::reconcile::{
        LatestRevision, ObservationRole, OwnerEvidence, ReconcileInput, RequestObservation,
        reconcile,
    };
    use crate::selection::Agent;
    use crate::sources::evidence::{EvidenceRef, SourceTable};

    fn single_request(model: &str, usage: TokenMeasures) -> Request {
        let source_table = SourceTable::from_ordered(vec![
            IdentityKey::new(IdPrefix::Source, "test-src", vec![KeyComponent::text("src")])
                .derive_id()
                .unwrap(),
        ]);
        let mut obs = RequestObservation::new(EvidenceRef { source: 0, offset: 0, length: 1 });
        obs.timestamp = Some("2026-11-01T00:00:00Z".parse::<Timestamp>().unwrap().into());
        obs.owner = OwnerEvidence::None;
        obs.model = Some(ModelName { name: Name::new(model), basis: ModelBasis::Served });
        obs.usage = Some(usage.into());
        obs.role = ObservationRole::Original;
        let ledger = reconcile(
            ReconcileInput { source_table, requests: vec![obs], ..ReconcileInput::default() },
            &LatestRevision,
        )
        .expect("reconciles");
        ledger.requests.values().next().expect("one request").clone()
    }

    #[test]
    fn zero_token_synthetic_placeholder_is_cleanly_priced_without_fabricating_currency() {
        let table = builtin_price_table();
        let req = single_request(
            "<synthetic>",
            TokenMeasures {
                uncached_input: Some(0),
                cache_read: Some(0),
                cache_write_5m: Some(0),
                cache_write_1h: Some(0),
                output: Some(0),
                ..TokenMeasures::default()
            },
        );
        let priced =
            price_request(&req, table, default_pricing_policy(Agent::Claude), None).unwrap();
        assert!(!priced.missing_usage);
        assert_eq!(priced.models.len(), 1);
        assert_eq!(priced.models[0].price.unmatched, None);
        assert_eq!(priced.models[0].price.currency, None);
        let mut totals = CostTotals::default();
        totals.add(&priced).unwrap();
        assert_eq!(totals.priced_requests, 1);
        assert_eq!(totals.unpriced_requests, 0);
        assert!(totals.known_amounts.is_empty());
    }

    #[test]
    fn nonzero_synthetic_record_remains_unpriced() {
        let table = builtin_price_table();
        let req = single_request(
            "<synthetic>",
            TokenMeasures {
                uncached_input: Some(100),
                cache_read: Some(0),
                output: Some(10),
                ..TokenMeasures::default()
            },
        );
        let priced =
            price_request(&req, table, default_pricing_policy(Agent::Claude), None).unwrap();
        assert_eq!(priced.models[0].price.unmatched, Some(UnpricedReason::NoMatchingRate));
        let mut totals = CostTotals::default();
        totals.add(&priced).unwrap();
        assert_eq!(totals.unpriced_requests, 1);
        assert_eq!(totals.unpriced_tokens, 110);
    }

    #[test]
    fn synthetic_record_with_incomplete_cache_write_fields_remains_unpriced() {
        let table = builtin_price_table();
        for usage in [
            // Omitted cache-write counters cannot prove zero cache writes.
            TokenMeasures {
                uncached_input: Some(0),
                cache_read: Some(0),
                output: Some(0),
                ..TokenMeasures::default()
            },
            // Partial lifetime breakdown (5m present, 1h missing) remains incomplete.
            TokenMeasures {
                uncached_input: Some(0),
                cache_read: Some(0),
                cache_write_5m: Some(0),
                output: Some(0),
                ..TokenMeasures::default()
            },
        ] {
            let req = single_request("<synthetic>", usage);
            let priced =
                price_request(&req, table, default_pricing_policy(Agent::Claude), None).unwrap();
            assert_eq!(priced.models[0].price.unmatched, Some(UnpricedReason::NoMatchingRate));
        }
    }
}
