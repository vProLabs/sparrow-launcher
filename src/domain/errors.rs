use std::fmt;

#[derive(Debug)]
pub enum AppError {
    NotImplemented(&'static str),
    InvalidInput(String),
    Io(std::io::Error),
    Config(String),
    Auth(String),
    Network(String),
    Integrity(String),
    Launch(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotImplemented(s) => write!(f, "not implemented: {s}"),
            Self::InvalidInput(s) => write!(f, "invalid input: {s}"),
            Self::Io(e) => write!(f, "io error: {e}"),
            Self::Config(s) => write!(f, "config error: {s}"),
            Self::Auth(s) => write!(f, "auth error: {s}"),
            Self::Network(s) => write!(f, "network error: {s}"),
            Self::Integrity(s) => write!(f, "integrity error: {s}"),
            Self::Launch(s) => write!(f, "launch error: {s}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

pub type AppResult<T> = Result<T, AppError>;
