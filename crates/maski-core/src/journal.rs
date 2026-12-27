//! The deployment journal: what is being replaced, how far it got, and how it ended.
use crate::deploy::{Deployment, DeploymentItem, DeploymentState};
use crate::library::Maski;
use crate::model::now;
use crate::{Error, Result};
use rusqlite::params;

impl Maski {
    pub(crate) fn journal_open(
        &self,
        id: &str,
        kind: &str,
        reason: Option<&str>,
        undoes: Option<&str>,
        items: &[DeploymentItem],
    ) -> Result<()> {
        let db = self.db();
        let tx = db.db.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO deployments(id, kind, state, reason, undoes, created_at) VALUES (?,?,?,?,?,?)",
            params![id, kind, state_text(DeploymentState::Running), reason, undoes, now()],
        )?;
        for (n, i) in items.iter().enumerate() {
            tx.execute(
                "INSERT INTO deployment_items VALUES (?,?,?,'staged')",
                params![id, n as i64, serde_json::to_string(i)?],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn journal_step(&self, id: &str, n: usize, step: &str) -> Result<()> {
        self.db().db.execute(
            "UPDATE deployment_items SET step = ? WHERE deployment = ? AND idx = ?",
            params![step, id, n as i64],
        )?;
        Ok(())
    }

    pub(crate) fn journal_item(&self, id: &str, n: usize, item: &DeploymentItem) -> Result<()> {
        self.db().db.execute(
            "UPDATE deployment_items SET item = ? WHERE deployment = ? AND idx = ?",
            params![serde_json::to_string(item)?, id, n as i64],
        )?;
        Ok(())
    }

    pub(crate) fn journal_read(&self, id: &str, n: usize) -> Result<String> {
        Ok(self.db().db.query_row(
            "SELECT step FROM deployment_items WHERE deployment = ? AND idx = ?",
            params![id, n as i64],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn journal_state(&self, id: &str, state: DeploymentState) -> Result<()> {
        self.db().db.execute("UPDATE deployments SET state = ? WHERE id = ?", params![state_text(state), id])?;
        Ok(())
    }

    pub fn deployments(&self) -> Result<Vec<Deployment>> {
        let db = self.db();
        let mut q = db.db.prepare_cached("SELECT deployment, item FROM deployment_items ORDER BY deployment, idx")?;
        let mut items: std::collections::HashMap<String, Vec<DeploymentItem>> = std::collections::HashMap::new();
        for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, text) = row?;
            items.entry(id).or_default().push(serde_json::from_str(&text)?);
        }
        let mut q = db.db.prepare_cached(
            "SELECT d.id, d.kind, d.state, d.reason, d.undoes, d.created_at,
               (SELECT u.id FROM deployments u WHERE u.undoes = d.id AND u.state = '\"done\"') AS undone_by
             FROM deployments d ORDER BY d.id DESC",
        )?;
        let rows = q.query_map([], |r| {
            Ok((
                r.get::<_, String>(2)?,
                Deployment {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    state: DeploymentState::NeedsAttention,
                    reason: r.get(3)?,
                    undoes: r.get(4)?,
                    undone_by: r.get(6)?,
                    created_at: r.get(5)?,
                    items: Vec::new(),
                },
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (state, mut d) = row?;
            d.state = serde_json::from_str(&state)?;
            d.items = items.remove(&d.id).unwrap_or_default();
            out.push(d);
        }
        Ok(out)
    }

    pub fn deployment(&self, id: &str) -> Result<Deployment> {
        self.deployments()?.into_iter().find(|d| d.id == id).ok_or_else(|| Error::new("deployment.notFound", id))
    }
}

pub(crate) fn state_text(s: DeploymentState) -> String {
    serde_json::to_string(&s).expect("plain enum")
}
