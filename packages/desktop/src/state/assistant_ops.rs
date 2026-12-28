#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use dioxus::prelude::*;
use orynthia_core::{
    build_rag_prompt, collect_vault_docs, extract_citations, replace_block_raw, retrieve_context,
    send_chat_request, AiConfig, AiProviderConfig, AssistantScope, ChatMessage, DocumentKind,
    VaultInfo, VaultManager, VaultNode,
};
use orynthia_storage::{
    BacklinkRecord, NoteSummary, OutgoingLinkRecord, RecentNoteRecord, SearchHit, TagCount,
    VaultAppConfig, VaultAppearanceConfig, VaultDatabase, VaultEntry, VaultStats,
    VaultWorkspaceData,
};

use crate::i18n::AppLanguage;
use crate::keybindings::KeybindingsConfig;
use super::types::*;
use super::workspace::WorkspaceState;

impl WorkspaceState {
    pub fn active_ai_provider(&self) -> Option<AiProviderConfig> {
        let providers = (self.ai_providers)();
        let active_id = (self.ai_active_provider_id)();
        active_id
            .as_deref()
            .and_then(|id| providers.iter().find(|p| p.id == id).cloned())
            .or_else(|| providers.into_iter().next())
    }

    /// Return the active AI request configuration, if the user has added a provider.
    pub fn active_ai_config(&self) -> Option<AiConfig> {
        self.active_ai_provider().map(|provider| AiConfig {
            provider,
            max_chunks: (self.ai_max_chunks)().clamp(2, 24),
        })
    }

    pub fn set_ai_providers(&mut self, providers: Vec<AiProviderConfig>) {
        if let Ok(json) = serde_json::to_string(&providers) {
            self.save_app_setting("ai_providers", &json);
        }
        let current_active = (self.ai_active_provider_id)();
        let valid_active = current_active
            .filter(|id| providers.iter().any(|p| p.id == *id))
            .or_else(|| providers.first().map(|p| p.id.clone()));
        self.ai_providers.set(providers);
        self.set_active_ai_provider(valid_active);
    }

    pub fn set_active_ai_provider(&mut self, id: Option<String>) {
        self.save_app_setting("ai_active_provider_id", id.as_deref().unwrap_or(""));
        self.ai_active_provider_id.set(id);
    }

    pub fn set_ai_max_chunks(&mut self, chunks: usize) {
        let clamped = chunks.clamp(2, 24);
        self.ai_max_chunks.set(clamped);
        self.save_app_setting("ai_max_chunks", &clamped.to_string());
    }

    /// Interrupt any in-flight AI assistant request immediately.
    pub fn stop_assistant(&mut self) {
        let next_id = (self.assistant_request_id)().wrapping_add(1);
        self.assistant_request_id.set(next_id);
        if let Some(notify) = self.assistant_cancel.write().take() {
            notify.notify_waiters();
        }
        self.assistant_loading.set(false);
    }

    pub fn clear_assistant_chat(&mut self) {
        self.stop_assistant();
        self.assistant_messages.set(Vec::new());
        self.assistant_error.set(None);
    }

    /// Ask the AI assistant a question, using RAG over the current vault scope when a vault is open.
    pub fn ask_assistant(&mut self, raw_prompt: String) {
        let prompt = raw_prompt.trim().to_string();
        if prompt.is_empty() || (self.assistant_loading)() {
            return;
        }
        let vault_opt = (self.vault)();
        let Some(config) = self.active_ai_config() else {
            self.assistant_error.set(Some(
                "No AI provider configured yet. Add one in Settings → AI Assistant.".to_string(),
            ));
            return;
        };
        if let Some(problem) = config.provider.validation_error() {
            self.assistant_error.set(Some(problem));
            return;
        }

        let scope = (self.assistant_scope)();
        let tree = (self.vault_tree)();
        let active_path = (self.active_note_path)();
        let active_content = (self.active_note_content)();
        let db = (self.db)();

        let mut tags_by_path: HashMap<PathBuf, Vec<String>> = HashMap::new();
        let mut links_by_path: HashMap<PathBuf, Vec<String>> = HashMap::new();
        if let Some(ref database) = db {
            if let Ok(notes) = database.list_notes() {
                for note in notes {
                    if let Ok(tags) = database.tags_for(&note.file_path) {
                        if !tags.is_empty() {
                            tags_by_path.insert(note.file_path.clone(), tags);
                        }
                    }
                    if let Ok(links) = database.outgoing_links_for(&note.file_path) {
                        if !links.is_empty() {
                            let targets = links.into_iter().map(|l| l.target_text).collect();
                            links_by_path.insert(note.file_path, targets);
                        }
                    }
                }
            }
        }

        self.assistant_draft.set(String::new());
        self.assistant_error.set(None);
        self.assistant_loading.set(true);

        let req_id = (self.assistant_request_id)().wrapping_add(1);
        self.assistant_request_id.set(req_id);
        let cancel_notify = std::sync::Arc::new(tokio::sync::Notify::new());
        if let Some(prev) = self.assistant_cancel.write().replace(cancel_notify.clone()) {
            prev.notify_waiters();
        }

        let mut history = (self.assistant_messages)();
        history.push(ChatMessage::user(prompt.clone()));
        if history.len() > 60 {
            let excess = history.len() - 60;
            history.drain(0..excess);
        }
        self.assistant_messages.set(history.clone());

        let mut messages_sig = self.assistant_messages;
        let mut loading_sig = self.assistant_loading;
        let mut error_sig = self.assistant_error;
        let req_id_sig = self.assistant_request_id;
        let mut cancel_sig = self.assistant_cancel;

        spawn(async move {
            let (vault_name, docs) = if let Some(vault) = vault_opt {
                let name = vault.name.clone();
                let docs = tokio::task::spawn_blocking(move || {
                    collect_vault_docs(
                        &vault.root_path,
                        &tree,
                        active_path.as_deref(),
                        &active_content,
                        scope,
                        &tags_by_path,
                        &links_by_path,
                    )
                })
                .await
                .unwrap_or_default();
                (name, docs)
            } else {
                ("Workspace".to_string(), Vec::new())
            };

            if req_id_sig() != req_id {
                return;
            }

            let total_docs = docs.len();
            let (chunks, fallback_citations) = retrieve_context(&docs, &prompt, config.max_chunks);
            let system_prompt = build_rag_prompt(&vault_name, scope, total_docs, &chunks);
            let effective_model = config.provider.effective_model().to_string();
            let provider_name = config.provider.display_name().to_string();

            tokio::select! {
                _ = cancel_notify.notified() => {
                    return;
                }
                result = send_chat_request(&config, &system_prompt, &history) => {
                    if req_id_sig() != req_id {
                        return;
                    }
                    match result {
                        Ok(answer) => {
                            let citations = extract_citations(&answer, &fallback_citations);
                            messages_sig.write().push(ChatMessage::assistant(
                                answer,
                                citations,
                                provider_name,
                                effective_model,
                            ));
                        }
                        Err(err) => {
                            error_sig.set(Some(err.to_string()));
                        }
                    }
                    cancel_sig.set(None);
                    loading_sig.set(false);
                }
            }
        });
    }

    /// Save an assistant answer as a new Markdown note inside the active vault.
    pub fn save_assistant_reply_as_note(&mut self, content: String) {
        let Some(info) = (self.vault)() else {
            return;
        };
        let (y, m, d) = current_utc_ymd();
        let base_title = format!("AI Summary {y:04}-{m:02}-{d:02}");
        let folder = {
            let raw = (self.new_note_folder)().trim().to_string();
            if raw.is_empty() {
                None
            } else {
                Some(PathBuf::from(raw))
            }
        };

        let mut candidate = base_title.clone();
        let mut counter = 2usize;
        let rel_path = loop {
            match VaultManager::create_note(&info.root_path, folder.as_deref(), &candidate) {
                Ok(p) => break Some(p),
                Err(_) if counter <= 50 => {
                    candidate = format!("{base_title} {counter}");
                    counter += 1;
                }
                Err(err) => {
                    self.notify(format!("Could not save note: {err}"));
                    break None;
                }
            }
        };

        if let Some(rel) = rel_path {
            let full_content = format!("# {candidate}\n\n{content}\n");
            let _ = VaultManager::save_note(&info.root_path, &rel, &full_content);
            if let Some(database) = (self.db)() {
                let _ = database.rebuild_index(&info.root_path);
                self.vault_stats.set(database.stats().unwrap_or_default());
            }
            self.refresh_tree();
            self.open_note(rel);
            self.notify(format!("Saved reply as {candidate}"));
        }
    }
}