//! Lets go of memory nothing needs, on a timer, so a view that was closed or a burst of work gives its memory back to
//! the system instead of keeping it until the next time something draws.

use super::Root;
use gpui::{App, Entity};
use std::time::{Duration, Instant};

/// How often the timer looks.
const PERIOD: Duration = Duration::from_secs(10);
/// Shorten closed channels above this many messages to [`KEEP_MESSAGES`].
const MESSAGE_LIMIT: usize = 80;
const KEEP_MESSAGES: usize = 40;
/// Maximum closed channels kept in RAM before oldest visited channels are dropped completely.
const MAX_CLOSED_CHANNELS: usize = 20;
/// Open channel scrollback cap when pinned at bottom (Yapfast `let_go_above_view` pattern).
const OPEN_LIMIT: usize = 240;
const OPEN_KEEP: usize = 160;

/// Starts the timer for `root`, for as long as the view exists.
pub(crate) fn start(root: &Entity<Root>, cx: &mut App) {
    let root = root.downgrade();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(PERIOD).await;
            if root.update(cx, |root, _| root.trim_memory()).is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Keeps the newest [`KEEP_MESSAGES`] of a list that is over [`MESSAGE_LIMIT`], oldest first as the store keeps them.
/// Whether it shortened the list.
#[cfg(test)]
fn keep_newest<T>(messages: &mut Vec<T>) -> bool {
    if messages.len() <= MESSAGE_LIMIT {
        return false;
    }
    messages.drain(..messages.len() - KEEP_MESSAGES);
    true
}

impl Root {
    /// Releases what the surfaces hold that no view is using.
    pub(super) fn trim_memory(&mut self) {
        let now = Instant::now();
        self.sticker_ui.player.borrow_mut().trim_idle(now);
        self.profile_effects.borrow_mut().trim_idle(now);
        super::lottie_icon::trim_idle(now);
        super::name_styles::trim_idle();
        let protected = super::image_cache::protected_ids();
        let evicted = self.images.evict(super::image_retry::now_ms(), &protected);
        let freed_any = !evicted.is_empty();
        for key in evicted {
            self.requested.remove(&key);
        }
        let truncated_any = self.truncate_closed_channels();
        let open_trimmed = self.truncate_open_above_view();
        let mut keep_users: std::collections::HashSet<dc_state::Id> = self
            .stores
            .private_channels
            .iter()
            .flat_map(|ch| ch.recipients.iter().copied())
            .collect();
        if let Some(p) = self.profile.as_ref() {
            keep_users.insert(p.user);
        }
        if let Some(p) = self.full_profile.as_ref() {
            keep_users.insert(p.user);
        }
        self.stores
            .presence
            .prune_background_guilds(self.guild, &keep_users, 1500);
        // Cap unbounded fetched JSON metadata (profiles, apps, shop, quests) while retaining own/open profiles and core picker/frecency state.
        if self.fetched.len() > 32 {
            self.retain_essential_fetched();
        }
        if self.forums.len() > 4 {
            let open = self.channel;
            self.forums.retain(|ch, _| Some(*ch) == open);
            self.forums.shrink_to_fit();
        }
        {
            let mut generated = self.generated_images.borrow_mut();
            if generated.len() > 16 {
                generated.clear();
                generated.shrink_to_fit();
            }
        }
        if freed_any || truncated_any || open_trimmed {
            crate::memory_trim::trim_working_set();
        }
        if !self.notification_focused {
            crate::sounds::trim_idle();
            if self.call.is_none() && self.video_hub.borrow().is_idle() {
                dc_media::trim_band_pool();
            }
            crate::memory_trim::trim_idle_periodic();
        }
    }

    /// Aggressively sheds caches and trims process working set when the window is minimized or hidden to tray.
    pub(crate) fn trim_on_hide(&mut self, cx: &mut gpui::Context<Self>) {
        let now = Instant::now();
        self.sticker_ui.player.borrow_mut().trim_idle(now);
        self.profile_effects.borrow_mut().trim_idle(now);
        super::lottie_icon::trim_idle(now);
        super::name_styles::trim_idle();
        self.video_hub.borrow_mut().trim_idle();
        crate::sounds::trim_idle();
        if self.call.is_none() && self.video_hub.borrow().is_idle() {
            dc_media::trim_band_pool();
        }
        {
            let mut generated = self.generated_images.borrow_mut();
            generated.clear();
            generated.shrink_to_fit();
        }
        self.retain_essential_fetched();
        if !self.active_now_visible() {
            self.active_now.trim();
        }
        self.truncate_closed_channels();
        let empty = std::collections::HashSet::new();
        for key in self.images.evict(u64::MAX, &empty) {
            self.requested.remove(&key);
        }
        let _ = super::image_cache::sweep(cx);
        super::image_cache::drop_all(cx);
        crate::memory_trim::trim_idle();
    }

    fn retain_essential_fetched(&mut self) {
        let mut keep_keys = std::collections::HashSet::from([
            super::actions::FRECENCY_KEY.to_owned(),
            super::gifs::TRENDING_KEY.to_owned(),
            super::gifs::TRENDING_GIFS_KEY.to_owned(),
            "badge-catalog:me".to_owned(),
        ]);
        if let Some(me) = self.stores.current_user.as_ref() {
            keep_keys.insert(format!("profile:{}", me.id));
        }
        for user in [
            self.profile.as_ref().map(|p| p.user),
            self.full_profile.as_ref().map(|p| p.user),
            self.current_dm()
                .and_then(|ch| self.stores.dm_recipient(ch))
                .map(|u| u.id),
        ]
        .into_iter()
        .flatten()
        {
            keep_keys.insert(format!("profile:{user}"));
            keep_keys.insert(format!("badge-catalog:{user}"));
        }
        let mut evicted = Vec::new();
        self.fetched.retain(|k, _| {
            let keep = keep_keys.contains(k.as_str());
            if !keep {
                evicted.push(k.clone());
            }
            keep
        });
        for key in evicted {
            self.requested.remove(&key);
        }
        self.fetched.shrink_to_fit();
    }

    /// Trims messages above the viewport in the open channel when scrolled at bottom so long sessions stay flat.
    fn truncate_open_above_view(&mut self) -> bool {
        let Some(open) = self.channel else {
            return false;
        };
        if !self.shows_present() {
            return false;
        }
        let Some(messages) = self.stores.messages.get_mut(&open) else {
            return false;
        };
        if messages.len() <= OPEN_LIMIT {
            return false;
        }
        let drop_count = messages.len() - OPEN_KEEP;
        messages.drain(..drop_count);
        messages.shrink_to_fit();
        if let Some(win) = self.stores.windows.get_mut(&open) {
            win.clear_before_cache();
            win.has_more_before = true;
        }
        self.rebuild_rows();
        true
    }

    /// A channel that is not open and holds more than [`MESSAGE_LIMIT`] messages keeps its newest
    /// [`KEEP_MESSAGES`]. Closed channels beyond [`MAX_CLOSED_CHANNELS`] are evicted completely (oldest first).
    fn truncate_closed_channels(&mut self) -> bool {
        let open = self.channel;
        let thread_open = self.thread_side.as_ref().map(|s| s.thread);
        let is_active = |ch: dc_state::Id| Some(ch) == open || Some(ch) == thread_open;
        let mut truncated = false;
        let mut candidates: Vec<(dc_state::Id, dc_state::Id)> = self
            .stores
            .messages
            .iter()
            .filter(|(ch, list)| {
                !is_active(**ch)
                    && !list.iter().any(|m| {
                        matches!(
                            m.state,
                            dc_state::MessageState::Sending | dc_state::MessageState::SendFailed
                        )
                    })
            })
            .map(|(ch, list)| (*ch, list.last().map_or(0, |m| m.id)))
            .collect();
        if candidates.len() > MAX_CLOSED_CHANNELS {
            // Evict oldest-activity closed channels first rather than arbitrary HashMap order.
            candidates.sort_by_key(|(_, last_id)| *last_id);
            let drop_count = candidates.len() - MAX_CLOSED_CHANNELS;
            for (ch, _) in candidates.into_iter().take(drop_count) {
                self.stores.messages.remove(&ch);
                self.stores.windows.remove(&ch);
                truncated = true;
            }
        }
        for (channel, messages) in &mut self.stores.messages {
            if !is_active(*channel) && messages.len() > MESSAGE_LIMIT {
                let drop_count = messages.len() - KEEP_MESSAGES;
                messages.drain(..drop_count);
                messages.shrink_to_fit();
                if let Some(win) = self.stores.windows.get_mut(channel) {
                    win.clear_before_cache();
                    win.has_more_before = true;
                }
                truncated = true;
            }
        }
        truncated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_list_keeps_its_newest_messages() {
        let mut list: Vec<u32> = (0..130).collect();
        assert!(keep_newest(&mut list));
        assert_eq!(list.len(), KEEP_MESSAGES);
        assert_eq!(list.first(), Some(&(130 - KEEP_MESSAGES as u32)));
        assert_eq!(list.last(), Some(&129));
    }

    #[test]
    fn a_list_at_the_limit_is_left_alone() {
        let mut list: Vec<u32> = (0..MESSAGE_LIMIT as u32).collect();
        assert!(!keep_newest(&mut list));
        assert_eq!(list.len(), MESSAGE_LIMIT);
    }
}
