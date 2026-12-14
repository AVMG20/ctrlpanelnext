use app::billing::Credits;
use app::billing::pricing::{
    self, AddonChoice, OptionChoice, PricingError, SECONDS_PER_MONTH, amount_due, prorated_cost,
};
use app::models::{
    Addon, AddonDisplay, AddonOffer, AddonResource, Limits, OfferedAddon, Product, ProductOption, ProductOptionValue,
};
use laravel::model::{Joined, create};
use laravel::testing::prelude::*;

const HOUR: i64 = 60 * 60;

#[laravel::test]
fn credits_format_without_trailing_zeros() {
    assert_eq!(Credits::from_units(12_345).formatted(), "12.345");
    assert_eq!(Credits::from_units(4_500).formatted(), "4.5");
    assert_eq!(Credits::from_units(4_050).formatted(), "4.05");
    assert_eq!(Credits::from_units(55).formatted(), "0.055");
    assert_eq!(Credits::from_units(6).formatted(), "0.006");
    assert_eq!(Credits::from_units(-1_500).formatted(), "-1.5");
    assert_eq!(Credits::from_units(-20).formatted(), "-0.02");
    assert_eq!(Credits::from_credits(4).formatted(), "4");
    assert_eq!(Credits::from_credits(1_000).formatted(), "1000");
    assert_eq!(Credits::ZERO.formatted(), "0");
}

#[laravel::test]
fn credits_serialize_as_integer_units() {
    assert_eq!(serde_json::to_value(Credits::from_units(1_250)).unwrap(), json!(1250));
}

#[laravel::test]
fn a_full_month_costs_exactly_the_monthly_price() {
    let monthly = Credits::from_units(4_999);

    assert_eq!(prorated_cost(monthly, SECONDS_PER_MONTH), monthly);
    assert_eq!(prorated_cost(monthly, 0), Credits::ZERO);
    assert_eq!(prorated_cost(monthly, -HOUR), Credits::ZERO);
}

#[laravel::test]
fn prorated_cost_rounds_down() {
    // 4 credits over 730 hours is 5.479... units per hour...
    assert_eq!(prorated_cost(Credits::from_credits(4), HOUR), Credits::from_units(5));
    assert_eq!(
        prorated_cost(Credits::from_credits(4), 2 * HOUR),
        Credits::from_units(10)
    );
    assert_eq!(
        prorated_cost(Credits::from_credits(4), 3 * HOUR),
        Credits::from_units(16)
    );
}

#[laravel::test]
fn hourly_settlements_never_drift() {
    let monthly = Credits::from_units(7_777);
    let mut charged = Credits::ZERO;

    for hour in 1..=730 {
        let due = amount_due(monthly, hour * HOUR, charged);
        assert!(!due.is_negative());
        charged += due;
        assert_eq!(charged, prorated_cost(monthly, hour * HOUR));
    }

    assert_eq!(charged, monthly);
}

#[laravel::test]
fn uneven_settlement_intervals_charge_the_same_total() {
    let monthly = Credits::from_credits(16);
    let mut charged = Credits::ZERO;

    for elapsed in [37, 3_601, 7_300, 86_400, 86_401, 1_000_000, SECONDS_PER_MONTH] {
        charged += amount_due(monthly, elapsed, charged);
    }

    assert_eq!(charged, monthly);
}

#[laravel::test]
fn nothing_is_due_once_a_period_is_paid() {
    let monthly = Credits::from_credits(8);

    assert_eq!(amount_due(monthly, HOUR, monthly), Credits::ZERO);
}

#[laravel::test]
fn large_prices_do_not_overflow() {
    let monthly = Credits::from_units(i64::MAX / 2);

    assert_eq!(prorated_cost(monthly, SECONDS_PER_MONTH), monthly);
}

#[laravel::test]
async fn a_product_without_choices_costs_its_base_price(_app: Application) -> laravel::Result<()> {
    let product = product().await?;

    let quote = pricing::quote(&product, &[], &[]).unwrap();

    assert_eq!(quote.monthly, Credits::from_credits(8));
    assert_eq!(quote.hourly, Credits::from_units(10));
    assert_eq!(quote.setup_fee, Credits::from_credits(1));
    assert_eq!(quote.limits, product.limits);
    assert!(quote.configuration.options.is_empty());

    Ok(())
}

#[laravel::test]
async fn options_and_addons_add_to_the_price_and_limits(_app: Application) -> laravel::Result<()> {
    let product = product().await?;
    let software =
        create!(ProductOption::factory() { product: &product, name: "Server software", env_key: "TYPE" }).await?;
    let forge = create!(ProductOptionValue::factory() {
        product_option: &software,
        label: "Forge",
        value: "FORGE",
        price_per_month: Credits::from_units(1_500),
    })
    .await?;
    let ports = addon(AddonResource::Ports, 1, 2_000, 4).await?;
    let backups = addon(AddonResource::Backups, 1, 500, 10).await?;

    let quote = pricing::quote(
        &product,
        &[OptionChoice {
            option: &software,
            value: &forge,
        }],
        &[
            AddonChoice {
                addon: &ports,
                quantity: 2,
            },
            AddonChoice {
                addon: &backups,
                quantity: 3,
            },
        ],
    )
    .unwrap();

    assert_eq!(quote.monthly, Credits::from_units(8_000 + 1_500 + 2 * 2_000 + 3 * 500));
    assert_eq!(quote.limits.port_limit, 2 + 2);
    assert_eq!(quote.limits.backup_limit, 1 + 3);
    assert_eq!(quote.limits.memory_mb, product.limits.memory_mb);
    assert_eq!(
        quote.configuration.environment().get("TYPE").map(String::as_str),
        Some("FORGE")
    );
    assert_eq!(quote.configuration.addons.len(), 2);

    Ok(())
}

#[laravel::test]
async fn addons_with_zero_quantity_are_ignored(_app: Application) -> laravel::Result<()> {
    let product = product().await?;
    let port = addon(AddonResource::Ports, 1, 750, 5).await?;

    let quote = pricing::quote(
        &product,
        &[],
        &[AddonChoice {
            addon: &port,
            quantity: 0,
        }],
    )
    .unwrap();

    assert_eq!(quote.monthly, product.price_per_month);
    assert!(quote.configuration.addons.is_empty());

    Ok(())
}

#[laravel::test]
async fn addon_quantities_are_capped(_app: Application) -> laravel::Result<()> {
    let product = product().await?;
    let port = addon(AddonResource::Ports, 1, 750, 2).await?;

    let error = pricing::quote(
        &product,
        &[],
        &[AddonChoice {
            addon: &port,
            quantity: 3,
        }],
    )
    .unwrap_err();

    assert_eq!(
        error,
        PricingError::TooManyAddons {
            addon: port.name.clone(),
            max: 2
        }
    );

    Ok(())
}

#[laravel::test]
async fn inactive_addons_cannot_be_bought(_app: Application) -> laravel::Result<()> {
    let product = product().await?;
    let port = offered(create!(Addon::factory() { is_active: false }).await?, quantity_terms());

    let error = pricing::quote(
        &product,
        &[],
        &[AddonChoice {
            addon: &port,
            quantity: 1,
        }],
    )
    .unwrap_err();

    assert_eq!(
        error,
        PricingError::AddonUnavailable {
            addon: port.name.clone()
        }
    );

    Ok(())
}

#[laravel::test]
async fn a_toggle_addon_sells_one_unit_at_the_products_price(_app: Application) -> laravel::Result<()> {
    let product = product().await?;
    let addon = addon(AddonResource::Ports, 1, 750, 5).await?;
    let toggle = offered(
        addon.model,
        AddonOffer {
            display: AddonDisplay::Toggle,
            max_quantity: Some(5),
            price_per_month: Some(Credits::from_units(250)),
        },
    );

    let quote = pricing::quote(
        &product,
        &[],
        &[AddonChoice {
            addon: &toggle,
            quantity: 1,
        }],
    )
    .unwrap();
    let error = pricing::quote(
        &product,
        &[],
        &[AddonChoice {
            addon: &toggle,
            quantity: 2,
        }],
    )
    .unwrap_err();

    assert_eq!(quote.monthly, Credits::from_units(8_000 + 250));
    assert_eq!(quote.configuration.addons[0].price_per_month, Credits::from_units(250));
    assert_eq!(quote.limits.port_limit, 2 + 1);
    assert_eq!(
        error,
        PricingError::TooManyAddons {
            addon: toggle.name.clone(),
            max: 1
        }
    );

    Ok(())
}

#[laravel::test]
async fn a_products_maximum_overrides_the_addons(_app: Application) -> laravel::Result<()> {
    let product = product().await?;
    let backups = addon(AddonResource::Backups, 1, 500, 10).await?;
    let capped = offered(
        backups.model,
        AddonOffer {
            max_quantity: Some(3),
            ..quantity_terms()
        },
    );

    let quote = |quantity| {
        pricing::quote(
            &product,
            &[],
            &[AddonChoice {
                addon: &capped,
                quantity,
            }],
        )
    };

    assert!(quote(3).is_ok());
    assert_eq!(
        quote(4).unwrap_err(),
        PricingError::TooManyAddons {
            addon: capped.name.clone(),
            max: 3
        }
    );

    Ok(())
}

#[laravel::test]
async fn options_of_another_product_are_rejected(_app: Application) -> laravel::Result<()> {
    let product = product().await?;
    let option = ProductOption::factory().create().await?;
    let value = create!(ProductOptionValue::factory() { product_option: &option }).await?;

    let error = pricing::quote(
        &product,
        &[OptionChoice {
            option: &option,
            value: &value,
        }],
        &[],
    )
    .unwrap_err();

    assert_eq!(error, PricingError::ForeignOption);

    Ok(())
}

#[laravel::test]
async fn options_the_product_doesnt_sell_are_rejected(_app: Application) -> laravel::Result<()> {
    let product = product().await?;
    let software = create!(ProductOption::factory() { product: &product, name: "Software" }).await?;
    let unsold = create!(ProductOptionValue::factory() { product_option: &software, is_offered: false }).await?;
    let seed = create!(ProductOption::factory() { product: &product, name: "Seed", is_offered: false }).await?;
    let random = create!(ProductOptionValue::factory() { product_option: &seed }).await?;

    for (option, value) in [(&software, &unsold), (&seed, &random)] {
        assert_eq!(
            pricing::quote(&product, &[OptionChoice { option, value }], &[]).unwrap_err(),
            PricingError::NotSold {
                option: option.name.clone()
            }
        );
    }

    Ok(())
}

async fn product() -> laravel::Result<Product> {
    create!(Product::factory() {
        limits: (Limits {
            memory_mb: 4096,
            cpu_percent: 200,
            disk_mb: 25_600,
            swap_mb: 0,
            port_limit: 2,
            backup_limit: 1,
            database_limit: None,
        }),
        price_per_month: Credits::from_credits(8),
        setup_fee: Credits::from_credits(1),
    })
    .await
}

async fn addon(resource: AddonResource, amount: u32, price: i64, max_quantity: u32) -> laravel::Result<OfferedAddon> {
    let addon = create!(Addon::factory() {
        resource,
        amount,
        price_per_month: Credits::from_units(price),
        max_quantity,
    })
    .await?;

    Ok(offered(addon, quantity_terms()))
}

fn offered(addon: Addon, join: AddonOffer) -> OfferedAddon {
    Joined { model: addon, join }
}

fn quantity_terms() -> AddonOffer {
    AddonOffer {
        display: AddonDisplay::Quantity,
        max_quantity: None,
        price_per_month: None,
    }
}
