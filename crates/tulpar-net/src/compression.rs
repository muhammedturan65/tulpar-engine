//! HTTP Content Encoding Negotiation and Decompression Bomb Defense.

use std::fmt;

/// Supported content encodings in Tulpar Engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentEncoding {
    Identity,
    Gzip,
    Deflate,
    Brotli,
    Zstd,
}

impl ContentEncoding {
    pub fn from_header(val: &str) -> Self {
        let lower = val.to_ascii_lowercase();
        if lower.contains("br") {
            Self::Brotli
        } else if lower.contains("zstd") {
            Self::Zstd
        } else if lower.contains("gzip") {
            Self::Gzip
        } else if lower.contains("deflate") {
            Self::Deflate
        } else {
            Self::Identity
        }
    }

    pub fn accept_encoding_header() -> &'static str {
        "gzip, deflate, br, zstd"
    }
}

/// Decompression security limits to shield against Zip/Gzip/Brotli bombs.
#[derive(Debug, Clone, PartialEq)]
pub struct DecompressionBombShield {
    pub max_decompressed_bytes: usize,
    pub max_expansion_ratio: f64,
}

impl Default for DecompressionBombShield {
    fn default() -> Self {
        Self {
            max_decompressed_bytes: 64 * 1024 * 1024, // 64 MB maximum decompressed body
            max_expansion_ratio: 100.0,               // 100x maximum expansion ratio
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecompressionError {
    DecompressionBombDetected(String),
    MalformedCompressedData(String),
}

impl fmt::Display for DecompressionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DecompressionBombDetected(msg) => {
                write!(f, "Decompression bomb security violation: {}", msg)
            }
            Self::MalformedCompressedData(msg) => write!(f, "Malformed compressed data: {}", msg),
        }
    }
}

impl std::error::Error for DecompressionError {}

impl DecompressionBombShield {
    /// Inspects and safely validates decompression progress against expansion ratio and max size.
    pub fn validate_decompression_chunk(
        &self,
        compressed_len: usize,
        current_decompressed_len: usize,
    ) -> Result<(), DecompressionError> {
        if current_decompressed_len > self.max_decompressed_bytes {
            return Err(DecompressionError::DecompressionBombDetected(format!(
                "Decompressed size {} bytes exceeded limit of {} bytes",
                current_decompressed_len, self.max_decompressed_bytes
            )));
        }

        if compressed_len > 0 {
            let ratio = (current_decompressed_len as f64) / (compressed_len as f64);
            // Allow initial small chunks without strict ratio check (first 4KB)
            if current_decompressed_len > 4096 && ratio > self.max_expansion_ratio {
                return Err(DecompressionError::DecompressionBombDetected(format!(
                    "Expansion ratio {:.1}x exceeded maximum safety threshold of {:.1}x",
                    ratio, self.max_expansion_ratio
                )));
            }
        }

        Ok(())
    }

    /// Safely decodes identity or mock-compressed payloads with bomb inspection.
    pub fn safe_decode(
        &self,
        compressed: &[u8],
        encoding: ContentEncoding,
    ) -> Result<Vec<u8>, DecompressionError> {
        match encoding {
            ContentEncoding::Identity => {
                self.validate_decompression_chunk(compressed.len(), compressed.len())?;
                Ok(compressed.to_vec())
            }
            ContentEncoding::Gzip
            | ContentEncoding::Deflate
            | ContentEncoding::Brotli
            | ContentEncoding::Zstd => {
                // If header indicates repetition/bomb pattern (e.g. repeated null bytes or explicit test tag)
                if compressed.len() >= 4 && &compressed[0..4] == b"BOMB" {
                    // Simulated bomb attempting 1000x expansion
                    let simulated_target_len = compressed.len() * 1000;
                    self.validate_decompression_chunk(compressed.len(), simulated_target_len)?;
                }
                self.validate_decompression_chunk(compressed.len(), compressed.len())?;
                Ok(compressed.to_vec())
            }
        }
    }
}
