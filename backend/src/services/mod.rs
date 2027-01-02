//! Application services facade.
//!
//! Cohesive domain-oriented service modules live under `services::*` and are
//! re-exported here so callers can import either from the specific module or
//! from `crate::services`.

pub mod activity;
pub mod budgets;
pub(crate) mod common;
pub mod defaults;
pub mod destinations;
pub mod history;
pub mod models;
pub mod paydays;
pub mod purchase_groups;
pub mod route_items;
pub mod settings;
pub mod spending;
pub mod transactions;

pub use activity::list_activity;
pub use defaults::{
    archive_template, create_template, list_templates, toggle_template_active, update_template,
};
pub use destinations::{
    archive_destination, create_destination, list_destinations, update_destination,
};
pub use paydays::{
    add_income, confirm_payday_currency, create_payday, delete_payday, ensure_upcoming_paydays,
    finish_payday, get_payday_detail, list_paydays, remove_income, reopen_payday,
    sync_defaults_to_payday, update_income_breakdown, update_payday,
};
pub use route_items::{
    add_route_item, decide_route_item, remove_route_item, reorder_items, set_item_done,
    toggle_item_done, update_route_item,
};
pub use settings::{
    add_holiday, clear_pay_override, get_settings, list_holidays, list_holidays_for_year,
    list_pay_overrides, remove_holiday, set_pay_override, update_settings,
};

pub(crate) use common::{ITEM_BY_ID, open_payday_cadence, row_to_item};
pub(crate) use route_items::apply_item_done_transition;
