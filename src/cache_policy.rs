use std::time::{Duration, Instant};

const MIB: u64 = 1024 * 1024;
#[cfg(test)]
const GIB: u64 = 1024 * MIB;
const MEMORY_REFRESH_INTERVAL: Duration = Duration::from_secs(2);
const BUDGET_REFRESH_INTERVAL: Duration = Duration::from_secs(1);
const MIN_CACHE_BYTES: u64 = 2 * MIB;
const MAX_CACHE_BYTES: u64 = 18 * MIB;
const MAX_MEMORY_ALLOWANCE: u64 = 12 * MIB;
const MIN_MASK_BYTES: u64 = MIB / 2;
const MAX_MASK_BYTES: u64 = 6 * MIB;
const MEMORY_RESERVE_MIN: u64 = 512 * MIB;
const CPU_PRESSURE_REFERENCE_MS: f32 = 16.0;
const CPU_PRESSURE_CACHE_BOOST: f32 = 0.5;
const FRAME_MS_ALPHA: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CacheBudget {
    pub part_bytes: usize,
    pub mask_bytes: usize,
    pub background_layer: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MemorySnapshot {
    total_bytes: u64,
    available_bytes: u64,
}

pub(crate) struct AdaptiveCacheController {
    snapshot: Option<MemorySnapshot>,
    budget: CacheBudget,
    frame_ms_ewma: Option<f32>,
    last_memory_refresh: Instant,
    last_budget_refresh: Instant,
}

impl AdaptiveCacheController {
    pub(crate) fn new() -> Self {
        let snapshot = current_snapshot();
        let budget = cache_budget(snapshot, None);
        Self {
            snapshot,
            budget,
            frame_ms_ewma: None,
            last_memory_refresh: Instant::now(),
            last_budget_refresh: Instant::now(),
        }
    }

    pub(crate) fn budget(&self) -> CacheBudget {
        self.budget
    }

    pub(crate) fn maintain(&mut self) -> bool {
        let now = Instant::now();
        if now.duration_since(self.last_memory_refresh) >= MEMORY_REFRESH_INTERVAL {
            self.last_memory_refresh = now;
            self.snapshot = current_snapshot();
        }
        if now.duration_since(self.last_budget_refresh) >= BUDGET_REFRESH_INTERVAL {
            self.last_budget_refresh = now;
            return self.recompute_budget();
        }
        false
    }

    pub(crate) fn observe_frame(&mut self, frame_ms: f32) -> bool {
        if !frame_ms.is_finite() || frame_ms <= 0.0 {
            return false;
        }
        self.frame_ms_ewma = Some(match self.frame_ms_ewma {
            Some(previous) => previous + (frame_ms - previous) * FRAME_MS_ALPHA,
            None => frame_ms,
        });
        if self.last_budget_refresh.elapsed() < BUDGET_REFRESH_INTERVAL {
            return false;
        }
        self.last_budget_refresh = Instant::now();
        self.recompute_budget()
    }

    fn recompute_budget(&mut self) -> bool {
        let next = cache_budget(self.snapshot, self.frame_ms_ewma);
        let changed = next != self.budget;
        self.budget = next;
        changed
    }

    #[cfg(test)]
    fn from_snapshot(snapshot: Option<MemorySnapshot>) -> Self {
        let budget = cache_budget(snapshot, None);
        Self {
            snapshot,
            budget,
            frame_ms_ewma: None,
            last_memory_refresh: Instant::now(),
            last_budget_refresh: Instant::now(),
        }
    }
}

fn current_snapshot() -> Option<MemorySnapshot> {
    crate::platform_memory::memory_snapshot().map(|(total_bytes, available_bytes)| MemorySnapshot {
        total_bytes,
        available_bytes,
    })
}

fn cache_budget(snapshot: Option<MemorySnapshot>, frame_ms_ewma: Option<f32>) -> CacheBudget {
    let memory_allowance = snapshot.map_or(6 * MIB, |snapshot| {
        let reserve = MEMORY_RESERVE_MIN.max(snapshot.total_bytes / 8);
        let usable = snapshot.available_bytes.saturating_sub(reserve);
        (usable / 1024).clamp(MIN_CACHE_BYTES, MAX_MEMORY_ALLOWANCE)
    });
    let cpu_pressure = frame_ms_ewma.map_or(0.0, |frame_ms| {
        (frame_ms / CPU_PRESSURE_REFERENCE_MS).clamp(0.0, 1.0)
    });
    let total = ((memory_allowance as f32) * (1.0 + cpu_pressure * CPU_PRESSURE_CACHE_BOOST))
        .round() as u64;
    let total = total.clamp(MIN_CACHE_BYTES, MAX_CACHE_BYTES);
    let mask_bytes = (total / 3).clamp(MIN_MASK_BYTES, MAX_MASK_BYTES);
    let part_bytes = total.saturating_sub(mask_bytes).max(MIB);
    let memory_is_tight = snapshot.is_some_and(|snapshot| {
        let reserve = MEMORY_RESERVE_MIN.max(snapshot.total_bytes / 8);
        snapshot.available_bytes <= reserve.saturating_add(256 * MIB)
    });
    CacheBudget {
        part_bytes: part_bytes as usize,
        mask_bytes: mask_bytes as usize,
        background_layer: total >= 4 * MIB && !memory_is_tight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(total_gib: u64, available_mib: u64) -> Option<MemorySnapshot> {
        Some(MemorySnapshot {
            total_bytes: total_gib * GIB,
            available_bytes: available_mib * MIB,
        })
    }

    #[test]
    fn more_idle_memory_gets_a_larger_continuous_budget() {
        let low = cache_budget(snapshot(16, 2_000), None);
        let medium = cache_budget(snapshot(16, 6_000), None);
        let high = cache_budget(snapshot(16, 12_000), None);
        assert!(low.part_bytes < medium.part_bytes);
        assert!(medium.part_bytes < high.part_bytes);
        assert!(low.mask_bytes < medium.mask_bytes);
        assert!(medium.mask_bytes < high.mask_bytes);
    }

    #[test]
    fn memory_pressure_keeps_the_system_reserve() {
        let controller = AdaptiveCacheController::from_snapshot(snapshot(32, 1_000));
        let budget = controller.budget();
        assert!(budget.part_bytes + budget.mask_bytes <= MIN_CACHE_BYTES as usize);
        assert!(!budget.background_layer);
    }

    #[test]
    fn low_memory_machines_start_with_the_smallest_cache() {
        let controller = AdaptiveCacheController::from_snapshot(snapshot(4, 1_500));
        let budget = controller.budget();
        assert!(budget.part_bytes + budget.mask_bytes <= 2 * MIB as usize);
        assert!(!budget.background_layer);
    }

    #[test]
    fn slow_frames_boost_the_budget_continuously() {
        let idle = cache_budget(snapshot(16, 8_000), Some(2.0));
        let medium = cache_budget(snapshot(16, 8_000), Some(8.0));
        let slow = cache_budget(snapshot(16, 8_000), Some(16.0));
        assert!(idle.part_bytes < medium.part_bytes);
        assert!(medium.part_bytes < slow.part_bytes);
        assert!(slow.part_bytes + slow.mask_bytes <= MAX_CACHE_BYTES as usize);
    }

    #[test]
    fn budget_is_proportional_between_floor_and_ceiling() {
        let budgets = [3_000, 4_000, 5_000, 6_000, 7_000]
            .map(|available| cache_budget(snapshot(16, available), None))
            .map(|budget| budget.part_bytes + budget.mask_bytes);
        assert!(budgets.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(budgets.iter().copied().min().unwrap() >= MIN_CACHE_BYTES as usize);
        assert!(budgets.iter().copied().max().unwrap() <= MAX_CACHE_BYTES as usize);
    }
}
