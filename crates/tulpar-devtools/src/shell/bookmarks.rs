//! Bookmarks manager with folders, tags, and search.
//! Conforms to M021 browser shell requirements.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub folder_id: Option<u64>,
    pub tags: Vec<String>,
    pub added_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookmarkFolder {
    pub id: u64,
    pub name: String,
    pub parent_id: Option<u64>,
}

pub struct BookmarksManager {
    next_id: u64,
    bookmarks: Vec<Bookmark>,
    folders: Vec<BookmarkFolder>,
}

impl Default for BookmarksManager {
    fn default() -> Self {
        Self::new()
    }
}

impl BookmarksManager {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            bookmarks: Vec::new(),
            folders: vec![
                BookmarkFolder {
                    id: 1,
                    name: "Bookmarks Bar".to_string(),
                    parent_id: None,
                },
                BookmarkFolder {
                    id: 2,
                    name: "Other Bookmarks".to_string(),
                    parent_id: None,
                },
            ],
        }
    }

    /// Adds a new bookmark into the designated folder.
    pub fn add_bookmark(
        &mut self,
        title: impl Into<String>,
        url: impl Into<String>,
        folder_id: Option<u64>,
        tags: Vec<String>,
        timestamp: u64,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.bookmarks.push(Bookmark {
            id,
            title: title.into(),
            url: url.into(),
            folder_id,
            tags,
            added_at: timestamp,
        });
        id
    }

    /// Removes a bookmark by its ID.
    pub fn remove_bookmark(&mut self, id: u64) -> bool {
        let initial_len = self.bookmarks.len();
        self.bookmarks.retain(|b| b.id != id);
        self.bookmarks.len() < initial_len
    }

    /// Searches bookmarks by title, URL or tags.
    pub fn search(&self, query: &str) -> Vec<&Bookmark> {
        let q = query.to_lowercase();
        self.bookmarks
            .iter()
            .filter(|b| {
                b.title.to_lowercase().contains(&q)
                    || b.url.to_lowercase().contains(&q)
                    || b.tags.iter().any(|t| t.to_lowercase().contains(&q))
            })
            .collect()
    }

    pub fn total_count(&self) -> usize {
        self.bookmarks.len()
    }

    pub fn folders(&self) -> &[BookmarkFolder] {
        &self.folders
    }
}
