//! Block devices, SMART health, LVM and software RAID.
use crate::cmd::{ApiResult, check_name, run};
use axum::{Json, extract::Path, http::StatusCode};
use serde_json::{Value, json};

fn bad(m: impl Into<String>) -> (StatusCode, String) { (StatusCode::BAD_REQUEST, m.into()) }

pub async fn overview() -> Json<Value> {
    let lsblk = run("lsblk", &["-J", "-b", "-o", "NAME,PATH,SIZE,TYPE,MOUNTPOINTS,FSTYPE,MODEL,SERIAL,ROTA,TRAN"]).await.ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok()).map(|v| v["blockdevices"].clone()).unwrap_or(json!([]));
    let mut smart = serde_json::Map::new();
    for d in lsblk.as_array().into_iter().flatten().filter(|d| d["type"] == "disk") {
        let path = d["path"].as_str().unwrap_or_default();
        // smartctl exits non-zero for warnings too, so read its JSON regardless of status
        if let Ok(o) = tokio::process::Command::new("smartctl").args(["-j", "-H", "-A", path]).output().await {
            if let Ok(v) = serde_json::from_slice::<Value>(&o.stdout) {
                smart.insert(path.into(), json!({
                    "passed": v["smart_status"]["passed"],
                    "temperature": v["temperature"]["current"],
                    "power_on_hours": v["power_on_time"]["hours"],
                }));
            }
        }
    }
    let vgs = run("vgs", &["--reportformat", "json", "--units", "b", "--nosuffix"]).await.ok().and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .map(|v| v["report"][0]["vg"].clone()).unwrap_or(json!([]));
    let lvs = run("lvs", &["--reportformat", "json", "--units", "b", "--nosuffix", "-o", "lv_name,vg_name,lv_size,lv_path,data_percent,lv_attr"]).await.ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok()).map(|v| v["report"][0]["lv"].clone()).unwrap_or(json!([]));
    let raid = std::fs::read_to_string("/proc/mdstat").ok().filter(|s| s.contains("md"));
    Json(json!({ "devices": lsblk, "smart": smart, "volume_groups": vgs, "logical_volumes": lvs, "raid": raid }))
}

fn size_arg(s: &str) -> ApiResult<()> {
    let ok = s.len() > 1 && s[..s.len() - 1].chars().all(|c| c.is_ascii_digit() || c == '.') && s.ends_with(['M', 'G', 'T', 'm', 'g', 't']);
    if ok { Ok(()) } else { Err(bad("size like 20G")) }
}

/// Creates a logical volume, formats it ext4 and mounts it under /srv/<name> (persisted in fstab).
pub async fn create_lv(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let (vg, name, size) = (b["vg"].as_str().unwrap_or_default(), b["name"].as_str().unwrap_or_default(), b["size"].as_str().unwrap_or_default());
    check_name(vg)?;
    if !crate::apps::valid_app_name(name) { return Err(bad("name: lowercase letters, digits and dashes")); }
    size_arg(size)?;
    run("lvcreate", &["-y", "-L", size, "-n", name, vg]).await?;
    let dev = format!("/dev/{vg}/{name}");
    run("mkfs.ext4", &["-q", &dev]).await?;
    let mnt = format!("/srv/{name}");
    std::fs::create_dir_all(&mnt).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    // append only: never rewrite the lines the server needs to boot
    let mut f = std::fs::OpenOptions::new().append(true).open("/etc/fstab").map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let sep = if std::fs::read("/etc/fstab").is_ok_and(|b| b.last().is_some_and(|c| *c != b'\n')) { "\n" } else { "" };
    std::io::Write::write_all(&mut f, format!("{sep}{dev} {mnt} ext4 defaults,nofail 0 2\n").as_bytes()).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    run("mount", &[&mnt]).await?;
    Ok(Json(json!({ "device": dev, "mounted_at": mnt })))
}

/// Grows a logical volume and its filesystem online.
pub async fn resize_lv(Path((vg, name)): Path<(String, String)>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    check_name(&vg)?;
    check_name(&name)?;
    let size = b["size"].as_str().unwrap_or_default();
    size_arg(size)?;
    run("lvextend", &["-r", "-L", size, &format!("{vg}/{name}")]).await?;
    Ok(Json(json!({ "ok": true })))
}

/// LVM snapshot of a logical volume.
pub async fn snapshot_lv(Path((vg, name)): Path<(String, String)>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    check_name(&vg)?;
    check_name(&name)?;
    let size = b["size"].as_str().unwrap_or("5G");
    size_arg(size)?;
    let snap = format!("{name}-snap-{}", crate::store::now());
    run("lvcreate", &["-y", "-s", "-L", size, "-n", &snap, &format!("{vg}/{name}")]).await?;
    Ok(Json(json!({ "snapshot": snap })))
}

#[cfg(test)]
mod tests {
    #[test]
    fn sizes() {
        assert!(super::size_arg("20G").is_ok() && super::size_arg("1.5T").is_ok());
        assert!(super::size_arg("-L").is_err() && super::size_arg("G").is_err() && super::size_arg("20").is_err());
    }
}
