pub(crate) use self::migration::*;
pub(crate) mod migration_archive;
pub(crate) use self::migration_archive::*;
pub(crate) mod ai_optimizer;
pub(crate) mod ai_runtime;
pub(crate) mod app_update;
pub(crate) mod appearance;
pub(crate) mod backup;
pub(crate) mod candidate_colors;
pub(crate) mod candidate_layout;
pub(crate) mod config_editor;
pub(crate) mod core;
pub(crate) mod diagnostics;
pub(crate) mod dictionaries;
pub(crate) mod dictionary_online;
pub(crate) mod dictionary_parse;
pub(crate) mod downloads;
pub(crate) mod file_revision;
pub(crate) mod fonts;
pub(crate) mod fuzzy;
pub(crate) mod http;
pub(crate) mod installers;
pub(crate) mod lua_plugins;
pub(crate) mod migration;
pub(crate) mod phrases;
pub(crate) mod proxy;
pub(crate) mod schemas;
pub(crate) mod settings;
pub(crate) mod system;
pub(crate) mod yaml_patch;

#[cfg(test)]
#[path = "tests.rs"]
mod integration_tests;

// Re-export for convenience across sibling modules
pub(crate) use self::ai_optimizer::*;
pub(crate) use self::ai_runtime::*;
pub(crate) use self::app_update::*;
pub(crate) use self::appearance::*;
pub(crate) use self::backup::*;
pub(crate) use self::config_editor::*;
pub(crate) use self::core::*;
pub(crate) use self::diagnostics::*;
pub(crate) use self::dictionaries::*;
pub(crate) use self::dictionary_online::*;
pub(crate) use self::dictionary_parse::*;
pub(crate) use self::downloads::*;
pub(crate) use self::file_revision::*;
pub(crate) use self::fonts::*;
pub(crate) use self::fuzzy::*;
pub(crate) use self::http::*;
pub(crate) use self::installers::*;
pub(crate) use self::lua_plugins::*;
pub(crate) use self::phrases::*;
pub(crate) use self::proxy::*;
pub(crate) use self::schemas::*;
pub(crate) use self::settings::*;
pub(crate) use self::system::*;
pub(crate) use self::yaml_patch::*;

#[cfg(test)]
mod deep_logic_tests;

#[cfg(test)]
mod key_bindings_tests;

#[cfg(test)]
mod fuzzy_tests;
