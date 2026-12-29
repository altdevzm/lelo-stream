use chrono::Utc;
use crossbeam_channel::{Receiver, bounded};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use uuid::Uuid;
use wc_core::PresentationDeck;

#[derive(Debug, Clone)]
pub enum PresentationImportEvent {
    Progress { deck_name: String, message: String },
    Complete(PresentationDeck),
    Failed { deck_name: String, error: String },
}

/// Spawn a non-blocking background import job for `.pptx`, `.ppt`, `.odp`, `.pdf`, `.png`, or `.jpg`.
/// Uses LibreOffice (`libreoffice --headless --convert-to pdf`) + `pdftoppm -png -r 150`
/// so large decks render cleanly without Microsoft PowerPoint and without freezing the UI or stream!
pub fn spawn_presentation_import(source_path: PathBuf) -> Receiver<PresentationImportEvent> {
    let (tx, rx) = bounded(16);
    let deck_name = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Presentation")
        .to_string();

    let _ = thread::Builder::new()
        .name("wc-church-ppt-import".into())
        .spawn(move || {
            let _ = tx.send(PresentationImportEvent::Progress {
                deck_name: deck_name.clone(),
                message: "Preparing presentation import...".into(),
            });

            match import_presentation_sync(&source_path, &deck_name, |msg| {
                let _ = tx.send(PresentationImportEvent::Progress {
                    deck_name: deck_name.clone(),
                    message: msg,
                });
            }) {
                Ok(deck) => {
                    let _ = tx.send(PresentationImportEvent::Complete(deck));
                }
                Err(error) => {
                    let _ = tx.send(PresentationImportEvent::Failed { deck_name, error });
                }
            }
        });

    rx
}

pub fn import_presentation_sync(
    source_path: &Path,
    deck_name: &str,
    mut on_progress: impl FnMut(String),
) -> Result<PresentationDeck, String> {
    if !source_path.exists() {
        return Err(format!("File not found: {}", source_path.display()));
    }
    let ext = source_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    let deck_id = Uuid::new_v4();
    let out_dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("wirecast-rs")
        .join("presentations")
        .join(deck_id.to_string());
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("Failed to create slide dir: {e}"))?;

    let mut slide_paths: Vec<String> = Vec::new();

    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" => {
            on_progress("Importing image slide...".into());
            let dst = out_dir.join(format!("slide-001.{ext}"));
            std::fs::copy(source_path, &dst).map_err(|e| format!("Copy failed: {e}"))?;
            slide_paths.push(dst.to_string_lossy().to_string());
        }
        "pdf" => {
            on_progress("Rendering PDF pages with pdftoppm...".into());
            render_pdf_to_pngs(source_path, &out_dir, &mut slide_paths)?;
        }
        "pptx" | "ppt" | "odp" => {
            on_progress("Converting presentation to PDF via LibreOffice...".into());
            let lo_bin = find_libreoffice().ok_or_else(|| {
                "LibreOffice (`libreoffice` / `soffice`) is required to import PPTX/PPT/ODP files."
                    .to_string()
            })?;
            let status = Command::new(&lo_bin)
                .args([
                    "--headless",
                    "--norestore",
                    "--convert-to",
                    "pdf",
                    "--outdir",
                ])
                .arg(&out_dir)
                .arg(source_path)
                .output()
                .map_err(|e| format!("Failed to run LibreOffice: {e}"))?;
            if !status.status.success() {
                return Err(format!(
                    "LibreOffice conversion failed: {}",
                    String::from_utf8_lossy(&status.stderr).trim()
                ));
            }
            let pdf_path = std::fs::read_dir(&out_dir)
                .map_err(|e| e.to_string())?
                .flatten()
                .map(|e| e.path())
                .find(|p| p.extension().and_then(|s| s.to_str()) == Some("pdf"))
                .ok_or_else(|| "LibreOffice did not produce a PDF file".to_string())?;

            on_progress("Rasterizing presentation slides to PNG...".into());
            render_pdf_to_pngs(&pdf_path, &out_dir, &mut slide_paths)?;
            let _ = std::fs::remove_file(&pdf_path);
        }
        other => {
            return Err(format!(
                "Unsupported presentation format '.{other}'. Supported: PPTX, PPT, ODP, PDF, PNG, JPG."
            ));
        }
    }

    if slide_paths.is_empty() {
        return Err("Presentation imported 0 slides.".into());
    }

    Ok(PresentationDeck {
        id: deck_id,
        name: deck_name.to_string(),
        source_path: source_path.to_string_lossy().to_string(),
        slide_image_paths: slide_paths,
        imported_at: Utc::now().format("%Y-%m-%d %H:%M").to_string(),
    })
}

fn find_libreoffice() -> Option<String> {
    for bin in ["libreoffice", "soffice", "/Applications/LibreOffice.app/Contents/MacOS/soffice"] {
        if Command::new(bin).arg("--version").output().map(|o| o.status.success()).unwrap_or(false) {
            return Some(bin.to_string());
        }
    }
    None
}

fn render_pdf_to_pngs(
    pdf_path: &Path,
    out_dir: &Path,
    out_slides: &mut Vec<String>,
) -> Result<(), String> {
    let prefix = out_dir.join("slide");
    let res = Command::new("pdftoppm")
        .args(["-png", "-r", "150"])
        .arg(pdf_path)
        .arg(&prefix)
        .output()
        .map_err(|e| format!("Failed to invoke pdftoppm (install poppler-utils): {e}"))?;
    if !res.status.success() {
        return Err(format!(
            "pdftoppm failed: {}",
            String::from_utf8_lossy(&res.stderr).trim()
        ));
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(out_dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().and_then(|s| s.to_str()) == Some("png")
                && p.file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| n.starts_with("slide-"))
                    .unwrap_or(false)
        })
        .collect();
    files.sort();
    for f in files {
        out_slides.push(f.to_string_lossy().to_string());
    }
    Ok(())
}
