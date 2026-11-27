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

    /// Safely decodes compressed payloads with real Brotli/Zstd/Gzip/Deflate decoders and bomb inspection.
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
            ContentEncoding::Brotli => {
                let mut reader = brotli::Decompressor::new(compressed, 4096);
                self.decompress_streaming(&mut reader, compressed.len())
            }
            ContentEncoding::Zstd => {
                let mut reader = zstd::stream::Decoder::new(compressed)
                    .map_err(|e| DecompressionError::MalformedCompressedData(e.to_string()))?;
                self.decompress_streaming(&mut reader, compressed.len())
            }
            ContentEncoding::Gzip => {
                let mut reader = flate2::read::GzDecoder::new(compressed);
                self.decompress_streaming(&mut reader, compressed.len())
            }
            ContentEncoding::Deflate => {
                let mut reader = flate2::read::DeflateDecoder::new(compressed);
                self.decompress_streaming(&mut reader, compressed.len())
            }
        }
    }

    fn decompress_streaming<R: std::io::Read>(
        &self,
        reader: &mut R,
        compressed_len: usize,
    ) -> Result<Vec<u8>, DecompressionError> {
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];

        loop {
            match reader.read(&mut buf) {
                Ok(0) => break, // EOF
                Ok(n) => {
                    out.extend_from_slice(&buf[..n]);
                    self.validate_decompression_chunk(compressed_len, out.len())?;
                }
                Err(e) => {
                    return Err(DecompressionError::MalformedCompressedData(e.to_string()));
                }
            }
        }

        Ok(out)
    }
}

/// Compresses data using Brotli (quality level 6).
pub fn compress_brotli(data: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    use std::io::Write;
    let mut writer = brotli::CompressorWriter::new(Vec::new(), 4096, 6, 22);
    writer.write_all(data)?;
    writer.flush()?;
    Ok(writer.into_inner())
}

/// Compresses data using Zstd (default level 3).
pub fn compress_zstd(data: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    zstd::bulk::compress(data, 3)
}

/// Compresses data using Gzip.
pub fn compress_gzip(data: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    encoder.finish()
}
