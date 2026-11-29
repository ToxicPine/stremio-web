use std::{env, fs};
use stremio_core_contract::{CoreOptions, CoreRequest};
use ts_rs::{Config, TS};

fn main() {
    let path = env::args().nth(1).expect("output path");
    let config = Config::default();
    let mut output = String::from("// Generated from the Rust bridge contract.\n");
    output.push_str(&format!(
        "export {}\n",
        <serde_json::Value as TS>::decl(&config)
    ));
    output.push_str(&format!("export {}\n", CoreOptions::decl(&config)));
    output.push_str(&format!("export {}\n", CoreRequest::decl(&config)));
    fs::write(path, output).expect("write TypeScript contract");
}
