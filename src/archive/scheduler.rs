use rayon::{ThreadPool, ThreadPoolBuilder};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceProfile {
    Turbo,
    Balanced,
    Eco,
}

impl ResourceProfile {
    pub fn from_str_name(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "turbo" => Self::Turbo,
            "eco" => Self::Eco,
            _ => Self::Balanced,
        }
    }
}

pub fn build_extract_pool(profile: ResourceProfile) -> anyhow::Result<ThreadPool> {
    let logical = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let threads = match profile {
        ResourceProfile::Turbo => logical,
        ResourceProfile::Balanced => (logical / 2).max(2).min(logical),
        ResourceProfile::Eco => (logical / 4).max(1),
    };
    let low = !matches!(profile, ResourceProfile::Turbo);
    let pool = ThreadPoolBuilder::new()
        .num_threads(threads.max(1))
        .thread_name(|i| format!("storm-ps4-arc-{i}"))
        .start_handler(move |_| {
            #[cfg(target_os = "windows")]
            if low {
                use windows_sys::Win32::System::Threading::{
                    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
                };
                unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
            }
            let _ = low;
        })
        .build()?;
    Ok(pool)
}
