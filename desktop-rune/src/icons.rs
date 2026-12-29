//! Lucide SVG icons and brand resolver matching `web/` and `backend/src/icons/mod.rs`.
//! Rendered natively by Rune's analytic-AA monochrome icon rasterizer.

use crate::theme::KinsenaTheme;
use rune::{Color, El, Icon, col, text};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const fn stroke(body: &'static str) -> &'static str {
    body
}

/// Brand mark matching `web/src/app/login/page.tsx` (not part of the Lucide bundle).
pub const GITHUB: Icon = Icon {
    name: "github",
    view: 24.0,
    body: r#"<path d="M12 .5C5.65.5.5 5.65.5 12c0 5.08 3.29 9.39 7.86 10.91.58.11.79-.25.79-.55 0-.27-.01-1.17-.02-2.12-3.2.7-3.87-1.36-3.87-1.36-.52-1.33-1.28-1.68-1.28-1.68-1.05-.72.08-.7.08-.7 1.16.08 1.77 1.19 1.77 1.19 1.03 1.76 2.7 1.25 3.36.96.1-.75.4-1.25.73-1.54-2.55-.29-5.24-1.28-5.24-5.69 0-1.26.45-2.28 1.19-3.09-.12-.29-.52-1.46.11-3.04 0 0 .97-.31 3.18 1.18a11.06 11.06 0 0 1 5.8 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.58.23 2.75.11 3.04.74.81 1.19 1.83 1.19 3.09 0 4.42-2.69 5.39-5.26 5.68.41.35.78 1.05.78 2.12 0 1.53-.01 2.76-.01 3.14 0 .3.21.67.8.55A11.51 11.51 0 0 0 23.5 12C23.5 5.65 18.35.5 12 .5Z" fill="currentColor"/>"#,
};

pub const PLUS: Icon = Icon {
    name: "plus",
    view: 24.0,
    body: stroke(r#"<path d="M5 12h14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 5v14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CHECK_SQUARE: Icon = Icon {
    name: "check-square",
    view: 24.0,
    body: stroke(r#"<path d="M21 10.656V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h12.344" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m9 11 3 3L22 4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const GRIP_VERTICAL: Icon = Icon {
    name: "grip-vertical",
    view: 24.0,
    body: stroke(r#"<circle cx="9" cy="12" r="1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="9" cy="5" r="1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="9" cy="19" r="1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="15" cy="12" r="1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="15" cy="5" r="1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="15" cy="19" r="1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const SHIELD: Icon = Icon {
    name: "shield",
    view: 24.0,
    body: stroke(r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const USERS: Icon = Icon {
    name: "users",
    view: 24.0,
    body: stroke(r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M16 3.128a4 4 0 0 1 0 7.744" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M22 21v-2a4 4 0 0 0-3-3.87" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="9" cy="7" r="4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const SERVER: Icon = Icon {
    name: "server",
    view: 24.0,
    body: stroke(r#"<rect width="20" height="8" x="2" y="2" rx="2" ry="2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><rect width="20" height="8" x="2" y="14" rx="2" ry="2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><line x1="6" x2="6.01" y1="6" y2="6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><line x1="6" x2="6.01" y1="18" y2="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const DATABASE: Icon = Icon {
    name: "database",
    view: 24.0,
    body: stroke(r#"<ellipse cx="12" cy="5" rx="9" ry="3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 5v14a9 3 0 0 0 18 0V5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 12a9 3 0 0 0 18 0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const WALLET: Icon = Icon {
    name: "wallet",
    view: 24.0,
    body: stroke(r#"<path d="M19 7V4a1 1 0 0 0-1-1H5a2 2 0 0 0 0 4h15a1 1 0 0 1 1 1v4h-3a2 2 0 0 0 0 4h3a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 5v14a2 2 0 0 0 2 2h15a1 1 0 0 0 1-1v-4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CLOCK: Icon = Icon {
    name: "clock",
    view: 24.0,
    body: stroke(r#"<circle cx="12" cy="12" r="10" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 6v6l4 2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const BOOKMARK: Icon = Icon {
    name: "bookmark",
    view: 24.0,
    body: stroke(r#"<path d="M17 3a2 2 0 0 1 2 2v15a1 1 0 0 1-1.496.868l-4.512-2.578a2 2 0 0 0-1.984 0l-4.512 2.578A1 1 0 0 1 5 20V5a2 2 0 0 1 2-2z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CALENDAR: Icon = Icon {
    name: "calendar",
    view: 24.0,
    body: stroke(r#"<path d="M8 2v3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M16 2v3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><rect x="3" y="3" width="18" height="18" rx="2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 9h18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const SETTINGS: Icon = Icon {
    name: "settings",
    view: 24.0,
    body: stroke(r#"<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

#[allow(dead_code)]
pub const PLUG: Icon = Icon {
    name: "plug",
    view: 24.0,
    body: stroke(r#"<path d="M12 22v-5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M15 8V2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M17 8a1 1 0 0 1 1 1v4a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M9 8V2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const LOG_OUT: Icon = Icon {
    name: "log-out",
    view: 24.0,
    body: stroke(r#"<path d="m16 17 5-5-5-5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M21 12H9" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const X: Icon = Icon {
    name: "x",
    view: 24.0,
    body: stroke(r#"<path d="M18 6 6 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m6 6 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CHECK: Icon = Icon {
    name: "check",
    view: 24.0,
    body: stroke(r#"<path d="M20 6 9 17l-5-5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const SUN: Icon = Icon {
    name: "sun",
    view: 24.0,
    body: stroke(r#"<circle cx="12" cy="12" r="4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 2v2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 20v2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m4.93 4.93 1.41 1.41" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m17.66 17.66 1.41 1.41" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M2 12h2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M20 12h2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m6.34 17.66-1.41 1.41" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m19.07 4.93-1.41 1.41" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const MOON: Icon = Icon {
    name: "moon",
    view: 24.0,
    body: stroke(r#"<path d="M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CHEVRON_LEFT: Icon = Icon {
    name: "chevron-left",
    view: 24.0,
    body: stroke(r#"<path d="m15 18-6-6 6-6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CHEVRON_RIGHT: Icon = Icon {
    name: "chevron-right",
    view: 24.0,
    body: stroke(r#"<path d="m9 18 6-6-6-6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const ARROW_RIGHT: Icon = Icon {
    name: "arrow-right",
    view: 24.0,
    body: stroke(r#"<path d="M5 12h14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m12 5 7 7-7 7" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const ARROW_UP_RIGHT: Icon = Icon {
    name: "arrow-up-right",
    view: 24.0,
    body: stroke(r#"<path d="M7 7h10v10" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M7 17 17 7" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

// Category icons for Payday items, Defaults, and Spending rows.
pub const HOME: Icon = Icon {
    name: "home",
    view: 24.0,
    body: stroke(r#"<path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const ZAP: Icon = Icon {
    name: "zap",
    view: 24.0,
    body: stroke(r#"<path d="M15.914 4a1.5 1.5 0 0 0-2.474-1.561l-9 9A1.5 1.5 0 0 0 5.5 14h4.002a.5.5 0 0 1 .471.666L8.086 20a1.5 1.5 0 0 0 2.475 1.56l9-9A1.5 1.5 0 0 0 18.5 10h-3.997a.5.5 0 0 1-.472-.667z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const WIFI: Icon = Icon {
    name: "wifi",
    view: 24.0,
    body: stroke(r#"<path d="M12 20h.01" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M2 8.82a15 15 0 0 1 20 0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M5 12.859a10 10 0 0 1 14 0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M8.5 16.429a5 5 0 0 1 7 0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const SMARTPHONE: Icon = Icon {
    name: "smartphone",
    view: 24.0,
    body: stroke(r#"<rect x="6" y="2" width="12" height="20" rx="2" ry="2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 18h.01" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CREDIT_CARD: Icon = Icon {
    name: "credit-card",
    view: 24.0,
    body: stroke(r#"<rect width="20" height="14" x="2" y="5" rx="2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><line x1="2" x2="22" y1="10" y2="10" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M6 14h2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const PIGGY_BANK: Icon = Icon {
    name: "piggy-bank",
    view: 24.0,
    body: stroke(r#"<path d="M11 17h3v2a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1v-3a3.16 3.16 0 0 0 2-2h1a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1h-1a5 5 0 0 0-2-4V3a4 4 0 0 0-3.2 1.6l-.3.4H11a6 6 0 0 0-6 6v1a5 5 0 0 0 2 4v3a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M16 10h.01" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M2 8v1a2 2 0 0 0 2 2h1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const UTENSILS: Icon = Icon {
    name: "utensils",
    view: 24.0,
    body: stroke(r#"<path d="M3 2v7c0 1.1.9 2 2 2h4a2 2 0 0 0 2-2V2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M7 2v20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M21 15V2a5 5 0 0 0-5 5v6c0 1.1.9 2 2 2zm0 0v7" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CAR: Icon = Icon {
    name: "car",
    view: 24.0,
    body: stroke(r#"<path d="M19 17h2c.6 0 1-.4 1-1v-3c0-.9-.7-1.7-1.5-1.9C18.7 10.6 16 10 16 10s-1.3-1.4-2.2-2.3c-.5-.4-1.1-.7-1.8-.7H5c-.6 0-1.1.4-1.4.9l-1.4 2.9A3.7 3.7 0 0 0 2 12v4c0 .6.4 1 1 1h2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="7" cy="17" r="2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M9 17h6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="17" cy="17" r="2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const SHOPPING_BAG: Icon = Icon {
    name: "shopping-bag",
    view: 24.0,
    body: stroke(r#"<path d="M16 10a4 4 0 0 1-8 0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3.103 6.034h17.794" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3.4 5.467a2 2 0 0 0-.4 1.2V20a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6.667a2 2 0 0 0-.4-1.2l-2-2.667A2 2 0 0 0 17 2H7a2 2 0 0 0-1.6.8z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const RECEIPT: Icon = Icon {
    name: "receipt",
    view: 24.0,
    body: stroke(r#"<path d="M12 17V7" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M16 8h-6a2 2 0 0 0 0 4h4a2 2 0 0 1 0 4H8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M4 3a1 1 0 0 1 1-1 1.3 1.3 0 0 1 .7.2l.933.6a1.3 1.3 0 0 0 1.4 0l.934-.6a1.3 1.3 0 0 1 1.4 0l.933.6a1.3 1.3 0 0 0 1.4 0l.933-.6a1.3 1.3 0 0 1 1.4 0l.934.6a1.3 1.3 0 0 0 1.4 0l.933-.6A1.3 1.3 0 0 1 19 2a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1 1.3 1.3 0 0 1-.7-.2l-.933-.6a1.3 1.3 0 0 0-1.4 0l-.934.6a1.3 1.3 0 0 1-1.4 0l-.933-.6a1.3 1.3 0 0 0-1.4 0l-.933.6a1.3 1.3 0 0 1-1.4 0l-.934-.6a1.3 1.3 0 0 0-1.4 0l-.933.6a1.3 1.3 0 0 1-.7.2 1 1 0 0 1-1-1z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const TAG: Icon = Icon {
    name: "tag",
    view: 24.0,
    body: stroke(r#"<path d="M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="7.5" cy="7.5" r=".5" fill="currentColor" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const SEARCH: Icon = Icon {
    name: "search",
    view: 24.0,
    body: stroke(r#"<path d="m21 21-4.34-4.34" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="11" cy="11" r="8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const EYE: Icon = Icon {
    name: "eye",
    view: 24.0,
    body: stroke(r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const EYE_OFF: Icon = Icon {
    name: "eye-off",
    view: 24.0,
    body: stroke(r#"<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.8 10.8 0 0 1-1.444 2.49" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m2 2 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const REFRESH: Icon = Icon {
    name: "refresh-cw",
    view: 24.0,
    body: stroke(r#"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M21 3v5h-5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M8 16H3v5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const TRASH: Icon = Icon {
    name: "trash-2",
    view: 24.0,
    body: stroke(r#"<path d="M10 11v6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M14 11v6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M3 6h18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const MONITOR: Icon = Icon {
    name: "monitor",
    view: 24.0,
    body: stroke(r#"<rect width="20" height="14" x="2" y="3" rx="2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><line x1="8" x2="16" y1="21" y2="21" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><line x1="12" x2="12" y1="17" y2="21" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const PANEL_LEFT_CLOSE: Icon = Icon {
    name: "panel-left-close",
    view: 24.0,
    body: stroke(r#"<rect width="18" height="18" x="3" y="3" rx="2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M9 3v18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m16 15-3-3 3-3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const PANEL_LEFT_OPEN: Icon = Icon {
    name: "panel-left-open",
    view: 24.0,
    body: stroke(r#"<rect width="18" height="18" x="3" y="3" rx="2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M9 3v18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="m14 9 3 3-3 3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const USER: Icon = Icon {
    name: "user",
    view: 24.0,
    body: stroke(r#"<path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="12" cy="7" r="4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const KEY_ROUND: Icon = Icon {
    name: "key-round",
    view: 24.0,
    body: stroke(r#"<path d="M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="16.5" cy="7.5" r=".5" fill="currentColor" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const CONTRAST: Icon = Icon {
    name: "contrast",
    view: 24.0,
    body: stroke(r#"<circle cx="12" cy="12" r="10" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 18a6 6 0 0 0 0-12v12z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub const MORE_HORIZONTAL: Icon = Icon {
    name: "ellipsis",
    view: 24.0,
    body: stroke(r#"<circle cx="12" cy="12" r="1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="19" cy="12" r="1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="5" cy="12" r="1" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#),
};

pub fn render(i: &'static Icon, size: f32, color: Color) -> El {
    rune::icon(i, size).color(color)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocalBrandEntry {
    label: String,
}

#[derive(Deserialize)]
struct SvgBrandEntry {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrandCatalogFile {
    local_brands: HashMap<String, LocalBrandEntry>,
    aliases: HashMap<String, String>,
    stop_words: Vec<String>,
    svgs: HashMap<String, SvgBrandEntry>,
}

struct BrandCatalog {
    local_brands: HashMap<String, LocalBrandEntry>,
    aliases: HashMap<String, String>,
    stop_words: HashSet<String>,
    svgs: HashMap<String, &'static Icon>,
}

fn catalog() -> &'static BrandCatalog {
    static CAT: OnceLock<BrandCatalog> = OnceLock::new();
    CAT.get_or_init(|| {
        let raw = include_str!("../../backend/assets/brands.json");
        let parsed: BrandCatalogFile =
            serde_json::from_str(raw).expect("embedded brands.json must be valid");
        let stop_words: HashSet<String> = parsed.stop_words.into_iter().collect();
        let mut svgs = HashMap::with_capacity(parsed.svgs.len());
        for (key, entry) in parsed.svgs {
            let name: &'static str = Box::leak(key.clone().into_boxed_str());
            let body: &'static str =
                Box::leak(format!(r#"<path d="{}" fill="currentColor"/>"#, entry.path).into_boxed_str());
            let icon: &'static Icon = Box::leak(Box::new(Icon {
                name,
                view: 24.0,
                body,
            }));
            svgs.insert(key, icon);
        }
        BrandCatalog {
            local_brands: parsed.local_brands,
            aliases: parsed.aliases,
            stop_words,
            svgs,
        }
    })
}

enum ResolvedBadge {
    BrandSvg(&'static Icon),
    Monogram(&'static str),
    Category(&'static Icon),
}

fn resolve_brand_key(raw: &str) -> Option<ResolvedBadge> {
    let cat = catalog();
    let tokens: Vec<String> = raw
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty() && !cat.stop_words.contains(*t))
        .map(ToString::to_string)
        .collect();

    let mut candidates = Vec::new();
    if tokens.len() >= 2 {
        for i in 0..(tokens.len() - 1) {
            candidates.push(format!("{}{}", tokens[i], tokens[i + 1]));
        }
    }
    candidates.extend(tokens);

    for raw_tok in candidates {
        let key = cat.aliases.get(&raw_tok).cloned().unwrap_or(raw_tok);
        if let Some(brand) = cat.local_brands.get(&key) {
            return Some(ResolvedBadge::Monogram(&brand.label));
        }
        if let Some(&icon) = cat.svgs.get(&key) {
            return Some(ResolvedBadge::BrandSvg(icon));
        }
    }
    None
}

fn resolve_category_icon(key: &str) -> Option<&'static Icon> {
    match key {
        "home" | "rent" | "housing" | "hoa" => Some(&HOME),
        "zap" | "electricity" | "electric" | "power" | "utilities" => Some(&ZAP),
        "wifi" | "internet" | "fiber" | "broadband" => Some(&WIFI),
        "smartphone" | "mobile" | "phone" | "telco" => Some(&SMARTPHONE),
        "credit-card" | "card" | "cc" => Some(&CREDIT_CARD),
        "piggy-bank" | "savings" | "emergency" | "investment" => Some(&PIGGY_BANK),
        "utensils" | "food" | "groceries" | "lunch" | "coffee" => Some(&UTENSILS),
        "car" | "transport" | "grab" | "commute" | "fuel" => Some(&CAR),
        "shopping-bag" | "shopping" | "retail" => Some(&SHOPPING_BAG),
        "receipt" | "bill" | "bills" | "loan" => Some(&RECEIPT),
        "tag" | "other" => Some(&TAG),
        _ => None,
    }
}

fn resolve_item_badge(name: &str, subtitle: &str, icon_override: Option<&str>) -> ResolvedBadge {
    if let Some(ov) = icon_override.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(bk) = ov.strip_prefix("brand:") {
            let cat = catalog();
            if let Some(brand) = cat.local_brands.get(bk) {
                return ResolvedBadge::Monogram(&brand.label);
            }
            if let Some(&icon) = cat.svgs.get(bk) {
                return ResolvedBadge::BrandSvg(icon);
            }
        } else if let Some(icon) = resolve_category_icon(ov) {
            return ResolvedBadge::Category(icon);
        }
    }

    if let Some(b) = resolve_brand_key(name).or_else(|| resolve_brand_key(subtitle)) {
        return b;
    }

    let hay = format!("{} {}", name.to_lowercase(), subtitle.to_lowercase());
    if hay.contains("rent") || hay.contains("hoa") || hay.contains("home") || hay.contains("house") {
        ResolvedBadge::Category(&HOME)
    } else if hay.contains("electric") || hay.contains("power") || hay.contains("meralco") {
        ResolvedBadge::Category(&ZAP)
    } else if hay.contains("internet") || hay.contains("fiber") || hay.contains("wifi") {
        ResolvedBadge::Category(&WIFI)
    } else if hay.contains("mobile") || hay.contains("phone") || hay.contains("telco") {
        ResolvedBadge::Category(&SMARTPHONE)
    } else if hay.contains("card") || hay.contains("credit") || hay.contains("installment") {
        ResolvedBadge::Category(&CREDIT_CARD)
    } else if hay.contains("saving") || hay.contains("emergency") || hay.contains("invest") {
        ResolvedBadge::Category(&PIGGY_BANK)
    } else if hay.contains("food") || hay.contains("lunch") || hay.contains("coffee") || hay.contains("grocer") {
        ResolvedBadge::Category(&UTENSILS)
    } else if hay.contains("transport") || hay.contains("grab") || hay.contains("commute") {
        ResolvedBadge::Category(&CAR)
    } else if hay.contains("shop") {
        ResolvedBadge::Category(&SHOPPING_BAG)
    } else {
        ResolvedBadge::Category(&RECEIPT)
    }
}

/// Renders the rounded square icon chip matching web's Payday, Defaults, and Spending rows.
pub fn item_badge(name: &str, subtitle: &str, icon_override: Option<&str>, t: &KinsenaTheme) -> El {
    let chip = col()
        .size(34.0, 34.0)
        .center()
        .radius(10.0)
        .fill(t.subtle)
        .border(1.0, t.line);

    match resolve_item_badge(name, subtitle, icon_override) {
        ResolvedBadge::BrandSvg(icon) => chip.child(render(icon, 17.0, t.ink)),
        ResolvedBadge::Monogram(label) => {
            let short = if label.len() > 5 { &label[..5] } else { label };
            let size = if short.len() >= 4 { 8.5 } else { 10.0 };
            chip.child(
                text(short)
                    .font(rune::tok::TextStyle::new(size, 700.0))
                    .color(t.ink_secondary),
            )
        }
        ResolvedBadge::Category(icon) => chip.child(render(icon, 16.0, t.ink_secondary)),
    }
}

/// Renders a category icon chip for Spending entries and category totals.
pub fn category_badge(category: &str, t: &KinsenaTheme) -> El {
    let icon = resolve_category_icon(&category.to_lowercase()).unwrap_or(&TAG);
    col()
        .size(32.0, 32.0)
        .center()
        .radius(10.0)
        .fill(t.subtle)
        .border(1.0, t.line)
        .child(render(icon, 15.0, t.ink_secondary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct LucideEntry {
        view: f32,
        body: String,
    }

    #[derive(Deserialize)]
    struct LucideBundle {
        icons: HashMap<String, LucideEntry>,
    }

    #[test]
    fn all_icons_match_bundled_lucide_source() {
        let raw = include_str!("../../backend/assets/lucide-icons.json");
        let bundle: LucideBundle =
            serde_json::from_str(raw).expect("embedded lucide-icons.json must be valid");
        let defined: &[&Icon] = &[
            &PLUS,
            &CHECK_SQUARE,
            &GRIP_VERTICAL,
            &SHIELD,
            &USERS,
            &SERVER,
            &DATABASE,
            &WALLET,
            &CLOCK,
            &BOOKMARK,
            &CALENDAR,
            &SETTINGS,
            &PLUG,
            &LOG_OUT,
            &X,
            &CHECK,
            &SUN,
            &MOON,
            &CHEVRON_LEFT,
            &CHEVRON_RIGHT,
            &ARROW_RIGHT,
            &HOME,
            &ZAP,
            &WIFI,
            &SMARTPHONE,
            &CREDIT_CARD,
            &PIGGY_BANK,
            &UTENSILS,
            &CAR,
            &SHOPPING_BAG,
            &RECEIPT,
            &TAG,
            &SEARCH,
            &EYE,
            &EYE_OFF,
            &REFRESH,
            &TRASH,
            &MONITOR,
            &PANEL_LEFT_CLOSE,
            &PANEL_LEFT_OPEN,
            &USER,
            &KEY_ROUND,
            &ARROW_UP_RIGHT,
            &CONTRAST,
            &MORE_HORIZONTAL,
        ];
        assert_eq!(defined.len(), bundle.icons.len());
        for icon in defined {
            let entry = bundle
                .icons
                .get(icon.name)
                .unwrap_or_else(|| panic!("missing icon '{}' in lucide-icons.json", icon.name));
            assert_eq!(icon.view, entry.view, "viewBox mismatch for '{}'", icon.name);
            assert_eq!(icon.body, entry.body, "SVG body mismatch for '{}'", icon.name);
        }
    }
}
