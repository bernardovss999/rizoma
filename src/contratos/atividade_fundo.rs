//! Perfis de atividade em segundo plano (`packages/shared/src/backgroundActivitySettings.ts`).

pub const DEFAULT_PROFILE: &str = "balanced";
pub const DEFAULT_FETCH_MS: u64 = 30_000;
pub const DEFAULT_HEALTH_MS: u64 = 5 * 60_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedActivity {
    pub profile: String,
    pub fetch_ms: u64,
    pub health_ms: u64,
    pub power_active_ms: u64,
    pub power_idle_ms: u64,
    pub pause_locked: bool,
    pub pause_host_low: bool,
    pub pause_client_low: bool,
    pub pause_battery: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActivityOverrides {
    pub fetch_ms: Option<u64>,
    pub health_ms: Option<u64>,
    pub power_active_ms: Option<u64>,
    pub power_idle_ms: Option<u64>,
    pub pause_locked: Option<bool>,
    pub pause_host_low: Option<bool>,
    pub pause_client_low: Option<bool>,
    pub pause_battery: Option<bool>,
}

impl ActivityOverrides {
    pub fn is_empty(&self) -> bool {
        self.fetch_ms.is_none()
            && self.health_ms.is_none()
            && self.power_active_ms.is_none()
            && self.power_idle_ms.is_none()
            && self.pause_locked.is_none()
            && self.pause_host_low.is_none()
            && self.pause_client_low.is_none()
            && self.pause_battery.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivitySettings {
    pub profile: String,
    pub base_profile: Option<String>,
    pub overrides: ActivityOverrides,
}

pub fn preset(profile: &str) -> Option<ResolvedActivity> {
    let resolved = match profile {
        "performance" => ResolvedActivity {
            profile: profile.to_owned(),
            fetch_ms: 15_000,
            health_ms: 60_000,
            power_active_ms: 30_000,
            power_idle_ms: 2 * 60_000,
            pause_locked: true,
            pause_host_low: false,
            pause_client_low: false,
            pause_battery: false,
        },
        "balanced" => ResolvedActivity {
            profile: profile.to_owned(),
            fetch_ms: DEFAULT_FETCH_MS,
            health_ms: DEFAULT_HEALTH_MS,
            power_active_ms: 30_000,
            power_idle_ms: 5 * 60_000,
            pause_locked: true,
            pause_host_low: true,
            pause_client_low: true,
            pause_battery: false,
        },
        "battery-saver" => ResolvedActivity {
            profile: profile.to_owned(),
            fetch_ms: 0,
            health_ms: 15 * 60_000,
            power_active_ms: 60_000,
            power_idle_ms: 10 * 60_000,
            pause_locked: true,
            pause_host_low: true,
            pause_client_low: true,
            pause_battery: true,
        },
        _ => return None,
    };
    Some(resolved)
}

pub fn base_profile(settings: &ActivitySettings) -> String {
    if settings.profile == "custom" {
        settings.base_profile.clone().unwrap_or_else(|| DEFAULT_PROFILE.to_owned())
    } else {
        settings.profile.clone()
    }
}

pub fn resolve_activity(settings: &ActivitySettings) -> Option<ResolvedActivity> {
    let base = base_profile(settings);
    let mut resolved = preset(&base)?;
    if settings.profile == "custom" {
        let over = &settings.overrides;
        if let Some(value) = over.fetch_ms {
            resolved.fetch_ms = value;
        }
        if let Some(value) = over.health_ms {
            resolved.health_ms = value;
        }
        if let Some(value) = over.power_active_ms {
            resolved.power_active_ms = value;
        }
        if let Some(value) = over.power_idle_ms {
            resolved.power_idle_ms = value;
        }
        if let Some(value) = over.pause_locked {
            resolved.pause_locked = value;
        }
        if let Some(value) = over.pause_host_low {
            resolved.pause_host_low = value;
        }
        if let Some(value) = over.pause_client_low {
            resolved.pause_client_low = value;
        }
        if let Some(value) = over.pause_battery {
            resolved.pause_battery = value;
        }
    }
    resolved.profile = base;
    Some(resolved)
}

pub fn normalize_activity(settings: &ActivitySettings) -> Option<ActivitySettings> {
    if settings.profile != "custom" {
        return Some(ActivitySettings {
            profile: settings.profile.clone(),
            base_profile: None,
            overrides: ActivityOverrides::default(),
        });
    }
    let resolved = resolve_activity(settings)?;
    let mut profiles = vec![base_profile(settings), "balanced".into(), "performance".into(), "battery-saver".into()];
    profiles.dedup();
    for profile in profiles {
        let Some(candidate) = preset(&profile) else { continue };
        if same_intervals(&resolved, &candidate) {
            return Some(ActivitySettings {
                profile,
                base_profile: None,
                overrides: ActivityOverrides::default(),
            });
        }
    }
    let base = base_profile(settings);
    let preset = preset(&base)?;
    Some(ActivitySettings {
        profile: "custom".into(),
        base_profile: Some(base),
        overrides: ActivityOverrides {
            fetch_ms: (resolved.fetch_ms != preset.fetch_ms).then_some(resolved.fetch_ms),
            health_ms: (resolved.health_ms != preset.health_ms).then_some(resolved.health_ms),
            power_active_ms: (resolved.power_active_ms != preset.power_active_ms).then_some(resolved.power_active_ms),
            power_idle_ms: (resolved.power_idle_ms != preset.power_idle_ms).then_some(resolved.power_idle_ms),
            pause_locked: (resolved.pause_locked != preset.pause_locked).then_some(resolved.pause_locked),
            pause_host_low: (resolved.pause_host_low != preset.pause_host_low).then_some(resolved.pause_host_low),
            pause_client_low: (resolved.pause_client_low != preset.pause_client_low).then_some(resolved.pause_client_low),
            pause_battery: (resolved.pause_battery != preset.pause_battery).then_some(resolved.pause_battery),
        },
    })
}

/// Quando o bloco novo ainda é o padrão e os intervalos legados divergem, eles mandam.
pub fn resolve_server_activity(background: &ActivitySettings, legacy_profile: &str, fetch_ms: u64, health_ms: u64) -> Option<ResolvedActivity> {
    let is_default = background.profile == DEFAULT_PROFILE && background.base_profile.is_none() && background.overrides.is_empty();
    let legacy = preset(legacy_profile)?;
    let legacy_diverges = legacy_profile != DEFAULT_PROFILE || fetch_ms != DEFAULT_FETCH_MS || health_ms != DEFAULT_HEALTH_MS;
    if is_default && legacy_diverges {
        let matches_legacy = fetch_ms == legacy.fetch_ms && health_ms == legacy.health_ms;
        return resolve_activity(&ActivitySettings {
            profile: if matches_legacy { legacy_profile.to_owned() } else { "custom".into() },
            base_profile: Some(legacy_profile.to_owned()),
            overrides: ActivityOverrides {
                fetch_ms: (fetch_ms != legacy.fetch_ms).then_some(fetch_ms),
                health_ms: (health_ms != legacy.health_ms).then_some(health_ms),
                ..ActivityOverrides::default()
            },
        });
    }
    resolve_activity(background)
}

fn same_intervals(left: &ResolvedActivity, right: &ResolvedActivity) -> bool {
    left.fetch_ms == right.fetch_ms
        && left.health_ms == right.health_ms
        && left.power_active_ms == right.power_active_ms
        && left.power_idle_ms == right.power_idle_ms
        && left.pause_locked == right.pause_locked
        && left.pause_host_low == right.pause_host_low
        && left.pause_client_low == right.pause_client_low
        && left.pause_battery == right.pause_battery
}
