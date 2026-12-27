// situker/qqmail-cli, JSON schema 1. Only local auth and read-only mail commands.
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tauri::{AppHandle, Manager, State, Webview};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum MailRequest {
    Status,
    Login {
        email: String,
        code: String,
    },
    Logout,
    Folders,
    List {
        folder: String,
        unread: bool,
        subject: String,
        before: u32,
    },
    Read {
        id: String,
    },
}

fn config(app: &AppHandle, profile: &str) -> Result<PathBuf, String> {
    if !crate::sam_chat::valid_profile(profile) {
        return Err("Hồ sơ QQ Mail không hợp lệ.".into());
    }
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|_| "Không mở được thư mục Sam Messenger.")?
        .join("qqmail-cli")
        .join(format!("{profile}.toml")))
}

pub fn remove_config(app: &AppHandle, profile: &str) {
    if let Ok(path) = config(app, profile) {
        // The CLI's Keychain entry is shared by email, not profile.
        let _ = std::fs::remove_file(path);
    }
}

fn failure(code: &str) -> String {
    match code {
        "auth_failed" | "auth_code_missing" => "Cần đăng nhập lại QQ Mail bằng mã ủy quyền.",
        "service_not_enabled" => "Hãy bật IMAP trong cài đặt QQ Mail.",
        "rate_limited" => "QQ Mail đang giới hạn số lần truy cập. Hãy thử lại sau.",
        "network" | "tls" => "Không kết nối được máy chủ QQ Mail.",
        "stale_id" | "not_found" => "Không tìm thấy thư. Hãy làm mới danh sách.",
        "config" => "Kiểm tra cấu hình QQ Mail và quyền truy cập Keychain.",
        _ => "Không thực hiện được yêu cầu QQ Mail.",
    }
    .into()
}

fn decode(request: &MailRequest, bytes: &[u8]) -> Result<Value, String> {
    let mut result: Value =
        serde_json::from_slice(bytes).map_err(|_| "QQ Mail CLI trả dữ liệu không hợp lệ.")?;
    if result["schema_version"] != "1" {
        return Err("Phiên bản QQ Mail CLI không tương thích.".into());
    }
    if result["ok"] != true {
        let code = result["error"]["code"].as_str().unwrap_or_default();
        if matches!(request, MailRequest::Status) && code == "config" {
            return Ok(Value::Null);
        }
        return Err(failure(code));
    }
    let mut data = result["data"].take();
    match request {
        MailRequest::Status if data["credential_present"] != true => Ok(Value::Null),
        MailRequest::Status | MailRequest::Login { .. } => Ok(json!({"email":data["email"]})),
        MailRequest::Logout => Ok(Value::Null),
        MailRequest::Read { id } => {
            let message = data["messages"]
                .get_mut(0)
                .map(Value::take)
                .ok_or_else(|| {
                    failure(result["warnings"][0]["code"].as_str().unwrap_or_default())
                })?;
            if message["id"] != id.as_str() {
                return Err("Mã thư không khớp.".into());
            }
            Ok(message)
        }
        _ => Ok(data),
    }
}

fn run(exe: &Path, path: &Path, request: MailRequest) -> Result<Value, String> {
    let mut cli = Command::new(exe);
    cli.arg("--config")
        .arg(path)
        .args(["--json", "--timeout=30s"])
        .env_remove("QQMAIL_CLI_AUTH_CODE")
        .env("GOMAXPROCS", "2")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if !matches!(request, MailRequest::Login { .. } | MailRequest::Logout) {
        cli.env("QQMAIL_CLI_READONLY", "1");
    }
    let mut secret = None;
    match &request {
        MailRequest::Status => {
            if !path.exists() {
                return Ok(Value::Null);
            }
            cli.args(["auth", "status"]);
        }
        MailRequest::Login { email, code } => {
            let email = email.trim().to_ascii_lowercase();
            let code = code.replace(' ', "");
            if !email.split_once('@').is_some_and(|(local, domain)| {
                matches!(domain, "qq.com" | "foxmail.com" | "vip.qq.com")
                    && !local.is_empty()
                    && local
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            }) || code.len() != 16
                || !code.bytes().all(|b| b.is_ascii_alphanumeric())
            {
                return Err("Nhập email QQ và mã ủy quyền 16 ký tự.".into());
            }
            std::fs::create_dir_all(path.parent().ok_or("Thiếu đường dẫn cấu hình")?)
                .map_err(|_| "Không tạo được cấu hình QQ Mail.")?;
            cli.args(["auth", "login", "--auth-code-stdin", "--email", &email])
                .stdin(Stdio::piped());
            secret = Some(code);
        }
        MailRequest::Logout => {
            cli.args(["auth", "logout"]);
        }
        MailRequest::Folders => {
            cli.args(["folder", "list"]);
        }
        MailRequest::List {
            folder,
            unread,
            subject,
            before,
        } => {
            if folder.is_empty()
                || folder.len() > 1024
                || subject.len() > 1024
                || folder.contains(['\n', '\r'])
                || subject.contains(['\n', '\r'])
            {
                return Err("Tên thư mục hoặc từ khóa không hợp lệ.".into());
            }
            cli.args(["envelope", "list", "--limit=30"])
                .arg(format!("--folder={folder}"));
            if *before > 0 {
                cli.arg(format!("--before-uid={before}"));
            }
            if *unread {
                cli.arg("--unread");
            }
            if !subject.is_empty() {
                cli.arg(format!("--subject={subject}"));
            }
        }
        MailRequest::Read { id } => {
            if !id.starts_with("m1_")
                || id.len() > 4096
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            {
                return Err("Mã thư không hợp lệ.".into());
            }
            cli.args([
                "message",
                "show",
                "--part=text",
                "--max-bytes=1048576",
                "--",
                id,
            ]);
        }
    }
    let mut child = cli
        .spawn()
        .map_err(|_| "Không chạy được qqmail-cli.")?;
    if let Some(code) = secret {
        if !child
            .stdin
            .take()
            .is_some_and(|mut stdin| writeln!(stdin, "{code}").is_ok())
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Không chuyển được mã ủy quyền cho QQ Mail.".into());
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|_| "Không nhận được phản hồi QQ Mail.")?;
    decode(&request, &out.stdout)
}

#[tauri::command]
pub async fn qq_mail(
    webview: Webview,
    app: AppHandle,
    db: State<'_, crate::DbState>,
    profile: String,
    request: MailRequest,
) -> Result<Value, String> {
    crate::sam_signal::shell(&webview)?;
    db.0.lock()
        .map_err(|_| "Lỗi dữ liệu")?
        .query_row(
            "SELECT 1 FROM accounts WHERE id=?1 AND platform='qqmail_cli'",
            [&profile],
            |_| Ok(()),
        )
        .map_err(|_| "Hồ sơ QQ Mail không hợp lệ.")?;
    let path = config(&app, &profile)?;
    let bundled = std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("qqmail-cli"))
        .filter(|p| p.exists());
    let exe = match bundled {
        Some(path) => path,
        None => app
            .path()
            .home_dir()
            .map_err(|_| "Không tìm thấy thư mục người dùng.")?
            .join(".local/bin/qqmail-cli"),
    };
    tauri::async_runtime::spawn_blocking(move || run(&exe, &path, request))
        .await
        .map_err(|_| "Lỗi QQ Mail CLI.")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_only_and_matching_message() {
        assert!(serde_json::from_value::<MailRequest>(json!({"op":"delete"})).is_err());
        let data=br#"{"schema_version":"1","ok":true,"data":{"messages":[{"id":"m1_abc","body":"Hello"}]}}"#;
        let req = MailRequest::Read {
            id: "m1_abc".into(),
        };
        assert_eq!(decode(&req, data).unwrap()["body"], "Hello");
        assert!(decode(
            &MailRequest::Read {
                id: "m1_other".into()
            },
            data
        )
        .is_err());
        assert!(decode(&req,br#"{"schema_version":"1","ok":true,"data":{"messages":[]},"warnings":[{"code":"stale_id"}]}"#).is_err());
    }
    #[test]
    fn rejects_invalid_input_before_starting_cli() {
        let path = Path::new("/nonexistent");
        let e = run(
            path,
            path,
            MailRequest::Login {
                email: "user@example.com".into(),
                code: "short".into(),
            },
        )
        .unwrap_err();
        assert!(e.contains("16"));
        assert!(run(
            path,
            path,
            MailRequest::Read {
                id: "--help".into()
            }
        )
        .unwrap_err()
        .contains("Mã thư"));
    }
}
