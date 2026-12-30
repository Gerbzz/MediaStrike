//! Pure-Rust port of `videolan/vlc` `modules/keystore/file_crypt_android.c`
//! (Crypt using `AndroidKeyStore`).
//!
//! Upstream provenance:
//! - File: `modules/keystore/file_crypt_android.c` (paired with `modules/keystore/file_crypt.h`)
//! - Copyright © 2016 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Faithfully preserves the Android KeyStore initialization state machine, JNI field/method
//! descriptor tables, `KeyGenParameterSpec` builder configuration (`AES/CBC/PKCS7Padding`,
//! 256-bit key under alias `"LibVLCAndroid"` in `"AndroidKeyStore"`), wire framing
//! (`[u32 iv_len][iv bytes][ciphertext bytes]`), and real AES-256-CBC + PKCS#7 cryptography.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// Cipher transformation string passed to `javax.crypto.Cipher.getInstance`.
pub const VLC_CIPHER: &str = "AES/CBC/PKCS7Padding";

/// Thread attachment name passed to `android_getEnv(..., "android keystore")`.
pub const ANDROID_KEYSTORE_THREAD_NAME: &str = "android keystore";

/// Key alias stored in the Android KeyStore (`LibVLCAndroid`).
pub const ANDROID_KEYSTORE_ALIAS: &str = "LibVLCAndroid";

/// Android KeyStore provider name (`AndroidKeyStore`).
pub const ANDROID_KEYSTORE_PROVIDER: &str = "AndroidKeyStore";

/// Symmetric AES key size in bits passed to `KeyGenParameterSpec.Builder.setKeySize(256)`.
pub const ANDROID_KEY_SIZE_BITS: u32 = 256;

/// AES block length in bytes (128-bit block).
pub const AES_BLOCK_SIZE: usize = 16;

/// AES-256 key length in bytes.
pub const AES_256_KEY_LEN: usize = 32;

/// `android.security.keystore.KeyProperties.PURPOSE_ENCRYPT` bitmask.
pub const PURPOSE_ENCRYPT: u32 = 1 << 0;

/// `android.security.keystore.KeyProperties.PURPOSE_DECRYPT` bitmask.
pub const PURPOSE_DECRYPT: u32 = 1 << 1;

/// `android.security.keystore.KeyProperties.BLOCK_MODE_CBC`.
pub const BLOCK_MODE_CBC: &str = "CBC";

/// `android.security.keystore.KeyProperties.ENCRYPTION_PADDING_PKCS7`.
pub const ENCRYPTION_PADDING_PKCS7: &str = "PKCS7Padding";

/// `android.security.keystore.KeyProperties.KEY_ALGORITHM_AES`.
pub const KEY_ALGORITHM_AES: &str = "AES";

/// `javax.crypto.Cipher.ENCRYPT_MODE`.
pub const CIPHER_ENCRYPT_MODE: i32 = 1;

/// `javax.crypto.Cipher.DECRYPT_MODE`.
pub const CIPHER_DECRYPT_MODE: i32 = 2;

/// Cipher direction mirroring `Cipher.ENCRYPT_MODE` and `Cipher.DECRYPT_MODE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CipherMode {
    Encrypt,
    Decrypt,
}

impl CipherMode {
    /// Returns the Java `javax.crypto.Cipher` integer mode constant.
    pub const fn as_jint(self) -> i32 {
        match self {
            Self::Encrypt => CIPHER_ENCRYPT_MODE,
            Self::Decrypt => CIPHER_DECRYPT_MODE,
        }
    }
}

/// JNI method or constructor signature captured in `InitJni` / `InitJniGenKey`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct JniMethodDescriptor {
    pub class_name: &'static str,
    pub method_name: &'static str,
    pub signature: &'static str,
    pub is_static: bool,
}

/// JNI static field signature captured in `InitJni` / `InitJniGenKey`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct JniFieldDescriptor {
    pub class_name: &'static str,
    pub field_name: &'static str,
    pub signature: &'static str,
}

/// Mirrors `fields.KeyProperties` from `file_crypt_android.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AndroidKeyProperties {
    pub purpose_encrypt: u32,
    pub purpose_decrypt: u32,
    pub block_mode_cbc: String,
    pub encryption_padding_pkcs7: String,
    pub key_algorithm_aes: String,
}

impl Default for AndroidKeyProperties {
    fn default() -> Self {
        Self {
            purpose_encrypt: PURPOSE_ENCRYPT,
            purpose_decrypt: PURPOSE_DECRYPT,
            block_mode_cbc: BLOCK_MODE_CBC.to_string(),
            encryption_padding_pkcs7: ENCRYPTION_PADDING_PKCS7.to_string(),
            key_algorithm_aes: KEY_ALGORITHM_AES.to_string(),
        }
    }
}

/// Resolved JNI class, method, and constant descriptors mirroring `static struct fields`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct JniFields {
    pub core_initialized: bool,
    pub gen_key_initialized: bool,
    pub vlc_cipher: String,
    pub encrypt_mode: i32,
    pub decrypt_mode: i32,
    pub key_properties: AndroidKeyProperties,
    pub methods: Vec<JniMethodDescriptor>,
    pub static_fields: Vec<JniFieldDescriptor>,
}

impl Default for JniFields {
    fn default() -> Self {
        Self {
            core_initialized: false,
            gen_key_initialized: false,
            vlc_cipher: VLC_CIPHER.to_string(),
            encrypt_mode: CIPHER_ENCRYPT_MODE,
            decrypt_mode: CIPHER_DECRYPT_MODE,
            key_properties: AndroidKeyProperties::default(),
            methods: Vec::new(),
            static_fields: Vec::new(),
        }
    }
}

/// Mirrors `android.security.keystore.KeyGenParameterSpec`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeyGenParameterSpec {
    pub alias: String,
    pub purposes: u32,
    pub key_size: u32,
    pub block_modes: Vec<String>,
    pub encryption_paddings: Vec<String>,
}

/// Mirrors `android.security.keystore.KeyGenParameterSpec$Builder`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeyGenParameterSpecBuilder {
    alias: String,
    purposes: u32,
    key_size: u32,
    block_modes: Vec<String>,
    encryption_paddings: Vec<String>,
}

impl KeyGenParameterSpecBuilder {
    /// `new KeyGenParameterSpec.Builder(String keystoreAlias, int purposes)`
    pub fn new(alias: impl Into<String>, purposes: u32) -> Self {
        Self {
            alias: alias.into(),
            purposes,
            key_size: 0,
            block_modes: Vec::new(),
            encryption_paddings: Vec::new(),
        }
    }

    /// `Builder.setKeySize(int keySize)`
    pub fn set_key_size(mut self, key_size: u32) -> Self {
        self.key_size = key_size;
        self
    }

    /// `Builder.setBlockModes(String... blockModes)`
    pub fn set_block_modes(mut self, block_modes: Vec<String>) -> Self {
        self.block_modes = block_modes;
        self
    }

    /// `Builder.setEncryptionPaddings(String... encryptionPaddings)`
    pub fn set_encryption_paddings(mut self, paddings: Vec<String>) -> Self {
        self.encryption_paddings = paddings;
        self
    }

    /// `Builder.build()`
    pub fn build(self) -> VlcResult<KeyGenParameterSpec> {
        if self.alias.is_empty() {
            return Err(VlcError::InvalidArg("keystore alias cannot be empty".into()));
        }
        if self.purposes == 0 {
            return Err(VlcError::InvalidArg("keystore purposes cannot be 0".into()));
        }
        if self.key_size != ANDROID_KEY_SIZE_BITS {
            return Err(VlcError::Unsupported(format!(
                "unsupported AES key size {}, expected {}",
                self.key_size, ANDROID_KEY_SIZE_BITS
            )));
        }
        if !self.block_modes.iter().any(|m| m == BLOCK_MODE_CBC) {
            return Err(VlcError::Unsupported("CBC block mode is required".into()));
        }
        if !self
            .encryption_paddings
            .iter()
            .any(|p| p == ENCRYPTION_PADDING_PKCS7)
        {
            return Err(VlcError::Unsupported(
                "PKCS7Padding encryption padding is required".into(),
            ));
        }
        Ok(KeyGenParameterSpec {
            alias: self.alias,
            purposes: self.purposes,
            key_size: self.key_size,
            block_modes: self.block_modes,
            encryption_paddings: self.encryption_paddings,
        })
    }
}

/// Mirrors `javax.crypto.spec.IvParameterSpec`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IvParameterSpec {
    pub iv: Vec<u8>,
}

impl IvParameterSpec {
    pub fn new(iv: Vec<u8>) -> VlcResult<Self> {
        if iv.len() != AES_BLOCK_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "invalid AES-CBC IV length {}, expected {}",
                iv.len(),
                AES_BLOCK_SIZE
            )));
        }
        Ok(Self { iv })
    }
}

/// Represents a `javax.crypto.SecretKey` entry stored in `"AndroidKeyStore"`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SecretKey {
    pub alias: String,
    pub provider: String,
    pub algorithm: String,
    pub key_bytes: [u8; AES_256_KEY_LEN],
    pub spec: KeyGenParameterSpec,
}

/// Host abstraction for Android JNI / `AndroidKeyStore` operations.
///
/// Mirrors the JNI environment (`GET_ENV()`), keystore lookup/generation, and
/// Android-provided encryption IV generation.
pub trait AndroidKeyStoreBackend: Send + Sync {
    /// Whether the thread can attach to the JVM (`android_getEnv`).
    fn has_env(&self) -> bool;

    /// Fetches an existing `SecretKey` entry for `(provider, alias)`.
    fn get_secret_key(&self, provider: &str, alias: &str) -> VlcResult<Option<SecretKey>>;

    /// Generates and persists a new `SecretKey` matching `spec` in `provider`.
    fn generate_secret_key(
        &self,
        provider: &str,
        algorithm: &str,
        spec: &KeyGenParameterSpec,
    ) -> VlcResult<SecretKey>;

    /// Produces a fresh 16-byte IV for `Cipher.init(ENCRYPT_MODE, key, null)` + `Cipher.getIV()`.
    fn next_encrypt_iv(&self) -> VlcResult<[u8; AES_BLOCK_SIZE]>;
}

/// Deterministic, thread-safe in-memory `AndroidKeyStore` backend for pure-Rust
/// execution and unit testing.
#[derive(Debug)]
pub struct InMemoryAndroidKeyStore {
    env_available: bool,
    fail_on_generate: bool,
    entries: Mutex<HashMap<(String, String), SecretKey>>,
    rng_state: Mutex<u64>,
}

impl Default for InMemoryAndroidKeyStore {
    fn default() -> Self {
        Self::new(0x564c_435f_4b45_5953) // "VLC_KEYS"
    }
}

impl InMemoryAndroidKeyStore {
    /// Creates a new in-memory Android KeyStore seeded with `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            env_available: true,
            fail_on_generate: false,
            entries: Mutex::new(HashMap::new()),
            rng_state: Mutex::new(if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed }),
        }
    }

    /// Simulates a missing JNI environment (`GET_ENV() == NULL`).
    pub fn with_missing_env(mut self) -> Self {
        self.env_available = false;
        self
    }

    /// Simulates a key-generation failure (`GenerateKey(...) == NULL`).
    pub fn with_generate_failure(mut self) -> Self {
        self.fail_on_generate = true;
        self
    }

    /// Pre-populates a key entry in the simulated Android KeyStore.
    pub fn insert_key(&self, key: SecretKey) -> VlcResult<()> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| VlcError::Generic("keystore mutex poisoned".into()))?;
        guard.insert((key.provider.clone(), key.alias.clone()), key);
        Ok(())
    }

    fn next_u64(&self) -> VlcResult<u64> {
        let mut state = self
            .rng_state
            .lock()
            .map_err(|_| VlcError::Generic("rng mutex poisoned".into()))?;
        // SplitMix64 step for deterministic non-repeating test key/IV derivation.
        *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        Ok(z ^ (z >> 31))
    }

    fn fill_random_bytes(&self, out: &mut [u8]) -> VlcResult<()> {
        let mut i = 0;
        while i < out.len() {
            let bytes = self.next_u64()?.to_le_bytes();
            let take = (out.len() - i).min(bytes.len());
            out[i..i + take].copy_from_slice(&bytes[..take]);
            i += take;
        }
        Ok(())
    }
}

impl AndroidKeyStoreBackend for InMemoryAndroidKeyStore {
    fn has_env(&self) -> bool {
        self.env_available
    }

    fn get_secret_key(&self, provider: &str, alias: &str) -> VlcResult<Option<SecretKey>> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| VlcError::Generic("keystore mutex poisoned".into()))?;
        Ok(guard.get(&(provider.to_string(), alias.to_string())).cloned())
    }

    fn generate_secret_key(
        &self,
        provider: &str,
        algorithm: &str,
        spec: &KeyGenParameterSpec,
    ) -> VlcResult<SecretKey> {
        if self.fail_on_generate {
            return Err(VlcError::Generic("KeyGenerator.generateKey failed".into()));
        }
        if provider != ANDROID_KEYSTORE_PROVIDER {
            return Err(VlcError::Unsupported(format!(
                "unsupported keystore provider: {provider}"
            )));
        }
        if algorithm != KEY_ALGORITHM_AES {
            return Err(VlcError::Unsupported(format!(
                "unsupported key algorithm: {algorithm}"
            )));
        }

        let mut key_bytes = [0u8; AES_256_KEY_LEN];
        self.fill_random_bytes(&mut key_bytes)?;

        let key = SecretKey {
            alias: spec.alias.clone(),
            provider: provider.to_string(),
            algorithm: algorithm.to_string(),
            key_bytes,
            spec: spec.clone(),
        };

        let mut guard = self
            .entries
            .lock()
            .map_err(|_| VlcError::Generic("keystore mutex poisoned".into()))?;
        guard.insert((provider.to_string(), spec.alias.clone()), key.clone());
        Ok(key)
    }

    fn next_encrypt_iv(&self) -> VlcResult<[u8; AES_BLOCK_SIZE]> {
        let mut iv = [0u8; AES_BLOCK_SIZE];
        self.fill_random_bytes(&mut iv)?;
        Ok(iv)
    }
}

/// Keystore context mirroring `vlc_keystore` logging and backend handle.
pub struct VlcKeystore {
    pub backend: Arc<dyn AndroidKeyStoreBackend>,
    errors: Mutex<Vec<String>>,
}

impl Default for VlcKeystore {
    fn default() -> Self {
        Self::new(Arc::new(InMemoryAndroidKeyStore::default()))
    }
}

impl VlcKeystore {
    /// Creates a `VlcKeystore` backed by the provided `AndroidKeyStoreBackend`.
    pub fn new(backend: Arc<dyn AndroidKeyStoreBackend>) -> Self {
        Self {
            backend,
            errors: Mutex::new(Vec::new()),
        }
    }

    /// Mirrors `msg_Err(p_keystore, "%s", ...)` when `check_expection` logs an exception.
    pub fn msg_err(&self, msg: impl Into<String>) {
        if let Ok(mut guard) = self.errors.lock() {
            guard.push(msg.into());
        }
    }

    /// Returns a snapshot of logged error messages.
    pub fn logged_errors(&self) -> Vec<String> {
        self.errors
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

/// Mirrors `static bool check_expection(vlc_keystore *, JNIEnv *)`.
///
/// Logs any pending exception via `msg_Err` (falling back to `"unknown exception"`)
/// and returns `true` when an exception was present.
pub fn check_exception(keystore: &VlcKeystore, pending_exception: Option<&str>) -> bool {
    match pending_exception {
        Some(desc) => {
            if desc.is_empty() {
                keystore.msg_err("unknown exception");
            } else {
                keystore.msg_err(desc);
            }
            true
        }
        None => false,
    }
}

/// Mirrors `static int InitJni(vlc_keystore *p_keystore, JNIEnv *p_env)`.
///
/// Populates all core JNI method/field descriptors for `Object`, `KeyStore`,
/// `KeyStore$SecretKeyEntry`, `IvParameterSpec`, `Cipher`, and `VLC_CIPHER`.
pub fn init_jni(keystore: &VlcKeystore, fields: &mut JniFields) -> VlcResult<()> {
    if !keystore.backend.has_env() {
        return Err(VlcError::Generic(format!(
            "failed to acquire JNIEnv for {}",
            ANDROID_KEYSTORE_THREAD_NAME
        )));
    }

    fields.methods.extend([
        JniMethodDescriptor {
            class_name: "java/lang/Object",
            method_name: "toString",
            signature: "()Ljava/lang/String;",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "java/security/KeyStore",
            method_name: "getInstance",
            signature: "(Ljava/lang/String;)Ljava/security/KeyStore;",
            is_static: true,
        },
        JniMethodDescriptor {
            class_name: "java/security/KeyStore",
            method_name: "load",
            signature: "(Ljava/security/KeyStore$LoadStoreParameter;)V",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "java/security/KeyStore",
            method_name: "getEntry",
            signature: "(Ljava/lang/String;Ljava/security/KeyStore$ProtectionParameter;)Ljava/security/KeyStore$Entry;",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "java/security/KeyStore$SecretKeyEntry",
            method_name: "getSecretKey",
            signature: "()Ljavax/crypto/SecretKey;",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "javax/crypto/spec/IvParameterSpec",
            method_name: "<init>",
            signature: "([B)V",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "javax/crypto/Cipher",
            method_name: "getInstance",
            signature: "(Ljava/lang/String;)Ljavax/crypto/Cipher;",
            is_static: true,
        },
        JniMethodDescriptor {
            class_name: "javax/crypto/Cipher",
            method_name: "init",
            signature: "(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "javax/crypto/Cipher",
            method_name: "doFinal",
            signature: "([B)[B",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "javax/crypto/Cipher",
            method_name: "getIV",
            signature: "()[B",
            is_static: false,
        },
    ]);

    fields.static_fields.extend([
        JniFieldDescriptor {
            class_name: "javax/crypto/Cipher",
            field_name: "ENCRYPT_MODE",
            signature: "I",
        },
        JniFieldDescriptor {
            class_name: "javax/crypto/Cipher",
            field_name: "DECRYPT_MODE",
            signature: "I",
        },
    ]);

    fields.encrypt_mode = CIPHER_ENCRYPT_MODE;
    fields.decrypt_mode = CIPHER_DECRYPT_MODE;
    fields.vlc_cipher = VLC_CIPHER.to_string();
    fields.core_initialized = true;

    Ok(())
}

/// Mirrors `static int InitJniGenKey(vlc_keystore *p_keystore, JNIEnv *p_env)`.
///
/// Populates JNI descriptors for `KeyProperties`, `KeyGenParameterSpec$Builder`,
/// and `KeyGenerator`.
pub fn init_jni_gen_key(keystore: &VlcKeystore, fields: &mut JniFields) -> VlcResult<()> {
    if !keystore.backend.has_env() {
        return Err(VlcError::Generic(format!(
            "failed to acquire JNIEnv for {}",
            ANDROID_KEYSTORE_THREAD_NAME
        )));
    }

    fields.static_fields.extend([
        JniFieldDescriptor {
            class_name: "android/security/keystore/KeyProperties",
            field_name: "PURPOSE_ENCRYPT",
            signature: "I",
        },
        JniFieldDescriptor {
            class_name: "android/security/keystore/KeyProperties",
            field_name: "PURPOSE_DECRYPT",
            signature: "I",
        },
        JniFieldDescriptor {
            class_name: "android/security/keystore/KeyProperties",
            field_name: "BLOCK_MODE_CBC",
            signature: "Ljava/lang/String;",
        },
        JniFieldDescriptor {
            class_name: "android/security/keystore/KeyProperties",
            field_name: "ENCRYPTION_PADDING_PKCS7",
            signature: "Ljava/lang/String;",
        },
        JniFieldDescriptor {
            class_name: "android/security/keystore/KeyProperties",
            field_name: "KEY_ALGORITHM_AES",
            signature: "Ljava/lang/String;",
        },
    ]);

    fields.methods.extend([
        JniMethodDescriptor {
            class_name: "android/security/keystore/KeyGenParameterSpec$Builder",
            method_name: "<init>",
            signature: "(Ljava/lang/String;I)V",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "android/security/keystore/KeyGenParameterSpec$Builder",
            method_name: "setKeySize",
            signature: "(I)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "android/security/keystore/KeyGenParameterSpec$Builder",
            method_name: "setBlockModes",
            signature: "([Ljava/lang/String;)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "android/security/keystore/KeyGenParameterSpec$Builder",
            method_name: "setEncryptionPaddings",
            signature: "([Ljava/lang/String;)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "android/security/keystore/KeyGenParameterSpec$Builder",
            method_name: "build",
            signature: "()Landroid/security/keystore/KeyGenParameterSpec;",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "javax/crypto/KeyGenerator",
            method_name: "getInstance",
            signature: "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/KeyGenerator;",
            is_static: true,
        },
        JniMethodDescriptor {
            class_name: "javax/crypto/KeyGenerator",
            method_name: "init",
            signature: "(Ljava/security/spec/AlgorithmParameterSpec;)V",
            is_static: false,
        },
        JniMethodDescriptor {
            class_name: "javax/crypto/KeyGenerator",
            method_name: "generateKey",
            signature: "()Ljavax/crypto/SecretKey;",
            is_static: false,
        },
    ]);

    fields.key_properties = AndroidKeyProperties::default();
    fields.gen_key_initialized = true;
    Ok(())
}

/// Mirrors `static jobject GenerateKey(vlc_keystore *, JNIEnv *, jstringAlias, jstringProvider)`.
///
/// Generates an AES-256 `AES/CBC/PKCS7Padding` key stored by the Android KeyStore.
pub fn generate_key(
    keystore: &VlcKeystore,
    fields: &mut JniFields,
    alias: &str,
    provider: &str,
) -> VlcResult<SecretKey> {
    if !fields.gen_key_initialized {
        init_jni_gen_key(keystore, fields)?;
    }

    let purposes = fields.key_properties.purpose_encrypt | fields.key_properties.purpose_decrypt;
    let spec = KeyGenParameterSpecBuilder::new(alias, purposes)
        .set_key_size(ANDROID_KEY_SIZE_BITS)
        .set_block_modes(vec![fields.key_properties.block_mode_cbc.clone()])
        .set_encryption_paddings(vec![fields.key_properties.encryption_padding_pkcs7.clone()])
        .build()?;

    keystore
        .backend
        .generate_secret_key(provider, &fields.key_properties.key_algorithm_aes, &spec)
}

/// Shared state mirroring the `static` variables in `file_crypt_android.c`
/// (`s_lock`, `s_init`, `s_jkey`, `fields`).
#[derive(Debug, Default)]
pub struct AndroidCryptState {
    inner: Mutex<AndroidCryptInner>,
}

#[derive(Debug, Default)]
struct AndroidCryptInner {
    initialized: bool,
    fields: JniFields,
    key: Option<SecretKey>,
}

impl AndroidCryptState {
    /// Creates an uninitialized `AndroidCryptState`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether `CryptInit` has run initialization.
    pub fn is_initialized(&self) -> bool {
        self.inner.lock().map(|g| g.initialized).unwrap_or(false)
    }

    /// Returns a clone of the cached `SecretKey` (`s_jkey`) if initialized.
    pub fn cached_key(&self) -> Option<SecretKey> {
        self.inner.lock().ok().and_then(|g| g.key.clone())
    }

    /// Returns a snapshot of the resolved `JniFields`.
    pub fn fields(&self) -> Option<JniFields> {
        self.inner.lock().ok().map(|g| g.fields.clone())
    }
}

/// Mirrors `static void AndroidInit(vlc_keystore *p_keystore)`.
///
/// Initializes JNI fields, fetches the `"LibVLCAndroid"` key stored by `"AndroidKeyStore"`,
/// or generates a new key if absent.
pub fn android_init(keystore: &VlcKeystore, inner: &mut AndroidCryptInner) -> VlcResult<()> {
    if !keystore.backend.has_env() {
        return Err(VlcError::Generic("android_getEnv returned NULL".into()));
    }

    init_jni(keystore, &mut inner.fields)?;

    let existing = keystore
        .backend
        .get_secret_key(ANDROID_KEYSTORE_PROVIDER, ANDROID_KEYSTORE_ALIAS)?;

    let key = match existing {
        Some(k) => k,
        None => generate_key(
            keystore,
            &mut inner.fields,
            ANDROID_KEYSTORE_ALIAS,
            ANDROID_KEYSTORE_PROVIDER,
        )?,
    };

    inner.key = Some(key);
    Ok(())
}

/// Mirrors `static size_t Process(...)`: executes `Cipher.doFinal` and optionally
/// prepends `[u32 iv_len][iv]` before the ciphertext.
pub fn process_cipher_payload(
    mode: CipherMode,
    key: &[u8; AES_256_KEY_LEN],
    iv: &[u8],
    src: &[u8],
    prepend_iv: bool,
) -> VlcResult<Vec<u8>> {
    let iv_arr: [u8; AES_BLOCK_SIZE] = iv.try_into().map_err(|_| {
        VlcError::InvalidArg(format!(
            "AES-CBC requires {AES_BLOCK_SIZE}-byte IV, got {}",
            iv.len()
        ))
    })?;

    let transformed = match mode {
        CipherMode::Encrypt => aes256_cbc_encrypt(key, &iv_arr, src),
        CipherMode::Decrypt => aes256_cbc_decrypt(key, &iv_arr, src)?,
    };

    if transformed.is_empty() {
        return Err(VlcError::Generic(
            "Cipher.doFinal produced empty output".into(),
        ));
    }

    if prepend_iv && !iv.is_empty() {
        let iv_len = u32::try_from(iv.len())
            .map_err(|_| VlcError::InvalidArg("IV length exceeds u32".into()))?;
        let mut out = Vec::with_capacity(4 + iv.len() + transformed.len());
        out.extend_from_slice(&iv_len.to_ne_bytes());
        out.extend_from_slice(iv);
        out.extend_from_slice(&transformed);
        Ok(out)
    } else {
        Ok(transformed)
    }
}

/// Mirrors `static size_t AndroidEncrypt(vlc_keystore *, void *, const uint8_t *, size_t, uint8_t **)`.
///
/// Encrypts `src` using `AES/CBC/PKCS7Padding` and prepends the 4-byte native-endian
/// IV length and IV bytes before the ciphertext.
pub fn android_encrypt(
    state: &AndroidCryptState,
    keystore: &VlcKeystore,
    src: &[u8],
) -> VlcResult<Vec<u8>> {
    if !keystore.backend.has_env() {
        return Err(VlcError::Generic("android_getEnv returned NULL".into()));
    }

    let key = state
        .cached_key()
        .ok_or_else(|| VlcError::Generic("AndroidKeyStore key is not initialized".into()))?;

    let iv = keystore.backend.next_encrypt_iv()?;
    process_cipher_payload(CipherMode::Encrypt, &key.key_bytes, &iv, src, true)
}

/// Mirrors `static size_t AndroidDecrypt(vlc_keystore *, void *, const uint8_t *, size_t, uint8_t **)`.
///
/// Parses the `[u32 iv_len][iv][ciphertext]` blob generated by [`android_encrypt`]
/// and decrypts the payload with `AES/CBC/PKCS7Padding`.
pub fn android_decrypt(
    state: &AndroidCryptState,
    keystore: &VlcKeystore,
    src: &[u8],
) -> VlcResult<Vec<u8>> {
    if !keystore.backend.has_env() {
        return Err(VlcError::Generic("android_getEnv returned NULL".into()));
    }

    let key = state
        .cached_key()
        .ok_or_else(|| VlcError::Generic("AndroidKeyStore key is not initialized".into()))?;

    if src.len() < std::mem::size_of::<u32>() {
        return Err(VlcError::InvalidArg(
            "encrypted blob shorter than 4-byte IV length header".into(),
        ));
    }

    let iv_len = u32::from_ne_bytes([src[0], src[1], src[2], src[3]]) as usize;
    if iv_len == 0 {
        return Err(VlcError::InvalidArg("IV length header cannot be 0".into()));
    }

    let payload_offset = std::mem::size_of::<u32>()
        .checked_add(iv_len)
        .ok_or_else(|| VlcError::InvalidArg("IV length overflow".into()))?;
    if src.len() < payload_offset {
        return Err(VlcError::InvalidArg(
            "encrypted blob truncated before end of IV".into(),
        ));
    }

    let iv_slice = &src[std::mem::size_of::<u32>()..payload_offset];
    let iv_spec = IvParameterSpec::new(iv_slice.to_vec())?;
    let ciphertext = &src[payload_offset..];

    process_cipher_payload(
        CipherMode::Decrypt,
        &key.key_bytes,
        &iv_spec.iv,
        ciphertext,
        false,
    )
}

/// Cryptographic callbacks populated by [`crypt_init`] (mirrors `struct crypt` in `file_crypt.h`).
#[derive(Clone)]
pub struct Crypt {
    state: Arc<AndroidCryptState>,
    pub pf_encrypt: fn(&AndroidCryptState, &VlcKeystore, &[u8]) -> VlcResult<Vec<u8>>,
    pub pf_decrypt: fn(&AndroidCryptState, &VlcKeystore, &[u8]) -> VlcResult<Vec<u8>>,
}

impl Crypt {
    /// Encrypts plaintext using `pf_encrypt`.
    pub fn encrypt(&self, keystore: &VlcKeystore, src: &[u8]) -> VlcResult<Vec<u8>> {
        (self.pf_encrypt)(&self.state, keystore, src)
    }

    /// Decrypts ciphertext blob using `pf_decrypt`.
    pub fn decrypt(&self, keystore: &VlcKeystore, src: &[u8]) -> VlcResult<Vec<u8>> {
        (self.pf_decrypt)(&self.state, keystore, src)
    }

    /// Returns a reference to the underlying `AndroidCryptState`.
    pub fn state(&self) -> &AndroidCryptState {
        &self.state
    }
}

/// Mirrors `int CryptInit(vlc_keystore *p_keystore, struct crypt *p_crypt)`.
///
/// Matches the exact one-shot initialization semantics of `file_crypt_android.c`:
/// locks `state`, runs `AndroidInit` on the first call (`!s_init`), sets `s_init = true`,
/// returns `Err` (`VLC_EGENERIC`) if `s_jkey == NULL`, and otherwise binds
/// `AndroidEncrypt` and `AndroidDecrypt`.
pub fn crypt_init(state: Arc<AndroidCryptState>, keystore: &VlcKeystore) -> VlcResult<Crypt> {
    {
        let mut guard = state
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("crypt state mutex poisoned".into()))?;

        if !guard.initialized {
            let init_res = android_init(keystore, &mut guard);
            guard.initialized = true;
            if let Err(err) = init_res {
                keystore.msg_err(err.to_string());
            }
        }

        if guard.key.is_none() {
            return Err(VlcError::Generic(
                "AndroidKeyStore key unavailable after initialization".into(),
            ));
        }
    }

    Ok(Crypt {
        state,
        pf_encrypt: android_encrypt,
        pf_decrypt: android_decrypt,
    })
}

/// Process-wide singleton wrapper mirroring the `static` state in `CryptInit`.
pub fn crypt_init_global(keystore: &VlcKeystore) -> VlcResult<Crypt> {
    static GLOBAL_STATE: OnceLock<Arc<AndroidCryptState>> = OnceLock::new();
    let state = GLOBAL_STATE
        .get_or_init(|| Arc::new(AndroidCryptState::new()))
        .clone();
    crypt_init(state, keystore)
}

// ============================================================================
// Pure-Rust AES-256-CBC + PKCS#7 (FIPS 197 + RFC 5652 / PKCS#7)
// ============================================================================

const AES_SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

const AES_INV_SBOX: [u8; 256] = [
    0x52, 0x09, 0x6a, 0xd5, 0x30, 0x36, 0xa5, 0x38, 0xbf, 0x40, 0xa3, 0x9e, 0x81, 0xf3, 0xd7, 0xfb,
    0x7c, 0xe3, 0x39, 0x82, 0x9b, 0x2f, 0xff, 0x87, 0x34, 0x8e, 0x43, 0x44, 0xc4, 0xde, 0xe9, 0xcb,
    0x54, 0x7b, 0x94, 0x32, 0xa6, 0xc2, 0x23, 0x3d, 0xee, 0x4c, 0x95, 0x0b, 0x42, 0xfa, 0xc3, 0x4e,
    0x08, 0x2e, 0xa1, 0x66, 0x28, 0xd9, 0x24, 0xb2, 0x76, 0x5b, 0xa2, 0x49, 0x6d, 0x8b, 0xd1, 0x25,
    0x72, 0xf8, 0xf6, 0x64, 0x86, 0x68, 0x98, 0x16, 0xd4, 0xa4, 0x5c, 0xcc, 0x5d, 0x65, 0xb6, 0x92,
    0x6c, 0x70, 0x48, 0x50, 0xfd, 0xed, 0xb9, 0xda, 0x5e, 0x15, 0x46, 0x57, 0xa7, 0x8d, 0x9d, 0x84,
    0x90, 0xd8, 0xab, 0x00, 0x8c, 0xbc, 0xd3, 0x0a, 0xf7, 0xe4, 0x58, 0x05, 0xb8, 0xb3, 0x45, 0x06,
    0xd0, 0x2c, 0x1e, 0x8f, 0xca, 0x3f, 0x0f, 0x02, 0xc1, 0xaf, 0xbd, 0x03, 0x01, 0x13, 0x8a, 0x6b,
    0x3a, 0x91, 0x11, 0x41, 0x4f, 0x67, 0xdc, 0xea, 0x97, 0xf2, 0xcf, 0xce, 0xf0, 0xb4, 0xe6, 0x73,
    0x96, 0xac, 0x74, 0x22, 0xe7, 0xad, 0x35, 0x85, 0xe2, 0xf9, 0x37, 0xe8, 0x1c, 0x75, 0xdf, 0x6e,
    0x47, 0xf1, 0x1a, 0x71, 0x1d, 0x29, 0xc5, 0x89, 0x6f, 0xb7, 0x62, 0x0e, 0xaa, 0x18, 0xbe, 0x1b,
    0xfc, 0x56, 0x3e, 0x4b, 0xc6, 0xd2, 0x79, 0x20, 0x9a, 0xdb, 0xc0, 0xfe, 0x78, 0xcd, 0x5a, 0xf4,
    0x1f, 0xdd, 0xa8, 0x33, 0x88, 0x07, 0xc7, 0x31, 0xb1, 0x12, 0x10, 0x59, 0x27, 0x80, 0xec, 0x5f,
    0x60, 0x51, 0x7f, 0xa9, 0x19, 0xb5, 0x4a, 0x0d, 0x2d, 0xe5, 0x7a, 0x9f, 0x93, 0xc9, 0x9c, 0xef,
    0xa0, 0xe0, 0x3b, 0x4d, 0xae, 0x2a, 0xf5, 0xb0, 0xc8, 0xeb, 0xbb, 0x3c, 0x83, 0x53, 0x99, 0x61,
    0x17, 0x2b, 0x04, 0x7e, 0xba, 0x77, 0xd6, 0x26, 0xe1, 0x69, 0x14, 0x63, 0x55, 0x21, 0x0c, 0x7d,
];

const AES_RCON: [u8; 8] = [0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40];

#[inline]
const fn xtime(x: u8) -> u8 {
    (x << 1) ^ (if (x & 0x80) != 0 { 0x1b } else { 0x00 })
}

fn aes256_expand_key(key: &[u8; AES_256_KEY_LEN]) -> [[u8; 16]; 15] {
    let mut w = [[0u8; 4]; 60];
    for i in 0..8 {
        w[i] = [key[4 * i], key[4 * i + 1], key[4 * i + 2], key[4 * i + 3]];
    }
    for i in 8..60 {
        let mut temp = w[i - 1];
        if i % 8 == 0 {
            temp = [
                AES_SBOX[temp[1] as usize] ^ AES_RCON[i / 8],
                AES_SBOX[temp[2] as usize],
                AES_SBOX[temp[3] as usize],
                AES_SBOX[temp[0] as usize],
            ];
        } else if i % 8 == 4 {
            temp = [
                AES_SBOX[temp[0] as usize],
                AES_SBOX[temp[1] as usize],
                AES_SBOX[temp[2] as usize],
                AES_SBOX[temp[3] as usize],
            ];
        }
        let prev = w[i - 8];
        w[i] = [
            prev[0] ^ temp[0],
            prev[1] ^ temp[1],
            prev[2] ^ temp[2],
            prev[3] ^ temp[3],
        ];
    }

    let mut round_keys = [[0u8; 16]; 15];
    for (rk_idx, rk) in round_keys.iter_mut().enumerate() {
        for c in 0..4 {
            let word = w[rk_idx * 4 + c];
            rk[c * 4..c * 4 + 4].copy_from_slice(&word);
        }
    }
    round_keys
}

fn add_round_key(state: &mut [u8; 16], round_key: &[u8; 16]) {
    for (s, k) in state.iter_mut().zip(round_key.iter()) {
        *s ^= *k;
    }
}

fn sub_bytes(state: &mut [u8; 16]) {
    for b in state.iter_mut() {
        *b = AES_SBOX[*b as usize];
    }
}

fn inv_sub_bytes(state: &mut [u8; 16]) {
    for b in state.iter_mut() {
        *b = AES_INV_SBOX[*b as usize];
    }
}

fn shift_rows(state: &mut [u8; 16]) {
    // Row 1: left shift 1
    let t = state[1];
    state[1] = state[5];
    state[5] = state[9];
    state[9] = state[13];
    state[13] = t;

    // Row 2: left shift 2
    state.swap(2, 10);
    state.swap(6, 14);

    // Row 3: left shift 3 (= right shift 1)
    let t = state[15];
    state[15] = state[11];
    state[11] = state[7];
    state[7] = state[3];
    state[3] = t;
}

fn inv_shift_rows(state: &mut [u8; 16]) {
    // Row 1: right shift 1
    let t = state[13];
    state[13] = state[9];
    state[9] = state[5];
    state[5] = state[1];
    state[1] = t;

    // Row 2: right shift 2
    state.swap(2, 10);
    state.swap(6, 14);

    // Row 3: right shift 3 (= left shift 1)
    let t = state[3];
    state[3] = state[7];
    state[7] = state[11];
    state[11] = state[15];
    state[15] = t;
}

fn mix_columns(state: &mut [u8; 16]) {
    for col in state.chunks_exact_mut(4) {
        let s0 = col[0];
        let s1 = col[1];
        let s2 = col[2];
        let s3 = col[3];
        let t = s0 ^ s1 ^ s2 ^ s3;
        col[0] ^= t ^ xtime(s0 ^ s1);
        col[1] ^= t ^ xtime(s1 ^ s2);
        col[2] ^= t ^ xtime(s2 ^ s3);
        col[3] ^= t ^ xtime(s3 ^ s0);
    }
}

fn inv_mix_columns(state: &mut [u8; 16]) {
    for col in state.chunks_exact_mut(4) {
        let u = xtime(xtime(col[0] ^ col[2]));
        let v = xtime(xtime(col[1] ^ col[3]));
        col[0] ^= u;
        col[1] ^= v;
        col[2] ^= u;
        col[3] ^= v;
    }
    mix_columns(state);
}

/// Encrypts a single 16-byte block with AES-256 (FIPS 197).
pub fn aes256_encrypt_block(key: &[u8; AES_256_KEY_LEN], input: &[u8; 16]) -> [u8; 16] {
    let round_keys = aes256_expand_key(key);
    let mut state = *input;
    add_round_key(&mut state, &round_keys[0]);
    for rk in &round_keys[1..14] {
        sub_bytes(&mut state);
        shift_rows(&mut state);
        mix_columns(&mut state);
        add_round_key(&mut state, rk);
    }
    sub_bytes(&mut state);
    shift_rows(&mut state);
    add_round_key(&mut state, &round_keys[14]);
    state
}

/// Decrypts a single 16-byte block with AES-256 (FIPS 197).
pub fn aes256_decrypt_block(key: &[u8; AES_256_KEY_LEN], input: &[u8; 16]) -> [u8; 16] {
    let round_keys = aes256_expand_key(key);
    let mut state = *input;
    add_round_key(&mut state, &round_keys[14]);
    for rk in round_keys[1..14].iter().rev() {
        inv_shift_rows(&mut state);
        inv_sub_bytes(&mut state);
        add_round_key(&mut state, rk);
        inv_mix_columns(&mut state);
    }
    inv_shift_rows(&mut state);
    inv_sub_bytes(&mut state);
    add_round_key(&mut state, &round_keys[0]);
    state
}

/// Applies PKCS#7 padding for `block_size` (1..=255).
pub fn pkcs7_pad(data: &[u8], block_size: usize) -> Vec<u8> {
    let pad_len = block_size - (data.len() % block_size);
    let mut out = Vec::with_capacity(data.len() + pad_len);
    out.extend_from_slice(data);
    out.resize(data.len() + pad_len, pad_len as u8);
    out
}

/// Validates and strips PKCS#7 padding.
pub fn pkcs7_unpad(data: &[u8], block_size: usize) -> VlcResult<Vec<u8>> {
    if data.is_empty() || data.len() % block_size != 0 {
        return Err(VlcError::InvalidArg(
            "padded data must be non-empty and a multiple of block size".into(),
        ));
    }
    let pad = *data.last().unwrap_or(&0) as usize;
    if pad == 0 || pad > block_size || pad > data.len() {
        return Err(VlcError::Generic("invalid PKCS#7 padding byte".into()));
    }
    let start = data.len() - pad;
    let mut diff = 0u8;
    for &b in &data[start..] {
        diff |= b ^ (pad as u8);
    }
    if diff != 0 {
        return Err(VlcError::Generic("PKCS#7 padding verification failed".into()));
    }
    Ok(data[..start].to_vec())
}

/// Encrypts `plaintext` with AES-256-CBC and PKCS#7 padding.
pub fn aes256_cbc_encrypt(
    key: &[u8; AES_256_KEY_LEN],
    iv: &[u8; AES_BLOCK_SIZE],
    plaintext: &[u8],
) -> Vec<u8> {
    let padded = pkcs7_pad(plaintext, AES_BLOCK_SIZE);
    let mut out = Vec::with_capacity(padded.len());
    let mut prev = *iv;
    for chunk in padded.chunks_exact(AES_BLOCK_SIZE) {
        let mut block = [0u8; AES_BLOCK_SIZE];
        for i in 0..AES_BLOCK_SIZE {
            block[i] = chunk[i] ^ prev[i];
        }
        let enc = aes256_encrypt_block(key, &block);
        out.extend_from_slice(&enc);
        prev = enc;
    }
    out
}

/// Decrypts `ciphertext` with AES-256-CBC and validates PKCS#7 padding.
pub fn aes256_cbc_decrypt(
    key: &[u8; AES_256_KEY_LEN],
    iv: &[u8; AES_BLOCK_SIZE],
    ciphertext: &[u8],
) -> VlcResult<Vec<u8>> {
    if ciphertext.is_empty() || ciphertext.len() % AES_BLOCK_SIZE != 0 {
        return Err(VlcError::InvalidArg(
            "AES-CBC ciphertext must be non-empty and a multiple of 16 bytes".into(),
        ));
    }
    let mut padded = Vec::with_capacity(ciphertext.len());
    let mut prev = *iv;
    for chunk in ciphertext.chunks_exact(AES_BLOCK_SIZE) {
        let mut block = [0u8; AES_BLOCK_SIZE];
        block.copy_from_slice(chunk);
        let dec = aes256_decrypt_block(key, &block);
        for i in 0..AES_BLOCK_SIZE {
            padded.push(dec[i] ^ prev[i]);
        }
        prev = block;
    }
    pkcs7_unpad(&padded, AES_BLOCK_SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fips_197_aes256_known_answer_vector() {
        // FIPS 197 Appendix C.3 (AES-256)
        let key: [u8; 32] = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b,
            0x1c, 0x1d, 0x1e, 0x1f,
        ];
        let pt: [u8; 16] = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ];
        let expected_ct: [u8; 16] = [
            0x8e, 0xa2, 0xb7, 0xca, 0x51, 0x67, 0x45, 0xbf, 0xea, 0xfc, 0x49, 0x90, 0x4b, 0x49,
            0x60, 0x89,
        ];
        let ct = aes256_encrypt_block(&key, &pt);
        assert_eq!(ct, expected_ct);
        assert_eq!(aes256_decrypt_block(&key, &ct), pt);
    }

    #[test]
    fn crypt_init_generates_key_and_roundtrips_framed_secrets() {
        let backend = Arc::new(InMemoryAndroidKeyStore::new(42));
        let keystore = VlcKeystore::new(backend.clone());
        let state = Arc::new(AndroidCryptState::new());

        let crypt = crypt_init(state.clone(), &keystore).expect("CryptInit should succeed");
        assert!(state.is_initialized());

        let key = state.cached_key().expect("key must be cached");
        assert_eq!(key.alias, ANDROID_KEYSTORE_ALIAS);
        assert_eq!(key.provider, ANDROID_KEYSTORE_PROVIDER);
        assert_eq!(key.spec.key_size, ANDROID_KEY_SIZE_BITS);

        let fields = state.fields().expect("fields must be populated");
        assert!(fields.core_initialized);
        assert!(fields.gen_key_initialized);
        assert_eq!(fields.vlc_cipher, VLC_CIPHER);

        let secret = b"rtsp://user:s3cr3t-password@media.example.org/live";
        let blob = crypt.encrypt(&keystore, secret).expect("encrypt succeeds");

        // Verify `[u32 iv_len][iv][ciphertext]` framing matches `Process()`.
        let iv_len = u32::from_ne_bytes([blob[0], blob[1], blob[2], blob[3]]) as usize;
        assert_eq!(iv_len, AES_BLOCK_SIZE);
        assert!(blob.len() > 4 + iv_len);

        let decrypted = crypt.decrypt(&keystore, &blob).expect("decrypt succeeds");
        assert_eq!(decrypted, secret);
    }

    #[test]
    fn android_decrypt_rejects_malformed_iv_headers() {
        let backend = Arc::new(InMemoryAndroidKeyStore::new(99));
        let keystore = VlcKeystore::new(backend);
        let state = Arc::new(AndroidCryptState::new());
        let crypt = crypt_init(state, &keystore).expect("CryptInit should succeed");

        assert!(crypt.decrypt(&keystore, &[1, 2, 3]).is_err());

        let zero_iv = 0u32.to_ne_bytes();
        assert!(crypt.decrypt(&keystore, &zero_iv).is_err());

        let mut truncated = 16u32.to_ne_bytes().to_vec();
        truncated.extend_from_slice(&[0xAA; 8]);
        assert!(crypt.decrypt(&keystore, &truncated).is_err());
    }

    #[test]
    fn crypt_init_handles_missing_jni_env_and_failed_key_generation() {
        let missing_env_ks =
            VlcKeystore::new(Arc::new(InMemoryAndroidKeyStore::new(1).with_missing_env()));
        let state1 = Arc::new(AndroidCryptState::new());
        assert!(crypt_init(state1.clone(), &missing_env_ks).is_err());
        assert!(state1.is_initialized());
        assert!(state1.cached_key().is_none());

        let gen_fail_ks = VlcKeystore::new(Arc::new(
            InMemoryAndroidKeyStore::new(2).with_generate_failure(),
        ));
        let state2 = Arc::new(AndroidCryptState::new());
        assert!(crypt_init(state2.clone(), &gen_fail_ks).is_err());
        assert!(!gen_fail_ks.logged_errors().is_empty());

        // `check_exception` mirrors `check_expection` logging semantics.
        assert!(!check_exception(&gen_fail_ks, None));
        assert!(check_exception(&gen_fail_ks, Some("")));
        assert_eq!(
            gen_fail_ks.logged_errors().last().map(String::as_str),
            Some("unknown exception")
        );
    }
}
