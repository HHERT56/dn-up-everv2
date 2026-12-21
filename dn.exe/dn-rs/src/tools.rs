use reqwest::blocking::Client;
use serde_json::Value;
use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use zip::ZipArchive;

pub fn http_client() -> Client {
    Client::builder()
        .user_agent("dn-rust/2.1")
        .timeout(Duration::from_secs(300))
        .build()
        .expect("Failed to create HTTP client")
}

fn download_file(client: &Client, url: &str, dest: &Path) -> Result<(), String> {
    println!("  -> Downloading: {url}");
    let mut resp = client
        .get(url)
        .send()
        .map_err(|e| format!("Network error: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("HTTP {} for {url}", resp.status()));
    }

    let tmp = dest.with_extension("part");
    let mut file = File::create(&tmp).map_err(|e| format!("Create error: {e}"))?;
    resp.copy_to(&mut file).map_err(|e| format!("Stream error: {e}"))?;
    file.flush().ok();

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp, dest).map_err(|e| format!("Rename error: {e}"))?;
    Ok(())
}

fn extract_exe_from_zip(zip_path: &Path, target_dir: &Path, exe_names: &[&str]) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("Open zip error: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid zip: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("Zip entry error: {e}"))?;
        let name = entry.name().to_lowercase();
        for &target in exe_names {
            let needle = format!("{target}.exe").to_lowercase();
            if name.ends_with(&needle) {
                let out_path = target_dir.join(format!("{target}.exe"));
                let mut out_file = File::create(&out_path)
                    .map_err(|e| format!("Write error {}: {e}", out_path.display()))?;
                io::copy(&mut entry, &mut out_file).map_err(|e| format!("Extract error: {e}"))?;
            }
        }
    }
    Ok(())
}

fn github_latest_asset(client: &Client, repo: &str, match_sub: &str) -> Result<String, String> {
    let api = format!("https://api.github.com/repos/{repo}/releases/latest");
    let json: Value = client
        .get(&api)
        .send()
        .map_err(|e| format!("GitHub API error for {repo}: {e}"))?
        .json()
        .map_err(|e| format!("JSON parse error for {repo}: {e}"))?;

    let assets = json["assets"]
        .as_array()
        .ok_or_else(|| format!("No assets in {repo}"))?;

    for asset in assets {
        let name = asset["name"].as_str().unwrap_or("").to_lowercase();
        if name.contains(&match_sub.to_lowercase()) {
            if let Some(url) = asset["browser_download_url"].as_str() {
                return Ok(url.to_string());
            }
        }
    }
    Err(format!("No matching asset '{match_sub}' in {repo}"))
}

pub fn update_ytdlp(client: &Client, bin_dir: &Path) -> Result<(), String> {
    println!("[dn-tool-up] Updating yt-dlp...");
    download_file(
        client,
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe",
        &bin_dir.join("yt-dlp.exe"),
    )
}

pub fn update_aria2(client: &Client, bin_dir: &Path) -> Result<(), String> {
    println!("[dn-tool-up] Updating aria2c...");
    let url = github_latest_asset(client, "aria2/aria2", "win-64bit-build1.zip")?;
    let zip_path = bin_dir.join("aria2.zip");
    download_file(client, &url, &zip_path)?;
    extract_exe_from_zip(&zip_path, bin_dir, &["aria2c"])?;
    let _ = fs::remove_file(zip_path);
    Ok(())
}

pub fn update_ffmpeg(client: &Client, bin_dir: &Path) -> Result<(), String> {
    println!("[dn-tool-up] Updating ffmpeg & ffprobe...");
    let zip_path = bin_dir.join("ffmpeg.zip");
    download_file(
        client,
        "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
        &zip_path,
    )?;
    extract_exe_from_zip(&zip_path, bin_dir, &["ffmpeg", "ffprobe"])?;
    let _ = fs::remove_file(zip_path);
    Ok(())
}

pub fn update_deno(client: &Client, bin_dir: &Path) -> Result<(), String> {
    println!("[dn-tool-up] Updating deno (JS runtime for yt-dlp)...");
    let zip_path = bin_dir.join("deno.zip");
    download_file(
        client,
        "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip",
        &zip_path,
    )?;
    extract_exe_from_zip(&zip_path, bin_dir, &["deno"])?;
    let _ = fs::remove_file(zip_path);
    Ok(())
}

pub fn run_tool_up(bin_dir: &Path) {
    let client = http_client();
    println!("=== dn-tool-up: Isolated Toolchain Updater ===");
    println!("Target: {}", bin_dir.display());
    println!("(Isolated from system PATH to prevent version conflicts)\n");

    let tasks: Vec<(&str, fn(&Client, &Path) -> Result<(), String>)> = vec![
        ("yt-dlp", update_ytdlp),
        ("aria2c", update_aria2),
        ("ffmpeg", update_ffmpeg),
        ("deno", update_deno),
    ];

    for (name, f) in tasks {
        match f(&client, bin_dir) {
            Ok(()) => println!("[OK] {name} updated.\n"),
            Err(e) => eprintln!("[ERR] {name}: {e}\n"),
        }
    }
    println!("=== Done ===");
}

pub fn ensure_tool(bin_dir: &Path, name: &str) -> Result<PathBuf, String> {
    let p = bin_dir.join(format!("{name}.exe"));
    if p.is_file() {
        return Ok(p);
    }
    println!("[dn] '{name}' missing. Auto-downloading into isolated folder...");
    let client = http_client();
    match name {
        "yt-dlp" => update_ytdlp(&client, bin_dir)?,
        "aria2c" => update_aria2(&client, bin_dir)?,
        "ffmpeg" => update_ffmpeg(&client, bin_dir)?,
        "deno" => update_deno(&client, bin_dir)?,
        _ => return Err(format!("Unknown managed tool: {name}")),
    }
    Ok(p)
}

pub fn isolated_cmd(bin_dir: &Path, tool_name: &str) -> Result<Command, String> {
    let exe = ensure_tool(bin_dir, tool_name)?;
    let mut cmd = Command::new(exe);
    let current_path = env::var("PATH").unwrap_or_default();
    cmd.env("PATH", format!("{};{current_path}", bin_dir.display()));
    Ok(cmd)
}

