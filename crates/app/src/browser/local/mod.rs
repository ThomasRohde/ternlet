//! File access belongs to a tab's conversation. The persisted subset consists
//! only of receipts and opaque snapshot IDs. Every live grant starts empty.
use super::*;
use crate::settings::ToolGroups;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use workspace_files::{Artifact, Permission as Access, Workspace};

mod actions;
pub(super) mod attachments;
pub(super) use actions::Action as LocalAction;
mod artifacts;
mod controls;
mod messages;
mod sharing;
mod tools;

pub(in crate::browser) use artifacts::ArtifactCard;
pub(in crate::browser) use attachments::Snapshot;
pub(in crate::browser) use tools::clipboard_snapshot;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(in crate::browser) struct StoredFiles {
    pub draft: Vec<Snapshot>,
    pub messages: BTreeMap<usize, Vec<Snapshot>>,
    pub last_submission: Option<usize>,
    pub temporary: bool,
    // A caution flag, never a grant. Replies may quote earlier local material.
    pub sensitive: bool,
}

impl StoredFiles {
    pub fn ids(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.draft
            .iter()
            .chain(self.messages.values().flatten())
            .filter(|f| f.retained)
            .map(|f| f.id)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    Composer,
    Tools,
    Tabs,
    Documents,
    ConfirmRemoval,
    Downloads,
    Workspace,
    Preview(Uuid),
}

pub(in crate::browser) struct LocalSession {
    // Replacing a conversation also invalidates async picker/worker callbacks.
    pub key: Uuid,
    // Managed outputs and preview links are also bound to the recipient.
    // Picker and import callbacks belong to the draft for its whole lifetime.
    pub output_key: Uuid,
    pub files: StoredFiles,
    pub view: View,
    pub processing: Vec<(Uuid, String)>,
    pub problem: Option<String>,
    pub failed_import: Option<String>,
    pub options: Option<ToolGroups>,
    pub folders: Vec<Workspace>,
    pub managed: Option<Workspace>,
    pub recipient: Option<String>,
    pub share_request: Option<Uuid>,
    pub live: Option<sharing::Share>,
    pub turn: Option<Turn>,
    pub pending_text: Option<String>,
    pub sensitive: bool,
    pub attachments_sent: HashSet<Uuid>,
    pub pending_folder: Option<PathBuf>,
}

#[derive(Clone, Copy)]
pub(in crate::browser) struct Caller {
    pub owner: TabId,
    pub stamp: mcp_hub::TurnStamp,
}

pub(super) struct Turn {
    pub groups: ToolGroups,
    pub valid: Arc<AtomicBool>,
    /// Dropping the sole sender wakes outstanding local application calls.
    pub lifetime: tokio::sync::watch::Sender<()>,
    pub snapshots: Vec<Snapshot>,
    pub workspace_ids: Vec<String>,
    pub share: Option<sharing::Share>,
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.valid.store(false, AtomicOrdering::Release);
    }
}

impl Drop for LocalSession {
    fn drop(&mut self) {
        self.revoke();
    }
}

impl LocalSession {
    pub fn restore(files: StoredFiles) -> Self {
        Self {
            key: Uuid::new_v4(),
            output_key: Uuid::new_v4(),
            recipient: None,
            share_request: None,
            sensitive: files.sensitive || !files.messages.is_empty(),
            files,
            view: View::Composer,
            processing: vec![],
            problem: None,
            failed_import: None,
            options: None,
            folders: vec![],
            managed: None,
            live: None,
            turn: None,
            pending_text: None,
            attachments_sent: HashSet::new(),
            pending_folder: None,
        }
    }

    pub fn stored(&self) -> StoredFiles {
        let mut files = self.files.clone();
        files.sensitive = self.sensitive;
        for f in files
            .draft
            .iter_mut()
            .chain(files.messages.values_mut().flatten())
        {
            f.data = None;
            if files.temporary {
                f.retained = false;
            }
        }
        files
    }

    pub fn revoke(&mut self) {
        self.turn = None;
        self.live = None;
        self.share_request = None;
        self.pending_folder = None;
        for grant in self.folders.drain(..).chain(self.managed.take()) {
            grant.revoke();
        }
        self.attachments_sent.clear();
    }

    fn bind(&mut self, recipient: String) -> bool {
        let changed = self.recipient.as_ref().is_some_and(|p| p != &recipient);
        if changed {
            self.revoke();
            self.output_key = Uuid::new_v4();
            self.options = None;
            self.problem = Some(
                "Provider changed. Live access ended. Check Tools and your draft before sending."
                    .into(),
            );
        }
        self.recipient = Some(recipient);
        changed
    }

    pub fn groups(&self, settings: &AppSettings, kind: AgentKind) -> ToolGroups {
        self.options
            .or_else(|| settings.agent_tools.get(&kind).copied())
            .unwrap_or(settings.default_tools)
    }

    pub fn recover(&mut self, entry: usize) {
        if self.files.last_submission == Some(entry) {
            self.files.last_submission = None;
        }
        if let Some(files) = self.files.messages.remove(&entry) {
            self.files.draft = files;
        }
    }
}

impl BrowserApp {
    pub(in crate::browser) fn bind_local_recipient(
        &mut self,
        owner: TabId,
        cx: &Context<Self>,
    ) -> bool {
        let kind = self.agents[owner].kind;
        let key = match kind {
            AgentKind::DirectApi => {
                let d = self.direct_api_from_inputs(owner, cx);
                workspace_files::digest(json!([d.base_url, d.api_key]).to_string().as_bytes())
            }
            AgentKind::CustomAcp => {
                let c = self.custom_profile_from_inputs(cx);
                workspace_files::digest(
                    json!([c.command, c.args, c.env_lines])
                        .to_string()
                        .as_bytes(),
                )
            }
            _ => kind.short_label().to_owned(),
        };
        self.agents[owner].local.bind(key)
    }

    fn file_profile(&self) -> PathBuf {
        self.chats_path
            .parent()
            .expect("profile directory")
            .to_owned()
    }
    fn current_chat(&self, owner: TabId, key: Uuid) -> bool {
        !self.shutdown
            && self
                .agents
                .sessions
                .get(&owner)
                .is_some_and(|s| s.local.key == key)
    }

    fn local_issue(&mut self, owner: TabId, text: impl Into<String>, cx: &mut Context<Self>) {
        self.agents[owner].local.problem = Some(text.into());
        cx.notify();
    }
}
