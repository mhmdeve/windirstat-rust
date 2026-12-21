use std::path::PathBuf;
use std::sync::Arc;
use windirstat_rust::{extension_stats, human_size, scan, Node, Progress};

fn print_tree(node: &Node, depth: usize, max_depth: usize, min_pct: f64, root_size: u64) {
    let pct = if root_size > 0 {
        node.size as f64 * 100.0 / root_size as f64
    } else {
        0.0
    };
    println!(
        "{}{}  {}  ({:.1}%, {} files)",
        "  ".repeat(depth),
        node.name,
        human_size(node.size),
        pct,
        node.files
    );
    if depth >= max_depth {
        return;
    }
    for child in &node.children {
        let cpct = if root_size > 0 {
            child.size as f64 * 100.0 / root_size as f64
        } else {
            0.0
        };
        if cpct >= min_pct {
            print_tree(child, depth + 1, max_depth, min_pct, root_size);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut path = PathBuf::from(".");
    let mut depth = 2usize;
    let mut min_pct = 0.5f64;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!("windirstat — disk usage analyzer (clean-room Rust rewrite)");
                println!("Usage: windirstat [PATH] [--depth N] [--min-pct P]");
                println!("Developed by Muhammad Hamza Mushtaq (mhmdeve) — Apache-2.0");
                return;
            }
            "--depth" => {
                i += 1;
                depth = args.get(i).and_then(|v| v.parse().ok()).unwrap_or(2);
            }
            "--min-pct" => {
                i += 1;
                min_pct = args.get(i).and_then(|v| v.parse().ok()).unwrap_or(0.5);
            }
            other => path = PathBuf::from(other),
        }
        i += 1;
    }
    let progress = Arc::new(Progress::default());
    let started = std::time::Instant::now();
    let root = scan(&path, &progress);
    println!(
        "Scanned {} files in {} dirs, {} total, in {:.2}s\n",
        root.files,
        root.dirs,
        human_size(root.size),
        started.elapsed().as_secs_f64()
    );
    print_tree(&root, 0, depth, min_pct, root.size);
    println!("\nTop extensions:");
    for s in extension_stats(&root).iter().take(15) {
        let pct = if root.size > 0 {
            s.size as f64 * 100.0 / root.size as f64
        } else {
            0.0
        };
        println!(
            "  .{:<12} {:>10}  ({:.1}%, {} files)",
            s.ext,
            human_size(s.size),
            pct,
            s.files
        );
    }
}
