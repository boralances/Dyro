use std::fs;
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::backend::{compile_to_native, emit_rust};
use crate::lsp::JsonValue;
use crate::{compile_source_to_ir, View};

struct BenchSpec {
    name: &'static str,
    dyh: &'static str,
    py: &'static str,
}

const BENCHMARKS: &[BenchSpec] = &[
    BenchSpec {
        name: "fib_32",
        dyh: r#"fn fib(n: int) -> int:
    if n <= 1:
        return n
    return fib(n - 1) + fib(n - 2)

fn main():
    print(fib(32))
"#,
        py: "def fib(n):\n    if n <= 1: return n\n    return fib(n - 1) + fib(n - 2)\nprint(fib(32))\n",
    },
    BenchSpec {
        name: "prime_count_30k",
        dyh: r#"fn is_prime(n: int) -> bool:
    if n < 2:
        return false
    d = 2
    while d * d <= n:
        if n % d == 0:
            return false
        d += 1
    return true

fn main():
    count = 0
    i = 2
    while i <= 30000:
        if is_prime(i):
            count += 1
        i += 1
    print(count)
"#,
        py: "def is_prime(n):\n    if n < 2: return False\n    d = 2\n    while d * d <= n:\n        if n % d == 0: return False\n        d += 1\n    return True\nprint(sum(1 for i in range(2, 30001) if is_prime(i)))\n",
    },
    BenchSpec {
        name: "map_filter_10k",
        dyh: r#"fn main():
    nums: list[int] = []
    i = 0
    while i < 10000:
        nums.push(i)
        i += 1
    out = nums.filter(|x| x % 2 == 0).map(|x| x * 3)
    m: Map[int, int] = {}
    j = 0
    while j < 1000:
        m.insert(j, out[j])
        j += 1
    print(m.len())
"#,
        py: "nums = list(range(10000))\nout = [x * 3 for x in nums if x % 2 == 0]\nm = {j: out[j] for j in range(1000)}\nprint(len(m))\n",
    },
];

fn detect_working_python() -> Option<&'static str> {
    for cmd in ["python3", "python"] {
        if let Ok(out) = Command::new(cmd).args(["-c", "print(42)"]).output() {
            if out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "42" {
                return Some(cmd);
            }
        }
    }
    None
}

pub fn run_benchmarks(json_mode: bool) -> Result<(), String> {
    let py_cmd = detect_working_python();
    let mut json_items = Vec::new();

    if !json_mode {
        println!(
            "{:<18} {:>10} {:>10} {:>10} {:>10} {:>12}",
            "Benchmark", "Compile", "Min(ms)", "Avg(ms)", "Max(ms)", "vs Python"
        );
        println!("{}", "-".repeat(75));
    }

    let iterations = 3usize;
    for spec in BENCHMARKS {
        let t_compile = Instant::now();
        let ir = compile_source_to_ir(spec.dyh, View::Human, Some(spec.name))
            .map_err(|e| format!("benchmark `{}` compile error: {:?}", spec.name, e))?;
        let rs = emit_rust(&ir);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let ext = if cfg!(windows) { ".exe" } else { "" };
        let bin = std::env::temp_dir().join(format!(
            "dyro_bench_{}_{}_{}{}",
            spec.name,
            std::process::id(),
            nanos,
            ext
        ));
        compile_to_native(&rs, &bin)?;
        let compile_ms = t_compile.elapsed().as_secs_f64() * 1000.0;

        let mut times = Vec::with_capacity(iterations);
        for _ in 0..iterations {
            let t0 = Instant::now();
            let out = Command::new(&bin)
                .output()
                .map_err(|e| format!("failed to run `{}`: {}", spec.name, e))?;
            if !out.status.success() {
                let _ = fs::remove_file(&bin);
                return Err(format!("benchmark `{}` exited non-zero", spec.name));
            }
            times.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let _ = fs::remove_file(&bin);

        let min_ms = times.iter().cloned().fold(f64::INFINITY, f64::min);
        let max_ms = times.iter().cloned().fold(0.0_f64, f64::max);
        let avg_ms = times.iter().sum::<f64>() / (times.len() as f64);
        let ops_per_sec = if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 };

        let (py_avg_ms, speedup) = if let Some(py) = py_cmd {
            let t0 = Instant::now();
            let ok = Command::new(py)
                .args(["-c", spec.py])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if ok {
                let py_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let sp = if avg_ms > 0.0 { py_ms / avg_ms } else { 0.0 };
                (Some(py_ms), Some(sp))
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        if !json_mode {
            let vs_py = match speedup {
                Some(sp) => format!("{:.1}x faster", sp),
                None => "n/a".to_string(),
            };
            println!(
                "{:<18} {:>8.0}ms {:>10.2} {:>10.2} {:>10.2} {:>12}",
                spec.name, compile_ms, min_ms, avg_ms, max_ms, vs_py
            );
        }

        json_items.push(JsonValue::Object(vec![
            ("name".to_string(), JsonValue::Str(spec.name.to_string())),
            ("compile_ms".to_string(), JsonValue::Num(compile_ms)),
            ("min_ms".to_string(), JsonValue::Num(min_ms)),
            ("avg_ms".to_string(), JsonValue::Num(avg_ms)),
            ("max_ms".to_string(), JsonValue::Num(max_ms)),
            ("ops_per_sec".to_string(), JsonValue::Num(ops_per_sec)),
            (
                "python_avg_ms".to_string(),
                match py_avg_ms {
                    Some(v) => JsonValue::Num(v),
                    None => JsonValue::Null,
                },
            ),
            (
                "speedup".to_string(),
                match speedup {
                    Some(v) => JsonValue::Num(v),
                    None => JsonValue::Null,
                },
            ),
        ]));
    }

    if json_mode {
        let report = JsonValue::Object(vec![
            ("ok".to_string(), JsonValue::Bool(true)),
            (
                "python_available".to_string(),
                JsonValue::Bool(py_cmd.is_some()),
            ),
            ("benchmarks".to_string(), JsonValue::Array(json_items)),
        ]);
        println!("{}", report.to_json_string());
    }

    Ok(())
}
