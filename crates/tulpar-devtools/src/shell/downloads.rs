//! Download manager and safe download security policy.
//! Conforms to M021:
//! - MIME type verification against file extension.
//! - Dangerous executable extension detection (.exe, .bat, .ps1, .scr, .sh, .msi).
//! - Explicit user consent requirement on potentially hazardous downloads.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadState {
    InProgress,
    Paused,
    Completed,
    Cancelled,
    BlockedDanger,
    PendingUserConsent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: u64,
    pub url: String,
    pub filename: String,
    pub mime_type: String,
    pub total_bytes: Option<u64>,
    pub received_bytes: u64,
    pub state: DownloadState,
    pub is_danger: bool,
}

pub struct SafeDownloadPolicy;

impl SafeDownloadPolicy {
    const DANGEROUS_EXTENSIONS: &'static [&'static str] = &[
        ".exe", ".bat", ".cmd", ".ps1", ".vbs", ".scr", ".msi", ".sh", ".dll",
    ];

    /// Checks whether a download target has a high-risk executable file extension.
    pub fn is_potentially_hazardous(filename: &str) -> bool {
        let lower = filename.to_lowercase();
        Self::DANGEROUS_EXTENSIONS
            .iter()
            .any(|&ext| lower.ends_with(ext))
    }

    /// Verifies MIME type consistency against extension.
    pub fn verify_mime_consistency(filename: &str, mime: &str) -> bool {
        let lower_fn = filename.to_lowercase();
        let lower_mime = mime.to_lowercase();

        if (lower_fn.ends_with(".png") && !lower_mime.contains("image/png"))
            || (lower_fn.ends_with(".jpg") && !lower_mime.contains("image/jpeg"))
            || (lower_fn.ends_with(".pdf") && !lower_mime.contains("application/pdf"))
        {
            // Extension and MIME contradict each other -> suspicious
            return false;
        }

        true
    }
}

pub struct DownloadManager {
    next_id: u64,
    downloads: Vec<DownloadItem>,
}

impl Default for DownloadManager {
    fn default() -> Self {
        Self::new()
    }
}

impl DownloadManager {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            downloads: Vec::new(),
        }
    }

    /// Initiates a new download, applying safe download policies.
    pub fn start_download(
        &mut self,
        url: impl Into<String>,
        filename: impl Into<String>,
        mime_type: impl Into<String>,
        total_bytes: Option<u64>,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let fn_str = filename.into();
        let mime_str = mime_type.into();

        let is_danger = SafeDownloadPolicy::is_potentially_hazardous(&fn_str);
        let state = if is_danger {
            DownloadState::PendingUserConsent
        } else {
            DownloadState::InProgress
        };

        self.downloads.push(DownloadItem {
            id,
            url: url.into(),
            filename: fn_str,
            mime_type: mime_str,
            total_bytes,
            received_bytes: 0,
            state,
            is_danger,
        });

        id
    }

    /// User confirms downloading a dangerous/executable file.
    pub fn confirm_hazard_download(&mut self, id: u64) -> bool {
        if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
            if item.state == DownloadState::PendingUserConsent {
                item.state = DownloadState::InProgress;
                return true;
            }
        }
        false
    }

    /// Updates received byte progress for a download.
    pub fn update_progress(&mut self, id: u64, bytes: u64) {
        if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
            if item.state == DownloadState::InProgress {
                item.received_bytes += bytes;
                if let Some(total) = item.total_bytes {
                    if item.received_bytes >= total {
                        item.state = DownloadState::Completed;
                    }
                }
            }
        }
    }

    /// Cancels or aborts an active download.
    pub fn cancel_download(&mut self, id: u64) {
        if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
            item.state = DownloadState::Cancelled;
        }
    }

    pub fn get_download(&self, id: u64) -> Option<&DownloadItem> {
        self.downloads.iter().find(|d| d.id == id)
    }

    pub fn active_downloads_count(&self) -> usize {
        self.downloads
            .iter()
            .filter(|d| {
                d.state == DownloadState::InProgress || d.state == DownloadState::PendingUserConsent
            })
            .count()
    }
}
