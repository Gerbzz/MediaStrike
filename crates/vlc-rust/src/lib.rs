#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case, clippy::all)]
//! Pure-Rust file-by-file port of `videolan/vlc` for MediaStrike.

pub mod prelude;
#[cfg(feature = "full-port")]
pub mod port;

#[cfg(test)]
mod tests {
    use crate::prelude::*;

    #[test]
    fn fourcc_and_tick_round_trip() {
        let f = VlcFourcc::from_bytes(*b"H264");
        assert_eq!(f.to_string(), "H264");
        assert_eq!(vlc_tick_from_sec(2), 2_000_000);
        assert_eq!(ms_from_vlc_tick(vlc_tick_from_ms(250)), 250);
    }
}
