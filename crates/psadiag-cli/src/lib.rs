pub mod cli;
pub mod commands;
pub mod output;
pub mod rpc;
pub mod repl;

use psadiag_i18n::{I18n, Locale};
use std::sync::OnceLock;

static I18N_INSTANCE: OnceLock<I18n> = OnceLock::new();

pub fn init_i18n(locale: Locale) -> &'static I18n {
    I18N_INSTANCE.get_or_init(|| I18n::new(locale))
}

pub fn i18n() -> &'static I18n {
    I18N_INSTANCE.get_or_init(|| I18n::default())
}