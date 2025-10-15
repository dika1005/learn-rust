use reqwest::Client;
use scraper::{ Html, Selector };
use anyhow::Result;
use serde::{ Deserialize, Serialize };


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

// --- FUNGSI UTILITY ---

fn clean_text(text: String) -> String {
    // Memastikan pembersihan spasi dan karakter whitespace lainnya.
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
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

pub async fn scrape_search_results(query: &str) -> Result<Vec<AnimeItem>> {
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
            results.push(AnimeItem { title, link, image_url, rating, episode: None });
        }
    }
    Ok(results)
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
                    a
                        .value()
                        .attr("href")
                        .map(|s| s.to_string())
                )
                .collect();
        }
    }

    // Link Batch
    let mut batch_links = Vec::new();
    if
        let Some(batch_tag) = document
            .select(&Selector::parse("#episodeBatchLists").unwrap())
            .next()
    {
        if let Some(content) = batch_tag.value().attr("data-content") {
            let fragment = Html::parse_fragment(content);
            let a_sel = Selector::parse("a").unwrap();
            batch_links = fragment
                .select(&a_sel)
                .filter_map(|a|
                    a
                        .value()
                        .attr("href")
                        .map(|s| s.to_string())
                )
                .collect();
        }
    }

    Ok(AnimeDetail {
        title,
        alt_titles,
        image_url,
        synopsis,
        info,
        genres,
        themes,
        episodes,
        batch_links,
    })
}

pub async fn scrape_episode_media(url: &str) -> Result<EpisodeMedia> {
    // URL API yang paling meyakinkan
    let api_url = format!(
        "{}?uURGI9g9pdl9d6t=vtaKgyq2Ms&PxuMgUDBCLnX3tb=kuramadrive&page=1",
        url
    );
    
    let client = Client::new();
    let res = client
        .get(&api_url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36")
        .header("Accept", "text/html, */*; q=0.01")
        .header("Referer", url)
        .header("X-Requested-With", "XMLHttpRequest") // Header penting untuk permintaan AJAX
        .send().await?;

    println!("Status Code: {}", res.status());
    let body = res.text().await?;
    
    // DEBUGGING: Cetak body respons dari API
    println!("----- RESPONS API DITEMUKAN -----");
    println!("{}", body);
    println!("---------------------------------------");

    // Mengurai HTML respons
    let document = Html::parse_document(&body);
    let mut media_links = Vec::new();
    let download_section_sel = Selector::parse("#animeDownloadLink").unwrap();
    
    // Selektor untuk judul episode
    let title_sel = Selector::parse("#episodeTitle").unwrap();
    let episode_title = document
        .select(&title_sel)
        .next()
        .map(|e| clean_text(e.text().collect::<String>()))
        .unwrap_or_default();

    if let Some(download_section) = document.select(&download_section_sel).next() {
        let element_sel = Selector::parse("h6, a").unwrap();
        let mut current_resolution = String::new();

        for element in download_section.select(&element_sel) {
            match element.value().name() {
                "h6" => {
                    current_resolution = clean_text(element.text().collect::<String>());
                }
                "a" => {
                    let link_url = element.value().attr("href").unwrap_or_default().to_string();
                    let host = clean_text(element.text().collect::<String>());

                    if !link_url.is_empty() && !host.is_empty() && !host.contains("Proses...") {
                        media_links.push(DownloadLink {
                            resolution: current_resolution.clone(),
                            host,
                            url: link_url,
                        });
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

// 💡 BARU: FUNGSI SCRAPING MEDIA DARI HALAMAN EPISODE
/// Mengambil tautan unduhan dari halaman episode yang sebenarnya.


// --- UNIT TESTS ---

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Error;

    // ... (Semua unit test lama tetap ada)

    // 💡 UNIT TEST BARU: Testing scraping media
    #[tokio::test]
    async fn test_scrape_episode_media() -> Result<(), Error> {
        let url = "https://v8.kuramanime.tel/anime/4108/egao-no-taenai-shokuba-desu/episode/1";
        let result = scrape_episode_media(url).await?;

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
}
