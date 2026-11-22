//! Canal de atualização e atributos de release.
//! Espelha `packages/shared/src/cliRelease.ts` e `releaseResource.ts`.

use serde_json::Value;

use super::semver::compare_semver_versions;

pub const RELEASES_PAGE_URL: &str = "https://github.com/pingdotgg/t3code/releases";
pub const CHECKSUMS_FILE: &str = "SHA256SUMS";
pub const BASE_URL_ENV: &str = "T3CODE_RELEASE_BASE_URL";
const DEFAULT_BASE: &str = "https://github.com/pingdotgg/t3code/releases/download";
const PLATFORMS: &[&str] = &["darwin-arm64", "linux-arm64", "linux-x64", "win32-arm64", "win32-x64"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliChannel {
    Stable,
    Nightly,
    Preview,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseChannel {
    Dev,
    Stable,
    Nightly,
    Preview,
}

impl ReleaseChannel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Stable => "stable",
            Self::Nightly => "nightly",
            Self::Preview => "preview",
        }
    }
}

pub fn cli_release_channel_of(version: &str) -> CliChannel {
    let Some((main, rest)) = version.split_once('-') else {
        return CliChannel::Stable;
    };
    if main.is_empty() || main.contains('+') {
        return CliChannel::Stable;
    }
    let mut bits = rest.split('.');
    let (Some(kind), Some(date), Some(build)) = (bits.next(), bits.next(), bits.next()) else {
        return CliChannel::Stable;
    };
    if bits.next().is_some() {
        return CliChannel::Stable;
    }
    if date.len() == 8 && date.bytes().all(|byte| byte.is_ascii_digit()) && !build.is_empty() && build.bytes().all(|byte| byte.is_ascii_digit())
    {
        return match kind {
            "nightly" => CliChannel::Nightly,
            "preview" => CliChannel::Preview,
            _ => CliChannel::Stable,
        };
    }
    CliChannel::Stable
}

pub fn release_channel_of(version: &str) -> ReleaseChannel {
    if is_pr_preview(version) {
        return ReleaseChannel::Preview;
    }
    match cli_release_channel_of(version) {
        CliChannel::Stable => ReleaseChannel::Stable,
        CliChannel::Nightly => ReleaseChannel::Nightly,
        CliChannel::Preview => ReleaseChannel::Preview,
    }
}

fn is_pr_preview(version: &str) -> bool {
    let Some((_, rest)) = version.rsplit_once("-pr.") else {
        return false;
    };
    let Some((number, run)) = rest.split_once('.') else {
        return false;
    };
    !number.is_empty()
        && !run.is_empty()
        && number.bytes().all(|byte| byte.is_ascii_digit())
        && run.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn release_resource_attributes(channel: ReleaseChannel, operator: &[(&str, &str)]) -> [(&'static str, String); 2] {
    let operator_value = |key: &str| {
        operator.iter().find(|(candidate, _)| *candidate == key).map(|(_, value)| *value).filter(|value| !value.is_empty())
    };
    let release = operator_value("t3code.release.channel").unwrap_or(channel.as_str()).to_owned();
    let environment = operator_value("deployment.environment.name").unwrap_or(match channel {
        ReleaseChannel::Dev => "development",
        ReleaseChannel::Preview => "staging",
        ReleaseChannel::Stable | ReleaseChannel::Nightly => "production",
    });
    [("t3code.release.channel", release), ("deployment.environment.name", environment.to_owned())]
}

pub fn cli_archive_platform_key(platform: &str, arch: &str) -> Option<&'static str> {
    let key = format!("{platform}-{arch}");
    PLATFORMS.iter().copied().find(|candidate| *candidate == key)
}

pub fn cli_archive_tar_command(platform: &str, system_root: Option<&str>, windir: Option<&str>) -> String {
    if platform != "win32" {
        return "tar".to_owned();
    }
    let root = system_root.or(windir).unwrap_or(r"C:\Windows");
    format!(r"{root}\System32\tar.exe")
}

pub fn cli_archive_file_name(version: &str, platform_key: &str) -> String {
    let extension = if platform_key.starts_with("win32") { "zip" } else { "tar.gz" };
    format!("t3-{version}-{platform_key}.{extension}")
}

pub fn cli_release_download_base_url(version: &str, base_url: Option<&str>) -> String {
    let base = trim_slashes(base_url.unwrap_or("").trim());
    format!("{base}/v{version}")
}

pub fn cli_release_asset_url(version: &str, file_name: &str, base_url: Option<&str>) -> String {
    release_asset_url(&trim_slashes(base_url.unwrap_or("").trim()), &[&format!("v{version}"), file_name])
}

pub fn release_asset_url(base_url: &str, segments: &[&str]) -> String {
    let (without_hash, _) = base_url.split_once('#').unwrap_or((base_url, ""));
    let (before_query, query) = without_hash.split_once('?').unwrap_or((without_hash, ""));
    let path = before_query.trim_end_matches('/');
    let mut out = path.to_owned();
    for segment in segments {
        out.push('/');
        out.push_str(&encode_uri_component(segment));
    }
    if !query.is_empty() {
        out.push('?');
        out.push_str(query);
    }
    out
}

pub fn parse_checksums(text: &str) -> Vec<(String, String)> {
    let mut checksums = Vec::new();
    for line in text.split(['\n', '\r']) {
        let line = line.trim();
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(name) = parts.next() else { continue };
        if parts.next().is_some() || hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            continue;
        }
        let name = name.strip_prefix('*').unwrap_or(name);
        if name.is_empty() {
            continue;
        }
        checksums.push((name.to_owned(), hash.to_ascii_lowercase()));
    }
    checksums
}

pub fn crosses_release_track(from_version: &str, to_version: &str) -> bool {
    let from = cli_release_channel_of(from_version);
    let to = cli_release_channel_of(to_version);
    from != to && from != CliChannel::Preview && to != CliChannel::Preview
}

pub fn desktop_update_channel_of(version: &str) -> &'static str {
    if cli_release_channel_of(version) == CliChannel::Nightly { "nightly" } else { "latest" }
}

pub fn update_feed_file_name(channel: &str, platform: &str, arch: &str) -> String {
    if platform == "darwin" {
        format!("{channel}-mac.yml")
    } else if platform == "linux" {
        if arch == "arm64" { format!("{channel}-linux-arm64.yml") } else { format!("{channel}-linux.yml") }
    } else {
        format!("{channel}.yml")
    }
}

pub fn accepts_track_switch_release(found: &str, channel: &str, checked: &str) -> bool {
    let expected = if channel == "nightly" { CliChannel::Nightly } else { CliChannel::Stable };
    cli_release_channel_of(found) == expected && compare_semver_versions(found, checked) >= 0
}

pub fn cli_release_index_page_url(page: u32) -> String {
    format!("https://api.github.com/repos/pingdotgg/t3code/releases?per_page=100&page={page}")
}

pub fn newest_cli_release_version<'a>(releases: &'a [(&'a str, bool)], channel: CliChannel) -> Option<&'a str> {
    for (tag, draft) in releases {
        if *draft {
            continue;
        }
        let Some(version) = tag.strip_prefix('v') else { continue };
        if !version_shape(version) {
            continue;
        }
        if cli_release_channel_of(version) == channel {
            return Some(version);
        }
    }
    None
}

pub fn npm_release_database_migration(manifest: &Value) -> Option<i64> {
    let number = manifest.get("t3code")?.get("databaseMigration")?;
    number.as_i64().filter(|value| number.as_f64() == Some(*value as f64))
}

fn version_shape(version: &str) -> bool {
    let (main, pre) = version.split_once('-').map(|(main, pre)| (main, Some(pre))).unwrap_or((version, None));
    let parts: Vec<&str> = main.split('.').collect();
    let ok = parts.len() == 3 && parts.iter().all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
    ok && pre.is_none_or(|pre| !pre.is_empty() && pre.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.')))
}

fn trim_slashes(value: &str) -> String {
    let trimmed = value.trim();
    let base = if trimmed.is_empty() { DEFAULT_BASE } else { trimmed };
    base.trim_end_matches('/').to_owned()
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(*byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
