use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    // Presage and the main app require incompatible versions of libsqlite3-sys.
    for path in [
        "../signal-worker/src",
        "../signal-worker/vendor",
        "../signal-worker/Cargo.toml",
        "../signal-worker/Cargo.lock",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let target = env::var("TARGET").unwrap();
    let release = env::var("PROFILE").unwrap() == "release";
    let profile = if release { "release" } else { "debug" };
    let protoc = protoc_bin_vendored::protoc_bin_path().unwrap();
    let mut paths = vec![protoc.parent().unwrap().to_owned()];
    paths.extend(env::split_paths(&env::var_os("PATH").unwrap()));
    let mut cargo = Command::new(env::var_os("CARGO").unwrap());
    cargo
        .current_dir("../signal-worker")
        .args([
            "build",
            "--locked",
            "--target-dir",
            "target",
            "--target",
            &target,
        ])
        .env("PATH", env::join_paths(paths).unwrap())
        .env("PROTOC", protoc)
        .env(
            "PROTOC_INCLUDE",
            protoc_bin_vendored::include_path().unwrap(),
        )
        .env("SQLX_OFFLINE", "true")
        .env_remove("CARGO_ENCODED_RUSTFLAGS");
    if release {
        cargo.arg("--release");
    }
    assert!(
        cargo.status().unwrap().success(),
        "Signal worker build failed"
    );
    let bin = PathBuf::from("target/signal-bin");
    fs::create_dir_all(&bin).unwrap();
    let src = format!("../signal-worker/target/{target}/{profile}/sam-signal");
    let dest = bin.join(format!("sam-signal-{target}"));
    fs::copy(src, &dest).unwrap();

    // Bundle qqmail-cli sidecar if installed on the build machine so distributed DMGs work out of the box.
    if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
        let qq_src = home.join(".local/bin/qqmail-cli");
        println!("cargo:rerun-if-changed={}", qq_src.display());
        if qq_src.exists() {
            let qq_dest = bin.join(format!("qqmail-cli-{target}"));
            fs::copy(&qq_src, &qq_dest).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&qq_dest, fs::Permissions::from_mode(0o755));
            }
        }
        // Embed Telegram app credentials at compile time without committing them to source.
        let tg_conf = home.join("Library/Application Support/Sam-AIO-Developer/api.conf");
        println!("cargo:rerun-if-changed={}", tg_conf.display());
        if let Ok(raw) = fs::read_to_string(&tg_conf) {
            let mut lines = raw.lines();
            if let (Some(id), Some(hash)) = (lines.next(), lines.next()) {
                let id = id.trim();
                let hash = hash.trim();
                if id.parse::<i32>().is_ok_and(|v| v > 0)
                    && hash.len() == 32
                    && hash.bytes().all(|b| b.is_ascii_hexdigit())
                {
                    println!("cargo:rustc-env=SAM_TG_API_ID={id}");
                    println!("cargo:rustc-env=SAM_TG_API_HASH={hash}");
                }
            }
        }
    }
    tauri_build::build()
}
