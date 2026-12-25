//! The app's local SQLite database, in the app's data folder (never in the
//! Proof Folder), and its schema migrations.
//!
//! Migrations are the numbered files in `migrations/`, listed in
//! [`MIGRATIONS`]. Opening the database applies the ones it hasn't applied
//! yet, in one transaction, and records each with its checksum in
//! `schema_migrations`.
//!
//! The app never deletes or recreates the database. It refuses to open it,
//! with an error naming the migration, when:
//! - a migration it already applied has changed since. This happens only
//!   with a development database after an unreleased migration was edited;
//!   delete it by hand (`scripts/reset-dev-database.sh`).
//! - it holds a migration this build doesn't know: it was made by a newer
//!   version of the app.
//!
//! Once a migration ships in a release from `main` it is frozen: it is listed
//! with its checksum in `migrations/released.txt`, a test fails if it changes,
//! and later schema changes need a new migration.

use std::fmt;
use std::io;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, TransactionBehavior};
use sha2::{Digest, Sha256};

pub struct Migration {
    pub version: u32,
    /// The file name in `migrations/`, `NNNN_<slug>.sql`.
    pub name: &'static str,
    pub sql: &'static str,
}

/// Every migration, in order. Versions start at 1 and have no gaps.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "0001_upload_ledger.sql",
        sql: include_str!("../migrations/0001_upload_ledger.sql"),
    },
    Migration {
        version: 2,
        name: "0002_customer_identity.sql",
        sql: include_str!("../migrations/0002_customer_identity.sql"),
    },
    Migration {
        version: 3,
        name: "0003_delivery_staff.sql",
        sql: include_str!("../migrations/0003_delivery_staff.sql"),
    },
    Migration {
        version: 4,
        name: "0004_held_photos.sql",
        sql: include_str!("../migrations/0004_held_photos.sql"),
    },
    Migration {
        version: 5,
        name: "0005_customer_rename.sql",
        sql: include_str!("../migrations/0005_customer_rename.sql"),
    },
    Migration {
        version: 6,
        name: "0006_supplier_receipts.sql",
        sql: include_str!("../migrations/0006_supplier_receipts.sql"),
    },
    Migration {
        version: 7,
        name: "0007_delivery_courier.sql",
        sql: include_str!("../migrations/0007_delivery_courier.sql"),
    },
    Migration {
        version: 8,
        name: "0008_supplier_identity.sql",
        sql: include_str!("../migrations/0008_supplier_identity.sql"),
    },
    Migration {
        version: 9,
        name: "0009_renamed_delivery_details.sql",
        sql: include_str!("../migrations/0009_renamed_delivery_details.sql"),
    },
];

/// `migrations/released.txt`: `<file name> <checksum>` per released migration.
pub const RELEASED: &str = include_str!("../migrations/released.txt");

/// The database file name inside the app's data folder.
pub const FILE_NAME: &str = "warehouse-delivery-proof.sqlite3";

#[derive(Debug)]
pub enum OpenError {
    Io(io::Error),
    Sqlite(rusqlite::Error),
    /// A migration the database already applied differs from this build's.
    ChangedMigration {
        name: &'static str,
    },
    /// The database has applied a migration this build doesn't have.
    NewerThanApp {
        version: u32,
    },
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::Io(e) => write!(f, "{e}"),
            OpenError::Sqlite(e) => write!(f, "{e}"),
            OpenError::ChangedMigration { name } => write!(
                f,
                "migration {name} changed after this database applied it \
                 (a development database: delete it and start again)"
            ),
            OpenError::NewerThanApp { version } => write!(
                f,
                "the database is from a newer version of the app \
                 (schema version {version}); install that version or newer"
            ),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<rusqlite::Error> for OpenError {
    fn from(e: rusqlite::Error) -> Self {
        OpenError::Sqlite(e)
    }
}

/// SHA-256 of a migration's text, lowercase hex. Carriage returns are removed
/// first, so a Windows checkout with CRLF line endings gives the same value.
pub fn checksum(sql: &str) -> String {
    let text: String = sql.chars().filter(|&c| c != '\r').collect();
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Opens the database at `path`, creating it and its folder if missing, and
/// applies the migrations it hasn't applied yet.
pub fn open(path: &Path) -> Result<Connection, OpenError> {
    open_with(path, MIGRATIONS)
}

fn open_with(path: &Path, migrations: &[Migration]) -> Result<Connection, OpenError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(OpenError::Io)?;
    }
    let mut connection = Connection::open(path)?;
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    migrate(&mut connection, migrations)?;
    Ok(connection)
}

fn migrate(connection: &mut Connection, migrations: &[Migration]) -> Result<(), OpenError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            checksum TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
        ) STRICT",
    )?;
    let applied: Vec<(u32, String)> = transaction
        .prepare("SELECT version, checksum FROM schema_migrations ORDER BY version")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (version, applied_checksum) in &applied {
        let Some(migration) = migrations.iter().find(|m| m.version == *version) else {
            return Err(OpenError::NewerThanApp { version: *version });
        };
        if checksum(migration.sql) != *applied_checksum {
            return Err(OpenError::ChangedMigration {
                name: migration.name,
            });
        }
    }
    let latest = applied.last().map_or(0, |(version, _)| *version);
    for migration in migrations.iter().filter(|m| m.version > latest) {
        transaction.execute_batch(migration.sql)?;
        transaction.execute(
            "INSERT INTO schema_migrations (version, name, checksum) VALUES (?1, ?2, ?3)",
            (migration.version, migration.name, checksum(migration.sql)),
        )?;
        log::info!("database migration {} applied", migration.name);
    }
    transaction.commit()?;
    Ok(())
}

/// `migrations/released.txt` as `(file name, checksum)`, comments skipped.
pub fn released() -> Vec<(&'static str, &'static str)> {
    RELEASED
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (name, sum) = line
                .split_once(char::is_whitespace)
                .unwrap_or_else(|| panic!("released.txt: bad line {line:?}"));
            (name, sum.trim())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Migration = Migration {
        version: 1,
        name: "0001_first.sql",
        sql: "CREATE TABLE notes (text TEXT NOT NULL) STRICT;",
    };
    const SECOND: Migration = Migration {
        version: 2,
        name: "0002_second.sql",
        sql: "ALTER TABLE notes ADD COLUMN author TEXT;",
    };

    fn notes(connection: &Connection) -> Vec<String> {
        connection
            .prepare("SELECT text FROM notes ORDER BY rowid")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn applied(connection: &Connection) -> Vec<u32> {
        connection
            .prepare("SELECT version FROM schema_migrations ORDER BY version")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    #[test]
    fn a_new_database_gets_every_migration_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/app.sqlite3");

        let connection = open_with(&path, &[FIRST, SECOND]).unwrap();
        assert_eq!(applied(&connection), vec![1, 2]);
        drop(connection);
        let reopened = open_with(&path, &[FIRST, SECOND]).unwrap();
        assert_eq!(applied(&reopened), vec![1, 2]);
    }

    #[test]
    fn a_later_migration_is_applied_and_keeps_the_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.sqlite3");
        let connection = open_with(&path, &[FIRST]).unwrap();
        connection
            .execute("INSERT INTO notes (text) VALUES ('kept')", [])
            .unwrap();
        drop(connection);

        let upgraded = open_with(&path, &[FIRST, SECOND]).unwrap();

        assert_eq!(applied(&upgraded), vec![1, 2]);
        assert_eq!(notes(&upgraded), vec!["kept".to_owned()]);
        upgraded
            .execute("UPDATE notes SET author = 'Wayan'", [])
            .unwrap();
    }

    #[test]
    fn a_changed_applied_migration_is_refused_and_the_database_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.sqlite3");
        let connection = open_with(&path, &[FIRST]).unwrap();
        connection
            .execute("INSERT INTO notes (text) VALUES ('kept')", [])
            .unwrap();
        drop(connection);
        let edited = Migration {
            sql: "CREATE TABLE notes (text TEXT NOT NULL, extra TEXT) STRICT;",
            ..FIRST
        };

        let error = open_with(&path, &[edited]).unwrap_err();

        assert!(
            matches!(
                error,
                OpenError::ChangedMigration {
                    name: "0001_first.sql"
                }
            ),
            "{error:?}"
        );
        assert_eq!(notes(&open_with(&path, &[FIRST]).unwrap()), vec!["kept"]);
    }

    #[test]
    fn a_database_from_a_newer_app_is_refused_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.sqlite3");
        drop(open_with(&path, &[FIRST, SECOND]).unwrap());

        let error = open_with(&path, &[FIRST]).unwrap_err();

        assert!(
            matches!(error, OpenError::NewerThanApp { version: 2 }),
            "{error:?}"
        );
        assert_eq!(
            applied(&open_with(&path, &[FIRST, SECOND]).unwrap()),
            vec![1, 2]
        );
    }

    #[test]
    fn a_failing_migration_applies_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.sqlite3");
        drop(open_with(&path, &[FIRST]).unwrap());
        let broken = Migration {
            sql: "ALTER TABLE notes ADD COLUMN author TEXT; THIS IS NOT SQL;",
            ..SECOND
        };

        assert!(open_with(&path, &[FIRST, broken]).is_err());

        let connection = open_with(&path, &[FIRST]).unwrap();
        assert_eq!(applied(&connection), vec![1]);
        let columns: Vec<String> = connection
            .prepare("SELECT name FROM pragma_table_info('notes')")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(columns, vec!["text".to_owned()]);
    }

    #[test]
    fn a_file_that_is_not_a_database_is_an_error_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.sqlite3");
        std::fs::write(&path, b"not a database, but somebody's data").unwrap();

        assert!(open_with(&path, &[FIRST]).is_err());

        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"not a database, but somebody's data"
        );
    }

    #[test]
    fn checksums_ignore_carriage_returns() {
        assert_eq!(checksum("a;\r\nb;\r\n"), checksum("a;\nb;\n"));
        assert_ne!(checksum("a;"), checksum("b;"));
    }

    // ------------------------------------------- the app's own migrations

    #[test]
    fn the_app_migrations_apply_to_a_new_database() {
        let dir = tempfile::tempdir().unwrap();
        let connection = open(&dir.path().join(FILE_NAME)).unwrap();
        assert_eq!(
            applied(&connection),
            MIGRATIONS.iter().map(|m| m.version).collect::<Vec<_>>()
        );
    }

    #[test]
    fn every_migration_file_is_listed_in_order() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
        let mut files: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(".sql"))
            .collect();
        files.sort();
        let listed: Vec<&str> = MIGRATIONS.iter().map(|m| m.name).collect();
        assert_eq!(files, listed, "migrations/*.sql and MIGRATIONS differ");
        for (index, migration) in MIGRATIONS.iter().enumerate() {
            let version = u32::try_from(index + 1).unwrap();
            assert_eq!(migration.version, version, "{}", migration.name);
            assert!(
                migration.name.starts_with(&format!("{version:04}_")),
                "{} should start with {version:04}_",
                migration.name
            );
            let file = std::fs::read_to_string(folder.join(migration.name)).unwrap();
            assert_eq!(checksum(&file), checksum(migration.sql));
        }
    }

    /// Released migrations are frozen: editing one breaks every database that
    /// already applied it.
    #[test]
    fn released_migrations_are_unchanged() {
        let released = released();
        assert!(
            released.len() <= MIGRATIONS.len(),
            "released.txt lists migrations that don't exist"
        );
        for ((name, sum), migration) in released.iter().zip(MIGRATIONS) {
            assert_eq!(
                *name, migration.name,
                "released.txt must list migrations in order"
            );
            assert_eq!(
                *sum,
                checksum(migration.sql),
                "{name} was released and must not change: add a new migration instead"
            );
        }
    }

    /// CI sets `BUKTI_KIRIM_REQUIRE_RELEASED_MIGRATIONS` for `main`: a stable
    /// release may only ship migrations that are frozen from then on.
    #[test]
    fn every_migration_is_released_before_main() {
        if std::env::var_os("BUKTI_KIRIM_REQUIRE_RELEASED_MIGRATIONS").is_none() {
            return;
        }
        let unreleased: Vec<&str> = MIGRATIONS
            .iter()
            .skip(released().len())
            .map(|m| m.name)
            .collect();
        assert!(
            unreleased.is_empty(),
            "not in migrations/released.txt: {unreleased:?}; run scripts/release-migrations.sh on dev"
        );
    }
}
