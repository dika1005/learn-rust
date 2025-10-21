use learn_rust::get_episode_media_with_csrf;
use serde_json::to_string_pretty;

#[tokio::main]
async fn main() {
    // Replace with the episode URL you want to test
    let url = "https://v8.kuramanime.tel/anime/4108/egao-no-taenai-shokuba-desu/episode/1";

    match get_episode_media_with_csrf(url).await {
        Ok(media) => {
            match to_string_pretty(&media) {
                Ok(json) => println!("Parsed EpisodeMedia:\n{}", json),
                Err(e) => eprintln!("Failed to serialize EpisodeMedia: {}", e),
            }
        }
        Err(e) => eprintln!("Error fetching/parsing episode media: {}", e),
    }
}
