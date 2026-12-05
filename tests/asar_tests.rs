use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "asar_test_{}_{}_{}",
            prefix,
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("failed to create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn create_sample_tree(root: &Path) {
    fs::create_dir_all(root.join("nested")).unwrap();
    fs::write(root.join("index.js"), "console.log('hello');").unwrap();
    fs::write(root.join("nested/config.json"), r#"{"version":1}"#).unwrap();
}

#[test]
fn roundtrip_pack_list_extract_with_keep() {
    let tmp = TempDir::new("roundtrip");
    let src = tmp.path().join("src");
    let archive = tmp.path().join("app.asar");
    let out = tmp.path().join("out");

    create_sample_tree(&src);

    asar::pack(&src, Some(&archive), true).unwrap();
    assert!(archive.exists());
    assert!(src.exists());

    let mut entries = asar::list(&archive).unwrap();
    entries.sort();
    assert_eq!(
        entries,
        vec![
            PathBuf::from("index.js"),
            PathBuf::from("nested"),
            PathBuf::from("nested/config.json"),
        ]
    );

    asar::extract(&archive, Some(&out), true).unwrap();
    assert!(archive.exists());
    assert_eq!(
        fs::read_to_string(out.join("index.js")).unwrap(),
        "console.log('hello');"
    );
    assert_eq!(
        fs::read_to_string(out.join("nested/config.json")).unwrap(),
        r#"{"version":1}"#
    );
}

#[test]
fn auto_detect_in_place_pack_and_extract_cleanup() {
    let tmp = TempDir::new("autodetect");
    let game_dir = tmp.path().join("gamename");
    let resource_dir = game_dir.join("resource");
    let archive = resource_dir.join("app.asar");

    create_sample_tree(&resource_dir);

    // Default pack cleans unpacked files and writes gamename/resource/app.asar.
    asar::pack(&game_dir, None::<&Path>, false).unwrap();
    assert!(archive.exists());
    assert!(!resource_dir.join("index.js").exists());
    assert!(!resource_dir.join("nested").exists());

    // Default extract restores files into gamename/resource/ and removes app.asar.
    asar::extract(&game_dir, None::<&Path>, false).unwrap();
    assert!(!archive.exists());
    assert_eq!(
        fs::read_to_string(resource_dir.join("index.js")).unwrap(),
        "console.log('hello');"
    );
    assert_eq!(
        fs::read_to_string(resource_dir.join("nested/config.json")).unwrap(),
        r#"{"version":1}"#
    );
}

#[test]
fn auto_detect_app_subfolder_and_extract_file() {
    let tmp = TempDir::new("appsubdir");
    let game_dir = tmp.path().join("gamename");
    let resources_dir = game_dir.join("resources");
    let app_dir = resources_dir.join("app");
    let archive = resources_dir.join("app.asar");

    create_sample_tree(&app_dir);

    asar::pack(&game_dir, None::<&Path>, false).unwrap();
    assert!(archive.exists());
    assert!(!app_dir.exists());

    asar::extract_file(&game_dir, "nested/config.json", None::<&Path>).unwrap();
    assert_eq!(
        fs::read_to_string(resources_dir.join("config.json")).unwrap(),
        r#"{"version":1}"#
    );
    assert!(archive.exists());
}

#[test]
fn missing_file_returns_not_found() {
    let tmp = TempDir::new("notfound");
    let src = tmp.path().join("src");
    let archive = tmp.path().join("app.asar");

    create_sample_tree(&src);
    asar::pack(&src, Some(&archive), true).unwrap();

    let err = asar::extract_file(&archive, "does_not_exist.txt", Some(tmp.path())).unwrap_err();
    assert!(matches!(err, asar::Error::FileNotFound(_)));
}

#[test]
fn rejects_path_traversal_in_archive_header() {
    let tmp = TempDir::new("traversal");
    let archive = tmp.path().join("malicious.asar");
    let out = tmp.path().join("out");

    let json = br#"{"files":{"../escaped.txt":{"offset":"0","size":4}}}"#;
    let json_size = json.len();
    let aligned_size = json_size.next_multiple_of(4);

    let mut bytes = vec![0u8; 16 + aligned_size + 4];
    bytes[0..4].copy_from_slice(&4u32.to_le_bytes());
    bytes[4..8].copy_from_slice(&(8 + aligned_size as u32).to_le_bytes());
    bytes[8..12].copy_from_slice(&(4 + aligned_size as u32).to_le_bytes());
    bytes[12..16].copy_from_slice(&(json_size as u32).to_le_bytes());
    bytes[16..16 + json_size].copy_from_slice(json);
    bytes[16 + aligned_size..].copy_from_slice(b"evil");

    fs::write(&archive, bytes).unwrap();

    let err = asar::extract(&archive, Some(&out), true).unwrap_err();
    assert!(matches!(err, asar::Error::InvalidPath(_)));
    assert!(!tmp.path().join("escaped.txt").exists());
}

#[test]
fn cli_end_to_end_aliases_and_keep_flags() {
    let bin = env!("CARGO_BIN_EXE_asar");
    let tmp = TempDir::new("cli_e2e");
    let game_dir = tmp.path().join("gamename");
    let resource_dir = game_dir.join("resource");
    let archive = resource_dir.join("app.asar");

    create_sample_tree(&resource_dir);

    // Pack via `p` alias with `-k`: keeps unpacked source files alongside app.asar.
    let status = Command::new(bin)
        .args(["p", game_dir.to_str().unwrap(), "-k"])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(archive.exists());
    assert!(resource_dir.join("index.js").exists());

    // List via `ls` alias.
    let list_out = Command::new(bin)
        .args(["ls", game_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(list_out.status.success());
    let stdout = String::from_utf8(list_out.stdout).unwrap();
    assert!(stdout.contains("index.js"));
    assert!(stdout.contains("config.json"));

    // Extract single file via `ef` alias into custom output directory.
    let single_out = tmp.path().join("single");
    let status = Command::new(bin)
        .args([
            "ef",
            game_dir.to_str().unwrap(),
            "nested/config.json",
            single_out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        fs::read_to_string(single_out.join("config.json")).unwrap(),
        r#"{"version":1}"#
    );

    // Remove unpacked files manually, then extract via `e` alias with `--keep`.
    fs::remove_file(resource_dir.join("index.js")).unwrap();
    fs::remove_dir_all(resource_dir.join("nested")).unwrap();

    let status = Command::new(bin)
        .args(["e", game_dir.to_str().unwrap(), "--keep"])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(archive.exists());
    assert!(resource_dir.join("index.js").exists());

    // Extract via `extract` without `--keep`: deletes app.asar after extraction.
    let status = Command::new(bin)
        .args(["extract", game_dir.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(status.success());
    assert!(!archive.exists());
    assert!(resource_dir.join("index.js").exists());
}
