//! Crypt extension of the keystore memory/file module.
//!
//! Pure-Rust port of `videolan/vlc` `modules/keystore/file_crypt.h`.
//!
//! Original upstream notice:
//! Copyright (C) 2016 VLC authors, VideoLAN and VideoLabs.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::fmt;

use crate::prelude::*;

/// Whether the current target platform enables the upstream `CRYPTFILE`
/// keystore encryption extension (`__ANDROID__` or `_WIN32`).
pub const CRYPTFILE: bool = cfg!(any(target_os = "android", target_os = "windows"));

/// Alias of [`CRYPTFILE`] indicating compile-time platform crypt support.
pub const CRYPTFILE_SUPPORTED: bool = CRYPTFILE;

/// Opaque keystore handle passed to crypt callbacks (`vlc_keystore`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcKeystore {
    pub module_name: String,
}

impl VlcKeystore {
    /// Creates a new keystore handle with the given module label.
    pub fn new(module_name: impl Into<String>) -> Self {
        Self {
            module_name: module_name.into(),
        }
    }
}

/// Safe pure-Rust abstraction over the upstream `struct crypt` vtable
/// (`pf_encrypt`, `pf_decrypt`, `pf_clean`) and opaque context (`p_ctx`).
pub trait CryptBackend {
    /// Encrypts `plaintext` using the backend context (`pf_encrypt`).
    fn encrypt(&mut self, keystore: &mut VlcKeystore, plaintext: &[u8]) -> VlcResult<Vec<u8>>;

    /// Decrypts `ciphertext` using the backend context (`pf_decrypt`).
    fn decrypt(&mut self, keystore: &mut VlcKeystore, ciphertext: &[u8]) -> VlcResult<Vec<u8>>;

    /// Releases or scrubs backend state (`pf_clean`).
    fn clean(&mut self, _keystore: &mut VlcKeystore) {}
}

/// Concrete [`CryptBackend`] adapter pairing a typed context (`p_ctx`) with
/// encrypt, decrypt, and cleanup callbacks.
pub struct CryptCallbacks<C, E, D, F> {
    pub ctx: C,
    pub on_encrypt: E,
    pub on_decrypt: D,
    pub on_clean: F,
}

impl<C, E, D, F> CryptCallbacks<C, E, D, F>
where
    E: FnMut(&mut VlcKeystore, &mut C, &[u8]) -> VlcResult<Vec<u8>>,
    D: FnMut(&mut VlcKeystore, &mut C, &[u8]) -> VlcResult<Vec<u8>>,
    F: FnMut(&mut VlcKeystore, &mut C),
{
    /// Constructs a new callback-backed crypt implementation.
    pub fn new(ctx: C, on_encrypt: E, on_decrypt: D, on_clean: F) -> Self {
        Self {
            ctx,
            on_encrypt,
            on_decrypt,
            on_clean,
        }
    }
}

impl<C, E, D, F> CryptBackend for CryptCallbacks<C, E, D, F>
where
    E: FnMut(&mut VlcKeystore, &mut C, &[u8]) -> VlcResult<Vec<u8>>,
    D: FnMut(&mut VlcKeystore, &mut C, &[u8]) -> VlcResult<Vec<u8>>,
    F: FnMut(&mut VlcKeystore, &mut C),
{
    fn encrypt(&mut self, keystore: &mut VlcKeystore, plaintext: &[u8]) -> VlcResult<Vec<u8>> {
        (self.on_encrypt)(keystore, &mut self.ctx, plaintext)
    }

    fn decrypt(&mut self, keystore: &mut VlcKeystore, ciphertext: &[u8]) -> VlcResult<Vec<u8>> {
        (self.on_decrypt)(keystore, &mut self.ctx, ciphertext)
    }

    fn clean(&mut self, keystore: &mut VlcKeystore) {
        (self.on_clean)(keystore, &mut self.ctx);
    }
}

/// Crypt extension descriptor for the keystore file module (`struct crypt`).
#[derive(Default)]
pub struct Crypt {
    backend: Option<Box<dyn CryptBackend>>,
}

impl Crypt {
    /// Creates an uninitialized `Crypt` descriptor.
    pub fn new() -> Self {
        Self { backend: None }
    }

    /// Creates an initialized `Crypt` descriptor from a concrete backend.
    pub fn with_backend<B: CryptBackend + 'static>(backend: B) -> Self {
        Self {
            backend: Some(Box::new(backend)),
        }
    }

    /// Creates an initialized `Crypt` descriptor from a boxed backend.
    pub fn from_boxed(backend: Box<dyn CryptBackend>) -> Self {
        Self {
            backend: Some(backend),
        }
    }

    /// Returns `true` if a crypt backend is currently attached.
    pub fn is_initialized(&self) -> bool {
        self.backend.is_some()
    }

    /// Replaces the attached backend, cleaning any previous backend first.
    pub fn set_backend<B: CryptBackend + 'static>(
        &mut self,
        keystore: &mut VlcKeystore,
        backend: B,
    ) {
        self.clean(keystore);
        self.backend = Some(Box::new(backend));
    }

    /// Encrypts `plaintext` via the attached `pf_encrypt` backend.
    pub fn encrypt(&mut self, keystore: &mut VlcKeystore, plaintext: &[u8]) -> VlcResult<Vec<u8>> {
        let backend = self.backend.as_mut().ok_or(VlcError::NoObj)?;
        backend.encrypt(keystore, plaintext)
    }

    /// Decrypts `ciphertext` via the attached `pf_decrypt` backend.
    pub fn decrypt(&mut self, keystore: &mut VlcKeystore, ciphertext: &[u8]) -> VlcResult<Vec<u8>> {
        let backend = self.backend.as_mut().ok_or(VlcError::NoObj)?;
        backend.decrypt(keystore, ciphertext)
    }

    /// Invokes `pf_clean` on the attached backend (if any) and clears it.
    pub fn clean(&mut self, keystore: &mut VlcKeystore) {
        if let Some(mut backend) = self.backend.take() {
            backend.clean(keystore);
        }
    }
}

impl fmt::Debug for Crypt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Crypt")
            .field("initialized", &self.backend.is_some())
            .finish()
    }
}

/// Initializes `crypt` using the supplied backend factory (`CryptInit`).
///
/// Cleans any previously attached backend before installing the new one.
pub fn crypt_init_with<B, F>(
    keystore: &mut VlcKeystore,
    crypt: &mut Crypt,
    init: F,
) -> VlcResult<()>
where
    B: CryptBackend + 'static,
    F: FnOnce(&mut VlcKeystore) -> VlcResult<B>,
{
    crypt.clean(keystore);
    let backend = init(keystore)?;
    crypt.set_backend(keystore, backend);
    Ok(())
}

/// Platform `CryptInit(vlc_keystore *, struct crypt *)` entry point.
///
/// In upstream VLC (`modules/keystore/file_crypt.h`), `CryptInit` is declared
/// here and implemented by OS-specific backends (`file_crypt_win32.c` and
/// `file_crypt_android.c`). Without an OS backend attached, this cleans any
/// existing state and returns [`VlcError::Unsupported`].
pub fn crypt_init(keystore: &mut VlcKeystore, crypt: &mut Crypt) -> VlcResult<()> {
    crypt.clean(keystore);
    if CRYPTFILE {
        Err(VlcError::Unsupported(
            "no platform keystore crypt backend attached; use crypt_init_with".into(),
        ))
    } else {
        Err(VlcError::Unsupported(
            "CRYPTFILE keystore encryption is only supported on Android and Windows".into(),
        ))
    }
}

/// Upstream C-named alias for [`crypt_init`].
#[allow(non_snake_case)]
pub fn CryptInit(keystore: &mut VlcKeystore, crypt: &mut Crypt) -> VlcResult<()> {
    crypt_init(keystore, crypt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn crypt_uninitialized_returns_no_obj() {
        let mut ks = VlcKeystore::new("file");
        let mut crypt = Crypt::new();
        assert!(!crypt.is_initialized());
        assert_eq!(crypt.encrypt(&mut ks, b"secret"), Err(VlcError::NoObj));
        assert_eq!(crypt.decrypt(&mut ks, b"secret"), Err(VlcError::NoObj));
        crypt.clean(&mut ks);
        assert!(!crypt.is_initialized());
    }

    #[test]
    fn crypt_callbacks_roundtrip_and_clean() {
        let mut ks = VlcKeystore::new("file");
        let mut crypt = Crypt::new();
        let cleaned = Rc::new(Cell::new(false));
        let cleaned_flag = Rc::clone(&cleaned);

        crypt_init_with(&mut ks, &mut crypt, |_ks| {
            Ok(CryptCallbacks::new(
                0x5Au8,
                |_ks, key, src| Ok(src.iter().map(|b| b ^ *key).collect()),
                |_ks, key, src| Ok(src.iter().map(|b| b ^ *key).collect()),
                move |_ks, key| {
                    *key = 0;
                    cleaned_flag.set(true);
                },
            ))
        })
        .expect("init should succeed");

        assert!(crypt.is_initialized());

        let plain = b"vlc-keystore-entry";
        let cipher = crypt.encrypt(&mut ks, plain).expect("encrypt");
        assert_ne!(cipher.as_slice(), plain);
        let recovered = crypt.decrypt(&mut ks, &cipher).expect("decrypt");
        assert_eq!(recovered, plain);

        assert_eq!(crypt.encrypt(&mut ks, &[]).expect("empty encrypt"), Vec::<u8>::new());
        assert_eq!(crypt.decrypt(&mut ks, &[]).expect("empty decrypt"), Vec::<u8>::new());

        crypt.clean(&mut ks);
        assert!(!crypt.is_initialized());
        assert!(cleaned.get());
    }

    #[test]
    fn crypt_init_cleans_prior_backend_and_reports_unsupported() {
        let mut ks = VlcKeystore::new("file");
        let cleaned = Rc::new(Cell::new(false));
        let cleaned_flag = Rc::clone(&cleaned);

        let mut crypt = Crypt::with_backend(CryptCallbacks::new(
            (),
            |_ks, _ctx, src| Ok(src.to_vec()),
            |_ks, _ctx, src| Ok(src.to_vec()),
            move |_ks, _ctx| cleaned_flag.set(true),
        ));
        assert!(crypt.is_initialized());

        let res = CryptInit(&mut ks, &mut crypt);
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
        assert!(!crypt.is_initialized());
        assert!(cleaned.get());
        assert_eq!(
            CRYPTFILE,
            cfg!(any(target_os = "android", target_os = "windows"))
        );
    }
}
