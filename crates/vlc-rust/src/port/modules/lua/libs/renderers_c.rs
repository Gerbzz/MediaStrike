//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/renderers.c`.
//!
//! Original upstream provenance:
//! - File: `modules/lua/libs/renderers.c`
//! - Copyright (C) 2020 the VideoLAN team
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)
//!
//! Exposes renderer discovery management to VLC Lua scripts (`vlc.rd`),
//! allowing scripts to create a renderer discoverer (`rd.create`), list
//! discovered renderers along with their active selection state (`list`),
//! select or deselect a renderer on the player (`select`), and release
//! resources on garbage collection (`__gc`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Lua userdata metatable identifier for renderer discoverers.
pub const RENDERER_DISCOVERER_METATABLE: &str = "renderer_discoverer";

/// Lua module table name registered by `luaopen_rd`.
pub const LUA_RD_MODULE_NAME: &str = "rd";

/// Functions registered on the top-level `rd` Lua module (`vlclua_rd_reg`).
pub const VLCLUA_RD_REG_NAMES: &[&str] = &["create"];

/// Methods registered on `renderer_discoverer` instances (`vlclua_rd_obj_reg`).
pub const VLCLUA_RD_OBJ_REG_NAMES: &[&str] = &["list", "select"];

/// Pure-Rust representation of `vlc_renderer_item_t` metadata used by the Lua
/// renderer discovery bridge.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct RendererItem {
    name: String,
    item_type: String,
}

impl RendererItem {
    /// Creates a new renderer item with non-empty `name` and `item_type`.
    pub fn new(name: impl Into<String>, item_type: impl Into<String>) -> VlcResult<Self> {
        let name = name.into();
        let item_type = item_type.into();
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer item name must not be empty".to_owned(),
            ));
        }
        if item_type.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer item type must not be empty".to_owned(),
            ));
        }
        Ok(Self { name, item_type })
    }

    /// Returns the renderer display name (`vlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the renderer type string (`vlc_renderer_item_type`).
    pub fn item_type(&self) -> &str {
        &self.item_type
    }
}

/// Compares two renderer items by name and type (`vlclua_renderer_compare`).
pub fn vlclua_renderer_compare(rhs: &RendererItem, lhs: &RendererItem) -> bool {
    rhs.name() == lhs.name() && rhs.item_type() == lhs.item_type()
}

/// Tracked renderer entry stored in `VlcLuaRdSys` (`vlclua_renderer_item`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLuaRendererItem {
    pub id: u32,
    pub item: Arc<RendererItem>,
}

/// Single renderer record returned by `VlcLuaRdSys::list` (`vlclua_rd_list`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererListEntry {
    pub id: u32,
    pub name: String,
    pub item_type: String,
    pub selected: bool,
}

impl RendererListEntry {
    /// Converts this entry into the Lua table key/value fields
    /// (`"id"`, `"name"`, `"type"`, `"selected"`).
    pub fn to_vlc_fields(&self) -> HashMap<&'static str, VlcValue> {
        let mut fields = HashMap::with_capacity(4);
        fields.insert("id", VlcValue::Int(i64::from(self.id)));
        fields.insert("name", VlcValue::String(self.name.clone()));
        fields.insert("type", VlcValue::String(self.item_type.clone()));
        fields.insert("selected", VlcValue::Bool(self.selected));
        fields
    }
}

/// Player renderer access abstraction corresponding to `vlc_player_Lock`,
/// `vlc_player_GetRenderer`, `vlc_player_SetRenderer`, and `vlc_player_Unlock`.
pub trait VlcPlayerRenderer {
    /// Returns the currently active renderer on the player, if any.
    fn get_renderer(&self) -> Option<Arc<RendererItem>>;

    /// Sets or clears (`None`) the active renderer on the player.
    fn set_renderer(&self, item: Option<Arc<RendererItem>>);
}

/// Thread-safe in-memory player renderer state implementing `VlcPlayerRenderer`.
#[derive(Debug, Default)]
pub struct PlayerRendererState {
    active: Mutex<Option<Arc<RendererItem>>>,
}

impl PlayerRendererState {
    /// Creates a player renderer state with no active renderer selected.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a player renderer state pre-configured with an active renderer.
    pub fn with_renderer(item: Arc<RendererItem>) -> Self {
        Self {
            active: Mutex::new(Some(item)),
        }
    }
}

impl VlcPlayerRenderer for PlayerRendererState {
    fn get_renderer(&self) -> Option<Arc<RendererItem>> {
        self.active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn set_renderer(&self, item: Option<Arc<RendererItem>>) {
        let mut guard = self
            .active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = item;
    }
}

#[derive(Debug, Default)]
struct RdItemsState {
    items: Vec<VlcLuaRendererItem>,
    last_renderer_id: u32,
    released: bool,
}

/// Lua renderer discoverer handle (`vlclua_rd_sys_t`).
#[derive(Debug)]
pub struct VlcLuaRdSys {
    discoverer_name: String,
    state: Mutex<RdItemsState>,
}

impl VlcLuaRdSys {
    /// Creates a new renderer discoverer instance (`vlclua_rd_create`).
    pub fn create(name: &str) -> VlcResult<Self> {
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer discoverer name must not be empty".to_owned(),
            ));
        }
        Ok(Self {
            discoverer_name: name.to_owned(),
            state: Mutex::new(RdItemsState::default()),
        })
    }

    /// Returns the name passed when creating this discoverer.
    pub fn discoverer_name(&self) -> &str {
        &self.discoverer_name
    }

    /// Handles a newly discovered renderer item (`vlclua_rd_on_item_added`),
    /// assigning the next monotonic `u32` identifier and storing a held handle.
    pub fn on_item_added(&self, item: Arc<RendererItem>) -> VlcResult<u32> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("renderer discoverer mutex poisoned".to_owned()))?;
        if guard.released {
            return Err(VlcError::NoObj);
        }
        let id = guard.last_renderer_id;
        guard.last_renderer_id = guard.last_renderer_id.wrapping_add(1);
        guard.items.push(VlcLuaRendererItem { id, item });
        Ok(id)
    }

    /// Handles removal of a renderer item (`vlclua_rd_on_item_removed`),
    /// removing the first entry matching by `vlclua_renderer_compare`.
    pub fn on_item_removed(&self, item: &RendererItem) -> VlcResult<bool> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("renderer discoverer mutex poisoned".to_owned()))?;
        if guard.released {
            return Err(VlcError::NoObj);
        }
        if let Some(pos) = guard
            .items
            .iter()
            .position(|entry| vlclua_renderer_compare(item, &entry.item))
        {
            guard.items.remove(pos);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Lists all discovered renderers (`vlclua_rd_list`), marking any entry
    /// matching the player's currently active renderer as `selected = true`.
    pub fn list(&self, player: Option<&dyn VlcPlayerRenderer>) -> VlcResult<Vec<RendererListEntry>> {
        let active_renderer = player.and_then(VlcPlayerRenderer::get_renderer);
        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("renderer discoverer mutex poisoned".to_owned()))?;
        if guard.released {
            return Err(VlcError::NoObj);
        }

        let entries = guard
            .items
            .iter()
            .map(|entry| {
                let selected = active_renderer
                    .as_ref()
                    .is_some_and(|active| vlclua_renderer_compare(active, &entry.item));
                RendererListEntry {
                    id: entry.id,
                    name: entry.item.name().to_owned(),
                    item_type: entry.item.item_type().to_owned(),
                    selected,
                }
            })
            .collect();
        Ok(entries)
    }

    /// Selects a discovered renderer by `id` or clears the active renderer
    /// when `id < 0` (`vlclua_rd_select`).
    ///
    /// Returns `Ok(false)` when `player` is `None` or no renderer matched a
    /// non-negative `id`, and `Ok(true)` when the player renderer was updated.
    pub fn select(&self, player: Option<&dyn VlcPlayerRenderer>, id: i64) -> VlcResult<bool> {
        let Some(player) = player else {
            return Ok(false);
        };

        let mut updated = false;
        if id < 0 {
            player.set_renderer(None);
            updated = true;
        }

        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("renderer discoverer mutex poisoned".to_owned()))?;
        if guard.released {
            return Err(VlcError::NoObj);
        }

        for entry in &guard.items {
            if i64::from(entry.id) != id {
                continue;
            }
            player.set_renderer(Some(Arc::clone(&entry.item)));
            updated = true;
        }
        Ok(updated)
    }

    /// Releases the discoverer and clears all held renderer items
    /// (`vlclua_rd_obj_delete`).
    pub fn delete(&self) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("renderer discoverer mutex poisoned".to_owned()))?;
        guard.items.clear();
        guard.released = true;
        Ok(())
    }

    /// Returns the number of currently tracked renderer items.
    pub fn len(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .items
            .len()
    }

    /// Returns `true` if no renderer items are currently tracked.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns `true` if `delete` has been called on this discoverer.
    pub fn is_released(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .released
    }
}

impl Drop for VlcLuaRdSys {
    fn drop(&mut self) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.items.clear();
        guard.released = true;
    }
}

/// Descriptor for the `"rd"` Lua library registered by `luaopen_rd`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LuaRdModule {
    pub module_name: &'static str,
    pub metatable_name: &'static str,
    pub module_functions: &'static [&'static str],
    pub object_methods: &'static [&'static str],
}

impl LuaRdModule {
    /// Invokes `rd.create(name)` to instantiate a new `VlcLuaRdSys`.
    pub fn create(&self, name: &str) -> VlcResult<VlcLuaRdSys> {
        VlcLuaRdSys::create(name)
    }
}

/// Registers and returns the descriptor for the Lua `rd` module (`luaopen_rd`).
pub fn luaopen_rd() -> LuaRdModule {
    LuaRdModule {
        module_name: LUA_RD_MODULE_NAME,
        metatable_name: RENDERER_DISCOVERER_METATABLE,
        module_functions: VLCLUA_RD_REG_NAMES,
        object_methods: VLCLUA_RD_OBJ_REG_NAMES,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_create_validation() {
        let module = luaopen_rd();
        assert_eq!(module.module_name, "rd");
        assert_eq!(module.metatable_name, "renderer_discoverer");
        assert_eq!(module.module_functions, &["create"]);
        assert_eq!(module.object_methods, &["list", "select"]);

        assert!(matches!(module.create("   "), Err(VlcError::InvalidArg(_))));
        let sys = module.create("microdns_renderer").expect("valid discoverer");
        assert_eq!(sys.discoverer_name(), "microdns_renderer");
        assert!(sys.is_empty());
        assert!(!sys.is_released());
    }

    #[test]
    fn add_list_select_and_deselect_renderers() {
        let sys = VlcLuaRdSys::create("mdns").expect("discoverer");
        let player = PlayerRendererState::new();

        let living_room = Arc::new(RendererItem::new("Living Room TV", "chromecast").unwrap());
        let kitchen = Arc::new(RendererItem::new("Kitchen Speaker", "airplay").unwrap());

        let id0 = sys.on_item_added(Arc::clone(&living_room)).unwrap();
        let id1 = sys.on_item_added(Arc::clone(&kitchen)).unwrap();
        assert_eq!(id0, 0);
        assert_eq!(id1, 1);

        let initial = sys.list(Some(&player)).unwrap();
        assert_eq!(initial.len(), 2);
        assert!(!initial[0].selected);
        assert!(!initial[1].selected);

        assert!(sys.select(Some(&player), i64::from(id1)).unwrap());
        let after_select = sys.list(Some(&player)).unwrap();
        assert!(!after_select[0].selected);
        assert!(after_select[1].selected);
        assert_eq!(after_select[1].name, "Kitchen Speaker");
        assert_eq!(after_select[1].item_type, "airplay");

        let fields = after_select[1].to_vlc_fields();
        assert_eq!(fields.get("id"), Some(&VlcValue::Int(1)));
        assert_eq!(fields.get("selected"), Some(&VlcValue::Bool(true)));

        // Negative id clears the active renderer on the player.
        assert!(sys.select(Some(&player), -1).unwrap());
        assert!(player.get_renderer().is_none());
        let after_deselect = sys.list(Some(&player)).unwrap();
        assert!(after_deselect.iter().all(|entry| !entry.selected));
    }

    #[test]
    fn remove_compares_name_and_type_and_delete_releases_items() {
        let sys = VlcLuaRdSys::create("upnp").expect("discoverer");
        let dev_a = Arc::new(RendererItem::new("Studio", "dlna").unwrap());
        let dev_b = Arc::new(RendererItem::new("Studio", "chromecast").unwrap());

        sys.on_item_added(Arc::clone(&dev_a)).unwrap();
        sys.on_item_added(Arc::clone(&dev_b)).unwrap();
        assert_eq!(sys.len(), 2);

        // Removing a distinct instance with identical name+type removes only matching type.
        let dev_a_copy = RendererItem::new("Studio", "dlna").unwrap();
        assert!(sys.on_item_removed(&dev_a_copy).unwrap());
        assert!(!sys.on_item_removed(&dev_a_copy).unwrap());

        let remaining = sys.list(None).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].item_type, "chromecast");

        sys.delete().unwrap();
        assert!(sys.is_released());
        assert!(sys.is_empty());
        assert!(matches!(sys.list(None), Err(VlcError::NoObj)));
    }

    #[test]
    fn select_without_player_or_unknown_id_returns_false() {
        let sys = VlcLuaRdSys::create("sap").expect("discoverer");
        let dev = Arc::new(RendererItem::new("Projector", "chromecast").unwrap());
        sys.on_item_added(dev).unwrap();

        assert!(!sys.select(None, 0).unwrap());

        let player = PlayerRendererState::new();
        assert!(!sys.select(Some(&player), 42).unwrap());
        assert!(player.get_renderer().is_none());
    }
}
