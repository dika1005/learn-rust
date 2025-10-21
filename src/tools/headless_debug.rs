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

    println!("Launching Chromium (visible) and navigating to: {}", url);

    // Launch a Chromium instance (visible window so the user can see the browser)
    let options = LaunchOptionsBuilder::default()
        .headless(false)
        .window_size(Some((1280, 900)))
        .build()
        .expect("Failed to build LaunchOptions");

    let browser = Browser::new(options)?;
    // Create a new tab (visible)
    let tab = browser.new_tab()?;

    tab.navigate_to(url)?;
    tab.wait_until_navigated()?;

    // Wait a bit to allow site JS to run and load fragments. Increase if necessary.
    println!("Waiting for page JS to run (sleeping 6s)...");
    sleep(Duration::from_secs(6));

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
