use std::time::{Duration, Instant};

const MIB: u64 = 1024 * 1024;
#[cfg(test)]
const GIB: u64 = 1024 * MIB;
const MEMORY_REFRESH_INTERVAL: Duration = Duration::from_secs(2);
const BUDGET_REFRESH_INTERVAL: Duration = Duration::from_secs(1);
const MIN_CACHE_BYTES: u64 = 2 * MIB;
const MIN_SCALED_CACHE_BYTES: u64 = MIB / 4;
const MAX_CACHE_BYTES: u64 = 18 * MIB;
const MAX_MEMORY_ALLOWANCE: u64 = 12 * MIB;
const MIN_MASK_BYTES: u64 = MIB / 2;
const MIN_SCALED_MASK_BYTES: u64 = 64 * 1024;
const MAX_MASK_BYTES: u64 = 6 * MIB;
const MEMORY_RESERVE_MIN: u64 = 512 * MIB;
const CPU_PRESSURE_REFERENCE_MS: f32 = 16.0;
const CPU_PRESSURE_CACHE_BOOST: f32 = 0.5;
const FRAME_MS_ALPHA: f32 = 0.15;
const ADAPTIVE_SCALE_HIGH_WATERMARK: f32 = 1.10;
const ADAPTIVE_SCALE_LOW_WATERMARK: f32 = 0.65;
const ADAPTIVE_SCALE_MIN: f32 = 0.25;
const MIN_RENDER_SCALE: f32 = 0.01;
const ADAPTIVE_SCALE_RECOVERY_STEP: f32 = 0.05;
const ADAPTIVE_SCALE_RESPONSE: f32 = 0.35;
const RESOURCE_BUDGET_MIN: u32 = 1;
const RESOURCE_BUDGET_MAX: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ResourceBudget {
    pub cpu_percent: u32,
    pub ram_percent: u32,
    pub gpu_percent: u32,
}

impl Default for ResourceBudget {
    fn default() -> Self {
        Self {
            cpu_percent: RESOURCE_BUDGET_MAX,
            ram_percent: RESOURCE_BUDGET_MAX,
            gpu_percent: RESOURCE_BUDGET_MAX,
        }
    }
}

impl ResourceBudget {
    pub(crate) fn new(cpu_percent: u32, ram_percent: u32, gpu_percent: u32) -> Self {
        Self {
            cpu_percent: cpu_percent.clamp(RESOURCE_BUDGET_MIN, RESOURCE_BUDGET_MAX),
            ram_percent: ram_percent.clamp(RESOURCE_BUDGET_MIN, RESOURCE_BUDGET_MAX),
            gpu_percent: gpu_percent.clamp(RESOURCE_BUDGET_MIN, RESOURCE_BUDGET_MAX),
        }
    }

    fn cpu_ratio(self) -> f32 {
        self.cpu_percent as f32 / RESOURCE_BUDGET_MAX as f32
    }

    fn ram_ratio(self) -> f32 {
        self.ram_percent as f32 / RESOURCE_BUDGET_MAX as f32
    }

    fn work_ratio(self) -> f32 {
        self.cpu_percent.min(self.gpu_percent) as f32 / RESOURCE_BUDGET_MAX as f32
    }

    fn cache_ratio(self) -> f32 {
        self.cpu_percent.min(self.ram_percent) as f32 / RESOURCE_BUDGET_MAX as f32
    }

    fn render_scale(self) -> f32 {
        self.work_ratio().sqrt().clamp(MIN_RENDER_SCALE, 1.0)
    }
}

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
    resource_budget: ResourceBudget,
    budget: CacheBudget,
    frame_ms_ewma: Option<f32>,
    adaptive_scale: f32,
    last_memory_refresh: Instant,
    last_budget_refresh: Instant,
    last_adaptive_refresh: Instant,
}

impl AdaptiveCacheController {
    pub(crate) fn new() -> Self {
        let snapshot = current_snapshot();
        let resource_budget = ResourceBudget::default();
        let budget = cache_budget(snapshot, None, resource_budget);
        Self {
            snapshot,
            resource_budget,
            budget,
            frame_ms_ewma: None,
            adaptive_scale: 1.0,
            last_memory_refresh: Instant::now(),
            last_budget_refresh: Instant::now(),
            last_adaptive_refresh: Instant::now(),
        }
    }

    pub(crate) fn budget(&self) -> CacheBudget {
        self.budget
    }

    pub(crate) fn set_resource_budget(&mut self, resource_budget: ResourceBudget) -> bool {
        let next = ResourceBudget::new(
            resource_budget.cpu_percent,
            resource_budget.ram_percent,
            resource_budget.gpu_percent,
        );
        if next == self.resource_budget {
            return false;
        }
        self.resource_budget = next;
        self.adaptive_scale = 1.0;
        self.frame_ms_ewma = None;
        self.last_adaptive_refresh = Instant::now();
        self.recompute_budget()
    }

    pub(crate) fn render_scale(&self) -> f32 {
        (self.resource_budget.render_scale() * self.adaptive_scale).clamp(MIN_RENDER_SCALE, 1.0)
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

    pub(crate) fn observe_frame(&mut self, frame_ms: f32, fps_limit: u32) -> bool {
        if !frame_ms.is_finite() || frame_ms <= 0.0 {
            return false;
        }
        self.frame_ms_ewma = Some(match self.frame_ms_ewma {
            Some(previous) => previous + (frame_ms - previous) * FRAME_MS_ALPHA,
            None => frame_ms,
        });
        if self.last_adaptive_refresh.elapsed() < BUDGET_REFRESH_INTERVAL {
            return false;
        }
        self.last_adaptive_refresh = Instant::now();
        let previous_scale = self.adaptive_scale;
        self.adaptive_scale = next_adaptive_scale(
            self.adaptive_scale,
            self.frame_ms_ewma.unwrap_or(frame_ms),
            fps_limit,
            self.resource_budget,
        );
        let cache_changed = self.recompute_budget();
        cache_changed || (self.adaptive_scale - previous_scale).abs() > f32::EPSILON
    }

    fn recompute_budget(&mut self) -> bool {
        let next = cache_budget(self.snapshot, self.frame_ms_ewma, self.resource_budget);
        let changed = next != self.budget;
        self.budget = next;
        changed
    }

    #[cfg(test)]
    fn from_snapshot(snapshot: Option<MemorySnapshot>) -> Self {
        let resource_budget = ResourceBudget::default();
        let budget = cache_budget(snapshot, None, resource_budget);
        Self {
            snapshot,
            resource_budget,
            budget,
            frame_ms_ewma: None,
            adaptive_scale: 1.0,
            last_memory_refresh: Instant::now(),
            last_budget_refresh: Instant::now(),
            last_adaptive_refresh: Instant::now(),
        }
    }
}

fn current_snapshot() -> Option<MemorySnapshot> {
    crate::platform_memory::memory_snapshot().map(|(total_bytes, available_bytes)| MemorySnapshot {
        total_bytes,
        available_bytes,
    })
}

fn target_frame_ms(fps_limit: u32, resource_budget: ResourceBudget) -> f32 {
    let interval_ms = 1_000.0 / fps_limit.max(1) as f32;
    (interval_ms * resource_budget.work_ratio()).max(0.5)
}

fn next_adaptive_scale(
    previous: f32,
    frame_ms: f32,
    fps_limit: u32,
    resource_budget: ResourceBudget,
) -> f32 {
    let previous = previous.clamp(ADAPTIVE_SCALE_MIN, 1.0);
    let target_ms = target_frame_ms(fps_limit, resource_budget);
    if frame_ms > target_ms * ADAPTIVE_SCALE_HIGH_WATERMARK {
        let desired = (target_ms / frame_ms)
            .sqrt()
            .clamp(ADAPTIVE_SCALE_MIN, previous);
        previous + (desired - previous) * ADAPTIVE_SCALE_RESPONSE
    } else if frame_ms < target_ms * ADAPTIVE_SCALE_LOW_WATERMARK {
        (previous + ADAPTIVE_SCALE_RECOVERY_STEP).min(1.0)
    } else {
        previous
    }
}

fn cache_budget(
    snapshot: Option<MemorySnapshot>,
    frame_ms_ewma: Option<f32>,
    resource_budget: ResourceBudget,
) -> CacheBudget {
    let cpu_ratio = resource_budget.cpu_ratio();
    let ram_ratio = resource_budget.ram_ratio();
    let resource_ratio = resource_budget.cache_ratio().max(0.01);
    let min_cache =
        ((MIN_CACHE_BYTES as f32 * resource_ratio).round() as u64).max(MIN_SCALED_CACHE_BYTES);
    let max_memory_allowance =
        ((MAX_MEMORY_ALLOWANCE as f32 * resource_ratio).round() as u64).max(min_cache);
    let max_cache = ((MAX_CACHE_BYTES as f32 * resource_ratio).round() as u64).max(min_cache);
    let memory_allowance = snapshot.map_or_else(
        || ((6 * MIB) as f32 * resource_ratio).round() as u64,
        |snapshot| {
            let reserve = MEMORY_RESERVE_MIN.max(snapshot.total_bytes / 8);
            let usable = snapshot.available_bytes.saturating_sub(reserve);
            let budgeted_usable = (usable as f32 * ram_ratio).round() as u64;
            (budgeted_usable / 1024).clamp(min_cache, max_memory_allowance)
        },
    );
    let cpu_pressure = frame_ms_ewma.map_or(0.0, |frame_ms| {
        (frame_ms / CPU_PRESSURE_REFERENCE_MS).clamp(0.0, 1.0)
    });
    let total = ((memory_allowance as f32)
        * cpu_ratio
        * (1.0 + cpu_pressure * CPU_PRESSURE_CACHE_BOOST * cpu_ratio))
        .round() as u64;
    let total = total.clamp(min_cache, max_cache);
    let mask_min = ((MIN_MASK_BYTES as f32 * resource_ratio).round() as u64)
        .max(MIN_SCALED_MASK_BYTES)
        .min(total);
    let mask_max = ((MAX_MASK_BYTES as f32 * resource_ratio).round() as u64)
        .max(mask_min)
        .min(total);
    let mask_bytes = (total / 3).clamp(mask_min, mask_max);
    let part_bytes = total.saturating_sub(mask_bytes);
    let memory_is_tight = snapshot.is_some_and(|snapshot| {
        let reserve = MEMORY_RESERVE_MIN.max(snapshot.total_bytes / 8);
        snapshot.available_bytes <= reserve.saturating_add(256 * MIB)
    });
    let background_threshold = ((4 * MIB) as f32 * resource_ratio).round().max(MIB as f32) as u64;
    CacheBudget {
        part_bytes: part_bytes as usize,
        mask_bytes: mask_bytes as usize,
        background_layer: total >= background_threshold && !memory_is_tight,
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

    fn total_bytes(budget: CacheBudget) -> usize {
        budget.part_bytes + budget.mask_bytes
    }

    #[test]
    fn more_idle_memory_gets_a_larger_continuous_budget() {
        let budget = ResourceBudget::default();
        let low = cache_budget(snapshot(16, 2_000), None, budget);
        let medium = cache_budget(snapshot(16, 6_000), None, budget);
        let high = cache_budget(snapshot(16, 12_000), None, budget);
        assert!(low.part_bytes < medium.part_bytes);
        assert!(medium.part_bytes < high.part_bytes);
        assert!(low.mask_bytes < medium.mask_bytes);
        assert!(medium.mask_bytes < high.mask_bytes);
    }

    #[test]
    fn memory_pressure_keeps_the_system_reserve() {
        let controller = AdaptiveCacheController::from_snapshot(snapshot(32, 1_000));
        let budget = controller.budget();
        assert!(total_bytes(budget) <= MIN_CACHE_BYTES as usize);
        assert!(!budget.background_layer);
    }

    #[test]
    fn low_memory_machines_start_with_the_smallest_cache() {
        let controller = AdaptiveCacheController::from_snapshot(snapshot(4, 1_500));
        let budget = controller.budget();
        assert!(total_bytes(budget) <= MIN_CACHE_BYTES as usize);
        assert!(!budget.background_layer);
    }

    #[test]
    fn slow_frames_boost_the_budget_continuously() {
        let budget = ResourceBudget::default();
        let idle = cache_budget(snapshot(16, 8_000), Some(2.0), budget);
        let medium = cache_budget(snapshot(16, 8_000), Some(8.0), budget);
        let slow = cache_budget(snapshot(16, 8_000), Some(16.0), budget);
        assert!(idle.part_bytes < medium.part_bytes);
        assert!(medium.part_bytes < slow.part_bytes);
        assert!(total_bytes(slow) <= MAX_CACHE_BYTES as usize);
    }

    #[test]
    fn budget_is_proportional_between_floor_and_ceiling() {
        let budget = ResourceBudget::default();
        let budgets = [3_000, 4_000, 5_000, 6_000, 7_000]
            .map(|available| cache_budget(snapshot(16, available), None, budget))
            .map(total_bytes);
        assert!(budgets.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(budgets.iter().copied().min().unwrap() >= MIN_CACHE_BYTES as usize);
        assert!(budgets.iter().copied().max().unwrap() <= MAX_CACHE_BYTES as usize);
    }

    #[test]
    fn lower_ram_budget_shrinks_the_cache_ceiling() {
        let full = cache_budget(
            snapshot(16, 8_000),
            Some(16.0),
            ResourceBudget::new(100, 100, 100),
        );
        let half = cache_budget(
            snapshot(16, 8_000),
            Some(16.0),
            ResourceBudget::new(100, 50, 100),
        );
        assert!(total_bytes(half) < total_bytes(full));
        assert!(total_bytes(half) <= MAX_CACHE_BYTES as usize / 2 + MIB as usize);
    }

    #[test]
    fn lower_cpu_budget_shrinks_the_cache_and_render_scale() {
        let full_budget = ResourceBudget::new(100, 100, 100);
        let half_budget = ResourceBudget::new(50, 100, 100);
        let full = cache_budget(snapshot(16, 8_000), None, full_budget);
        let half = cache_budget(snapshot(16, 8_000), None, half_budget);
        assert!(total_bytes(half) < total_bytes(full));
        assert!(half_budget.render_scale() < full_budget.render_scale());
        assert!((full_budget.render_scale() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn gpu_budget_scales_pixel_work_by_its_square_root() {
        let half = ResourceBudget::new(100, 100, 50).render_scale();
        assert!((half - 0.5_f32.sqrt()).abs() < 1e-6);
    }

    #[test]
    fn adaptive_scale_reduces_slow_frames_and_recovers_under_budget() {
        let budget = ResourceBudget::default();
        let reduced = next_adaptive_scale(1.0, 40.0, 30, budget);
        assert!(reduced < 1.0);
        let recovered = next_adaptive_scale(reduced, 5.0, 30, budget);
        assert!(recovered > reduced);
    }
}
