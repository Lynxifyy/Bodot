//! The `Error` enum, mirroring `core/error/error_list.h` exactly (order and
//! numeric values included).

use std::fmt;

macro_rules! error_list {
    ($( $variant:ident => $name:literal ),* $(,)?) => {
        /// Godot's generic error language. Numeric values match upstream.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(i32)]
        pub enum Error {
            $( $variant ),*
        }

        /// Names in upstream order, as exposed by `error_names[]`.
        pub const ERROR_NAMES: &[&str] = &[ $( $name ),* ];

        impl Error {
            /// The upstream `error_names[]` entry for this error.
            pub fn name(self) -> &'static str {
                ERROR_NAMES[self as usize]
            }
        }
    };
}

error_list! {
    Ok => "OK",
    Failed => "FAILED",
    Unavailable => "ERR_UNAVAILABLE",
    Unconfigured => "ERR_UNCONFIGURED",
    Unauthorized => "ERR_UNAUTHORIZED",
    ParameterRangeError => "ERR_PARAMETER_RANGE_ERROR",
    OutOfMemory => "ERR_OUT_OF_MEMORY",
    FileNotFound => "ERR_FILE_NOT_FOUND",
    FileBadDrive => "ERR_FILE_BAD_DRIVE",
    FileBadPath => "ERR_FILE_BAD_PATH",
    FileNoPermission => "ERR_FILE_NO_PERMISSION",
    FileAlreadyInUse => "ERR_FILE_ALREADY_IN_USE",
    FileCantOpen => "ERR_FILE_CANT_OPEN",
    FileCantWrite => "ERR_FILE_CANT_WRITE",
    FileCantRead => "ERR_FILE_CANT_READ",
    FileUnrecognized => "ERR_FILE_UNRECOGNIZED",
    FileCorrupt => "ERR_FILE_CORRUPT",
    FileMissingDependencies => "ERR_FILE_MISSING_DEPENDENCIES",
    FileEof => "ERR_FILE_EOF",
    CantOpen => "ERR_CANT_OPEN",
    CantCreate => "ERR_CANT_CREATE",
    QueryFailed => "ERR_QUERY_FAILED",
    AlreadyInUse => "ERR_ALREADY_IN_USE",
    Locked => "ERR_LOCKED",
    Timeout => "ERR_TIMEOUT",
    CantConnect => "ERR_CANT_CONNECT",
    CantResolve => "ERR_CANT_RESOLVE",
    ConnectionError => "ERR_CONNECTION_ERROR",
    CantAcquireResource => "ERR_CANT_ACQUIRE_RESOURCE",
    CantFork => "ERR_CANT_FORK",
    InvalidData => "ERR_INVALID_DATA",
    InvalidParameter => "ERR_INVALID_PARAMETER",
    AlreadyExists => "ERR_ALREADY_EXISTS",
    DoesNotExist => "ERR_DOES_NOT_EXIST",
    DatabaseCantRead => "ERR_DATABASE_CANT_READ",
    DatabaseCantWrite => "ERR_DATABASE_CANT_WRITE",
    CompilationFailed => "ERR_COMPILATION_FAILED",
    MethodNotFound => "ERR_METHOD_NOT_FOUND",
    LinkFailed => "ERR_LINK_FAILED",
    ScriptFailed => "ERR_SCRIPT_FAILED",
    CyclicLink => "ERR_CYCLIC_LINK",
    InvalidDeclaration => "ERR_INVALID_DECLARATION",
    DuplicateSymbol => "ERR_DUPLICATE_SYMBOL",
    ParseError => "ERR_PARSE_ERROR",
    Busy => "ERR_BUSY",
    Skip => "ERR_SKIP",
    Help => "ERR_HELP",
    Bug => "ERR_BUG",
    PrinterOnFire => "ERR_PRINTER_ON_FIRE",
}

impl Error {
    /// `FAILED(result)` from upstream.
    pub fn is_failed(self) -> bool {
        self != Error::Ok
    }

    /// `SUCCESS(result)` from upstream.
    pub fn is_success(self) -> bool {
        self == Error::Ok
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl std::error::Error for Error {}

/// `Result` with Godot's `Error` as the error type.
pub type Result<T> = std::result::Result<T, Error>;

/// `ERR_FAIL_COND_V` equivalent: returns `default` when `err` is not `Ok`.
pub fn check<T>(err: Error, default: T) -> Result<T> {
    if err == Error::Ok {
        Ok(default)
    } else {
        Err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_values_match_upstream_order() {
        assert_eq!(Error::Ok as i32, 0);
        assert_eq!(Error::Failed as i32, 1);
        assert_eq!(Error::OutOfMemory as i32, 6);
        assert_eq!(Error::FileEof as i32, 18);
        assert_eq!(Error::InvalidData as i32, 30);
        assert_eq!(Error::CyclicLink as i32, 40);
        assert_eq!(Error::Skip as i32, 45);
        assert_eq!(Error::PrinterOnFire as i32, 48);
        assert_eq!(ERROR_NAMES.len(), 49);
    }

    #[test]
    fn error_names_and_display() {
        assert_eq!(Error::FileNotFound.name(), "ERR_FILE_NOT_FOUND");
        assert_eq!(Error::Ok.to_string(), "OK");
        assert!(Error::Busy.is_failed());
        assert!(Error::Ok.is_success());
    }
}
