//! Pure-Rust port of `videolan/vlc` `modules/access/http/ports.c` (special ports block list).
//!
//! Upstream copyright © 2019 Rémi Denis-Courmont.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

/// Sorted list (ascending) of TCP ports blocked for HTTP access in VLC.
pub const BLOCKED_PORTS: &[u16] = &[
    1,    // tcpmux
    7,    // echo
    9,    // discard
    11,   // systat
    13,   // daytime
    15,   // netstat
    17,   // QOTD
    19,   // character generator
    20,   // FTP data
    21,   // FTP access
    22,   // SSH
    23,   // Telnet
    25,   // SMTP
    37,   // time
    42,   // name
    43,   // nicname
    53,   // DNS
    77,   // priv-rjs
    79,   // finger
    87,   // ttylink
    95,   // supdup
    101,  // hostriame
    102,  // iso-tsap
    103,  // gppitnp
    104,  // acr-nema
    109,  // POP2
    110,  // POP3
    111,  // Sun RPC
    113,  // auth
    115,  // SFTP
    117,  // UUCP path service
    119,  // NNTP (i.e. Usenet)
    123,  // NTP
    135,  // DCE endpoint resolution
    139,  // NetBIOS
    143,  // IMAP2
    179,  // BGP
    389,  // LDAP
    465,  // SMTP/TLS
    512,  // remote exec
    513,  // remote login
    514,  // remote shell
    515,  // printer
    526,  // tempo
    530,  // courier
    531,  // chat
    532,  // netnews
    540,  // UUCP
    556,  // remotefs
    563,  // NNTP/TLS
    587,  // Submission (i.e. first hop SMTP)
    601,  // rsyslog
    636,  // LDAP/TLS
    993,  // LDAP/TLS
    995,  // POP3/TLS
    2049, // NFS
    3659, // Apple SASL
    4045, // NFS RPC lockd
    6000, // X11
    6665, // IRC
    6666, // IRC
    6667, // IRC
    6668, // IRC
    6669, // IRC
];

/// Returns `true` if `port` is outside the 16-bit TCP port range or appears in [`BLOCKED_PORTS`].
pub fn vlc_http_port_blocked(port: u32) -> bool {
    let Ok(port_u16) = u16::try_from(port) else {
        return true;
    };

    BLOCKED_PORTS.binary_search(&port_u16).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocked_ports_strictly_ascending() {
        assert_eq!(BLOCKED_PORTS.len(), 64);
        assert!(BLOCKED_PORTS.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn standard_http_and_ephemeral_ports_allowed() {
        assert!(!vlc_http_port_blocked(0));
        assert!(!vlc_http_port_blocked(80));
        assert!(!vlc_http_port_blocked(443));
        assert!(!vlc_http_port_blocked(8080));
        assert!(!vlc_http_port_blocked(8443));
        assert!(!vlc_http_port_blocked(u16::MAX as u32));
    }

    #[test]
    fn known_blocked_and_out_of_range_ports_rejected() {
        for &port in BLOCKED_PORTS {
            assert!(vlc_http_port_blocked(port as u32), "port {port} should be blocked");
        }
        assert!(vlc_http_port_blocked(u16::MAX as u32 + 1));
        assert!(vlc_http_port_blocked(u32::MAX));
    }
}
