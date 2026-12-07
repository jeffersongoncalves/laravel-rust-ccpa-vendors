use std::collections::BTreeMap;

use laravel::config::Env;
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use laravel_rust_ccpa_vendors::{
    CcpaVendorsServiceProvider, Vendor, VendorIssue, VendorRisk, VendorRole, VendorsConfig, report,
};

fn app() -> Application {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "testing"),
            ("DB_CONNECTION", "primary"),
            ("DATABASE_URL", "sqlite::memory:"),
        ]))
        .with_providers(|providers| {
            providers.add(CcpaVendorsServiceProvider(VendorsConfig {
                service_provider_checklist: vec![
                    ("no_sale_or_sharing".into(), "No sale".into()),
                    ("specified_purpose".into(), "Purpose".into()),
                ],
                ..VendorsConfig::default()
            }));
        })
        .refresh_database()
        .create()
}

#[test]
fn contractors_add_the_certification_to_the_service_provider_terms() {
    let defaults = VendorsConfig::default();
    assert_eq!(defaults.service_provider_checklist.len(), 10);
    assert_eq!(defaults.contractor_checklist[0].0, "certification");
    assert_eq!(defaults.third_party_checklist.len(), 5);
}

#[tokio::test]
async fn issues_follow_the_vendor_lifecycle() {
    app()
        .scope(async || {
            let ticked = |keys: &[&str]| {
                Json(
                    keys.iter()
                        .map(|key| ((*key).to_owned(), true))
                        .collect::<BTreeMap<_, _>>(),
                )
            };
            let mut shipping = create!(Vendor {
                name: "ShipFast",
                role: VendorRole::ServiceProvider,
                risk: VendorRisk::High,
                business_purpose: "Deliver orders",
                dpa_signed_at: "2026-01-10".parse::<laravel::time::civil::Date>()?,
                dpa_checklist: ticked(&["no_sale_or_sharing"]),
            })
            .await?;
            assert_eq!(
                shipping.missing_checklist_items(),
                vec!["specified_purpose"]
            );
            assert_eq!(shipping.issues(), vec![VendorIssue::AgreementIncomplete]);

            let contractor = create!(Vendor {
                name: "DevShop",
                role: VendorRole::Contractor,
                dpa_signed_at: "2026-01-10".parse::<laravel::time::civil::Date>()?,
                dpa_checklist: ticked(&["no_sale_or_sharing", "specified_purpose"]),
            })
            .await?;
            assert_eq!(
                contractor.missing_checklist_items(),
                vec!["certification"],
                "contractors also certify"
            );

            let ads = create!(Vendor {
                name: "AdNet",
                role: VendorRole::ThirdParty,
                created_at: laravel::now().minus(4.years()),
            })
            .await?;
            assert_eq!(ads.risk, VendorRisk::Medium, "database default");
            assert_eq!(
                ads.issues(),
                vec![VendorIssue::AgreementMissing, VendorIssue::ReviewDue],
                "third parties need a contract too"
            );
            assert_eq!(report(true).await?.len(), 3);

            shipping.terminate().await?;
            assert_eq!(shipping.issues(), vec![VendorIssue::DataReturnPending]);
            shipping.confirm_data_returned().await?;
            assert!(shipping.issues().is_empty());
            assert_eq!(
                Vendor::active()
                    .await?
                    .iter()
                    .map(|v| v.name.as_str())
                    .collect::<Vec<_>>(),
                vec!["AdNet", "DevShop"]
            );
            let rows = report(false).await?;
            assert!(
                rows[2].next_review.is_none(),
                "terminated vendors are not reviewed"
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
