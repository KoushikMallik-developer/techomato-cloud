use serde::Serialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use sysinfo::{Components, Disks, Gpus, Networks, ProcessesToUpdate, System};

const INTERVAL: Duration = Duration::from_secs(2);
const HISTORY: usize = 300; // 10 minutes at 2s

#[derive(Serialize, Clone, Default)]
pub struct Sample {
    pub ts: u64,
    pub cpu: f32,
    pub cores: Vec<f32>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    /// bytes/sec since previous sample
    pub net_rx: u64,
    pub net_tx: u64,
    pub disk_read: u64,
    pub disk_write: u64,
    pub cpu_temp: Option<f32>,
    pub gpus: Vec<GpuSample>,
    pub uptime: u64,
    pub load: [f64; 3],
}

#[derive(Serialize, Clone)]
pub struct GpuSample {
    pub model: String,
    pub usage: Option<f32>,
    pub mem_used: Option<u64>,
    pub mem_total: Option<u64>,
    pub temp: Option<f32>,
}

#[derive(Default)]
pub struct Monitor {
    pub history: VecDeque<Sample>,
    pub processes: Vec<Value>,
    /// Latest readings that have no history: every temperature sensor, each disk and network interface.
    pub details: Value,
}

pub type SharedMonitor = Arc<Mutex<Monitor>>;

/// Samples the machine every INTERVAL on a blocking thread and keeps a rolling history.
pub fn spawn_sampler(mon: SharedMonitor) {
    std::thread::spawn(move || {
        let mut sys = System::new_all().expect("sysinfo unsupported on this platform");
        let mut nets = Networks::new_with_refreshed_list().ok();
        let mut comps = Components::new_with_refreshed_list().ok();
        let mut gpus = Gpus::new_with_refreshed_list().ok();
        let mut drives = Disks::new_with_refreshed_list().ok();
        loop {
            std::thread::sleep(INTERVAL);
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            sys.refresh_processes(ProcessesToUpdate::All, true);
            let secs = INTERVAL.as_secs().max(1);

            let (mut rx, mut tx) = (0, 0);
            if let Some(n) = nets.as_mut() {
                n.refresh(true);
                for (name, d) in n.iter() {
                    if name.to_string_lossy() != "lo" {
                        rx += d.received();
                        tx += d.transmitted();
                    }
                }
            }
            let (mut dr, mut dw) = (0, 0);
            let mut procs: Vec<Value> = sys
                .processes()
                .values()
                .map(|p| {
                    let du = p.disk_usage();
                    dr += du.read_bytes;
                    dw += du.written_bytes;
                    json!({
                        "pid": p.pid().as_u32(),
                        "name": p.name().to_string_lossy(),
                        "cpu": p.cpu_usage(),
                        "mem": p.memory(),
                        "user": p.user_id().map(|u| u.to_string()),
                    })
                })
                .collect();
            procs.sort_by(|a, b| b["cpu"].as_f64().partial_cmp(&a["cpu"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
            procs.truncate(100);

            let cpu_temp = comps.as_mut().and_then(|c| {
                c.refresh(false);
                let cpu = c.iter().filter(|x| {
                    let l = x.label().to_lowercase();
                    l.contains("cpu") || l.contains("package") || l.contains("tctl") || l.contains("core")
                });
                cpu.filter_map(|x| x.temperature()).reduce(f32::max)
            });
            let gpu_temp = comps.as_ref().and_then(|c| {
                c.iter().filter(|x| {
                    let l = x.label().to_lowercase();
                    l.contains("gpu") || l.contains("amdgpu") || l.contains("nouveau") || l.contains("edge")
                }).filter_map(|x| x.temperature()).reduce(f32::max)
            });
            let gpus = gpus.as_mut().map(|g| {
                g.refresh(false);
                g.iter().map(|x| GpuSample {
                    model: x.model().or(x.vendor()).unwrap_or("GPU").to_string(),
                    usage: x.usage(),
                    mem_used: x.used_memory(),
                    mem_total: x.total_memory(),
                    temp: gpu_temp,
                }).collect()
            }).unwrap_or_default();

            let details = json!({
                "sensors": comps.as_ref().map(|c| sensors(c.iter().map(|x| (x.label(), x.temperature(), x.max(), x.critical())))).unwrap_or_default(),
                "interfaces": nets.as_ref().map(|n| n.iter().filter(|(name, _)| { let n = name.to_string_lossy(); n != "lo" && !n.starts_with("veth") }).map(|(name, d)| json!({
                    "name": name.to_string_lossy(), "rx": d.received() / secs, "tx": d.transmitted() / secs,
                    "rx_total": d.total_received(), "tx_total": d.total_transmitted(),
                })).collect::<Vec<_>>()).unwrap_or_default(),
                "disks": drives.as_mut().map(|d| {
                    d.refresh(true);
                    d.iter().filter(|x| !is_virtual_mount(&x.file_system().to_string_lossy(), &x.mount_point().to_string_lossy())).map(|x| json!({
                        "name": x.name().to_string_lossy(), "mount": x.mount_point().to_string_lossy(), "fs": x.file_system().to_string_lossy(),
                        "total": x.total_space(), "available": x.available_space(),
                        "read": x.usage().read_bytes / secs, "write": x.usage().written_bytes / secs,
                    })).collect::<Vec<_>>()
                }).unwrap_or_default(),
                "freq": sys.cpus().iter().map(|c| c.frequency()).collect::<Vec<_>>(),
                "processes": sys.processes().len(),
                "mem_available": sys.available_memory(),
                "mem_free": sys.free_memory(),
                "boot": System::boot_time().unwrap_or(0),
            });
            let load = System::load_average().map(|l| [l.one, l.five, l.fifteen]).unwrap_or_default();
            let s = Sample {
                ts: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
                cpu: sys.global_cpu_usage(),
                cores: sys.cpus().iter().map(|c| c.usage()).collect(),
                mem_used: sys.used_memory(),
                mem_total: sys.total_memory(),
                swap_used: sys.used_swap(),
                swap_total: sys.total_swap(),
                net_rx: rx / secs,
                net_tx: tx / secs,
                disk_read: dr / secs,
                disk_write: dw / secs,
                cpu_temp,
                gpus,
                uptime: System::uptime().unwrap_or(0),
                load,
            };
            let mut m = mon.lock().unwrap();
            if m.history.len() == HISTORY {
                m.history.pop_front();
            }
            m.history.push_back(s);
            m.processes = procs;
            m.details = details;
        }
    });
}

/// Every sensor with a reading, hottest first; NaN (a reading the kernel could not give) counts as none.
fn sensors<'a>(all: impl Iterator<Item = (&'a str, Option<f32>, Option<f32>, Option<f32>)>) -> Vec<Value> {
    let real = |t: Option<f32>| t.filter(|t| t.is_finite());
    let mut out: Vec<(f32, Value)> = all.filter_map(|(label, temp, max, critical)| {
        let t = real(temp)?;
        Some((t, json!({ "label": label, "temp": t, "max": real(max), "critical": real(critical) })))
    }).collect();
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().map(|(_, v)| v).collect()
}

fn is_virtual_mount(fs: &str, mount: &str) -> bool {
    ["overlay", "squashfs", "tmpfs", "devtmpfs", "nsfs", "fuse.lxcfs"].contains(&fs)
        || ["/var/lib/docker/", "/var/lib/containers/", "/snap/", "/run/user/", "/run/snapd/", "/run/docker/"].iter().any(|p| mount.starts_with(p))
}

/// Static hardware / OS facts, gathered on request.
pub fn info() -> Value {
    let sys = System::new_all().ok();
    let cpu = sys.as_ref().and_then(|s| s.cpus().first().map(|c| c.brand().trim().to_string()));
    let disks: Vec<Value> = Disks::new_with_refreshed_list()
        .map(|d| {
            d.iter()
                // container layers and snap images are views of a real drive, not drives of their own
                .filter(|d| !is_virtual_mount(&d.file_system().to_string_lossy(), &d.mount_point().to_string_lossy()))
                .map(|d| json!({
                    "name": d.name().to_string_lossy(),
                    "mount": d.mount_point().to_string_lossy(),
                    "fs": d.file_system().to_string_lossy(),
                    "kind": format!("{:?}", d.kind()),
                    "total": d.total_space(),
                    "available": d.available_space(),
                    "removable": d.is_removable(),
                }))
                .collect()
        })
        .unwrap_or_default();
    let networks: Vec<Value> = Networks::new_with_refreshed_list()
        .map(|n| {
            n.iter()
                .map(|(name, d)| json!({
                    "name": name.to_string_lossy(),
                    "mac": d.mac_address().to_string(),
                    "ips": d.ip_networks().iter().map(|ip| format!("{}/{}", ip.addr, ip.prefix)).collect::<Vec<_>>(),
                    "rx_total": d.total_received(),
                    "tx_total": d.total_transmitted(),
                }))
                .collect()
        })
        .unwrap_or_default();
    let gpus: Vec<Value> = Gpus::new_with_refreshed_list()
        .map(|g| g.iter().map(|x| json!({"vendor": x.vendor(), "model": x.model(), "memory": x.total_memory()})).collect())
        .unwrap_or_default();
    json!({
        "hostname": System::host_name().ok(),
        "os": System::long_os_version().ok(),
        "kernel": System::kernel_version().ok(),
        "arch": std::env::consts::ARCH,
        "cpu": cpu,
        "cores_logical": sys.as_ref().map(|s| s.cpus().len()),
        "cores_physical": System::physical_core_count().ok(),
        "mem_total": sys.as_ref().map(|s| s.total_memory()),
        "disks": disks,
        "networks": networks,
        "gpus": gpus,
        "virtualization": virtualization(),
        "core_version": env!("CARGO_PKG_VERSION"),
    })
}

/// Whether the CPU exposes VT-x / AMD-V and /dev/kvm exists.
fn virtualization() -> Value {
    let flags = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    json!({
        "cpu_support": flags.contains(" vmx") || flags.contains(" svm"),
        "kvm": std::path::Path::new("/dev/kvm").exists(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn sensors_skip_missing_readings_and_sort_hottest_first() {
        let s = super::sensors([("acpitz", Some(40.0), None, Some(f32::NAN)), ("nvme", None, None, None), ("coretemp Package id 0", Some(61.5), Some(70.0), Some(100.0)), ("bad", Some(f32::NAN), None, None)].into_iter());
        assert_eq!(s.len(), 2);
        assert_eq!(s[0]["label"], "coretemp Package id 0");
        assert_eq!(s[0]["critical"], 100.0);
        assert!(s[1]["critical"].is_null());
    }

    #[test]
    fn hides_container_and_snap_mounts() {
        assert!(super::is_virtual_mount("overlay", "/var/lib/docker/rootfs/overlayfs/abc"));
        assert!(super::is_virtual_mount("squashfs", "/snap/core/1"));
        assert!(!super::is_virtual_mount("ext4", "/"));
        assert!(!super::is_virtual_mount("vfat", "/boot/efi"));
        assert!(!super::is_virtual_mount("ext4", "/mnt/data"));
        assert!(!super::is_virtual_mount("ext4", "/run/media/me/usb"));
    }
}
