//! What the client knows: its own synced profile (refreshed each client tick, since draw hooks
//! get a read-only host that can't reach attachments) and the UI's state.
use crate::game::attachments::{MANA, PROFILE};
use crate::rpg::magic::{Mana, School};
use crate::rpg::net::Request;
use crate::rpg::npc::dialogue::DialogueView;
use crate::rpg::profile::PlayerProfile;
use crate::rpg::ui::Rect;
use crate::rpg::skills::Skill;
use mod_api::{ClientHost, Holder};
use std::sync::{Mutex, MutexGuard};

/// Which page of the mod's screen is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Character,
    Spellbook,
    Dialogue,
    Journal,
    Shop,
    Loadout,
}

pub struct ClientState {
    /// The local player's profile, as last synced from the server.
    pub profile: Option<PlayerProfile>,
    pub mana: Option<Mana>,
    pub selected_school: School,
    /// The page to show when the mod's screen is open.
    pub page: Page,
    pub selected_skill: Skill,
    /// Close the screen at the next client tick (input hooks can't close it themselves).
    pub close_requested: bool,
    /// The GUI size at the last draw, for input hooks (which aren't told it).
    pub screen_size: [f32; 2],
    /// The local level's game time at the last client tick (for cooldowns).
    pub now: u64,
    /// Clickable action rows (abilities, spells) drawn on the page's last frame.
    pub action_hits: Vec<(Rect, String)>,
    /// Requests from input hooks (shared host), sent at the next client tick.
    pub outbox: Vec<Request>,
    /// The conversation page the server last sent.
    pub dialogue: Option<DialogueView>,
    /// Open the mod's screen at the next client tick (packet handlers can't).
    pub open_requested: bool,
    /// The trader's shop the server last sent.
    pub shop: Option<crate::rpg::economy::shop::ShopView>,
    pub open_shop_requested: bool,
    /// The journal's selected quest.
    pub journal_selected: usize,
    /// The action picked up on the loadout page, waiting for a slot.
    pub loadout_picked: Option<String>,
    /// What the local player carries, by item id (for quest progress on gathering).
    pub carried: Vec<(String, u32)>,
    /// The local player's position.
    pub position: [f64; 3],
    /// A bar page asked for and not yet confirmed by the synced profile.
    pub bar_page: Option<usize>,
}

impl ClientState {
    /// The ability bar page showing: the one just asked for, or the profile's.
    pub fn page(&self) -> usize {
        self.bar_page.or_else(|| self.profile.as_ref().map(|p| p.bar.page())).unwrap_or(0)
    }

    /// Shows a bar page (and asks the server to remember it).
    pub fn show_page(&mut self, page: usize) {
        let page = page % crate::rpg::abilities::BAR_PAGES;
        self.bar_page = Some(page);
        self.outbox.push(Request::BarPage { page: page as u8 });
    }
}

static STATE: Mutex<ClientState> = Mutex::new(ClientState {
    profile: None,
    mana: None,
    selected_school: School::Pyromancy,
    page: Page::Character,
    selected_skill: Skill::Mining,
    close_requested: false,
    screen_size: [0.0, 0.0],
    now: 0,
    action_hits: Vec::new(),
    outbox: Vec::new(),
    dialogue: None,
    open_requested: false,
    shop: None,
    open_shop_requested: false,
    journal_selected: 0,
    loadout_picked: None,
    carried: Vec::new(),
    position: [0.0; 3],
    bar_page: None,
});

pub fn lock() -> MutexGuard<'static, ClientState> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

/// Copies the local player's synced profile into the client state.
pub fn refresh_profile(host: &mut dyn ClientHost) {
    let Some(player) = host.local_player() else {
        lock().profile = None;
        return;
    };
    let profile = PROFILE.get_existing(host.attachments(), Holder::Player(player.uuid())).ok().flatten();
    let mana = MANA.get_existing(host.attachments(), Holder::Player(player.uuid())).ok().flatten();
    let now = player.level(host).and_then(|l| l.game_time(host)).unwrap_or(0).max(0) as u64;
    let mut carried: Vec<(String, u32)> = Vec::new();
    for stack in player.inventory(host).unwrap_or_default() {
        let id = stack.item().id(host);
        match carried.iter_mut().find(|(k, _)| *k == id) {
            Some((_, n)) => *n += stack.count(),
            None => carried.push((id, stack.count())),
        }
    }
    let position = player.entity().position(host).unwrap_or([0.0; 3]);
    let mut s = lock();
    s.carried = carried;
    s.position = position;
    if s.bar_page.is_some() && s.bar_page == profile.as_ref().map(|p| p.bar.page()) {
        s.bar_page = None;
    }
    s.profile = profile;
    s.mana = mana;
    s.now = now;
}

/// How many of an item the local player carries.
pub fn carried(list: &[(String, u32)], id: &str) -> u32 {
    list.iter().find(|(k, _)| k == id).map_or(0, |(_, n)| *n)
}
