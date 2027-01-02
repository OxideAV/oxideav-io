//! End-to-end smoke test of the read facade against a synthesized PPM,
//! exercised through the zero-config path API.
//!
//! Runs only under the default `full` feature (needs the meta-backed
//! context with the netpbm codec/container registered).

#![cfg(feature = "full")]

use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use oxideav_io::{Opened, RgbaImage, open, open_image, open_image_file};

/// Minimal 2×2 binary PPM (P6, 8-bit RGB), top-down.
/// Pixels: (0,0)=red (1,0)=white (0,1)=blue (1,1)=green.
fn tiny_ppm() -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"P6\n2 2\n255\n");
    b.extend_from_slice(&[255, 0, 0, 255, 255, 255]); // row 0
    b.extend_from_slice(&[0, 0, 255, 0, 255, 0]); // row 1
    b
}

struct TempPpm(PathBuf);

impl Drop for TempPpm {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn write_temp_ppm() -> TempPpm {
    // The harness runs these tests in parallel within the same process.
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("oxideav_io_smoke_{}_{n}.ppm", std::process::id()));
        let mut file = match std::fs::File::create_new(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("create temp ppm: {e}"),
        };
        let fixture = TempPpm(path);
        file.write_all(&tiny_ppm()).expect("write temp ppm");
        return fixture;
    }
}

#[test]
fn simultaneous_fixtures_have_independent_lifetimes() {
    let first = write_temp_ppm();
    let second = write_temp_ppm();
    assert_ne!(first.0, second.0);
    drop(first);
    assert_eq!(std::fs::read(&second.0).unwrap(), tiny_ppm());
}

#[test]
fn open_image_path_native_and_flattened() {
    let fixture = write_temp_ppm();
    let path = &fixture.0;
    let native = open_image(path).expect("decode PPM natively");
    #[allow(deprecated)]
    let legacy = oxideav_io::open_rgba(path).expect("decode PPM to RGBA");
    assert_eq!((native.width(), native.height()), (2, 2));
    assert_eq!(native.format(), oxideav_core::PixelFormat::Rgb24);
    let img = RgbaImage::from_image(&native).expect("flatten");
    assert_eq!(img.stride, 8);
    assert_eq!(img.pixels.len(), 16);
    assert_eq!(&img.pixels[0..4], &[255, 0, 0, 255]); // top-left red, opaque
    // The deprecated flattener is the same picture.
    assert_eq!(legacy, img);
}

#[test]
fn open_image_file_path() {
    let fixture = write_temp_ppm();
    let path = &fixture.0;
    let file = open_image_file(path).expect("decode PPM file");
    assert_eq!(file.container(), "pbm");
    assert_eq!(file.len(), 1);
    assert_eq!(file.primary().to_rgb8().unwrap()[0..3], [255, 0, 0]);
}

#[test]
fn open_unified_returns_image() {
    let fixture = write_temp_ppm();
    let path = &fixture.0;
    let opened = open(path);
    match opened.expect("open PPM") {
        Opened::Image(img) => assert_eq!((img.width, img.height), (2, 2)),
        _ => panic!("expected Opened::Image for a still PPM"),
    }
}
