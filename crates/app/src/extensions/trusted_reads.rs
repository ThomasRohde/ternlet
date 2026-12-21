//! Native, per-installation consent. Nothing here is an SDK capability,
//! part of a package export or an approval for another caller.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartRead {
    pub tool: String,
    pub button: String,
    pub label: String,
    pub enabled: bool,
}

impl StartRead {
    pub fn valid(&self) -> bool {
        key(&self.tool) && key(&self.button) && safe_label(&self.label, 80)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadTrust {
    pub tools: Pins,
    pub on_open: Option<StartRead>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedReads {
    installation: SavedView,
    scope: String,
    trust: ReadTrust,
}

impl SavedReads {
    fn matches(&self, record: &Record) -> bool {
        if record.site_view() != Some((self.scope.as_str(), self.installation))
            || self.trust.tools.is_empty()
            || self
                .trust
                .on_open
                .as_ref()
                .is_some_and(|s| !s.valid() || !self.trust.tools.contains_key(&s.tool))
        {
            return false;
        }
        let (Some(installed), Some(grant)) = (&record.installed, &record.grant) else {
            return false;
        };
        self.trust.tools.iter().all(|(name, pin)| {
            grant.get(name) == Some(pin)
                && installed
                    .package
                    .manifest
                    .tools
                    .iter()
                    .any(|t| t.name == *name && t.custom && !t.write)
        })
    }
}

impl Library {
    fn reads_path(&self, id: Uuid) -> PathBuf {
        self.root
            .join("preferences")
            .join("reads")
            .join(format!("{id}.json"))
    }

    pub(super) fn load_trusted_reads(&mut self) {
        for (&id, record) in &self.items {
            if record.site_view().is_some()
                && let Ok(saved) = load_json::<SavedReads>(&self.reads_path(id), 16 * 1024)
                && saved.matches(record)
            {
                self.trusted_reads.insert(id, saved);
            }
        }
    }

    pub fn trusted_reads(&self, view: SiteView) -> Option<&ReadTrust> {
        self.trusted_reads
            .get(&view.id)
            .filter(|s| s.installation.view == view)
            .map(|s| &s.trust)
    }

    pub fn set_trusted_reads(
        &mut self,
        view: SiteView,
        revision: u64,
        trust: Option<ReadTrust>,
    ) -> Result<()> {
        let record = self.get(view.id)?;
        let (scope, installation) = record
            .site_view()
            .filter(|(_, s)| s.view == view && s.revision == revision)
            .ok_or("The installed extension changed. Review access again.")?;
        let path = self.reads_path(view.id);
        if let Some(trust) = trust {
            let saved = SavedReads {
                installation,
                scope: scope.to_owned(),
                trust,
            };
            if !saved.matches(record) {
                return Err("The approved reads changed. Review access again.".into());
            }
            let bytes = serde_json::to_vec(&saved).map_err(|_| "Cannot save trusted reads.")?;
            storage::write_profile_file(&path, bytes)
                .map_err(|_| "Could not save trusted reads. Your previous choice is unchanged.")?;
            self.trusted_reads.insert(view.id, saved);
        } else {
            if let Err(e) = fs::remove_file(path)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                return Err(
                    "Could not clear trusted reads. Disable the extension to stop it.".into(),
                );
            }
            self.trusted_reads.remove(&view.id);
        }
        Ok(())
    }

    // The installation record is already durable. A failed preference update
    // must not prevent revocation or let an old grant revive after rollback.
    pub(super) fn update_trusted_reads(&mut self, record: &Record) {
        let Some(mut saved) = self.trusted_reads.remove(&record.id) else {
            return;
        };
        let path = self.reads_path(record.id);
        // Only a new, uninstalled draft leaves the reviewed installation intact.
        if record
            .draft
            .as_ref()
            .is_some_and(|d| d.revision == record.revision)
        {
            saved.installation.revision = record.revision;
            if saved.matches(record)
                && let Ok(bytes) = serde_json::to_vec(&saved)
                && storage::write_profile_file(&path, bytes).is_ok()
            {
                self.trusted_reads.insert(record.id, saved);
                return;
            }
        }
        let _ = fs::remove_file(path);
    }
}
