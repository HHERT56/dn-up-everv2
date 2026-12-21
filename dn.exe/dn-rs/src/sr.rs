use crate::tools;

pub fn search(query: &str, is_en: bool) {
    let q = query.trim();
    if q.is_empty() {
        eprintln!(
            "{}",
            if is_en {
                "Provide a course name or URL."
            } else {
                "أدخل اسم الدورة أو الرابط."
            }
        );
        return;
    }
    let client = tools::http_client();
    let encoded = q.replace(' ', "%20");
    println!(
        "{}",
        if is_en {
            format!("=== Searching for: {q} ===")
        } else {
            format!("=== جاري البحث عن: {q} ===")
        }
    );
    println!("  [1] Udemy Search: https://www.udemy.com/courses/search/?q={encoded}");

    let gh_api = format!("https://api.github.com/search/repositories?q={encoded}&per_page=5");
    if let Ok(resp) = client.get(&gh_api).send() {
        if let Ok(json) = resp.json::<serde_json::Value>() {
            if let Some(items) = json["items"].as_array() {
                for (i, item) in items.iter().enumerate() {
                    let name = item["full_name"].as_str().unwrap_or("");
                    let url = item["html_url"].as_str().unwrap_or("");
                    println!("  [GH-{}] {name} -> {url}", i + 1);
                }
            }
        }
    }
}

