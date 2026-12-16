use futures_util::StreamExt;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const CACHE_TTL: Duration = Duration::from_secs(300);

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
type SearchCacheMap = HashMap<String, (Instant, Vec<HfModelEntry>)>;
static SEARCH_CACHE: OnceLock<Mutex<SearchCacheMap>> = OnceLock::new();
static DETAIL_CACHE: OnceLock<Mutex<HashMap<String, (Instant, HfModelDetails)>>> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct HfModelEntry {
    pub repo_id: String,
    pub author: String,
    pub downloads: u64,
    pub likes: u64,
    pub tags: String,
}

#[derive(Debug, Clone)]
pub struct HfQuantFile {
    pub filename: String,
    pub quant: String,
    pub bits: u8,
    pub bits_label: String,
    pub size_bytes: u64,
    pub disk_label: String,
    pub vram_label: String,
    pub download_url: String,
    pub installed: bool,
    pub is_aux: bool,
}

#[derive(Debug, Clone)]
pub struct ReadmeBlock {
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct HfModelDetails {
    pub repo_id: String,
    pub downloads: u64,
    pub likes: u64,
    pub blocks: Vec<ReadmeBlock>,
    pub quants: Vec<HfQuantFile>,
}

#[derive(Debug, Clone)]
pub struct VoiceCatalogEntry {
    pub id: String,
    pub name: String,
    pub engine: String,
    pub style_tag: String,
    pub accent: String,
    pub gender: String,
    pub description: String,
    pub download_url: String,
    pub config_url: String,
    pub has_preview: bool,
    pub installed: bool,
}

fn http_client() -> reqwest::Client {
    HTTP_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .user_agent("Orator-Desktop/0.1")
                .pool_max_idle_per_host(8)
                .tcp_keepalive(Duration::from_secs(60))
                .connect_timeout(Duration::from_secs(15))
                .build()
                .expect("HTTP client")
        })
        .clone()
}

pub fn llm_models_dir() -> PathBuf {
    let dir = PathBuf::from("models/llm");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn voices_dir() -> PathBuf {
    let dir = PathBuf::from("models/voices");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn tts_models_dir() -> PathBuf {
    let dir = PathBuf::from("models/tts");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "—".to_string();
    }
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{gb:.2} GB")
    } else {
        let mb = bytes as f64 / (1024.0 * 1024.0);
        format!("{mb:.0} MB")
    }
}

fn estimate_vram(bytes: u64, is_aux: bool) -> String {
    if bytes == 0 || is_aux {
        return "—".to_string();
    }
    let est = (bytes as f64 * 1.15) as u64;
    format!("~{}", format_bytes(est))
}

fn detect_quant_and_bits(filename: &str) -> (String, u8, String, bool) {
    let lower = filename.to_lowercase();
    let is_aux = lower.contains("mmproj") || lower.starts_with("mtp-");
    let upper = filename.to_uppercase();

    let patterns: &[(&str, u8)] = &[
        ("IQ1_S", 1), ("IQ1_M", 1),
        ("IQ2_XXS", 2), ("IQ2_XS", 2), ("IQ2_S", 2), ("IQ2_M", 2), ("Q2_K", 2),
        ("IQ3_XXS", 3), ("IQ3_XS", 3), ("IQ3_S", 3), ("IQ3_M", 3), ("Q3_K_S", 3), ("Q3_K_M", 3), ("Q3_K_L", 3),
        ("IQ4_XS", 4), ("IQ4_NL", 4), ("Q4_0", 4), ("Q4_1", 4), ("Q4_K_S", 4), ("Q4_K_M", 4), ("Q4_K_XL", 4),
        ("Q5_0", 5), ("Q5_1", 5), ("Q5_K_S", 5), ("Q5_K_M", 5), ("Q5_K_XL", 5),
        ("Q6_K", 6), ("Q6_K_XL", 6),
        ("Q8_0", 8), ("Q8_K_XL", 8),
        ("BF16", 16), ("F16", 16),
        ("F32", 32),
    ];

    for &(tag, bits) in patterns {
        if upper.contains(tag) {
            let label = if is_aux {
                format!("AUX {bits}-bit")
            } else {
                format!("{bits}-bit")
            };
            return (tag.to_string(), bits, label, is_aux);
        }
    }

    let label = if is_aux { "AUX".to_string() } else { "GGUF".to_string() };
    ("GGUF".to_string(), 99, label, is_aux)
}

fn strip_html_and_links(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        if ch == "<".chars().next().unwrap() {
            in_tag = true;
        } else if ch == ">".chars().next().unwrap() {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }

    let mut clean = String::with_capacity(out.len());
    let mut i = 0;
    while i < out.len() {
        if out[i..].starts_with("[")
            && let Some(close_b) = out[i + 1..].find("]")
        {
            let text_end = i + 1 + close_b;
            if out[text_end + 1..].starts_with("(")
                && let Some(close_p) = out[text_end + 2..].find(")")
            {
                clean.push_str(&out[i + 1..text_end]);
                i = text_end + 2 + close_p + 1;
                continue;
            }
        }
        if let Some(ch) = out[i..].chars().next() {
            clean.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    clean
        .replace("**", "")
        .replace("__", "")
        .replace("`", "")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_readme_blocks(raw: &str) -> Vec<ReadmeBlock> {
    let body = if let Some(rest) = raw.strip_prefix("---") {
        if let Some(end_idx) = rest.find("\n---") {
            &rest[end_idx + 4..]
        } else {
            raw
        }
    } else {
        raw
    };

    let mut blocks = Vec::new();
    let mut in_code_fence = false;

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            continue;
        }
        if in_code_fence || trimmed.is_empty() || trimmed == "---" {
            continue;
        }
        if trimmed.starts_with("![") || trimmed.starts_with("<img") {
            continue;
        }

        let is_li = trimmed.to_lowercase().starts_with("<li");
        let (kind, raw_text) = if let Some(h) = trimmed.strip_prefix("### ") {
            ("h2", h)
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            ("h2", h)
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            ("h1", h)
        } else if let Some(b) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            ("bullet", b)
        } else if is_li {
            ("bullet", trimmed)
        } else {
            ("text", trimmed)
        };

        let cleaned = strip_html_and_links(raw_text);
        if cleaned.len() < 2 {
            continue;
        }

        blocks.push(ReadmeBlock {
            kind: kind.to_string(),
            text: cleaned,
        });

        if blocks.len() >= 40 {
            break;
        }
    }

    if blocks.is_empty() {
        blocks.push(ReadmeBlock {
            kind: "text".to_string(),
            text: "No readable description available in this repository README.".to_string(),
        });
    }
    blocks
}

pub async fn search_hf_gguf_models(query: &str) -> Result<Vec<HfModelEntry>, String> {
    let normalized = query.trim().to_lowercase();
    let cache_key = if normalized.is_empty() {
        "__trending__".to_string()
    } else {
        normalized.clone()
    };

    let cache = SEARCH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some((ts, cached)) = guard.get(&cache_key)
        && ts.elapsed() < CACHE_TTL
    {
        return Ok(cached.clone());
    }

    let mut url = reqwest::Url::parse("https://huggingface.co/api/models")
        .map_err(|e| format!("URL error: {e}"))?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("filter", "gguf");
        pairs.append_pair("sort", "downloads");
        pairs.append_pair("direction", "-1");
        pairs.append_pair("limit", "15");
        if !normalized.is_empty() {
            pairs.append_pair("search", &normalized);
        }
    }

    let resp = http_client()
        .get(url)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("Hugging Face API error: {:#}", anyhow::Error::from(e)))?;

    if !resp.status().is_success() {
        return Err(format!("Hugging Face HTTP {}", resp.status()));
    }

    let items: Vec<serde_json::Value> = resp.json().await.map_err(|e| e.to_string())?;
    let mut results = Vec::new();

    for item in items {
        let Some(repo_id) = item["id"].as_str() else { continue; };
        let author = repo_id.split("/").next().unwrap_or("community").to_string();
        let downloads = item["downloads"].as_u64().unwrap_or(0);
        let likes = item["likes"].as_u64().unwrap_or(0);
        let tags: Vec<String> = item["tags"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str())
                    .filter(|t| !t.starts_with("base_model:") && !t.starts_with("arxiv:"))
                    .take(5)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        results.push(HfModelEntry {
            repo_id: repo_id.to_string(),
            author,
            downloads,
            likes,
            tags: tags.join("  •  "),
        });
    }

    if let Ok(mut guard) = cache.lock() {
        guard.insert(cache_key, (Instant::now(), results.clone()));
    }

    Ok(results)
}

pub async fn fetch_hf_model_details(repo_id: &str) -> Result<HfModelDetails, String> {
    let cache = DETAIL_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some((ts, cached)) = guard.get(repo_id)
        && ts.elapsed() < CACHE_TTL
        && !cached.quants.is_empty()
    {
        let mut refreshed = cached.clone();
        let install_dir = llm_models_dir();
        for q in &mut refreshed.quants {
            q.installed = install_dir.join(&q.filename).exists();
        }
        return Ok(refreshed);
    }

    let client = http_client();
    let meta_url = format!("https://huggingface.co/api/models/{repo_id}");
    let tree_url = format!("https://huggingface.co/api/models/{repo_id}/tree/main");
    let readme_url = format!("https://huggingface.co/{repo_id}/raw/main/README.md");

    let (meta_res, tree_res, readme_res) = tokio::join!(
        client.get(&meta_url).timeout(Duration::from_secs(15)).send(),
        client.get(&tree_url).timeout(Duration::from_secs(15)).send(),
        client.get(&readme_url).timeout(Duration::from_secs(15)).send()
    );

    let mut errors = Vec::new();
    let (mut downloads, mut likes) = (0u64, 0u64);
    let mut sibling_ggufs: Vec<String> = Vec::new();

    match meta_res {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(val) = resp.json::<serde_json::Value>().await {
                downloads = val["downloads"].as_u64().unwrap_or(0);
                likes = val["likes"].as_u64().unwrap_or(0);
                if let Some(siblings) = val["siblings"].as_array() {
                    for s in siblings {
                        if let Some(name) = s["rfilename"].as_str()
                            && name.ends_with(".gguf")
                        {
                            sibling_ggufs.push(name.to_string());
                        }
                    }
                }
            }
        }
        Ok(resp) => errors.push(format!("Meta HTTP {}", resp.status())),
        Err(e) => errors.push(format!("Meta error: {e}")),
    }

    let blocks = match readme_res {
        Ok(resp) if resp.status().is_success() => {
            let text = resp.text().await.unwrap_or_default();
            parse_readme_blocks(&text)
        }
        Ok(resp) => vec![ReadmeBlock {
            kind: "text".to_string(),
            text: format!("README.md HTTP {} for {repo_id}", resp.status()),
        }],
        Err(e) => vec![ReadmeBlock {
            kind: "text".to_string(),
            text: format!("README.md network error: {e}"),
        }],
    };

    let install_dir = llm_models_dir();
    let mut quants = Vec::new();
    match tree_res {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(files) = resp.json::<Vec<serde_json::Value>>().await {
                for f in files {
                    let Some(path) = f["path"].as_str() else { continue; };
                    if !path.ends_with(".gguf") {
                        continue;
                    }
                    let size = f["size"]
                        .as_u64()
                        .or_else(|| f["lfs"]["size"].as_u64())
                        .unwrap_or(0);
                    let filename = Path::new(path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path)
                        .to_string();
                    let (quant, bits, bits_label, is_aux) = detect_quant_and_bits(&filename);
                    let installed = install_dir.join(&filename).exists();
                    quants.push(HfQuantFile {
                        quant,
                        bits,
                        bits_label,
                        size_bytes: size,
                        disk_label: format_bytes(size),
                        vram_label: estimate_vram(size, is_aux),
                        download_url: format!("https://huggingface.co/{repo_id}/resolve/main/{path}"),
                        filename,
                        installed,
                        is_aux,
                    });
                }
            }
        }
        Ok(resp) => errors.push(format!("Tree HTTP {}", resp.status())),
        Err(e) => errors.push(format!("Tree error: {e}")),
    }

    // Respaldo: si /tree/main no devolvió archivos, usar siblings de /api/models/{repo}
    if quants.is_empty() && !sibling_ggufs.is_empty() {
        for path in sibling_ggufs {
            let filename = Path::new(&path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&path)
                .to_string();
            let (quant, bits, bits_label, is_aux) = detect_quant_and_bits(&filename);
            let installed = install_dir.join(&filename).exists();
            quants.push(HfQuantFile {
                quant,
                bits,
                bits_label,
                size_bytes: 0,
                disk_label: "—".to_string(),
                vram_label: "—".to_string(),
                download_url: format!("https://huggingface.co/{repo_id}/resolve/main/{path}"),
                filename,
                installed,
                is_aux,
            });
        }
    }

    if quants.is_empty() && !errors.is_empty() {
        return Err(errors.join("  |  "));
    }

    quants.sort_by(|a, b| {
        a.is_aux
            .cmp(&b.is_aux)
            .then_with(|| a.bits.cmp(&b.bits))
            .then_with(|| a.size_bytes.cmp(&b.size_bytes))
    });

    let details = HfModelDetails {
        repo_id: repo_id.to_string(),
        downloads,
        likes,
        blocks,
        quants,
    };

    if !details.quants.is_empty()
        && let Ok(mut guard) = cache.lock()
    {
        guard.insert(repo_id.to_string(), (Instant::now(), details.clone()));
    }

    Ok(details)
}

pub async fn download_with_progress<F>(url: &str, dest: &Path, mut on_progress: F) -> Result<(), String>
where
    F: FnMut(f32, String),
{
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let resp = http_client()
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download HTTP {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    let tmp_path = dest.with_extension("part");
    let mut file = fs::File::create(&tmp_path).map_err(|e| format!("Create file error: {e}"))?;
    let mut stream = resp.bytes_stream();

    let mut downloaded: u64 = 0;
    let start = Instant::now();
    let mut last_tick = Instant::now();

    while let Some(chunk) = stream.next().await {
        let data = chunk.map_err(|e| format!("Stream error: {e}"))?;
        file.write_all(&data).map_err(|e| format!("Write error: {e}"))?;
        downloaded += data.len() as u64;

        if last_tick.elapsed().as_millis() >= 180 {
            last_tick = Instant::now();
            let elapsed = start.elapsed().as_secs_f64().max(0.001);
            let mb_per_s = (downloaded as f64 / (1024.0 * 1024.0)) / elapsed;
            let pct = if total > 0 {
                (downloaded as f32 / total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let label = if total > 0 {
                format!(
                    "{:.0}%  •  {} / {}  •  {:.1} MB/s",
                    pct * 100.0,
                    format_bytes(downloaded),
                    format_bytes(total),
                    mb_per_s
                )
            } else {
                format!("{}  •  {:.1} MB/s", format_bytes(downloaded), mb_per_s)
            };
            on_progress(pct, label);
        }
    }

    drop(file);
    fs::rename(&tmp_path, dest).map_err(|e| format!("Finalize file error: {e}"))?;
    on_progress(1.0, "Download complete".to_string());
    Ok(())
}

pub fn delete_llm_file(filename: &str) -> Result<(), String> {
    let path = llm_models_dir().join(filename);
    if path.exists() {
        fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn delete_voice_pack(id: &str, engine: &str) -> Result<(), String> {
    if engine == "Orpheus-TTS" {
        let p = tts_models_dir().join("orpheus-3b-0.1-ft-q4_k_m.gguf");
        if p.exists() {
            fs::remove_file(p).map_err(|e| e.to_string())?;
        }
    } else if engine == "Kokoro-82M" {
        let p = tts_models_dir().join("kokoro-v1.0.onnx");
        if p.exists() {
            fs::remove_file(p).map_err(|e| e.to_string())?;
        }
    } else {
        let onnx = voices_dir().join(format!("{id}.onnx"));
        let json = voices_dir().join(format!("{id}.onnx.json"));
        if onnx.exists() {
            let _ = fs::remove_file(onnx);
        }
        if json.exists() {
            let _ = fs::remove_file(json);
        }
    }
    Ok(())
}

pub fn curated_voice_catalog() -> Vec<VoiceCatalogEntry> {
    let vdir = voices_dir();
    let tdir = tts_models_dir();
    let orpheus_url = "[https://huggingface.co/isaiahbjork/orpheus-3b-0.1-ft-Q4_K_M-GGUF/resolve/main/orpheus-3b-0.1-ft-q4_k_m.gguf](https://huggingface.co/isaiahbjork/orpheus-3b-0.1-ft-Q4_K_M-GGUF/resolve/main/orpheus-3b-0.1-ft-q4_k_m.gguf)";
    let kokoro_url = "[https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/kokoro-v1.0.onnx](https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/kokoro-v1.0.onnx)";

    let entries = vec![
        ("orpheus_tara", "Tara", "Orpheus-TTS", "Emotional", "EN-US", "Female", "Warm companion voice supporting real laughter, chuckles, sighs, and vocal emphasis.", orpheus_url, ""),
        ("orpheus_leo", "Leo", "Orpheus-TTS", "Emotional", "EN-US", "Male", "Expressive male voice with natural humor, sarcasm, and dynamic intonation.", orpheus_url, ""),
        ("orpheus_leah", "Leah", "Orpheus-TTS", "Emotional", "EN-US", "Female", "Friendly and energetic voice ideal for casual daily conversations.", orpheus_url, ""),
        ("orpheus_dan", "Dan", "Orpheus-TTS", "Emotional", "EN-US", "Male", "Relaxed, conversational male voice with realistic pauses and reactions.", orpheus_url, ""),
        ("orpheus_mia", "Mia", "Orpheus-TTS", "Emotional", "EN-US", "Female", "Soft, patient tone suited for beginners and encouraging feedback.", orpheus_url, ""),
        ("kokoro_af_heart", "Heart", "Kokoro-82M", "Natural", "EN-US", "Female", "Top-rated natural American female voice running fast on CPU.", kokoro_url, ""),
        ("kokoro_am_michael", "Michael", "Kokoro-82M", "Natural", "EN-US", "Male", "Clear, grounded American male voice for natural dialogue.", kokoro_url, ""),
        ("kokoro_bf_emma", "Emma", "Kokoro-82M", "Natural", "EN-GB", "Female", "Polished British female voice with smooth cadence.", kokoro_url, ""),
        ("kokoro_bm_george", "George", "Kokoro-82M", "Natural", "EN-GB", "Male", "Classic British male voice with clear articulation.", kokoro_url, ""),
        ("en_GB-cori-high", "Cori", "Piper CPU", "Fast CPU", "EN-GB", "Female", "High-definition British female voice with ultra-low latency and zero VRAM.", "[https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/cori/high/en_GB-cori-high.onnx](https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/cori/high/en_GB-cori-high.onnx)", "[https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/cori/high/en_GB-cori-high.onnx.json](https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/cori/high/en_GB-cori-high.onnx.json)"),
        ("en_US-ryan-high", "Ryan", "Piper CPU", "Fast CPU", "EN-US", "Male", "Crisp American male voice running entirely on CPU.", "[https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/ryan/high/en_US-ryan-high.onnx](https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/ryan/high/en_US-ryan-high.onnx)", "[https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/ryan/high/en_US-ryan-high.onnx.json](https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/ryan/high/en_US-ryan-high.onnx.json)"),
        ("en_GB-alba-medium", "Alba", "Piper CPU", "Fast CPU", "EN-GB", "Female", "Warm Scottish accent voice for ear training and regional variety.", "[https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/alba/medium/en_GB-alba-medium.onnx](https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/alba/medium/en_GB-alba-medium.onnx)", "[https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/alba/medium/en_GB-alba-medium.onnx.json](https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/alba/medium/en_GB-alba-medium.onnx.json)"),
        ("en_US-lessac-high", "Lessac", "Piper CPU", "Fast CPU", "EN-US", "Female", "Studio-grade American female narrator voice on CPU.", "[https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/high/en_US-lessac-high.onnx](https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/high/en_US-lessac-high.onnx)", "[https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/high/en_US-lessac-high.onnx.json](https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/high/en_US-lessac-high.onnx.json)"),
        ("en_GB-alan-medium", "Alan", "Piper CPU", "Fast CPU", "EN-GB", "Male", "Clear British male voice compatible with legacy Piper runtime.", "[https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/alan/medium/en_GB-alan-medium.onnx](https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/alan/medium/en_GB-alan-medium.onnx)", "[https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/alan/medium/en_GB-alan-medium.onnx.json](https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_GB/alan/medium/en_GB-alan-medium.onnx.json)"),
    ];

    entries
        .into_iter()
        .map(|(id, name, engine, style_tag, accent, gender, desc, url, cfg)| {
            let installed = if engine == "Orpheus-TTS" {
                tdir.join("orpheus-3b-0.1-ft-q4_k_m.gguf").exists()
            } else if engine == "Kokoro-82M" {
                tdir.join("kokoro-v1.0.onnx").exists()
            } else {
                vdir.join(format!("{id}.onnx")).exists()
            };
            let has_preview = engine == "Piper CPU" && installed;
            VoiceCatalogEntry {
                id: id.to_string(),
                name: name.to_string(),
                engine: engine.to_string(),
                style_tag: style_tag.to_string(),
                accent: accent.to_string(),
                gender: gender.to_string(),
                description: desc.to_string(),
                download_url: url.to_string(),
                config_url: cfg.to_string(),
                has_preview,
                installed,
            }
        })
        .collect()
}
