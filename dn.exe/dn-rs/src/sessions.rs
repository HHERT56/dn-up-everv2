use crate::selector::parse_selection;
use chrono::Local;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMeta {
    pub id: String,
    pub kind: String,
    pub target: String,
    pub created_at: String,
    pub format: String,
}

pub fn hash_id(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    hex::encode(hasher.finalize())[..12].to_string()
}

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}...")
    } else {
        collected
    }
}

pub fn save_session(
    sessions_dir: &Path,
    latest_file: &Path,
    kind: &str,
    target: &str,
    format: &str,
) -> SessionMeta {
    let id = hash_id(&format!("{kind}:{target}"));
    let sdir = sessions_dir.join(&id);
    let _ = fs::create_dir_all(&sdir);

    let meta = SessionMeta {
        id: id.clone(),
        kind: kind.to_string(),
        target: target.to_string(),
        created_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        format: format.to_string(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&meta) {
        let _ = fs::write(sdir.join("meta.json"), json);
    }
    let _ = fs::write(latest_file, &id);
    meta
}

pub fn mark_done(sessions_dir: &Path, latest_file: &Path, id: &str) {
    let _ = fs::remove_dir_all(sessions_dir.join(id));
    if let Ok(latest) = fs::read_to_string(latest_file) {
        if latest.trim() == id {
            let _ = fs::remove_file(latest_file);
        }
    }
}

pub fn load_all(sessions_dir: &Path) -> Vec<(PathBuf, SessionMeta)> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(sessions_dir) else {
        return out;
    };
    for e in entries.flatten() {
        let p = e.path();
        let meta_path = p.join("meta.json");
        if meta_path.is_file() {
            if let Ok(raw) = fs::read_to_string(&meta_path) {
                if let Ok(meta) = serde_json::from_str::<SessionMeta>(&raw) {
                    out.push((p, meta));
                }
            }
        }
    }
    out.sort_by(|a, b| a.1.created_at.cmp(&b.1.created_at));
    out
}

pub fn list(sessions_dir: &Path, latest_file: &Path, is_en: bool) {
    let items = load_all(sessions_dir);
    if items.is_empty() {
        println!(
            "{}",
            if is_en {
                "No pending sessions."
            } else {
                "لا توجد جلسات في حالة الانتظار."
            }
        );
        return;
    }
    let latest = fs::read_to_string(latest_file).unwrap_or_default();
    let latest = latest.trim();

    for (i, (_, m)) in items.iter().enumerate() {
        let tag = if m.id == latest {
            if is_en { " [latest]" } else { " [الأخيرة]" }
        } else {
            ""
        };
        let disp = truncate_chars(&m.target, 124);
        let fmt = if m.format.is_empty() {
            String::new()
        } else {
            format!(" [fmt:{}]", m.format)
        };
        println!("{}) [{}] ({}){}{} {} -- {}", i + 1, m.id, m.kind, fmt, tag, m.created_at, disp);
    }
}

pub fn clean(sessions_dir: &Path, is_en: bool) {
    let mut removed = 0usize;
    if let Ok(entries) = fs::read_dir(sessions_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let meta = p.join("meta.json");
            let valid = meta.is_file()
                && fs::read_to_string(&meta)
                    .ok()
                    .and_then(|s| serde_json::from_str::<SessionMeta>(&s).ok())
                    .map(|m| !m.target.trim().is_empty())
                    .unwrap_or(false);
            if !valid {
                let _ = fs::remove_dir_all(&p);
                removed += 1;
            }
        }
    }
    if is_en {
        println!("Cleanup complete: removed {removed} session(s).");
    } else {
        println!("تم التنظيف: حُذفت {removed} جلسة.");
    }
}

pub fn remove(sessions_dir: &Path, expr: &str, is_en: bool) {
    let items = load_all(sessions_dir);
    if items.is_empty() {
        eprintln!(
            "{}",
            if is_en {
                "No saved sessions."
            } else {
                "لا توجد جلسات محفوظة."
            }
        );
        return;
    }

    let indices = parse_selection(expr, items.len());
    if indices.is_empty() {
        eprintln!(
            "{}",
            if is_en {
                "No matching sessions."
            } else {
                "لا توجد جلسات مطابقة."
            }
        );
        return;
    }

    for idx in indices {
        let (path, meta) = &items[idx - 1];
        let _ = fs::remove_dir_all(path);
        if is_en {
            println!("Removed session #{idx} [{}].", meta.id);
        } else {
            println!("تم حذف الجلسة رقم {idx} [{}].", meta.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_truncate_utf8_safe() {
        let ar = "مرحباً بك في أداة التحميل السريع";
        let out = truncate_chars(ar, 6);
        assert!(out.ends_with("..."));
        assert_eq!(out.chars().count(), 9);
    }
}

