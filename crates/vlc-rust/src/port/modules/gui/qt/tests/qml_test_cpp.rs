//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/qml_test.cpp`.
//!
//! Copyright (C) 2023-2024 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! matching the upstream VLC `modules/gui/qt/tests/qml_test.cpp` and `qml_test.hpp`
//! provenance.
//!
//! Ported to safe, self-contained pure Rust for MediaStrike (`vlc-rust`), modeling
//! the Qt Quick Test harness initialization: resource registration (`util_assets`
//! and optional `util_cachegen`), offscreen QPA platform configuration
//! (`QT_QPA_PLATFORM=offscreen`), `Setup::qmlEngineAvailable` lifecycle hook, and
//! `quick_test_main_with_setup` execution.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Default Quick Test suite name passed to `quick_test_main_with_setup`.
pub const QML_TEST_NAME: &str = "qml_test";

/// Environment variable name controlling the Qt Platform Abstraction backend.
pub const QT_QPA_PLATFORM_ENV: &str = "QT_QPA_PLATFORM";

/// Offscreen QPA platform value used so CI runs without a desktop environment.
pub const QT_QPA_PLATFORM_OFFSCREEN: &str = "offscreen";

/// Qt resource bundle name registered unconditionally by `Q_INIT_RESOURCE(util_assets)`.
pub const RESOURCE_UTIL_ASSETS: &str = "util_assets";

/// Qt resource bundle name registered when `QT_USE_QMLCACHEGEN` is enabled.
pub const RESOURCE_UTIL_CACHEGEN: &str = "util_cachegen";

/// Lightweight pure-Rust representation of a `QQmlEngine` instance passed to
/// `Setup::qmlEngineAvailable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QmlEngine {
    pub import_paths: Vec<String>,
    pub registered_resources: Vec<String>,
    pub available: bool,
}

impl Default for QmlEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl QmlEngine {
    /// Creates an initialized `QmlEngine` descriptor.
    pub fn new() -> Self {
        Self {
            import_paths: Vec::new(),
            registered_resources: Vec::new(),
            available: true,
        }
    }

    /// Adds a QML import path if not already present.
    pub fn add_import_path(&mut self, path: impl Into<String>) {
        let p = path.into();
        if !p.is_empty() && !self.import_paths.iter().any(|existing| existing == &p) {
            self.import_paths.push(p);
        }
    }
}

/// Trait corresponding to the `Setup` QML test lifecycle hook interface.
pub trait QmlTestSetup {
    /// Invoked by the Quick Test runner once the `QQmlEngine` is available.
    fn qml_engine_available(&mut self, engine: &mut QmlEngine);
}

/// Pure-Rust port of `Setup` from `modules/gui/qt/tests/qml_test.hpp` /
/// `modules/gui/qt/tests/qml_test.cpp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Setup {
    /// Number of times `qml_engine_available` has been invoked.
    pub engine_available_calls: usize,
}

impl Setup {
    /// Creates a new `Setup` instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Port of `void Setup::qmlEngineAvailable(QQmlEngine *engine)`.
    ///
    /// Upstream currently performs no type registration (`(void)engine;`),
    /// while recording hook invocation for deterministic verification.
    pub fn qml_engine_available(&mut self, engine: &mut QmlEngine) {
        let _ = engine;
        self.engine_available_calls += 1;
    }
}

impl QmlTestSetup for Setup {
    fn qml_engine_available(&mut self, engine: &mut QmlEngine) {
        Setup::qml_engine_available(self, engine);
    }
}

/// Execution context capturing Qt resource initialization, test source paths,
/// and environment overrides performed in `main()`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QmlTestContext {
    pub args: Vec<String>,
    pub test_name: String,
    pub source_dir: String,
    pub main_source_path: Option<String>,
    pub initialized_resources: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub use_qmlcachegen: bool,
    pub engine: QmlEngine,
}

impl QmlTestContext {
    /// Creates a new test execution context.
    pub fn new(use_qmlcachegen: bool) -> Self {
        Self {
            args: Vec::new(),
            test_name: String::new(),
            source_dir: String::new(),
            main_source_path: None,
            initialized_resources: Vec::new(),
            env: BTreeMap::new(),
            use_qmlcachegen,
            engine: QmlEngine::new(),
        }
    }

    /// Port of `QTEST_SET_MAIN_SOURCE_PATH`.
    pub fn set_main_source_path(&mut self, path: impl Into<String>) {
        let p = path.into();
        if !p.is_empty() {
            self.main_source_path = Some(p);
        }
    }

    /// Port of `Q_INIT_RESOURCE(name)` (idempotent registration).
    pub fn init_resource(&mut self, resource_name: &str) -> VlcResult<()> {
        if resource_name.is_empty() {
            return Err(VlcError::InvalidArg(
                "Qt resource name must not be empty".to_string(),
            ));
        }
        if !self
            .initialized_resources
            .iter()
            .any(|existing| existing == resource_name)
        {
            self.initialized_resources.push(resource_name.to_string());
        }
        Ok(())
    }

    /// Safe in-process equivalent of `qputenv(key, value)`.
    pub fn put_env(&mut self, key: &str, value: &str) -> VlcResult<()> {
        if key.is_empty() {
            return Err(VlcError::InvalidArg(
                "environment variable key must not be empty".to_string(),
            ));
        }
        self.env.insert(key.to_string(), value.to_string());
        Ok(())
    }

    /// Returns the configured value for an environment key, if any.
    pub fn get_env(&self, key: &str) -> Option<&str> {
        self.env.get(key).map(String::as_str)
    }
}

/// Port of `quick_test_main_with_setup(argc, argv, name, sourceDir, &setup)`.
///
/// Validates inputs, syncs registered resources and source path into the
/// `QmlEngine`, invokes `setup.qml_engine_available`, and returns the runner
/// exit code (`0` on success).
pub fn quick_test_main_with_setup<S: QmlTestSetup>(
    args: &[String],
    name: &str,
    source_dir: &str,
    setup: &mut S,
    ctx: &mut QmlTestContext,
) -> VlcResult<i32> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg(
            "quick_test_main_with_setup requires a non-empty test name".to_string(),
        ));
    }
    if source_dir.is_empty() {
        return Err(VlcError::InvalidArg(
            "quick_test_main_with_setup requires a non-empty source directory".to_string(),
        ));
    }

    ctx.args = args.to_vec();
    ctx.test_name = name.to_string();
    ctx.source_dir = source_dir.to_string();
    ctx.engine.registered_resources = ctx.initialized_resources.clone();
    ctx.engine.add_import_path(source_dir);
    ctx.engine.available = true;

    setup.qml_engine_available(&mut ctx.engine);

    Ok(0)
}

/// Outcome returned by `run_qml_test_main`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QmlTestRunOutcome {
    pub exit_code: i32,
    pub context: QmlTestContext,
    pub setup: Setup,
}

/// Full port of `int main(int argc, char **argv)` in
/// `modules/gui/qt/tests/qml_test.cpp`.
///
/// Performs:
/// 1. `QTEST_SET_MAIN_SOURCE_PATH` (using `source_dir`)
/// 2. `Q_INIT_RESOURCE(util_assets)`
/// 3. Optional `Q_INIT_RESOURCE(util_cachegen)` when `use_qmlcachegen` is true
/// 4. `qputenv("QT_QPA_PLATFORM", "offscreen")`
/// 5. `Setup setup;`
/// 6. `quick_test_main_with_setup(args, "qml_test", source_dir, &mut setup, &mut ctx)`
pub fn run_qml_test_main(
    args: &[String],
    source_dir: &str,
    use_qmlcachegen: bool,
) -> VlcResult<QmlTestRunOutcome> {
    let mut ctx = QmlTestContext::new(use_qmlcachegen);
    ctx.set_main_source_path(source_dir);

    ctx.init_resource(RESOURCE_UTIL_ASSETS)?;
    if use_qmlcachegen {
        ctx.init_resource(RESOURCE_UTIL_CACHEGEN)?;
    }

    ctx.put_env(QT_QPA_PLATFORM_ENV, QT_QPA_PLATFORM_OFFSCREEN)?;

    let mut setup = Setup::new();
    let exit_code =
        quick_test_main_with_setup(args, QML_TEST_NAME, source_dir, &mut setup, &mut ctx)?;

    Ok(QmlTestRunOutcome {
        exit_code,
        context: ctx,
        setup,
    })
}

/// Convenience entry point returning only the exit status code matching
/// `int main(int argc, char **argv)`.
pub fn qml_test_main(
    args: &[String],
    source_dir: &str,
    use_qmlcachegen: bool,
) -> VlcResult<i32> {
    run_qml_test_main(args, source_dir, use_qmlcachegen).map(|outcome| outcome.exit_code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_initializes_offscreen_and_assets_without_cachegen() {
        let args = vec!["qml_test".to_string(), "-v2".to_string()];
        let outcome = run_qml_test_main(&args, "modules/gui/qt/tests", false)
            .expect("qml_test main should succeed");

        assert_eq!(outcome.exit_code, 0);
        assert_eq!(outcome.context.test_name, QML_TEST_NAME);
        assert_eq!(outcome.context.source_dir, "modules/gui/qt/tests");
        assert_eq!(
            outcome.context.main_source_path.as_deref(),
            Some("modules/gui/qt/tests")
        );
        assert_eq!(
            outcome.context.get_env(QT_QPA_PLATFORM_ENV),
            Some(QT_QPA_PLATFORM_OFFSCREEN)
        );
        assert_eq!(
            outcome.context.initialized_resources,
            vec![RESOURCE_UTIL_ASSETS.to_string()]
        );
        assert_eq!(outcome.setup.engine_available_calls, 1);
        assert!(outcome.context.engine.available);
    }

    #[test]
    fn main_initializes_cachegen_resource_when_enabled() {
        let args = vec!["qml_test".to_string()];
        let outcome = run_qml_test_main(&args, "/src/vlc/modules/gui/qt/tests", true)
            .expect("qml_test main with cachegen should succeed");

        assert_eq!(outcome.exit_code, 0);
        assert_eq!(
            outcome.context.initialized_resources,
            vec![
                RESOURCE_UTIL_ASSETS.to_string(),
                RESOURCE_UTIL_CACHEGEN.to_string()
            ]
        );
        assert_eq!(
            outcome.context.engine.registered_resources,
            outcome.context.initialized_resources
        );
        assert_eq!(
            outcome.context.engine.import_paths,
            vec!["/src/vlc/modules/gui/qt/tests".to_string()]
        );
    }

    #[test]
    fn setup_hook_and_validation_errors() {
        struct CustomSetup(Vec<String>);
        impl QmlTestSetup for CustomSetup {
            fn qml_engine_available(&mut self, engine: &mut QmlEngine) {
                engine.add_import_path("qrc:/qt/qml");
                self.0.extend(engine.import_paths.clone());
            }
        }

        let mut ctx = QmlTestContext::new(false);
        let mut custom = CustomSetup(Vec::new());
        let code = quick_test_main_with_setup(
            &[],
            QML_TEST_NAME,
            "tests/qml",
            &mut custom,
            &mut ctx,
        )
        .expect("custom setup should succeed");
        assert_eq!(code, 0);
        assert_eq!(
            custom.0,
            vec!["tests/qml".to_string(), "qrc:/qt/qml".to_string()]
        );

        let empty_name_err = quick_test_main_with_setup(
            &[],
            "",
            "tests/qml",
            &mut custom,
            &mut ctx,
        )
        .unwrap_err();
        assert!(matches!(empty_name_err, VlcError::InvalidArg(_)));

        let empty_dir_err = qml_test_main(&[], "", false).unwrap_err();
        assert!(matches!(empty_dir_err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn resource_registration_is_idempotent_and_rejects_empty() {
        let mut ctx = QmlTestContext::new(false);
        ctx.init_resource(RESOURCE_UTIL_ASSETS).unwrap();
        ctx.init_resource(RESOURCE_UTIL_ASSETS).unwrap();
        assert_eq!(ctx.initialized_resources.len(), 1);

        assert!(matches!(
            ctx.init_resource("").unwrap_err(),
            VlcError::InvalidArg(_)
        ));
        assert!(matches!(
            ctx.put_env("", "offscreen").unwrap_err(),
            VlcError::InvalidArg(_)
        ));
    }
}
