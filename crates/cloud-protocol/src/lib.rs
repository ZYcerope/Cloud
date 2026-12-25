//! Versioned domain types shared by the desktop and sync service.
//!
//! Tokens, encryption keys and raw file content deliberately do not belong in
//! these wire models. The service stores opaque IDs, manifests, revisions and
//! access-control metadata; file bytes remain client-encrypted objects.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileRecord {
    pub object_id: String,
    pub name: String,
    pub relative_path: String,
    pub size_bytes: u64,
    pub modified_unix_ms: u64,
    pub content_hash: Option<String>,
    pub media_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SyncPhase {
    Idle,
    Scanning,
    Queued,
    Transferring,
    Verifying,
    Paused,
    Conflict,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DevicePlatform {
    Windows,
    Macos,
    Linux,
    Ios,
    Ipados,
    Android,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountProfile {
    pub account_id: String,
    pub display_name: Option<String>,
    pub email_hint: Option<String>,
    pub created_unix_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRecord {
    pub device_id: String,
    pub display_name: String,
    pub platform: DevicePlatform,
    pub created_unix_ms: u64,
    pub last_seen_unix_ms: u64,
    pub revoked_unix_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChunkDescriptor {
    pub index: u32,
    pub plaintext_size: u32,
    pub ciphertext_size: u32,
    pub digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObjectManifest {
    pub object_id: String,
    pub item_id: String,
    pub revision_id: String,
    pub parent_revision_id: Option<String>,
    pub plaintext_size: u64,
    pub chunk_size: u32,
    pub chunks: Vec<ChunkDescriptor>,
    pub encrypted_metadata: Vec<u8>,
    pub key_envelope: Vec<u8>,
    pub created_unix_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileVersion {
    pub revision_id: String,
    pub parent_revision_id: Option<String>,
    pub object_id: String,
    pub size_bytes: u64,
    pub created_unix_ms: u64,
    pub created_by_device: String,
    pub is_conflict_copy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SharePermission {
    Viewer,
    Editor,
    Owner,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShareLink {
    pub share_id: String,
    pub item_id: String,
    pub permission: SharePermission,
    pub created_unix_ms: u64,
    pub expires_unix_ms: Option<u64>,
    pub revoked_unix_ms: Option<u64>,
    pub password_protected: bool,
    pub download_limit: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChangeCursor {
    pub opaque_value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RemoteChange {
    pub cursor: ChangeCursor,
    pub item_id: String,
    pub revision_id: String,
    pub parent_revision_id: Option<String>,
    pub tombstone: bool,
    pub changed_unix_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    pub name: String,
    pub version: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StorageUsage {
    pub used_bytes: u64,
    pub quota_bytes: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_permission_serializes_as_a_stable_wire_value() {
        let encoded = serde_json::to_string(&SharePermission::Viewer).expect("serialize");
        assert_eq!(encoded, "\"viewer\"");
        let decoded: SharePermission =
            serde_json::from_str(&encoded).expect("deserialize");
        assert_eq!(decoded, SharePermission::Viewer);
    }

    #[test]
    fn auth_secrets_are_not_part_of_account_or_device_models() {
        let account = AccountProfile {
            account_id: "account-1".into(),
            display_name: Some("Example".into()),
            email_hint: None,
            created_unix_ms: 1,
        };
        let json = serde_json::to_string(&account).expect("serialize");
        assert!(!json.contains("accessToken"));
        assert!(!json.contains("refreshToken"));
        assert!(!json.contains("password"));
    }
}
