//! A store with the behaviour of the `MockStore` for records, but with records found by
//! path key in constant time; everything else is the `MockStore`.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Mutex;

use kb_core::mock::MockStore;
use kb_core::*;

#[derive(Default)]
struct Records {
    by_id: HashMap<DocumentId, (String, DocumentRecord)>,
    by_key: BTreeMap<String, DocumentId>,
}

/// Records like the `MockStore` (one record per path key, `InvalidInput` for a second
/// one; deleting a record deletes its content), indexed by path key.
#[derive(Default)]
pub struct FastStore {
    records: Mutex<Records>,
    inner: MockStore,
}

#[async_trait]
impl Store for FastStore {
    async fn upsert_document(&self, record: &DocumentRecord) -> Result<()> {
        let key = path_key(&record.path)?;
        let mut records = self.records.lock().unwrap();
        if let Some(holder) = records.by_key.get(&key)
            && *holder != record.id
        {
            return Err(Error::InvalidInput(format!(
                "record {} has the path {}, which record {holder} already has (one record per file)",
                record.id,
                record.path.display()
            )));
        }
        if let Some((old, _)) = records.by_id.get(&record.id).cloned() {
            records.by_key.remove(&old);
        }
        records.by_key.insert(key.clone(), record.id.clone());
        records
            .by_id
            .insert(record.id.clone(), (key, record.clone()));
        Ok(())
    }

    async fn document(&self, id: &DocumentId) -> Result<Option<DocumentRecord>> {
        Ok(self
            .records
            .lock()
            .unwrap()
            .by_id
            .get(id)
            .map(|(_, r)| r.clone()))
    }

    async fn document_by_path(&self, path: &Path) -> Result<Option<DocumentRecord>> {
        let key = path_key(path)?;
        let records = self.records.lock().unwrap();
        Ok(records
            .by_key
            .get(&key)
            .and_then(|id| records.by_id.get(id))
            .map(|(_, r)| r.clone()))
    }

    async fn documents(&self) -> Result<Vec<DocumentRecord>> {
        let records = self.records.lock().unwrap();
        Ok(records
            .by_key
            .values()
            .filter_map(|id| records.by_id.get(id))
            .map(|(_, r)| r.clone())
            .collect())
    }

    async fn delete_document(&self, id: &DocumentId) -> Result<()> {
        {
            let mut records = self.records.lock().unwrap();
            if let Some((key, _)) = records.by_id.remove(id) {
                records.by_key.remove(&key);
            }
        }
        self.inner.delete_document(id).await
    }

    async fn save_content(&self, document: &Document) -> Result<()> {
        self.inner.save_content(document).await
    }

    async fn content(&self, id: &DocumentId) -> Result<Option<Document>> {
        self.inner.content(id).await
    }

    async fn save_chat(&self, chat: &Chat) -> Result<()> {
        self.inner.save_chat(chat).await
    }

    async fn chat(&self, id: &ChatId) -> Result<Option<Chat>> {
        self.inner.chat(id).await
    }

    async fn chats(&self) -> Result<Vec<ChatSummary>> {
        self.inner.chats().await
    }

    async fn delete_chat(&self, id: &ChatId) -> Result<()> {
        self.inner.delete_chat(id).await
    }

    async fn settings(&self) -> Result<Settings> {
        self.inner.settings().await
    }

    async fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.inner.save_settings(settings).await
    }

    async fn update_settings(&self, update: SettingsUpdate) -> Result<Settings> {
        self.inner.update_settings(update).await
    }
}
