use reqwest::Client;
use scraper::{Html, Selector};
use std::fs::File;
use std::io::Write;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = "https://v8.kuramanime.tel/anime/4108/egao-no-taenai-shokuba-desu/episode/1";
    println!("Fetching {}", url);
    let client = Client::new();
    let res = client
        .get(url)
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await?;

    println!("Status: {}", res.status());
    let body = res.text().await?;

    // Save to temp file
    let mut f = File::create("debug_episode_body.html")?;
    f.write_all(body.as_bytes())?;
    println!("Saved body to debug_episode_body.html ({} bytes)", body.len());

    let document = Html::parse_document(&body);
    let download_sel = Selector::parse("#animeDownloadLink").unwrap();
    let element_sel = Selector::parse("h6, a").unwrap();

    if let Some(section) = document.select(&download_sel).next() {
        let mut h6_count = 0usize;
        let mut a_count = 0usize;
        for el in section.select(&element_sel) {
            match el.value().name() {
                "h6" => {
                    h6_count += 1;
                    println!("h6: {}", el.text().collect::<String>());
                }
                "a" => {
                    a_count += 1;
                    println!("a: {} -> {:?}", el.text().collect::<String>(), el.value().attr("href"));
                }
                _ => {}
            }
        }
        println!("download section: h6={}, a={}", h6_count, a_count);
    } else {
        println!("No #animeDownloadLink section found in initial HTML.");
    }

    // Global counts for h6/a
    let mut global_h6 = 0usize;
    let mut global_a = 0usize;
    for el in document.select(&element_sel) {
        match el.value().name() {
            "h6" => global_h6 += 1,
            "a" => global_a += 1,
            _ => {}
        }
    }
    println!("Global counts: h6={}, a={}", global_h6, global_a);

    Ok(())
}
