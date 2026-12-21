mod selector;
mod sessions;
mod sr;
mod tools;
mod udemy_drm;

use directories::BaseDirs;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

struct AppPaths {
    bin_dir: PathBuf,
    sessions_dir: PathBuf,
    cdm_dir: PathBuf,
    out_dir: PathBuf,
    latest_file: PathBuf,
    lang_file: PathBuf,
}

impl AppPaths {
    fn init() -> io::Result<Self> {
        let base = BaseDirs::new().expect("Cannot resolve Windows directories");
        let data = base.data_local_dir().join("dn");
        let bin_dir = data.join("bin");
        let sessions_dir = data.join("sessions");
        let cdm_dir = data.join("cdm");
        let out_dir = base
            .download_dir()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| base.home_dir().join("Downloads"));

        fs::create_dir_all(&bin_dir)?;
        fs::create_dir_all(&sessions_dir)?;
        fs::create_dir_all(&cdm_dir)?;
        fs::create_dir_all(&out_dir)?;

        Ok(Self {
            bin_dir,
            sessions_dir,
            cdm_dir,
            out_dir,
            latest_file: data.join("latest_session"),
            lang_file: data.join("lang"),
        })
    }
}

fn ensure_lang(lang_file: &Path) -> bool {
    if let Ok(raw) = fs::read_to_string(lang_file) {
        return raw.trim().eq_ignore_ascii_case("en");
    }
    println!("Choose language / اختر اللغة:\n  1) العربية\n  2) English");
    print!("> ");
    let _ = io::stdout().flush();
    let mut input = String::new();
    let _ = io::stdin().read_line(&mut input);
    let is_en = matches!(input.trim().to_lowercase().as_str(), "2" | "en" | "english");
    let _ = fs::write(lang_file, if is_en { "en" } else { "ar" });
    is_en
}

fn sanitize_url(raw: &str) -> String {
    raw.trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == '<' || c == '>')
        .to_string()
}

fn detect_kind(u: &str) -> &'static str {
    let l = u.to_lowercase();
    if l.contains("udemy.com/course") {
        "udemy"
    } else if l.contains("abwaab.com") && (l.contains("lesson/") || l.contains("lesson=")) {
        "drm"
    } else if l.contains("youtube.com")
        || l.contains("youtu.be")
        || l.contains("vimeo.com")
        || l.contains("tiktok.com")
    {
        "yt"
    } else if l.starts_with("magnet:") || l.ends_with(".torrent") {
        "torrent"
    } else {
        "direct"
    }
}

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
                    .args([
                        "-f",
                        "bv*+ba/b",
                        "--merge-output-format",
                        "mp4",
                        "--continue",
                        "--retries",
                        "10",
                        "--fragment-retries",
                        "10",
                        "-P",
                        &paths.out_dir.to_string_lossy(),
                        "--",
                        &url,
                    ])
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
                .args([
                    &format!("--dir={}", paths.out_dir.display()),
                    "--continue=true",
                    "--check-integrity=true",
                    "--seed-time=0",
                    "--enable-dht=true",
                    "--",
                    &url,
                ])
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
                .args([
                    &format!("--dir={}", paths.out_dir.display()),
                    "--continue=true",
                    "-x",
                    "16",
                    "-s",
                    "16",
                    "--",
                    &url,
                ])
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

fn print_help(paths: &AppPaths, is_en: bool) {
    if is_en {
        println!(
            r#"dn (Full Rust Edition - Windows)

Commands:
  dn "<url>"              Download video / direct / torrent / udemy / abwaab
  dn start down           Resume an incomplete session
  dn list                 Show pending sessions
  dn rm <num|range|all>   Remove session, range (1-6 !4), or all
  dn clean                Remove empty/broken sessions
  dn sr "<query>"         Search courses (dn-sr)
  dn udemy "<url>"        Download a Udemy course
  dn drm "<url>"          Download a DRM stream
  dn-tool-up              Update all isolated tools (yt-dlp, aria2c, ffmpeg, deno)
  dn lang [ar|en]         Change interface language

Isolated bin folder: {}
CDM (.wvd) folder:   {}"#,
            paths.bin_dir.display(),
            paths.cdm_dir.display()
        );
    } else {
        println!(
            r#"dn (النسخة الكاملة بلغة Rust - ويندوز)

الأوامر:
  dn "<رابط>"             تحميل فيديو / مباشر / تورنت / Udemy / Abwaab
  dn start down           استئناف جلسة غير مكتملة
  dn list                 عرض الجلسات قيد الانتظار
  dn rm <رقم|نطاق|all>    حذف جلسة، نطاق (مثال: 1-6 !4)، أو الكل
  dn clean                حذف الجلسات الفارغة أو التالفة
  dn sr "<اسم>"           البحث عن الدورات (dn-sr)
  dn udemy "<رابط>"       تحميل دورة Udemy
  dn drm "<رابط>"         تحميل بث DRM
  dn-tool-up              تحديث جميع الأدوات المعزولة (yt-dlp, aria2c, ffmpeg, deno)
  dn lang [ar|en]         تغيير لغة الأداة

مجلد الأدوات المعزولة: {}
مجلد ملفات CDM (.wvd): {}"#,
            paths.bin_dir.display(),
            paths.cdm_dir.display()
        );
    }
}

fn main() {
    let paths = AppPaths::init().expect("Failed to initialize dn directories");
    let args: Vec<String> = env::args().collect();

    let exe_name = args
        .first()
        .map(|s| {
            Path::new(s)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
        })
        .unwrap_or_default();

    if exe_name == "dn-tool-up" {
        tools::run_tool_up(&paths.bin_dir);
        return;
    }

    if args.len() >= 2 && args[1] == "lang" {
        if let Some(l) = args.get(2) {
            let is_en = l.eq_ignore_ascii_case("en") || l.eq_ignore_ascii_case("english");
            let _ = fs::write(&paths.lang_file, if is_en { "en" } else { "ar" });
            println!(
                "{}",
                if is_en {
                    "Language saved: English"
                } else {
                    "تم حفظ اللغة: العربية"
                }
            );
        } else {
            let _ = fs::remove_file(&paths.lang_file);
            ensure_lang(&paths.lang_file);
        }
        return;
    }

    let is_en = ensure_lang(&paths.lang_file);
    if args.len() < 2 {
        print_help(&paths, is_en);
        return;
    }

    match args[1].as_str() {
        "-h" | "--help" | "help" => print_help(&paths, is_en),
        "dn-tool-up" | "update" => tools::run_tool_up(&paths.bin_dir),
        "list" => sessions::list(&paths.sessions_dir, &paths.latest_file, is_en),
        "clean" => sessions::clean(&paths.sessions_dir, is_en),
        "rm" => sessions::remove(&paths.sessions_dir, &args[2..].join(" "), is_en),
        "sr" => sr::search(&args[2..].join(" "), is_en),
        "udemy" => {
            if let Some(u) = args.get(2) {
                run_download(&paths, "udemy", u, is_en);
            }
        }
        "drm" => {
            if let Some(u) = args.get(2) {
                run_download(&paths, "drm", u, is_en);
            }
        }
        "start" if args.get(2).map(|s| s.as_str()) == Some("down") => {
            let items = sessions::load_all(&paths.sessions_dir);
            if items.is_empty() {
                eprintln!(
                    "{}",
                    if is_en {
                        "No incomplete sessions."
                    } else {
                        "لا توجد جلسات غير مكتملة."
                    }
                );
                return;
            }
            sessions::list(&paths.sessions_dir, &paths.latest_file, is_en);
            print!(
                "{}",
                if is_en {
                    "Select # (Enter for latest): "
                } else {
                    "اختر الرقم (Enter للأخيرة): "
                }
            );
            let _ = io::stdout().flush();
            let mut choice = String::new();
            let _ = io::stdin().read_line(&mut choice);
            let idx = choice.trim().parse::<usize>().unwrap_or(items.len());
            if idx >= 1 && idx <= items.len() {
                let m = &items[idx - 1].1;
                run_download(&paths, &m.kind, &m.target, is_en);
            }
        }
        url => run_download(&paths, detect_kind(url), url, is_en),
    }
}

