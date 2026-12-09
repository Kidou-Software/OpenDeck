//! Infos du PC (processeur, mémoire, disque, réseau, GPU NVIDIA, batterie) et volume, relevés chaque seconde.

use crate::{config, win};
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::sync::{LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, System};

pub static STATS: LazyLock<Mutex<Value>> = LazyLock::new(|| Mutex::new(json!({})));
pub static VOLUME: LazyLock<Mutex<Option<Value>>> = LazyLock::new(|| Mutex::new(None));

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn which(exe: &str) -> Option<std::path::PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(exe)).find(|p| p.is_file())
}

fn gpu(smi: &std::path::Path) -> Option<Value> {
    let out = std::process::Command::new(smi)
        .args(["--query-gpu=utilization.gpu,temperature.gpu,memory.used,memory.total", "--format=csv,noheader,nounits"])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let v: Vec<f64> = s.lines().next()?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == 4).then(|| json!({"util": v[0], "temp": v[1], "mem_used": v[2], "mem_total": v[3]}))
}

pub fn start() {
    thread::spawn(|| {
        win::com();
        let Ok(mut sys) = System::new() else { return };
        sys.refresh_cpu_usage();
        let Ok(mut nets) = Networks::new_with_refreshed_list() else { return };
        let mut disks = Disks::new_with_refreshed_list().ok();
        let smi = which("nvidia-smi.exe");
        let mut last_gpu = None;
        let mut t = Instant::now();
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
        let mut n = 0u64;
        loop {
            thread::sleep(Duration::from_secs(1));
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            nets.refresh(true);
            if n % 10 == 0 {
                disks = Disks::new_with_refreshed_list().ok();
            }
            let dt = t.elapsed().as_secs_f64().max(0.1);
            t = Instant::now();
            let (down, up) = nets.iter().fold((0u64, 0u64), |(d, u), (_, x)| (d + x.received(), u + x.transmitted()));
            let (total, avail) = (sys.total_memory(), sys.available_memory());
            let disk = disks.iter().flat_map(|d| d.iter()).find(|d| d.mount_point().to_string_lossy().eq_ignore_ascii_case(&drive)).map(|d| {
                let (tot, free) = (d.total_space(), d.available_space());
                json!({"used": tot - free, "total": tot, "percent": r1((tot - free) as f64 * 100.0 / tot.max(1) as f64)})
            });
            let mut d = json!({
                "host": config::host(),
                "cpu": r1(sys.global_cpu_usage() as f64),
                "ram": {"used": total - avail, "total": total, "percent": r1((total - avail) as f64 * 100.0 / total.max(1) as f64)},
                "disk": disk,
                "net": {"down": down as f64 / dt, "up": up as f64 / dt},
                "uptime": System::uptime().unwrap_or(0),
                "time": chrono::Local::now().format("%H:%M").to_string(),
            });
            if let Some(b) = win::battery() {
                d["battery"] = b;
            }
            if let Some(smi) = &smi {
                if n % 2 == 0 {
                    last_gpu = gpu(smi);
                }
                d["gpu"] = last_gpu.clone().unwrap_or(Value::Null);
            }
            *STATS.lock().unwrap() = d;
            *VOLUME.lock().unwrap() = win::master();
            n += 1;
        }
    });
}
