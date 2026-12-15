//! `sanitised()`: what the app does to its settings each time it reads or writes them (`PreferencesRepository`),
//! written by hand, since no serializer says it. Each value outside what the app shows is put back inside it.

use crate::deck::legality;
use crate::kotlin;
use crate::kotlinx::Map;
use crate::stored::generated::{AiPrefs, NeuePreferences, OperatorPrefs, Route, RoutePrefs, SleepProfile, TierPrefs};

/// `coerceIn` for floats: below the least the least, above the most the most.
fn coerce(value: f32, least: f32, most: f32) -> f32 {
    if value < least {
        least
    } else if value > most {
        most
    } else {
        value
    }
}

/// `String.take(n)`: the first `n` UTF-16 units. A pair cut in two loses its first half here, where Kotlin keeps it
/// alone (and SQLite's UTF-8 then writes it as a question mark).
fn take(text: &str, n: usize) -> String {
    let mut units = 0;
    let mut out = String::new();
    for c in text.chars() {
        units += c.len_utf16();
        if units > n {
            break;
        }
        out.push(c);
    }
    out
}

/// `value.takeIf { it in allowed } ?: fallback`.
fn one_of(value: String, allowed: &[&str], fallback: &str) -> String {
    if allowed.contains(&value.as_str()) { value } else { fallback.to_string() }
}

/// `ifBlank { fallback }`.
fn unless_blank(value: String, fallback: &str) -> String {
    if kotlin::is_blank(&value) { fallback.to_string() } else { value }
}

/// `GroupArrangement`'s names.
const ARRANGEMENTS: &[&str] = &["AS_IS", "FITTED", "SEPARATE"];

/// `NeuePreferences.SCALES`' first and last.
const SCALES: (f32, f32) = (0.875, 2.0);

/// `NeuePreferences.TEXT_SCALES`.
const TEXT_SCALES: [f32; 3] = [1.0, 1.15, 1.3];

impl NeuePreferences {
    /// `NeuePreferences.sanitised()`.
    #[must_use]
    pub fn sanitised(self) -> Self {
        let finite_or = |value: f32, least: f32, most: f32, fallback: f32| {
            if value.is_finite() { coerce(value, least, most) } else { fallback }
        };
        let legal = kotlin::trim(&self.legal_as_of);
        Self {
            legal_as_of: if legality::is_date(legal) { legal.to_string() } else { String::new() },
            genesys_cap: self.genesys_cap.clamp(10, 1000),
            scale: finite_or(self.scale, SCALES.0, SCALES.1, 1.0),
            pool_width: finite_or(self.pool_width, 280.0, 960.0, 440.0),
            inspector_width: finite_or(self.inspector_width, 320.0, 640.0, 400.0),
            pool_columns: if self.pool_columns <= 0 { 0 } else { self.pool_columns.clamp(2, 12) },
            foil: unless_blank(self.foil, "holo"),
            foil_names: unless_blank(self.foil_names, "foil"),
            contrast: one_of(self.contrast, &["high"], "standard"),
            look: self.look.map(|look| kotlin::trim(&look).to_string()).filter(|look| !kotlin::is_blank(look)),
            group_palette: unless_blank(self.group_palette, "prism"),
            shot_style: one_of(self.shot_style, &["list"], "picture"),
            siding_view: one_of(self.siding_view, &["list"], "art"),
            deck_zoom: finite_or(self.deck_zoom, 0.4, 1.0, 1.0),
            group_gap: finite_or(self.group_gap, 0.4, 3.0, 1.0),
            group_arrangement: one_of(self.group_arrangement, ARRANGEMENTS, "FITTED"),
            siding_arrangement: one_of(self.siding_arrangement, ARRANGEMENTS, "FITTED"),
            covers: Map(self
                .covers
                .0
                .into_iter()
                .map(|(deck, cards)| {
                    let mut once: Vec<i32> = Vec::new();
                    for card in cards {
                        if !once.contains(&card) {
                            once.push(card);
                        }
                    }
                    let keep = once.len().saturating_sub(3);
                    (deck, once.split_off(keep))
                })
                .filter(|(_, cards)| !cards.is_empty())
                .collect()),
            arts: Map(self.arts.0.into_iter().filter(|(card, art)| card != art).collect()),
            orientation: self.orientation.filter(|o| ["portrait", "landscape", "auto"].contains(&o.as_str())),
            phone_dock_stop: one_of(self.phone_dock_stop, &["PEEK", "HALF", "FULL"], "HALF"),
            phone_card_size: one_of(self.phone_card_size, &["STANDARD", "LARGE", "COMPACT"], "STANDARD"),
            // The nearest of the three, the first of two as near.
            text_scale: self.text_scale.filter(|t| t.is_finite()).map(|t| {
                TEXT_SCALES
                    .iter()
                    .copied()
                    .fold(TEXT_SCALES[0], |best, s| if (s - t).abs() < (best - t).abs() { s } else { best })
            }),
            ai: self.ai.sanitised(),
            operator: self.operator.sanitised(),
            window: self.window.filter(|w| {
                w.x.is_finite()
                    && w.y.is_finite()
                    && w.width.is_finite()
                    && w.height.is_finite()
                    && w.width >= 1024.0
                    && w.height >= 680.0
            }),
            ..self
        }
    }
}

impl AiPrefs {
    /// `AiPrefs.sanitised()`.
    #[must_use]
    pub fn sanitised(self) -> Self {
        let active = self.active.filter(|id| self.connections.iter().any(|c| c.id == *id));
        let mut connections = Vec::new();
        for connection in self.connections {
            if !connections.iter().any(|c: &crate::stored::generated::AiConnection| c.id == connection.id) {
                connections.push(connection);
            }
        }
        Self {
            name: unless_blank(take(kotlin::trim(&self.name), 24), "Ai"),
            panel_width: if self.panel_width.is_finite() { coerce(self.panel_width, 320.0, 720.0) } else { 400.0 },
            effort: one_of(self.effort, &["", "low", "medium", "high", "xhigh", "max"], ""),
            active,
            connections,
            show_reasoning: one_of(self.show_reasoning, &["folded", "open", "hidden"], "folded"),
            tune_intensity: one_of(self.tune_intensity, &["quick", "standard", "deep"], "standard"),
            voice_model: one_of(self.voice_model, &["tiny.en", "base.en", "small.en", "base"], "base.en"),
            speak_replies: one_of(self.speak_replies, &["talk", "never"], "talk"),
            speech_rate: if self.speech_rate.is_finite() { coerce(self.speech_rate, 0.5, 2.0) } else { 1.0 },
            persona: one_of(self.persona, &["ai", "chessy"], "ai"),
            uses: self.uses.max(0),
            takeover: one_of(self.takeover, &["none", "seen"], "none"),
            chessy_gifts: Map(self
                .chessy_gifts
                .0
                .into_iter()
                .filter(|(gift, count)| !kotlin::is_blank(gift) && *count > 0)
                .collect()),
            tiers: self.tiers.sanitised(),
            routes: self.routes.sanitised(),
            sleep: self.sleep.sanitised(),
            ..self
        }
    }
}

impl TierPrefs {
    /// `TierPrefs.sanitised()`.
    #[must_use]
    pub fn sanitised(self) -> Self {
        const POLICIES: &[&str] = &["allow", "ask", "off"];
        Self {
            write: one_of(self.write, POLICIES, "allow"),
            outward: one_of(self.outward, POLICIES, "allow"),
            destructive: one_of(self.destructive, &["off"], "ask"),
        }
    }
}

/// `Routes.EFFORTS`, which `SleepProfile.EFFORTS` repeats.
const EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];

impl RoutePrefs {
    /// `RoutePrefs.sanitised()`.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self {
            preset: one_of(self.preset, &["same", "balanced", "best", "cheapest", "custom"], "same"),
            roles: Map(self
                .roles
                .0
                .into_iter()
                .filter(|(role, _)| ["scout", "worker", "advisor"].contains(&role.as_str()))
                .map(|(role, r)| {
                    let family = kotlin::lowercase(kotlin::trim(&r.family));
                    let route = Route {
                        connection: take(kotlin::trim(&r.connection), 80),
                        family: one_of(family, &["haiku", "sonnet", "opus", "fable"], ""),
                        model: take(kotlin::trim(&r.model), 120),
                        effort: one_of(r.effort, EFFORTS, ""),
                    };
                    (role, route)
                })
                .collect()),
        }
    }
}

impl SleepProfile {
    /// `SleepProfile.sanitised()`.
    #[must_use]
    pub fn sanitised(self) -> Self {
        let dollars =
            if self.dollars.is_finite() && self.dollars > 0.0 { self.dollars.clamp(0.01, 1_000.0) } else { 0.0 };
        let out = Self {
            minutes: self.minutes.clamp(1, 240),
            dollars,
            connection: take(kotlin::trim(&self.connection), 80),
            effort: one_of(self.effort, EFFORTS, "medium"),
            ..self
        };
        if !out.merges && !out.distils { Self { merges: true, ..out } } else { out }
    }
}

impl OperatorPrefs {
    /// `OperatorPrefs.sanitised()`.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self {
            port: if (1024..=65535).contains(&self.port) { self.port } else { 47617 },
            hostname: host(&self.hostname).unwrap_or_default(),
            ..self
        }
    }
}

/// `OperatorDoor.host`: a host name typed with or without its scheme and path, in lower case; none for one that is
/// empty, longer than 253 units, or holds anything but letters, digits, dots and hyphens.
fn host(typed: &str) -> Option<String> {
    let trimmed = kotlin::trim(typed);
    let bare = trimmed.strip_prefix("https://").unwrap_or(trimmed);
    let bare = bare.strip_prefix("http://").unwrap_or(bare);
    let h = kotlin::lowercase(bare.split('/').next().unwrap_or(""));
    let units: Vec<u16> = h.encode_utf16().collect();
    let allowed = |u: u16| kotlin::is_letter_or_digit(u) || u == u16::from(b'.') || u == u16::from(b'-');
    if units.is_empty() || units.len() > 253 || !units.iter().all(|u| allowed(*u)) {
        return None;
    }
    Some(h)
}
