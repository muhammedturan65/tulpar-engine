//! Tulpar Engine DevTools, Chrome DevTools Protocol (CDP), UI Shell, Conformance, Standards, Extensions & Product (M023).
//!
//! Subsystems:
//! - `shell`: WindowManager, TabStrip, Omnibox, Bookmarks, History, Downloads, Profiles, Passwords, Update, Recovery.
//! - `cdp`: JSON-RPC transport, live WebSocket transport, Tracing, DOM/CSS edit, Network redaction.
//! - `conformance`: WPT runner, Test262 harness, and Top-1000 crawler triage.
//! - `compat`: Standards capability matrix, WPT triage dashboard, interop bug tracker, quirks & vendor prefixes.
//! - `extensions`: Manifest V3 engine, declarativeNetRequest rules, service worker lifecycle, and package trust.
//! - `product`: Data cleaning lifecycle, import/export, keyboard shortcuts, themes, and sync policy.
//! - `fuzzing`: Continuous fuzzing engine, corpus mutation, and crash deduplication.
//! - `performance`: Statistical percentiles, regression budgets, tab discarding, memory pressure, and hardware tiers.
//! - `reliability`: Crash-free session metrics, hung renderer watchdog, OOM prevention, and stability soak harness.
//! - `governance`: Software Bill of Materials (SBOM), build provenance, release rings, and API lifecycle.

pub mod automation;
pub mod cdp;
pub mod compat;
pub mod conformance;
pub mod extensions;
pub mod fuzzing;
pub mod governance;
pub mod performance;
pub mod product;
pub mod reliability;
pub mod shell;

pub use automation::{
    WebDriverBiDiMessage, WebDriverBiDiRequest, WebDriverClassicCommand, WebDriverClassicResponse,
    WebDriverEngine, WebDriverSession,
};
pub use cdp::{
    CdpDispatcher, CdpError, CdpEvent, CdpRequest, CdpResponse, CdpSession, CdpSessionManager,
    CdpWebSocketConnection, ChromeTraceEvent, LiveDevToolsServer, PerformanceTracer,
    WebSocketConnectionState, CDP_PRODUCT_NAME, CDP_PROTOCOL_VERSION,
};
pub use compat::{
    ArtifactBundle, DocumentCompatMode, InteropBugEntry, InteropBugTracker, QuirksEngine,
    RealWorldCompatibilityHarness, RepresentativeCategory, SpecCapabilityEntry, StandardDomain,
    StandardsBody, StandardsCapabilityMatrix, StandardsChangeMonitor, StandardsDeltaEntry,
    SupportStatus, TestEnvironmentConfig, TriageCategory, TriagePriority, VendorPrefixResolver,
    WptTriageDashboard, WptTriageItem,
};
pub use conformance::{
    FlakyQuarantineEntry, SiteCategory, SiteCrawlResult, SiteFailureReason, Test262Outcome,
    Test262Record, Test262Runner, Test262Suite, TopSitesCrawlerPolicy, TopSitesHarness, WptHarness,
    WptOutcome, WptRegressionReport, WptRunMode, WptTestRecord,
};
pub use extensions::{
    DeclarativeNetRequestEngine, DnrAction, DnrActionType, DnrCondition, DnrRule,
    ExtensionServiceWorker, ExtensionTrustModel, PackageSignatureVerifier, RevocationBlocklist,
    ServiceWorkerEvent, ServiceWorkerLifecycle, ServiceWorkerState, SignedPackageManifest,
};
pub use fuzzing::{
    CorpusEntry, CorpusManager, CrashDeduplicator, CrashReport, FuzzEngine, FuzzTargetKind,
    FuzzTargetMetrics,
};
pub use governance::{
    ApiCatalogEntry, ApiLifecyclePolicy, ApiStabilityTier, BuildProvenanceAttestation,
    EmergencyHotfixDescriptor, ProvenanceVerifier, ReleaseRing, ReleaseRingManager, SbomComponent,
    SbomDocument, SbomGenerator, SignedReleaseManifest,
};
pub use performance::{
    BudgetEvaluationResult, CacheComparisonMetrics, DiscardCandidate, HardwareMatrixNormalizer,
    HardwareProfile, HardwareTier, MemoryPressureLevel, PercentileMetrics, PerformanceBudget,
    PerformanceBudgetEvaluator, ProcessPriority, ProcessPriorityScheduler, TabDiscardState,
    TabDiscarder,
};
pub use product::{
    ActionCommand, BrowsingDataCategory, BrowsingDataCleaner, ClearDataOptions, DataExportImport,
    KeyboardShortcutManager, LocalizationDictionary, SyncDecision, SyncPolicyManager, SyncState,
    ThemeMode, ThemeSettings, TimeRange,
};
pub use reliability::{
    HungRendererWatchdog, MemoryFootprintSnapshot, OomMitigationAction, OomPreventionManager,
    PrivacySafeCrashMetrics, ProcessHealthState, ProcessHeartbeatEntry, SoakIterationSnapshot,
    SoakTestReport, StabilitySoakHarness,
};
pub use shell::{
    AccessibilitySupportMatrix, AxNode, AxRole, AxState, AxTree, Bookmark, BookmarkFolder,
    BookmarksManager, BrowserWindow, ButtonType, CertificateDetails, ContentScriptEntry,
    DownloadItem, DownloadManager, DownloadState, EncryptedCredential, Extension, ExtensionManager,
    ExtensionManifestV3, ExtensionState, FormControl, FormControlType, FormManager,
    HeadlessPlatformWindow, HistoryEntry, HistoryManager, ImeState, IncognitoSession, InputEvent,
    InputRouter, LinuxAtSpiBridge, MacOsAccessibilityBridge, NavigationEntry, Omnibox,
    OmniboxAction, PartitionSlot, PasswordManager, PermissionState, PermissionType,
    PermissionsManager, PlatformAccessibilityBridge, PlatformWindow, ProfileManager,
    SafeDownloadPolicy, SessionRecoveryManager, SessionSnapshot, Tab, TabCheckpoint, TabId,
    TabNavigationHistory, TabStrip, TextInputType, UiShell, UpdateManager, UpdateManifest,
    UserProfile, WindowId, WindowManager, WindowState, WindowsUiaBridge,
};
