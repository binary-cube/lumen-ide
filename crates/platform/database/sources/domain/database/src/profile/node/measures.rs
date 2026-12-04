//! What a plan node measured: estimates and actuals, I/O and storage, hash and cache stats, memory and spills, workers, WAL, its flags.

use super::*;

/// What the planner expected.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Estimates {
    pub startup_cost: Option<f64>,
    pub total_cost: Option<f64>,
    /// Rows per loop.
    pub rows: Option<f64>,
    /// Bytes a row.
    pub width: Option<f64>,
}

/// What a step really did when it ran (per loop, as the engines give them).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Actuals {
    pub rows: Option<f64>,
    pub loops: Option<f64>,
    pub startup_ms: Option<f64>,
    pub total_ms: Option<f64>,
    /// The plan had it, but it never ran (a branch skipped).
    pub never_executed: bool,
    pub rows_removed_by_filter: Option<f64>,
    pub rows_removed_by_join_filter: Option<f64>,
    pub rows_removed_by_recheck: Option<f64>,
    pub heap_fetches: Option<f64>,
    /// The index's descents (PostgreSQL 18's `Index Searches`).
    pub index_searches: Option<f64>,
    /// A bitmap's exact and lossy heap blocks.
    pub exact_blocks: Option<f64>,
    pub lossy_blocks: Option<f64>,
}

/// I/O, in blocks of [`Io::block_size`] bytes, with its times.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Io {
    pub shared_hit: Option<u64>,
    pub shared_read: Option<u64>,
    pub shared_dirtied: Option<u64>,
    pub shared_written: Option<u64>,
    pub local_hit: Option<u64>,
    pub local_read: Option<u64>,
    pub local_dirtied: Option<u64>,
    pub local_written: Option<u64>,
    pub temp_read: Option<u64>,
    pub temp_written: Option<u64>,
    /// Reading and writing shared blocks (with `track_io_timing`).
    pub read_ms: Option<f64>,
    pub write_ms: Option<f64>,
    pub local_read_ms: Option<f64>,
    pub local_write_ms: Option<f64>,
    pub temp_read_ms: Option<f64>,
    pub temp_write_ms: Option<f64>,
    pub block_size: Option<u32>,
}

impl Io {
    /// Nothing is known.
    pub fn is_empty(&self) -> bool {
        *self == Io { block_size: self.block_size, ..Io::default() }
    }

    /// The sum of two (what each knows; a block size kept).
    pub fn add(&self, other: &Io) -> Io {
        fn n(a: Option<u64>, b: Option<u64>) -> Option<u64> {
            match (a, b) {
                (None, None) => None,
                (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
            }
        }
        fn t(a: Option<f64>, b: Option<f64>) -> Option<f64> {
            match (a, b) {
                (None, None) => None,
                (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
            }
        }
        Io {
            shared_hit: n(self.shared_hit, other.shared_hit),
            shared_read: n(self.shared_read, other.shared_read),
            shared_dirtied: n(self.shared_dirtied, other.shared_dirtied),
            shared_written: n(self.shared_written, other.shared_written),
            local_hit: n(self.local_hit, other.local_hit),
            local_read: n(self.local_read, other.local_read),
            local_dirtied: n(self.local_dirtied, other.local_dirtied),
            local_written: n(self.local_written, other.local_written),
            temp_read: n(self.temp_read, other.temp_read),
            temp_written: n(self.temp_written, other.temp_written),
            read_ms: t(self.read_ms, other.read_ms),
            write_ms: t(self.write_ms, other.write_ms),
            local_read_ms: t(self.local_read_ms, other.local_read_ms),
            local_write_ms: t(self.local_write_ms, other.local_write_ms),
            temp_read_ms: t(self.temp_read_ms, other.temp_read_ms),
            temp_write_ms: t(self.temp_write_ms, other.temp_write_ms),
            block_size: self.block_size.or(other.block_size),
        }
    }

    /// Blocks as bytes (`block_size`, else PostgreSQL's 8 KB).
    pub fn bytes(&self, blocks: u64) -> u64 {
        blocks * u64::from(self.block_size.unwrap_or(8192))
    }
}

/// Where something was kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Storage {
    Memory,
    Disk,
}

impl Storage {
    pub fn id(self) -> &'static str {
        match self {
            Storage::Memory => "memory",
            Storage::Disk => "disk",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.to_ascii_lowercase().as_str() {
            "memory" => Some(Storage::Memory),
            "disk" => Some(Storage::Disk),
            _ => None,
        }
    }
}

/// A hash table's sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HashStats {
    pub buckets: Option<u64>,
    pub original_buckets: Option<u64>,
    pub batches: Option<u64>,
    pub original_batches: Option<u64>,
}

/// A cache's use (PostgreSQL's `Memoize`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CacheStats {
    pub hits: Option<u64>,
    pub misses: Option<u64>,
    pub evictions: Option<u64>,
    pub overflows: Option<u64>,
}

/// Memory a step used.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Memory {
    pub peak_bytes: Option<u64>,
    /// `quicksort`, `top-N heapsort`, `external merge`…
    pub sort_method: Option<String>,
    pub sort_space: Option<(u64, Storage)>,
    pub hash: Option<HashStats>,
    pub cache: Option<CacheStats>,
    /// Where a material, window or CTE kept its rows (PostgreSQL 18).
    pub storage: Option<Storage>,
}

/// What spilled to disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpillKind {
    Sort,
    Hash,
    HashAgg,
    Material,
    Window,
    Cte,
}

impl SpillKind {
    pub const ALL: [SpillKind; 6] = [
        SpillKind::Sort,
        SpillKind::Hash,
        SpillKind::HashAgg,
        SpillKind::Material,
        SpillKind::Window,
        SpillKind::Cte,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SpillKind::Sort => "sort",
            SpillKind::Hash => "hash",
            SpillKind::HashAgg => "hash_agg",
            SpillKind::Material => "material",
            SpillKind::Window => "window",
            SpillKind::Cte => "cte",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }
}

/// A step's work that didn't fit in memory (worked out by the driver from what the engine
/// says).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spill {
    pub kind: SpillKind,
    pub disk_bytes: Option<u64>,
    pub batches: Option<u64>,
}

/// What one parallel worker did.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WorkerStats {
    pub number: u32,
    pub rows: Option<f64>,
    pub loops: Option<f64>,
    pub startup_ms: Option<f64>,
    pub total_ms: Option<f64>,
    pub io: Option<Io>,
    pub extra: Vec<Extra>,
}

/// Parallelism.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parallel {
    pub planned: Option<u32>,
    pub launched: Option<u32>,
    /// It is the parallel form of the step (`Parallel Seq Scan`).
    pub aware: bool,
    pub per_worker: Vec<WorkerStats>,
}

/// The write-ahead log a step wrote (PostgreSQL 13+).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wal {
    pub records: Option<u64>,
    pub full_page_images: Option<u64>,
    pub bytes: Option<u64>,
    pub buffers_full: Option<u64>,
}

/// Marks of a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NodeFlags {
    /// The planner was told not to use it (PostgreSQL 18's `Disabled`, or a cost of 1e10
    /// before).
    pub disabled: bool,
    pub async_capable: bool,
    /// Part of the work: a partial aggregate, a partial scan.
    pub partial: bool,
}
