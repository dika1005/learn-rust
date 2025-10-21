use reqwest::Client;
use std::fs::File;
use std::io::Write;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let js_url = "https://v8.kuramanime.tel/assets/page-js/min/anime-episode.min.js?v=217";
    println!("Fetching JS: {}", js_url);
    let client = Client::new();
    let res = client.get(js_url).header("User-Agent", "Mozilla/5.0").send().await?;
    println!("Status: {}", res.status());
    let body = res.text().await?;
    let mut f = File::create("debug_anime_episode_js.js")?;
    f.write_all(body.as_bytes())?;
    println!("Saved JS to debug_anime_episode_js.js ({} bytes)", body.len());

    // Quick search for keywords
    let keywords = ["animeDownloadLink", "animeDownload", "ajax", "X-CSRF-TOKEN", "fetch", "$.get", "$.ajax", r"get(", r"post(", "data-content"];
    for kw in keywords.iter() {
        if body.contains(kw) {
            println!("Found keyword in JS: {}", kw);
        }
    }

    // Print snippet around 'animeDownloadLink' if present
    if let Some(idx) = body.find("animeDownloadLink") {
        let start = if idx > 200 { idx - 200 } else { 0 };
        let end = usize::min(body.len(), idx + 200);
        println!("--- context around 'animeDownloadLink' ---\n{}\n--- end ---", &body[start..end]);
    }

    Ok(())
}
