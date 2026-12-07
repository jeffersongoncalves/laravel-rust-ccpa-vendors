![Laravel Rust CCPA Vendors](banners/laravel-rust-ccpa-vendors.png)

# Laravel Rust CCPA Vendors

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-ccpa-vendors?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-ccpa-vendors/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-ccpa-vendors/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-ccpa-vendors/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-ccpa-vendors?style=flat-square)](LICENSE.md)

A register of the service providers, contractors and third parties you disclose personal information to, for the California Consumer Privacy Act (CCPA/CPRA), for [Laravel for Rust](https://laravel.com/rust).

Rust port of [jeffersongoncalves/laravel-ccpa-vendors](https://github.com/jeffersongoncalves/laravel-ccpa-vendors).

Every disclosure needs a written contract with the terms the law sets for the recipient's role (Cal. Civ. Code §1798.100(d); CCPA Regulations §§7050, 7051 and 7053). For each vendor you record:

- its **role**: service provider (§1798.140(ag)), contractor (§1798.140(j)) or third party (§1798.140(ai));
- the **business purpose** the contract limits the use to;
- a **risk tier**, which sets how often the vendor must be reviewed;
- the **contract**: when it was signed and when it expires, plus the checklist of terms its role requires;
- when the relationship **ended**, and whether the data was deleted or returned.

Each vendor then tells you what it still owes.

> This package gives you tooling. It does not make you compliant on its own. Your contracts need legal review.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-ccpa-vendors = { git = "https://github.com/jeffersongoncalves/laravel-rust-ccpa-vendors" }
```

```rust
use laravel_rust_ccpa_vendors::CcpaVendorsServiceProvider;

.with_providers(|providers| {
    providers.add(CcpaVendorsServiceProvider::default());
})
```

The provider registers the `ccpa_vendors` migration and the `ccpa:vendors` command.

## Configuration

The checklists and the review intervals live in `VendorsConfig`:

```rust
use laravel_rust_ccpa_vendors::{CcpaVendorsServiceProvider, VendorsConfig};

providers.add(CcpaVendorsServiceProvider(VendorsConfig {
    third_party_checklist: vec![("limited_purposes".into(), "Limited to the specified purposes".into())],
    ..VendorsConfig::default()
}));
```

Defaults:

- **service providers** (Regulations §7051(a)): no sale or sharing, the specific business purpose, purpose limitation, no combining, CCPA compliance with the same protection, reasonable steps, notice if unable to comply, stop and remediate, subcontractors bound by the same terms, cooperation with consumer requests;
- **contractors**: the service provider terms plus the certification of §1798.140(j)(1)(B);
- **third parties** (Regulations §7053): limited purposes, same protection, reasonable steps, notice if unable to comply, stop and remediate.

Reviews are due every 12 months for high risk, 24 for medium and 36 for low.

## Usage

```rust
use std::collections::BTreeMap;
use laravel::db::Json;
use laravel::model::create;
use laravel_rust_ccpa_vendors::{Vendor, VendorRisk, VendorRole};

let mut shipping = create!(Vendor {
    name: "ShipFast",
    role: VendorRole::ServiceProvider,
    business_purpose: "Deliver orders",
    data_categories: Json(vec!["name".to_owned(), "address".to_owned()]),
    risk: VendorRisk::High,
    dpa_signed_at: "2026-01-10".parse::<laravel::time::civil::Date>()?,
    dpa_checklist: Json(BTreeMap::from([("no_sale_or_sharing".to_owned(), true)])),
})
.await?;

shipping.issues();                  // [VendorIssue::AgreementIncomplete]
shipping.missing_checklist_items(); // ["specified_purpose", "purpose_limitation", ...]
shipping.next_review_at();          // reviewed_at (or created_at) + interval for its risk
shipping.mark_reviewed().await?;

shipping.terminate().await?;        // contract ended
shipping.confirm_data_returned().await?;

Vendor::active().await?;            // not terminated, by name
VendorRole::Contractor.checklist(); // the terms a contractor's contract needs
```

### Issues

| Issue | When |
|---|---|
| `agreement_missing` | no signed contract (every role needs one) |
| `agreement_expired` | `dpa_expires_at` has passed |
| `agreement_incomplete` | the contract misses a term its role requires |
| `review_due` | the last review is older than the interval for its risk tier |
| `data_return_pending` | the vendor was terminated and the data deletion or return is not confirmed |

After `terminate()`, only `data_return_pending` applies. `VendorIssue::description()` gives the text.

## Report

```bash
cargo run -- ccpa:vendors             # every vendor, its next review and its issues
cargo run -- ccpa:vendors --issues    # only those with issues
cargo run -- ccpa:vendors --json
```

`report(only_issues)` returns the same rows in code.

Differences from the PHP package: the table name is fixed (`ccpa_vendors`), and the checklists and review intervals are set in code instead of a config file.

## Testing

```bash
cargo test
```

On Windows, run the database tests in Docker (`rust:1`); SQLite paths on `D:\` trip the test database.

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
