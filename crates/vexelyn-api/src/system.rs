//! Live Linux system probe.
//!
//! Every value returned by [`SystemProbe`] comes from a kernel interface under
//! `/proc` or `/sys`, or from `nvidia-smi`. Values that cannot be observed are
//! omitted or `null` and carry a sibling `*_reason` when their absence would
//! otherwise be ambiguous. Nothing is estimated.
//!
//! Reads happen in `spawn_blocking` tasks so a slow `/proc` or `statvfs` call
//! never stalls the async runtime. CPU and network rates are computed from
//! process-wide cached baselines: the first call returns no rate, the next one
//! returns a real delta.

use chrono::{SecondsFormat, Utc};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::terminal::mask_secrets;

/// Interval between the two samples taken when no CPU baseline is cached.
const CPU_SAMPLE_INTERVAL: Duration = Duration::from_millis(150);
/// Never compute a CPU delta over a shorter window than this.
const CPU_MIN_INTERVAL: Duration = Duration::from_millis(100);
/// Maximum command line length returned for a process.
const MAX_CMDLINE_CHARS: usize = 200;
/// Timeout for the main `nvidia-smi` query.
const NVIDIA_TIMEOUT: Duration = Duration::from_secs(2);
/// Timeout for the best-effort compute-apps query.
const NVIDIA_APPS_TIMEOUT: Duration = Duration::from_secs(1);
/// Filesystems backed by a real block device that the disk probe accepts.
const BLOCK_FILESYSTEMS: [&str; 6] = ["ext4", "xfs", "btrfs", "f2fs", "vfat", "exfat"];

/// Failure modes surfaced as HTTP errors by the routes.
#[derive(Debug, Clone)]
pub enum ProbeError {
    /// A kernel interface could not be read (HTTP 503).
    Unavailable(String),
    /// The requested process does not exist (HTTP 404).
    NotFound(String),
    /// The operation is refused for ownership or safety reasons (HTTP 403).
    Forbidden(String),
    /// Caller supplied invalid input (HTTP 400).
    Invalid(String),
    /// Unexpected internal failure (HTTP 500).
    Internal(String),
}

impl std::fmt::Display for ProbeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(message)
            | Self::NotFound(message)
            | Self::Forbidden(message)
            | Self::Invalid(message)
            | Self::Internal(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for ProbeError {}

/// Everything the overview endpoint reports.
#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    pub sampled_at: String,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub disks: Vec<DiskInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disks_reason: Option<String>,
    pub network: NetworkInfo,
    pub temperatures: TemperatureInfo,
    pub gpu: GpuInfo,
}

#[derive(Debug, Clone, Serialize)]
pub struct CpuInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frequency_mhz: Option<f64>,
    pub overall_percent: f64,
    pub per_core: Vec<CoreUsage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load: Option<LoadAverage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CoreUsage {
    pub core: usize,
    pub usage_percent: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LoadAverage {
    pub load1: f64,
    pub load5: f64,
    pub load15: f64,
    pub runnable: u64,
    pub total_threads: u64,
    pub last_pid: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub free_bytes: u64,
    pub cached_bytes: u64,
    pub buffers_bytes: u64,
    pub used_bytes: u64,
    pub used_percent: f64,
    pub swap_total_bytes: u64,
    pub swap_free_bytes: u64,
    pub swap_used_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiskInfo {
    pub device: String,
    pub mount: String,
    pub filesystem: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkInfo {
    pub interfaces: Vec<NetworkInterface>,
    pub total: NetworkTotals,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rates_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkInterface {
    pub name: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rx_bytes_per_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_bytes_per_sec: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkTotals {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rx_bytes_per_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_bytes_per_sec: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TemperatureInfo {
    pub sensors: Vec<TemperatureSensor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TemperatureSensor {
    /// `thermal` for `/sys/class/thermal`, `hwmon:<chip>` for `/sys/class/hwmon`.
    pub source: String,
    pub label: String,
    pub celsius: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GpuInfo {
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub devices: Option<Vec<GpuDevice>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processes: Option<Vec<GpuProcess>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GpuDevice {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utilization_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_total_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_used_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_celsius: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GpuProcess {
    pub pid: u32,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used_memory_bytes: Option<u64>,
}

impl GpuInfo {
    fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: false,
            devices: None,
            processes: None,
            reason: Some(reason.into()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessList {
    pub processes: Vec<ProcessInfo>,
    pub sampled_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uid: Option<u32>,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rss_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cmdline: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessDetails {
    pub pid: u32,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uid: Option<u32>,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rss_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cmdline: Option<String>,
    pub parent_pid: u32,
    pub threads: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessSort {
    Cpu,
    Mem,
}

#[derive(Debug, Clone)]
pub struct ProcessQuery {
    pub sort: ProcessSort,
    pub limit: usize,
    pub filter: Option<String>,
}

impl Default for ProcessQuery {
    fn default() -> Self {
        Self {
            sort: ProcessSort::Cpu,
            limit: 50,
            filter: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Term,
    Kill,
}

impl Signal {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "term" | "sigterm" => Some(Self::Term),
            "kill" | "sigkill" => Some(Self::Kill),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Term => "term",
            Self::Kill => "kill",
        }
    }

    const fn number(self) -> libc::c_int {
        match self {
            Self::Term => libc::SIGTERM,
            Self::Kill => libc::SIGKILL,
        }
    }
}

/// Stateless probe entry point. All caches live in process-wide `OnceLock`s so
/// successive HTTP requests share the same sampling baseline.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemProbe;

impl SystemProbe {
    pub const fn new() -> Self {
        Self
    }

    /// Read every subsystem concurrently. CPU and memory are mandatory: when
    /// either kernel file is unreadable the caller receives a 503. Other
    /// subsystems degrade to empty/`null` values with an explicit reason.
    pub async fn overview(&self) -> Result<Overview, ProbeError> {
        let (usage, metadata, memory, disks, network, temperatures, gpu) = tokio::join!(
            cpu_usage(),
            blocking_value("cpu metadata", read_cpu_metadata),
            blocking("memory", read_memory),
            blocking("disks", read_disks),
            blocking("network", read_network),
            blocking_value("temperatures", read_temperatures),
            gpu_info(),
        );
        let (overall_percent, per_core) = usage?;
        let metadata = metadata?;
        let (disks, disks_reason) = disks?;
        Ok(Overview {
            sampled_at: sampled_at(),
            cpu: CpuInfo {
                model: metadata.model,
                frequency_mhz: metadata.frequency_mhz,
                overall_percent,
                per_core,
                load: metadata.load,
                load_reason: metadata.load_reason,
            },
            memory: memory?,
            disks,
            disks_reason,
            network: network?,
            temperatures: temperatures?,
            gpu,
        })
    }

    /// Snapshot every visible process, sorted and truncated to the query.
    pub async fn processes(&self, query: &ProcessQuery) -> Result<ProcessList, ProbeError> {
        let query = query.clone();
        blocking("processes", move || collect_processes(query)).await
    }

    /// Details for one process.
    pub async fn process(&self, pid: u32) -> Result<ProcessDetails, ProbeError> {
        blocking("process", move || read_process_details(pid)).await
    }

    /// Deliver `SIGTERM` or `SIGKILL` to a process owned by the current real UID.
    ///
    /// PID 1 and the server's own PID are always refused. The caller must have
    /// verified the request out of band (confirmation flag in the HTTP layer).
    pub fn signal(&self, pid: u32, signal: Signal) -> Result<(), ProbeError> {
        if pid <= 1 {
            return Err(ProbeError::Forbidden("refusing to signal pid 1".to_owned()));
        }
        if pid == std::process::id() {
            return Err(ProbeError::Forbidden(
                "refusing to signal the VEXELYN server process".to_owned(),
            ));
        }
        let target = libc::pid_t::try_from(pid)
            .map_err(|_| ProbeError::Invalid(format!("invalid pid {pid}")))?;
        let path = format!("/proc/{pid}/status");
        let contents = std::fs::read_to_string(&path).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => {
                ProbeError::NotFound(format!("process {pid} not found"))
            }
            std::io::ErrorKind::PermissionDenied => {
                ProbeError::Forbidden(format!("permission denied reading {path}"))
            }
            _ => ProbeError::Unavailable(format!("cannot read {path}: {error}")),
        })?;
        let owner = parse_proc_status(&contents).uid.ok_or_else(|| {
            ProbeError::Unavailable(format!("cannot determine the owner of process {pid}"))
        })?;
        // SAFETY: getuid has no preconditions and cannot fail.
        let current_uid = unsafe { libc::getuid() };
        if owner != current_uid {
            return Err(ProbeError::Forbidden(format!(
                "process {pid} is owned by uid {owner}; only your own processes can be signalled"
            )));
        }
        // SAFETY: kill is called with a positive pid and a valid signal number.
        let result = unsafe { libc::kill(target, signal.number()) };
        if result == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        Err(match error.raw_os_error() {
            Some(libc::ESRCH) => ProbeError::NotFound(format!("process {pid} no longer exists")),
            Some(libc::EPERM) => {
                ProbeError::Forbidden(format!("permission denied signalling process {pid}"))
            }
            _ => ProbeError::Internal(format!("kill({pid}, {}) failed: {error}", signal.name())),
        })
    }
}

fn sampled_at() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

async fn blocking<T, F>(context: &'static str, task: F) -> Result<T, ProbeError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, ProbeError> + Send + 'static,
{
    tokio::task::spawn_blocking(task)
        .await
        .map_err(|error| ProbeError::Unavailable(format!("{context} probe task failed: {error}")))?
}

async fn blocking_value<T, F>(context: &'static str, task: F) -> Result<T, ProbeError>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tokio::task::spawn_blocking(task)
        .await
        .map_err(|error| ProbeError::Unavailable(format!("{context} probe task failed: {error}")))
}

fn lock<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>, ProbeError> {
    mutex
        .lock()
        .map_err(|_| ProbeError::Internal("system probe cache lock poisoned".to_owned()))
}

// ---------------------------------------------------------------------------
// CPU
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default)]
struct CpuTimes {
    user: u64,
    nice: u64,
    system: u64,
    idle: u64,
    iowait: u64,
    irq: u64,
    softirq: u64,
    steal: u64,
}

impl CpuTimes {
    fn total(self) -> u64 {
        self.user
            .saturating_add(self.nice)
            .saturating_add(self.system)
            .saturating_add(self.idle)
            .saturating_add(self.iowait)
            .saturating_add(self.irq)
            .saturating_add(self.softirq)
            .saturating_add(self.steal)
    }

    fn idle_total(self) -> u64 {
        self.idle.saturating_add(self.iowait)
    }
}

#[derive(Debug, Clone)]
struct CpuSnapshot {
    times: Vec<CpuTimes>,
    at: Instant,
}

static CPU_CACHE: OnceLock<Mutex<Option<CpuSnapshot>>> = OnceLock::new();

fn cpu_cache() -> &'static Mutex<Option<CpuSnapshot>> {
    CPU_CACHE.get_or_init(|| Mutex::new(None))
}

async fn cpu_usage() -> Result<(f64, Vec<CoreUsage>), ProbeError> {
    let previous = {
        let guard = lock(cpu_cache())?;
        guard
            .as_ref()
            .map(|snapshot| (snapshot.times.clone(), snapshot.at))
    };
    let (baseline, current) = match previous {
        Some((times, at)) => {
            let remaining = CPU_MIN_INTERVAL.saturating_sub(at.elapsed());
            if !remaining.is_zero() {
                tokio::time::sleep(remaining).await;
            }
            (times, read_cpu_times().await?)
        }
        None => {
            let first = read_cpu_times().await?;
            tokio::time::sleep(CPU_SAMPLE_INTERVAL).await;
            (first, read_cpu_times().await?)
        }
    };
    let now = Instant::now();
    {
        let mut guard = lock(cpu_cache())?;
        *guard = Some(CpuSnapshot {
            times: current.clone(),
            at: now,
        });
    }
    let overall = baseline
        .first()
        .zip(current.first())
        .map(|(before, after)| usage_percent(before, after))
        .ok_or_else(|| ProbeError::Unavailable("/proc/stat contains no cpu lines".to_owned()))?;
    let per_core = baseline
        .iter()
        .zip(current.iter())
        .skip(1)
        .enumerate()
        .map(|(core, (before, after))| CoreUsage {
            core,
            usage_percent: round1(usage_percent(before, after)),
        })
        .collect();
    Ok((round1(overall), per_core))
}

async fn read_cpu_times() -> Result<Vec<CpuTimes>, ProbeError> {
    blocking("cpu", read_cpu_times_blocking).await
}

fn read_cpu_times_blocking() -> Result<Vec<CpuTimes>, ProbeError> {
    let contents = std::fs::read_to_string("/proc/stat")
        .map_err(|error| ProbeError::Unavailable(format!("cannot read /proc/stat: {error}")))?;
    let times = parse_cpu_stat(&contents);
    if times.is_empty() {
        return Err(ProbeError::Unavailable(
            "/proc/stat contains no cpu lines".to_owned(),
        ));
    }
    Ok(times)
}

fn parse_cpu_stat(contents: &str) -> Vec<CpuTimes> {
    contents
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let name = parts.next()?;
            if !name.starts_with("cpu") {
                return None;
            }
            let values: Vec<u64> = parts.filter_map(|value| value.parse().ok()).collect();
            if values.len() < 4 {
                return None;
            }
            let value = |index: usize| values.get(index).copied().unwrap_or(0);
            Some(CpuTimes {
                user: value(0),
                nice: value(1),
                system: value(2),
                idle: value(3),
                iowait: value(4),
                irq: value(5),
                softirq: value(6),
                steal: value(7),
            })
        })
        .collect()
}

fn usage_percent(before: &CpuTimes, after: &CpuTimes) -> f64 {
    let total = after.total().saturating_sub(before.total());
    let idle = after.idle_total().saturating_sub(before.idle_total());
    if total == 0 {
        return 0.0;
    }
    (100.0 * (total.saturating_sub(idle.min(total))) as f64 / total as f64).clamp(0.0, 100.0)
}

struct CpuMetadata {
    model: Option<String>,
    frequency_mhz: Option<f64>,
    load: Option<LoadAverage>,
    load_reason: Option<String>,
}

fn read_cpu_metadata() -> CpuMetadata {
    let model = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|contents| parse_cpu_model(&contents));
    let frequency_mhz =
        std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq")
            .ok()
            .and_then(|raw| raw.trim().parse::<u64>().ok())
            .map(|kilohertz| kilohertz as f64 / 1000.0);
    let (load, load_reason) = match std::fs::read_to_string("/proc/loadavg") {
        Ok(contents) => match parse_load_average(&contents) {
            Some(load) => (Some(load), None),
            None => (
                None,
                Some("/proc/loadavg contents are malformed".to_owned()),
            ),
        },
        Err(error) => (None, Some(format!("cannot read /proc/loadavg: {error}"))),
    };
    CpuMetadata {
        model,
        frequency_mhz,
        load,
        load_reason,
    }
}

fn parse_cpu_model(contents: &str) -> Option<String> {
    contents.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        if key.trim() != "model name" {
            return None;
        }
        let value = value.trim();
        if value.is_empty() {
            None
        } else {
            Some(value.to_owned())
        }
    })
}

fn parse_load_average(contents: &str) -> Option<LoadAverage> {
    let mut parts = contents.split_whitespace();
    let load1 = parts.next()?.parse().ok()?;
    let load5 = parts.next()?.parse().ok()?;
    let load15 = parts.next()?.parse().ok()?;
    let (runnable, total_threads) = parts.next()?.split_once('/')?;
    let last_pid = parts.next()?.parse().ok()?;
    Some(LoadAverage {
        load1,
        load5,
        load15,
        runnable: runnable.parse().ok()?,
        total_threads: total_threads.parse().ok()?,
        last_pid,
    })
}

// ---------------------------------------------------------------------------
// Memory
// ---------------------------------------------------------------------------

fn read_memory() -> Result<MemoryInfo, ProbeError> {
    let contents = std::fs::read_to_string("/proc/meminfo")
        .map_err(|error| ProbeError::Unavailable(format!("cannot read /proc/meminfo: {error}")))?;
    parse_meminfo(&contents).ok_or_else(|| {
        ProbeError::Unavailable("/proc/meminfo lacks a usable MemTotal line".to_owned())
    })
}

fn parse_meminfo(contents: &str) -> Option<MemoryInfo> {
    let total_kib = meminfo_kib(contents, "MemTotal")?;
    if total_kib == 0 {
        return None;
    }
    let available_kib =
        meminfo_kib(contents, "MemAvailable").or_else(|| meminfo_kib(contents, "MemFree"))?;
    let free_kib = meminfo_kib(contents, "MemFree").unwrap_or(0);
    let cached_kib = meminfo_kib(contents, "Cached").unwrap_or(0);
    let buffers_kib = meminfo_kib(contents, "Buffers").unwrap_or(0);
    let swap_total_kib = meminfo_kib(contents, "SwapTotal").unwrap_or(0);
    let swap_free_kib = meminfo_kib(contents, "SwapFree").unwrap_or(0);
    let total_bytes = total_kib.saturating_mul(1024);
    let available_bytes = available_kib.saturating_mul(1024).min(total_bytes);
    let used_bytes = total_bytes.saturating_sub(available_bytes);
    let swap_total_bytes = swap_total_kib.saturating_mul(1024);
    let swap_free_bytes = swap_free_kib.saturating_mul(1024).min(swap_total_bytes);
    Some(MemoryInfo {
        total_bytes,
        available_bytes,
        free_bytes: free_kib.saturating_mul(1024),
        cached_bytes: cached_kib.saturating_mul(1024),
        buffers_bytes: buffers_kib.saturating_mul(1024),
        used_bytes,
        used_percent: percent(used_bytes, total_bytes),
        swap_total_bytes,
        swap_free_bytes,
        swap_used_bytes: swap_total_bytes.saturating_sub(swap_free_bytes),
    })
}

fn meminfo_kib(contents: &str, key: &str) -> Option<u64> {
    contents.lines().find_map(|line| {
        let (name, rest) = line.split_once(':')?;
        if name.trim() != key {
            return None;
        }
        rest.split_whitespace().next()?.parse().ok()
    })
}

// ---------------------------------------------------------------------------
// Disks
// ---------------------------------------------------------------------------

fn read_disks() -> Result<(Vec<DiskInfo>, Option<String>), ProbeError> {
    let mounts = std::fs::read_to_string("/proc/mounts")
        .map_err(|error| ProbeError::Unavailable(format!("cannot read /proc/mounts: {error}")))?;
    let mut seen = HashSet::new();
    let mut disks = Vec::new();
    for line in mounts.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 3 {
            continue;
        }
        let device = fields[0];
        let mount = decode_mount_field(fields[1]);
        let filesystem = fields[2];
        if !mount.starts_with('/')
            || !device.starts_with("/dev/")
            || !BLOCK_FILESYSTEMS.contains(&filesystem)
        {
            continue;
        }
        if !seen.insert(mount.clone()) {
            continue;
        }
        if let Some(disk) = disk_usage(device, &mount, filesystem) {
            disks.push(disk);
        }
    }
    disks.sort_by(|left, right| {
        mount_order(&left.mount)
            .cmp(&mount_order(&right.mount))
            .then_with(|| left.mount.cmp(&right.mount))
    });
    let reason = if disks.is_empty() {
        Some(
            "no readable ext4/xfs/btrfs/f2fs/vfat/exfat filesystem was found in /proc/mounts"
                .to_owned(),
        )
    } else {
        None
    };
    Ok((disks, reason))
}

fn mount_order(mount: &str) -> u8 {
    if mount == "/" { 0 } else { 1 }
}

fn decode_mount_field(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\'
            && index + 3 < bytes.len()
            && bytes[index + 1..=index + 3]
                .iter()
                .all(|byte| (b'0'..=b'7').contains(byte))
        {
            let value = u16::from(bytes[index + 1] - b'0') * 64
                + u16::from(bytes[index + 2] - b'0') * 8
                + u16::from(bytes[index + 3] - b'0');
            if let Ok(value) = u8::try_from(value) {
                output.push(value);
                index += 4;
                continue;
            }
        }
        output.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&output).into_owned()
}

fn disk_usage(device: &str, mount: &str, filesystem: &str) -> Option<DiskInfo> {
    let path = CString::new(mount.as_bytes()).ok()?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: statvfs writes into the provided buffer and the path is a valid
    // NUL-terminated C string.
    let result = unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) };
    if result != 0 {
        return None;
    }
    // SAFETY: statvfs returned success and initialised the whole structure.
    let stats = unsafe { stats.assume_init() };
    let block_size = if stats.f_frsize > 0 {
        stats.f_frsize
    } else {
        stats.f_bsize
    };
    let total_bytes = stats.f_blocks.saturating_mul(block_size);
    let free_bytes = stats.f_bfree.saturating_mul(block_size);
    let available_bytes = stats.f_bavail.saturating_mul(block_size);
    let used_bytes = total_bytes.saturating_sub(free_bytes);
    Some(DiskInfo {
        device: device.to_owned(),
        mount: mount.to_owned(),
        filesystem: filesystem.to_owned(),
        total_bytes,
        used_bytes,
        available_bytes,
        used_percent: percent(used_bytes, total_bytes),
    })
}

// ---------------------------------------------------------------------------
// Network
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default)]
struct NetCounters {
    rx_bytes: u64,
    tx_bytes: u64,
    rx_packets: u64,
    tx_packets: u64,
}

#[derive(Debug, Clone)]
struct NetInterfaceCounters {
    name: String,
    counters: NetCounters,
}

#[derive(Debug, Clone)]
struct NetSnapshot {
    at: Instant,
    counters: HashMap<String, NetCounters>,
}

static NET_CACHE: OnceLock<Mutex<Option<NetSnapshot>>> = OnceLock::new();

fn net_cache() -> &'static Mutex<Option<NetSnapshot>> {
    NET_CACHE.get_or_init(|| Mutex::new(None))
}

fn read_network() -> Result<NetworkInfo, ProbeError> {
    let contents = std::fs::read_to_string("/proc/net/dev")
        .map_err(|error| ProbeError::Unavailable(format!("cannot read /proc/net/dev: {error}")))?;
    let counters = parse_net_dev(&contents);
    if counters.is_empty() {
        return Err(ProbeError::Unavailable(
            "/proc/net/dev contains no interfaces".to_owned(),
        ));
    }
    let now = Instant::now();
    let previous = {
        let mut guard = lock(net_cache())?;
        let previous = guard
            .as_ref()
            .map(|snapshot| (snapshot.at, snapshot.counters.clone()));
        let counters = counters
            .iter()
            .map(|interface| (interface.name.to_owned(), interface.counters))
            .collect();
        *guard = Some(NetSnapshot { at: now, counters });
        previous
    };
    let elapsed = previous
        .as_ref()
        .map(|(at, _)| now.duration_since(*at).as_secs_f64())
        .filter(|elapsed| *elapsed > 0.0);
    let previous_counters = previous.as_ref().map(|(_, counters)| counters);

    let mut interfaces = Vec::with_capacity(counters.len());
    let mut total = NetCounters::default();
    let mut previous_total = NetCounters::default();
    for interface in &counters {
        let old = previous_counters.and_then(|counters| counters.get(&interface.name));
        let rx_rate = old
            .zip(elapsed)
            .map(|(old, elapsed)| rate_per_sec(interface.counters.rx_bytes, old.rx_bytes, elapsed));
        let tx_rate = old
            .zip(elapsed)
            .map(|(old, elapsed)| rate_per_sec(interface.counters.tx_bytes, old.tx_bytes, elapsed));
        interfaces.push(NetworkInterface {
            name: interface.name.to_owned(),
            rx_bytes: interface.counters.rx_bytes,
            tx_bytes: interface.counters.tx_bytes,
            rx_packets: interface.counters.rx_packets,
            tx_packets: interface.counters.tx_packets,
            rx_bytes_per_sec: rx_rate,
            tx_bytes_per_sec: tx_rate,
        });
        if interface.name == "lo" {
            continue;
        }
        total.rx_bytes = total.rx_bytes.saturating_add(interface.counters.rx_bytes);
        total.tx_bytes = total.tx_bytes.saturating_add(interface.counters.tx_bytes);
        total.rx_packets = total
            .rx_packets
            .saturating_add(interface.counters.rx_packets);
        total.tx_packets = total
            .tx_packets
            .saturating_add(interface.counters.tx_packets);
        if let Some(old) = old {
            previous_total.rx_bytes = previous_total.rx_bytes.saturating_add(old.rx_bytes);
            previous_total.tx_bytes = previous_total.tx_bytes.saturating_add(old.tx_bytes);
        }
    }
    let (rx_total_rate, tx_total_rate) = match (previous_counters, elapsed) {
        (Some(_), Some(elapsed)) => (
            Some(rate_per_sec(
                total.rx_bytes,
                previous_total.rx_bytes,
                elapsed,
            )),
            Some(rate_per_sec(
                total.tx_bytes,
                previous_total.tx_bytes,
                elapsed,
            )),
        ),
        _ => (None, None),
    };
    let rates_reason = if elapsed.is_none() {
        Some("first network sample; byte rates are available on the next call".to_owned())
    } else {
        None
    };
    Ok(NetworkInfo {
        interfaces,
        total: NetworkTotals {
            rx_bytes: total.rx_bytes,
            tx_bytes: total.tx_bytes,
            rx_packets: total.rx_packets,
            tx_packets: total.tx_packets,
            rx_bytes_per_sec: rx_total_rate,
            tx_bytes_per_sec: tx_total_rate,
        },
        rates_reason,
    })
}

fn parse_net_dev(contents: &str) -> Vec<NetInterfaceCounters> {
    contents
        .lines()
        .filter_map(|line| {
            let (name, values) = line.split_once(':')?;
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            let values: Vec<u64> = values
                .split_whitespace()
                .map(|value| value.parse().unwrap_or(0))
                .collect();
            if values.len() < 9 {
                return None;
            }
            let value = |index: usize| values.get(index).copied().unwrap_or(0);
            Some(NetInterfaceCounters {
                name: name.to_owned(),
                counters: NetCounters {
                    rx_bytes: value(0),
                    rx_packets: value(1),
                    tx_bytes: value(8),
                    tx_packets: value(9),
                },
            })
        })
        .collect()
}

fn rate_per_sec(current: u64, previous: u64, elapsed_seconds: f64) -> f64 {
    if elapsed_seconds <= 0.0 {
        return 0.0;
    }
    round1(current.saturating_sub(previous) as f64 / elapsed_seconds)
}

// ---------------------------------------------------------------------------
// Temperatures
// ---------------------------------------------------------------------------

fn read_temperatures() -> TemperatureInfo {
    let mut sensors = Vec::new();
    read_thermal_zones(&mut sensors);
    read_hwmon_sensors(&mut sensors);
    let reason = if sensors.is_empty() {
        Some(
            "no readable temperature input under /sys/class/thermal or /sys/class/hwmon".to_owned(),
        )
    } else {
        None
    };
    TemperatureInfo { sensors, reason }
}

fn read_thermal_zones(sensors: &mut Vec<TemperatureSensor>) {
    let Ok(entries) = std::fs::read_dir("/sys/class/thermal") else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("thermal_zone") {
            continue;
        }
        let directory = entry.path();
        let Some(millidegrees) = read_millidegrees(&directory.join("temp")) else {
            continue;
        };
        let label = std::fs::read_to_string(directory.join("type"))
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| name.into_owned());
        sensors.push(TemperatureSensor {
            source: "thermal".to_owned(),
            label,
            celsius: millidegrees_to_celsius(millidegrees),
        });
    }
}

fn read_hwmon_sensors(sensors: &mut Vec<TemperatureSensor>) {
    let Ok(entries) = std::fs::read_dir("/sys/class/hwmon") else {
        return;
    };
    for entry in entries.flatten() {
        let directory = entry.path();
        let chip = std::fs::read_to_string(directory.join("name"))
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let Ok(files) = std::fs::read_dir(&directory) else {
            continue;
        };
        for file in files.flatten() {
            let file_name = file.file_name();
            let file_name = file_name.to_string_lossy();
            if !file_name.starts_with("temp") || !file_name.ends_with("_input") {
                continue;
            }
            let Some(millidegrees) = read_millidegrees(&file.path()) else {
                continue;
            };
            let stem = file_name.trim_end_matches("_input");
            let label = std::fs::read_to_string(directory.join(format!("{stem}_label")))
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
                .or_else(|| chip.clone())
                .unwrap_or_else(|| stem.to_owned());
            sensors.push(TemperatureSensor {
                source: format!(
                    "hwmon:{}",
                    chip.clone().unwrap_or_else(|| "unknown".to_owned())
                ),
                label,
                celsius: millidegrees_to_celsius(millidegrees),
            });
        }
    }
}

fn read_millidegrees(path: &Path) -> Option<i64> {
    std::fs::read_to_string(path)
        .ok()?
        .trim()
        .parse::<i64>()
        .ok()
}

fn millidegrees_to_celsius(millidegrees: i64) -> f64 {
    (millidegrees as f64 / 100.0).round() / 10.0
}

// ---------------------------------------------------------------------------
// GPU
// ---------------------------------------------------------------------------

async fn gpu_info() -> GpuInfo {
    let Some(binary) = find_on_path("nvidia-smi") else {
        return GpuInfo::unavailable("nvidia-smi not found on PATH");
    };
    let args = [
        "--query-gpu=name,utilization.gpu,memory.total,memory.used,temperature.gpu",
        "--format=csv,noheader,nounits",
    ];
    let output = match run_command(&binary, &args, NVIDIA_TIMEOUT).await {
        Ok(Some(output)) => output,
        Ok(None) => {
            return GpuInfo::unavailable(format!(
                "nvidia-smi timed out after {}s",
                NVIDIA_TIMEOUT.as_secs()
            ));
        }
        Err(error) => {
            return GpuInfo::unavailable(format!("nvidia-smi failed to start: {error}"));
        }
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stderr = stderr.trim();
        let reason = if stderr.is_empty() {
            format!("nvidia-smi exited with {}", output.status)
        } else {
            format!("nvidia-smi failed: {stderr}")
        };
        return GpuInfo::unavailable(reason);
    }
    let devices = parse_gpu_rows(&String::from_utf8_lossy(&output.stdout));
    if devices.is_empty() {
        return GpuInfo::unavailable("nvidia-smi reported no GPUs");
    }
    let processes = query_compute_apps(&binary).await;
    GpuInfo {
        available: true,
        devices: Some(devices),
        processes,
        reason: None,
    }
}

async fn query_compute_apps(binary: &Path) -> Option<Vec<GpuProcess>> {
    let args = [
        "--query-compute-apps=pid,process_name,used_memory",
        "--format=csv,noheader,nounits",
    ];
    let output = match run_command(binary, &args, NVIDIA_APPS_TIMEOUT).await {
        Ok(Some(output)) => output,
        _ => return None,
    };
    if !output.status.success() {
        return None;
    }
    Some(parse_gpu_processes(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

async fn run_command(
    binary: &Path,
    args: &[&str],
    limit: Duration,
) -> std::io::Result<Option<std::process::Output>> {
    let mut command = tokio::process::Command::new(binary);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    match tokio::time::timeout(limit, command.output()).await {
        Ok(result) => result.map(Some),
        Err(_) => Ok(None),
    }
}

fn parse_gpu_rows(stdout: &str) -> Vec<GpuDevice> {
    stdout
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() {
                return None;
            }
            let fields: Vec<&str> = line.split(',').map(str::trim).collect();
            if fields.len() < 5 {
                return None;
            }
            let tail = fields.len() - 4;
            let name = fields[..tail].join(", ");
            if name.is_empty() {
                return None;
            }
            Some(GpuDevice {
                name,
                utilization_percent: parse_non_numeric(fields[tail]),
                memory_total_bytes: parse_non_numeric(fields[tail + 1]).and_then(mib_to_bytes),
                memory_used_bytes: parse_non_numeric(fields[tail + 2]).and_then(mib_to_bytes),
                temperature_celsius: parse_non_numeric(fields[tail + 3]),
            })
        })
        .collect()
}

fn parse_gpu_processes(stdout: &str) -> Vec<GpuProcess> {
    stdout
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(',').map(str::trim).collect();
            if fields.len() < 3 {
                return None;
            }
            let pid = fields.first()?.parse::<u32>().ok()?;
            let tail = fields.len() - 1;
            let name = fields[1..tail].join(", ");
            if name.is_empty() {
                return None;
            }
            Some(GpuProcess {
                pid,
                name,
                used_memory_bytes: parse_non_numeric(fields[tail]).and_then(mib_to_bytes),
            })
        })
        .collect()
}

fn parse_non_numeric(value: &str) -> Option<f64> {
    let value = value.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("[N/A]") || value.eq_ignore_ascii_case("N/A")
    {
        return None;
    }
    value.parse().ok()
}

fn mib_to_bytes(value: f64) -> Option<u64> {
    if value.is_finite() && value >= 0.0 {
        Some((value * 1024.0 * 1024.0).round() as u64)
    } else {
        None
    }
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

// ---------------------------------------------------------------------------
// Processes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct ProcTick {
    ticks: u64,
    at: Instant,
}

static PROCESS_CACHE: OnceLock<Mutex<HashMap<u32, ProcTick>>> = OnceLock::new();

fn process_cache() -> &'static Mutex<HashMap<u32, ProcTick>> {
    PROCESS_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn clock_ticks_per_second() -> f64 {
    static CLOCK_TICKS: OnceLock<f64> = OnceLock::new();
    *CLOCK_TICKS.get_or_init(|| {
        // SAFETY: sysconf is thread-safe and has no preconditions.
        let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if ticks > 0 { ticks as f64 } else { 100.0 }
    })
}

#[derive(Debug, Clone)]
struct ProcStat {
    name: String,
    state: char,
    ppid: u32,
    ticks: u64,
    threads: u64,
}

#[derive(Debug, Default)]
struct ProcStatus {
    name: Option<String>,
    state: Option<String>,
    uid: Option<u32>,
    rss_bytes: Option<u64>,
}

fn collect_processes(query: ProcessQuery) -> Result<ProcessList, ProbeError> {
    let entries = std::fs::read_dir("/proc")
        .map_err(|error| ProbeError::Unavailable(format!("cannot read /proc: {error}")))?;
    let now = Instant::now();
    let clock_ticks = clock_ticks_per_second();
    let mut processes = Vec::new();
    let mut seen = HashSet::new();
    let mut cache = lock(process_cache())?;
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let file_name = entry.file_name();
        let Some(pid) = file_name
            .to_str()
            .and_then(|value| value.parse::<u32>().ok())
        else {
            continue;
        };
        if pid == 0 {
            continue;
        }
        let Some(stat) = read_proc_stat(pid) else {
            continue;
        };
        let status = read_proc_status(pid);
        let cpu_percent = update_process_cpu(&mut cache, pid, stat.ticks, now, clock_ticks);
        seen.insert(pid);
        let process = build_process_info(pid, &stat, status.as_ref(), cpu_percent);
        if let Some(filter) = query.filter.as_deref()
            && !process_matches(&process, filter)
        {
            continue;
        }
        processes.push(process);
    }
    cache.retain(|pid, _| seen.contains(pid));
    drop(cache);
    match query.sort {
        ProcessSort::Cpu => processes.sort_by(|left, right| {
            right
                .cpu_percent
                .unwrap_or(0.0)
                .total_cmp(&left.cpu_percent.unwrap_or(0.0))
                .then_with(|| {
                    right
                        .rss_bytes
                        .unwrap_or(0)
                        .cmp(&left.rss_bytes.unwrap_or(0))
                })
                .then_with(|| left.pid.cmp(&right.pid))
        }),
        ProcessSort::Mem => processes.sort_by(|left, right| {
            right
                .rss_bytes
                .unwrap_or(0)
                .cmp(&left.rss_bytes.unwrap_or(0))
                .then_with(|| {
                    right
                        .cpu_percent
                        .unwrap_or(0.0)
                        .total_cmp(&left.cpu_percent.unwrap_or(0.0))
                })
                .then_with(|| left.pid.cmp(&right.pid))
        }),
    }
    processes.truncate(query.limit);
    Ok(ProcessList {
        processes,
        sampled_at: sampled_at(),
    })
}

fn build_process_info(
    pid: u32,
    stat: &ProcStat,
    status: Option<&ProcStatus>,
    cpu_percent: Option<f64>,
) -> ProcessInfo {
    let uid = status.and_then(|status| status.uid);
    ProcessInfo {
        pid,
        name: status
            .and_then(|status| status.name.clone())
            .unwrap_or_else(|| stat.name.clone()),
        user: uid.map(user_name),
        uid,
        state: status
            .and_then(|status| status.state.clone())
            .unwrap_or_else(|| stat.state.to_string()),
        rss_bytes: status.and_then(|status| status.rss_bytes),
        cpu_percent,
        cmdline: read_process_cmdline(pid),
    }
}

fn read_process_details(pid: u32) -> Result<ProcessDetails, ProbeError> {
    let stat = read_proc_stat_checked(pid)?;
    let status = read_proc_status(pid);
    let now = Instant::now();
    let cpu_percent = {
        let mut cache = lock(process_cache())?;
        update_process_cpu(&mut cache, pid, stat.ticks, now, clock_ticks_per_second())
    };
    let uid = status.as_ref().and_then(|status| status.uid);
    Ok(ProcessDetails {
        pid,
        name: status
            .as_ref()
            .and_then(|status| status.name.clone())
            .unwrap_or_else(|| stat.name.clone()),
        user: uid.map(user_name),
        uid,
        state: status
            .as_ref()
            .and_then(|status| status.state.clone())
            .unwrap_or_else(|| stat.state.to_string()),
        rss_bytes: status.as_ref().and_then(|status| status.rss_bytes),
        cpu_percent,
        cmdline: read_process_cmdline(pid),
        parent_pid: stat.ppid,
        threads: stat.threads,
    })
}

fn update_process_cpu(
    cache: &mut HashMap<u32, ProcTick>,
    pid: u32,
    ticks: u64,
    now: Instant,
    clock_ticks: f64,
) -> Option<f64> {
    let previous = cache.insert(pid, ProcTick { ticks, at: now })?;
    let elapsed = now.duration_since(previous.at).as_secs_f64();
    if elapsed <= 0.0 || clock_ticks <= 0.0 {
        return None;
    }
    let delta = ticks.saturating_sub(previous.ticks);
    Some(round1(delta as f64 / clock_ticks / elapsed * 100.0))
}

fn process_matches(process: &ProcessInfo, filter: &str) -> bool {
    let needle = filter.to_lowercase();
    if process.name.to_lowercase().contains(&needle) {
        return true;
    }
    process
        .cmdline
        .as_deref()
        .map(|cmdline| cmdline.to_lowercase().contains(&needle))
        .unwrap_or(false)
}

fn read_proc_stat(pid: u32) -> Option<ProcStat> {
    let contents = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    parse_proc_stat(&contents)
}

fn read_proc_stat_checked(pid: u32) -> Result<ProcStat, ProbeError> {
    let path = format!("/proc/{pid}/stat");
    let contents = std::fs::read_to_string(&path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => ProbeError::NotFound(format!("process {pid} not found")),
        std::io::ErrorKind::PermissionDenied => {
            ProbeError::Forbidden(format!("permission denied reading {path}"))
        }
        _ => ProbeError::Unavailable(format!("cannot read {path}: {error}")),
    })?;
    parse_proc_stat(&contents)
        .ok_or_else(|| ProbeError::Unavailable(format!("cannot parse {path}")))
}

fn parse_proc_stat(contents: &str) -> Option<ProcStat> {
    let open = contents.find('(')?;
    let close = contents.rfind(')')?;
    if close <= open {
        return None;
    }
    let name = contents[open + 1..close].to_owned();
    let rest: Vec<&str> = contents[close + 1..].split_whitespace().collect();
    let state = rest.first()?.chars().next()?;
    let ppid = rest.get(1)?.parse().ok()?;
    let utime: u64 = rest.get(11)?.parse().ok()?;
    let stime: u64 = rest.get(12)?.parse().ok()?;
    let threads: u64 = rest.get(17)?.parse().ok()?;
    Some(ProcStat {
        name,
        state,
        ppid,
        ticks: utime.saturating_add(stime),
        threads,
    })
}

fn read_proc_status(pid: u32) -> Option<ProcStatus> {
    let contents = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    Some(parse_proc_status(&contents))
}

fn parse_proc_status(contents: &str) -> ProcStatus {
    let mut status = ProcStatus::default();
    for line in contents.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Name" => {
                if !value.is_empty() {
                    status.name = Some(value.to_owned());
                }
            }
            "State" => {
                if let Some(state) = value.chars().next() {
                    status.state = Some(state.to_string());
                }
            }
            "Uid" => {
                status.uid = value
                    .split_whitespace()
                    .next()
                    .and_then(|uid| uid.parse().ok());
            }
            "VmRSS" => {
                status.rss_bytes = value
                    .split_whitespace()
                    .next()
                    .and_then(|kilobytes| kilobytes.parse::<u64>().ok())
                    .map(|kilobytes| kilobytes.saturating_mul(1024));
            }
            _ => {}
        }
    }
    status
}

fn read_process_cmdline(pid: u32) -> Option<String> {
    let bytes = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    if bytes.is_empty() {
        return None;
    }
    let joined = bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>()
        .join(" ");
    if joined.is_empty() {
        return None;
    }
    let masked = mask_secrets(&joined);
    Some(truncate_chars(&masked, MAX_CMDLINE_CHARS))
}

fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_owned()
    } else {
        value.chars().take(max).collect()
    }
}

fn user_name(uid: u32) -> String {
    users()
        .get(&uid)
        .cloned()
        .unwrap_or_else(|| uid.to_string())
}

fn users() -> &'static HashMap<u32, String> {
    static USERS: OnceLock<HashMap<u32, String>> = OnceLock::new();
    USERS.get_or_init(|| {
        let mut users = HashMap::new();
        if let Ok(contents) = std::fs::read_to_string("/etc/passwd") {
            for line in contents.lines() {
                let mut fields = line.split(':');
                let Some(name) = fields.next() else {
                    continue;
                };
                let Some(uid) = fields.nth(1).and_then(|value| value.parse::<u32>().ok()) else {
                    continue;
                };
                if !name.is_empty() {
                    users.entry(uid).or_insert_with(|| name.to_owned());
                }
            }
        }
        users
    })
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn percent(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        round1(part as f64 / total as f64 * 100.0)
    }
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_meminfo_into_bytes() {
        let sample = "\
MemTotal:       16384000 kB
MemFree:         1024000 kB
MemAvailable:    8192000 kB
Buffers:          512000 kB
Cached:          4096000 kB
SwapTotal:       2048000 kB
SwapFree:        1024000 kB
";
        let Some(memory) = parse_meminfo(sample) else {
            panic!("sample meminfo must parse");
        };
        assert_eq!(memory.total_bytes, 16_384_000 * 1024);
        assert_eq!(memory.available_bytes, 8_192_000 * 1024);
        assert_eq!(memory.free_bytes, 1_024_000 * 1024);
        assert_eq!(memory.cached_bytes, 4_096_000 * 1024);
        assert_eq!(memory.buffers_bytes, 512_000 * 1024);
        assert_eq!(memory.used_bytes, (16_384_000 - 8_192_000) * 1024);
        assert!((memory.used_percent - 50.0).abs() < 0.01);
        assert_eq!(memory.swap_total_bytes, 2_048_000 * 1024);
        assert_eq!(memory.swap_free_bytes, 1_024_000 * 1024);
        assert_eq!(memory.swap_used_bytes, 1_024_000 * 1024);
    }

    #[test]
    fn parses_net_dev_counters() {
        let sample = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 1000      10    0    0    0     0          0         0 2000      20    0    0    0     0       0          0
wlp3s0: 5000      50    1    2    0     0          0         4 7000      70    3    4    0     0       0          0
";
        let counters = parse_net_dev(sample);
        assert_eq!(counters.len(), 2);
        let Some(lo) = counters.iter().find(|interface| interface.name == "lo") else {
            panic!("lo must be present");
        };
        assert_eq!(lo.counters.rx_bytes, 1000);
        assert_eq!(lo.counters.tx_bytes, 2000);
        assert_eq!(lo.counters.rx_packets, 10);
        assert_eq!(lo.counters.tx_packets, 20);
        let Some(wifi) = counters.iter().find(|interface| interface.name == "wlp3s0") else {
            panic!("wlp3s0 must be present");
        };
        assert_eq!(wifi.counters.rx_bytes, 5000);
        assert_eq!(wifi.counters.tx_bytes, 7000);
        assert_eq!(wifi.counters.rx_packets, 50);
        assert_eq!(wifi.counters.tx_packets, 70);
    }

    #[test]
    fn converts_thermal_millidegrees() {
        assert!((millidegrees_to_celsius(42_000) - 42.0).abs() < f64::EPSILON);
        assert!((millidegrees_to_celsius(76_000) - 76.0).abs() < f64::EPSILON);
        assert!((millidegrees_to_celsius(-5_000) + 5.0).abs() < f64::EPSILON);
        assert!((millidegrees_to_celsius(0) - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn parses_cpu_stat_lines() {
        let sample = "\
cpu  100 2 50 1000 10 0 5 0 0 0
cpu0 50 1 25 500 5 0 2 0 0 0
intr 12345
";
        let times = parse_cpu_stat(sample);
        assert_eq!(times.len(), 2);
        assert_eq!(times[0].total(), 1167);
        assert_eq!(times[0].idle_total(), 1010);
        assert_eq!(times[1].total(), 583);
    }

    #[test]
    fn parses_proc_stat_deltas() {
        let sample = "1234 (my proc) S 1 1234 1234 0 -1 4194560 100 0 0 0 25 15 0 0 20 0 7 0";
        let Some(stat) = parse_proc_stat(sample) else {
            panic!("sample proc stat must parse");
        };
        assert_eq!(stat.name, "my proc");
        assert_eq!(stat.state, 'S');
        assert_eq!(stat.ppid, 1);
        assert_eq!(stat.ticks, 40);
        assert_eq!(stat.threads, 7);
    }
}
