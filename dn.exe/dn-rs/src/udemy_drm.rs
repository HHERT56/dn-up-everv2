use crate::tools;
use std::path::Path;

pub fn download_udemy(bin_dir: &Path, out_dir: &Path, url: &str, archive: &Path) -> i32 {
    let _ = tools::ensure_tool(bin_dir, "ffmpeg");
    let _ = tools::ensure_tool(bin_dir, "deno");
    let Ok(mut cmd) = tools::isolated_cmd(bin_dir, "yt-dlp") else {
        eprintln!("[ERR] Failed to prepare yt-dlp.");
        return 1;
    };
    let status = cmd
        .args([
            "--continue",
            "--download-archive",
            &archive.to_string_lossy(),
            "-P",
            &out_dir.to_string_lossy(),
            "--",
            url,
        ])
        .status();
    status.map(|s| s.code().unwrap_or(1)).unwrap_or(1)
}

pub fn download_drm(bin_dir: &Path, out_dir: &Path, url: &str) -> i32 {
    let _ = tools::ensure_tool(bin_dir, "ffmpeg");
    let _ = tools::ensure_tool(bin_dir, "deno");
    let Ok(mut cmd) = tools::isolated_cmd(bin_dir, "yt-dlp") else {
        eprintln!("[ERR] Failed to prepare yt-dlp.");
        return 1;
    };
    let status = cmd
        .args([
            "--allow-unplayable-formats",
            "--continue",
            "-P",
            &out_dir.to_string_lossy(),
            "--",
            url,
        ])
        .status();
    status.map(|s| s.code().unwrap_or(1)).unwrap_or(1)
}

