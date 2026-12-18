use std::{
    fs, io,
    path::{Path, PathBuf},
};

use chrono::{DateTime, Utc};
use directories::ProjectDirs;
use thiserror::Error;

use crate::model::TrackerData;

const DATA_FILE_NAME: &str = "timey.json";

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Could not find a data folder for the current user")]
    NoDataDirectory,
    #[error("Could not read {}: {source}", .path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("Could not write {}: {source}", .path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("Could not encode tracker data: {0}")]
    Encode(#[from] serde_json::Error),
}

#[derive(Debug)]
pub struct LoadedData {
    pub data: TrackerData,
    /// Set when the data file could not be parsed and was moved here so nothing is lost.
    pub corrupt_backup: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Storage {
    path: PathBuf,
}

impl Storage {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn in_user_data_dir() -> Result<Self, StorageError> {
        let project_dirs =
            ProjectDirs::from("", "", "Timey").ok_or(StorageError::NoDataDirectory)?;

        Ok(Self::new(project_dirs.data_dir().join(DATA_FILE_NAME)))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self, now: DateTime<Utc>) -> Result<LoadedData, StorageError> {
        let contents = match fs::read_to_string(&self.path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(LoadedData {
                    data: TrackerData::default(),
                    corrupt_backup: None,
                });
            }
            Err(source) => {
                return Err(StorageError::Read {
                    path: self.path.clone(),
                    source,
                });
            }
        };

        if let Ok(data) = serde_json::from_str(&contents) {
            return Ok(LoadedData {
                data,
                corrupt_backup: None,
            });
        }

        let backup_path = self.move_corrupt_file_aside(now)?;

        Ok(LoadedData {
            data: TrackerData::default(),
            corrupt_backup: Some(backup_path),
        })
    }

    /// Writes to a temporary file first so a crash mid-write cannot leave a half-written file.
    pub fn save(&self, data: &TrackerData) -> Result<(), StorageError> {
        let contents = serde_json::to_string_pretty(data)?;
        let temporary_path = self.path.with_extension("json.tmp");

        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|source| self.write_error(source))?;
        }

        fs::write(&temporary_path, contents).map_err(|source| self.write_error(source))?;
        fs::rename(&temporary_path, &self.path).map_err(|source| self.write_error(source))?;

        Ok(())
    }

    fn move_corrupt_file_aside(&self, now: DateTime<Utc>) -> Result<PathBuf, StorageError> {
        let backup_extension = format!("corrupt-{}.json", now.format("%Y%m%d-%H%M%S"));
        let backup_path = self.path.with_extension(backup_extension);

        fs::rename(&self.path, &backup_path).map_err(|source| StorageError::Write {
            path: backup_path.clone(),
            source,
        })?;

        Ok(backup_path)
    }

    fn write_error(&self, source: io::Error) -> StorageError {
        StorageError::Write {
            path: self.path.clone(),
            source,
        }
    }
}
