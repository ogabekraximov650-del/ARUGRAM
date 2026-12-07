//! UZ: UZCODERSDB — noldan Rust'da yozilgan kichik SQL bazasi (tashqi kutubxonasiz). EN: UZCODERSDB — a small SQL database from scratch in Rust (zero dependencies). RU: UZCODERSDB — небольшая SQL-база на Rust с нуля (без зависимостей).
pub mod crc;
pub mod db;
pub mod kv;
pub mod sql;
pub mod store;
pub mod value;

pub use db::{Database, DbError, QueryResult};
pub use kv::Sync;
pub use value::Value;
