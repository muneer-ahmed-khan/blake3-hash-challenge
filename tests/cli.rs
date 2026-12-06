use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};
fn run(args: &[&str], input: &[u8]) -> std::process::Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ccb3sum"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(input).unwrap();
    c.wait_with_output().unwrap()
}
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "cc149-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn stdin_and_lengths() {
    let hash = blake3::hash(b"hello world").to_hex().to_string();
    for args in [vec![], vec!["-"]] {
        let r = run(&args, b"hello world");
        assert!(r.status.success());
        assert_eq!(String::from_utf8(r.stdout).unwrap(), format!("{hash}  -\n"));
    }
    for n in [0, 1, 16, 32, 63, 64, 65, 131] {
        let r = run(&["--no-names", "-l", &n.to_string()], b"hello world");
        let mut expected = vec![0; n];
        blake3::Hasher::new()
            .update(b"hello world")
            .finalize_xof()
            .fill(&mut expected);
        assert_eq!(
            String::from_utf8(r.stdout).unwrap(),
            format!(
                "{}\n",
                expected
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            )
        );
    }
}
#[test]
fn errors_and_files() {
    let t = Temp::new();
    let p = t.0.join("space name");
    std::fs::write(&p, b"a").unwrap();
    let name = p.to_str().unwrap();
    let missing = t.0.join("missing");
    let r = run(&[name, missing.to_str().unwrap(), name], b"");
    assert_eq!(r.status.code(), Some(1));
    assert_eq!(String::from_utf8(r.stdout).unwrap().lines().count(), 2);
    assert!(!r.stderr.is_empty());
    assert_eq!(run(&[t.0.to_str().unwrap()], b"").status.code(), Some(1));
    for args in [
        vec!["--unknown"],
        vec!["-l", "-1"],
        vec!["-l", "x"],
        vec!["-l", "18446744073709551616"],
        vec!["-l"],
        vec!["--derive-key"],
        vec!["--keyed"],
        vec!["--keyed", "-"],
        vec!["--keyed", "--derive-key", "ctx", name],
    ] {
        assert_eq!(run(&args, b"").status.code(), Some(2), "{args:?}");
    }
}
#[test]
fn modes() {
    let t = Temp::new();
    let p = t.0.join("data");
    std::fs::write(&p, b"hello").unwrap();
    let name = p.to_str().unwrap();
    for n in [0, 31, 33] {
        assert!(!run(&["--keyed", name], &vec![7; n]).status.success());
    }
    let key = [7; 32];
    let r = run(&["--keyed", "--no-names", name], &key);
    assert!(r.status.success());
    assert_eq!(
        String::from_utf8(r.stdout).unwrap().trim(),
        blake3::keyed_hash(&key, b"hello").to_hex().to_string()
    );
    for ctx in ["", "用途"] {
        let r = run(&["--derive-key", ctx, "--no-names"], b"hello");
        assert_eq!(
            String::from_utf8(r.stdout).unwrap().trim(),
            blake3::Hasher::new_derive_key(ctx)
                .update(b"hello")
                .finalize()
                .to_hex()
                .to_string()
        );
    }
}
#[test]
fn explanation() {
    for n in [0, 1025, 3072, 100000] {
        let input = vec![42; n];
        let plain = run(&[], &input);
        let explained = run(&["--explain"], &input);
        assert_eq!(plain.stdout, explained.stdout);
        let s = String::from_utf8(explained.stderr).unwrap();
        assert!(s.contains("root:"));
        assert!(s.lines().count() <= 28);
        assert!(!s.contains("********"));
    }
}
#[cfg(unix)]
#[test]
fn unusual_paths() {
    use std::os::unix::ffi::OsStringExt;
    let t = Temp::new();
    for bytes in [b"back\\slash\n\r".to_vec(), vec![b'x', 255]] {
        let p = t.0.join(std::ffi::OsString::from_vec(bytes));
        if let Err(e) = std::fs::write(&p, b"a") {
            if cfg!(target_os = "macos") && e.raw_os_error() == Some(92) {
                continue;
            }
            panic!("cannot create test path: {e}");
        }
        let r = Command::new(env!("CARGO_BIN_EXE_ccb3sum"))
            .arg(&p)
            .output()
            .unwrap();
        assert!(r.status.success());
        let name = p.to_string_lossy();
        let escape = name.contains(['\\', '\n', '\r']);
        assert_eq!(
            String::from_utf8(r.stdout).unwrap(),
            format!(
                "{}{}  {}\n",
                if escape { "\\" } else { "" },
                blake3::hash(b"a").to_hex(),
                name.replace('\\', "\\\\")
                    .replace('\n', "\\n")
                    .replace('\r', "\\r")
            )
        );
    }
}

#[cfg(unix)]
#[test]
fn unreadable_and_broken_pipe() {
    use std::os::unix::fs::PermissionsExt;
    let t = Temp::new();
    let path = t.0.join("unreadable");
    std::fs::write(&path, b"secret").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o0)).unwrap();
    // A privileged test runner may still read mode-000 files.
    if std::fs::File::open(&path).is_err() {
        assert_eq!(run(&[path.to_str().unwrap()], b"").status.code(), Some(1));
    }
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ccb3sum"))
        .args(["-l", "1000000"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&result.stderr).contains("panicked"));
}
