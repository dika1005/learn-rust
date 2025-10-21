use reqwest::Client;
use scraper::{ Html, Selector };
use anyhow::Result;
use serde::{ Deserialize, Serialize };
use std::env;
use std::path::PathBuf;
use std::fs::{self, File};
use serde_json::json;
use std::io::Write;

#[cfg(feature = "browser")]
pub mod browser_pool;


// --- STRUKTUR DATA UTAMA ---

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AnimeItem {
    pub title: String,
    pub link: String,
    pub image_url: String,
    pub rating: String,
    pub episode: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AnimeDetail {
    pub title: String,
    pub alt_titles: String,
    pub image_url: String,
    pub synopsis: String,
    pub info: Vec<(String, String)>,
    pub genres: Vec<String>,
    pub themes: Vec<String>,
    pub episodes: Vec<String>, // Menyimpan URL halaman episode
    pub batch_links: Vec<String>, // Menyimpan URL halaman batch
}

// 💡 BARU: Struktur untuk menampung tautan unduhan yang sebenarnya
#[derive(Debug, Serialize, Deserialize)]
pub struct DownloadLink {
    pub resolution: String, // Contoh: "MKV 720p (Softsub) — (174.17 MB)"
    pub host: String, // Contoh: "MEGA", "kDrive", "PixelDrain"
    pub url: String,
}

// 💡 BARU: Struktur untuk mengembalikan detail media episode
#[derive(Debug, Serialize, Deserialize)]
pub struct EpisodeMedia {
    pub title: String,
    pub media_links: Vec<DownloadLink>,
}

#[derive(Debug, Serialize)]
pub struct AnimeListResponse {
    pub current_page: u32,
    pub total_pages: u32,
    pub data: Vec<AnimeItem>,
}

// --- FUNGSI UTILITY ---

fn clean_text(text: String) -> String {
    // Memastikan pembersihan spasi dan karakter whitespace lainnya.
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

// Simple filesystem-backed rate limiter for browser fallback.
// Stores a small JSON file with { window_start: epoch_seconds, count: u32 }.
struct RateLimiterFS {}

impl RateLimiterFS {
    fn rate_file_path() -> PathBuf {
        if let Ok(p) = env::var("BROWSER_FALLBACK_RATE_FILE") {
            PathBuf::from(p)
        } else {
            // default to temp dir
            let mut p = std::env::temp_dir();
            p.push("browser_fallback_rate.json");
            p
        }
    }

    /// Allow or deny. Returns Ok(true) if allowed, Ok(false) if rate-limited.
    fn allow(max: u32, window_secs: u64) -> Result<bool> {
        let path = Self::rate_file_path();
        let now = chrono::Utc::now().timestamp();

        // Read existing
        let mut window_start = now;
        let mut count: u32 = 0;

        if path.exists() {
            match fs::read_to_string(&path) {
                Ok(s) => {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                        if let Some(ws) = v.get("window_start").and_then(|vv| vv.as_i64()) {
                            window_start = ws;
                        }
                        if let Some(c) = v.get("count").and_then(|vv| vv.as_u64()) {
                            count = c as u32;
                        }
                    }
                }
                Err(e) => {
                    log_warn(&format!("Failed to read rate file {}: {}", path.display(), e));
                }
            }
        }

        if now - window_start > window_secs as i64 {
            // reset
            window_start = now;
            count = 0;
        }

        if count < max {
            count += 1;
            // write back
            let tmp = path.with_extension("tmp");
            if let Ok(mut f) = File::create(&tmp) {
                let obj = json!({"window_start": window_start, "count": count});
                if f.write_all(obj.to_string().as_bytes()).is_ok() {
                    let _ = fs::rename(&tmp, &path);
                }
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

// Small helpers for logging to stderr with timestamps.
fn log_info(msg: &str) {
    let t = chrono::Utc::now().to_rfc3339();
    eprintln!("[INFO] {} - {}", t, msg);
}

fn log_warn(msg: &str) {
    let t = chrono::Utc::now().to_rfc3339();
    eprintln!("[WARN] {} - {}", t, msg);
}


// --- FUNGSI SCRAPING UTAMA (Semua fungsi ini tetap sama) ---

pub async fn scrape_ongoing_anime(page: u32) -> Result<Vec<AnimeItem>> {
    let url = format!("https://v8.kuramanime.tel/quick/ongoing?order_by=updated&page={}", page);
    let body = Client::new()
        .get(&url)
        .header("User-Agent", "Mozilla/5.0")
        .send().await?
        .text().await?;

    let document = Html::parse_document(&body);
    let mut results = Vec::new();

    let anime_selector = Selector::parse(".product__item").unwrap();
    let title_sel = Selector::parse(".product__item__text h5 a").unwrap();
    let img_sel = Selector::parse(".set-bg").unwrap();
    let ep_sel = Selector::parse(".ep span").unwrap();
    let rating_sel = Selector::parse(".product__item__pic .comment span").unwrap();

    for element in document.select(&anime_selector) {
        let title = element
            .select(&title_sel)
            .next()
            .map(|t| clean_text(t.inner_html()))
            .unwrap_or_default();

        let link = element
            .select(&title_sel)
            .next()
            .and_then(|a| a.value().attr("href"))
            .unwrap_or("")
            .to_string();

        let image_url = element
            .select(&img_sel)
            .next()
            .and_then(|a| a.value().attr("data-setbg"))
            .unwrap_or("")
            .to_string();

        let episode = element
            .select(&ep_sel)
            .next()
            .map(|e| clean_text(e.inner_html()))
            .unwrap_or("-".to_string());

        let rating = element
            .select(&rating_sel)
            .next()
            .map(|r| clean_text(r.inner_html()))
            .unwrap_or("-".to_string());

        if !title.is_empty() {
            results.push(AnimeItem {
                title,
                link,
                image_url,
                rating,
                episode: Some(episode),
            });
        }
    }

    Ok(results)
}

pub async fn scrape_completed_anime(page: u32) -> Result<Vec<AnimeItem>> {
    let url = format!("https://v8.kuramanime.tel/quick/finished?order_by=ascending&page={}", page);
    let res = Client::new()
        .get(&url)
        .header("User-Agent", "Mozilla/5.0")
        .send().await?
        .text().await?;

    let document = Html::parse_document(&res);
    let mut results = Vec::new();

    let anime_selector = Selector::parse("div.col-lg-4.col-md-6.col-sm-6").unwrap();
    let title_selector = Selector::parse("h5 a").unwrap();
    let img_selector = Selector::parse(".product__item__pic").unwrap();
    let rating_selector = Selector::parse(".ep span").unwrap();

    for anime in document.select(&anime_selector) {
        let title = anime
            .select(&title_selector)
            .next()
            .map(|e| clean_text(e.inner_html()))
            .unwrap_or("Unknown".to_string());

        let link = anime
            .select(&title_selector)
            .next()
            .and_then(|e| e.value().attr("href"))
            .unwrap_or("no link")
            .to_string();

        let image_url = anime
            .select(&img_selector)
            .next()
            .and_then(|e| e.value().attr("data-setbg"))
            .unwrap_or("no image")
            .to_string();

        let rating = anime
            .select(&rating_selector)
            .next()
            .map(|e| clean_text(e.inner_html()))
            .unwrap_or("-".to_string());

        if !title.is_empty() {
            results.push(AnimeItem { title, link, image_url, rating, episode: None });
        }
    }
    Ok(results)
}

pub async fn scrape_search_results(query: &str) -> Result<AnimeListResponse> {
    let encoded_query = urlencoding::encode(query);
    let url = format!("https://v8.kuramanime.tel/anime?search={}&order_by=oldest", encoded_query);

    let res = Client::new()
        .get(&url)
        .header("User-Agent", "Mozilla/5.0")
        .send().await?
        .text().await?;

    let document = Html::parse_document(&res);
    let mut results = Vec::new();

    let anime_selector = Selector::parse("div.col-lg-4.col-md-6.col-sm-6").unwrap();
    let title_selector = Selector::parse("h5 a").unwrap();
    let img_selector = Selector::parse(".product__item__pic").unwrap();
    let rating_selector = Selector::parse(".ep span").unwrap();

    for anime in document.select(&anime_selector) {
        let title = anime
            .select(&title_selector)
            .next()
            .map(|e| clean_text(e.inner_html()))
            .unwrap_or("Unknown".to_string());

        let link = anime
            .select(&title_selector)
            .next()
            .and_then(|e| e.value().attr("href"))
            .unwrap_or("no link")
            .to_string();

        let image_url = anime
            .select(&img_selector)
            .next()
            .and_then(|e| e.value().attr("data-setbg"))
            .unwrap_or("no image")
            .to_string();

        let rating = anime
            .select(&rating_selector)
            .next()
            .map(|e| clean_text(e.inner_html()))
            .unwrap_or("-".to_string());

        if !title.is_empty() {
            results.push(AnimeItem {
                title,
                link,
                image_url,
                rating,
                episode: None,
            });
        }
    }
    
    // ✅ PERBAIKAN: Kembalikan struct AnimeListResponse
    Ok(AnimeListResponse {
        current_page: 1, // Atur nilai default karena pencarian tidak berhalaman
        total_pages: 1,
        data: results,
    })
}

pub async fn scrape_anime_detail(url: &str) -> Result<AnimeDetail> {
    let client = Client::new();
    let res = client.get(url).send().await?.text().await?;
    let document = Html::parse_document(&res);

    // Selektor
    let title_sel = Selector::parse(".anime__details__title h3").unwrap();
    let alt_sel = Selector::parse(".anime__details__title span").unwrap();
    let img_sel = Selector::parse(".anime__details__pic").unwrap();
    let synopsis_sel = Selector::parse("#synopsisField").unwrap();
    let info_sel = Selector::parse(".anime__details__widget ul li").unwrap();

    // Judul Utama
    let title = document
        .select(&title_sel)
        .next()
        .map(|e| clean_text(e.text().collect::<String>()))
        .unwrap_or_default();

    // Judul Alternatif
    let alt_titles = document
        .select(&alt_sel)
        .next()
        .map(|e| clean_text(e.text().collect::<String>()))
        .unwrap_or_default();

    // Gambar Utama
    let image_url = document
        .select(&img_sel)
        .next()
        .and_then(|e| e.value().attr("data-setbg"))
        .unwrap_or("")
        .to_string();

    // Sinopsis
    let synopsis = document
        .select(&synopsis_sel)
        .next()
        .map(|e| clean_text(e.text().collect::<String>()))
        .unwrap_or_default();

    // Info (key-value)
    let mut info = Vec::new();
    for li in document.select(&info_sel) {
        let key = li
            .select(&Selector::parse("span").unwrap())
            .next()
            .map(|e| clean_text(e.text().collect::<String>()))
            .unwrap_or_default();

        let value = li
            .select(&Selector::parse(".col-9").unwrap())
            .next()
            .map(|e| clean_text(e.text().collect::<String>()))
            .unwrap_or_default();

        if !key.is_empty() && !value.is_empty() {
            info.push((key, value));
        }
    }

    // Ekstraksi Genre dan Tema dari vektor info (FIXED LOGIC)
    let mut genres = Vec::new();
    let mut themes = Vec::new();

    for (key, value) in &info {
        let trimmed_key = key.trim();

        if trimmed_key == "Genre:" {
            genres = value
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        } else if trimmed_key == "Tema:" {
            themes = value
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
    }

    // Link Episode (dari data-content popover)
    let mut episodes = Vec::new();
    if let Some(ep_tag) = document.select(&Selector::parse("#episodeLists").unwrap()).next() {
        if let Some(content) = ep_tag.value().attr("data-content") {
            let fragment = Html::parse_fragment(content);
            let a_sel = Selector::parse("a").unwrap();
            episodes = fragment
                .select(&a_sel)
                .filter_map(|a|
                    a.value().attr("href").map(|s| s.to_string())
                )
                .collect();
        }
    }
    // Build and return the AnimeDetail
    Ok(AnimeDetail {
        title,
        alt_titles,
        image_url,
        synopsis,
        info,
        genres,
        themes,
        episodes,
        batch_links: Vec::new(),
    })
}

pub async fn get_episode_media_with_csrf(url: &str) -> Result<EpisodeMedia> {
    // 1. Dapatkan halaman utama untuk mengambil CSRF token and try fast-path
    let client = Client::new();
    let res = client
        .get(url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36")
        .send().await?;

    let body = res.text().await?;

    // Fast-path: try parsing the initial episode page for download links.
    let body_for_parse = body.clone();
    let maybe_episode_media: Result<EpisodeMedia> = tokio::task::spawn_blocking(move || -> Result<EpisodeMedia> {
        parse_episode_media_from_html(&body_for_parse)
    })
    .await?
    .map_err(|e| e);

    if let Ok(episode_media) = maybe_episode_media {
        let total = episode_media.media_links.len();
        let probable_count = episode_media.media_links.iter().filter(|l| is_probable_download_link(l)).count();
        println!("Fast-path parse found {} links, {} probable downloads", total, probable_count);
        if probable_count > 0 {
            for l in episode_media.media_links.iter().filter(|l| is_probable_download_link(l)).take(5) {
                println!("  probable: {} -> {}", l.host, l.url);
            }
            println!("Returning fast-path result without AJAX.");
            return Ok(episode_media);
        } else {
            println!("No probable download links found in initial HTML; falling back to AJAX/CSRF flow.");
        }
    }

    // Otherwise, extract CSRF token in blocking task because `scraper::Html` is !Send
    let body_clone = body.clone();
    let csrf_token: String = tokio::task::spawn_blocking(move || -> Result<String> {
        let document = Html::parse_document(&body_clone);
        let csrf_sel = Selector::parse("meta[name=\"csrf-token\"]").unwrap();
        let token = document
            .select(&csrf_sel)
            .next()
            .and_then(|e| e.value().attr("content"))
            .ok_or_else(|| anyhow::anyhow!("CSRF token not found"))?
            .to_string();
        Ok(token)
    })
    .await?
    .map_err(|e| e)?;

    // 3. Panggil fungsi scrape_episode_media dengan token yang didapat
    scrape_episode_media(&client, url, &csrf_token).await
}

pub async fn scrape_episode_media(client: &Client, url: &str, csrf_token: &str) -> Result<EpisodeMedia> {
    let api_url = format!(
        "{}?aEbpC1riS1zmUrK=s14vznXCI6&LbImhS26N3zsmB6=kuramadrive&page=1",
        url
    );

    // Gunakan client yang sudah ada
    let res = client
        .get(&api_url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36")
        .header("Accept", "text/html, */*; q=0.01")
        .header("Referer", url)
        .header("X-Requested-With", "XMLHttpRequest")
        .header("X-CSRF-TOKEN", csrf_token)
        .send().await?;

    println!("Status Code: {}", res.status());
    let body = res.text().await?;

    println!("----- RESPONS API DITEMUKAN -----");
    println!("{}", body);
    println!("---------------------------------------");

    // Parsing HTML with `scraper` is !Send, so call the sync parser in a blocking task
    let episode_media = tokio::task::spawn_blocking(move || -> Result<EpisodeMedia> {
        parse_episode_media_from_html(&body)
    })
    .await?
    .map_err(|e| e)?;

    Ok(episode_media)
}

/// HTTP-first API that optionally falls back to a headless browser render when
/// the HTTP flow doesn't return probable download links.
///
/// This function is feature-gated: the `browser` Cargo feature enables the
/// headless Chromium fallback. When the feature is disabled, this function
/// behaves the same as `get_episode_media_with_csrf` (i.e., only HTTP-based).
pub async fn get_episode_media_with_browser_fallback(url: &str, allow_browser_fallback: bool) -> Result<EpisodeMedia> {
    // Try normal HTTP flow first
    match get_episode_media_with_csrf(url).await {
        Ok(media) => {
            // If we found any probable download links, return immediately
            let probable = media.media_links.iter().filter(|l| is_probable_download_link(l)).count();
            if probable > 0 {
                return Ok(media);
            }
            // otherwise, fallthrough to browser if allowed
        }
        Err(e) => {
            // If HTTP flow failed, we may still want to try the browser fallback
            eprintln!("HTTP flow error: {}", e);
        }
    }

    // If browser fallback is not allowed, return an error indicating no links found.
    if !allow_browser_fallback {
        return Err(anyhow::anyhow!("No probable download links found and browser fallback not allowed"));
    }

    // Browser fallback is feature-gated; compile-time guard
    #[cfg(not(feature = "browser"))]
    {
        return Err(anyhow::anyhow!("Browser fallback requested but crate built without the `browser` feature"));
    }

    // Actual browser path (only compiled when feature `browser` enabled)
    #[cfg(feature = "browser")]
    {
        // Prefer reusing a global BrowserPool when available to avoid launching a new
        // Chromium process per-request.
        let url_owned = url.to_string();
        let rendered_media = tokio::task::spawn_blocking(move || -> Result<EpisodeMedia> {
            if env::var("ENABLE_BROWSER_FALLBACK").unwrap_or_default() != "1" {
                return Err(anyhow::anyhow!("Browser fallback disabled by runtime config (ENABLE_BROWSER_FALLBACK)"));
            }

            // Rate-limiter: default allow 5 launches per 3600 seconds (1 hour).
            let max_per_window: u32 = env::var("BROWSER_FALLBACK_MAX_PER_HOUR").ok().and_then(|s| s.parse().ok()).unwrap_or(5);
            let window_secs: u64 = 3600;
            match RateLimiterFS::allow(max_per_window, window_secs) {
                Ok(true) => log_info(&format!("Browser fallback allowed (max {}/{}s)", max_per_window, window_secs)),
                Ok(false) => {
                    log_warn("Browser fallback rate limit exceeded");
                    return Err(anyhow::anyhow!("Browser fallback rate limit exceeded"));
                }
                Err(e) => {
                    log_warn(&format!("Rate limiter error: {}", e));
                    return Err(anyhow::anyhow!("Rate limiter error"));
                }
            }

            // Try to use global pool if initialized
            if let Some(pool) = crate::browser_pool::get_global_pool() {
                // Use pool.render_page with a 20s timeout
                match pool.render_page(&url_owned, 20000) {
                    Ok(html) => {
                        let media = parse_episode_media_from_html(&html)?;
                        return Ok(media);
                    }
                    Err(e) => {
                        return Err(anyhow::anyhow!("BrowserPool render error: {}", e));
                    }
                }
            }

            // Fallback to spawning a browser instance if pool isn't available
            use headless_chrome::{Browser, LaunchOptionsBuilder};
            let options = LaunchOptionsBuilder::default()
                .headless(true)
                .window_size(Some((1280, 900)))
                .build()
                .map_err(|e| anyhow::anyhow!("Failed to build browser launch options: {}", e))?;

            let browser = Browser::new(options).map_err(|e| anyhow::anyhow!("Failed to launch browser: {}", e))?;
            let tab = browser.new_tab().map_err(|e| anyhow::anyhow!("Failed to open tab: {}", e))?;

            tab.navigate_to(&url_owned).map_err(|e| anyhow::anyhow!("Navigation error: {}", e))?;
            tab.wait_until_navigated().map_err(|e| anyhow::anyhow!("Navigation wait error: {}", e))?;

            // Wait up to 20s for the #animeDownloadLink to get populated
            let start = std::time::Instant::now();
            let timeout = std::time::Duration::from_secs(20);
            while start.elapsed() < timeout {
                let script = r#"
                    (function(){
                        var el = document.querySelector('#animeDownloadLink');
                        if(!el) return 0;
                        return el.querySelectorAll('h6, a').length;
                    })()
                "#;
                match tab.evaluate(script, false) {
                    Ok(eval_res) => {
                        if let Some(val) = eval_res.value {
                            if let Some(n) = val.as_u64() {
                                if n > 0 {
                                    break;
                                }
                            }
                        }
                    }
                    Err(_) => {}
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }

            // Grab final HTML
            let html = tab.get_content().map_err(|e| anyhow::anyhow!("Failed to get content: {}", e))?;

            // Parse synchronously
            let media = parse_episode_media_from_html(&html)?;
            Ok(media)
        })
        .await
        .map_err(|e| anyhow::anyhow!("Browser thread join error: {}", e))?;

        return rendered_media;
    }
}

// Synchronous parser extracted so it can be unit-tested without network.
// Make crate-visible so debug binaries in the same crate can call it.
pub fn parse_episode_media_from_html(body: &str) -> Result<EpisodeMedia> {
    let document = Html::parse_document(body);
    let download_section_sel = Selector::parse("#animeDownloadLink").unwrap();
    let title_sel = Selector::parse("#episodeTitle").unwrap();

    let episode_title = document
        .select(&title_sel)
        .next()
        .map(|e| clean_text(e.text().collect::<String>()))
        .unwrap_or_default();

    let mut media_links = Vec::new();
    if let Some(download_section) = document.select(&download_section_sel).next() {
        let element_sel = Selector::parse("h6, a").unwrap();
        let mut current_resolution = String::new();

        for element in download_section.select(&element_sel) {
            match element.value().name() {
                "h6" => {
                    current_resolution = clean_text(element.text().collect::<String>());
                }
                "a" => {
                    if let Some(link_url) = element.value().attr("href") {
                        let host = clean_text(element.text().collect::<String>());
                        if !host.contains("Proses...") {
                            media_links.push(DownloadLink {
                                resolution: current_resolution.clone(),
                                host,
                                url: link_url.to_string(),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // Fallback: if no links were found in #animeDownloadLink, scan the whole document
    // for patterns of <h6> (resolution) followed by one or more <a> links.
    if media_links.is_empty() {
        let element_sel = Selector::parse("h6, a").unwrap();
        let mut current_resolution = String::new();

        for element in document.select(&element_sel) {
            match element.value().name() {
                "h6" => {
                    current_resolution = clean_text(element.text().collect::<String>());
                }
                "a" => {
                    if let Some(link_url) = element.value().attr("href") {
                        let host = clean_text(element.text().collect::<String>());
                        if !host.contains("Proses...") {
                            media_links.push(DownloadLink {
                                resolution: current_resolution.clone(),
                                host,
                                url: link_url.to_string(),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
    }

    Ok(EpisodeMedia {
        title: episode_title,
        media_links,
    })
}

// Heuristic to decide whether a parsed link is likely a real download link.
fn is_probable_download_link(link: &DownloadLink) -> bool {
    // Must be an absolute http(s) URL
    let url = link.url.to_lowercase();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return false;
    }

    // Known storage/host patterns
    let hosts = [
        "pixeldrain.com",
        "mypikpak.com",
        "dropbox.com",
        "kuramadrive.com",
        "mega.co",
        "mega.nz",
        "drive.google.com",
        "kdrive",
        "kturbo",
        "pixeldrain",
        "mega",
        "filemoon",
        "rpmshare",
    ];

    for h in hosts.iter() {
        if url.contains(h) {
            return true;
        }
    }

    // Fallback: check host text for common words that indicate downloads (MEGA, kDrive, etc.)
    let host_text = link.host.to_lowercase();
    let host_keywords = ["mega", "kdrive", "kturbo", "pixeldrain", "dropbox", "mypikpak", "filemoon", "rpmshare", "extra"];
    for k in host_keywords.iter() {
        if host_text.contains(k) {
            return true;
        }
    }

    false
}

// 💡 BARU: FUNGSI SCRAPING MEDIA DARI HALAMAN EPISODE
/// Mengambil tautan unduhan dari halaman episode yang sebenarnya.


// --- UNIT TESTS ---

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Error;

    // ... (Semua unit test lama tetap ada)

    // 💡 UNIT TEST BARU: Testing scraping media
    // This network test is ignored by default because it depends on a live website.
    #[tokio::test]
    #[ignore]
    async fn test_scrape_episode_media() -> Result<(), Error> {
        let url = "https://v8.kuramanime.tel/anime/4108/egao-no-taenai-shokuba-desu/episode/1";
        // Use the helper that fetches the CSRF token and then scrapes
        let result = get_episode_media_with_csrf(url).await?;

        // Minimal harus ada tautan yang ditemukan
        assert!(!result.media_links.is_empty(), "Hasil tautan media tidak boleh kosong.");

        // Verifikasi bahwa resolusi terisi dan host terisi
        assert!(
            result.media_links.iter().all(|l| !l.resolution.is_empty() && !l.host.is_empty()),
            "Semua tautan harus memiliki resolusi dan host yang terisi."
        );

        println!("✅ Detail Media Episode: {:#?}", result);
        Ok(())
    }

    #[test]
    fn test_parse_episode_media_from_html() -> Result<(), Error> {
        let sample_html = r#"
            <div>
                <span id="episodeTitle">Sample Episode Title</span>
                <div id="animeDownloadLink">
                    <h6>MKV 720p (Softsub) — (174.17 MB)</h6>
                    <a href="https://example.com/file1">MEGA</a>
                    <h6>MP4 480p — (120 MB)</h6>
                    <a href="https://example.com/file2">kDrive</a>
                </div>
            </div>
        "#;

        let parsed = parse_episode_media_from_html(sample_html)?;
        assert_eq!(parsed.title, "Sample Episode Title");
        assert_eq!(parsed.media_links.len(), 2);
        assert_eq!(parsed.media_links[0].resolution, "MKV 720p (Softsub) — (174.17 MB)");
        assert_eq!(parsed.media_links[0].host, "MEGA");
        assert_eq!(parsed.media_links[0].url, "https://example.com/file1");
        Ok(())
    }
}
