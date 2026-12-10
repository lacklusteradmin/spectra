//! Scratch files for tests.

use std::path::{Path, PathBuf};

/// A path in a scratch directory of its own, removed with everything in it
/// when this drops, a failing test's unwind included: a SQLite database's
/// `-wal` and `-shm` files go with it. The path itself is not created, so it
/// serves as a database file or as a directory the test makes.
///
/// Bind it for as long as the test uses the path. A temporary drops, and its
/// directory with it, at the end of its statement, so
/// `temp_path("a.sqlite").string()` names a file in a directory that is gone.
pub(crate) struct TempPath {
    path: PathBuf,
    _directory: tempfile::TempDir,
}

/// A fresh [`TempPath`] named `name`, such as `"wallet.sqlite"`, in a new
/// `spectra-test-*` directory under the system temp directory.
pub(crate) fn temp_path(name: &str) -> TempPath {
    let directory = tempfile::Builder::new()
        .prefix("spectra-test-")
        .tempdir()
        .expect("create a scratch directory");
    TempPath {
        path: directory.path().join(name),
        _directory: directory,
    }
}

impl TempPath {
    /// The path as the `String` the store and service APIs take.
    pub(crate) fn string(&self) -> String {
        self.path.to_str().expect("a UTF-8 temp path").to_owned()
    }
}

impl std::ops::Deref for TempPath {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for TempPath {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

#[test]
fn a_temp_path_takes_its_database_files_with_it() {
    let path = temp_path("wallet.sqlite");
    let directory = path.parent().unwrap().to_path_buf();
    for name in ["wallet.sqlite", "wallet.sqlite-wal", "wallet.sqlite-shm"] {
        std::fs::write(directory.join(name), b"x").unwrap();
    }
    drop(path);
    assert!(!directory.exists());
}
