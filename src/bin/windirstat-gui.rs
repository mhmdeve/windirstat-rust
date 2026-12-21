use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use windirstat_rust::{extension_stats, ext_color, human_size, scan, treemap, ExtStat, Node, Progress, Rect};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const CREDIT: &str = "Developed by Muhammad Hamza Mushtaq (mhmdeve)";

struct App {
    root: Option<Arc<Node>>,
    stats: Vec<ExtStat>,
    scanning: bool,
    progress: Arc<Progress>,
    result: Arc<Mutex<Option<Node>>>,
    path_text: String,
    selected: Option<PathBuf>,
    hovered: Option<(String, u64)>,
    show_about: bool,
}

impl Default for App {
    fn default() -> Self {
        Self {
            root: None,
            stats: Vec::new(),
            scanning: false,
            progress: Arc::new(Progress::default()),
            result: Arc::new(Mutex::new(None)),
            path_text: std::env::args().nth(1).unwrap_or_else(|| ".".into()),
            selected: None,
            hovered: None,
            show_about: false,
        }
    }
}

impl App {
    fn start_scan(&mut self, path: PathBuf) {
        self.progress = Arc::new(Progress::default());
        self.result = Arc::new(Mutex::new(None));
        self.scanning = true;
        self.selected = None;
        let progress = Arc::clone(&self.progress);
        let result = Arc::clone(&self.result);
        std::thread::spawn(move || {
            let node = scan(&path, &progress);
            *result.lock().unwrap() = Some(node);
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_title(format!("WinDirStat Rust v{VERSION}")),
        ..Default::default()
    };
    eframe::run_native(
        "windirstat-rust",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            let mut app = App::default();
            let start = PathBuf::from(app.path_text.clone());
            app.start_scan(start);
            Ok(Box::new(app))
        }),
    )
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.scanning {
            ctx.request_repaint();
            if let Some(node) = self.result.lock().unwrap().take() {
                self.stats = extension_stats(&node);
                self.root = Some(Arc::new(node));
                self.scanning = false;
            }
        }

        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("WinDirStat Rust");
                ui.label(format!("v{VERSION}"));
                ui.separator();
                ui.label("Folder:");
                ui.text_edit_singleline(&mut self.path_text);
                if ui.button("Scan").clicked() && !self.scanning {
                    let p = PathBuf::from(self.path_text.clone());
                    self.start_scan(p);
                }
                if ui.button("Browse…").clicked() && !self.scanning {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.path_text = dir.display().to_string();
                        self.start_scan(dir);
                    }
                }
                if ui.button("About").clicked() {
                    self.show_about = true;
                }
            });
            if self.scanning {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!(
                        "Scanning… {} files, {}",
                        self.progress.files.load(std::sync::atomic::Ordering::Relaxed),
                        human_size(self.progress.bytes.load(std::sync::atomic::Ordering::Relaxed))
                    ));
                });
            } else if let Some(root) = &self.root {
                ui.label(format!(
                    "{} — {} in {} files, {} folders",
                    root.path.display(),
                    human_size(root.size),
                    root.files,
                    root.dirs
                ));
            }
        });

        egui::TopBottomPanel::bottom("footer").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(CREDIT);
                ui.separator();
                ui.label("Apache License 2.0");
                if let Some((name, size)) = &self.hovered {
                    ui.separator();
                    ui.label(format!("{name} — {}", human_size(*size)));
                }
            });
        });

        egui::SidePanel::right("extensions")
            .resizable(true)
            .default_width(260.0)
            .show(ctx, |ui| {
                ui.heading("File types");
                let total = self.root.as_ref().map(|r| r.size).unwrap_or(0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for s in self.stats.iter().take(60) {
                        let (r, g, b) = ext_color(&s.ext);
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                            ui.painter()
                                .rect_filled(rect, 2.0, egui::Color32::from_rgb(r, g, b));
                            let pct = if total > 0 {
                                s.size as f64 * 100.0 / total as f64
                            } else {
                                0.0
                            };
                            ui.label(format!(
                                ".{}  {} ({:.1}%, {} files)",
                                s.ext,
                                human_size(s.size),
                                pct,
                                s.files
                            ));
                        });
                    }
                });
            });

        egui::SidePanel::left("tree")
            .resizable(true)
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.heading("Folders");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some(root) = self.root.clone() {
                        let total = root.size;
                        self.tree_ui(ui, &root, total, 0);
                    } else if !self.scanning {
                        ui.label("Pick a folder and press Scan.");
                    }
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(root) = self.root.clone() {
                let area = ui.available_rect_before_wrap();
                let (rect, response) = ui.allocate_exact_size(area.size(), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(18, 20, 24));
                let mut leaves: Vec<(Rect, String, u64, String)> = Vec::new();
                collect_leaves(
                    &root,
                    Rect {
                        x: rect.min.x,
                        y: rect.min.y,
                        w: rect.width(),
                        h: rect.height(),
                    },
                    &mut leaves,
                );
                self.hovered = None;
                let pointer = response.hover_pos();
                for (r, name, size, ext) in &leaves {
                    if r.w < 1.0 || r.h < 1.0 {
                        continue;
                    }
                    let er = egui::Rect::from_min_size(
                        egui::pos2(r.x, r.y),
                        egui::vec2(r.w.max(1.0) - 1.0, r.h.max(1.0) - 1.0),
                    );
                    let (cr, cg, cb) = ext_color(ext);
                    painter.rect_filled(er, 1.0, egui::Color32::from_rgb(cr, cg, cb));
                    if let Some(p) = pointer {
                        if er.contains(p) {
                            painter.rect_stroke(
                                er,
                                1.0,
                                egui::Stroke::new(2.0_f32, egui::Color32::WHITE),
                            );
                            self.hovered = Some((name.clone(), *size));
                        }
                    }
                }
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label(if self.scanning {
                        "Scanning…"
                    } else {
                        "Scan a folder to see the treemap"
                    });
                });
            }
        });

        if self.show_about {
            egui::Window::new("About WinDirStat Rust")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(format!("WinDirStat Rust v{VERSION}"));
                    ui.label("Disk usage analyzer with treemap view.");
                    ui.label(CREDIT);
                    ui.hyperlink_to(
                        "github.com/mhmdeve/windirstat-rust",
                        "https://github.com/mhmdeve/windirstat-rust",
                    );
                    ui.label("Apache License 2.0 — Copyright 2026 Muhammad Hamza Mushtaq");
                    ui.label("Clean-room rewrite inspired by WinDirStat (windirstat.net). Not affiliated with the WinDirStat team.");
                    if ui.button("Close").clicked() {
                        self.show_about = false;
                    }
                });
        }
    }
}

impl App {
    fn tree_ui(&mut self, ui: &mut egui::Ui, node: &Node, total: u64, depth: usize) {
        let pct = if total > 0 {
            node.size as f64 * 100.0 / total as f64
        } else {
            0.0
        };
        let label = format!(
            "{}  {} ({:.1}%)",
            node.name,
            human_size(node.size),
            pct
        );
        if node.is_dir && depth < 6 {
            let id = ui.make_persistent_id(&node.path);
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, depth < 1)
                .show_header(ui, |ui| {
                    if ui.selectable_label(self.selected.as_deref() == Some(&node.path), label).clicked() {
                        self.selected = Some(node.path.clone());
                        self.path_text = node.path.display().to_string();
                    }
                })
                .body(|ui| {
                    for child in node.children.iter().take(200) {
                        self.tree_ui(ui, child, total, depth + 1);
                    }
                });
        } else {
            ui.label(label);
        }
    }
}

fn collect_leaves(node: &Node, area: Rect, out: &mut Vec<(Rect, String, u64, String)>) {
    if !node.is_dir {
        out.push((area, node.path.display().to_string(), node.size, node.extension()));
        return;
    }
    if area.w < 2.0 || area.h < 2.0 {
        out.push((area, node.path.display().to_string(), node.size, String::new()));
        return;
    }
    let sizes: Vec<u64> = node.children.iter().map(|c| c.size).collect();
    let rects = treemap(&sizes, area);
    for (child, r) in node.children.iter().zip(rects) {
        if child.size > 0 {
            collect_leaves(child, r, out);
        }
    }
}
