//! SQLite persistence. Nothing outside this file writes SQL, except `journal.rs`.
use crate::bundle::HashCache;
use crate::error::{At, Error, Result};
use crate::model::*;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::path::Path;

const VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE releases(
  id TEXT PRIMARY KEY, skill TEXT NOT NULL, seq INTEGER NOT NULL, label TEXT, digest TEXT NOT NULL,
  parent TEXT REFERENCES releases(id), origin TEXT NOT NULL, note TEXT NOT NULL, status TEXT NOT NULL,
  bytes INTEGER NOT NULL, files TEXT NOT NULL, issues TEXT NOT NULL, md TEXT NOT NULL, risk TEXT NOT NULL,
  raised TEXT, created_at TEXT NOT NULL, UNIQUE(skill, digest), UNIQUE(skill, seq));
CREATE TABLE attestations(
  id TEXT PRIMARY KEY, release TEXT NOT NULL REFERENCES releases(id), agent TEXT NOT NULL, agent_version TEXT,
  model TEXT, effort TEXT, verdict TEXT NOT NULL, note TEXT NOT NULL, evidence TEXT, created_at TEXT NOT NULL);
CREATE INDEX attestations_release ON attestations(release, agent);
CREATE TABLE projects(id TEXT PRIMARY KEY, name TEXT NOT NULL, path TEXT NOT NULL UNIQUE);
CREATE TABLE bindings(
  skill TEXT NOT NULL, agent TEXT NOT NULL, scope TEXT NOT NULL, release TEXT NOT NULL REFERENCES releases(id),
  digest TEXT NOT NULL, held INTEGER NOT NULL DEFAULT 0, ignored TEXT, PRIMARY KEY(skill, agent, scope));
CREATE TABLE deployments(
  id TEXT PRIMARY KEY, kind TEXT NOT NULL, state TEXT NOT NULL, reason TEXT, undoes TEXT, created_at TEXT NOT NULL);
CREATE TABLE deployment_items(
  deployment TEXT NOT NULL REFERENCES deployments(id), idx INTEGER NOT NULL, item TEXT NOT NULL, step TEXT NOT NULL,
  PRIMARY KEY(deployment, idx));
CREATE TABLE sources(
  skill TEXT PRIMARY KEY, url TEXT NOT NULL, subdir TEXT NOT NULL, reference TEXT, commit_id TEXT,
  checked_at TEXT, error TEXT);
CREATE TABLE sets(name TEXT PRIMARY KEY, skills TEXT NOT NULL);
CREATE TABLE trials(id TEXT PRIMARY KEY, body TEXT NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE filecache(path TEXT PRIMARY KEY, size INTEGER NOT NULL, mtime TEXT NOT NULL, sha TEXT NOT NULL);
CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

pub struct Store {
    pub db: Connection,
}

fn json<T: Serialize>(v: &T) -> String {
    serde_json::to_string(v).expect("records serialise")
}

fn col<T: DeserializeOwned>(row: &Row, i: &str) -> rusqlite::Result<T> {
    let text: String = row.get(i)?;
    serde_json::from_str(&text)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))
}

fn opt_col<T: DeserializeOwned>(row: &Row, i: &str) -> rusqlite::Result<Option<T>> {
    match row.get::<_, Option<String>>(i)? {
        Some(_) => col(row, i).map(Some),
        None => Ok(None),
    }
}

fn release(row: &Row) -> rusqlite::Result<Release> {
    Ok(Release {
        id: row.get("id")?,
        skill: row.get("skill")?,
        seq: row.get("seq")?,
        label: row.get("label")?,
        digest: row.get("digest")?,
        parent: row.get("parent")?,
        origin: col(row, "origin")?,
        note: row.get("note")?,
        status: col(row, "status")?,
        bytes: row.get::<_, i64>("bytes")? as u64,
        files: col(row, "files")?,
        issues: col(row, "issues")?,
        md: col(row, "md")?,
        risk: col(row, "risk")?,
        raised: opt_col(row, "raised")?,
        created_at: row.get("created_at")?,
    })
}

fn binding(row: &Row) -> rusqlite::Result<Binding> {
    Ok(Binding {
        skill: row.get("skill")?,
        agent: row.get("agent")?,
        scope: row.get("scope")?,
        release: row.get("release")?,
        digest: row.get("digest")?,
        held: row.get("held")?,
        ignored: row.get("ignored")?,
    })
}

fn source(row: &Row) -> rusqlite::Result<Source> {
    Ok(Source {
        skill: row.get("skill")?,
        url: row.get("url")?,
        subdir: row.get("subdir")?,
        reference: row.get("reference")?,
        commit: row.get("commit_id")?,
        checked_at: row.get("checked_at")?,
        error: row.get("error")?,
    })
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let existed = path.exists();
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        // SQLite does not wait its turn for this switch, so two first launches at once have to take it again.
        let mut tries = 0;
        while let Err(e) = db.pragma_update(None, "journal_mode", "WAL") {
            tries += 1;
            if tries > 100 {
                return Err(e.into());
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        db.pragma_update(None, "synchronous", "FULL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > VERSION {
            // A newer Maski wrote this file. Guessing at its schema could destroy history.
            return Err(Error::new("db.newerVersion", version.to_string()));
        }
        if version < VERSION {
            if existed && version > 0 {
                // The copy below takes one file, so recent writes must be in it and not in the log.
                db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
                let copy = path.with_extension(format!("v{version}.backup"));
                // Another Maski may be upgrading too; its backup is of the old file and must not be replaced.
                if !copy.exists() {
                    std::fs::copy(path, &copy).at(&copy)?;
                }
            }
            let tx = rusqlite::Transaction::new_unchecked(&db, rusqlite::TransactionBehavior::Immediate)?;
            // Another Maski may have done this while we waited for our turn.
            if tx.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? < VERSION {
                tx.execute_batch(&format!("{SCHEMA} PRAGMA user_version = {VERSION};"))?;
            }
            tx.commit()?;
        }
        Ok(Self { db })
    }

    // ---- releases

    pub fn releases(&self) -> Result<Vec<Release>> {
        let mut q = self.db.prepare_cached("SELECT * FROM releases ORDER BY skill, seq DESC")?;
        Ok(q.query_map([], release)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn releases_of(&self, skill: &str) -> Result<Vec<Release>> {
        let mut q = self.db.prepare_cached("SELECT * FROM releases WHERE skill = ? ORDER BY seq DESC")?;
        Ok(q.query_map([skill], release)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn release(&self, id: &str) -> Result<Release> {
        self.db
            .query_row("SELECT * FROM releases WHERE id = ?", [id], release)
            .optional()?
            .ok_or_else(|| Error::new("release.notFound", id))
    }

    pub fn release_by_digest(&self, skill: &str, digest: &str) -> Result<Option<Release>> {
        Ok(self
            .db
            .query_row("SELECT * FROM releases WHERE skill = ? AND digest = ?", [skill, digest], release)
            .optional()?)
    }

    pub fn next_seq(&self, skill: &str) -> Result<u32> {
        Ok(self
            .db
            .query_row("SELECT COALESCE(MAX(seq), 0) + 1 FROM releases WHERE skill = ?", [skill], |r| r.get(0))?)
    }

    pub fn insert_release(&self, r: &Release) -> Result<()> {
        self.db.execute(
            "INSERT INTO releases(id, skill, seq, label, digest, parent, origin, note, status, bytes, files, issues, md,
             risk, raised, created_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                r.id,
                r.skill,
                r.seq,
                r.label,
                r.digest,
                r.parent,
                json(&r.origin),
                r.note,
                json(&r.status),
                r.bytes as i64,
                json(&r.files),
                json(&r.issues),
                json(&r.md),
                json(&r.risk),
                r.raised.map(|x| json(&x)),
                r.created_at
            ],
        )?;
        Ok(())
    }

    /// Only the descriptive fields can change. Content is fixed by the digest.
    pub fn update_release(&self, r: &Release) -> Result<()> {
        self.db.execute(
            "UPDATE releases SET label = ?, note = ?, status = ?, raised = ? WHERE id = ?",
            params![r.label, r.note, json(&r.status), r.raised.map(|x| json(&x)), r.id],
        )?;
        Ok(())
    }

    pub fn set_risk(&self, id: &str, risk: &crate::risk::RiskReport) -> Result<()> {
        self.db.execute("UPDATE releases SET risk = ? WHERE id = ?", params![json(risk), id])?;
        Ok(())
    }

    // ---- attestations

    pub fn attestations(&self) -> Result<Vec<Attestation>> {
        let mut q = self.db.prepare_cached("SELECT * FROM attestations ORDER BY created_at DESC, id DESC")?;
        let rows = q.query_map([], |row| {
            Ok(Attestation {
                id: row.get("id")?,
                release: row.get("release")?,
                agent: row.get("agent")?,
                agent_version: row.get("agent_version")?,
                model: row.get("model")?,
                effort: row.get("effort")?,
                verdict: col(row, "verdict")?,
                note: row.get("note")?,
                evidence: opt_col(row, "evidence")?,
                created_at: row.get("created_at")?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn insert_attestation(&self, a: &Attestation) -> Result<()> {
        self.db.execute(
            "INSERT INTO attestations VALUES (?,?,?,?,?,?,?,?,?,?)",
            params![
                a.id,
                a.release,
                a.agent,
                a.agent_version,
                a.model,
                a.effort,
                json(&a.verdict),
                a.note,
                a.evidence.as_ref().map(json),
                a.created_at
            ],
        )?;
        Ok(())
    }

    pub fn delete_attestation(&self, id: &str) -> Result<()> {
        self.db.execute("DELETE FROM attestations WHERE id = ?", [id])?;
        Ok(())
    }

    // ---- projects

    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut q = self.db.prepare_cached("SELECT id, name, path FROM projects ORDER BY name COLLATE NOCASE")?;
        let rows = q.query_map([], |r| {
            let path: String = r.get(2)?;
            Ok(Project { id: r.get(0)?, name: r.get(1)?, exists: Path::new(&path).is_dir(), path })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn insert_project(&self, p: &Project) -> Result<()> {
        self.db.execute("INSERT INTO projects VALUES (?,?,?)", [&p.id, &p.name, &p.path])?;
        Ok(())
    }

    /// Forgets the project and what it was bound to. Files in the project are left alone.
    pub fn delete_project(&self, id: &str) -> Result<()> {
        self.db.execute("DELETE FROM bindings WHERE scope = ?", [id])?;
        self.db.execute("DELETE FROM projects WHERE id = ?", [id])?;
        Ok(())
    }

    // ---- bindings

    pub fn bindings(&self) -> Result<Vec<Binding>> {
        let mut q = self.db.prepare_cached("SELECT * FROM bindings")?;
        Ok(q.query_map([], binding)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn binding(&self, skill: &str, agent: &str, scope: &str) -> Result<Option<Binding>> {
        Ok(self
            .db
            .query_row(
                "SELECT * FROM bindings WHERE skill = ? AND agent = ? AND scope = ?",
                [skill, agent, scope],
                binding,
            )
            .optional()?)
    }

    pub fn set_binding(&self, b: &Binding) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO bindings VALUES (?,?,?,?,?,?,?)",
            params![b.skill, b.agent, b.scope, b.release, b.digest, b.held, b.ignored],
        )?;
        Ok(())
    }

    pub fn delete_binding(&self, skill: &str, agent: &str, scope: &str) -> Result<()> {
        self.db.execute("DELETE FROM bindings WHERE skill = ? AND agent = ? AND scope = ?", [skill, agent, scope])?;
        Ok(())
    }

    // ---- sources, sets, settings

    pub fn sources(&self) -> Result<Vec<Source>> {
        let mut q = self.db.prepare_cached("SELECT * FROM sources ORDER BY skill")?;
        Ok(q.query_map([], source)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_source(&self, s: &Source) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO sources VALUES (?,?,?,?,?,?,?)",
            params![s.skill, s.url, s.subdir, s.reference, s.commit, s.checked_at, s.error],
        )?;
        Ok(())
    }

    pub fn delete_source(&self, skill: &str) -> Result<()> {
        self.db.execute("DELETE FROM sources WHERE skill = ?", [skill])?;
        Ok(())
    }

    pub fn sets(&self) -> Result<Vec<SkillSet>> {
        let mut q = self.db.prepare_cached("SELECT * FROM sets ORDER BY name COLLATE NOCASE")?;
        let rows = q.query_map([], |r| Ok(SkillSet { name: r.get("name")?, skills: col(r, "skills")? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_set(&self, s: &SkillSet) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO sets VALUES (?,?)", params![s.name, json(&s.skills)])?;
        Ok(())
    }

    pub fn delete_set(&self, name: &str) -> Result<()> {
        self.db.execute("DELETE FROM sets WHERE name = ?", [name])?;
        Ok(())
    }

    pub fn value<T: DeserializeOwned + Default>(&self, key: &str) -> Result<T> {
        let text: Option<String> =
            self.db.query_row("SELECT value FROM settings WHERE key = ?", [key], |r| r.get(0)).optional()?;
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
    }

    pub fn set_value<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO settings VALUES (?,?)", params![key, json(value)])?;
        Ok(())
    }

    // ---- file hash cache

    pub fn load_cache(&self) -> Result<HashCache> {
        let mut q = self.db.prepare("SELECT path, size, mtime, sha FROM filecache")?;
        let rows = q.query_map([], |r| {
            let mtime: String = r.get(2)?;
            Ok((r.get::<_, String>(0)?.into(), (r.get::<_, i64>(1)? as u64, mtime.parse().unwrap_or(0), r.get(3)?)))
        })?;
        Ok(HashCache::load(rows.collect::<rusqlite::Result<_>>()?))
    }

    pub fn save_cache(&self, cache: &HashCache) -> Result<()> {
        let fresh = cache.take_new();
        if fresh.is_empty() {
            return Ok(());
        }
        let tx = self.db.unchecked_transaction()?;
        for (path, (size, mtime, sha)) in fresh {
            tx.execute(
                "INSERT OR REPLACE INTO filecache VALUES (?,?,?,?)",
                params![path.to_string_lossy(), size as i64, mtime.to_string(), sha],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
