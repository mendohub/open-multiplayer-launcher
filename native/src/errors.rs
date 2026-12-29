use std::fmt;

use crate::constants::{ERROR_ACCESS_DENIED, ERROR_ELEVATION_REQUIRED};

#[derive(Debug)]
pub enum LauncherError {
    Io(std::io::Error),
    Network(String),
    Process(String),
    Injection(String),
    InvalidInput(String),
    NotFound(String),
    AccessDenied(String),
    /// A file that another program, like the game, is using.
    InUse(String),
}

impl fmt::Display for LauncherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LauncherError::Io(err) => write!(f, "IO error: {err}"),
            LauncherError::Network(msg) => write!(f, "Network error: {msg}"),
            LauncherError::Process(msg) => write!(f, "Process error: {msg}"),
            LauncherError::Injection(msg) => write!(f, "Injection error: {msg}"),
            LauncherError::InvalidInput(msg) => write!(f, "Invalid input: {msg}"),
            LauncherError::NotFound(msg) => write!(f, "Not found: {msg}"),
            LauncherError::InUse(msg) => write!(f, "In use: {msg}"),
            LauncherError::AccessDenied(msg) => {
                write!(f, "Access denied - administrator privileges required: {msg}")
            }
        }
    }
}

impl std::error::Error for LauncherError {}

impl From<std::io::Error> for LauncherError {
    fn from(err: std::io::Error) -> Self {
        match err.raw_os_error() {
            Some(ERROR_ACCESS_DENIED | ERROR_ELEVATION_REQUIRED) => {
                LauncherError::AccessDenied(err.to_string())
            }
            _ => LauncherError::Io(err),
        }
    }
}

pub type Result<T> = std::result::Result<T, LauncherError>;
