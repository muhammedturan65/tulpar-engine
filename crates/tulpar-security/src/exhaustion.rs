//! Resource and Parser Exhaustion Protection.
//!
//! Provides limits and guard checks against denial-of-service via deeply nested DOM trees,
//! excessive memory allocations, or unbounded stream parsing.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExhaustionError {
    RecursionLimitExceeded {
        current_depth: usize,
        max_depth: usize,
    },
    TokenLimitExceeded {
        current_count: usize,
        max_count: usize,
    },
    PayloadSizeExceeded {
        current_bytes: usize,
        max_bytes: usize,
    },
}

impl fmt::Display for ExhaustionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RecursionLimitExceeded {
                current_depth,
                max_depth,
            } => {
                write!(
                    f,
                    "Recursion depth limit exceeded: {} > max {}",
                    current_depth, max_depth
                )
            }
            Self::TokenLimitExceeded {
                current_count,
                max_count,
            } => {
                write!(
                    f,
                    "Token count limit exceeded: {} > max {}",
                    current_count, max_count
                )
            }
            Self::PayloadSizeExceeded {
                current_bytes,
                max_bytes,
            } => {
                write!(
                    f,
                    "Payload size limit exceeded: {} bytes > max {} bytes",
                    current_bytes, max_bytes
                )
            }
        }
    }
}

impl std::error::Error for ExhaustionError {}

#[derive(Debug, Clone, Copy)]
pub struct ExhaustionLimits {
    pub max_dom_depth: usize,
    pub max_tokens: usize,
    pub max_payload_size_bytes: usize,
}

impl Default for ExhaustionLimits {
    fn default() -> Self {
        Self {
            max_dom_depth: 512,
            max_tokens: 1_000_000,
            max_payload_size_bytes: 16 * 1024 * 1024,
        }
    }
}

impl ExhaustionLimits {
    pub fn check_dom_depth(&self, depth: usize) -> Result<(), ExhaustionError> {
        if depth > self.max_dom_depth {
            Err(ExhaustionError::RecursionLimitExceeded {
                current_depth: depth,
                max_depth: self.max_dom_depth,
            })
        } else {
            Ok(())
        }
    }

    pub fn check_token_count(&self, count: usize) -> Result<(), ExhaustionError> {
        if count > self.max_tokens {
            Err(ExhaustionError::TokenLimitExceeded {
                current_count: count,
                max_count: self.max_tokens,
            })
        } else {
            Ok(())
        }
    }

    pub fn check_payload_size(&self, bytes: usize) -> Result<(), ExhaustionError> {
        if bytes > self.max_payload_size_bytes {
            Err(ExhaustionError::PayloadSizeExceeded {
                current_bytes: bytes,
                max_bytes: self.max_payload_size_bytes,
            })
        } else {
            Ok(())
        }
    }
}
