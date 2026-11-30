//! CustomProfile (Endcord `src/plugins/customProfile`, GPL-3.0-or-later):
//! Local + shared custom profiles compatible with Endcord's `ecp1 ` Discord-channel sync protocol.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Endcord server and profiles channel for sharing `ecp1 ` profiles across Endcord & Gravity users.
pub(crate) const PROFILES_GUILD_ID: u64 = 1_543_323_763_695_820_942;
pub(crate) const PROFILES_CHANNEL_ID: u64 = 1_575_191_153_672_986_694;
pub(crate) const PROFILES_INVITE_URL: &str = "https://discord.gg/endcord";

/// Wire prefix for every shared CustomProfile message (`ecp1 <compact JSON>`).
pub(crate) const PREFIX: &str = "ecp1 ";
const MAX_CONTENT: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NameplateData {
    pub sku_id: String,
    pub asset: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub palette: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DisplayNameStyles {
    pub font_id: u32,
    pub effect_id: u32,
    #[serde(default)]
    pub colors: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CustomProfileData {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_color2: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pronouns: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub badge_flags: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nitro: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nitro_level: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nitro_since: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boost_months: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_badge_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tiered_badges: Option<BTreeMap<String, u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decoration_asset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_effect_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_frame_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nameplate: Option<NameplateData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name_styles: Option<DisplayNameStyles>,
}

impl CustomProfileData {
    pub(crate) fn is_empty(&self) -> bool {
        self.username.is_none()
            && self.global_name.is_none()
            && self.avatar.is_none()
            && self.banner.is_none()
            && self.bio.is_none()
            && self.pronouns.is_none()
            && self.accent_color.is_none()
            && self.accent_color2.is_none()
            && self.decoration_asset.is_none()
            && self.profile_effect_id.is_none()
            && self.profile_frame_id.is_none()
            && self.nameplate.is_none()
            && self.display_name_styles.is_none()
            && self.badge_flags.is_none_or(|f| f == 0)
            && self.custom_badge_ids.as_ref().is_none_or(Vec::is_empty)
            && self.tiered_badges.as_ref().is_none_or(BTreeMap::is_empty)
            && self.nitro_level.is_none()
            && self.boost_months.is_none()
            && self.nitro != Some(true)
            && self.old_name.is_none()
            && self.created_at.is_none()
    }

    pub(crate) fn theme_colors(&self) -> Option<(u32, u32)> {
        match (self.accent_color, self.accent_color2) {
            (Some(a), Some(b)) => Some((a & 0x00FF_FFFF, b & 0x00FF_FFFF)),
            (Some(a), None) => Some((a & 0x00FF_FFFF, a & 0x00FF_FFFF)),
            (None, Some(b)) => Some((b & 0x00FF_FFFF, b & 0x00FF_FFFF)),
            (None, None) => None,
        }
    }
}

fn is_unprintable(ch: char, allow_newline: bool) -> bool {
    let c = ch as u32;
    if allow_newline && c == 0x0A {
        return false;
    }
    matches!(
        c,
        0x0000..=0x001F
            | 0x007F..=0x009F
            | 0x200B
            | 0x200C
            | 0x200E
            | 0x200F
            | 0x2028..=0x202E
            | 0x2060..=0x2064
            | 0x2066..=0x206F
            | 0xFEFF
    )
}

fn clean_text(value: Option<&Value>, max: usize, allow_newline: bool) -> Option<String> {
    let raw = value?.as_str()?;
    if raw.chars().count() > max {
        return None;
    }
    let cleaned: String = raw
        .chars()
        .filter(|&c| !is_unprintable(c, allow_newline))
        .collect();
    if cleaned.trim().is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn clean_u32(value: Option<&Value>, min: u32, max: u32) -> Option<u32> {
    let n = value?.as_u64()?;
    let n = u32::try_from(n).ok()?;
    (min..=max).contains(&n).then_some(n)
}

/// Validates Discord CDN URLs allowed in shared `ecp1 ` profiles (matching Endcord's `DISCORD_CDN` allowlist).
pub(crate) fn is_discord_cdn_url(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://cdn.discordapp.com/")
        .or_else(|| url.strip_prefix("https://media.discordapp.net/"));
    let Some(rest) = rest else {
        return false;
    };
    !rest.is_empty()
        && rest.len() <= 600
        && rest.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b'_' | b'-' | b'.' | b'/' | b'?' | b'=' | b'&' | b'%')
        })
}

/// Validates a local avatar/banner URL entered by the user (https:// or Discord CDN).
pub(crate) fn is_safe_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    (trimmed.starts_with("https://") || trimmed.starts_with("http://"))
        && trimmed.len() <= 1024
        && !trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn clean_token(value: Option<&Value>, max: usize) -> Option<String> {
    let s = value?.as_str()?;
    if s.is_empty() || s.len() > max {
        return None;
    }
    s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        .then(|| s.to_owned())
}

fn clean_snowflake(value: Option<&Value>) -> Option<String> {
    let s = value?.as_str()?;
    (!s.is_empty() && s.len() <= 25 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.to_owned())
}

/// Sanitizes an untrusted JSON object from an `ecp1 ` message into a safe [`CustomProfileData`].
pub(crate) fn sanitize_shared(raw: &Value) -> Option<CustomProfileData> {
    let obj = raw.as_object()?;
    let mut out = CustomProfileData {
        username: clean_text(obj.get("username"), 32, false),
        global_name: clean_text(obj.get("globalName"), 32, false),
        bio: clean_text(obj.get("bio"), 400, true),
        pronouns: clean_text(obj.get("pronouns"), 40, false),
        old_name: clean_text(obj.get("oldName"), 32, false),
        avatar: obj
            .get("avatar")
            .and_then(Value::as_str)
            .filter(|u| is_discord_cdn_url(u))
            .map(str::to_owned),
        banner: obj
            .get("banner")
            .and_then(Value::as_str)
            .filter(|u| is_discord_cdn_url(u))
            .map(str::to_owned),
        accent_color: clean_u32(obj.get("accentColor"), 0, 0x00FF_FFFF),
        accent_color2: clean_u32(obj.get("accentColor2"), 0, 0x00FF_FFFF),
        badge_flags: clean_u32(obj.get("badgeFlags"), 1, 0x7FFF_FFFF),
        nitro_level: clean_u32(obj.get("nitroLevel"), 0, 20),
        boost_months: clean_u32(obj.get("boostMonths"), 0, 30),
        nitro: obj.get("nitro").and_then(Value::as_bool),
        decoration_asset: clean_token(obj.get("decorationAsset"), 80),
        profile_effect_id: clean_snowflake(obj.get("profileEffectId")),
        profile_frame_id: clean_snowflake(obj.get("profileFrameId")),
        ..Default::default()
    };

    if let Some(plate) = obj.get("nameplate").and_then(Value::as_object)
        && let (Some(sku_id), Some(asset)) = (
            clean_snowflake(plate.get("skuId")),
            plate
                .get("asset")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && s.len() <= 160 && !s.contains(".."))
                .map(str::to_owned),
        )
    {
        out.nameplate = Some(NameplateData {
            sku_id,
            asset,
            label: clean_text(plate.get("label"), 80, false),
            palette: plate
                .get("palette")
                .and_then(Value::as_str)
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 40
                        && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
                })
                .map(str::to_owned),
        });
    }

    if let Some(styles) = obj.get("displayNameStyles").and_then(Value::as_object)
        && let (Some(font_id), Some(effect_id), Some(raw_colors)) = (
            clean_u32(styles.get("fontId"), 0, 1_000_000),
            clean_u32(styles.get("effectId"), 0, 1_000_000),
            styles.get("colors").and_then(Value::as_array),
        )
        && raw_colors.len() <= 4
    {
        let colors: Vec<u32> = raw_colors
            .iter()
            .filter_map(|v| clean_u32(Some(v), 0, 0x00FF_FFFF))
            .collect();
        out.display_name_styles = Some(DisplayNameStyles {
            font_id,
            effect_id,
            colors,
        });
    }

    (!out.is_empty()).then_some(out)
}

/// Parses an Endcord `ecp1 <json>` profile message, resolving `att:<filename>` references against attachments.
pub(crate) fn read_profile_message(
    content: &str,
    attachments: &[(String, String)],
) -> Option<CustomProfileData> {
    let json_part = content.strip_prefix(PREFIX)?;
    let mut raw: Value = serde_json::from_str(json_part).ok()?;
    if let Some(obj) = raw.as_object_mut() {
        for key in ["avatar", "banner"] {
            if let Some(reference) = obj.get(key).and_then(Value::as_str)
                && let Some(filename) = reference.strip_prefix("att:")
            {
                if let Some((_, url)) = attachments.iter().find(|(name, _)| name == filename) {
                    obj.insert(key.to_owned(), Value::String(url.clone()));
                } else {
                    obj.remove(key);
                }
            }
        }
    }
    sanitize_shared(&raw)
}

/// Encodes a [`CustomProfileData`] into an Endcord-compatible `ecp1 <json>` message (<= 2000 chars).
pub(crate) fn write_profile_message(data: &CustomProfileData) -> Option<String> {
    let mut val = serde_json::to_value(data).ok()?;
    let obj = val.as_object_mut()?;
    // Only share Discord CDN picture links (never leak third-party URLs to other users).
    for key in ["avatar", "banner"] {
        let keep = obj
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(is_discord_cdn_url);
        if !keep {
            obj.remove(key);
        }
    }
    if obj.is_empty() {
        return None;
    }
    let mut content = format!("{PREFIX}{}", serde_json::to_string(obj).ok()?);
    if content.len() > MAX_CONTENT
        && let Some(bio) = obj.get("bio").and_then(Value::as_str).map(str::to_owned)
    {
        let excess = content.len() - MAX_CONTENT + 1;
        let trimmed: String = bio
            .chars()
            .take(bio.chars().count().saturating_sub(excess))
            .collect();
        if trimmed.is_empty() {
            obj.remove("bio");
        } else {
            obj.insert("bio".to_owned(), Value::String(trimmed));
        }
        content = format!("{PREFIX}{}", serde_json::to_string(obj).ok()?);
    }
    if content.len() > MAX_CONTENT {
        obj.remove("bio");
        content = format!("{PREFIX}{}", serde_json::to_string(obj).ok()?);
    }
    (content.len() <= MAX_CONTENT).then_some(content)
}

/// Formats a `#RRGGBB` string into a 24-bit RGB integer.
pub(crate) fn parse_hex_rgb(input: &str) -> Option<u32> {
    let hex = input.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

pub(crate) fn format_hex_rgb(rgb: u32) -> String {
    format!("#{:06X}", rgb & 0x00FF_FFFF)
}

/// Returns the Discord CDN URL for a preset avatar decoration asset hash.
pub(crate) fn decoration_cdn_url(asset: &str) -> String {
    format!("https://cdn.discordapp.com/avatar-decoration-presets/{asset}.png?size=96&passthrough=true")
}

#[allow(dead_code)]
fn _keep_map_import(_: Map<String, Value>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_ecp1_profile_messages_and_sanitizes_urls() {
        let profile = CustomProfileData {
            global_name: Some("Gravity User".into()),
            username: Some("gravity".into()),
            bio: Some("Hello from Gravity!\nLine 2".into()),
            pronouns: Some("they/them".into()),
            avatar: Some("https://cdn.discordapp.com/avatars/123/abc.png".into()),
            banner: Some("https://evil.example/tracker.png".into()),
            accent_color: Some(0x5865F2),
            accent_color2: Some(0xEB459E),
            decoration_asset: Some("a_1234567890abcdef".into()),
            ..Default::default()
        };

        let wire = write_profile_message(&profile).expect("wire message");
        assert!(wire.starts_with(PREFIX));
        assert!(!wire.contains("evil.example"));

        let parsed = read_profile_message(&wire, &[]).expect("parsed");
        assert_eq!(parsed.global_name.as_deref(), Some("Gravity User"));
        assert_eq!(parsed.bio.as_deref(), Some("Hello from Gravity!\nLine 2"));
        assert_eq!(parsed.pronouns.as_deref(), Some("they/them"));
        assert_eq!(parsed.theme_colors(), Some((0x5865F2, 0xEB459E)));
        assert_eq!(
            parsed.avatar.as_deref(),
            Some("https://cdn.discordapp.com/avatars/123/abc.png")
        );
        assert_eq!(parsed.banner, None);
        assert_eq!(
            parsed.decoration_asset.as_deref(),
            Some("a_1234567890abcdef")
        );
    }

    #[test]
    fn resolves_attachment_references_in_ecp1_messages() {
        let msg = r#"ecp1 {"avatar":"att:avatar.png","banner":"att:banner.gif","pronouns":"she/her"}"#;
        let attachments = vec![
            (
                "avatar.png".to_owned(),
                "https://cdn.discordapp.com/attachments/1/2/avatar.png".to_owned(),
            ),
            (
                "banner.gif".to_owned(),
                "https://media.discordapp.net/attachments/1/2/banner.gif".to_owned(),
            ),
        ];
        let parsed = read_profile_message(msg, &attachments).expect("parsed");
        assert_eq!(
            parsed.avatar.as_deref(),
            Some("https://cdn.discordapp.com/attachments/1/2/avatar.png")
        );
        assert_eq!(
            parsed.banner.as_deref(),
            Some("https://media.discordapp.net/attachments/1/2/banner.gif")
        );
        assert_eq!(parsed.pronouns.as_deref(), Some("she/her"));
    }
}
