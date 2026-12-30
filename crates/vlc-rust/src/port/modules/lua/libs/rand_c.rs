//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/rand.c`
//! (`rand.c: random number/bytes generation functions`).
//!
//! Upstream provenance:
//! - Source: `modules/lua/libs/rand.c` (and `include/vlc_rand.h`)
//! - Copyright (C) 2007-2018 the VideoLAN team
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// POSIX `lrand48` multiplier `a = 0x5DEECE66D` (48-bit LCG).
const DRAND48_MULT: u64 = 0x0005_DEEC_E66D;
/// POSIX `lrand48` addend `c = 0xB`.
const DRAND48_ADD: u64 = 0x000B;
/// 48-bit state mask `(1 << 48) - 1`.
const DRAND48_MASK: u64 = (1u64 << 48) - 1;
/// Inclusive upper bound returned by `vlc_lrand48` (`2^31 - 1`).
pub const VLC_LRAND48_MAX: i64 = i32::MAX as i64;

/// Global interlocked 48-bit POSIX PRNG state for `vlc_lrand48`.
static LRAND48_STATE: OnceLock<Mutex<VlcLrand48>> = OnceLock::new();
/// Global state for `vlc_rand_bytes`.
static RAND_BYTES_STATE: OnceLock<Mutex<VlcByteRng>> = OnceLock::new();

/// Collects 64 bits of platform entropy using only `std` primitives.
fn std_entropy_u64(salt: u64) -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64 ^ ((d.as_nanos() >> 64) as u64))
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    hasher.write_u64(nanos);
    hasher.write_u64(salt);
    hasher.finish()
}

/// Pure-Rust 48-bit linear congruential generator matching POSIX `lrand48`.
#[derive(Debug, Clone)]
pub struct VlcLrand48 {
    state: u64,
}

impl VlcLrand48 {
    /// Creates a new generator seeded from OS/runtime entropy.
    pub fn from_entropy() -> Self {
        let seed = std_entropy_u64(0x4C52_414E_4434_3801);
        Self::from_seed_48(seed)
    }

    /// Creates a generator from an explicit 48-bit internal state (deterministic).
    pub const fn from_seed_48(seed: u64) -> Self {
        Self {
            state: seed & DRAND48_MASK,
        }
    }

    /// Mirrors POSIX `srand48(long seedval)`: sets top 32 bits to `seedval`
    /// and bottom 16 bits to `0x330E`.
    pub const fn from_srand48(seedval: i64) -> Self {
        let upper = ((seedval as u64) & 0xFFFF_FFFF) << 16;
        Self {
            state: (upper | 0x330E) & DRAND48_MASK,
        }
    }

    /// Advances the 48-bit LCG and returns a non-negative value in `0..=2^31 - 1`.
    pub fn next_lrand48(&mut self) -> i64 {
        self.state = self
            .state
            .wrapping_mul(DRAND48_MULT)
            .wrapping_add(DRAND48_ADD)
            & DRAND48_MASK;
        ((self.state >> 17) & 0x7FFF_FFFF) as i64
    }
}

impl Default for VlcLrand48 {
    fn default() -> Self {
        Self::from_entropy()
    }
}

/// Pure-Rust byte stream RNG (SplitMix64-based) backing `vlc_rand_bytes`.
#[derive(Debug, Clone)]
pub struct VlcByteRng {
    state: u64,
}

impl VlcByteRng {
    /// Creates a new byte generator seeded from OS/runtime entropy.
    pub fn from_entropy() -> Self {
        Self {
            state: std_entropy_u64(0x5241_4E44_4259_5445),
        }
    }

    /// Creates a deterministic byte generator from an explicit 64-bit seed.
    pub const fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Produces the next 64 pseudorandom bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Fills `buf` with pseudorandom bytes.
    pub fn fill_bytes(&mut self, buf: &mut [u8]) {
        let mut chunks = buf.chunks_exact_mut(8);
        for chunk in &mut chunks {
            let word = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&word);
        }
        let rem = chunks.into_remainder();
        if !rem.is_empty() {
            let word = self.next_u64().to_le_bytes();
            rem.copy_from_slice(&word[..rem.len()]);
        }
    }
}

impl Default for VlcByteRng {
    fn default() -> Self {
        Self::from_entropy()
    }
}

/// Returns a non-negative pseudorandom integer in `[0, 2^31 - 1]` (`vlc_lrand48`).
pub fn vlc_lrand48() -> i64 {
    let lock = LRAND48_STATE.get_or_init(|| Mutex::new(VlcLrand48::from_entropy()));
    match lock.lock() {
        Ok(mut rng) => rng.next_lrand48(),
        Err(poisoned) => poisoned.into_inner().next_lrand48(),
    }
}

/// Fills `buf` with pseudorandom bytes (`vlc_rand_bytes`).
pub fn vlc_rand_bytes(buf: &mut [u8]) {
    if buf.is_empty() {
        return;
    }
    let lock = RAND_BYTES_STATE.get_or_init(|| Mutex::new(VlcByteRng::from_entropy()));
    match lock.lock() {
        Ok(mut rng) => rng.fill_bytes(buf),
        Err(poisoned) => poisoned.into_inner().fill_bytes(buf),
    }
}

/// Function pointer type matching `lua_CFunction` (`int (*)(lua_State *)`).
pub type LuaCFunction = fn(&mut LuaState) -> VlcResult<usize>;

/// Registration entry matching `luaL_Reg`.
#[derive(Copy, Clone)]
pub struct LuaRegEntry {
    pub name: &'static str,
    pub func: LuaCFunction,
}

/// Minimal pure-Rust representation of Lua stack values used by `modules/lua/libs/rand.c`.
#[derive(Debug, Clone)]
pub enum LuaValue {
    Nil,
    Integer(i64),
    Number(f64),
    Bytes(Vec<u8>),
    Function(String, LuaCFunction),
    Table(BTreeMap<String, LuaValue>),
}

impl PartialEq for LuaValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Nil, Self::Nil) => true,
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => a == b,
            (Self::Bytes(a), Self::Bytes(b)) => a == b,
            (Self::Function(a, _), Self::Function(b, _)) => a == b,
            (Self::Table(a), Self::Table(b)) => a == b,
            _ => false,
        }
    }
}

impl std::fmt::Debug for LuaRegEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LuaRegEntry")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Minimal pure-Rust `lua_State` supporting the stack/table/function calls in `rand.c`.
#[derive(Debug, Default)]
pub struct LuaState {
    stack: Vec<LuaValue>,
    lrand48: Option<VlcLrand48>,
    byte_rng: Option<VlcByteRng>,
}

impl LuaState {
    /// Creates an empty Lua state using the global VLC RNGs.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a Lua state with deterministic seeded RNGs (useful for unit tests).
    pub fn with_seeded_rngs(lrand48_seed: u64, bytes_seed: u64) -> Self {
        Self {
            stack: Vec::new(),
            lrand48: Some(VlcLrand48::from_seed_48(lrand48_seed)),
            byte_rng: Some(VlcByteRng::from_seed(bytes_seed)),
        }
    }

    /// Returns the number of elements currently on the stack (`lua_gettop`).
    pub fn get_top(&self) -> usize {
        self.stack.len()
    }

    /// Pushes a value onto the top of the stack.
    pub fn push(&mut self, value: LuaValue) {
        self.stack.push(value);
    }

    /// Pushes a floating-point number onto the stack (`lua_pushnumber`).
    pub fn push_number(&mut self, n: f64) {
        self.stack.push(LuaValue::Number(n));
    }

    /// Pushes an integer onto the stack (`lua_pushinteger`).
    pub fn push_integer(&mut self, n: i64) {
        self.stack.push(LuaValue::Integer(n));
    }

    /// Pushes a raw byte string onto the stack (`lua_pushlstring`).
    pub fn push_lstring(&mut self, bytes: Vec<u8>) {
        self.stack.push(LuaValue::Bytes(bytes));
    }

    /// Pushes a new empty table onto the stack (`lua_newtable`).
    pub fn new_table(&mut self) {
        self.stack.push(LuaValue::Table(BTreeMap::new()));
    }

    /// Pops and returns the top stack value, if any.
    pub fn pop(&mut self) -> Option<LuaValue> {
        self.stack.pop()
    }

    /// Inspects a value at a 1-based positive or negative Lua stack index.
    pub fn get(&self, index: isize) -> Option<&LuaValue> {
        let idx = self.resolve_index(index)?;
        self.stack.get(idx)
    }

    /// Reads an integer argument at 1-based `index` (`luaL_checkinteger`).
    pub fn check_integer(&self, index: isize) -> VlcResult<i64> {
        match self.get(index) {
            Some(LuaValue::Integer(v)) => Ok(*v),
            Some(LuaValue::Number(n)) if n.is_finite() => Ok(*n as i64),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::InvalidArg(format!(
                "missing integer argument at stack index {index}"
            ))),
        }
    }

    /// Registers `entries` into the table at the top of the stack (`luaL_register(L, NULL, reg)`).
    pub fn register_into_top_table(&mut self, entries: &[LuaRegEntry]) -> VlcResult<()> {
        match self.stack.last_mut() {
            Some(LuaValue::Table(tbl)) => {
                for entry in entries {
                    tbl.insert(
                        entry.name.to_string(),
                        LuaValue::Function(entry.name.to_string(), entry.func),
                    );
                }
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    /// Pops the top value and assigns it to `tbl[key]` on the table at `table_index` (`lua_setfield`).
    pub fn set_field(&mut self, table_index: isize, key: &str) -> VlcResult<()> {
        let resolved_table = self
            .resolve_index(table_index)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid table index {table_index}")))?;
        let value = self
            .stack
            .pop()
            .ok_or_else(|| VlcError::InvalidArg("stack underflow in lua_setfield".into()))?;
        if resolved_table >= self.stack.len() {
            return Err(VlcError::InvalidArg(format!(
                "table index {table_index} invalidated after pop"
            )));
        }
        match &mut self.stack[resolved_table] {
            LuaValue::Table(tbl) => {
                tbl.insert(key.to_string(), value);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    fn resolve_index(&self, index: isize) -> Option<usize> {
        if index > 0 {
            let pos = (index - 1) as usize;
            (pos < self.stack.len()).then_some(pos)
        } else if index < 0 {
            let offset = index.unsigned_abs();
            self.stack.len().checked_sub(offset)
        } else {
            None
        }
    }

    fn next_number(&mut self) -> i64 {
        match &mut self.lrand48 {
            Some(rng) => rng.next_lrand48(),
            None => vlc_lrand48(),
        }
    }

    fn fill_random_bytes(&mut self, buf: &mut [u8]) {
        match &mut self.byte_rng {
            Some(rng) => rng.fill_bytes(buf),
            None => vlc_rand_bytes(buf),
        }
    }
}

/// Port of `vlclua_rand_number`: generates a pseudorandom number via `vlc_lrand48()`
/// and pushes it onto the Lua stack.
pub fn vlclua_rand_number(state: &mut LuaState) -> VlcResult<usize> {
    let rand = state.next_number();
    state.push_number(rand as f64);
    Ok(1)
}

/// Port of `vlclua_rand_bytes`: reads byte length `i_size` from argument 1,
/// allocates a buffer, fills it via `vlc_rand_bytes()`, and pushes it as a Lua byte string.
pub fn vlclua_rand_bytes(state: &mut LuaState) -> VlcResult<usize> {
    let i_size = state.check_integer(1)?;
    if i_size < 0 {
        return Err(VlcError::InvalidArg(format!(
            "rand.bytes size must be non-negative, got {i_size}"
        )));
    }
    let len = usize::try_from(i_size).map_err(|_| VlcError::NoMem)?;
    let mut buff = Vec::new();
    buff.try_reserve_exact(len).map_err(|_| VlcError::NoMem)?;
    buff.resize(len, 0u8);
    state.fill_random_bytes(&mut buff);
    state.push_lstring(buff);
    Ok(1)
}

/// Registration table corresponding to `vlclua_rand_reg[]` in `modules/lua/libs/rand.c`.
pub const VLCLUA_RAND_REG: &[LuaRegEntry] = &[
    LuaRegEntry {
        name: "number",
        func: vlclua_rand_number,
    },
    LuaRegEntry {
        name: "bytes",
        func: vlclua_rand_bytes,
    },
];

/// Port of `luaopen_rand(lua_State *L)`: creates a new table, registers `VLCLUA_RAND_REG`,
/// and assigns it to the `"rand"` field of the parent table at stack index `-2`.
pub fn luaopen_rand(state: &mut LuaState) -> VlcResult<()> {
    state.new_table();
    state.register_into_top_table(VLCLUA_RAND_REG)?;
    state.set_field(-2, "rand")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_luaopen_rand_registers_expected_functions() {
        let mut state = LuaState::with_seeded_rngs(12345, 67890);
        state.new_table();
        luaopen_rand(&mut state).expect("luaopen_rand should succeed");
        assert_eq!(state.get_top(), 1);

        let top = state.get(-1).expect("parent table should remain on stack");
        match top {
            LuaValue::Table(root) => match root.get("rand") {
                Some(LuaValue::Table(rand_tbl)) => {
                    assert!(rand_tbl.contains_key("number"));
                    assert!(rand_tbl.contains_key("bytes"));
                    assert_eq!(rand_tbl.len(), 2);
                }
                other => panic!("expected rand subtable, got {other:?}"),
            },
            other => panic!("expected root table, got {other:?}"),
        }
    }

    #[test]
    fn test_vlclua_rand_number_range_and_determinism() {
        let mut a = LuaState::with_seeded_rngs(0x1234_5678_9ABC, 0);
        let mut b = LuaState::with_seeded_rngs(0x1234_5678_9ABC, 0);

        assert_eq!(vlclua_rand_number(&mut a).unwrap(), 1);
        assert_eq!(vlclua_rand_number(&mut b).unwrap(), 1);

        let va = match a.pop().unwrap() {
            LuaValue::Number(v) => v,
            other => panic!("expected number, got {other:?}"),
        };
        let vb = match b.pop().unwrap() {
            LuaValue::Number(v) => v,
            other => panic!("expected number, got {other:?}"),
        };

        assert_eq!(va, vb);
        assert!((0.0..=(VLC_LRAND48_MAX as f64)).contains(&va));
    }

    #[test]
    fn test_vlclua_rand_bytes_lengths_and_validation() {
        let mut state = LuaState::with_seeded_rngs(0, 0xCAFE_BABE_DEAD_BEEF);

        state.push_integer(0);
        assert_eq!(vlclua_rand_bytes(&mut state).unwrap(), 1);
        assert_eq!(state.pop(), Some(LuaValue::Bytes(Vec::new())));

        state.pop();
        state.push_integer(19);
        assert_eq!(vlclua_rand_bytes(&mut state).unwrap(), 1);
        match state.pop() {
            Some(LuaValue::Bytes(bytes)) => {
                assert_eq!(bytes.len(), 19);
                assert!(bytes.iter().any(|&b| b != 0));
            }
            other => panic!("expected bytes, got {other:?}"),
        }

        state.pop();
        state.push_integer(-4);
        assert!(matches!(
            vlclua_rand_bytes(&mut state),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_global_vlc_lrand48_and_rand_bytes() {
        for _ in 0..8 {
            let n = vlc_lrand48();
            assert!((0..=VLC_LRAND48_MAX).contains(&n));
        }

        let mut buf = [0u8; 32];
        vlc_rand_bytes(&mut buf);
        assert!(buf.iter().any(|&b| b != 0));
    }
}
