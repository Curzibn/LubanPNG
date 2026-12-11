use async_trait::async_trait;
use axum::body::{to_bytes, Body};
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::Router;
use bytes::Bytes;
use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};
use image::codecs::png::PngDecoder;
use image::{AnimationDecoder, Delay, DynamicImage, Frame, GenericImageView, ImageEncoder, ImageFormat, RgbImage, RgbaImage};
use lubanpng::app::{build_router, build_state, start_workers};
use lubanpng::config::AppConfig;
use lubanpng::error::{AppError, AppResult};
use lubanpng::infrastructure::compression::{avif, exif, marker};
use lubanpng::infrastructure::db;
use lubanpng::infrastructure::mail::DisabledMailer;
use lubanpng::infrastructure::storage::ObjectStorage;
use lubanpng::infrastructure::upscale::{UpscaleFailure, UpscaleOutput, Upscaler};
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::runtime::Runtime;
use tower::ServiceExt;

fn runtime() -> &'static Runtime {
    static RUNTIME: std::sync::OnceLock<Runtime> = std::sync::OnceLock::new();
    RUNTIME.get_or_init(|| Runtime::new().expect("tokio runtime"))
}

fn run<F: std::future::Future<Output = ()>>(future: F) {
    runtime().block_on(future)
}

#[derive(Default)]
struct InMemoryStorage {
    objects: Mutex<HashMap<String, Bytes>>,
}

impl InMemoryStorage {
    fn shared() -> Arc<Self> {
        static SHARED: std::sync::OnceLock<Arc<InMemoryStorage>> = std::sync::OnceLock::new();
        SHARED
            .get_or_init(|| Arc::new(InMemoryStorage::default()))
            .clone()
    }
}

#[async_trait]
impl ObjectStorage for InMemoryStorage {
    async fn put(
        &self,
        key: &str,
        data: Bytes,
        _content_type: &str,
        _download_name: Option<&str>,
    ) -> AppResult<()> {
        self.objects
            .lock()
            .unwrap()
            .insert(key.to_string(), data);
        Ok(())
    }

    async fn get(&self, key: &str) -> AppResult<Bytes> {
        self.objects
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| AppError::internal(format!("missing key: {key}")))
    }

    async fn delete(&self, key: &str) -> AppResult<()> {
        self.objects.lock().unwrap().remove(key);
        Ok(())
    }

    async fn presigned_get_url(&self, key: &str, _ttl: Duration) -> AppResult<String> {
        Ok(format!("http://memory.local/{key}"))
    }
}

struct StubUpscaler;

#[async_trait]
impl Upscaler for StubUpscaler {
    async fn health(&self) -> Result<(), UpscaleFailure> {
        Ok(())
    }

    async fn upscale(
        &self,
        _data: Bytes,
        _factor: u32,
        _timeout: Duration,
    ) -> Result<UpscaleOutput, UpscaleFailure> {
        Err(UpscaleFailure::PlatformUnavailable("disabled".to_string()))
    }
}

fn test_config() -> AppConfig {
    let mut config = AppConfig::default();
    config.database.url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        let user = std::env::var("USER").unwrap_or_else(|_| "postgres".to_string());
        format!("postgres://{}@127.0.0.1:5432/lubanpng_test", user)
    });
    config.auth.secure_cookies = false;
    config.auth.cookie_secret = "test-secret".to_string();
    config.server.max_concurrent_tasks = 2;
    config.database.max_connections = 2;
    config
}

struct TestClient {
    router: Router,
    storage: Arc<InMemoryStorage>,
    cookies: Mutex<HashMap<String, String>>,
    client_ip: String,
    pool: sqlx::PgPool,
    workers: Vec<tokio::task::JoinHandle<()>>,
}

impl Drop for TestClient {
    fn drop(&mut self) {
        for handle in &self.workers {
            handle.abort();
        }
    }
}

fn rand_octet() -> u8 {
    (uuid::Uuid::new_v4().as_u128() % 254) as u8 + 1
}

async fn new_client() -> TestClient {
    let config = test_config();
    let pool = db::connect(&config.database)
        .await
        .expect("TEST_DATABASE_URL must point at a reachable PostgreSQL database");
    let storage = InMemoryStorage::shared();
    let state = build_state(
        config,
        pool.clone(),
        storage.clone(),
        Arc::new(DisabledMailer),
        Arc::new(StubUpscaler),
    );
    let workers = start_workers(&state, 2);
    TestClient {
        router: build_router(state),
        storage,
        cookies: Mutex::new(HashMap::new()),
        client_ip: format!("10.{}.{}.{}", rand_octet(), rand_octet(), rand_octet()),
        pool,
        workers,
    }
}

fn multipart_body(filename: &str, content: &[u8], fields: &[(&str, &str)]) -> (String, Body) {
    let boundary = "----LubanMarkerBoundary";
    let mut payload = Vec::new();
    for (name, value) in fields {
        payload.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    payload.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    payload.extend_from_slice(content);
    payload.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (
        format!("multipart/form-data; boundary={boundary}"),
        Body::from(payload),
    )
}

impl TestClient {
    fn cookie_header(&self) -> Option<String> {
        let jar = self.cookies.lock().unwrap();
        if jar.is_empty() {
            None
        } else {
            Some(
                jar.iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join("; "),
            )
        }
    }

    fn absorb_cookies(&self, headers: &HeaderMap) {
        let mut jar = self.cookies.lock().unwrap();
        for value in headers.get_all(header::SET_COOKIE) {
            let raw = value.to_str().unwrap();
            let mut parts = raw.split(';').map(str::trim);
            let (name, val) = parts.next().unwrap().split_once('=').unwrap();
            let expired = parts.any(|p| p.eq_ignore_ascii_case("Max-Age=0"));
            if expired || val.is_empty() {
                jar.remove(name);
            } else {
                jar.insert(name.to_string(), val.to_string());
            }
        }
    }

    async fn send(&self, method: Method, uri: &str, content_type: Option<&str>, body: Body) -> (StatusCode, serde_json::Value) {
        let mut builder = Request::builder()
            .method(method.clone())
            .uri(uri)
            .header("x-client-ip", &self.client_ip);
        if let Some(cookies) = self.cookie_header() {
            builder = builder.header(header::COOKIE, cookies);
        }
        if method != Method::GET {
            builder = builder.header("x-requested-with", "LubanPNG");
        }
        if let Some(ct) = content_type {
            builder = builder.header(header::CONTENT_TYPE, ct);
        }
        let response = self
            .router
            .clone()
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        self.absorb_cookies(response.headers());
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            panic!("expected json, got: {}", String::from_utf8_lossy(&bytes))
        });
        (status, json)
    }

    async fn upload(&self, filename: &str, content: &[u8], fields: &[(&str, &str)]) -> String {
        let (content_type, body) = multipart_body(filename, content, fields);
        let (status, json) = self
            .send(Method::POST, "/v1/images/compress", Some(&content_type), body)
            .await;
        assert_eq!(status, StatusCode::OK, "{json}");
        json["data"]["task_id"].as_str().unwrap().to_string()
    }

    async fn wait_final(&self, task_id: &str) -> serde_json::Value {
        let parsed_id = uuid::Uuid::parse_str(task_id).unwrap();
        for _ in 0..30 {
            let (status, json) = self
                .send(
                    Method::GET,
                    &format!("/v1/images/compress/{task_id}?wait=5"),
                    None,
                    Body::empty(),
                )
                .await;
            assert_eq!(status, StatusCode::OK, "{json}");
            let data = json["data"].clone();
            let state = data["status"].as_str().unwrap();
            if state == "completed" || state == "failed" {
                for _ in 0..100 {
                    let written: i64 = sqlx::query_scalar(
                        "SELECT count(*) FROM quota_ledger WHERE task_id = $1 AND kind IN ('settle', 'refund')",
                    )
                    .bind(parsed_id)
                    .fetch_one(&self.pool)
                    .await
                    .unwrap();
                    if written > 0 {
                        return data;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                panic!("task {task_id} finished without quota ledger entry");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("task {task_id} timed out");
    }

    async fn ledger_counts(&self, task_id: &str) -> (i64, i64, i64) {
        let parsed_id = uuid::Uuid::parse_str(task_id).unwrap();
        sqlx::query_as(
            "SELECT count(*) FILTER (WHERE kind = 'reserve'),
                    count(*) FILTER (WHERE kind = 'settle'),
                    count(*) FILTER (WHERE kind = 'refund')
             FROM quota_ledger WHERE task_id = $1",
        )
        .bind(parsed_id)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn me_quota(&self) -> (i64, i64) {
        let (status, json) = self.send(Method::GET, "/v1/me", None, Body::empty()).await;
        assert_eq!(status, StatusCode::OK, "{json}");
        (
            json["data"]["quota"]["used"].as_i64().unwrap(),
            json["data"]["quota"]["remaining"].as_i64().unwrap(),
        )
    }
}

fn gradient_rgba(w: u32, h: u32, shift: u32) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        *pixel = image::Rgba([
            (((x + shift) * (x + shift) / 7 + y * 3) % 256) as u8,
            ((x + y * y / 5) % 256) as u8,
            ((x * y / 3) % 256) as u8,
            255,
        ]);
    }
    img
}

fn sample_png() -> Vec<u8> {
    let mut out = Vec::new();
    DynamicImage::ImageRgba8(gradient_rgba(160, 160, 0))
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .unwrap();
    out
}

fn sample_apng() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = ::png::Encoder::new(&mut out, 64, 64);
        encoder.set_color(::png::ColorType::Rgba);
        encoder.set_depth(::png::BitDepth::Eight);
        encoder.set_animated(3, 0).unwrap();
        encoder.set_frame_delay(8, 100).unwrap();
        let mut writer = encoder.write_header().unwrap();
        for step in 0..3u32 {
            let mut img = RgbaImage::new(64, 64);
            for (x, y, pixel) in img.enumerate_pixels_mut() {
                let on = matches!((x / 8 + y / 8 + step) % 3, 0);
                *pixel = if on {
                    image::Rgba([200, 40, 30, 255])
                } else {
                    image::Rgba([(x * 4) as u8, (y * 4) as u8, 90, 255])
                };
            }
            writer.write_image_data(img.as_raw()).unwrap();
        }
        writer.finish().unwrap();
    }
    out
}

fn sample_jpeg() -> Vec<u8> {
    let rgb = DynamicImage::ImageRgba8(gradient_rgba(192, 160, 0)).to_rgb8();
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95);
    DynamicImage::ImageRgb8(rgb)
        .write_with_encoder(encoder)
        .unwrap();
    out
}

fn sample_static_webp() -> Vec<u8> {
    let rgb = DynamicImage::ImageRgba8(gradient_rgba(128, 128, 0)).to_rgb8();
    let mut out = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut out)
        .write_image(rgb.as_raw(), 128, 128, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

fn sample_animated_webp() -> Vec<u8> {
    let mut cfg = ::webp::WebPConfig::new().unwrap();
    cfg.lossless = 0;
    cfg.quality = 95.0;
    cfg.method = 4;
    let buffers: Vec<RgbaImage> = (0..4u32).map(|i| gradient_rgba(64, 64, i * 13)).collect();
    let mut encoder = ::webp::AnimEncoder::new(64, 64, &cfg);
    for (idx, buf) in buffers.iter().enumerate() {
        encoder.add_frame(::webp::AnimFrame::from_rgba(
            buf.as_raw(),
            64,
            64,
            idx as i32 * 100,
        ));
    }
    encoder.set_loop_count(0);
    encoder.try_encode().unwrap().to_vec()
}

fn sample_animated_gif() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut out);
        encoder.set_repeat(Repeat::Infinite).unwrap();
        for step in 0..4u32 {
            let mut img = RgbaImage::from_pixel(64, 64, image::Rgba([220, 220, 210, 255]));
            for y in 0..16 {
                for x in 0..16 {
                    img.put_pixel(
                        4 + step * 8 + x,
                        8 + y,
                        image::Rgba([20, 180, 40, 255]),
                    );
                }
            }
            encoder
                .encode_frame(Frame::from_parts(
                    img,
                    0,
                    0,
                    Delay::from_numer_denom_ms(100, 1),
                ))
                .unwrap();
        }
    }
    out
}

fn sample_avif() -> Vec<u8> {
    avif::encode_avif(&gradient_rgba(128, 96, 0), 95, 10).unwrap()
}

fn verify_decodable(bytes: &[u8], kind: &str) {
    match kind {
        "apng" => {
            let frames = PngDecoder::new(Cursor::new(bytes))
                .unwrap()
                .apng()
                .unwrap()
                .into_frames()
                .collect_frames()
                .unwrap();
            assert_eq!(frames.len(), 3);
        }
        "animated_webp" => {
            let decoded = ::webp::AnimDecoder::new(bytes).decode().unwrap();
            assert_eq!(decoded.len(), 4);
        }
        "gif" => {
            let frames = GifDecoder::new(Cursor::new(bytes))
                .unwrap()
                .into_frames()
                .collect_frames()
                .unwrap();
            assert_eq!(frames.len(), 4);
        }
        _ => {
            let decoded = image::load_from_memory(bytes).unwrap();
            assert!(decoded.width() > 0 && decoded.height() > 0);
        }
    }
}

#[test]
fn all_seven_formats_embed_marker_and_skip_recompression_with_refund() {
    run(async {
        let cases: [(&str, &str, &str, ImageFormat, Vec<u8>); 7] = [
            ("png", "photo.png", "png", ImageFormat::Png, sample_png()),
            ("apng", "anim.png", "png", ImageFormat::Png, sample_apng()),
            ("jpeg", "photo.jpg", "jpg", ImageFormat::Jpeg, sample_jpeg()),
            (
                "static_webp",
                "shot.webp",
                "webp",
                ImageFormat::WebP,
                sample_static_webp(),
            ),
            (
                "animated_webp",
                "anim.webp",
                "webp",
                ImageFormat::WebP,
                sample_animated_webp(),
            ),
            ("gif", "anim.gif", "gif", ImageFormat::Gif, sample_animated_gif()),
            ("avif", "shot.avif", "avif", ImageFormat::Avif, sample_avif()),
        ];

        for (label, filename, ext, format, input) in cases {
            let client = new_client().await;

            let first_id = client.upload(filename, &input, &[]).await;
            let first = client.wait_final(&first_id).await;
            assert_eq!(first["status"], "completed", "{label}: {first}");
            assert_eq!(first["no_gain"], false, "{label}: {first}");
            assert_eq!(first["quota_units"], 1, "{label}: {first}");
            let first_bytes = client
                .storage
                .get(&format!("outputs/free/{first_id}.{ext}"))
                .await
                .unwrap();
            assert!(
                first_bytes.len() < input.len(),
                "{label}: {} < {}",
                first_bytes.len(),
                input.len()
            );
            assert!(
                marker::has_marker(&first_bytes, format),
                "{label} first output must carry marker"
            );
            verify_decodable(&first_bytes, label);
            assert_eq!(client.ledger_counts(&first_id).await, (1, 1, 0), "{label}");
            assert_eq!(client.me_quota().await, (1, 4), "{label}");

            let second_id = client.upload(filename, &first_bytes, &[]).await;
            let second = client.wait_final(&second_id).await;
            assert_eq!(second["status"], "completed", "{label}: {second}");
            assert_eq!(second["no_gain"], true, "{label}: {second}");
            assert_eq!(second["quota_units"], 0, "{label}: {second}");
            assert_eq!(
                second["compressed_size"].as_u64().unwrap(),
                first_bytes.len() as u64,
                "{label}"
            );
            let second_bytes = client
                .storage
                .get(&format!("outputs/free/{second_id}.{ext}"))
                .await
                .unwrap();
            assert_eq!(
                second_bytes.as_ref(),
                first_bytes.as_ref(),
                "{label} second output must equal first byte-for-byte"
            );
            assert_eq!(client.ledger_counts(&second_id).await, (1, 0, 1), "{label}");
            assert_eq!(client.me_quota().await, (1, 4), "{label}");
        }
    });
}

#[test]
fn marked_source_converts_across_formats_and_marks_target() {
    run(async {
        let client = new_client().await;
        let png = sample_png();

        let compress_id = client.upload("source.png", &png, &[]).await;
        let compressed = client.wait_final(&compress_id).await;
        assert_eq!(compressed["status"], "completed", "{compressed}");
        assert_eq!(compressed["no_gain"], false, "{compressed}");
        let marked_png = client
            .storage
            .get(&format!("outputs/free/{compress_id}.png"))
            .await
            .unwrap();
        assert!(marker::has_marker(&marked_png, ImageFormat::Png));

        let convert_id = client
            .upload("marked.png", &marked_png, &[("convert", "webp")])
            .await;
        let converted = client.wait_final(&convert_id).await;
        assert_eq!(converted["status"], "completed", "{converted}");
        assert_eq!(converted["target_format"], "webp");
        assert_eq!(converted["output_format"], "webp");
        let converted_webp = client
            .storage
            .get(&format!("outputs/free/{convert_id}.webp"))
            .await
            .unwrap();
        assert!(marker::has_marker(&converted_webp, ImageFormat::WebP));
        assert_eq!(
            image::load_from_memory(&converted_webp).unwrap().dimensions(),
            (160, 160)
        );

        let quota_before_recompress = client.me_quota().await;
        let recompress_id = client.upload("converted.webp", &converted_webp, &[]).await;
        let recompressed = client.wait_final(&recompress_id).await;
        assert_eq!(recompressed["status"], "completed", "{recompressed}");
        assert_eq!(recompressed["no_gain"], true, "{recompressed}");
        assert_eq!(recompressed["quota_units"], 0, "{recompressed}");
        let recompressed_bytes = client
            .storage
            .get(&format!("outputs/free/{recompress_id}.webp"))
            .await
            .unwrap();
        assert_eq!(recompressed_bytes, converted_webp);
        assert_eq!(client.me_quota().await, quota_before_recompress);
    });
}

#[test]
fn jpeg_orientation_preserved_on_compress_and_baked_on_convert_via_api() {
    run(async {
        let mut raw = RgbImage::new(96, 48);
        for (x, y, pixel) in raw.enumerate_pixels_mut() {
            *pixel = if x < 48 && y < 24 {
                image::Rgb([230, 25, 25])
            } else if x >= 48 && y < 24 {
                image::Rgb([25, 230, 25])
            } else if x < 48 {
                image::Rgb([25, 25, 230])
            } else {
                image::Rgb([230, 230, 25])
            };
        }
        let mut plain_jpeg = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut plain_jpeg, 98);
        DynamicImage::ImageRgb8(raw)
            .write_with_encoder(encoder)
            .unwrap();

        let mut bloated_payload = Vec::new();
        bloated_payload.extend_from_slice(
            b"Exif\0\0MM\x00\x2A\x00\x00\x00\x08\x00\x01\x01\x12\x00\x03\x00\x00\x00\x01\x00\x06\x00\x00\x00\x00\x00\x00",
        );
        bloated_payload.extend(std::iter::repeat_n(0x42u8, 4096));
        let seg_len = (2 + bloated_payload.len()) as u16;
        let mut oriented_jpeg = Vec::with_capacity(plain_jpeg.len() + 2 + seg_len as usize);
        oriented_jpeg.extend_from_slice(&plain_jpeg[..2]);
        oriented_jpeg.extend_from_slice(&[0xFF, 0xE1]);
        oriented_jpeg.extend_from_slice(&seg_len.to_be_bytes());
        oriented_jpeg.extend_from_slice(&bloated_payload);
        oriented_jpeg.extend_from_slice(&plain_jpeg[2..]);

        let client = new_client().await;
        let compress_id = client.upload("portrait.jpg", &oriented_jpeg, &[]).await;
        let compressed = client.wait_final(&compress_id).await;
        assert_eq!(compressed["status"], "completed", "{compressed}");
        assert_eq!(compressed["no_gain"], false, "{compressed}");
        let compressed_bytes = client
            .storage
            .get(&format!("outputs/free/{compress_id}.jpg"))
            .await
            .unwrap();
        assert!(marker::has_marker(&compressed_bytes, ImageFormat::Jpeg));
        assert_eq!(exif::read_jpeg_orientation(&compressed_bytes), Some(6));

        let skip_id = client.upload("portrait2.jpg", &compressed_bytes, &[]).await;
        let skipped = client.wait_final(&skip_id).await;
        assert_eq!(skipped["no_gain"], true, "{skipped}");
        assert_eq!(skipped["quota_units"], 0, "{skipped}");
        let skipped_bytes = client
            .storage
            .get(&format!("outputs/free/{skip_id}.jpg"))
            .await
            .unwrap();
        assert_eq!(skipped_bytes, compressed_bytes);
        assert_eq!(exif::read_jpeg_orientation(&skipped_bytes), Some(6));

        for (target, ext, format) in [
            ("png", "png", ImageFormat::Png),
            ("webp", "webp", ImageFormat::WebP),
        ] {
            let conv_client = new_client().await;
            let conv_id = conv_client
                .upload("portrait.jpg", &oriented_jpeg, &[("convert", target)])
                .await;
            let conv = conv_client.wait_final(&conv_id).await;
            assert_eq!(conv["status"], "completed", "{target}: {conv}");
            let conv_bytes = conv_client
                .storage
                .get(&format!("outputs/free/{conv_id}.{ext}"))
                .await
                .unwrap();
            assert!(marker::has_marker(&conv_bytes, format), "{target}");
            let decoded = image::load_from_memory(&conv_bytes).unwrap().to_rgb8();
            assert_eq!(decoded.dimensions(), (48, 96), "{target}");
            let top_left = decoded.get_pixel(8, 8).0;
            assert!(
                top_left[2] > 180 && top_left[0] < 80 && top_left[1] < 80,
                "{target} top-left should be blue after 90 CW rotation, got {:?}",
                top_left
            );
        }
    });
}

#[test]
fn unshrinkable_upload_keeps_original_unmarked_and_refunds() {
    run(async {
        let mut tiny = Vec::new();
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 255])))
            .write_to(&mut Cursor::new(&mut tiny), ImageFormat::Png)
            .unwrap();
        let optimal = lubanpng::infrastructure::compression::png_smart::optimize_with_oxipng(&tiny, 6)
            .unwrap();

        let client = new_client().await;
        let task_id = client.upload("tiny.png", &optimal, &[]).await;
        let result = client.wait_final(&task_id).await;
        assert_eq!(result["status"], "completed", "{result}");
        assert_eq!(result["no_gain"], true, "{result}");
        assert_eq!(result["quota_units"], 0, "{result}");
        let stored = client
            .storage
            .get(&format!("outputs/free/{task_id}.png"))
            .await
            .unwrap();
        assert_eq!(stored.as_ref(), optimal.as_slice());
        assert!(!marker::has_marker(&stored, ImageFormat::Png));
        assert_eq!(client.me_quota().await, (0, 5));
    });
}
