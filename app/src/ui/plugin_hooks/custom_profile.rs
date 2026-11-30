//! CustomProfile (Endcord `src/plugins/customProfile`, GPL-3.0-or-later):
//! Local and shared custom profiles with full `ecp1 ` wire compatibility with Endcord.

use super::super::{Root, color, editor_style};
use crate::editor::Editor;
use crate::plugins::State;
use crate::plugins::custom_profile::{
    self, CustomProfileData, PROFILES_CHANNEL_ID, PROFILES_GUILD_ID, PROFILES_INVITE_URL,
};
use dc_state::Id;
use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, linear_color_stop, linear_gradient, prelude::*, px, rgba,
};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;

const ID: &str = "CustomProfile";
const LOCAL_STORAGE_KEY: &str = "plugin-custom-profile-local";
const SHARED_STORAGE_KEY: &str = "plugin-custom-profile-shared";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Settings {
    show_others: bool,
}

fn settings_of(state: &State) -> Option<Settings> {
    if !state.is_on(ID) {
        return None;
    }
    Some(Settings {
        show_others: state.value(ID, "showOthers") != Value::Bool(false),
    })
}

fn current() -> Option<Settings> {
    if crate::plugins::bypassed() {
        return None;
    }
    crate::plugins::with(settings_of)
}

#[derive(Default)]
struct Store {
    loaded: bool,
    local: HashMap<Id, CustomProfileData>,
    shared: HashMap<Id, (u64, CustomProfileData)>,
    status: String,
}

impl Store {
    fn ensure_loaded(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Some(Value::Object(map)) = crate::storage::get(LOCAL_STORAGE_KEY) {
            for (k, v) in map {
                if let (Ok(id), Ok(data)) = (k.parse::<Id>(), serde_json::from_value::<CustomProfileData>(v))
                    && !data.is_empty()
                {
                    self.local.insert(id, data);
                }
            }
        }
        if let Some(Value::Object(map)) = crate::storage::get(SHARED_STORAGE_KEY) {
            for (k, v) in map {
                if let Ok(id) = k.parse::<Id>()
                    && let Some(msg_id) = v.get("m").and_then(Value::as_u64)
                    && let Some(raw_d) = v.get("d")
                    && let Some(data) = custom_profile::sanitize_shared(raw_d)
                {
                    self.shared.insert(id, (msg_id, data));
                }
            }
        }
    }

    fn save_local(&self) {
        let mut map = serde_json::Map::new();
        for (&id, data) in &self.local {
            if let Ok(val) = serde_json::to_value(data) {
                map.insert(id.to_string(), val);
            }
        }
        crate::storage::set(LOCAL_STORAGE_KEY, Value::Object(map));
    }

    fn save_shared(&self) {
        let mut map = serde_json::Map::new();
        for (&id, (msg_id, data)) in &self.shared {
            if let Ok(val) = serde_json::to_value(data) {
                map.insert(id.to_string(), json!({ "m": msg_id, "d": val }));
            }
        }
        crate::storage::set(SHARED_STORAGE_KEY, Value::Object(map));
    }
}

struct CardInputs {
    account: Option<Id>,
    global_name: Entity<Editor>,
    username: Entity<Editor>,
    avatar: Entity<Editor>,
    banner: Entity<Editor>,
    bio: Entity<Editor>,
    pronouns: Entity<Editor>,
    primary: Entity<Editor>,
    accent: Entity<Editor>,
    decoration: Entity<Editor>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::new(Store::default());
    static CARD_INPUTS: RefCell<Option<CardInputs>> = const { RefCell::new(None) };
}

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    STORE.with(|cell| {
        let mut store = cell.borrow_mut();
        store.ensure_loaded();
        f(&mut store)
    })
}

fn effective_profile(user: Id) -> Option<CustomProfileData> {
    let settings = current()?;
    with_store(|store| {
        if let Some(local) = store.local.get(&user) {
            return Some(local.clone());
        }
        if settings.show_others {
            return store.shared.get(&user).map(|(_, d)| d.clone());
        }
        None
    })
}

pub(in crate::ui) fn avatar_url(user: Id) -> Option<String> {
    effective_profile(user)?.avatar
}

pub(in crate::ui) fn banner_url(user: Id) -> Option<String> {
    effective_profile(user)?.banner
}

pub(in crate::ui) fn decoration_source(user: Id) -> Option<(String, String)> {
    let asset = effective_profile(user)?.decoration_asset?;
    let url = custom_profile::decoration_cdn_url(&asset);
    Some((format!("custom-profile-decor:{asset}"), url))
}

pub(in crate::ui) fn theme_colors(user: Id) -> Option<(u32, u32)> {
    effective_profile(user)?.theme_colors()
}

pub(in crate::ui) fn theme_colors_for_body(body: &Value) -> Option<(u32, u32)> {
    let user_id = body["user"]["id"].as_str()?.parse::<Id>().ok()?;
    theme_colors(user_id)
}

pub(in crate::ui) fn bio(user: Id) -> Option<String> {
    effective_profile(user)?.bio
}

pub(in crate::ui) fn pronouns(user: Id) -> Option<String> {
    effective_profile(user)?.pronouns
}

/// Ingests an `ecp1 ` message from Endcord's profiles channel into the shared cache.
pub(in crate::ui) fn ingest_message(
    author: Id,
    message_id: u64,
    content: &str,
    attachments: &[(String, String)],
) -> bool {
    let Some(data) = custom_profile::read_profile_message(content, attachments) else {
        return false;
    };
    with_store(|store| {
        if let Some((prev_id, _)) = store.shared.get(&author)
            && message_id <= *prev_id
        {
            return false;
        }
        store.shared.insert(author, (message_id, data));
        store.save_shared();
        true
    })
}

fn new_editor(initial: &str, cx: &mut Context<Root>) -> Entity<Editor> {
    cx.new(|cx| {
        let mut e = Editor::new(editor_style(), cx);
        e.set_text(initial);
        e
    })
}

fn field_row(label: &'static str, editor: Entity<Editor>, placeholder: &'static str) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color("--text-muted"))
                .child(label),
        )
        .child(
            div()
                .w_full()
                .min_h(px(34.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(6.))
                .bg(color("--input-background-default"))
                .border_1()
                .border_color(color("--input-border-default"))
                .text_size(px(13.))
                .text_color(color("--text-default"))
                .child(editor),
        )
        .when(!placeholder.is_empty(), |d| {
            d.child(
                div()
                    .text_size(px(11.))
                    .text_color(color("--text-muted"))
                    .child(placeholder),
            )
        })
        .into_any_element()
}

fn non_empty_trimmed(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

impl Root {
    fn sync_profiles_from_channel_store(&self) -> usize {
        let mut added = 0usize;
        if let Some(msgs) = self.stores.messages.get(&PROFILES_CHANNEL_ID) {
            for msg in msgs {
                let atts: Vec<(String, String)> = msg
                    .attachments
                    .iter()
                    .map(|a| (a.filename.clone(), a.url.clone()))
                    .collect();
                if ingest_message(msg.author.id, msg.id, &msg.content, &atts) {
                    added += 1;
                }
            }
        }
        added
    }

    pub(in crate::ui) fn custom_profile_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let me_id = self.stores.me().map(|u| u.id);
        let existing = me_id
            .and_then(|id| with_store(|s| s.local.get(&id).cloned()))
            .unwrap_or_default();

        let (
            global_name,
            username,
            avatar,
            banner,
            bio_ed,
            pronouns_ed,
            primary,
            accent,
            decoration,
        ) = CARD_INPUTS.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(inputs) = slot.as_ref()
                && inputs.account == me_id
            {
                return (
                    inputs.global_name.clone(),
                    inputs.username.clone(),
                    inputs.avatar.clone(),
                    inputs.banner.clone(),
                    inputs.bio.clone(),
                    inputs.pronouns.clone(),
                    inputs.primary.clone(),
                    inputs.accent.clone(),
                    inputs.decoration.clone(),
                );
            }
            let inputs = CardInputs {
                account: me_id,
                global_name: new_editor(existing.global_name.as_deref().unwrap_or(""), cx),
                username: new_editor(existing.username.as_deref().unwrap_or(""), cx),
                avatar: new_editor(existing.avatar.as_deref().unwrap_or(""), cx),
                banner: new_editor(existing.banner.as_deref().unwrap_or(""), cx),
                bio: new_editor(existing.bio.as_deref().unwrap_or(""), cx),
                pronouns: new_editor(existing.pronouns.as_deref().unwrap_or(""), cx),
                primary: new_editor(
                    &existing
                        .accent_color
                        .map(custom_profile::format_hex_rgb)
                        .unwrap_or_default(),
                    cx,
                ),
                accent: new_editor(
                    &existing
                        .accent_color2
                        .map(custom_profile::format_hex_rgb)
                        .unwrap_or_default(),
                    cx,
                ),
                decoration: new_editor(existing.decoration_asset.as_deref().unwrap_or(""), cx),
            };
            let out = (
                inputs.global_name.clone(),
                inputs.username.clone(),
                inputs.avatar.clone(),
                inputs.banner.clone(),
                inputs.bio.clone(),
                inputs.pronouns.clone(),
                inputs.primary.clone(),
                inputs.accent.clone(),
                inputs.decoration.clone(),
            );
            *slot = Some(inputs);
            out
        });

        let primary_rgb = custom_profile::parse_hex_rgb(primary.read(cx).text()).unwrap_or(0x5865F2);
        let accent_rgb = custom_profile::parse_hex_rgb(accent.read(cx).text()).unwrap_or(0xEB459E);
        let (shared_count, status_text) = with_store(|s| (s.shared.len(), s.status.clone()));
        let in_endcord_server = self
            .stores
            .guilds
            .iter()
            .any(|g| g.id == PROFILES_GUILD_ID);

        let save_editors = (
            global_name.clone(),
            username.clone(),
            avatar.clone(),
            banner.clone(),
            bio_ed.clone(),
            pronouns_ed.clone(),
            primary.clone(),
            accent.clone(),
            decoration.clone(),
        );
        let clear_editors = save_editors.clone();
        let publish_editors = save_editors.clone();

        let build_from_editors = move |ed: &(
            Entity<Editor>,
            Entity<Editor>,
            Entity<Editor>,
            Entity<Editor>,
            Entity<Editor>,
            Entity<Editor>,
            Entity<Editor>,
            Entity<Editor>,
            Entity<Editor>,
        ),
                                       cx: &Context<Self>|
              -> CustomProfileData {
            let av = non_empty_trimmed(ed.2.read(cx).text())
                .filter(|u| custom_profile::is_safe_http_url(u));
            let bn = non_empty_trimmed(ed.3.read(cx).text())
                .filter(|u| custom_profile::is_safe_http_url(u));
            CustomProfileData {
                global_name: non_empty_trimmed(ed.0.read(cx).text()),
                username: non_empty_trimmed(ed.1.read(cx).text()),
                avatar: av,
                banner: bn,
                bio: non_empty_trimmed(ed.4.read(cx).text()),
                pronouns: non_empty_trimmed(ed.5.read(cx).text()),
                accent_color: custom_profile::parse_hex_rgb(ed.6.read(cx).text()),
                accent_color2: custom_profile::parse_hex_rgb(ed.7.read(cx).text()),
                decoration_asset: non_empty_trimmed(ed.8.read(cx).text()),
                ..Default::default()
            }
        };

        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .mt(px(6.))
            .child(
                div()
                    .w_full()
                    .h(px(28.))
                    .rounded(px(6.))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(rgba((primary_rgb << 8) | 0xff), 0.),
                        linear_color_stop(rgba((accent_rgb << 8) | 0xff), 1.),
                    )),
            )
            .child(field_row("Display Name", global_name, ""))
            .child(field_row("Username", username, ""))
            .child(field_row(
                "Avatar URL",
                avatar,
                "HTTPS image URL (use a Discord CDN link to share with Endcord users)",
            ))
            .child(field_row(
                "Banner URL",
                banner,
                "HTTPS image URL (use a Discord CDN link to share with Endcord users)",
            ))
            .child(field_row("Pronouns", pronouns_ed, ""))
            .child(field_row("Bio", bio_ed, ""))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.))
                    .child(div().flex_1().child(field_row("Primary Color (#RRGGBB)", primary, "")))
                    .child(div().flex_1().child(field_row("Accent Color (#RRGGBB)", accent, ""))),
            )
            .child(field_row(
                "Avatar Decoration Asset",
                decoration,
                "Preset asset hash (e.g. a_... from Discord avatar decorations)",
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.))
                    .mt(px(4.))
                    .child(
                        super::action_chip("cp-save", "Save Profile", true, false)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let Some(id) = this.stores.me().map(|u| u.id) else {
                                    return;
                                };
                                let data = build_from_editors(&save_editors, cx);
                                with_store(|s| {
                                    if data.is_empty() {
                                        s.local.remove(&id);
                                        s.status = "Cleared empty custom profile.".into();
                                    } else {
                                        s.local.insert(id, data);
                                        s.status = "Custom profile saved locally.".into();
                                    }
                                    s.save_local();
                                });
                                cx.notify();
                            })),
                    )
                    .child(
                        super::action_chip("cp-publish", "Publish to Endcord", false, false)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let Some(id) = this.stores.me().map(|u| u.id) else {
                                    return;
                                };
                                let data = build_from_editors(&publish_editors, cx);
                                with_store(|s| {
                                    if !data.is_empty() {
                                        s.local.insert(id, data.clone());
                                        s.save_local();
                                    }
                                });
                                if !this
                                    .stores
                                    .guilds
                                    .iter()
                                    .any(|g| g.id == PROFILES_GUILD_ID)
                                {
                                    with_store(|s| {
                                        s.status = "Join the Endcord server first to share your profile with others.".into();
                                    });
                                    cx.notify();
                                    return;
                                }
                                match custom_profile::write_profile_message(&data) {
                                    Some(content) => {
                                        let _ = this.requests.send(crate::net::Request::Send {
                                            channel: PROFILES_CHANNEL_ID,
                                            content,
                                            files: Vec::new(),
                                            reply: None,
                                            context: None,
                                        });
                                        with_store(|s| {
                                            s.status = "Published ecp1 profile to Endcord profiles channel!".into();
                                        });
                                    }
                                    None => {
                                        with_store(|s| {
                                            s.status = "Nothing shareable to publish (add fields or Discord CDN URLs).".into();
                                        });
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        super::action_chip("cp-sync", "Sync Shared", false, false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this
                                    .stores
                                    .guilds
                                    .iter()
                                    .any(|g| g.id == PROFILES_GUILD_ID)
                                {
                                    let _ = this.requests.send(crate::net::Request::PrefetchMessages {
                                        channel: PROFILES_CHANNEL_ID,
                                    });
                                }
                                let synced = this.sync_profiles_from_channel_store();
                                with_store(|s| {
                                    s.status = if synced > 0 {
                                        format!("Synced {synced} shared profile(s) ({} total cached).", s.shared.len())
                                    } else {
                                        format!("Requested latest profiles from Endcord channel ({} cached).", s.shared.len())
                                    };
                                });
                                cx.notify();
                            })),
                    )
                    .child(
                        super::action_chip("cp-clear", "Clear", false, false)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(id) = this.stores.me().map(|u| u.id) {
                                    with_store(|s| {
                                        s.local.remove(&id);
                                        s.save_local();
                                        s.status = "Custom profile cleared.".into();
                                    });
                                }
                                for ed in [
                                    &clear_editors.0,
                                    &clear_editors.1,
                                    &clear_editors.2,
                                    &clear_editors.3,
                                    &clear_editors.4,
                                    &clear_editors.5,
                                    &clear_editors.6,
                                    &clear_editors.7,
                                    &clear_editors.8,
                                ] {
                                    ed.update(cx, |e, cx| {
                                        e.set_text("");
                                        cx.notify();
                                    });
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        super::action_chip("cp-join-endcord", "Join Endcord Server", false, false)
                            .on_click(cx.listener(|_, _, _, cx| cx.open_url(PROFILES_INVITE_URL))),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color("--text-muted"))
                    .child(format!(
                        "Endcord sync: {} · {} shared profile(s) cached{}",
                        if in_endcord_server {
                            "connected to Endcord server"
                        } else {
                            "not in Endcord server (local only)"
                        },
                        shared_count,
                        if status_text.is_empty() {
                            String::new()
                        } else {
                            format!(" · {status_text}")
                        }
                    )),
            )
            .into_any_element()
    }
}
