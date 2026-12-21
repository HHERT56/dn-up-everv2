fn run_download(paths: &AppPaths, kind: &str, url: &str, is_en: bool) {
    let url = sanitize_url(url);
    if url.is_empty() {
        eprintln!(
            "{}",
            if is_en {
                "Error: empty URL."
            } else {
                "خطأ: الرابط فارغ."
            }
        );
        return;
    }

    let meta = sessions::save_session(&paths.sessions_dir, &paths.latest_file, kind, &url, "");
    let sdir = paths.sessions_dir.join(&meta.id);

    let rc = match kind {
        "udemy" => udemy_drm::download_udemy(
            &paths.bin_dir,
            &paths.out_dir,
            &url,
            &sdir.join("udemy.archive"),
        ),
        "drm" => udemy_drm::download_drm(&paths.bin_dir, &paths.out_dir, &url),
        "yt" => {
            let _ = tools::ensure_tool(&paths.bin_dir, "ffmpeg");
            let _ = tools::ensure_tool(&paths.bin_dir, "deno");
            match tools::isolated_cmd(&paths.bin_dir, "yt-dlp") {
                Ok(mut cmd) => cmd
                    .arg("-f")
                    .arg("bv*+ba/b")
                    .arg("--merge-output-format")
                    .arg("mp4")
                    .arg("--continue")
                    .arg("--retries")
                    .arg("10")
                    .arg("--fragment-retries")
                    .arg("10")
                    .arg("-P")
                    .arg(&paths.out_dir)
                    .arg("--")
                    .arg(&url)
                    .status()
                    .map(|s| s.code().unwrap_or(1))
                    .unwrap_or(1),
                Err(e) => {
                    eprintln!("[ERR] {e}");
                    1
                }
            }
        }
        "torrent" => match tools::isolated_cmd(&paths.bin_dir, "aria2c") {
            Ok(mut cmd) => cmd
                .arg(format!("--dir={}", paths.out_dir.display()))
                .arg("--continue=true")
                .arg("--check-integrity=true")
                .arg("--seed-time=0")
                .arg("--enable-dht=true")
                .arg("--")
                .arg(&url)
                .status()
                .map(|s| s.code().unwrap_or(1))
                .unwrap_or(1),
            Err(e) => {
                eprintln!("[ERR] {e}");
                1
            }
        },
        _ => match tools::isolated_cmd(&paths.bin_dir, "aria2c") {
            Ok(mut cmd) => cmd
                .arg(format!("--dir={}", paths.out_dir.display()))
                .arg("--continue=true")
                .arg("-x")
                .arg("16")
                .arg("-s")
                .arg("16")
                .arg("--")
                .arg(&url)
                .status()
                .map(|s| s.code().unwrap_or(1))
                .unwrap_or(1),
            Err(e) => {
                eprintln!("[ERR] {e}");
                1
            }
        },
    };

    if rc == 0 {
        sessions::mark_done(&paths.sessions_dir, &paths.latest_file, &meta.id);
        println!(
            "{}",
            if is_en {
                "[OK] Done and removed from pending list."
            } else {
                "[OK] اكتمل التحميل وتمت إزالته من قائمة الانتظار."
            }
        );
    } else {
        println!(
            "{}",
            if is_en {
                format!("[SAVED] Resume with: dn start down (session {})", meta.id)
            } else {
                format!("[تم الحفظ] استأنف عبر: dn start down (جلسة {})", meta.id)
            }
        );
    }
}
