#![cfg(feature = "browser")]

use headless_chrome::{Browser, LaunchOptionsBuilder};
use std::fs::File;
use std::io::Write;
use std::time::Duration;
use std::thread::sleep;
use headless_chrome::protocol::cdp::Page;

use learn_rust::parse_episode_media_from_html;
use serde_json::to_string_pretty;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = "https://v8.kuramanime.tel/anime/4108/egao-no-taenai-shokuba-desu/episode/1";

    println!("Launching Chromium (headless) and navigating to: {}", url);

    // Launch a Chromium instance in headless mode
    let options = LaunchOptionsBuilder::default()
        .headless(true)
        .window_size(Some((1280, 900)))
        .build()
        .expect("Failed to build LaunchOptions");

    let browser = Browser::new(options)?;
    // Create a new tab (visible)
    let tab = browser.new_tab()?;

    tab.navigate_to(url)?;
    tab.wait_until_navigated()?;

    // Wait robustly for `#animeDownloadLink` to have at least one <h6> or <a> child.
    // We'll poll the DOM every 500ms up to a timeout (20s).
    let timeout = Duration::from_secs(20);
    let start = std::time::Instant::now();
    let mut found = false;
    while start.elapsed() < timeout {
        // Run JS to count children inside #animeDownloadLink
        let script = r#"
            (function(){
                var el = document.querySelector('#animeDownloadLink');
                if(!el) return 0;
                return el.querySelectorAll('h6, a').length;
            })()
        "#;
        match tab.evaluate(script, false) {
            Ok(eval_res) => {
                if let Some(result_val) = eval_res.value {
                    if let Some(n) = result_val.as_u64() {
                        if n > 0 {
                            println!("Found {} h6/a elements in #animeDownloadLink", n);
                            found = true;
                            break;
                        }
                    }
                }
            }
            Err(e) => eprintln!("JS eval error while waiting: {}", e),
        }
        // short sleep then re-check
        sleep(Duration::from_millis(500));
    }

    if !found {
        println!("Timeout waiting for #animeDownloadLink children — will capture whatever is present.");
    }

    // Try to capture final HTML
    let html = tab.get_content()?;
    let mut f = File::create("debug_headless_body.html")?;
    f.write_all(html.as_bytes())?;
    println!("Saved rendered HTML to debug_headless_body.html ({} bytes)", html.len());

    // Capture screenshot (full viewport) using helper
    match tab.capture_screenshot(Page::CaptureScreenshotFormatOption::Png, None, None, true) {
        Ok(png_vec) => {
            let png_vec: Vec<u8> = png_vec;
            let mut fimg = File::create("debug_headless_screenshot.png")?;
            fimg.write_all(&png_vec)?;
            println!("Saved screenshot to debug_headless_screenshot.png ({} bytes)", png_vec.len());
        }
        Err(e) => eprintln!("Failed to capture screenshot: {}", e),
    }

    // Parse the final HTML with existing parser
    match parse_episode_media_from_html(&html) {
        Ok(media) => {
            match to_string_pretty(&media) {
                Ok(json) => println!("Parsed EpisodeMedia:\n{}", json),
                Err(e) => eprintln!("Failed to serialize EpisodeMedia: {}", e),
            }
        }
        Err(e) => eprintln!("Parser error: {}", e),
    }

    println!("Done. Check debug_headless_body.html and debug_headless_screenshot.png.");
    Ok(())
}
