//! Failures that end the start of the app (F-O5) and their messages.
//!
//! The app shows the message in a native dialog (texts in `i18n.json`) and ends with
//! [`StartError::exit_code`], without changing a file. Missing models, a missing
//! `llama-server` or parse worker are not start failures: the question or the file fails
//! later with `generator` or `parse`.

use kb_core::{Error, UiLanguage};

/// Why the start failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartFailure {
    /// The data folder cannot be created or written.
    DataFolder,
    /// The path of the data folder is too long for the model files below it (O40).
    DataFolderTooLong {
        /// Length of the data folder in characters.
        length: usize,
        /// Largest length that fits.
        max: usize,
    },
    /// The drive of the data folder is full.
    DiskFull,
    /// Another process holds the database (ADR 0122, ADR 0280).
    DatabaseInUse,
    /// The database was written by a newer version (ADR 0119).
    DatabaseNewer,
    /// The database file is read-only (ADR 0144).
    DatabaseReadOnly,
    /// The database cannot be read for another reason.
    DatabaseUnreadable,
    /// The index cannot be read (not a format or embedding mismatch, which is rebuilt).
    IndexUnreadable,
    /// `models.toml` in the program or another part of the configuration is broken.
    Configuration,
}

impl StartFailure {
    /// Key of the message in `i18n.json`.
    pub fn message_key(self) -> &'static str {
        match self {
            Self::DataFolder => "start_data_folder",
            Self::DataFolderTooLong { .. } => "start_data_folder_too_long",
            Self::DiskFull => "start_disk_full",
            Self::DatabaseInUse => "start_database_in_use",
            Self::DatabaseNewer => "start_database_newer",
            Self::DatabaseReadOnly => "start_database_read_only",
            Self::DatabaseUnreadable => "start_database_unreadable",
            Self::IndexUnreadable => "start_index_unreadable",
            Self::Configuration => "start_configuration",
        }
    }

    /// Exit code of the process, one per failure, never 0.
    pub fn exit_code(self) -> i32 {
        match self {
            Self::DataFolder => 10,
            Self::DiskFull => 11,
            Self::DatabaseInUse => 12,
            Self::DatabaseNewer => 13,
            Self::DatabaseReadOnly => 14,
            Self::DatabaseUnreadable => 15,
            Self::IndexUnreadable => 16,
            Self::Configuration => 17,
            Self::DataFolderTooLong { .. } => 18,
        }
    }
}

/// A failed start: the failure and the technical detail for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartError {
    /// What failed.
    pub failure: StartFailure,
    /// Technical detail (may contain paths; never written to the log, ADR 0247).
    pub detail: String,
    /// Language of the settings, if the store was open and its settings readable when the
    /// start failed; the dialog uses it before the language of the system (F-O5).
    pub language: Option<UiLanguage>,
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.failure, self.detail)
    }
}

impl std::error::Error for StartError {}

impl StartError {
    /// A failure with its detail.
    pub fn new(failure: StartFailure, detail: impl Into<String>) -> Self {
        Self {
            failure,
            detail: detail.into(),
            language: None,
        }
    }

    /// Classifies an error of opening the store (`kb-store`). The store has no kind of
    /// its own for a newer, read-only or foreign database; these are told apart by the
    /// texts `SqliteStore::open` documents (candidate for a change request, see report).
    pub fn from_store(error: Error) -> Self {
        let failure = match &error {
            Error::ResourceBusy(_) => StartFailure::DatabaseInUse,
            Error::StorageFull(_) => StartFailure::DiskFull,
            Error::Store(text) if text.contains("newer than the supported schema") => {
                StartFailure::DatabaseNewer
            }
            Error::Store(text) if text.contains("is read-only") => StartFailure::DatabaseReadOnly,
            Error::Store(text) if text.contains("cannot create the folder") => {
                StartFailure::DataFolder
            }
            Error::InvalidInput(_) | Error::Config(_) => StartFailure::Configuration,
            _ => StartFailure::DatabaseUnreadable,
        };
        Self::new(failure, error.to_string())
    }

    /// Classifies an error of opening the index other than `EmbeddingMismatch`.
    pub fn from_index(error: Error) -> Self {
        let failure = match &error {
            Error::StorageFull(_) => StartFailure::DiskFull,
            Error::InvalidInput(_) | Error::Config(_) => StartFailure::Configuration,
            _ => StartFailure::IndexUnreadable,
        };
        Self::new(failure, error.to_string())
    }

    /// Classifies an I/O error on the data folder.
    pub fn from_data_folder(error: &std::io::Error) -> Self {
        let failure = if error.kind() == std::io::ErrorKind::StorageFull {
            StartFailure::DiskFull
        } else {
            StartFailure::DataFolder
        };
        Self::new(failure, error.to_string())
    }

    /// Exit code of the process.
    pub fn exit_code(&self) -> i32 {
        self.failure.exit_code()
    }

    /// The language of the dialog: that of the settings if they were readable, otherwise
    /// that of the system (F-O5, F-O5-mac).
    pub fn dialog_language(&self) -> UiLanguage {
        self.language.unwrap_or_else(system_language)
    }

    /// Title and text of the dialog in `language`.
    pub fn dialog(&self, language: UiLanguage) -> (String, String) {
        let mut message = text(language, self.failure.message_key());
        if let StartFailure::DataFolderTooLong { length, max } = self.failure {
            message = message
                .replace("{length}", &length.to_string())
                .replace("{max}", &max.to_string());
        }
        (text(language, "start_title"), message)
    }
}

/// A text of `i18n.json`; German if the key is missing in `language`.
pub fn text(language: UiLanguage, key: &str) -> String {
    let texts: serde_json::Value =
        serde_json::from_str(include_str!("i18n.json")).unwrap_or_default();
    let language = serde_json::to_value(language).unwrap_or_default();
    texts[language.as_str().unwrap_or("de")][key]
        .as_str()
        .or_else(|| texts["de"][key].as_str())
        .unwrap_or(key)
        .to_owned()
}

/// Language of the system for messages before the settings can be read: on macOS the
/// first preferred language (CFLocale, also when the app starts from Finder or the Dock
/// without locale variables), on Windows the user locale.
pub fn system_language() -> UiLanguage {
    language_of(sys_locale::get_locale().as_deref())
}

/// The app's language for a locale name such as `en-US` or `de_DE`: English for English,
/// German for everything else (the app's default language).
pub fn language_of(locale: Option<&str>) -> UiLanguage {
    match locale {
        Some(locale) if locale.to_ascii_lowercase().starts_with("en") => UiLanguage::English,
        _ => UiLanguage::German,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_failure_has_texts_and_its_own_exit_code() {
        let all = [
            StartFailure::DataFolder,
            StartFailure::DiskFull,
            StartFailure::DatabaseInUse,
            StartFailure::DatabaseNewer,
            StartFailure::DatabaseReadOnly,
            StartFailure::DatabaseUnreadable,
            StartFailure::IndexUnreadable,
            StartFailure::Configuration,
            StartFailure::DataFolderTooLong {
                length: 300,
                max: 170,
            },
        ];
        let mut codes: Vec<i32> = all.iter().map(|f| f.exit_code()).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), all.len());
        assert!(!codes.contains(&0));
        for failure in all {
            for language in [UiLanguage::German, UiLanguage::English] {
                let (title, message) = StartError::new(failure, "").dialog(language);
                assert_ne!(title, "start_title");
                assert_ne!(message, failure.message_key(), "{failure:?} {language:?}");
            }
        }
    }

    #[test]
    fn locales_map_to_the_languages_of_the_app() {
        assert_eq!(language_of(Some("en-US")), UiLanguage::English);
        assert_eq!(language_of(Some("EN_gb")), UiLanguage::English);
        assert_eq!(language_of(Some("de-DE")), UiLanguage::German);
        assert_eq!(language_of(Some("fr-FR")), UiLanguage::German);
        assert_eq!(language_of(None), UiLanguage::German);
        assert_eq!(
            system_language(),
            language_of(sys_locale::get_locale().as_deref())
        );
    }

    #[test]
    fn the_settings_go_before_the_system() {
        let mut error = StartError::new(StartFailure::IndexUnreadable, "");
        assert_eq!(error.dialog_language(), system_language());
        error.language = Some(UiLanguage::English);
        assert_eq!(error.dialog_language(), UiLanguage::English);
        let other = match system_language() {
            UiLanguage::English => UiLanguage::German,
            UiLanguage::German => UiLanguage::English,
        };
        error.language = Some(other);
        assert_eq!(error.dialog_language(), other);
    }

    #[test]
    fn store_errors_are_classified() {
        let cases = [
            (Error::ResourceBusy("x".into()), StartFailure::DatabaseInUse),
            (Error::StorageFull("x".into()), StartFailure::DiskFull),
            (
                Error::Store(
                    "has schema version 9, newer than the supported schema version 1".into(),
                ),
                StartFailure::DatabaseNewer,
            ),
            (
                Error::Store("the database x is read-only (read-only attribute)".into()),
                StartFailure::DatabaseReadOnly,
            ),
            (
                Error::Store("cannot create the folder x: denied".into()),
                StartFailure::DataFolder,
            ),
            (
                Error::Store("x is not an SQLite database".into()),
                StartFailure::DatabaseUnreadable,
            ),
        ];
        for (error, failure) in cases {
            assert_eq!(StartError::from_store(error).failure, failure);
        }
    }
}
