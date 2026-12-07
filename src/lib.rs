//! CCPA/CPRA vendor register for Laravel for Rust: the service providers, contractors and third
//! parties you disclose personal information to, the contract terms each role requires (Cal. Civ.
//! Code §1798.100(d); CCPA Regulations §§7050, 7051 and 7053), periodic reviews and offboarding.
//! Each [`Vendor`] tells you what it still owes with [`Vendor::issues`].

use std::collections::BTreeMap;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::db::Json;
use laravel::foundation::ServiceProvider;
use laravel::model::{model, update};
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan, civil::Date};
use serde::{Deserialize, Serialize};

/// Package config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VendorsConfig {
    /// Terms the contract with a service provider must contain: `(key, term)`.
    pub service_provider_checklist: Vec<(String, String)>,
    /// Extra terms for contractors (on top of the service provider ones).
    pub contractor_checklist: Vec<(String, String)>,
    /// Terms the contract with a third party must contain.
    pub third_party_checklist: Vec<(String, String)>,
    /// Months between reviews, per risk tier.
    pub review_months: BTreeMap<VendorRisk, i64>,
}

fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(key, text)| ((*key).to_owned(), (*text).to_owned()))
        .collect()
}

impl Default for VendorsConfig {
    fn default() -> Self {
        Self {
            // Cal. Civ. Code §1798.100(d); CCPA Regulations §7051(a).
            service_provider_checklist: pairs(&[
                (
                    "no_sale_or_sharing",
                    "Prohibits selling or sharing the personal information",
                ),
                (
                    "specified_purpose",
                    "Identifies the specific business purpose of the processing",
                ),
                (
                    "purpose_limitation",
                    "Prohibits retaining, using or disclosing it for any other purpose or outside the direct relationship",
                ),
                (
                    "no_combining",
                    "Prohibits combining it with personal information from other sources, except as allowed",
                ),
                (
                    "same_protection",
                    "Requires CCPA compliance and the same level of privacy protection",
                ),
                (
                    "reasonable_steps",
                    "Lets you take reasonable steps to ensure its use is consistent with your obligations",
                ),
                (
                    "notify_if_unable",
                    "Requires notice if it can no longer meet its obligations",
                ),
                (
                    "stop_and_remediate",
                    "Lets you stop and remediate unauthorized use",
                ),
                (
                    "subcontractors",
                    "Requires notice of subcontractors bound by the same terms",
                ),
                (
                    "consumer_requests",
                    "Requires cooperation with consumer requests",
                ),
            ]),
            // §1798.140(j)(1)(B).
            contractor_checklist: pairs(&[(
                "certification",
                "Contractor certifies it understands and will comply with the restrictions",
            )]),
            // CCPA Regulations §7053.
            third_party_checklist: pairs(&[
                (
                    "limited_purposes",
                    "Limits the use to the specified purposes of the sale or sharing",
                ),
                (
                    "same_protection",
                    "Requires CCPA compliance and the same level of privacy protection",
                ),
                (
                    "reasonable_steps",
                    "Lets you take reasonable steps to ensure its use is consistent with your obligations",
                ),
                (
                    "notify_if_unable",
                    "Requires notice if it can no longer meet its obligations",
                ),
                (
                    "stop_and_remediate",
                    "Lets you stop and remediate unauthorized use",
                ),
            ]),
            review_months: BTreeMap::from([
                (VendorRisk::Low, 36),
                (VendorRisk::Medium, 24),
                (VendorRisk::High, 12),
            ]),
        }
    }
}

fn settings() -> VendorsConfig {
    laravel::config::config().section::<VendorsConfig>().clone()
}

/// Who receives the personal information.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VendorRole {
    /// Processes personal information on your behalf for a business purpose (§1798.140(ag)).
    ServiceProvider,
    /// Receives personal information for a business purpose under a written contract
    /// (§1798.140(j)).
    Contractor,
    /// Anyone else you sell or share personal information with (§1798.140(ai)).
    ThirdParty,
}

impl VendorRole {
    /// The contract terms this role requires: `(key, term)`.
    #[must_use]
    pub fn checklist(self) -> Vec<(String, String)> {
        let config = settings();
        match self {
            Self::ServiceProvider => config.service_provider_checklist,
            Self::Contractor => {
                let mut items = config.service_provider_checklist;
                items.extend(config.contractor_checklist);
                items
            }
            Self::ThirdParty => config.third_party_checklist,
        }
    }
}

/// Sets how often the vendor is reviewed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VendorRisk {
    Low,
    Medium,
    High,
}

/// A gap to fix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VendorIssue {
    AgreementMissing,
    AgreementExpired,
    AgreementIncomplete,
    ReviewDue,
    DataReturnPending,
}

impl VendorIssue {
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::AgreementMissing => "No signed contract",
            Self::AgreementExpired => "The contract has expired",
            Self::AgreementIncomplete => "The contract misses required terms",
            Self::ReviewDue => "Periodic review is due",
            Self::DataReturnPending => "Relationship ended, data deletion or return not confirmed",
        }
    }
}

/// Someone you disclose personal information to.
#[model(table = "ccpa_vendors")]
pub struct Vendor {
    pub id: i64,
    pub name: String,
    pub role: VendorRole,
    pub services: Option<String>,
    /// The specific purpose the contract limits the use to.
    pub business_purpose: Option<String>,
    pub data_categories: Option<Json<Vec<String>>>,
    #[default]
    pub risk: VendorRisk,
    pub dpa_signed_at: Option<Date>,
    pub dpa_expires_at: Option<Date>,
    /// Checklist key => ticked.
    pub dpa_checklist: Option<Json<BTreeMap<String, bool>>>,
    pub contact: Option<String>,
    pub reviewed_at: Option<Timestamp>,
    pub terminated_at: Option<Timestamp>,
    pub data_returned_at: Option<Timestamp>,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Vendor {
    /// Gaps to fix. An ended relationship only owes the confirmation that the data was deleted
    /// or returned.
    #[must_use]
    pub fn issues(&self) -> Vec<VendorIssue> {
        if self.terminated_at.is_some() {
            return if self.data_returned_at.is_none() {
                vec![VendorIssue::DataReturnPending]
            } else {
                vec![]
            };
        }
        let mut issues = vec![];
        match (self.dpa_signed_at, self.dpa_expires_at) {
            (None, _) => issues.push(VendorIssue::AgreementMissing),
            (Some(_), Some(expires)) if expires < laravel::time::today() => {
                issues.push(VendorIssue::AgreementExpired);
            }
            _ => {}
        }
        if self.dpa_signed_at.is_some() && !self.missing_checklist_items().is_empty() {
            issues.push(VendorIssue::AgreementIncomplete);
        }
        if self.next_review_at().is_past() {
            issues.push(VendorIssue::ReviewDue);
        }
        issues
    }

    /// Keys of the terms this role requires that are not ticked yet.
    #[must_use]
    pub fn missing_checklist_items(&self) -> Vec<String> {
        let ticked = self.dpa_checklist.as_ref().map(|json| &json.0);
        self.role
            .checklist()
            .into_iter()
            .map(|(key, _)| key)
            .filter(|key| ticked.and_then(|map| map.get(key)) != Some(&true))
            .collect()
    }

    /// Last review (or creation) plus the risk tier's interval.
    #[must_use]
    pub fn next_review_at(&self) -> Timestamp {
        let months = settings()
            .review_months
            .get(&self.risk)
            .copied()
            .unwrap_or(12);
        self.reviewed_at
            .unwrap_or(self.created_at)
            .plus(months.months())
    }

    /// Active (not terminated) vendors, by name.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn active() -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::terminated_at.is_null())
            .order_by(Self::name.asc())
            .get()
            .await
    }

    /// # Errors
    ///
    /// When the update fails.
    pub async fn mark_reviewed(&mut self) -> laravel::Result<()> {
        let this = self;
        update!(this {
            reviewed_at: laravel::now()
        })
        .await?;
        Ok(())
    }

    /// The contract ended.
    ///
    /// # Errors
    ///
    /// When the update fails.
    pub async fn terminate(&mut self) -> laravel::Result<()> {
        let this = self;
        update!(this {
            terminated_at: laravel::now()
        })
        .await?;
        Ok(())
    }

    /// # Errors
    ///
    /// When the update fails.
    pub async fn confirm_data_returned(&mut self) -> laravel::Result<()> {
        let this = self;
        update!(this {
            data_returned_at: laravel::now()
        })
        .await?;
        Ok(())
    }
}

/// One row of the `ccpa:vendors` report.
#[derive(Debug, Clone, Serialize)]
pub struct ReportRow {
    pub id: i64,
    pub name: String,
    pub role: VendorRole,
    pub risk: VendorRisk,
    pub next_review: Option<String>,
    pub issues: Vec<VendorIssue>,
}

/// Every vendor (or only those with issues), by name.
///
/// # Errors
///
/// When the query fails.
pub async fn report(only_issues: bool) -> laravel::Result<Vec<ReportRow>> {
    let vendors = Vendor::query().order_by(Vendor::name.asc()).get().await?;
    Ok(vendors
        .into_iter()
        .map(|vendor| ReportRow {
            next_review: vendor
                .terminated_at
                .is_none()
                .then(|| vendor.next_review_at().strftime("%Y-%m-%d").to_string()),
            issues: vendor.issues(),
            id: vendor.id,
            name: vendor.name,
            role: vendor.role,
            risk: vendor.risk,
        })
        .filter(|row| !only_issues || !row.issues.is_empty())
        .collect())
}

/// Registers the migration and `ccpa:vendors`. Pass a [`VendorsConfig`] to change the checklists
/// or review intervals.
#[derive(Default)]
pub struct CcpaVendorsServiceProvider(pub VendorsConfig);

impl ServiceProvider for CcpaVendorsServiceProvider {
    fn config(&self, config: &mut Config, _env: &Env) {
        config.set(self.0.clone());
    }

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.commands().add::<VendorsCommand>();
    }
}

/// `ccpa:vendors [--json] [--issues]`.
#[derive(clap::Parser)]
#[command(
    name = "ccpa:vendors",
    about = "List the service providers, contractors and third parties you disclose personal information to and what each one still owes"
)]
pub struct VendorsCommand {
    /// Output as JSON.
    #[arg(long)]
    json: bool,
    /// Only vendors with issues.
    #[arg(long)]
    issues: bool,
}

#[laravel::console::command]
impl VendorsCommand {
    async fn handle(self) -> laravel::Result<()> {
        let rows = report(self.issues).await?;
        if self.json {
            println!("{}", serde_json::to_string_pretty(&rows)?);
            return Ok(());
        }
        if rows.is_empty() {
            println!("No vendors to show.");
            return Ok(());
        }
        let mut with_issues = 0;
        for row in &rows {
            println!(
                "#{} {} ({:?}, {:?} risk) next review: {}",
                row.id,
                row.name,
                row.role,
                row.risk,
                row.next_review.as_deref().unwrap_or("-"),
            );
            for issue in &row.issues {
                println!("    - {}", issue.description());
            }
            with_issues += usize::from(!row.issues.is_empty());
        }
        if with_issues > 0 {
            println!("{with_issues} vendor(s) with issues.");
        }
        Ok(())
    }
}

laravel::db::migrations!(fn migrations = "database/migrations");
