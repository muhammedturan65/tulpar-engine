//! Fuzzing corpus manager, mutation engine, and crash deduplication.

use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct CorpusEntry {
    pub id: usize,
    pub payload: Vec<u8>,
    pub coverage_hash: u64,
    pub energy: u32,
}

#[derive(Debug, Clone)]
pub struct CrashReport {
    pub fingerprint: String,
    pub target_name: String,
    pub payload: Vec<u8>,
    pub error_message: String,
    pub minimized: bool,
}

pub struct CrashDeduplicator {
    seen_fingerprints: HashSet<String>,
    pub reports: Vec<CrashReport>,
}

impl Default for CrashDeduplicator {
    fn default() -> Self {
        Self::new()
    }
}

impl CrashDeduplicator {
    pub fn new() -> Self {
        Self {
            seen_fingerprints: HashSet::new(),
            reports: Vec::new(),
        }
    }

    /// Records a crash. Returns true if this is a newly discovered unique crash fingerprint.
    pub fn record_crash(&mut self, target_name: &str, payload: &[u8], error_message: &str) -> bool {
        // Fingerprint derived from target and error message prefix/location
        let fingerprint = format!(
            "{}:{}",
            target_name,
            error_message.lines().next().unwrap_or("crash")
        );

        if self.seen_fingerprints.insert(fingerprint.clone()) {
            self.reports.push(CrashReport {
                fingerprint,
                target_name: target_name.to_string(),
                payload: payload.to_vec(),
                error_message: error_message.to_string(),
                minimized: false,
            });
            true
        } else {
            false
        }
    }

    pub fn unique_crashes_count(&self) -> usize {
        self.reports.len()
    }
}

pub struct CorpusManager {
    entries: Vec<CorpusEntry>,
    next_id: usize,
    seen_hashes: HashSet<u64>,
}

impl Default for CorpusManager {
    fn default() -> Self {
        Self::new()
    }
}

impl CorpusManager {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 1,
            seen_hashes: HashSet::new(),
        }
    }

    /// Adds an initial or discovered seed payload.
    pub fn add_entry(&mut self, payload: Vec<u8>, coverage_hash: u64) -> bool {
        if self.seen_hashes.insert(coverage_hash) {
            self.entries.push(CorpusEntry {
                id: self.next_id,
                payload,
                coverage_hash,
                energy: 10,
            });
            self.next_id += 1;
            true
        } else {
            false
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Mutates an existing payload using deterministic bit-flips, byte-replacements, and truncations.
    pub fn mutate(&self, payload: &[u8], step: usize) -> Vec<u8> {
        if payload.is_empty() {
            return vec![b'<'; 4];
        }

        let mut mutated = payload.to_vec();
        let idx = step % mutated.len();

        match step % 4 {
            0 => {
                // Bit flip
                mutated[idx] ^= 1 << (step % 8);
            }
            1 => {
                // Byte replacement with interesting values
                let interesting: [u8; 8] = [0x00, 0xFF, 0x7F, 0x80, b'<', b'>', b'"', b'\\'];
                mutated[idx] = interesting[step % interesting.len()];
            }
            2 => {
                // Truncation
                if mutated.len() > 1 {
                    mutated.truncate(idx.max(1));
                }
            }
            _ => {
                // Insertion
                mutated.insert(idx, b'X');
            }
        }

        mutated
    }

    /// Minimizes a crashing payload by progressively slicing away non-essential byte chunks.
    pub fn minimize_payload<F>(&self, payload: &[u8], mut reproduces_crash: F) -> Vec<u8>
    where
        F: FnMut(&[u8]) -> bool,
    {
        if payload.is_empty() || !reproduces_crash(payload) {
            return payload.to_vec();
        }

        let mut current = payload.to_vec();
        let mut chunk_size = current.len() / 2;

        while chunk_size > 0 {
            let mut i = 0;
            while i + chunk_size <= current.len() {
                let mut candidate = current.clone();
                candidate.drain(i..i + chunk_size);
                if reproduces_crash(&candidate) {
                    current = candidate;
                } else {
                    i += chunk_size;
                }
            }
            chunk_size /= 2;
        }

        current
    }
}
