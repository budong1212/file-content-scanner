#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use crossbeam_channel::{bounded, Receiver, Sender};
use eframe::egui;
use rayon::prelude::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use walkdir::WalkDir;

mod extractor;
use extractor::extract_text;

#[derive(Debug)]
enum ScanMsg {
    Progress { done: u64, total: u64, speed: f64, file: String },
    Match(PathBuf),
    Done(u64, u64),
    Error(String),
}

struct ScannerApp {
    input_dir: String,
    output_dir: String,
    search_text: String,
    case_sensitive: bool,
    scanning: bool,
    cancel_flag: Arc<AtomicBool>,
    rx: Option<Receiver<ScanMsg>>,
    progress: f32,
    speed: f64,
    done_files: u64,
    total_files: u64,
    matched_files: Vec<PathBuf>,
    current_file: String,
    log_lines: Vec<String>,
    result_msg: Option<String>,
}

impl Default for ScannerApp {
    fn default() -> Self {
        Self {
            input_dir: String::new(),
            output_dir: String::new(),
            search_text: String::new(),
            case_sensitive: false,
            scanning: false,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            rx: None,
            progress: 0.0,
            speed: 0.0,
            done_files: 0,
            total_files: 0,
            matched_files: Vec::new(),
            current_file: String::new(),
            log_lines: Vec::new(),
            result_msg: None,
        }
    }
}

// 加载 Windows 自带中文字体，按优先级依次尝试
#[cfg(target_os = "windows")]
fn setup_chinese_font(ctx: &egui::Context) {
    let candidates = [
        r"C:\Windows\Fonts\msyh.ttc",    // 微软雅黑
        r"C:\Windows\Fonts\msyhbd.ttc",  // 微软雅黑 Bold
        r"C:\Windows\Fonts\simhei.ttf",  // 黑体
        r"C:\Windows\Fonts\simsun.ttc",  // 宋体（兼容性底线）
    ];
    for path in &candidates {
        if let Ok(data) = fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "cn".to_owned(),
                egui::FontData::from_owned(data).into(),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "cn".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, "cn".to_owned());
            ctx.set_fonts(fonts);
            return;
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn setup_chinese_font(_ctx: &egui::Context) {}

impl ScannerApp {
    fn start_scan(&mut self) {
        if self.input_dir.trim().is_empty() || self.search_text.trim().is_empty() {
            self.result_msg = Some("⚠ 请填写输入文件夹和搜索内容".into());
            return;
        }
        if self.output_dir.trim().is_empty() {
            self.result_msg = Some("⚠ 请填写输出文件夹".into());
            return;
        }
        let input = PathBuf::from(self.input_dir.trim());
        if !input.is_dir() {
            self.result_msg = Some("⚠ 输入文件夹不存在".into());
            return;
        }
        let output = PathBuf::from(self.output_dir.trim());
        if let Err(e) = fs::create_dir_all(&output) {
            self.result_msg = Some(format!("⚠ 无法创建输出文件夹: {e}"));
            return;
        }
        self.matched_files.clear();
        self.log_lines.clear();
        self.progress = 0.0;
        self.done_files = 0;
        self.total_files = 0;
        self.result_msg = None;
        self.current_file.clear();
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_flag = cancel.clone();
        self.scanning = true;
        let (tx, rx) = bounded::<ScanMsg>(512);
        self.rx = Some(rx);
        let keyword = self.search_text.trim().to_owned();
        let case_sensitive = self.case_sensitive;
        std::thread::spawn(move || {
            scan_worker(input, output, keyword, case_sensitive, cancel, tx);
        });
    }

    fn drain_channel(&mut self) {
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    ScanMsg::Progress { done, total, speed, file } => {
                        self.done_files = done;
                        self.total_files = total;
                        self.progress = if total > 0 { done as f32 / total as f32 } else { 0.0 };
                        self.speed = speed;
                        self.current_file = file;
                    }
                    ScanMsg::Match(p) => {
                        self.log_lines.push(format!("[OK] {}", p.display()));
                        self.matched_files.push(p);
                    }
                    ScanMsg::Done(matched, total) => {
                        self.scanning = false;
                        self.progress = 1.0;
                        self.result_msg = Some(format!(
                            "扫描完成！共 {total} 个文件，找到 {matched} 个匹配文件"
                        ));
                        self.rx = None;
                        break;
                    }
                    ScanMsg::Error(e) => {
                        self.log_lines.push(format!("[ERR] {e}"));
                    }
                }
            }
        }
    }
}

impl eframe::App for ScannerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_channel();
        if self.scanning {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("文件内容扫描器");
            ui.separator();

            egui::Grid::new("inputs")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label("输入文件夹:");
                    ui.add(egui::TextEdit::singleline(&mut self.input_dir).desired_width(420.0));
                    ui.end_row();

                    ui.label("输出文件夹:");
                    ui.add(egui::TextEdit::singleline(&mut self.output_dir).desired_width(420.0));
                    ui.end_row();

                    ui.label("搜索内容:");
                    ui.add(egui::TextEdit::singleline(&mut self.search_text).desired_width(420.0));
                    ui.end_row();

                    ui.label("");
                    ui.checkbox(&mut self.case_sensitive, "区分大小写");
                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let btn_label = if self.scanning { "扫描中..." } else { "开始扫描" };
                if ui.add_enabled(!self.scanning, egui::Button::new(btn_label)).clicked() {
                    self.start_scan();
                }
                if self.scanning {
                    if ui.button("取消").clicked() {
                        self.cancel_flag.store(true, Ordering::SeqCst);
                    }
                }
            });

            ui.add_space(4.0);

            let bar = egui::ProgressBar::new(self.progress)
                .show_percentage()
                .animate(self.scanning);
            ui.add(bar);

            ui.horizontal(|ui| {
                ui.label(format!(
                    "进度: {}/{} 文件   速度: {:.1} 文件/秒",
                    self.done_files, self.total_files, self.speed
                ));
            });
            if !self.current_file.is_empty() {
                ui.label(format!("当前: {}", self.current_file));
            }

            if let Some(msg) = &self.result_msg {
                ui.separator();
                ui.colored_label(egui::Color32::from_rgb(30, 160, 60), msg);
            }

            ui.separator();
            ui.label(format!("匹配文件 ({}):", self.matched_files.len()));

            egui::ScrollArea::vertical()
                .max_height(260.0)
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    for line in &self.log_lines {
                        ui.monospace(line);
                    }
                });
        });
    }
}

fn scan_worker(
    input: PathBuf,
    output: PathBuf,
    keyword: String,
    case_sensitive: bool,
    cancel: Arc<AtomicBool>,
    tx: Sender<ScanMsg>,
) {
    let files: Vec<PathBuf> = WalkDir::new(&input)
        .follow_links(true)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| is_supported(e.path()))
        .map(|e| e.into_path())
        .collect();

    let total = files.len() as u64;
    let done_count = Arc::new(AtomicU64::new(0));
    let matched_count = Arc::new(AtomicU64::new(0));
    let start = Instant::now();
    let keyword_lower = if !case_sensitive { keyword.to_lowercase() } else { keyword.clone() };

    files.par_iter().for_each(|path| {
        if cancel.load(Ordering::Relaxed) { return; }

        let text = match extract_text(path) {
            Ok(t) => t,
            Err(e) => {
                let _ = tx.send(ScanMsg::Error(format!("{}: {e}", path.display())));
                let done = done_count.fetch_add(1, Ordering::Relaxed) + 1;
                let elapsed = start.elapsed().as_secs_f64().max(0.001);
                let _ = tx.send(ScanMsg::Progress { done, total, speed: done as f64 / elapsed, file: path.display().to_string() });
                return;
            }
        };

        let found = if case_sensitive {
            text.contains(&keyword)
        } else {
            text.to_lowercase().contains(&keyword_lower)
        };

        if found {
            let rel = path.strip_prefix(&input).unwrap_or(path.as_path());
            let dest = output.join(rel);
            if let Some(parent) = dest.parent() { let _ = fs::create_dir_all(parent); }
            match fs::copy(path, &dest) {
                Ok(_) => {
                    matched_count.fetch_add(1, Ordering::Relaxed);
                    let _ = tx.send(ScanMsg::Match(dest));
                }
                Err(e) => { let _ = tx.send(ScanMsg::Error(format!("复制失败 {}: {e}", path.display()))); }
            }
        }

        let done = done_count.fetch_add(1, Ordering::Relaxed) + 1;
        let elapsed = start.elapsed().as_secs_f64().max(0.001);
        let _ = tx.send(ScanMsg::Progress { done, total, speed: done as f64 / elapsed, file: path.display().to_string() });
    });

    let matched = matched_count.load(Ordering::Relaxed);
    let _ = tx.send(ScanMsg::Done(matched, total));
}

fn is_supported(path: &Path) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => matches!(
            ext.to_lowercase().as_str(),
            "html" | "htm" | "txt" | "csv"
                | "doc" | "docx"
                | "xls" | "xlsx"
                | "ppt" | "pptx"
                | "pdf"
        ),
        None => false,
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("文件内容扫描器")
            .with_inner_size([620.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "文件内容扫描器",
        options,
        Box::new(|cc| {
            // 启动时加载 Windows 中文字体
            setup_chinese_font(&cc.egui_ctx);
            Ok(Box::new(ScannerApp::default()))
        }),
    )
}
