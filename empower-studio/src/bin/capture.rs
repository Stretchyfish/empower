use std::path::PathBuf;
use empower_studio::EmpowerStudioApplication;

fn main()
{
    let mut out_path = PathBuf::from("target/screenshots/studio_default.png");
    let mut width: f32 = 1280.0;
    let mut height: f32 = 720.0;
    let mut steps: usize = 3;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next()
    {
        match arg.as_str()
        {
            "--out" =>
            {
                if let Some(val) = args.next()
                {
                    out_path = PathBuf::from(val);
                }
            }
            "--width" =>
            {
                if let Some(val) = args.next()
                {
                    width = val.parse().expect("Invalid --width");
                }
            }
            "--height" =>
            {
                if let Some(val) = args.next()
                {
                    height = val.parse().expect("Invalid --height");
                }
            }
            "--steps" =>
            {
                if let Some(val) = args.next()
                {
                    steps = val.parse().expect("Invalid --steps");
                }
            }
            other =>
            {
                eprintln!("Unknown argument: {other}");
                eprintln!("Usage: capture [--out <path>] [--width <px>] [--height <px>] [--steps <n>]");
                std::process::exit(1);
            }
        }
    }

    if let Some(parent) = out_path.parent()
    {
        std::fs::create_dir_all(parent).expect("Failed to create output directory");
    }

    let mut app = EmpowerStudioApplication::new_headless();
    let mut loaders_installed = false;

    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(width, height))
        .build_ui(move |ui| {
            if !loaders_installed
            {
                egui_extras::install_image_loaders(ui.ctx());
                loaders_installed = true;
            }
            app.show_ui(ui);
        });

    for _ in 0..steps
    {
        harness.step();
    }

    let image = harness.render().expect("Failed to render headless frame");
    image.save(&out_path).expect("Failed to save PNG");

    let abs_path = std::fs::canonicalize(&out_path).unwrap_or(out_path);
    println!("Saved screenshot to {}", abs_path.display());
}
