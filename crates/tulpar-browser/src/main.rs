//! Tulpar Engine CLI & Browser entry point.

use std::env;
use tulpar_core::get_engine_capabilities;
use tulpar_security::{get_schemeful_site, PublicSuffixList};

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.iter().any(|arg| arg == "--diagnose" || arg == "-d") {
        print_diagnostics();
        return;
    }

    if args.iter().any(|arg| arg == "--version" || arg == "-v") {
        println!("Tulpar Engine v0.1.0 (Independent Rust Web Browser Engine)");
        return;
    }

    println!("Tulpar Engine v0.1.0");
    println!("Usage: tulpar-browser [--diagnose | -d] [--version | -v]");
    println!("\nRun with '--diagnose' to view the subsystem capability and conformance matrix.");
}

fn print_diagnostics() {
    println!("============================================================");
    println!("               TULPAR ENGINE DIAGNOSTICS                    ");
    println!("============================================================");
    println!("Engine Identity : Independent Rust Web Browser Engine");
    println!("Milestone Phase : M000 (Research, Architecture & Base Foundation)");
    println!("License         : Apache-2.0");
    println!("Target OS       : Windows, Linux, macOS\n");

    let psl = PublicSuffixList::default();
    let sample_site = get_schemeful_site(&psl, "https", "sub.example.co.uk");
    println!("Security R-005  : Active PSL (e.g. 'sub.example.co.uk' -> '{}')", sample_site);
    println!();

    println!("{:<14} | {:<32} | {:<30} | Notes", "Subsystem", "Feature", "Status");
    println!("{:-<14}-+-{:-<32}-+-{:-<30}-+-------------------------", "", "", "");

    for cap in get_engine_capabilities() {
        println!(
            "{:<14} | {:<32} | {:<30} | {}",
            cap.subsystem, cap.feature, cap.status.to_string(), cap.notes
        );
    }
    println!("============================================================");
}
