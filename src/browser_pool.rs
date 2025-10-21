#![cfg(feature = "browser")]

use headless_chrome::{Browser, LaunchOptionsBuilder, Tab};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Simple job request for rendering a page. The response is the HTML body or error.
pub struct RenderRequest {
    pub url: String,
}

pub struct RenderResponse {
    pub html: Result<String, String>,
}

struct Worker {
    id: usize,
    thread_handle: Option<thread::JoinHandle<()>>,
}

pub struct BrowserPool {
    sender: mpsc::Sender<(RenderRequest, mpsc::Sender<RenderResponse>)>,
    workers: Vec<Worker>,
}

impl BrowserPool {
    /// Start a pool with `size` worker threads. Each worker launches its own Browser instance.
    pub fn start(size: usize) -> Arc<Self> {
        let (tx, rx) = mpsc::channel::<(RenderRequest, mpsc::Sender<RenderResponse>)>();
        let rx = Arc::new(Mutex::new(rx));

        let mut workers = Vec::new();
        for i in 0..size {
            let rx_clone = Arc::clone(&rx);
            let handle = thread::spawn(move || {
                // Launch browser once per worker
                let options = LaunchOptionsBuilder::default()
                    .headless(true)
                    .window_size(Some((1280, 900)))
                    .build()
                    .expect("Failed to build launch options");

                let browser = match Browser::new(options) {
                    Ok(b) => b,
                    Err(e) => {
                        eprintln!("[browser_pool] worker {} failed to start browser: {}", i, e);
                        return;
                    }
                };

                loop {
                    let msg = {
                        let lock = rx_clone.lock().unwrap();
                        lock.recv()
                    };
                        match msg {
                            Ok((request, resp_tx)) => {
                                // Try to create a new tab and navigate. Convert all errors to String explicitly.
                                let res_html: Result<String, String> = (|| {
                                    // new_tab returns Result<Tab, failure::Error> — convert errors to String
                                    let tab = browser.new_tab().map_err(|e| format!("new_tab error: {}", e))?;
                                    tab.navigate_to(&request.url).map_err(|e| format!("navigate error: {}", e))?;
                                    tab.wait_until_navigated().map_err(|e| format!("wait navigated error: {}", e))?;
                                    // Poll for #animeDownloadLink population (short wait)
                                    let poll_start = std::time::Instant::now();
                                    let poll_timeout = Duration::from_secs(5);
                                    let check_script = r#"
                                        (function(){
                                            var el = document.querySelector('#animeDownloadLink');
                                            if(!el) return 0;
                                            return el.querySelectorAll('h6, a').length;
                                        })()
                                    "#;
                                    loop {
                                        if poll_start.elapsed() > poll_timeout { break; }
                                        match tab.evaluate(check_script, false) {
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
                                        std::thread::sleep(Duration::from_millis(500));
                                    }
                                    // After polling (or timeout), grab HTML
                                    let html = tab.get_content().map_err(|e| format!("get_content error: {}", e))?;
                                    Ok(html)
                                })();

                                let response = match res_html {
                                    Ok(html) => RenderResponse { html: Ok(html) },
                                    Err(err_str) => RenderResponse { html: Err(err_str) },
                                };
                                let _ = resp_tx.send(response);
                            }
                        Err(_) => {
                            // channel closed, exit
                            break;
                        }
                    }
                }
            });
            workers.push(Worker { id: i, thread_handle: Some(handle) });
        }

        Arc::new(BrowserPool { sender: tx, workers })
    }

    pub fn render_page(&self, url: &str, timeout_ms: u64) -> Result<String, String> {
        let (resp_tx, resp_rx) = mpsc::channel();
        let req = RenderRequest { url: url.to_string() };
        self.sender.send((req, resp_tx)).map_err(|e| format!("send error: {}", e))?;

        // wait with timeout
        if timeout_ms == 0 {
            let resp = resp_rx.recv().map_err(|e| format!("recv error: {}", e))?;
            resp.html
        } else {
            use std::time::Instant;
            let start = Instant::now();
            loop {
                if start.elapsed().as_millis() as u64 > timeout_ms {
                    return Err("timeout waiting for render response".to_string());
                }
                match resp_rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(resp) => return resp.html,
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(e) => return Err(format!("recv error: {}", e)),
                }
            }
        }
    }
}

// A global pool singleton (initialized lazily)
use std::sync::OnceLock;
static GLOBAL_POOL: OnceLock<Arc<BrowserPool>> = OnceLock::new();

pub fn init_global_pool(size: usize) -> Arc<BrowserPool> {
    GLOBAL_POOL.get_or_init(|| BrowserPool::start(size)).clone()
}

pub fn get_global_pool() -> Option<Arc<BrowserPool>> {
    GLOBAL_POOL.get().cloned()
}
