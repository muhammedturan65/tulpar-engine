//! CSS Grid Level 2: Subgrid Track Inheritance and Resolution.
//!
//! Subgrid allows a grid item that is also a grid container to inherit
//! the track sizing and line names from its parent grid.

use tulpar_style::GridTrack;

pub struct SubgridResolver;

impl SubgridResolver {
    /// Determines whether the given tracks specification indicates a subgrid.
    pub fn is_subgrid(tracks: &[GridTrack]) -> bool {
        tracks.iter().any(|t| matches!(t, GridTrack::Subgrid))
    }

    /// Resolves subgrid track sizes by slicing the parent grid's resolved track sizes
    /// according to the item's spanned grid lines (1-based indices).
    pub fn inherit_tracks(
        parent_track_sizes: &[f32],
        span_start_1based: i32,
        span_end_1based: i32,
    ) -> Vec<f32> {
        if parent_track_sizes.is_empty() {
            return Vec::new();
        }

        let start_idx = (span_start_1based - 1).max(0) as usize;
        let end_idx = (span_end_1based - 1).max(start_idx as i32) as usize;

        if start_idx >= parent_track_sizes.len() {
            return vec![parent_track_sizes.last().copied().unwrap_or(0.0)];
        }

        let slice_end = end_idx.min(parent_track_sizes.len());
        if start_idx < slice_end {
            parent_track_sizes[start_idx..slice_end].to_vec()
        } else {
            vec![parent_track_sizes[start_idx]]
        }
    }
}
