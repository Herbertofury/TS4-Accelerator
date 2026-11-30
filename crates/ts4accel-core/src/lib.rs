pub mod atomic;
pub mod change_journal;
pub mod dbpf;
mod file_identity;
mod identity;
pub mod manifest;
mod prewarm;
pub mod resource_cfg;
pub mod safety;
pub mod scanner;
pub mod shard;
pub mod snapshot;
pub mod workspace;
mod workspace_lock;

pub use change_journal::{
    commit_journal_fence, refresh_journal_checkpoint, try_reuse_manifest_from_journal,
    verify_journal_fence, JournalCheckpointReport, JournalFence, JournalFenceResult,
    JournalWarmReuse,
};
pub use dbpf::{DbpfHeader, DbpfPackage, ResourceEntry, ResourceKey};
pub use manifest::{ManifestDb, ManifestUpdateStats, WarmManifestSummary};
pub use resource_cfg::{LoadRule, ResourceConfig};
pub use safety::SafetyPolicy;
pub use scanner::{
    inventory_from_report, scan_package_inventory, scan_packages,
    verify_inventory_metadata_unchanged, verify_source_metadata_unchanged, PackageInventory,
    PackageInventoryRecord, PackageRecord, ScanOptions, ScanReport,
};
pub use shard::{
    build_shadow, build_shadow_with_source_check, load_sealed_shadow, BuildOptions, BuildReport,
    LoadOrderProof, ShardPlan,
};
pub use snapshot::{
    compile_resource_snapshot, compile_resource_snapshot_with_source_check,
    compute_manifest_identity, load_active_resource_snapshot,
    load_active_resource_snapshot_expected, validate_snapshot, CompiledSnapshotReport,
    SnapshotValidation,
};
pub use workspace::Workspace;
pub use workspace_lock::WorkspaceLock;

pub use prewarm::{prewarm_package_indexes, PrewarmReport};
