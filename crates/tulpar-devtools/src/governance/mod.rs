//! Release Engineering, Governance, SBOM, and API Lifecycle Subsystem (M024).

pub mod api_lifecycle;
pub mod provenance;
pub mod release_ring;
pub mod sbom;

pub use api_lifecycle::{ApiCatalogEntry, ApiLifecyclePolicy, ApiStabilityTier};
pub use provenance::{BuildProvenanceAttestation, ProvenanceVerifier};
pub use release_ring::{
    EmergencyHotfixDescriptor, ReleaseRing, ReleaseRingManager, SignedReleaseManifest,
};
pub use sbom::{SbomComponent, SbomDocument, SbomGenerator};
