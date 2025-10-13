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
    pub episodes: Vec<String>,
    pub batch_links: Vec<String>,
}

// --- FUNGSI UTILITY ---

fn clean_text(text: String) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

// --- FUNGSI SCRAPING UTAMA ---

/// Mengambil daftar anime yang sedang tayang (ongoing) DENGAN PAGINASI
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

/// Mengambil daftar anime yang sudah selesai (completed) DENGAN PAGINASI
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

/// Mencari anime berdasarkan query
pub async fn scrape_search_results(query: &str) -> Result<Vec<AnimeItem>> {
    // Gunakan URL yang lebih eksplisit untuk pencarian
    let encoded_query = urlencoding::encode(query);
    // Ganti URL pencarian lama (/?s={}) dengan yang lebih eksplisit:
    let url = format!("https://v8.kuramanime.tel/anime?search={}&order_by=oldest", encoded_query);

    let res = Client::new()
        .get(&url)
        .header("User-Agent", "Mozilla/5.0")
        .send().await?
        .text().await?;

    let document = Html::parse_document(&res);
    let mut results = Vec::new();

    // Gunakan selector yang dikonfirmasi dari HTML:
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

        // Di halaman search, ini adalah rating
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

/// Mengambil detail satu anime
pub async fn scrape_anime_detail(url: &str) -> Result<AnimeDetail> {
    // ... (Logika scrape_anime_detail tetap sama)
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

// --- UNIT TESTS ---

#[cfg(test)]
mod tests {
    use super::*;

    // Tambahkan tes paginasi
    #[tokio::test]
    async fn test_scrape_ongoing_anime_page_2() -> Result<(), Box<dyn std::error::Error>> {
        let results = scrape_ongoing_anime(2).await?;
        assert!(!results.is_empty(), "Hasil ongoing page 2 tidak boleh kosong.");
        println!("✅ Berhasil mengambil {} anime Ongoing (Page 2).", results.len());
        Ok(())
    }

    // Tambahkan tes search
    #[tokio::test]
    async fn test_scrape_search_results() -> Result<(), Box<dyn std::error::Error>> {
        let results = scrape_search_results("Naruto").await?;
        assert!(!results.is_empty(), "Hasil pencarian tidak boleh kosong.");
        assert!(
            results.iter().any(|a| a.title.contains("Naruto")),
            "Pencarian harus mengandung kata kunci 'Naruto'."
        );
        println!("✅ Berhasil mengambil {} anime dari pencarian.", results.len());
        Ok(())
    }

    #[tokio::test]
    async fn test_scrape_completed_anime() -> Result<(), Box<dyn std::error::Error>> {
        let results = scrape_completed_anime(1).await?;
        assert!(!results.is_empty(), "Hasil completed anime tidak boleh kosong.");
        println!("✅ Berhasil mengambil {} anime Completed.", results.len());
        Ok(())
    }

    #[tokio::test]
    async fn test_scrape_anime_detail() -> Result<(), Box<dyn std::error::Error>> {
        let url = "https://v8.kuramanime.tel/anime/3401/0-saiji-start-dash-monogatari-season-2";
        let result = scrape_anime_detail(url).await?;

        assert!(result.title.contains("Start Dash"));
        assert_eq!(result.genres, vec!["Adventure".to_string(), "Fantasy".to_string()]);

        println!("✅ Detail: {:#?}", result);
        Ok(())
    }
}
