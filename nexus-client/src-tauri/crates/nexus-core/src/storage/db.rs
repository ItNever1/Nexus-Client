//! SQLite-хранилище лаунчера: настройки, аккаунты, профили, история, серверы.
//!
//! Токены здесь не хранятся — только публичные данные профиля. Всё, что является
//! секретом, живёт в macOS Keychain (см. [`crate::auth::keychain`]).

use crate::error::{NexusError, Result};
use crate::storage::models::{Account, Instance, LaunchRecord, ServerEntry};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

const SCHEMA_VERSION: i64 = 1;

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::prepare(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| NexusError::msg("база данных заблокирована"))?;
        f(&guard)
    }

    // ---------------- settings ----------------

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        if key.trim().is_empty() {
            return Err(NexusError::msg("пустой ключ настройки"));
        }
        self.with(|c| {
            c.execute(
                "INSERT INTO settings(key, value, updated_at) VALUES(?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
                params![key, value, crate::util::now_ms()],
            )?;
            Ok(())
        })
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT value FROM settings WHERE key=?1",
                params![key],
                |row| row.get::<_, String>(0),
            )
            .optional()?)
        })
    }

    pub fn all_settings(&self) -> Result<HashMap<String, String>> {
        self.with(|c| {
            let mut stmt = c.prepare("SELECT key, value FROM settings")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            let mut map = HashMap::new();
            for r in rows {
                let (k, v) = r?;
                map.insert(k, v);
            }
            Ok(map)
        })
    }

    // ---------------- accounts ----------------

    pub fn upsert_account(&self, a: &Account) -> Result<()> {
        if a.id.trim().is_empty() || a.username.trim().is_empty() {
            return Err(NexusError::msg("аккаунт без id или имени"));
        }
        self.with(|c| {
            c.execute(
                "INSERT INTO accounts(id, username, uuid, skin_url, added_at, last_used_at, active)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET username=excluded.username, uuid=excluded.uuid,
                   skin_url=excluded.skin_url, last_used_at=excluded.last_used_at, active=excluded.active",
                params![a.id, a.username, a.uuid, a.skin_url, a.added_at, a.last_used_at, a.active as i32],
            )?;
            Ok(())
        })
    }

    pub fn set_active_account(&self, account_id: &str) -> Result<()> {
        self.with(|c| {
            c.execute("UPDATE accounts SET active=0", [])?;
            let n = c.execute(
                "UPDATE accounts SET active=1, last_used_at=?2 WHERE id=?1",
                params![account_id, crate::util::now_ms()],
            )?;
            if n == 0 {
                return Err(NexusError::NotFound(format!("аккаунт {account_id}")));
            }
            Ok(())
        })
    }

    pub fn active_account(&self) -> Result<Option<Account>> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT id, username, uuid, skin_url, added_at, last_used_at FROM accounts WHERE active=1 LIMIT 1",
                [],
                |row| {
                    Ok(Account {
                        id: row.get(0)?,
                        username: row.get(1)?,
                        uuid: row.get(2)?,
                        skin_url: row.get(3)?,
                        added_at: row.get(4)?,
                        last_used_at: row.get(5)?,
                        active: true,
                    })
                },
            )
            .optional()?)
        })
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        self.with(|c| {
            let mut stmt = c.prepare(
                "SELECT id, username, uuid, skin_url, added_at, last_used_at, active
                 FROM accounts ORDER BY last_used_at DESC NULLS LAST, added_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(Account {
                    id: row.get(0)?,
                    username: row.get(1)?,
                    uuid: row.get(2)?,
                    skin_url: row.get(3)?,
                    added_at: row.get(4)?,
                    last_used_at: row.get(5)?,
                    active: row.get::<_, i32>(6)? == 1,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn remove_account(&self, id: &str) -> Result<()> {
        self.with(|c| {
            c.execute("DELETE FROM accounts WHERE id=?1", params![id])?;
            Ok(())
        })
    }

    // ---------------- instances ----------------

    pub fn upsert_instance(&self, i: &Instance) -> Result<()> {
        if i.name.trim().is_empty() || i.version_id.trim().is_empty() {
            return Err(NexusError::msg("у профиля должны быть имя и версия"));
        }
        if i.ram_mb < 512 || i.ram_mb > 65536 {
            return Err(NexusError::msg("RAM профиля вне допустимого диапазона"));
        }
        crate::util::validate_jvm_args(&i.jvm_args)?;
        self.with(|c| {
            c.execute(
                "INSERT INTO instances(id, name, version_id, loader, loader_version, game_dir, java_path,
                    ram_mb, jvm_args, width, height, fullscreen, vsync, fps_limit, created_at, last_played_at, total_play_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name, version_id=excluded.version_id,
                    loader=excluded.loader, loader_version=excluded.loader_version, game_dir=excluded.game_dir,
                    java_path=excluded.java_path, ram_mb=excluded.ram_mb, jvm_args=excluded.jvm_args,
                    width=excluded.width, height=excluded.height, fullscreen=excluded.fullscreen,
                    vsync=excluded.vsync, fps_limit=excluded.fps_limit, last_played_at=excluded.last_played_at",
                params![
                    i.id, i.name, i.version_id, i.loader, i.loader_version, i.game_dir, i.java_path,
                    i.ram_mb, i.jvm_args, i.width, i.height, i.fullscreen as i32, i.vsync as i32,
                    i.fps_limit, i.created_at, i.last_played_at, i.total_play_ms
                ],
            )?;
            Ok(())
        })
    }

    pub fn instances(&self) -> Result<Vec<Instance>> {
        self.with(|c| {
            let mut stmt = c.prepare(
                "SELECT id, name, version_id, loader, loader_version, game_dir, java_path, ram_mb,
                        jvm_args, width, height, fullscreen, vsync, fps_limit, created_at, last_played_at, total_play_ms
                 FROM instances ORDER BY COALESCE(last_played_at, created_at) DESC",
            )?;
            let rows = stmt.query_map([], row_to_instance)?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn instance(&self, id: &str) -> Result<Option<Instance>> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT id, name, version_id, loader, loader_version, game_dir, java_path, ram_mb,
                        jvm_args, width, height, fullscreen, vsync, fps_limit, created_at, last_played_at, total_play_ms
                 FROM instances WHERE id=?1",
                params![id],
                row_to_instance,
            )
            .optional()?)
        })
    }

    pub fn delete_instance(&self, id: &str) -> Result<()> {
        self.with(|c| {
            c.execute("DELETE FROM instances WHERE id=?1", params![id])?;
            Ok(())
        })
    }

    pub fn touch_instance_played(&self, id: &str, duration_ms: i64) -> Result<()> {
        self.with(|c| {
            c.execute(
                "UPDATE instances SET last_played_at=?2, total_play_ms=total_play_ms+?3 WHERE id=?1",
                params![id, crate::util::now_ms(), duration_ms.max(0)],
            )?;
            Ok(())
        })
    }

    // ---------------- launch history ----------------

    pub fn start_launch(&self, instance_id: &str, version_id: &str) -> Result<i64> {
        self.with(|c| {
            c.execute(
                "INSERT INTO launch_history(instance_id, version_id, started_at) VALUES(?1, ?2, ?3)",
                params![instance_id, version_id, crate::util::now_ms()],
            )?;
            Ok(c.last_insert_rowid())
        })
    }

    pub fn finish_launch(
        &self,
        id: i64,
        exit_code: Option<i32>,
        duration_ms: i64,
        crashed: bool,
    ) -> Result<()> {
        self.with(|c| {
            c.execute(
                "UPDATE launch_history SET ended_at=?2, duration_ms=?3, exit_code=?4, crashed=?5 WHERE id=?1",
                params![id, crate::util::now_ms(), duration_ms.max(0), exit_code, crashed as i32],
            )?;
            Ok(())
        })
    }

    pub fn history(&self, limit: usize) -> Result<Vec<LaunchRecord>> {
        self.with(|c| {
            let mut stmt = c.prepare(
                "SELECT id, instance_id, version_id, started_at, ended_at, duration_ms, exit_code, crashed
                 FROM launch_history ORDER BY started_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit as i64], |row| {
                Ok(LaunchRecord {
                    id: row.get(0)?,
                    instance_id: row.get(1)?,
                    version_id: row.get(2)?,
                    started_at: row.get(3)?,
                    ended_at: row.get(4)?,
                    duration_ms: row.get(5)?,
                    exit_code: row.get(6)?,
                    crashed: row.get::<_, i32>(7)? == 1,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    /// Суммарное игровое время в миллисекундах.
    pub fn total_playtime_ms(&self) -> Result<i64> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT COALESCE(SUM(duration_ms), 0) FROM launch_history",
                [],
                |row| row.get::<_, i64>(0),
            )?)
        })
    }

    /// Число запусков.
    pub fn launch_count(&self) -> Result<i64> {
        self.with(|c| {
            Ok(c.query_row("SELECT COUNT(*) FROM launch_history", [], |row| {
                row.get::<_, i64>(0)
            })?)
        })
    }

    // ---------------- servers ----------------

    pub fn upsert_server(
        &self,
        name: &str,
        address: &str,
        instance_id: Option<&str>,
    ) -> Result<i64> {
        let addr = crate::util::validate_server_address(address)?;
        let name = if name.trim().is_empty() {
            addr.clone()
        } else {
            name.trim().to_string()
        };
        self.with(|c| {
            c.execute(
                "INSERT INTO servers(name, address, instance_id) VALUES(?1, ?2, ?3)
                 ON CONFLICT(address) DO UPDATE SET name=excluded.name, instance_id=excluded.instance_id",
                params![name, addr, instance_id],
            )?;
            let id: i64 = c.query_row(
                "SELECT id FROM servers WHERE address=?1",
                params![addr],
                |row| row.get(0),
            )?;
            Ok(id)
        })
    }

    pub fn servers(&self) -> Result<Vec<ServerEntry>> {
        self.with(|c| {
            let mut stmt = c.prepare(
                "SELECT id, name, address, instance_id, favorite, last_played_at, play_count
                 FROM servers ORDER BY favorite DESC, COALESCE(last_played_at, 0) DESC, name ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(ServerEntry {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    address: row.get(2)?,
                    instance_id: row.get(3)?,
                    favorite: row.get::<_, i32>(4)? == 1,
                    last_played_at: row.get(5)?,
                    play_count: row.get(6)?,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    pub fn toggle_server_favorite(&self, id: i64) -> Result<bool> {
        self.with(|c| {
            c.execute(
                "UPDATE servers SET favorite = CASE favorite WHEN 1 THEN 0 ELSE 1 END WHERE id=?1",
                params![id],
            )?;
            let fav: i32 = c.query_row("SELECT favorite FROM servers WHERE id=?1", params![id], |r| {
                r.get(0)
            })?;
            Ok(fav == 1)
        })
    }

    pub fn touch_server(&self, id: i64) -> Result<()> {
        self.with(|c| {
            c.execute(
                "UPDATE servers SET last_played_at=?2, play_count=play_count+1 WHERE id=?1",
                params![id, crate::util::now_ms()],
            )?;
            Ok(())
        })
    }

    pub fn delete_server(&self, id: i64) -> Result<()> {
        self.with(|c| {
            c.execute("DELETE FROM servers WHERE id=?1", params![id])?;
            Ok(())
        })
    }
}

fn row_to_instance(row: &rusqlite::Row<'_>) -> rusqlite::Result<Instance> {
    Ok(Instance {
        id: row.get(0)?,
        name: row.get(1)?,
        version_id: row.get(2)?,
        loader: row.get(3)?,
        loader_version: row.get(4)?,
        game_dir: row.get(5)?,
        java_path: row.get(6)?,
        ram_mb: row.get::<_, i64>(7)? as u32,
        jvm_args: row.get(8)?,
        width: row.get::<_, i64>(9)? as u32,
        height: row.get::<_, i64>(10)? as u32,
        fullscreen: row.get::<_, i32>(11)? == 1,
        vsync: row.get::<_, i32>(12)? == 1,
        fps_limit: row.get::<_, i64>(13)? as u32,
        created_at: row.get(14)?,
        last_played_at: row.get(15)?,
        total_play_ms: row.get(16)?,
    })
}

fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS schema_meta (version INTEGER NOT NULL);

        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS accounts (
            id TEXT PRIMARY KEY,
            username TEXT NOT NULL,
            uuid TEXT NOT NULL,
            skin_url TEXT,
            added_at INTEGER NOT NULL,
            last_used_at INTEGER,
            active INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS instances (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            version_id TEXT NOT NULL,
            loader TEXT NOT NULL DEFAULT 'vanilla',
            loader_version TEXT,
            game_dir TEXT NOT NULL,
            java_path TEXT,
            ram_mb INTEGER NOT NULL DEFAULT 4096,
            jvm_args TEXT NOT NULL DEFAULT '',
            width INTEGER NOT NULL DEFAULT 1280,
            height INTEGER NOT NULL DEFAULT 720,
            fullscreen INTEGER NOT NULL DEFAULT 0,
            vsync INTEGER NOT NULL DEFAULT 1,
            fps_limit INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            last_played_at INTEGER,
            total_play_ms INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS launch_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            instance_id TEXT NOT NULL,
            version_id TEXT NOT NULL,
            started_at INTEGER NOT NULL,
            ended_at INTEGER,
            duration_ms INTEGER NOT NULL DEFAULT 0,
            exit_code INTEGER,
            crashed INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS servers (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            address TEXT NOT NULL UNIQUE,
            instance_id TEXT,
            favorite INTEGER NOT NULL DEFAULT 0,
            last_played_at INTEGER,
            play_count INTEGER NOT NULL DEFAULT 0
        );

        CREATE INDEX IF NOT EXISTS idx_history_started ON launch_history(started_at DESC);
        CREATE INDEX IF NOT EXISTS idx_instances_played ON instances(last_played_at DESC);
        "#,
    )?;
    let current: Option<i64> = conn
        .query_row("SELECT version FROM schema_meta LIMIT 1", [], |r| r.get(0))
        .optional()?;
    match current {
        None => {
            conn.execute("INSERT INTO schema_meta(version) VALUES(?1)", params![SCHEMA_VERSION])?;
        }
        Some(v) if v < SCHEMA_VERSION => {
            // будущие миграции добавляются здесь пошагово
            conn.execute("UPDATE schema_meta SET version=?1", params![SCHEMA_VERSION])?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Db {
        Db::open_in_memory().unwrap()
    }

    #[test]
    fn settings_roundtrip() {
        let d = db();
        assert_eq!(d.get_setting("theme").unwrap(), None);
        d.set_setting("theme", "dark").unwrap();
        d.set_setting("theme", "light").unwrap();
        assert_eq!(d.get_setting("theme").unwrap().as_deref(), Some("light"));
        assert_eq!(d.all_settings().unwrap().len(), 1);
        assert!(d.set_setting("", "x").is_err());
    }

    #[test]
    fn accounts_and_active_switch() {
        let d = db();
        let a1 = Account {
            id: "1".into(),
            username: "Steve".into(),
            uuid: "u1".into(),
            skin_url: None,
            added_at: crate::util::now_ms(),
            last_used_at: None,
            active: false,
        };
        let mut a2 = a1.clone();
        a2.id = "2".into();
        a2.username = "Alex".into();
        d.upsert_account(&a1).unwrap();
        d.upsert_account(&a2).unwrap();
        d.set_active_account("1").unwrap();
        assert_eq!(d.active_account().unwrap().unwrap().username, "Steve");
        d.set_active_account("2").unwrap();
        assert_eq!(d.active_account().unwrap().unwrap().username, "Alex");
        assert_eq!(d.accounts().unwrap().len(), 2);
        assert!(d.set_active_account("missing").is_err());
        d.remove_account("1").unwrap();
        assert_eq!(d.accounts().unwrap().len(), 1);
    }

    #[test]
    fn instances_crud() {
        let d = db();
        let mut i = Instance::new("Main", "1.21.4", "/tmp/instances/main", 4096);
        d.upsert_instance(&i).unwrap();
        i.ram_mb = 8192;
        i.name = "Main 2".into();
        d.upsert_instance(&i).unwrap();
        let all = d.instances().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].ram_mb, 8192);
        assert_eq!(all[0].name, "Main 2");
        d.touch_instance_played(&i.id, 60_000).unwrap();
        assert_eq!(d.instance(&i.id).unwrap().unwrap().total_play_ms, 60_000);
        d.delete_instance(&i.id).unwrap();
        assert!(d.instance(&i.id).unwrap().is_none());
    }

    #[test]
    fn instance_validation() {
        let d = db();
        let mut i = Instance::new("Bad", "1.20.1", "/tmp", 4096);
        i.jvm_args = "-javaagent:/tmp/x.jar".into();
        assert!(d.upsert_instance(&i).is_err());
        i.jvm_args = String::new();
        i.ram_mb = 128;
        assert!(d.upsert_instance(&i).is_err());
    }

    #[test]
    fn history_and_playtime() {
        let d = db();
        let id1 = d.start_launch("inst", "1.21.4").unwrap();
        d.finish_launch(id1, Some(0), 120_000, false).unwrap();
        let id2 = d.start_launch("inst", "1.21.4").unwrap();
        d.finish_launch(id2, Some(1), 5000, true).unwrap();
        let h = d.history(10).unwrap();
        assert_eq!(h.len(), 2);
        assert!(h[0].started_at >= h[1].started_at);
        assert_eq!(d.total_playtime_ms().unwrap(), 125_000);
        assert_eq!(d.launch_count().unwrap(), 2);
    }

    #[test]
    fn servers_favorites_and_validation() {
        let d = db();
        let id = d.upsert_server("Hypixel", "mc.hypixel.net", None).unwrap();
        // повторный upsert обновляет, а не дублирует
        d.upsert_server("Hypixel!", "mc.hypixel.net", None).unwrap();
        let list = d.servers().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Hypixel!");
        assert!(!list[0].favorite);
        assert!(d.toggle_server_favorite(id).unwrap());
        assert!(d.servers().unwrap()[0].favorite);
        d.touch_server(id).unwrap();
        assert_eq!(d.servers().unwrap()[0].play_count, 1);
        assert!(d.upsert_server("x", "bad host", None).is_err());
        d.delete_server(id).unwrap();
        assert!(d.servers().unwrap().is_empty());
    }

    #[test]
    fn persists_to_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/nexus.db");
        {
            let d = Db::open(&path).unwrap();
            d.set_setting("locale", "ru").unwrap();
        }
        let d = Db::open(&path).unwrap();
        assert_eq!(d.get_setting("locale").unwrap().as_deref(), Some("ru"));
    }
}
