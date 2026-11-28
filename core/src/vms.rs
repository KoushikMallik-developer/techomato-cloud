//! KVM/QEMU virtual machines through libvirt's CLI tools (virsh, virt-install, virt-clone).
use crate::cmd::{ApiResult, check_name, run};
use axum::{Json, extract::Path, http::StatusCode};
use serde::Deserialize;
use serde_json::{Map, Value, json};

const URI: &str = "qemu:///system";
pub const ISO_DIR: &str = "/var/lib/techomato/isos";

async fn virsh(args: &[&str]) -> ApiResult<String> {
    let mut a = vec!["-c", URI];
    a.extend_from_slice(args);
    run("virsh", &a).await
}

/// Parses `Key:   value` lines from `virsh dominfo`.
fn kv(s: &str) -> Map<String, Value> {
    s.lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_lowercase().replace(' ', "_"), Value::String(v.trim().to_string())))
        .collect()
}

pub async fn list() -> ApiResult<Json<Value>> {
    let names = virsh(&["list", "--all", "--name"]).await?;
    let mut vms = Vec::new();
    for name in names.lines().map(str::trim).filter(|n| !n.is_empty()) {
        let mut info = kv(&virsh(&["dominfo", name]).await.unwrap_or_default());
        info.insert("name".into(), json!(name));
        if let Ok(ip) = virsh(&["domifaddr", name]).await {
            let ips: Vec<&str> = ip.lines().skip(2).filter_map(|l| l.split_whitespace().nth(3)).collect();
            info.insert("ips".into(), json!(ips));
        }
        vms.push(Value::Object(info));
    }
    Ok(Json(json!(vms)))
}

pub async fn action(Path((name, act)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    check_name(&name)?;
    let n = name.as_str();
    let args: Vec<&str> = match act.as_str() {
        "start" | "shutdown" | "reboot" | "suspend" | "resume" => vec![act.as_str(), n],
        "force-stop" => vec!["destroy", n],
        "autostart-on" => vec!["autostart", n],
        "autostart-off" => vec!["autostart", "--disable", n],
        "delete" => {
            let _ = virsh(&["destroy", n]).await; // fine if already off
            vec!["undefine", n, "--remove-all-storage", "--snapshots-metadata", "--nvram"]
        }
        _ => return Err((StatusCode::BAD_REQUEST, format!("unknown action: {act}"))),
    };
    virsh(&args).await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct CreateReq {
    name: String,
    vcpus: u32,
    memory_mb: u32,
    disk_gb: u32,
    iso: Option<String>,
    os_variant: Option<String>,
    #[serde(default)]
    uefi: bool,
    cloud_image: Option<String>,
    ssh_key: Option<String>,
}

pub async fn create(Json(r): Json<CreateReq>) -> ApiResult<Json<Value>> {
    check_name(&r.name)?;
    if r.vcpus == 0 || r.memory_mb < 256 || r.disk_gb == 0 {
        return Err((StatusCode::BAD_REQUEST, "need vcpus ≥ 1, memory ≥ 256 MB, disk ≥ 1 GB".into()));
    }
    let mut args: Vec<String> = vec![
        "--connect".into(), URI.into(),
        "--name".into(), r.name.clone(),
        "--vcpus".into(), r.vcpus.to_string(),
        "--memory".into(), r.memory_mb.to_string(),
        "--osinfo".into(), r.os_variant.as_deref().filter(|s| !s.is_empty()).unwrap_or("detect=on,require=off").into(),
        "--network".into(), "network=default".into(),
        "--graphics".into(), "spice".into(),
        "--noautoconsole".into(),
    ];
    if let Some(v) = &r.os_variant { check_name(v)?; }
    if r.uefi {
        args.extend(["--boot".into(), "uefi".into()]);
    }
    let iso_path = |f: &str| -> ApiResult<String> {
        check_name(f)?;
        if f.contains('/') { return Err((StatusCode::BAD_REQUEST, "file name only".into())); }
        Ok(format!("{ISO_DIR}/{f}"))
    };
    if let Some(img) = r.cloud_image.as_deref().filter(|s| !s.is_empty()) {
        // Cloud image: copy-on-write disk backed by the image, configured by cloud-init.
        args.extend([
            "--disk".into(),
            format!("size={},backing_store={},bus=virtio", r.disk_gb, iso_path(img)?),
            "--import".into(),
        ]);
        let mut ci = String::from("disable=on");
        if let Some(key) = r.ssh_key.as_deref().filter(|s| !s.is_empty()) {
            if !key.starts_with("ssh-") && !key.starts_with("ecdsa-") {
                return Err((StatusCode::BAD_REQUEST, "invalid SSH public key".into()));
            }
            let path = format!("/var/lib/techomato/cloud-init/{}.pub", r.name);
            std::fs::create_dir_all("/var/lib/techomato/cloud-init")
                .and_then(|_| std::fs::write(&path, key.trim()))
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
            ci = format!("ssh-key={path}");
        }
        args.extend(["--cloud-init".into(), ci]);
    } else {
        args.extend(["--disk".into(), format!("size={},bus=virtio", r.disk_gb)]);
        match r.iso.as_deref().filter(|s| !s.is_empty()) {
            Some(iso) => args.extend(["--cdrom".into(), iso_path(iso)?]),
            None => args.extend(["--pxe".into()]),
        }
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run("virt-install", &refs).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn clone(Path(name): Path<String>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let new = b["name"].as_str().unwrap_or_default();
    check_name(&name)?;
    check_name(new)?;
    run("virt-clone", &["--connect", URI, "--original", &name, "--name", new, "--auto-clone"]).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn snapshots(Path(name): Path<String>) -> ApiResult<Json<Value>> {
    check_name(&name)?;
    let out = virsh(&["snapshot-list", &name, "--name"]).await?;
    Ok(Json(json!(out.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>())))
}

pub async fn snapshot_action(Path((name, snap, act)): Path<(String, String, String)>) -> ApiResult<Json<Value>> {
    check_name(&name)?;
    check_name(&snap)?;
    let args: Vec<&str> = match act.as_str() {
        "create" => vec!["snapshot-create-as", &name, &snap],
        "revert" => vec!["snapshot-revert", &name, &snap],
        "delete" => vec!["snapshot-delete", &name, &snap],
        _ => return Err((StatusCode::BAD_REQUEST, format!("unknown action: {act}"))),
    };
    virsh(&args).await?;
    Ok(Json(json!({ "ok": true })))
}

/// ISO and cloud images available to new VMs.
pub async fn isos() -> Json<Value> {
    let files: Vec<String> = std::fs::read_dir(ISO_DIR)
        .map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    Json(json!({ "dir": ISO_DIR, "files": files }))
}

pub async fn os_variants() -> Json<Value> {
    let out = run("virt-install", &["--osinfo", "list"]).await.unwrap_or_default();
    Json(json!(out.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>()))
}
