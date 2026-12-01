#[allow(dead_code)]
mod transcript;

use std::env;

const USAGE: &str = "Uso: texto-youtube-cli <enlace-de-YouTube> [idiomas]\n\
Opciones:\n\
  -h, --help       Muestra esta ayuda\n\
  -V, --version    Muestra la versión\n\
\n\
Ejemplos:\n\
  texto-youtube-cli https://www.youtube.com/watch?v=ID_DEL_VIDEO\n\
  texto-youtube-cli https://youtu.be/ID_DEL_VIDEO es,en";

struct CliResult {
    stdout: String,
    stderr: String,
    exit_code: i32,
}

enum Command {
    Help,
    Version,
    Fetch(String, String),
    UsageError,
}

fn parse_args(args: &[String]) -> Command {
    match args {
        [flag] if flag == "--help" || flag == "-h" => Command::Help,
        [flag] if flag == "--version" || flag == "-V" => Command::Version,
        [url] if !url.starts_with('-') => Command::Fetch(url.clone(), "es,en".into()),
        [url, languages] if !url.starts_with('-') && !languages.starts_with('-') => {
            Command::Fetch(url.clone(), languages.clone())
        }
        _ => Command::UsageError,
    }
}

fn run(args: &[String], fetch: impl FnOnce(&str, &str) -> Result<String, String>) -> CliResult {
    match parse_args(args) {
        Command::Help => CliResult {
            stdout: format!("{USAGE}\n"),
            stderr: String::new(),
            exit_code: 0,
        },
        Command::Version => CliResult {
            stdout: format!("{}\n", env!("CARGO_PKG_VERSION")),
            stderr: String::new(),
            exit_code: 0,
        },
        Command::UsageError => CliResult {
            stdout: String::new(),
            stderr: format!("{USAGE}\n"),
            exit_code: 2,
        },
        Command::Fetch(url, languages) => match fetch(&url, &languages) {
            Ok(text) => CliResult {
                stdout: format!("{text}\n"),
                stderr: String::new(),
                exit_code: 0,
            },
            Err(error) => CliResult {
                stdout: String::new(),
                stderr: format!("Error: {error}\n"),
                exit_code: 1,
            },
        },
    }
}

fn main() {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let result = run(&args, |url, languages| {
        let yt_dlp = env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|parent| parent.join("yt-dlp.exe")))
            .filter(|path| path.exists());
        let deno = env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|parent| parent.join("deno.exe")))
            .filter(|path| path.exists());
        transcript::fetch(url, languages, yt_dlp.as_deref(), deno.as_deref())
    });
    if !result.stdout.is_empty() {
        print!("{}", result.stdout);
    }
    if !result.stderr.is_empty() {
        eprint!("{}", result.stderr);
    }
    if result.exit_code != 0 {
        std::process::exit(result.exit_code);
    }
}

#[cfg(test)]
mod tests {
    use super::run;
    use std::cell::Cell;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).into()).collect()
    }

    #[test]
    fn help_flags_print_usage_to_stdout_without_running_the_downloader() {
        for flag in ["--help", "-h"] {
            let called = Cell::new(false);
            let result = run(&args(&[flag]), |_, _| {
                called.set(true);
                Ok(String::new())
            });
            assert_eq!(result.exit_code, 0);
            assert!(result
                .stdout
                .contains("texto-youtube-cli <enlace-de-YouTube>"));
            assert!(result.stderr.is_empty());
            assert!(!called.get());
        }
    }

    #[test]
    fn version_flags_print_the_package_version_to_stdout() {
        for flag in ["--version", "-V"] {
            let result = run(&args(&[flag]), |_, _| panic!("no debe descargar"));
            assert_eq!(result.exit_code, 0);
            assert_eq!(result.stdout.trim(), env!("CARGO_PKG_VERSION"));
            assert!(result.stderr.is_empty());
        }
    }

    #[test]
    fn invalid_usage_goes_to_stderr_and_does_not_run_the_downloader() {
        for input in [
            &[][..],
            &["--unknown"][..],
            &["https://youtube.com/watch?v=x", "es", "en"][..],
        ] {
            let called = Cell::new(false);
            let result = run(&args(input), |_, _| {
                called.set(true);
                Ok(String::new())
            });
            assert_eq!(result.exit_code, 2);
            assert!(result.stdout.is_empty());
            assert!(result.stderr.contains("Uso:"));
            assert!(!called.get());
        }
    }

    #[test]
    fn preserves_positional_languages_and_the_default() {
        let seen = Cell::new(false);
        let result = run(&args(&["https://youtu.be/video"]), |url, languages| {
            assert_eq!(url, "https://youtu.be/video");
            assert_eq!(languages, "es,en");
            seen.set(true);
            Ok("text".into())
        });
        assert_eq!(result.exit_code, 0);
        assert_eq!(result.stdout, "text\n");
        assert!(seen.get());
        let result = run(
            &args(&["https://youtu.be/video", "fr,de"]),
            |_, languages| {
                assert_eq!(languages, "fr,de");
                Ok("text".into())
            },
        );
        assert_eq!(result.exit_code, 0);
    }
}
