//! Long-term metrics (1-minute averages kept 31 days) and performance reports.
use crate::store::{Store, data_dir, now};
use crate::system::SharedMonitor;
use axum::{Json, extract::{Query, State}};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Write;

const KEEP_DAYS: u64 = 31;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Point { pub ts: u64, pub cpu: f32, pub mem: f32, pub disk: f32, pub rx: u64, pub tx: u64, pub load: f64, pub temp: Option<f32> }

fn dir() -> std::path::PathBuf { data_dir().join("metrics") }

/// Percent used on the system disk.
pub fn root_disk() -> Option<f32> {
    sysinfo::Disks::new_with_refreshed_list().ok().and_then(|d| {
        let x = d.iter().find(|x| x.mount_point() == std::path::Path::new("/")).or(d.iter().next())?;
        Some((x.total_space() - x.available_space()) as f32 / x.total_space().max(1) as f32 * 100.0)
    })
}

/// Appends one averaged point per minute to metrics/<day>.jsonl and prunes old days.
pub async fn record(m: SharedMonitor) {
    let _ = std::fs::create_dir_all(dir());
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        let p = {
            let mon = m.lock().unwrap();
            let last: Vec<_> = mon.history.iter().rev().take(30).collect();
            if last.is_empty() { continue; }
            let n = last.len() as f32;
            Point {
                ts: now(),
                cpu: last.iter().map(|s| s.cpu).sum::<f32>() / n,
                mem: last.iter().map(|s| s.mem_used as f32 / s.mem_total.max(1) as f32 * 100.0).sum::<f32>() / n,
                disk: 0.0,
                rx: last.iter().map(|s| s.net_rx).sum::<u64>() / last.len() as u64,
                tx: last.iter().map(|s| s.net_tx).sum::<u64>() / last.len() as u64,
                load: last[0].load[0],
                temp: last[0].cpu_temp,
            }
        };
        let p = Point { disk: tokio::task::spawn_blocking(root_disk).await.ok().flatten().unwrap_or(0.0), ..p };
        let day = p.ts / 86400;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir().join(format!("{day}.jsonl"))) {
            let _ = writeln!(f, "{}", serde_json::to_string(&p).unwrap_or_default());
        }
        if let Ok(rd) = std::fs::read_dir(dir()) {
            for e in rd.filter_map(|e| e.ok()) {
                let old = e.file_name().to_string_lossy().trim_end_matches(".jsonl").parse::<u64>().is_ok_and(|d| d + KEEP_DAYS < day);
                if old { let _ = std::fs::remove_file(e.path()); }
            }
        }
    }
}

fn load(hours: u64) -> Vec<Point> {
    let since = now().saturating_sub(hours * 3600);
    let mut out = Vec::new();
    for day in since / 86400..=now() / 86400 {
        let text = std::fs::read_to_string(dir().join(format!("{day}.jsonl"))).unwrap_or_default();
        out.extend(text.lines().filter_map(|l| serde_json::from_str::<Point>(l).ok()).filter(|p| p.ts >= since));
    }
    out
}

/// Averages consecutive points so a chart never gets more than `max` of them.
fn downsample(points: Vec<Point>, max: usize) -> Vec<Point> {
    if points.len() <= max { return points; }
    let size = points.len().div_ceil(max);
    points.chunks(size).map(|c| {
        let n = c.len() as f32;
        Point {
            ts: c[0].ts,
            cpu: c.iter().map(|p| p.cpu).sum::<f32>() / n,
            mem: c.iter().map(|p| p.mem).sum::<f32>() / n,
            disk: c.iter().map(|p| p.disk).fold(0.0, f32::max),
            rx: c.iter().map(|p| p.rx).sum::<u64>() / c.len() as u64,
            tx: c.iter().map(|p| p.tx).sum::<u64>() / c.len() as u64,
            load: c.iter().map(|p| p.load).fold(0.0, f64::max),
            temp: c.iter().filter_map(|p| p.temp).reduce(f32::max),
        }
    }).collect()
}

/// The readings a report counts: from `start`, and after a reset only those whose whole minute came later
/// (a reading is stamped at the end of the minute it averages).
fn counted(mut points: Vec<Point>, start: u64, reset: u64) -> Vec<Point> {
    let from = if reset == 0 { start } else { start.max(reset.saturating_add(60)) };
    points.retain(|p| p.ts >= from);
    points
}

/// None, shown as "—", when there are no readings.
fn average(points: &[Point], f: fn(&Point) -> f32) -> Option<f32> {
    (!points.is_empty()).then(|| points.iter().map(f).sum::<f32>() / points.len() as f32)
}

#[derive(Deserialize)]
pub struct Range { hours: Option<u64>, since: Option<u64> }

pub async fn history(Query(r): Query<Range>) -> Json<Value> {
    let hours = r.hours.unwrap_or(24).clamp(1, KEEP_DAYS * 24);
    Json(json!(downsample(tokio::task::spawn_blocking(move || load(hours)).await.unwrap_or_default(), 400)))
}

/// Averages, peaks, traffic totals, uptime per check and alert counts for a period.
pub async fn report(State(s): State<Store>, Query(r): Query<Range>) -> Json<Value> {
    let hours = r.hours.unwrap_or(168).clamp(1, KEEP_DAYS * 24);
    // `since` is where the stats were last reset; older points stay on disk and in the charts
    let (start, reset) = (now().saturating_sub(hours * 3600), r.since.unwrap_or(0));
    let since = start.max(reset);
    let pts = counted(tokio::task::spawn_blocking(move || load(hours)).await.unwrap_or_default(), start, reset);
    let peak = |f: fn(&Point) -> f32| pts.iter().max_by(|a, b| f(a).total_cmp(&f(b))).map(|p| json!({ "value": f(p), "ts": p.ts }));
    let tasks = s.lock().await.tasks.clone();
    let uptime: Vec<Value> = tasks.iter().filter(|t| t.kind == "uptime").map(|t| {
        let h: Vec<_> = t.history.iter().filter(|h| h.0 >= since).collect();
        let up = h.iter().filter(|h| h.1).count();
        json!({ "name": t.name, "url": crate::report::mask_url(&t.url), "checks": h.len(), "uptime": if h.is_empty() { Value::Null } else { json!(up as f64 / h.len() as f64 * 100.0) } })
    }).collect();
    let failures: usize = tasks.iter().filter(|t| t.kind != "uptime").map(|t| t.history.iter().filter(|h| h.0 >= since && !h.1).count()).sum();
    let deploys = s.lock().await.apps.values().flat_map(|a| a.deploys.iter().filter(|d| d.ts >= since).map(|d| d.status.clone()).collect::<Vec<_>>()).collect::<Vec<_>>();
    Json(json!({
        "hours": hours,
        "now": now(),
        "samples": pts.len(),
        "cpu": { "avg": average(&pts, |p| p.cpu), "peak": peak(|p| p.cpu) },
        "memory": { "avg": average(&pts, |p| p.mem), "peak": peak(|p| p.mem) },
        "disk": { "latest": pts.last().map(|p| p.disk), "start": pts.first().map(|p| p.disk) },
        "temperature": { "peak": pts.iter().filter_map(|p| p.temp).reduce(f32::max) },
        "network": { "received": pts.iter().map(|p| p.rx * 60).sum::<u64>(), "sent": pts.iter().map(|p| p.tx * 60).sum::<u64>() },
        "uptime": uptime,
        "task_failures": failures,
        "deploys": { "total": deploys.len(), "failed": deploys.iter().filter(|d| *d == "failed").count() },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_leaves_out_earlier_readings() {
        let pts = || [100, 1030, 1100].map(|ts| Point { ts, cpu: ts as f32, ..Default::default() }).to_vec();
        assert_eq!(counted(pts(), 50, 0).len(), 3);
        let after = counted(pts(), 50, 1000); // the reading at 1030 still averages time before the reset
        assert_eq!(average(&after, |p| p.cpu), Some(1100.0));
        assert_eq!(average(&counted(pts(), 50, u64::MAX), |p| p.cpu), None);
    }
    #[test]
    fn downsampling() {
        let pts: Vec<Point> = (0..1000).map(|i| Point { ts: i, cpu: (i % 10) as f32, ..Default::default() }).collect();
        let d = downsample(pts, 400);
        assert!(d.len() <= 400);
        assert!((d[0].cpu - 1.0).abs() < 0.01); // chunks of 3: (0+1+2)/3
    }
}
