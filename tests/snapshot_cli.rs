use std::process::{Command, Stdio};

use image::GenericImageView;
use tempfile::tempdir;

#[test]
fn snapshot_cli_is_terminal_independent_and_writes_exact_dimensions() {
    let output_dir = tempdir().unwrap();
    let output_path = output_dir.path().join("1ubq-fullhd.png");
    let fixture = format!("{}/examples/1UBQ.pdb", env!("CARGO_MANIFEST_DIR"));

    let result = Command::new(env!("CARGO_BIN_EXE_trajcli"))
        .args([
            &fixture,
            "--snapshot",
            output_path.to_str().unwrap(),
            "--snapshot-width",
            "320",
            "--snapshot-height",
            "180",
        ])
        .env("XDG_CONFIG_HOME", output_dir.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "snapshot failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!result.stdout.contains(&0x1b));
    assert!(!result.stderr.contains(&0x1b));

    let image = image::open(&output_path).unwrap();
    assert_eq!(image.dimensions(), (320, 180));
    assert!(image.to_rgba8().pixels().any(|pixel| pixel[3] > 0));
}

#[test]
fn snapshot_cli_accepts_repeatable_exact_residue_colors() {
    let output_dir = tempdir().unwrap();
    let output_path = output_dir.path().join("1ubq-residues.png");
    let fixture = format!("{}/examples/1UBQ.pdb", env!("CARGO_MANIFEST_DIR"));

    let result = Command::new(env!("CARGO_BIN_EXE_trajcli"))
        .args([
            &fixture,
            "--snapshot",
            output_path.to_str().unwrap(),
            "--snapshot-width",
            "320",
            "--snapshot-height",
            "180",
            "--mode",
            "backbone",
            "--residue-color",
            "A:1=FF0000",
            "--residue-color",
            "A:2=00FF00",
        ])
        .env("XDG_CONFIG_HOME", output_dir.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();

    assert!(
        result.status.success(),
        "snapshot failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(image::open(output_path).unwrap().dimensions(), (320, 180));
}

#[test]
fn snapshot_cli_rejects_unknown_residue_before_writing_output() {
    let output_dir = tempdir().unwrap();
    let output_path = output_dir.path().join("unknown.png");
    let fixture = format!("{}/examples/1UBQ.pdb", env!("CARGO_MANIFEST_DIR"));

    let result = Command::new(env!("CARGO_BIN_EXE_trajcli"))
        .args([
            &fixture,
            "--snapshot",
            output_path.to_str().unwrap(),
            "--residue-color",
            "Z:999=FF0000",
        ])
        .env("XDG_CONFIG_HOME", output_dir.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();

    assert!(!result.status.success());
    assert!(!output_path.exists());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("available chains"),
        "unexpected error: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn surface_snapshot_keeps_partial_alpha_and_accepts_geometry_controls() {
    let output_dir = tempdir().unwrap();
    let path = output_dir.path().join("surface.png");
    let result = Command::new(env!("CARGO_BIN_EXE_trajcli"))
        .args([
            "examples/1UBQ.pdb",
            "--snapshot",
            path.to_str().unwrap(),
            "--snapshot-width",
            "320",
            "--snapshot-height",
            "240",
            "--mode",
            "surface",
            "--surface-opacity",
            "0.25",
            "--surface-spacing",
            "2",
            "--helix-width",
            "0.7",
            "--sheet-width",
            "0.8",
            "--snapshot-transparent",
        ])
        .env("XDG_CONFIG_HOME", output_dir.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let image = image::open(path).unwrap().to_rgba8();
    assert!(image.pixels().any(|p| p[3] > 0 && p[3] < 255));
    assert!(image.pixels().any(|p| p[3] == 255));
    assert!(image.pixels().any(|p| p[3] == 0));
}

#[test]
fn matplotlib_map_changes_pixels_and_unknown_maps_fail_before_creating_files() {
    let folder = tempdir().unwrap();
    let mut images = Vec::new();
    for (name, expected) in [("viridis", [68, 1, 84]), ("viridis_r", [253, 231, 36])] {
        let path = folder.path().join(format!("{name}.png"));
        let output = Command::new(env!("CARGO_BIN_EXE_trajcli"))
            .args([
                "examples/1UBQ.pdb",
                "--snapshot",
                path.to_str().unwrap(),
                "--snapshot-width",
                "160",
                "--snapshot-height",
                "120",
                "--mode",
                "backbone",
                "--color",
                "chain",
                "--colormap",
                name,
                "--flat-colours",
            ])
            .env("XDG_CONFIG_HOME", folder.path())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let rgb = image::open(path).unwrap().to_rgb8();
        assert!(
            rgb.pixels().any(|p| p.0 == expected),
            "{name} endpoint missing"
        );
        images.push(rgb);
    }
    assert_ne!(images[0], images[1]);
    let path = folder.path().join("invalid.png");
    let output = Command::new(env!("CARGO_BIN_EXE_trajcli"))
        .args([
            "examples/1UBQ.pdb",
            "--snapshot",
            path.to_str().unwrap(),
            "--colormap",
            "nonsense",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!path.exists());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Unknown Matplotlib colour map"));
}

#[test]
fn molecular_property_snapshots_are_coloured_and_distinct() {
    let directory = tempdir().unwrap();
    let fixture = format!("{}/examples/1UBQ.pdb", env!("CARGO_MANIFEST_DIR"));
    let mut outputs = Vec::new();
    for scheme in ["hydrophobicity", "charge", "electrostatic", "restype"] {
        let path = directory.path().join(format!("{scheme}.png"));
        let result = Command::new(env!("CARGO_BIN_EXE_trajcli"))
            .args([
                &fixture,
                "--snapshot",
                path.to_str().unwrap(),
                "--snapshot-width",
                "320",
                "--snapshot-height",
                "240",
                "--mode",
                "surface",
                "--surface-opacity",
                "1",
                "--color",
                scheme,
            ])
            .env("XDG_CONFIG_HOME", directory.path())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let image = image::open(&path).unwrap().to_rgb8();
        let coloured = image
            .pixels()
            .filter(|p| p.0.iter().max().unwrap() - p.0.iter().min().unwrap() > 60)
            .count();
        assert!(
            coloured > 100,
            "{scheme} has only {coloured} coloured pixels"
        );
        outputs.push(image.into_raw());
    }
    for i in 0..outputs.len() {
        for j in i + 1..outputs.len() {
            assert_ne!(outputs[i], outputs[j]);
        }
    }
}

#[test]
fn saved_element_palette_reaches_headless_pixels() {
    let folder = tempdir().unwrap();
    let config = folder.path().join("trajcli");
    std::fs::create_dir(&config).unwrap();
    std::fs::write(config.join("elements.json"), r#"{"C":[18,52,86]}"#).unwrap();
    let xyz = folder.path().join("carbon.xyz");
    std::fs::write(&xyz, "1\ncarbon\nC 0 0 0\n").unwrap();
    let output = folder.path().join("carbon.png");
    let result = Command::new(env!("CARGO_BIN_EXE_trajcli"))
        .arg(&xyz)
        .arg("--snapshot")
        .arg(&output)
        .args([
            "--snapshot-width",
            "128",
            "--snapshot-height",
            "128",
            "--flat-colours",
            "true",
        ])
        .env("XDG_CONFIG_HOME", folder.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let image = image::open(output).unwrap().to_rgba8();
    assert!(
        image
            .pixels()
            .any(|p| p[0] == 18 && p[1] == 52 && p[2] == 86 && p[3] > 0)
    );
}

#[test]
fn display_brightness_preserves_default_pixels_alpha_and_background() {
    let folder = tempdir().unwrap();
    let fixture = format!("{}/examples/1UBQ.pdb", env!("CARGO_MANIFEST_DIR"));
    let render = |name: &str, gain: Option<&str>| {
        let path = folder.path().join(name);
        let mut command = Command::new(env!("CARGO_BIN_EXE_trajcli"));
        command.args([
            &fixture,
            "--snapshot",
            path.to_str().unwrap(),
            "--snapshot-width",
            "320",
            "--snapshot-height",
            "180",
            "--snapshot-transparent",
        ]);
        if let Some(value) = gain {
            command.args(["--brightness", value]);
        }
        let result = command
            .env("XDG_CONFIG_HOME", folder.path())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        path
    };
    let baseline = render("normal.png", None);
    let identity = render("identity.png", Some("1"));
    assert_eq!(
        std::fs::read(&baseline).unwrap(),
        std::fs::read(identity).unwrap()
    );
    let before = image::open(baseline).unwrap().to_rgba8();
    let after = image::open(render("bright.png", Some("1.5")))
        .unwrap()
        .to_rgba8();
    let mut brighter = 0;
    for (a, b) in before.pixels().zip(after.pixels()) {
        assert_eq!(a[3], b[3]);
        if a[3] == 0 {
            assert_eq!(a, b);
        }
        for c in 0..3 {
            assert!(b[c] >= a[c]);
        }
        brighter += usize::from(a != b);
    }
    assert!(brighter > 100);
}
