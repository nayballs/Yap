use super::*;

fn env(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    pairs.iter().map(|(k, v)| (OsString::from(k), OsString::from(v))).collect()
}

fn names(vars: &[(OsString, OsString)]) -> Vec<String> {
    vars.iter().map(|(k, _)| k.to_string_lossy().into_owned()).collect()
}

fn get(vars: &[(OsString, OsString)], name: &str) -> Option<String> {
    vars.iter().find(|(k, _)| k.to_string_lossy().eq_ignore_ascii_case(name)).map(|(_, v)| v.to_string_lossy().into_owned())
}

fn path_of(vars: &[(OsString, OsString)]) -> Vec<String> {
    std::env::split_paths(&OsString::from(get(vars, "PATH").unwrap_or_default())).map(|p| p.to_string_lossy().into_owned()).collect()
}

fn nobody(_: &str) -> Option<OsString> {
    None
}

#[cfg(windows)]
mod windows_paths {
    use super::*;

    /// What Yap - Dev inherited on 13 Dec 2026, in small.
    fn dev_run() -> Vec<(OsString, OsString)> {
        let mut path: Vec<String> = vec![
            r"E:\Projects\Yap\desktop\node_modules\.bin".into(),
            r"E:\Projects\Yap\node_modules\.bin".into(),
            r"E:\Projects\node_modules\.bin".into(),
            r"E:\node_modules\.bin".into(),
            r"C:\Program Files\nodejs\node_modules\npm\node_modules\@npmcli\run-script\lib\node-gyp-bin".into(),
            r"E:\Builds\yap-dev\debug\deps".into(),
            r"E:\Builds\yap-dev\debug".into(),
            r"C:\Users\Sam\.rustup\toolchains\stable-x86_64-pc-windows-msvc\lib\rustlib\x86_64-pc-windows-msvc\lib".into(),
        ];
        for n in 0..200 {
            path.push(format!(r"E:\Builds\yap-dev\debug\build\whisper-rs-sys\c169fa708af1c8fd\out\build\ggml\src\ggml-vulkan\vulkan-shaders-gen-prefix\{n}"));
        }
        path.extend([
            r"E:\Projects\Yap\node_modules\.bin".to_string(),
            r"C:\WINDOWS\system32".into(),
            r"C:\WINDOWS".into(),
            r"C:\Users\Sam\.cargo\bin".into(),
            r"C:\Program Files\nodejs\".into(),
            r"c:\windows\System32\".into(),
        ]);
        let path = path.join(";");
        env(&[
            ("ALLUSERSPROFILE", r"C:\ProgramData"),
            ("CARGO", r"C:\Users\Sam\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin\cargo.exe"),
            ("CARGO_HOME", r"C:\Users\Sam\.cargo"),
            ("CARGO_MANIFEST_DIR", r"E:\Projects\Yap\desktop\src-tauri"),
            ("CARGO_MANIFEST_PATH", r"E:\Projects\Yap\desktop\src-tauri\Cargo.toml"),
            ("CARGO_PKG_NAME", "yap"),
            ("CARGO_PKG_VERSION", "0.2.1"),
            ("CARGO_TARGET_DIR", r"E:\Builds\yap-dev"),
            ("CLAUDE_CONFIG_DIR", r"C:\Users\Sam\.claude"),
            ("COLOR", "1"),
            ("EDITOR", "notepad.exe"),
            ("INIT_CWD", r"E:\Projects\Yap"),
            ("LD_LIBRARY_PATH", r"E:\Builds\yap-dev\debug"),
            ("NODE", r"C:\Program Files\nodejs\node.exe"),
            ("npm_config_cache", r"C:\Users\Sam\AppData\Local\npm-cache"),
            ("npm_execpath", r"C:\Program Files\nodejs\node_modules\npm\bin\npm-cli.js"),
            ("npm_lifecycle_event", "tauri"),
            ("npm_package_name", "yap"),
            ("Path", &path),
            ("RUST_RECURSION_COUNT", "1"),
            ("RUSTUP_HOME", r"C:\Users\Sam\.rustup"),
            ("RUSTUP_TOOLCHAIN", "stable-x86_64-pc-windows-msvc"),
            ("SystemRoot", r"C:\WINDOWS"),
            ("TAURI_ENV_TARGET_TRIPLE", "x86_64-pc-windows-msvc"),
            ("TAURI_UPDATER_PLUGIN_CONFIG", "{}"),
            ("USERPROFILE", r"C:\Users\Sam"),
            ("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "--remote-debugging-port=9653"),
            ("WEBVIEW2_USER_DATA_FOLDER", r"C:\Users\Sam\AppData\Local\com.yap.dictation\dev-webview"),
            ("YAP_DEV_RUN", "1234"),
            ("YAP_E2E", "1"),
        ])
    }

    const EXE: &str = r"E:\Builds\yap-dev\debug\yap.exe";

    #[test]
    fn a_dev_runs_own_variables_are_taken_off() {
        let out = clean(dev_run(), &nobody, Some(Path::new(EXE)));
        assert_eq!(
            names(&out),
            ["ALLUSERSPROFILE", "CARGO_HOME", "CLAUDE_CONFIG_DIR", "Path", "RUSTUP_HOME", "SystemRoot", "USERPROFILE", "YAP_E2E"],
        );
    }

    #[test]
    fn a_dev_runs_path_keeps_only_the_persons_own_folders() {
        let out = clean(dev_run(), &nobody, Some(Path::new(EXE)));
        assert_eq!(path_of(&out), [r"C:\WINDOWS\system32", r"C:\WINDOWS", r"C:\Users\Sam\.cargo\bin", r"C:\Program Files\nodejs\"]);
        assert!(get(&out, "PATH").unwrap().len() < 8_191);
    }

    #[test]
    fn what_the_persons_own_windows_environment_sets_stays_as_they_set_it() {
        let own = |name: &str| -> Option<OsString> {
            match name.to_ascii_uppercase().as_str() {
                "CARGO_TARGET_DIR" => Some(r"D:\cargo-target".into()),
                "EDITOR" => Some("code --wait".into()),
                "PATH" => Some(r"C:\WINDOWS\system32;C:\Tools\node_modules\.bin".into()),
                _ => None,
            }
        };
        let mut vars = dev_run();
        for (k, v) in vars.iter_mut() {
            if k == "Path" {
                v.push(r";C:\Tools\node_modules\.bin");
            }
        }
        let out = clean(vars, &own, Some(Path::new(EXE)));
        assert_eq!(get(&out, "CARGO_TARGET_DIR").as_deref(), Some(r"D:\cargo-target"));
        assert_eq!(get(&out, "EDITOR").as_deref(), Some("code --wait"));
        assert_eq!(path_of(&out).last().map(String::as_str), Some(r"C:\Tools\node_modules\.bin"));
        assert!(get(&out, "WEBVIEW2_USER_DATA_FOLDER").is_none());
    }

    #[test]
    fn without_npm_or_cargo_in_the_chain_their_names_pass_on() {
        let vars = env(&[
            ("CARGO_TARGET_DIR", r"D:\t"),
            ("EDITOR", "vim"),
            ("NODE", r"C:\node\node.exe"),
            ("Path", r"C:\WINDOWS\system32;C:\Work\node_modules\.bin;C:\WINDOWS\system32"),
            ("WEBVIEW2_USER_DATA_FOLDER", r"C:\somewhere"),
            ("TAURI_SIGNING_PRIVATE_KEY", "not-a-real-key"),
        ]);
        let out = clean(vars, &nobody, Some(Path::new(r"C:\Program Files\Yap\yap.exe")));
        assert_eq!(names(&out), ["CARGO_TARGET_DIR", "EDITOR", "NODE", "Path"]);
        assert_eq!(path_of(&out), [r"C:\WINDOWS\system32", r"C:\Work\node_modules\.bin"]);
    }

    #[test]
    fn names_are_matched_ignoring_case() {
        let vars = env(&[
            ("Npm_Lifecycle_Event", "dev"),
            ("npm_Config_Prefix", r"C:\npm"),
            ("Webview2_User_Data_Folder", r"C:\x"),
            ("PATH", r"C:\A\Node_Modules\.BIN;C:\WINDOWS"),
        ]);
        let out = clean(vars, &nobody, None);
        assert_eq!(names(&out), ["PATH"]);
        assert_eq!(path_of(&out), [r"C:\WINDOWS"]);
    }

    /// The check the bug report asked for: a real child started with the
    /// cleaned environment sees none of the chain's variables, and a `PATH`
    /// cmd.exe reads whole.
    #[test]
    fn a_child_started_with_it_sees_none_of_the_chain() {
        let real_root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\WINDOWS".into());
        let mut vars = dev_run();
        for (k, v) in vars.iter_mut() {
            if k == "SystemRoot" {
                *v = real_root.clone();
            }
        }
        let cleaned = clean(vars, &nobody, Some(Path::new(EXE)));
        let cmd = Path::new(&real_root).join("System32").join("cmd.exe");
        let out = std::process::Command::new(cmd).args(["/d", "/c", "set"]).env_clear().envs(cleaned).output().expect("cmd.exe starts");
        let seen = String::from_utf8_lossy(&out.stdout).to_ascii_uppercase();
        for leaked in ["CARGO_TARGET_DIR=", "CARGO_PKG_NAME=", "RUSTUP_TOOLCHAIN=", "TAURI_", "WEBVIEW2_", "NPM_", "INIT_CWD=", "YAP_DEV_"] {
            assert!(!seen.lines().any(|l| l.starts_with(leaked)), "{leaked} reached the child");
        }
        let path = seen.lines().find(|l| l.starts_with("PATH=")).expect("PATH reached the child");
        assert!(path.len() < 8_191, "PATH is {} characters", path.len());
        assert!(path.contains(r"C:\PROGRAM FILES\NODEJS"));
    }
}

#[test]
fn an_empty_path_and_repeats_are_dropped() {
    let sep = if cfg!(windows) { ";" } else { ":" };
    let dir = if cfg!(windows) { r"C:\bin" } else { "/usr/bin" };
    let vars = env(&[("PATH", &format!("{dir}{sep}{sep}{dir}{sep}"))]);
    let out = clean(vars, &nobody, None);
    assert_eq!(path_of(&out), [dir]);
}

/// This very test runs under `cargo test`, which sets `CARGO_MANIFEST_DIR`,
/// `CARGO_PKG_*` and (through rustup) `RUSTUP_TOOLCHAIN`, and puts the
/// target folder on `PATH`: none of it reaches a child.
#[test]
fn the_test_runs_own_cargo_environment_is_taken_off() {
    if std::env::var_os("CARGO_MANIFEST_DIR").is_none() {
        return;
    }
    let out = vars();
    for gone in ["CARGO_MANIFEST_DIR", "CARGO_PKG_NAME", "RUSTUP_TOOLCHAIN", "RUST_RECURSION_COUNT"] {
        assert!(get(&out, gone).is_none(), "{gone} is still there");
    }
    let exe = std::env::current_exe().unwrap();
    let folder = exe.parent().unwrap();
    let folder = norm(if folder.ends_with("deps") { folder.parent().unwrap() } else { folder }.as_os_str());
    for entry in path_of(&out) {
        let n = norm(OsStr::new(&entry));
        assert!(n != folder && !n.starts_with(&format!("{folder}{SEP}")), "{entry} is still on PATH");
    }
}
