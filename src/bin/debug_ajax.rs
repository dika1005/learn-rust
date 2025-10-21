use learn_rust::parse_episode_media_from_html;
use reqwest::Client;
use std::fs::File;
use std::io::Write;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = "https://v8.kuramanime.tel/anime/4108/egao-no-taenai-shokuba-desu/episode/1";
    let client = Client::new();

    println!("Fetching episode page: {}", url);
    let res = client
        .get(url)
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await?;

    println!("Status: {}", res.status());
    let body = res.text().await?;

    // extract csrf
    let document = scraper::Html::parse_document(&body);
    let csrf_sel = scraper::Selector::parse("meta[name=\"csrf-token\"]").unwrap();
    let csrf = document
        .select(&csrf_sel)
        .next()
        .and_then(|e| e.value().attr("content"))
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow::anyhow!("CSRF not found in page"))?;

    println!("Found CSRF: {}", csrf);

    let api_url = format!(
        "{}?aEbpC1riS1zmUrK=s14vznXCI6&LbImhS26N3zsmB6=kuramadrive&page=1",
        url
    );

    println!("Calling AJAX API: {}", api_url);
    let api_res = client
        .get(&api_url)
        .header("User-Agent", "Mozilla/5.0")
        .header("Accept", "text/html, */*; q=0.01")
        .header("Referer", url)
        .header("X-Requested-With", "XMLHttpRequest")
        .header("X-CSRF-TOKEN", &csrf)
        .send()
        .await?;

    println!("API status: {}", api_res.status());
    let api_body = api_res.text().await?;

    let mut f = File::create("debug_api_response.html")?;
    f.write_all(api_body.as_bytes())?;
    println!("Saved API response to debug_api_response.html ({} bytes)", api_body.len());

    // parse
    match parse_episode_media_from_html(&api_body) {
        Ok(media) => println!("Parsed EpisodeMedia from API: {:#?}", media),
        Err(e) => println!("Failed to parse API response: {}", e),
    }

    Ok(())
}
