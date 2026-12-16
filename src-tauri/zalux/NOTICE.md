Derived from https://github.com/todo-laterx/zalux-r at d4e486da4f4fb9d0e8189ebc92bf00a9f1be81ac,
with upstream fixes synced through b731a62 (QR rotation/session self-healing #79, dead-session
auto-logout on error 600, RTF indent clamp, and bg_read lock contention fix).
Copyright Zalux contributors. GPL-3.0-only, see LICENSE.
Modified for Sam-AIO on 2026-12-14. Only the Rust protocol and application libraries
are included. Removed call, meeting, screen sharing, FFmpeg fallback and WAV encoding.
Keychain services are scoped to individual Sam-AIO profiles.

Voice playback adapted from zalux-r 731b46c22051963744565838cda804e76d281d13 src/system/voice.rs (GPL-3.0-only), using url::Url.

Security update for Sam-AIO on 2026-12-16: tungstenite/tokio-tungstenite 0.30 (rustls 0.23),
curve25519-dalek 5, jxl-oxide 0.12, rusqlite 0.43; plaintext legacy DB backups are now
encrypted in place with SQLCipher.
