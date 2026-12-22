//! Construction, hardware and storage (D07 to D09).

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use kb_core::{Error, HardwareTier, ModelHub, canonical_path};
use kb_hub::LocalModelHub;
use support::*;

/// Trimmed standard output of `program` with `args`.
fn run(program: &str, args: &[&str]) -> String {
    let output = Command::new(program).args(args).output().unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

#[cfg(windows)]
fn powershell(command: &str) -> String {
    run(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-Command", command],
    )
}

/// Physical memory as the operating system reports it, independent of the hub.
#[cfg(windows)]
fn total_memory() -> u64 {
    powershell("(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory")
        .parse()
        .unwrap()
}

#[cfg(not(windows))]
fn total_memory() -> u64 {
    run("sysctl", &["-n", "hw.memsize"]).parse().unwrap()
}

/// Logical processors as the operating system reports them, independent of the hub.
#[cfg(windows)]
fn logical_processors() -> u32 {
    std::env::var("NUMBER_OF_PROCESSORS")
        .unwrap()
        .parse()
        .unwrap()
}

#[cfg(not(windows))]
fn logical_processors() -> u32 {
    run("sysctl", &["-n", "hw.logicalcpu"]).parse().unwrap()
}

/// Bytes free for the user on the volume of `dir`, independent of the hub.
#[cfg(windows)]
fn free_space(dir: &Path) -> u64 {
    let text = dir.to_string_lossy();
    powershell(&format!("(Get-PSDrive {}).Free", &text[..1]))
        .parse()
        .unwrap()
}

#[cfg(not(windows))]
fn free_space(dir: &Path) -> u64 {
    let df = run("df", &["-k", &dir.to_string_lossy()]);
    let available: u64 = df
        .lines()
        .nth(1)
        .and_then(|line| line.split_whitespace().nth(3))
        .unwrap()
        .parse()
        .unwrap();
    available * 1024
}

fn hub_at(dir: &Path) -> LocalModelHub {
    LocalModelHub::new(manifest(&standard_models()), dir.to_owned()).unwrap()
}

/// D07; on macOS D07-mac with `sysctl -n hw.memsize` and `hw.logicalcpu`.
#[test]
fn hardware_reports_the_memory_and_processors_of_windows_quickly() {
    let dir = temp();
    let hub = hub_at(dir.path());
    let started = Instant::now();
    let info = hub.hardware().unwrap();
    let took = started.elapsed();
    assert!(took <= Duration::from_millis(100), "{took:?}");

    assert_eq!(info.total_ram_bytes, total_memory());
    assert_eq!(info.logical_cpus, logical_processors());
    // The tier comes only from the contract's function.
    let tier = HardwareTier::from_total_ram(info.total_ram_bytes);
    assert_eq!(
        tier == HardwareTier::Supported,
        info.total_ram_bytes >= HardwareTier::MIN_TOTAL_BYTES
    );
}

#[test]
fn storage_names_the_folder_in_canonical_form_and_the_free_space_of_the_user() {
    let base = temp();
    let dir = base.path().join("Modelle mit Leerzeichen");
    std::fs::create_dir(&dir).unwrap();
    let text = dir.to_string_lossy().into_owned();
    let mut forms = vec![
        PathBuf::from(text.replace('\\', "/")),
        PathBuf::from(format!("{}{}", text[..1].to_lowercase(), &text[1..])),
        dir.clone(),
    ];
    // A trailing backslash and the verbatim prefix are Windows spellings; elsewhere
    // they are part of a name or make the path relative.
    if cfg!(windows) {
        forms.push(PathBuf::from(format!("{text}\\")));
        forms.push(PathBuf::from(format!(r"\\?\{text}")));
    }
    // The spellings of macOS and other unix systems (D08-mac).
    if cfg!(unix) {
        let parent = base.path().to_string_lossy().into_owned();
        forms.push(PathBuf::from(format!("{text}/")));
        forms.push(PathBuf::from(format!("{parent}//Modelle mit Leerzeichen")));
        forms.push(PathBuf::from(format!(
            "{parent}/./Modelle mit Leerzeichen/../Modelle mit Leerzeichen/."
        )));
    }
    let canonical = canonical_path(&dir).unwrap();
    for form in forms {
        let storage = hub_at(&form).storage().unwrap();
        assert_eq!(storage.dir, canonical, "{}", form.display());
        let free = free_space(&dir);
        let storage = hub_at(&form).storage().unwrap();
        assert!(
            storage.free_bytes.abs_diff(free) <= 100_000_000,
            "{} against {free}",
            storage.free_bytes
        );
    }
}

/// D08-mac: a name with an umlaut in NFD, as macOS file systems may report it, and a
/// trailing `/`; `dir` keeps the name as given, in `canonical_path` form.
#[cfg(unix)]
#[test]
fn storage_of_a_folder_with_an_umlaut_in_nfd_keeps_its_name() {
    let base = temp();
    // "Ü" as "U" and the combining diaeresis.
    let dir = base.path().join("Modelle U\u{308}ber");
    std::fs::create_dir(&dir).unwrap();
    let canonical = canonical_path(&dir).unwrap();
    assert!(canonical.to_string_lossy().contains("U\u{308}ber"));
    for form in [dir.clone(), PathBuf::from(format!("{}/", dir.display()))] {
        let storage = hub_at(&form).storage().unwrap();
        assert_eq!(storage.dir, canonical, "{}", form.display());
        let free = free_space(&dir);
        assert!(
            storage.free_bytes.abs_diff(free) <= 100_000_000,
            "{} against {free}",
            storage.free_bytes
        );
    }
}

#[test]
fn storage_of_a_folder_not_yet_there_uses_its_parent_and_creates_nothing() {
    let base = temp();
    let dir = base.path().join("neu").join("Modelle");
    let hub = hub_at(&dir);
    let storage = hub.storage().unwrap();
    assert_eq!(storage.dir, canonical_path(&dir).unwrap());
    assert!(storage.free_bytes > 0);
    assert!(!base.path().join("neu").exists(), "nothing created");
}

#[test]
fn a_relative_folder_is_invalid_input_and_a_bad_manifest_is_config() {
    let manifest = manifest(&standard_models());
    assert!(matches!(
        LocalModelHub::new(manifest.clone(), PathBuf::from(r"Modelle\relativ")),
        Err(Error::InvalidInput(_))
    ));
    let mut bad = manifest;
    bad.schema_version = 3;
    let dir = temp();
    assert!(matches!(
        LocalModelHub::new(bad.clone(), dir.path().to_owned()),
        Err(Error::Config(_))
    ));
    // A path built in code, around validate: a model id leaving its folder.
    for id in ["..", "a/b", "CON", "mit leerzeichen"] {
        assert!(
            matches!(
                LocalModelHub::new(manifest_with_id(id), dir.path().to_owned()),
                Err(Error::Config(_))
            ),
            "{id}"
        );
    }
}

fn manifest_with_id(id: &str) -> kb_core::ModelManifest {
    let mut manifest = manifest(&standard_models());
    manifest.models[0].id = id.to_owned();
    manifest
}

#[test]
fn creating_the_hub_creates_nothing() {
    let base = temp();
    let dir = base.path().join("Modelle");
    let _hub = hub_at(&dir);
    assert!(!dir.exists());
}
