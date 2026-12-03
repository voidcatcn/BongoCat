use std::time::{Duration, Instant};

const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;
const MEMORY_REFRESH_INTERVAL: Duration = Duration::from_secs(2);
const SLOW_FRAME_MS: f32 = 12.0;
const FAST_FRAME_MS: f32 = 3.0;
const SLOW_FRAME_SAMPLES: u16 = 45;
const FAST_FRAME_SAMPLES: u16 = 120;
const FRAME_MS_ALPHA: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CacheBudget {
    pub part_bytes: usize,
    pub mask_bytes: usize,
    pub background_layer: bool,
}

const CACHE_LEVELS: [CacheBudget; 4] = [
    CacheBudget {
        part_bytes: 2 * MIB as usize,
        mask_bytes: MIB as usize,
        background_layer: false,
    },
    CacheBudget {
        part_bytes: 3 * MIB as usize,
        mask_bytes: 2 * MIB as usize,
        background_layer: false,
    },
    CacheBudget {
        part_bytes: 4 * MIB as usize,
        mask_bytes: 2 * MIB as usize,
        background_layer: true,
    },
    CacheBudget {
        part_bytes: 8 * MIB as usize,
        mask_bytes: 4 * MIB as usize,
        background_layer: true,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MemorySnapshot {
    total_bytes: u64,
    available_bytes: u64,
}

fn base_level(total_bytes: u64) -> u8 {
    if total_bytes <= 8 * GIB {
        0
    } else if total_bytes <= 12 * GIB {
        1
    } else {
        2
    }
}

fn memory_cap(available_bytes: u64) -> u8 {
    if available_bytes <= 512 * MIB {
        0
    } else if available_bytes <= GIB {
        1
    } else if available_bytes <= 2 * GIB {
        2
    } else {
        3
    }
}

pub(crate) struct AdaptiveCacheController {
    snapshot: Option<MemorySnapshot>,
    level: u8,
    minimum_level: u8,
    maximum_level: u8,
    frame_ms_ewma: Option<f32>,
    slow_frames: u16,
    fast_frames: u16,
    last_memory_refresh: Instant,
}

impl AdaptiveCacheController {
    pub(crate) fn new() -> Self {
        let snapshot =
            crate::platform_memory::memory_snapshot().map(|(total_bytes, available_bytes)| {
                MemorySnapshot {
                    total_bytes,
                    available_bytes,
                }
            });
        let (minimum_level, maximum_level, level) = levels_for_snapshot(snapshot);
        Self {
            snapshot,
            level,
            minimum_level,
            maximum_level,
            frame_ms_ewma: None,
            slow_frames: 0,
            fast_frames: 0,
            last_memory_refresh: Instant::now(),
        }
    }

    pub(crate) fn budget(&self) -> CacheBudget {
        CACHE_LEVELS[self.level as usize]
    }

    pub(crate) fn maintain(&mut self) -> bool {
        if self.last_memory_refresh.elapsed() < MEMORY_REFRESH_INTERVAL {
            return false;
        }
        self.last_memory_refresh = Instant::now();
        let snapshot =
            crate::platform_memory::memory_snapshot().map(|(total_bytes, available_bytes)| {
                MemorySnapshot {
                    total_bytes,
                    available_bytes,
                }
            });
        let (minimum_level, maximum_level, _) = levels_for_snapshot(snapshot);
        self.snapshot = snapshot;
        self.minimum_level = minimum_level;
        self.maximum_level = maximum_level;
        let next_level = self.level.clamp(minimum_level, maximum_level);
        let changed = next_level != self.level;
        self.level = next_level;
        if changed {
            self.frame_ms_ewma = None;
            self.slow_frames = 0;
            self.fast_frames = 0;
        }
        changed
    }

    pub(crate) fn observe_frame(&mut self, frame_ms: f32) -> bool {
        if !frame_ms.is_finite() || frame_ms <= 0.0 {
            return false;
        }
        self.frame_ms_ewma = Some(match self.frame_ms_ewma {
            Some(previous) => previous + (frame_ms - previous) * FRAME_MS_ALPHA,
            None => frame_ms,
        });
        let average = self.frame_ms_ewma.unwrap_or(frame_ms);
        if average >= SLOW_FRAME_MS {
            self.fast_frames = 0;
            self.slow_frames = self.slow_frames.saturating_add(1);
        } else if average <= FAST_FRAME_MS {
            self.slow_frames = 0;
            self.fast_frames = self.fast_frames.saturating_add(1);
        } else {
            self.slow_frames = 0;
            self.fast_frames = 0;
        }

        let memory_allows_growth = self
            .snapshot
            .is_none_or(|snapshot| snapshot.available_bytes >= GIB);
        if self.slow_frames >= SLOW_FRAME_SAMPLES
            && memory_allows_growth
            && self.level < self.maximum_level
        {
            self.level += 1;
            self.slow_frames = 0;
            return true;
        }
        if self.fast_frames >= FAST_FRAME_SAMPLES && self.level > self.minimum_level {
            self.level -= 1;
            self.fast_frames = 0;
            return true;
        }
        false
    }

    #[cfg(test)]
    fn from_snapshot(snapshot: Option<MemorySnapshot>) -> Self {
        let (minimum_level, maximum_level, level) = levels_for_snapshot(snapshot);
        Self {
            snapshot,
            level,
            minimum_level,
            maximum_level,
            frame_ms_ewma: None,
            slow_frames: 0,
            fast_frames: 0,
            last_memory_refresh: Instant::now(),
        }
    }

    #[cfg(test)]
    pub(crate) fn level(&self) -> u8 {
        self.level
    }
}

fn levels_for_snapshot(snapshot: Option<MemorySnapshot>) -> (u8, u8, u8) {
    let (minimum, maximum) = snapshot.map_or((2, 3), |snapshot| {
        let base = base_level(snapshot.total_bytes);
        let cap = memory_cap(snapshot.available_bytes);
        (base.min(cap), (base + 1).min(cap).min(3))
    });
    (minimum, maximum, minimum)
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
    fn memory_pressure_reduces_the_cache_budget() {
        let controller = AdaptiveCacheController::from_snapshot(snapshot(16, 700));
        assert_eq!(controller.level(), 1);
        assert_eq!(controller.budget().part_bytes, 3 * MIB as usize);
        assert_eq!(controller.budget().mask_bytes, 2 * MIB as usize);
    }

    #[test]
    fn low_memory_machines_start_with_the_smallest_cache() {
        let controller = AdaptiveCacheController::from_snapshot(snapshot(4, 3_000));
        assert_eq!(controller.level(), 0);
        assert!(!controller.budget().background_layer);
    }

    #[test]
    fn slow_frames_grow_the_cache_when_memory_allows() {
        let mut controller = AdaptiveCacheController::from_snapshot(snapshot(16, 8_000));
        assert_eq!(controller.level(), 2);
        for _ in 0..SLOW_FRAME_SAMPLES {
            controller.observe_frame(14.0);
        }
        assert_eq!(controller.level(), 3);
        assert_eq!(controller.budget().part_bytes, 8 * MIB as usize);
    }

    #[test]
    fn fast_frames_release_extra_cache_after_a_sustained_window() {
        let mut controller = AdaptiveCacheController::from_snapshot(snapshot(16, 8_000));
        controller.level = 3;
        for _ in 0..FAST_FRAME_SAMPLES {
            controller.observe_frame(2.0);
        }
        assert_eq!(controller.level(), 2);
    }
}
