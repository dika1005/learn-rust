use reqwest::Client;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let token_url = "https://v8.kuramanime.tel/misc/token/refresh-token";
    let client = Client::new();
    println!("Requesting token from: {}", token_url);
    let res = client.get(token_url).header("User-Agent", "Mozilla/5.0").send().await?;
    println!("Status: {}", res.status());
    let body = res.text().await?;
    println!("Body: {}", body);
    Ok(())
}
