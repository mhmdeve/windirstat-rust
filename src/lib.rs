//! WinDirStat Rust — disk usage analysis core.
//!
//! Clean-room rewrite inspired by WinDirStat (windirstat.net), based on
//! static analysis of the original binary and its documented behaviour:
//! parallel directory scanning, per-extension statistics and a squarified
//! treemap layout. No original code was used.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Node {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub files: u64,
    pub dirs: u64,
    pub is_dir: bool,
    pub children: Vec<Node>,
}

impl Node {
    pub fn extension(&self) -> String {
        if self.is_dir {
            return String::new();
        }
        match Path::new(&self.name).extension() {
            Some(e) => e.to_string_lossy().to_lowercase(),
            None => "(no extension)".to_string(),
        }
    }
}

#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub cancel: AtomicBool,
}

/// Scan a directory tree. Symlinks are not followed (avoids loops and
/// double counting, same as the original's default).
pub fn scan(root: &Path, progress: &Arc<Progress>) -> Node {
    scan_inner(root, progress, 0)
}

fn scan_inner(path: &Path, progress: &Arc<Progress>, depth: usize) -> Node {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let meta = std::fs::symlink_metadata(path);
    let is_dir = meta.map(|m| m.is_dir()).unwrap_or(false);
    if !is_dir {
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        progress.files.fetch_add(1, Ordering::Relaxed);
        progress.bytes.fetch_add(size, Ordering::Relaxed);
        return Node {
            name,
            path: path.to_path_buf(),
            size,
            files: 1,
            dirs: 0,
            is_dir: false,
            children: Vec::new(),
        };
    }
    let mut entries: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(path) {
        for e in rd.flatten() {
            entries.push(e.path());
        }
    }
    // Parallelise the top levels where the big subtrees live.
    let mut children: Vec<Node> = if depth < 2 && entries.len() > 1 {
        let handles: Vec<_> = entries
            .into_iter()
            .map(|p| {
                let progress = Arc::clone(progress);
                std::thread::spawn(move || scan_inner(&p, &progress, depth + 1))
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    } else {
        entries
            .iter()
            .take_while(|_| !progress.cancel.load(Ordering::Relaxed))
            .map(|p| scan_inner(p, progress, depth + 1))
            .collect()
    };
    children.sort_by_key(|c| std::cmp::Reverse(c.size));
    Node {
        name,
        path: path.to_path_buf(),
        size: children.iter().map(|c| c.size).sum(),
        files: children.iter().map(|c| c.files).sum(),
        dirs: 1 + children.iter().map(|c| c.dirs).sum::<u64>(),
        is_dir: true,
        children,
    }
}

#[derive(Debug, Clone)]
pub struct ExtStat {
    pub ext: String,
    pub size: u64,
    pub files: u64,
}

pub fn extension_stats(root: &Node) -> Vec<ExtStat> {
    let mut map: HashMap<String, (u64, u64)> = HashMap::new();
    fn walk(node: &Node, map: &mut HashMap<String, (u64, u64)>) {
        if node.is_dir {
            for c in &node.children {
                walk(c, map);
            }
        } else {
            let e = map.entry(node.extension()).or_default();
            e.0 += node.size;
            e.1 += 1;
        }
    }
    walk(root, &mut map);
    let mut stats: Vec<ExtStat> = map
        .into_iter()
        .map(|(ext, (size, files))| ExtStat { ext, size, files })
        .collect();
    stats.sort_by_key(|s| std::cmp::Reverse(s.size));
    stats
}

/// Deterministic colour per extension (treemap blocks), WinDirStat-style:
/// same extension = same colour everywhere.
pub fn ext_color(ext: &str) -> (u8, u8, u8) {
    let mut hash: u32 = 2166136261;
    for b in ext.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    let hue = (hash % 360) as f32;
    hsl_to_rgb(hue, 0.62, 0.52)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r + m) * 255.0) as u8,
        ((g + m) * 255.0) as u8,
        ((b + m) * 255.0) as u8,
    )
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Squarified treemap layout (Bruls, Huizing & van Wijk): returns one rect
/// per input size, in input order, filling `area`. Zero sizes get empty rects.
pub fn treemap(sizes: &[u64], area: Rect) -> Vec<Rect> {
    let total: u64 = sizes.iter().sum();
    let mut out = vec![
        Rect {
            x: area.x,
            y: area.y,
            w: 0.0,
            h: 0.0
        };
        sizes.len()
    ];
    if total == 0 || area.w <= 0.0 || area.h <= 0.0 {
        return out;
    }
    let scale = (area.w * area.h) as f64 / total as f64;
    let mut items: Vec<(usize, f64)> = sizes
        .iter()
        .enumerate()
        .filter(|(_, s)| **s > 0)
        .map(|(i, s)| (i, *s as f64 * scale))
        .collect();
    items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    layout_row(&items, area, &mut out);
    out
}

fn worst(row: &[(usize, f64)], side: f64) -> f64 {
    if row.is_empty() || side <= 0.0 {
        return f64::MAX;
    }
    let sum: f64 = row.iter().map(|r| r.1).sum();
    let max = row.iter().map(|r| r.1).fold(0.0, f64::max);
    let min = row.iter().map(|r| r.1).fold(f64::MAX, f64::min);
    (side * side * max / (sum * sum)).max(sum * sum / (side * side * min))
}

fn layout_row(items: &[(usize, f64)], area: Rect, out: &mut [Rect]) {
    if items.is_empty() {
        return;
    }
    if items.len() == 1 {
        out[items[0].0] = area;
        return;
    }
    let horizontal = area.w >= area.h;
    let side = if horizontal { area.h } else { area.w } as f64;
    let mut row_len = 1;
    while row_len < items.len()
        && worst(&items[..row_len + 1], side) <= worst(&items[..row_len], side)
    {
        row_len += 1;
    }
    let row = &items[..row_len];
    let row_sum: f64 = row.iter().map(|r| r.1).sum();
    let thickness = (row_sum / side) as f32;
    let mut offset = 0.0f32;
    for (idx, size) in row {
        let len = (*size / row_sum * side) as f32;
        out[*idx] = if horizontal {
            Rect {
                x: area.x,
                y: area.y + offset,
                w: thickness,
                h: len,
            }
        } else {
            Rect {
                x: area.x + offset,
                y: area.y,
                w: len,
                h: thickness,
            }
        };
        offset += len;
    }
    let rest = if horizontal {
        Rect {
            x: area.x + thickness,
            y: area.y,
            w: (area.w - thickness).max(0.0),
            h: area.h,
        }
    } else {
        Rect {
            x: area.x,
            y: area.y + thickness,
            w: area.w,
            h: (area.h - thickness).max(0.0),
        }
    };
    layout_row(&items[row_len..], rest, out);
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{} B", bytes)
    } else {
        format!("{:.1} {}", v, UNITS[u])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_counts_sizes() {
        let dir = std::env::temp_dir().join(format!("wds-test-{}", std::process::id()));
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join("a.txt"), vec![0u8; 100]).unwrap();
        std::fs::write(sub.join("b.bin"), vec![0u8; 250]).unwrap();
        std::fs::write(sub.join("c.txt"), vec![0u8; 50]).unwrap();
        let root = scan(&dir, &Arc::new(Progress::default()));
        assert_eq!(root.size, 400);
        assert_eq!(root.files, 3);
        assert_eq!(root.children[0].name, "sub"); // sorted by size desc
        let stats = extension_stats(&root);
        assert_eq!(stats[0].ext, "bin");
        assert_eq!(stats[1].ext, "txt");
        assert_eq!(stats[1].size, 150);
        assert_eq!(stats[1].files, 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn treemap_fills_area() {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 80.0,
        };
        let rects = treemap(&[50, 30, 20, 0], area);
        let covered: f32 = rects.iter().map(|r| r.w * r.h).sum();
        assert!((covered - 8000.0).abs() < 1.0, "covered={covered}");
        assert_eq!(rects[3].w, 0.0);
        assert!((rects[0].w * rects[0].h - 4000.0).abs() < 1.0);
    }

    #[test]
    fn colors_are_stable_per_extension() {
        assert_eq!(ext_color("mp4"), ext_color("mp4"));
        assert_ne!(ext_color("mp4"), ext_color("jpg"));
    }

    #[test]
    fn human_sizes() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(2048), "2.0 KB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MB");
    }
}
