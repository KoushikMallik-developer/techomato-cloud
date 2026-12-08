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
        info.insert("template".into(), json!(virsh(&["desc", name, "--title"]).await.unwrap_or_default().trim() == "techomato-template"));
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

fn iso_file(f: &str) -> ApiResult<String> {
    check_name(f)?;
    if f.contains('/') || f.starts_with('.') { return Err((StatusCode::BAD_REQUEST, "file name only".into())); }
    Ok(format!("{ISO_DIR}/{f}"))
}

/// Downloads an ISO or cloud image in the background (systemd unit techomato-iso).
pub async fn iso_download(Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    let url = b["url"].as_str().unwrap_or_default().trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.contains(char::is_whitespace) { return Err((StatusCode::BAD_REQUEST, "Enter an http(s) URL".into())); }
    let guess = url.split('?').next().unwrap_or_default().rsplit('/').next().unwrap_or_default();
    let name = b["file"].as_str().filter(|f| !f.is_empty()).unwrap_or(guess);
    let path = iso_file(name)?;
    // VMs made from a cloud image keep reading it: replacing it under them corrupts their disks
    if std::path::Path::new(&path).exists() { return Err((StatusCode::CONFLICT, format!("{name} is already in the library. Delete it first or choose another name."))); }
    let _ = std::fs::create_dir_all(ISO_DIR);
    crate::ops::detached("techomato-iso", &["curl", "-fL", "--retry", "3", "-o", &path, "--", url]).await?;
    Ok(Json(json!({ "started": true, "file": name })))
}

pub async fn iso_status() -> Json<Value> {
    Json(json!({ "downloading": crate::ops::unit_active("techomato-iso").await, "log": crate::ops::unit_log("techomato-iso").await }))
}

/// Whether `qemu-img info --output=json` of a VM disk names `image` as the file it reads from.
fn backed_by(info: &str, image: &str) -> bool {
    let v: Value = serde_json::from_str(info).unwrap_or_default();
    [&v["backing-filename"], &v["full-backing-filename"]].iter().any(|b| b.as_str() == Some(image))
}

/// The VM disk that still reads from this image, if any.
async fn disk_using(image: &str) -> Option<String> {
    let disks = std::fs::read_dir("/var/lib/libvirt/images").ok()?;
    for disk in disks.filter_map(|e| e.ok()).map(|e| e.path().to_string_lossy().into_owned()) {
        // -U: a running VM holds a lock on its disk; reading the header is still safe
        if run("qemu-img", &["info", "-U", "--output=json", &disk]).await.is_ok_and(|i| backed_by(&i, image)) { return Some(disk); }
    }
    None
}

pub async fn iso_delete(Path(file): Path<String>) -> ApiResult<Json<Value>> {
    let path = iso_file(&file)?;
    if let Some(disk) = disk_using(&path).await {
        return Err((StatusCode::CONFLICT, format!("A VM disk ({disk}) is built on {file}. Delete that VM first, or it can no longer start.")));
    }
    std::fs::remove_file(path).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}

/// Raw counters per running VM (CPU time, memory, disk and network bytes); the UI turns them into rates.
pub async fn stats() -> ApiResult<Json<Value>> {
    let out = virsh(&["domstats", "--raw", "--cpu-total", "--balloon", "--block", "--interface", "--vcpu"]).await?;
    Ok(Json(json!({ "ts": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0), "vms": parse_domstats(&out) })))
}

fn parse_domstats(s: &str) -> Map<String, Value> {
    let mut out = Map::new();
    let mut cur: Option<String> = None;
    for l in s.lines() {
        if let Some(n) = l.strip_prefix("Domain: ") {
            let n = n.trim().trim_matches('\'').to_string();
            out.insert(n.clone(), json!({ "cpu_ns": 0u64, "vcpus": 0u64, "mem_kb": 0u64, "mem_used_kb": 0u64, "rd_bytes": 0u64, "wr_bytes": 0u64, "rx_bytes": 0u64, "tx_bytes": 0u64 }));
            cur = Some(n);
            continue;
        }
        let (Some(name), Some((k, v))) = (&cur, l.trim().split_once('=')) else { continue };
        let Ok(v) = v.parse::<u64>() else { continue };
        let e = &mut out[name];
        let add = |e: &mut Value, key: &str| e[key] = json!(e[key].as_u64().unwrap_or(0) + v);
        match k {
            "cpu.time" => e["cpu_ns"] = json!(v),
            "vcpu.current" => e["vcpus"] = json!(v),
            "balloon.current" => e["mem_kb"] = json!(v),
            "balloon.rss" => e["mem_used_kb"] = json!(v),
            _ if k.starts_with("block.") && k.ends_with(".rd.bytes") => add(e, "rd_bytes"),
            _ if k.starts_with("block.") && k.ends_with(".wr.bytes") => add(e, "wr_bytes"),
            _ if k.starts_with("net.") && k.ends_with(".rx.bytes") => add(e, "rx_bytes"),
            _ if k.starts_with("net.") && k.ends_with(".tx.bytes") => add(e, "tx_bytes"),
            _ => {}
        }
    }
    out
}

/// PCI GPUs (and their audio functions) that can be passed through, with IOMMU status.
pub async fn gpus() -> ApiResult<Json<Value>> {
    let ids = virsh(&["nodedev-list", "--cap", "pci"]).await?;
    let mut out = vec![];
    for id in ids.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let xml = virsh(&["nodedev-dumpxml", id]).await.unwrap_or_default();
        let class = tag(&xml, "class").unwrap_or_default();
        if !(class.starts_with("0x03") || class.starts_with("0x0403")) { continue; }
        out.push(json!({
            "id": id, "class": if class.starts_with("0x03") { "display" } else { "audio" },
            "product": tag(&xml, "product"), "vendor": tag(&xml, "vendor"),
            "driver": xml.split("<driver>").nth(1).and_then(|d| tag(d, "name")),
            "iommu_group": xml.split("<iommuGroup number='").nth(1).and_then(|s| s.split('\'').next()),
        }));
    }
    let iommu = std::fs::read_dir("/sys/kernel/iommu_groups").map(|d| d.count() > 0).unwrap_or(false);
    Ok(Json(json!({ "devices": out, "iommu": iommu })))
}

/// Text of the first <name ...>text</name> element.
fn tag(xml: &str, name: &str) -> Option<String> {
    let start = xml.find(&format!("<{name}"))?;
    let rest = &xml[start..];
    let body = &rest[rest.find('>')? + 1..];
    Some(body[..body.find(&format!("</{name}>"))?].trim().to_string())
}

/// hostdev XML for a node device id like pci_0000_01_00_0 (managed: libvirt binds vfio-pci itself).
fn hostdev_xml(id: &str) -> Option<String> {
    let p: Vec<&str> = id.strip_prefix("pci_")?.split('_').collect();
    if p.len() != 4 || !p.iter().all(|x| x.chars().all(|c| c.is_ascii_hexdigit())) { return None; }
    Some(format!("<hostdev mode='subsystem' type='pci' managed='yes'><source><address domain='0x{}' bus='0x{}' slot='0x{}' function='0x{}'/></source></hostdev>", p[0], p[1], p[2], p[3]))
}

/// Attaches or detaches a PCI device (takes effect on the VM's next start).
pub async fn gpu(Path((name, act)): Path<(String, String)>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    check_name(&name)?;
    let xml = hostdev_xml(b["device"].as_str().unwrap_or_default()).ok_or((StatusCode::BAD_REQUEST, "invalid device".to_string()))?;
    let file = std::env::temp_dir().join(format!("tc-hostdev-{name}.xml"));
    std::fs::write(&file, xml).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let f = file.to_string_lossy().into_owned();
    let cmd = match act.as_str() { "attach" => "attach-device", "detach" => "detach-device", _ => return Err((StatusCode::BAD_REQUEST, "attach or detach".into())) };
    let r = virsh(&[cmd, &name, &f, "--config"]).await;
    let _ = std::fs::remove_file(&file);
    r?;
    Ok(Json(json!({ "ok": true })))
}

/// Moves a VM to another libvirt host over SSH (root's SSH key must be trusted there). Runs in the background.
pub async fn migrate(Path(name): Path<String>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    check_name(&name)?;
    let host = b["host"].as_str().unwrap_or_default();
    if host.is_empty() || host.starts_with('-') || !host.chars().all(|c| c.is_ascii_alphanumeric() || ".-_@:".contains(c)) { return Err((StatusCode::BAD_REQUEST, "Enter a host like root@10.0.0.5".into())); }
    let dest = format!("qemu+ssh://{host}/system");
    let mut cmd = vec!["virsh", "-c", URI, "migrate", "--persistent", "--undefinesource", "--copy-storage-all", "--verbose"];
    if b["live"].as_bool().unwrap_or(true) { cmd.push("--live"); }
    cmd.extend([name.as_str(), dest.as_str()]);
    crate::ops::detached(&format!("techomato-migrate-{name}"), &cmd).await?;
    Ok(Json(json!({ "started": true })))
}

pub async fn migrate_status(Path(name): Path<String>) -> ApiResult<Json<Value>> {
    check_name(&name)?;
    let unit = format!("techomato-migrate-{name}");
    Ok(Json(json!({ "running": crate::ops::unit_active(&unit).await, "log": crate::ops::unit_log(&unit).await })))
}

/// Marks a VM as a template (shown separately; new VMs are cloned from it).
pub async fn set_template(Path(name): Path<String>, Json(b): Json<Value>) -> ApiResult<Json<Value>> {
    check_name(&name)?;
    let title = if b["template"].as_bool().unwrap_or(true) { "techomato-template" } else { "" };
    virsh(&["desc", &name, "--config", "--title", title]).await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_vms_built_on_an_image() {
        let info = r#"{"filename": "/var/lib/libvirt/images/web.qcow2", "backing-filename": "/var/lib/techomato/isos/noble.img"}"#;
        assert!(super::backed_by(info, "/var/lib/techomato/isos/noble.img"));
        assert!(!super::backed_by(info, "/var/lib/techomato/isos/other.img"));
        assert!(!super::backed_by(r#"{"filename": "/var/lib/libvirt/images/win.qcow2"}"#, "/var/lib/techomato/isos/noble.img"));
    }

    use super::*;

    #[test]
    fn domstats_and_hostdev() {
        let s = parse_domstats("Domain: 'web'\n  cpu.time=5000\n  balloon.current=2048\n  block.0.rd.bytes=10\n  block.1.rd.bytes=5\n  net.0.rx.bytes=7\n\nDomain: 'db'\n  cpu.time=1\n");
        assert_eq!(s["web"]["cpu_ns"], 5000);
        assert_eq!(s["web"]["rd_bytes"], 15);
        assert_eq!(s["db"]["cpu_ns"], 1);
        assert_eq!(hostdev_xml("pci_0000_01_00_0").unwrap(), "<hostdev mode='subsystem' type='pci' managed='yes'><source><address domain='0x0000' bus='0x01' slot='0x00' function='0x0'/></source></hostdev>");
        assert!(hostdev_xml("pci_0000_01_00_0'/>").is_none());
        assert_eq!(tag("<device><class>0x030000</class></device>", "class").as_deref(), Some("0x030000"));
    }
}
