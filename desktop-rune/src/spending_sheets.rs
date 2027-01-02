//! Category Management, Grouped Purchase, and Payment Method Picker modals for Desktop Rune.

use crate::{
    ExpenseRow, KinsenaTheme, Mode, State, WorkerEvent, amount_editor, api, format_money, theme,
};
use rune::{El, TextEdit, col, el, row, text, text_input};
use std::collections::{BTreeMap, BTreeSet};
use std::thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum CatManageMode {
    #[default]
    Rename,
    Merge,
}

pub(crate) struct CategoryManagerState {
    pub(crate) open: bool,
    pub(crate) search: TextEdit,
    pub(crate) list: Vec<api::CategorySummary>,
    pub(crate) selected_idx: usize,
    pub(crate) mode: CatManageMode,
    pub(crate) rename_input: TextEdit,
    pub(crate) merge_target_idx: usize,
    pub(crate) feedback: Option<String>,
    pub(crate) error: Option<String>,
}

impl Default for CategoryManagerState {
    fn default() -> Self {
        Self {
            open: false,
            search: TextEdit::new(""),
            list: Vec::new(),
            selected_idx: 0,
            mode: CatManageMode::Rename,
            rename_input: TextEdit::new(""),
            merge_target_idx: 0,
            feedback: None,
            error: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PmPickerTarget {
    SingleExpense,
    GroupedPurchase,
}

pub(crate) struct PaymentMethodSheetState {
    pub(crate) open: bool,
    pub(crate) target: PmPickerTarget,
    pub(crate) query: TextEdit,
    pub(crate) draft: String,
    pub(crate) methods: Vec<api::PaymentMethodSummary>,
    pub(crate) demo_retired: BTreeSet<String>,
    pub(crate) show_retired: bool,
    pub(crate) error: Option<String>,
}

impl Default for PaymentMethodSheetState {
    fn default() -> Self {
        Self {
            open: false,
            target: PmPickerTarget::SingleExpense,
            query: TextEdit::new(""),
            draft: String::new(),
            methods: Vec::new(),
            demo_retired: BTreeSet::new(),
            show_retired: false,
            error: None,
        }
    }
}

pub(crate) struct GroupDraftItem {
    pub(crate) category: TextEdit,
    pub(crate) merchant: TextEdit,
    pub(crate) amount: String,
    pub(crate) is_refund: bool,
    pub(crate) in_budget: bool,
}

impl GroupDraftItem {
    pub(crate) fn new(cat: &str, merchant: &str, amount: &str) -> Self {
        Self {
            category: TextEdit::new(cat),
            merchant: TextEdit::new(merchant),
            amount: amount.to_string(),
            is_refund: false,
            in_budget: true,
        }
    }
}

pub(crate) struct GroupedPurchaseState {
    pub(crate) open: bool,
    pub(crate) title: TextEdit,
    pub(crate) occurred_on: TextEdit,
    pub(crate) payment_method: String,
    pub(crate) note: TextEdit,
    pub(crate) checkout_total: String,
    pub(crate) show_context: bool,
    pub(crate) items: Vec<GroupDraftItem>,
    pub(crate) error: Option<String>,
}

impl Default for GroupedPurchaseState {
    fn default() -> Self {
        Self {
            open: false,
            title: TextEdit::new(""),
            occurred_on: TextEdit::new(&api::today_iso()),
            payment_method: String::new(),
            note: TextEdit::new(""),
            checkout_total: String::new(),
            show_context: false,
            items: vec![GroupDraftItem::new("", "", "")],
            error: None,
        }
    }
}

impl State {
    /// Returns categories actually used in recorded expenses (never unused hardcoded defaults).
    pub(crate) fn used_categories(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for c in &self.cat_manager.list {
            let k = c.name.trim().to_ascii_lowercase();
            if !k.is_empty() && seen.insert(k) {
                out.push(c.name.trim().to_string());
            }
        }
        for e in self.expenses.iter().rev() {
            let trimmed = e.category.trim();
            let k = trimmed.to_ascii_lowercase();
            if !k.is_empty() && seen.insert(k) {
                out.push(trimmed.to_string());
            }
        }
        out
    }

    pub(crate) fn open_category_manager(&mut self) {
        self.cat_manager.open = true;
        self.cat_manager.search = TextEdit::new("");
        self.cat_manager.mode = CatManageMode::Rename;
        self.cat_manager.feedback = None;
        self.cat_manager.error = None;
        self.rebuild_local_categories();
        if self.mode == Mode::Live
            && let (Some(origin), Some(token)) =
                (self.session.origin.clone(), self.session.token.clone())
        {
            let tx = self.tx.clone();
            let waker = self.waker.clone();
            thread::spawn(move || {
                let res = api::fetch_categories(&origin, &token);
                let _ = tx.send(WorkerEvent::CategoriesLoaded(token, res));
                if let Some(w) = waker {
                    w();
                }
            });
        }
    }

    pub(crate) fn rebuild_local_categories(&mut self) {
        let mut map: BTreeMap<String, (String, usize, i64)> = BTreeMap::new();
        for e in &self.expenses {
            let cat = if e.category.trim().is_empty() {
                "Other".to_string()
            } else {
                e.category.trim().to_string()
            };
            let entry = map
                .entry(cat.to_ascii_lowercase())
                .or_insert_with(|| (cat, 0, 0));
            entry.1 += 1;
            entry.2 += e.amount_cents;
        }
        let mut list: Vec<api::CategorySummary> = map
            .into_values()
            .map(|(name, entry_count, net_recorded)| api::CategorySummary {
                name,
                entry_count,
                net_recorded,
                currency: self.currency.clone(),
            })
            .collect();
        list.sort_by(|a, b| b.entry_count.cmp(&a.entry_count).then_with(|| a.name.cmp(&b.name)));
        self.cat_manager.list = list;
        self.select_managed_category(0);
    }

    pub(crate) fn select_managed_category(&mut self, idx: usize) {
        self.cat_manager.selected_idx = idx;
        if let Some(cat) = self.cat_manager.list.get(idx) {
            self.cat_manager.rename_input = TextEdit::new(&cat.name);
        }
        self.cat_manager.merge_target_idx = 0;
        self.cat_manager.error = None;
    }

    pub(crate) fn confirm_category_rename(&mut self) {
        let Some(selected) = self.cat_manager.list.get(self.cat_manager.selected_idx).cloned() else {
            return;
        };
        let next = self.cat_manager.rename_input.text.trim().to_string();
        if next.is_empty() {
            self.cat_manager.error = Some("Category name cannot be empty.".into());
            return;
        }
        let from_low = selected.name.to_ascii_lowercase();
        let to_low = next.to_ascii_lowercase();
        if from_low != to_low
            && self
                .cat_manager
                .list
                .iter()
                .any(|c| c.name.to_ascii_lowercase() == to_low)
        {
            self.cat_manager.error = Some(format!(
                "\"{next}\" already exists. Switch to Merge to combine both categories."
            ));
            return;
        }
        if self.mode == Mode::Demo {
            let mut count = 0usize;
            for e in &mut self.expenses {
                if e.category.eq_ignore_ascii_case(&selected.name) {
                    e.category = next.clone();
                    count += 1;
                }
            }
            self.rebuild_local_categories();
            self.cat_manager.feedback = Some(format!("Renamed {count} entries to {next}."));
            return;
        }
        let from_name = selected.name;
        let to_name = next.clone();
        self.cat_manager.feedback = Some(format!("Renamed entries to {next}."));
        self.spawn_live(move |origin, token| {
            api::rename_category(origin, token, &from_name, &to_name)
        });
    }

    pub(crate) fn confirm_category_merge(&mut self) {
        let Some(selected) = self.cat_manager.list.get(self.cat_manager.selected_idx).cloned() else {
            return;
        };
        let others: Vec<String> = self
            .cat_manager
            .list
            .iter()
            .filter(|c| !c.name.eq_ignore_ascii_case(&selected.name))
            .map(|c| c.name.clone())
            .collect();
        let Some(target) = others.get(self.cat_manager.merge_target_idx % others.len().max(1)).cloned() else {
            self.cat_manager.error = Some("No other category available to merge into.".into());
            return;
        };
        if self.mode == Mode::Demo {
            let mut count = 0usize;
            for e in &mut self.expenses {
                if e.category.eq_ignore_ascii_case(&selected.name) {
                    e.category = target.clone();
                    count += 1;
                }
            }
            self.rebuild_local_categories();
            self.cat_manager.feedback = Some(format!("Merged {count} entries into {target}."));
            return;
        }
        let src = selected.name;
        let dst = target.clone();
        self.cat_manager.feedback = Some(format!("Merged into {target}."));
        self.spawn_live(move |origin, token| api::merge_categories(origin, token, &src, &dst));
    }

    pub(crate) fn open_payment_method_picker(&mut self, target: PmPickerTarget) {
        self.pm_picker.open = true;
        self.pm_picker.target = target;
        self.pm_picker.query = TextEdit::new("");
        self.pm_picker.error = None;
        self.pm_picker.draft = match target {
            PmPickerTarget::SingleExpense => self.exp_payment_method.text.trim().to_string(),
            PmPickerTarget::GroupedPurchase => self.group_editor.payment_method.clone(),
        };
        self.rebuild_local_payment_methods();
        if self.mode == Mode::Live
            && let (Some(origin), Some(token)) =
                (self.session.origin.clone(), self.session.token.clone())
        {
            let tx = self.tx.clone();
            let waker = self.waker.clone();
            thread::spawn(move || {
                let res = api::fetch_payment_methods(&origin, &token);
                let _ = tx.send(WorkerEvent::PaymentMethodsLoaded(token, res));
                if let Some(w) = waker {
                    w();
                }
            });
        }
    }

    pub(crate) fn rebuild_local_payment_methods(&mut self) {
        let mut map: BTreeMap<String, (String, usize)> = BTreeMap::new();
        for e in &self.expenses {
            let pm = e.payment_method.trim();
            if pm.is_empty() {
                continue;
            }
            let entry = map
                .entry(pm.to_ascii_lowercase())
                .or_insert_with(|| (pm.to_string(), 0));
            entry.1 += 1;
        }
        self.pm_picker.methods = map
            .into_iter()
            .map(|(k, (name, entry_count))| api::PaymentMethodSummary {
                name,
                entry_count,
                retired: self.pm_picker.demo_retired.contains(&k),
            })
            .collect();
    }

    pub(crate) fn toggle_retire_payment_method(&mut self, name: String, currently_retired: bool) {
        let key = name.to_ascii_lowercase();
        if self.mode == Mode::Demo {
            if currently_retired {
                self.pm_picker.demo_retired.remove(&key);
            } else {
                self.pm_picker.demo_retired.insert(key);
            }
            self.rebuild_local_payment_methods();
            return;
        }
        let retire = !currently_retired;
        for m in &mut self.pm_picker.methods {
            if m.name.eq_ignore_ascii_case(&name) {
                m.retired = retire;
            }
        }
        if let (Some(origin), Some(token)) =
            (self.session.origin.clone(), self.session.token.clone())
        {
            let tx = self.tx.clone();
            let waker = self.waker.clone();
            thread::spawn(move || {
                let _ = api::set_payment_method_retired(&origin, &token, &name, retire);
                let res = api::fetch_payment_methods(&origin, &token);
                let _ = tx.send(WorkerEvent::PaymentMethodsLoaded(token, res));
                if let Some(w) = waker {
                    w();
                }
            });
        }
    }

    pub(crate) fn apply_picked_payment_method(&mut self, chosen: String) {
        match self.pm_picker.target {
            PmPickerTarget::SingleExpense => {
                self.exp_payment_method = TextEdit::new(&chosen);
            }
            PmPickerTarget::GroupedPurchase => {
                self.group_editor.payment_method = chosen;
            }
        }
        self.pm_picker.open = false;
    }

    pub(crate) fn open_grouped_purchase(&mut self) {
        let default_cat = self.used_categories().into_iter().next().unwrap_or_default();
        self.group_editor = GroupedPurchaseState {
            open: true,
            title: TextEdit::new(""),
            occurred_on: TextEdit::new(&api::today_iso()),
            payment_method: String::new(),
            note: TextEdit::new(""),
            checkout_total: String::new(),
            show_context: false,
            items: vec![GroupDraftItem::new(&default_cat, "", "")],
            error: None,
        };
    }

    pub(crate) fn save_grouped_purchase(&mut self) {
        let occurred_on = self.group_editor.occurred_on.text.trim().to_string();
        if occurred_on.is_empty() {
            self.group_editor.error = Some("Enter a YYYY-MM-DD purchase date.".into());
            return;
        }
        let checkout_total = if self.group_editor.checkout_total.trim().is_empty() {
            None
        } else {
            match amount_editor::eval_expression(&self.group_editor.checkout_total, true, true) {
                Ok(v) => v,
                Err(msg) => {
                    self.group_editor.error = Some(msg.into());
                    return;
                }
            }
        };

        let mut payload_items = Vec::with_capacity(self.group_editor.items.len());
        for it in &self.group_editor.items {
            let Some(cents) = amount_editor::eval_expression(&it.amount, false, false)
                .ok()
                .flatten()
            else {
                self.group_editor.error = Some("Enter a positive amount for every item.".into());
                return;
            };
            let cat = {
                let c = it.category.text.trim();
                if c.is_empty() { "Other" } else { c }
            };
            payload_items.push(api::GroupItemPayload {
                tx_type: if it.is_refund {
                    "REFUND".into()
                } else {
                    "EXPENSE".into()
                },
                amount: cents,
                category: cat.to_string(),
                merchant: it.merchant.text.trim().to_string(),
                note: String::new(),
                budget_id: if it.in_budget { self.budget_id } else { None },
                auto_budget: Some(it.in_budget && self.budget_id.is_none()),
                quantity: None,
                unit: None,
            });
        }

        let pm = {
            let s = self.group_editor.payment_method.trim();
            (!s.is_empty()).then(|| s.to_string())
        };

        if self.mode == Mode::Demo {
            for item in payload_items {
                let id = self.next_id;
                self.next_id += 1;
                let signed = if item.tx_type == "REFUND" {
                    -item.amount
                } else {
                    item.amount
                };
                let name = if item.merchant.is_empty() {
                    item.category.clone()
                } else {
                    item.merchant.clone()
                };
                let date_lbl = crate::format::format_readable_date(&occurred_on, true);
                let meta = match &pm {
                    Some(m) => format!("{} · {date_lbl} · {m} · Grouped", item.category),
                    None => format!("{} · {date_lbl} · Grouped", item.category),
                };
                self.expenses.push(ExpenseRow {
                    id,
                    revision: 0,
                    name,
                    meta,
                    category: item.category,
                    payment_method: pm.clone().unwrap_or_default(),
                    note: self.group_editor.note.text.trim().to_string(),
                    destination_id: None,
                    to_destination_id: None,
                    occurred_on: occurred_on.clone(),
                    kind: item.tx_type,
                    currency: self.currency.clone(),
                    amount_cents: signed,
                    in_budget: item.budget_id.is_some() || item.auto_budget == Some(true),
                    budget_id: item.budget_id,
                    route_item_id: None,
                    detached_from_route_item_id: None,
                    quantity: None,
                    unit: None,
                    billing_period_start: None,
                    billing_period_end: None,
                });
            }
            self.group_editor.open = false;
            return;
        }

        let payload = api::CreatePurchaseGroupPayload {
            title: self.group_editor.title.text.trim().to_string(),
            occurred_on,
            payment_method: pm,
            note: self.group_editor.note.text.trim().to_string(),
            checkout_total,
            currency: self.currency.clone(),
            items: payload_items,
        };
        self.group_editor.open = false;
        self.spawn_live(move |origin, token| api::create_purchase_group(origin, token, &payload));
    }
}

pub(crate) fn view_category_manager(s: &State, t: &KinsenaTheme) -> El {
    let cm = &s.cat_manager;
    let needle = cm.search.text.trim().to_ascii_lowercase();
    let mut list_col = col()
        .w_full()
        .radius(16.0)
        .fill(t.surface)
        .border(1.0, t.line);

    let mut shown = 0usize;
    for (idx, cat) in cm.list.iter().enumerate() {
        if !needle.is_empty() && !cat.name.to_ascii_lowercase().contains(&needle) {
            continue;
        }
        if shown > 0 {
            list_col = list_col.child(el().w_full().h(1.0).fill(t.line));
        }
        shown += 1;
        let selected = idx == cm.selected_idx;
        let entries_lbl = if cat.entry_count == 1 {
            "1 entry".to_string()
        } else {
            format!("{} entries", cat.entry_count)
        };
        list_col = list_col.child(
            row()
                .key(format!("cm-cat-{idx}"))
                .w_full()
                .px(16.0)
                .py(10.0)
                .items_center()
                .fill(if selected { t.canvas } else { t.surface })
                .focusable(true)
                .on_press(move |s: &mut State| s.select_managed_category(idx))
                .child(
                    col()
                        .gap(1.0)
                        .child(text(cat.name.clone()).font(theme::ENTRY_NAME).color(t.ink))
                        .child(
                            text(format_money(cat.net_recorded, &cat.currency))
                                .font(theme::ENTRY_META)
                                .color(t.ink_muted),
                        ),
                )
                .child(el().grow(1.0))
                .child(text(entries_lbl).font(theme::CHIP_LABEL).color(t.ink_secondary)),
        );
    }
    if shown == 0 {
        list_col = list_col.child(
            row()
                .w_full()
                .px(16.0)
                .py(16.0)
                .center()
                .child(text("No matching recorded categories.").font(theme::ENTRY_META).color(t.ink_muted)),
        );
    }

    let mut card = col()
        .w(420.0)
        .px(22.0)
        .py(20.0)
        .gap(12.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    col()
                        .gap(2.0)
                        .child(text("Categories").font(theme::PAGE_TITLE).color(t.ink))
                        .child(text("Manage your Spending categories").font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(el().grow(1.0))
                .child(
                    row()
                        .key("cm-close")
                        .px(12.0)
                        .h(32.0)
                        .center()
                        .radius(999.0)
                        .fill(t.subtle)
                        .focusable(true)
                        .on_press(|s: &mut State| s.cat_manager.open = false)
                        .child(text("Close").font(theme::CHIP_LABEL).color(t.ink_secondary)),
                ),
        )
        .child(
            text_input(&cm.search, theme::INPUT_TEXT)
                .key("cm-search")
                .label("Search categories")
                .placeholder("Search categories", t.ink_muted)
                .color(t.ink)
                .w_full()
                .h(38.0)
                .px(12.0)
                .py(8.0)
                .radius(12.0)
                .fill(t.subtle)
                .border(1.0, t.line)
                .on_edit(|s: &mut State| &mut s.cat_manager.search),
        );

    if let Some(fb) = &cm.feedback {
        card = card.child(text(fb.clone()).font(theme::ENTRY_META).color(t.ink));
    }
    if let Some(err) = &cm.error {
        card = card.child(text(err.clone()).font(theme::ENTRY_META).color(t.danger));
    }

    card = card.child(list_col);

    if let Some(selected) = cm.list.get(cm.selected_idx) {
        let mode_bar = row()
            .gap(8.0)
            .child(
                row()
                    .key("cm-mode-rename")
                    .px(14.0)
                    .h(32.0)
                    .center()
                    .radius(999.0)
                    .fill(if cm.mode == CatManageMode::Rename { t.ink } else { t.surface })
                    .border(1.0, t.line)
                    .focusable(true)
                    .on_press(|s: &mut State| {
                        s.cat_manager.mode = CatManageMode::Rename;
                        s.cat_manager.error = None;
                    })
                    .child(
                        text("Rename category")
                            .font(theme::CHIP_LABEL)
                            .color(if cm.mode == CatManageMode::Rename { t.surface } else { t.ink_secondary }),
                    ),
            )
            .child(
                row()
                    .key("cm-mode-merge")
                    .px(14.0)
                    .h(32.0)
                    .center()
                    .radius(999.0)
                    .fill(if cm.mode == CatManageMode::Merge { t.ink } else { t.surface })
                    .border(1.0, t.line)
                    .focusable(true)
                    .on_press(|s: &mut State| {
                        s.cat_manager.mode = CatManageMode::Merge;
                        s.cat_manager.error = None;
                    })
                    .child(
                        text("Merge")
                            .font(theme::CHIP_LABEL)
                            .color(if cm.mode == CatManageMode::Merge { t.surface } else { t.ink_secondary }),
                    ),
            );

        let action_box = if cm.mode == CatManageMode::Rename {
            col()
                .w_full()
                .px(16.0)
                .py(14.0)
                .gap(10.0)
                .radius(16.0)
                .fill(t.canvas)
                .border(1.0, t.line)
                .child(mode_bar)
                .child(text("New name").font(theme::SMALL_LABEL).color(t.ink_muted))
                .child(
                    text_input(&cm.rename_input, theme::INPUT_TEXT)
                        .key("cm-rename-input")
                        .label("New category name")
                        .placeholder("Category name", t.ink_muted)
                        .color(t.ink)
                        .w_full()
                        .h(38.0)
                        .px(12.0)
                        .py(8.0)
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .on_edit(|s: &mut State| &mut s.cat_manager.rename_input),
                )
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(format!("Renames {} existing entries.", selected.entry_count))
                                .font(theme::ENTRY_META)
                                .color(t.ink_muted),
                        )
                        .child(
                            text("Amounts and dates stay unchanged.")
                                .font(theme::ENTRY_META)
                                .color(t.ink_muted),
                        ),
                )
                .child(
                    row()
                        .key("cm-confirm-rename")
                        .w_full()
                        .h(40.0)
                        .center()
                        .radius(999.0)
                        .fill(t.ink)
                        .focusable(true)
                        .on_press(|s: &mut State| s.confirm_category_rename())
                        .child(text("Confirm rename").font(theme::CHIP_LABEL).color(t.surface)),
                )
        } else {
            let others: Vec<&api::CategorySummary> = cm
                .list
                .iter()
                .filter(|c| !c.name.eq_ignore_ascii_case(&selected.name))
                .collect();
            let target_lbl = others
                .get(cm.merge_target_idx % others.len().max(1))
                .map(|c| format!("{} ({} entries)", c.name, c.entry_count))
                .unwrap_or_else(|| "No other category".into());
            let others_len = others.len().max(1);
            col()
                .w_full()
                .px(16.0)
                .py(14.0)
                .gap(10.0)
                .radius(16.0)
                .fill(t.canvas)
                .border(1.0, t.line)
                .child(mode_bar)
                .child(text(format!("Merge {} into", selected.name)).font(theme::SMALL_LABEL).color(t.ink_muted))
                .child(
                    row()
                        .key("cm-cycle-merge-target")
                        .w_full()
                        .h(38.0)
                        .px(12.0)
                        .items_center()
                        .radius(12.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .focusable(true)
                        .on_press(move |s: &mut State| {
                            s.cat_manager.merge_target_idx = (s.cat_manager.merge_target_idx + 1) % others_len;
                        })
                        .child(text(target_lbl).font(theme::ENTRY_NAME).color(t.ink))
                        .child(el().grow(1.0))
                        .child(text("CHANGE").font(theme::SMALL_LABEL).color(t.ink_muted)),
                )
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(format!("Moves {} existing entries.", selected.entry_count))
                                .font(theme::ENTRY_META)
                                .color(t.ink_muted),
                        )
                        .child(
                            text("Totals and dates stay unchanged.")
                                .font(theme::ENTRY_META)
                                .color(t.ink_muted),
                        ),
                )
                .child(
                    row()
                        .key("cm-confirm-merge")
                        .w_full()
                        .h(40.0)
                        .center()
                        .radius(999.0)
                        .fill(t.ink)
                        .focusable(true)
                        .on_press(|s: &mut State| s.confirm_category_merge())
                        .child(text("Confirm merge").font(theme::CHIP_LABEL).color(t.surface)),
                )
        };
        card = card.child(action_box);
    }

    col()
        .key("cm-backdrop")
        .w_full()
        .h_full()
        .center()
        .fill(t.canvas)
        .child(card)
}

pub(crate) fn view_payment_method_picker(s: &State, t: &KinsenaTheme) -> El {
    let pm = &s.pm_picker;
    let q = pm.query.text.trim();
    let q_low = q.to_ascii_lowercase();
    let can_add_custom = !q.is_empty()
        && !pm
            .methods
            .iter()
            .any(|m| m.name.to_ascii_lowercase() == q_low);

    let mut list_col = col()
        .w_full()
        .radius(16.0)
        .fill(t.surface)
        .border(1.0, t.line);
    let mut shown = 0usize;
    for (idx, item) in pm.methods.iter().enumerate() {
        if !pm.show_retired && item.retired {
            continue;
        }
        if !q_low.is_empty() && !item.name.to_ascii_lowercase().contains(&q_low) {
            continue;
        }
        if shown > 0 {
            list_col = list_col.child(el().w_full().h(1.0).fill(t.line));
        }
        shown += 1;
        let selected = pm.draft.eq_ignore_ascii_case(&item.name);
        let name_pick = item.name.clone();
        let name_ret = item.name.clone();
        let is_ret = item.retired;
        let title_lbl = if is_ret {
            format!("{} (retired)", item.name)
        } else {
            item.name.clone()
        };
        list_col = list_col.child(
            row()
                .key(format!("pm-row-{idx}"))
                .w_full()
                .px(14.0)
                .py(10.0)
                .gap(10.0)
                .items_center()
                .child(
                    row()
                        .key(format!("pm-pick-{idx}"))
                        .grow(1.0)
                        .gap(10.0)
                        .items_center()
                        .focusable(true)
                        .on_press(move |s: &mut State| {
                            s.pm_picker.draft = name_pick.clone();
                        })
                        .child(
                            el()
                                .size(14.0, 14.0)
                                .radius(7.0)
                                .fill(if selected { t.ink } else { t.surface })
                                .border(1.5, if selected { t.ink } else { t.ink_muted }),
                        )
                        .child(
                            col()
                                .gap(1.0)
                                .child(text(title_lbl).font(theme::ENTRY_NAME).color(t.ink))
                                .child(
                                    text(format!("{} records", item.entry_count))
                                        .font(theme::ENTRY_META)
                                        .color(t.ink_muted),
                                ),
                        ),
                )
                .child(
                    row()
                        .key(format!("pm-retire-{idx}"))
                        .px(10.0)
                        .h(26.0)
                        .center()
                        .radius(999.0)
                        .fill(t.subtle)
                        .focusable(true)
                        .on_press(move |s: &mut State| {
                            s.toggle_retire_payment_method(name_ret.clone(), is_ret);
                        })
                        .child(
                            text(if is_ret { "Restore" } else { "Retire" })
                                .font(theme::SMALL_LABEL)
                                .color(t.ink_secondary),
                        ),
                ),
        );
    }
    if shown == 0 {
        list_col = list_col.child(
            row()
                .w_full()
                .px(16.0)
                .py(16.0)
                .center()
                .child(text("No saved payment methods yet.").font(theme::ENTRY_META).color(t.ink_muted)),
        );
    }

    let confirm_text = if !pm.draft.trim().is_empty() {
        format!("Use {}", pm.draft.trim())
    } else if !q.is_empty() {
        format!("Use {q}")
    } else {
        "Done".to_string()
    };
    let final_choice = if !pm.draft.trim().is_empty() {
        pm.draft.trim().to_string()
    } else {
        q.to_string()
    };

    let mut card = col()
        .w(410.0)
        .px(22.0)
        .py(20.0)
        .gap(12.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    col()
                        .gap(2.0)
                        .child(text("Payment method").font(theme::PAGE_TITLE).color(t.ink))
                        .child(text("How did you pay?").font(theme::ENTRY_META).color(t.ink_muted)),
                )
                .child(el().grow(1.0))
                .child(
                    row()
                        .key("pm-close")
                        .px(12.0)
                        .h(32.0)
                        .center()
                        .radius(999.0)
                        .fill(t.subtle)
                        .focusable(true)
                        .on_press(|s: &mut State| s.pm_picker.open = false)
                        .child(text("Cancel").font(theme::CHIP_LABEL).color(t.ink_secondary)),
                ),
        )
        .child(
            text_input(&pm.query, theme::INPUT_TEXT)
                .key("pm-query")
                .label("Search or enter a method")
                .placeholder("Search or enter a method", t.ink_muted)
                .color(t.ink)
                .w_full()
                .h(38.0)
                .px(12.0)
                .py(8.0)
                .radius(12.0)
                .fill(t.subtle)
                .border(1.0, t.line)
                .on_edit(|s: &mut State| &mut s.pm_picker.query),
        );

    if can_add_custom {
        let q_owned = q.to_string();
        card = card.child(
            row()
                .key("pm-add-new")
                .w_full()
                .h(38.0)
                .center()
                .radius(999.0)
                .fill(t.ink)
                .focusable(true)
                .on_press(move |s: &mut State| s.apply_picked_payment_method(q_owned.clone()))
                .child(text("+ Add a new method").font(theme::CHIP_LABEL).color(t.surface)),
        );
    }

    card = card
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("Recently used").font(theme::SMALL_LABEL).color(t.ink_muted))
                .child(el().grow(1.0))
                .child(
                    row()
                        .key("pm-toggle-retired")
                        .focusable(true)
                        .on_press(|s: &mut State| s.pm_picker.show_retired = !s.pm_picker.show_retired)
                        .child(
                            text(if pm.show_retired { "Hide retired" } else { "Show retired" })
                                .font(theme::SMALL_LABEL)
                                .color(t.ink_secondary),
                        ),
                ),
        )
        .child(list_col)
        .child(
            col()
                .w_full()
                .px(14.0)
                .py(10.0)
                .gap(2.0)
                .radius(14.0)
                .fill(t.canvas)
                .border(1.0, t.line)
                .child(
                    text("Payment methods describe purchases.")
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                )
                .child(
                    text("Payday destinations tell money where to go.")
                        .font(theme::ENTRY_META)
                        .color(t.ink_muted),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .key("pm-clear")
                        .px(16.0)
                        .h(42.0)
                        .center()
                        .radius(999.0)
                        .fill(t.subtle)
                        .border(1.0, t.line)
                        .focusable(true)
                        .on_press(|s: &mut State| s.apply_picked_payment_method(String::new()))
                        .child(text("Clear").font(theme::CHIP_LABEL).color(t.ink_secondary)),
                )
                .child(
                    row()
                        .key("pm-confirm")
                        .grow(1.0)
                        .h(42.0)
                        .center()
                        .radius(999.0)
                        .fill(t.accent)
                        .focusable(true)
                        .on_press(move |s: &mut State| s.apply_picked_payment_method(final_choice.clone()))
                        .child(text(confirm_text).font(theme::CHIP_LABEL).color(t.accent_ink)),
                ),
        );

    col()
        .key("pm-backdrop")
        .w_full()
        .h_full()
        .center()
        .fill(t.canvas)
        .child(card)
}

pub(crate) fn view_grouped_purchase(s: &State, t: &KinsenaTheme) -> El {
    let gp = &s.group_editor;
    let cur = &s.currency;
    let mut recorded_cents = 0_i64;
    for it in &gp.items {
        if let Ok(Some(c)) = amount_editor::eval_expression(&it.amount, true, true) {
            recorded_cents += if it.is_refund { -c } else { c };
        }
    }

    let mut items_box = col()
        .w_full()
        .px(14.0)
        .py(12.0)
        .gap(10.0)
        .radius(16.0)
        .fill(t.surface)
        .border(1.0, t.line);

    for (idx, it) in gp.items.iter().enumerate() {
        let item_count = gp.items.len();
        let mut hdr = row()
            .w_full()
            .items_center()
            .child(text(format!("Item {}", idx + 1)).font(theme::SMALL_LABEL).color(t.ink_muted))
            .child(el().grow(1.0))
            .child(
                row()
                    .key(format!("gp-kind-{idx}"))
                    .px(10.0)
                    .h(24.0)
                    .center()
                    .radius(999.0)
                    .fill(t.subtle)
                    .focusable(true)
                    .on_press(move |s: &mut State| {
                        if let Some(row_it) = s.group_editor.items.get_mut(idx) {
                            row_it.is_refund = !row_it.is_refund;
                        }
                    })
                    .child(
                        text(if it.is_refund { "Refund" } else { "Expense" })
                            .font(theme::SMALL_LABEL)
                            .color(t.ink_secondary),
                    ),
            )
            .child(
                row()
                    .key(format!("gp-bgt-{idx}"))
                    .px(10.0)
                    .h(24.0)
                    .center()
                    .radius(999.0)
                    .fill(if it.in_budget { t.ink } else { t.subtle })
                    .focusable(true)
                    .on_press(move |s: &mut State| {
                        if let Some(row_it) = s.group_editor.items.get_mut(idx) {
                            row_it.in_budget = !row_it.in_budget;
                        }
                    })
                    .child(
                        text(if it.in_budget { "In budget" } else { "Excluded" })
                            .font(theme::SMALL_LABEL)
                            .color(if it.in_budget { t.surface } else { t.ink_secondary }),
                    ),
            );
        if item_count > 1 {
            hdr = hdr.child(
                row()
                    .key(format!("gp-del-{idx}"))
                    .px(8.0)
                    .h(24.0)
                    .center()
                    .focusable(true)
                    .on_press(move |s: &mut State| {
                        if s.group_editor.items.len() > 1 && idx < s.group_editor.items.len() {
                            s.group_editor.items.remove(idx);
                        }
                    })
                    .child(text("Remove").font(theme::SMALL_LABEL).color(t.danger)),
            );
        }

        let amt_val = it.amount.clone();
        let cat_sub = {
            let c = it.category.text.trim();
            if c.is_empty() {
                "Recorded item".to_string()
            } else {
                c.to_string()
            }
        };
        items_box = items_box.child(
            col()
                .w_full()
                .gap(6.0)
                .child(hdr)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            text_input(&it.category, theme::INPUT_TEXT)
                                .key(format!("gp-cat-{idx}"))
                                .label("Category")
                                .placeholder("Category", t.ink_muted)
                                .color(t.ink)
                                .grow(1.0)
                                .h(34.0)
                                .px(10.0)
                                .py(6.0)
                                .radius(10.0)
                                .fill(t.canvas)
                                .border(1.0, t.line)
                                .on_edit(move |s: &mut State| &mut s.group_editor.items[idx].category),
                        )
                        .child(
                            text_input(&it.merchant, theme::INPUT_TEXT)
                                .key(format!("gp-mer-{idx}"))
                                .label("Item name")
                                .placeholder("Item or store", t.ink_muted)
                                .color(t.ink)
                                .grow(1.0)
                                .h(34.0)
                                .px(10.0)
                                .py(6.0)
                                .radius(10.0)
                                .fill(t.canvas)
                                .border(1.0, t.line)
                                .on_edit(move |s: &mut State| &mut s.group_editor.items[idx].merchant),
                        )
                        .child(
                            el().w(132.0).child(
                                row()
                                    .key(format!("gp-amt-{idx}"))
                                    .w_full()
                                    .h(34.0)
                                    .px(10.0)
                                    .items_center()
                                    .radius(10.0)
                                    .fill(t.canvas)
                                    .border(1.0, t.line)
                                    .focusable(true)
                                    .on_press(move |s: &mut State| {
                                        s.amount_editor.open_for(
                                            amount_editor::AmountEditorTarget::GroupItemAmount(idx),
                                            "Enter amount",
                                            cat_sub.clone(),
                                            &amt_val,
                                            false,
                                            false,
                                        );
                                    })
                                    .child(
                                        text(if it.amount.trim().is_empty() {
                                            "0.00".to_string()
                                        } else if let Ok(Some(c)) = amount_editor::eval_expression(&it.amount, true, true) {
                                            format_money(c, cur)
                                        } else {
                                            it.amount.clone()
                                        })
                                        .font(theme::ENTRY_AMOUNT)
                                        .color(if it.amount.trim().is_empty() { t.ink_muted } else { t.ink }),
                                    ),
                            ),
                        ),
                ),
        );
    }

    items_box = items_box.child(
        row()
            .key("gp-add-item")
            .focusable(true)
            .on_press(|s: &mut State| {
                let def_cat = s.used_categories().into_iter().next().unwrap_or_default();
                s.group_editor.items.push(GroupDraftItem::new(&def_cat, "", ""));
            })
            .child(text("+ Add tracked item").font(theme::CHIP_LABEL).color(t.ink)),
    );

    let pm_label = if gp.payment_method.trim().is_empty() {
        "Choose method".to_string()
    } else {
        gp.payment_method.clone()
    };

    let save_lbl = if gp.items.len() == 1 {
        "Save 1 item".to_string()
    } else {
        format!("Save {} items", gp.items.len())
    };

    let mut card = col()
        .w(480.0)
        .px(22.0)
        .py(18.0)
        .gap(10.0)
        .radius(22.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    col()
                        .gap(2.0)
                        .child(text("Add spending").font(theme::PAGE_TITLE).color(t.ink))
                        .child(
                            text(if gp.title.text.trim().is_empty() {
                                "One shared context; optional item details"
                            } else {
                                gp.title.text.trim()
                            })
                            .font(theme::ENTRY_META)
                            .color(t.ink_muted),
                        ),
                )
                .child(el().grow(1.0))
                .child(
                    row()
                        .key("gp-close")
                        .px(12.0)
                        .h(32.0)
                        .center()
                        .radius(999.0)
                        .fill(t.subtle)
                        .focusable(true)
                        .on_press(|s: &mut State| s.group_editor.open = false)
                        .child(text("Cancel").font(theme::CHIP_LABEL).color(t.ink_secondary)),
                ),
        );

    if let Some(err) = &gp.error {
        card = card.child(text(err.clone()).font(theme::ENTRY_META).color(t.danger));
    }

    card = card
        .child(
            col()
                .w_full()
                .px(14.0)
                .py(12.0)
                .gap(8.0)
                .radius(16.0)
                .fill(t.canvas)
                .border(1.0, t.line)
                .child(
                    text_input(&gp.title, theme::INPUT_TEXT)
                        .key("gp-title")
                        .label("Purchase title")
                        .placeholder("Purchase title (optional, e.g. Grocery purchase)", t.ink_muted)
                        .color(t.ink)
                        .w_full()
                        .h(34.0)
                        .px(10.0)
                        .py(6.0)
                        .radius(10.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .on_edit(|s: &mut State| &mut s.group_editor.title),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            text_input(&gp.occurred_on, theme::INPUT_TEXT)
                                .key("gp-date")
                                .label("Purchase date")
                                .placeholder("YYYY-MM-DD", t.ink_muted)
                                .color(t.ink)
                                .grow(1.0)
                                .h(36.0)
                                .px(10.0)
                                .py(6.0)
                                .radius(10.0)
                                .fill(t.surface)
                                .border(1.0, t.line)
                                .on_edit(|s: &mut State| &mut s.group_editor.occurred_on),
                        )
                        .child(
                            row()
                                .key("gp-pm-btn")
                                .grow(1.0)
                                .h(36.0)
                                .px(10.0)
                                .items_center()
                                .radius(10.0)
                                .fill(t.surface)
                                .border(1.0, t.line)
                                .focusable(true)
                                .on_press(|s: &mut State| {
                                    s.open_payment_method_picker(PmPickerTarget::GroupedPurchase);
                                })
                                .child(text(pm_label).font(theme::ENTRY_NAME).color(t.ink)),
                        ),
                ),
        )
        .child(items_box)
        .child(
            col()
                .w_full()
                .px(16.0)
                .py(12.0)
                .gap(2.0)
                .radius(16.0)
                .fill(t.canvas)
                .border(1.0, t.line)
                .child(text("Recorded spending").font(theme::SMALL_LABEL).color(t.ink_muted))
                .child(text(format_money(recorded_cents, cur)).font(theme::PAGE_TITLE).color(t.ink))
                .child(text("Checkout total optional · not counted").font(theme::ENTRY_META).color(t.ink_muted)),
        );

    if gp.show_context {
        let ct_val = gp.checkout_total.clone();
        card = card.child(
            col()
                .w_full()
                .px(14.0)
                .py(10.0)
                .gap(8.0)
                .radius(14.0)
                .fill(t.canvas)
                .border(1.0, t.line)
                .child(
                    amount_editor::amount_button(
                        "gp-checkout-total",
                        &gp.checkout_total,
                        cur,
                        "Checkout total (optional · not counted)",
                        t,
                        move |s: &mut State| {
                            s.amount_editor.open_for(
                                amount_editor::AmountEditorTarget::GroupCheckoutTotal,
                                "Checkout total",
                                "Context only · never counted",
                                &ct_val,
                                true,
                                true,
                            );
                        },
                    ),
                )
                .child(
                    text_input(&gp.note, theme::INPUT_TEXT)
                        .key("gp-note")
                        .label("Purchase note")
                        .placeholder("Receipt or store note (optional)", t.ink_muted)
                        .color(t.ink)
                        .w_full()
                        .h(34.0)
                        .px(10.0)
                        .py(6.0)
                        .radius(10.0)
                        .fill(t.surface)
                        .border(1.0, t.line)
                        .on_edit(|s: &mut State| &mut s.group_editor.note),
                ),
        );
    }

    card = card
        .child(
            row()
                .key("gp-save")
                .w_full()
                .h(44.0)
                .center()
                .radius(999.0)
                .fill(t.accent)
                .focusable(true)
                .on_press(|s: &mut State| s.save_grouped_purchase())
                .child(text(save_lbl).font(theme::CHIP_LABEL).color(t.accent_ink)),
        )
        .child(
            row()
                .key("gp-toggle-ctx")
                .w_full()
                .center()
                .focusable(true)
                .on_press(|s: &mut State| s.group_editor.show_context = !s.group_editor.show_context)
                .child(
                    text(if gp.show_context {
                        "Hide purchase context"
                    } else {
                        "+ Receipt / purchase context"
                    })
                    .font(theme::ENTRY_META)
                    .color(t.ink_muted),
                ),
        );

    col()
        .key("gp-backdrop")
        .w_full()
        .h_full()
        .center()
        .fill(t.canvas)
        .child(card)
}
